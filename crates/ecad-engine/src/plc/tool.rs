//! The PLC tool (`plcplace` with no parameters): a slot is on the pointer, and a click puts it down with its channels; or a
//! node is, and a click puts down its overview (`plcoverview`).
//!
//! - It starts with the first slot that still has something to draw, of the node of the slot placed last. The prompt's
//!   options change the node, the slot, its points and which way up it stands; the tool card sets the same
//!   ([`super::next::Choice`]).
//! - **Add** and **NewNode** make a slot or a node of the type typed, by `plcadd`, as the PLC workspace does: on no page
//!   until it is clicked down.
//! - **Overview** puts down the node chosen; choosing a slot goes back to slots. Both end the tool.
//! - A slot with points left stays on the pointer with those; one placed whole ends the tool.

use ecad_canvas::doc::EntityKind;
use ecad_canvas::geom::Vec2;
use ecad_canvas::{Accept, Input, Interactive, Prompt, Says, Session, Step};
use ecad_electrical::commands::input::{OUT_OF_RANGE, Point, Said, TextOrNumber, Words};
use ecad_electrical::devices::tags::tag_words;
use ecad_electrical::plc::commands::nodes::{Plcadd, PlcaddParams};
use ecad_electrical::plc::commands::overview::{Plcoverview, PlcoverviewParams};
use ecad_electrical::plc::commands::{channel_slot, page as rules};
use ecad_electrical::plc::node::{self, SlotType};
use ecad_electrical::plc::points::POINT_PITCH;
use ecad_electrical::{CmdError, plc::draw::frame_depth};
use ecad_model::document::sheet::unit_scale;
use ecad_model::{DeviceId, Document, PageId, Pt};

use super::commands::place::{Edge, Plcplace, PlcplaceParams};
use super::next::{Choice, MAKE, Make, Puts};
use crate::pointer::pick::{can_start, in_range, pt, read};
use crate::pointer::preview::{line_kind, preview_text_kind, ring_kind};
use crate::properties::forms::{R, Safe, commit_of, not_a_point, other, safely};
use crate::styles::draw::DrawStyles;

const NODE: &str = "Node";
const SLOT: &str = "Slot";
const POINTS: &str = "Points";
const FLIP: &str = "Flip";
const ADD: &str = "Add";
const NEW_NODE: &str = "NewNode";
const OVERVIEW: &str = "Overview";
/// What a person reads for the options said in more than their word.
const NAMES: [(&str, &str); 3] = [(ADD, "New slot"), (NEW_NODE, "New node"), (OVERVIEW, "Node overview")];

/// A terminal under the pointer: its ring, and the height of the number and the tag beside it, mm.
const RING: f64 = 2.0;
const TEXT: f64 = 2.5;

/// `plcplace` at the prompt.
pub(crate) fn plc(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    Ok(Box::new(Safe(Plc { asks: Asks::Place })))
}

/// What the tool asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asks {
    /// Where the slot goes.
    Place,
    Node,
    Slot,
    Points,
    /// The type of a new slot, and of the slot that starts a new node.
    NewSlot,
    NewNode,
}

struct Plc {
    asks: Asks,
}

/// `f` on the tool's choice.
fn choice<T>(s: &mut Session, f: impl FnOnce(&mut Choice, &Document) -> Result<T, CmdError>) -> R<T> {
    crate::commands::in_project(s, |p, _, _| f(&mut p.defaults.plc, p.ledger.document())).map_err(other)
}

/// What goes down with a click now.
fn next(s: &Session) -> Option<super::next::Next> {
    read(s, |p, page| Ok(p.defaults.plc.next(p.ledger.document(), page))).ok().flatten()
}

/// The node a click puts down now, when it is not a slot.
fn overview_next(s: &Session) -> Option<DeviceId> {
    read(s, |p, _| Ok(p.defaults.plc.overview(p.ledger.document()))).ok().flatten()
}

/// Whether a click puts down a node and not a slot.
fn puts_node(s: &Session) -> bool {
    read(s, |p, _| Ok(p.defaults.plc.puts == Puts::Node)).unwrap_or(false)
}

/// Take `puts` as what a click puts down.
fn put(s: &mut Session, puts: Puts) -> R<()> {
    choice(s, |c, _| {
        c.puts = puts;
        Ok(())
    })
}

impl Plc {
    /// Make a slot in the node chosen, or a node, and take it.
    fn make(&mut self, s: &mut Session, make: Make) -> R<Step> {
        let node = read(s, |p, _| Ok(p.defaults.plc.node)).map_err(other)?;
        let params = match make {
            Make::Node(ty) => PlcaddParams { plc_type: Some(Said(ty)), ..PlcaddParams::default() },
            Make::Slot(ty, channels) => PlcaddParams {
                plc_type: Some(Said(ty)),
                node: node.map(|n| Some(n.hex())),
                channels: channels.map(TextOrNumber::Text),
                ..PlcaddParams::default()
            },
        };
        let made = commit_of::<Plcadd>(s, &params)?;
        choice(s, |c, doc| {
            // A new node goes down as the one before it would have.
            let puts = c.puts;
            c.take_slot(doc, made.device);
            c.puts = puts;
            Ok(())
        })?;
        self.asks = Asks::Place;
        Ok(Step::Continue)
    }

    fn place(&mut self, s: &mut Session, at: Pt) -> R<Step> {
        if let Some(node) = overview_next(s) {
            commit_of::<Plcoverview>(s, &PlcoverviewParams { node: node.hex(), at: Point(at), page: None })?;
            choice(s, |c, doc| {
                *c = Choice::default();
                c.take_node(doc, Some(node));
                Ok(())
            })?;
            return Ok(Step::Done);
        }
        if puts_node(s) {
            return Err(other("Choose a node to place, or add one."));
        }
        let next = next(s).ok_or_else(|| other("Choose a slot with something still to place, or add one."))?;
        let number = |i: u32| TextOrNumber::Number((i + next.first).into());
        let params = PlcplaceParams {
            slot: next.slot.slot.hex(),
            at: Point(at),
            from: next.points.map(|(a, _)| number(a)),
            to: next.points.map(|(_, b)| number(b)),
            terminals: (next.slot.n > 0).then_some(next.edge),
        };
        let placed = commit_of::<Plcplace>(s, &params)?;
        if placed.left.is_empty() {
            choice(s, |c, _| {
                *c = Choice { node: c.node, ..Choice::default() };
                Ok(())
            })?;
            return Ok(Step::Done);
        }
        // The rest stands the same way, as many as a sheet takes.
        choice(s, |c, _| {
            c.points = None;
            Ok(())
        })?;
        Ok(Step::Continue)
    }

    fn answer(&mut self, s: &mut Session, text: &str) -> R<Step> {
        let text = text.trim();
        let slot_type = || SlotType::read(text).ok_or_else(|| other(format!("No PLC type is called {text}. Type one such as DI, DQ, AI or CPU.")));
        match self.asks {
            Asks::Place => Err(not_a_point(text)),
            Asks::NewSlot => {
                let ty = slot_type()?;
                self.make(s, Make::Slot(ty, None))
            }
            Asks::NewNode => {
                let ty = slot_type()?;
                self.make(s, Make::Node(ty))
            }
            Asks::Node | Asks::Slot | Asks::Points => {
                let asks = self.asks;
                choice(s, |c, doc| {
                    match asks {
                        Asks::Node => c.take_node(doc, Some(node::node_named(doc, text)?)),
                        Asks::Slot => {
                            let (slot, _) = channel_slot(doc, text).or_else(|e| {
                                let pc = rules::page_slot(doc, text).map_err(|_| e)?;
                                Ok::<_, CmdError>((pc.slot, pc.ty))
                            })?;
                            // One drawn whole says so.
                            rules::page_slot(doc, text)?;
                            c.take_slot(doc, slot);
                        }
                        _ => c.points = Some(c.read_points(doc, text)?),
                    }
                    Ok(())
                })?;
                self.asks = Asks::Place;
                Ok(Step::Continue)
            }
        }
    }

    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        match i {
            Input::Keyword(k) if k == MAKE => match choice(s, |c, _| Ok(c.make.take()))? {
                Some(make) => self.make(s, make),
                None => Ok(Step::Continue),
            },
            Input::Keyword(k) if self.asks == Asks::Place => {
                match k.as_str() {
                    NODE => self.asks = Asks::Node,
                    SLOT => {
                        put(s, Puts::Slot)?;
                        self.asks = Asks::Slot;
                    }
                    OVERVIEW => put(s, Puts::Node)?,
                    POINTS => self.asks = Asks::Points,
                    ADD => self.asks = Asks::NewSlot,
                    NEW_NODE => self.asks = Asks::NewNode,
                    FLIP => {
                        let now = next(s).filter(|n| n.slot.n > 0).ok_or_else(|| other("Only a slot with channels can stand either way up."))?;
                        let over = if now.edge == Edge::Top { Edge::Bottom } else { Edge::Top };
                        choice(s, |c, _| {
                            c.edge = Some(over);
                            Ok(())
                        })?;
                    }
                    _ => return Err(not_a_point(&k)),
                }
                Ok(Step::Continue)
            }
            Input::Keyword(t) | Input::Text(t) => self.answer(s, &t),
            Input::Point(p) if self.asks == Asks::Place => {
                if !in_range(p) {
                    return Err(other(OUT_OF_RANGE));
                }
                self.place(s, pt(p))
            }
            Input::Enter if self.asks == Asks::Place => Ok(Step::Done),
            // Nothing typed: as it was.
            Input::Enter => {
                self.asks = Asks::Place;
                Ok(Step::Continue)
            }
            _ => Ok(Step::Continue),
        }
    }

    /// The tags the question is answered with, and the one taken now.
    fn tags(&self, s: &Session) -> (Vec<String>, Option<String>) {
        read(s, |p, _| {
            let (doc, c) = (p.ledger.document(), &p.defaults.plc);
            let (all, now) = match self.asks {
                Asks::Node => (node::nodes(doc), c.node),
                _ => (ecad_electrical::plc::node::slots_of(doc, c.node), c.slot),
            };
            let left = |c: &ecad_model::DeviceId| self.asks == Asks::Node || ecad_electrical::plc::commands::page::left_of(doc, *c).is_some();
            Ok((all.into_iter().filter(left).map(|c| tag_words(doc, c)).collect(), now.map(|c| tag_words(doc, c))))
        })
        .unwrap_or_default()
    }
}

impl Interactive for Plc {
    fn name(&self) -> &'static str {
        "PLC"
    }
    fn begin(&mut self, s: &mut Session) -> R<Step> {
        crate::commands::in_project(s, |p, _, _| {
            let last = p.defaults.last_placed.as_ref().map(|l| l.device);
            p.defaults.plc.follow(p.ledger.document(), last);
            Ok(())
        })
        .map_err(other)?;
        Ok(Step::Continue)
    }
    fn prompt(&self, s: &Session) -> Prompt {
        let text = Accept { point: false, number: false, text: true, select: false, enter: true };
        let tags = |message: &str| {
            let (all, now) = self.tags(s);
            let mut p = Prompt::new(message, text).offer(all);
            p.default = now;
            p
        };
        match self.asks {
            Asks::Place if next(s).is_some() => Prompt::new("Specify the slot's first terminal", Accept::POINT)
                .kw(&[NODE, SLOT, POINTS, FLIP, ADD, NEW_NODE, OVERVIEW])
                .named(&NAMES)
                .on_grid(),
            Asks::Place if overview_next(s).is_some() => {
                Prompt::new("Specify the top left corner of the first slot", Accept::POINT).kw(&[NODE, SLOT, ADD, NEW_NODE]).named(&NAMES).on_grid()
            }
            Asks::Place if puts_node(s) => Prompt::new("Choose a node to place", Accept::POINT).kw(&[NODE, SLOT, NEW_NODE]).named(&NAMES),
            Asks::Place => Prompt::new("Choose a slot to place", Accept::POINT).kw(&[NODE, SLOT, ADD, NEW_NODE, OVERVIEW]).named(&NAMES),
            Asks::Node => tags("PLC node"),
            Asks::Slot => tags("Slot to place"),
            Asks::Points => {
                let mut p = Prompt::new("First and last point, or All", text).kw(&["All"]);
                p.default = next(s).and_then(|n| n.points_words());
                p
            }
            Asks::NewSlot => Prompt::new("Type of the new slot (DI, DQ, AI)", text),
            Asks::NewNode => Prompt::new("What starts the new node", text).kw(&["CPU", "IM"]),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, "plcplace", |s| self.step(s, i))
    }
    /// Escape at a question goes back to placing.
    fn takes_back(&self, _s: &Session) -> bool {
        self.asks != Asks::Place
    }
    fn back(&mut self, _s: &mut Session) {
        self.asks = Asks::Place;
    }
    /// The slot as it will stand: its frame, its terminals and their numbers, and its tag.
    fn preview(&self, s: &Session, cursor: Vec2) -> Vec<EntityKind> {
        if self.asks != Asks::Place || !in_range(cursor) {
            return Vec::new();
        }
        read(s, |p, page| {
            let (doc, c, at) = (p.ledger.document(), &p.defaults.plc, pt(cursor));
            Ok(match c.overview(doc) {
                Some(node) => Some(overview_ghost(doc, page, node, at)),
                None => ghost(doc, page, c, at),
            })
        })
        .ok()
        .flatten()
        .unwrap_or_default()
    }
    fn says(&self, s: &Session, cursor: Vec2) -> Option<Says> {
        if self.asks != Asks::Place || !in_range(cursor) {
            return None;
        }
        if let Some(node) = overview_next(s) {
            let tag = read(s, |p, _| Ok(tag_words(p.ledger.document(), node))).ok()?;
            return Some(Says { text: format!("places the overview of {tag}"), refused: false });
        }
        let n = next(s)?;
        let points = n.points_words().map(|w| format!(" {w}")).unwrap_or_default();
        Some(Says { text: format!("places {}{points}", n.slot.tag), refused: false })
    }
}

/// Node `node`'s overview with the top left corner of its first slot at `at`, as it will be drawn.
fn overview_ghost(doc: &Document, page: PageId, node: DeviceId, at: Pt) -> Vec<EntityKind> {
    let draws = DrawStyles::new(doc, &ecad_model::palette::sheet::PAPER);
    super::draw::sheets::node_overview(doc, &draws, page, node, at).into_iter().map(|p| p.kind).collect()
}

/// The slot of `c` with its first terminal at `at`.
fn ghost(doc: &Document, page: PageId, c: &Choice, at: Pt) -> Option<Vec<EntityKind>> {
    let n = c.next(doc, page)?;
    let (row, _) = rules::part(doc, &n.slot, n.points.unwrap_or((0, u32::MAX))).ok()?;
    let stood = row.stood();
    // The frame hangs under terminals on its top edge.
    let k = unit_scale(doc.settings().length_unit);
    let (pitch, down) = (POINT_PITCH * k, if n.edge == Edge::Top { -k } else { k });
    let depth = frame_depth(doc, n.slot.slot, &crate::styles::draw::LOOK);
    let (l, r) = (at.x - pitch / 2.0, at.x + (stood.len() as f64 - 0.5) * pitch);
    let foot = at.y + down * depth;
    let corners = [Pt::new(l, at.y), Pt::new(r, at.y), Pt::new(r, foot), Pt::new(l, foot)];
    let mut out: Vec<EntityKind> = corners.iter().zip(corners.iter().cycle().skip(1)).map(|(a, b)| line_kind(*a, *b)).collect();
    let text = |x: f64, from_edge: f64, value: String| {
        // A text's foot is its lower line, whichever side of the edge it is on.
        let y = at.y + down * from_edge - if down < 0.0 { TEXT * k } else { 0.0 };
        preview_text_kind(Pt::new(x, y), TEXT * k, value)
    };
    for (i, what) in stood.iter().enumerate() {
        let x = at.x + i as f64 * pitch;
        out.push(ring_kind(Pt::new(x, at.y), RING * k, 1.0));
        if let Some(channel) = what {
            out.push(text(x + k, TEXT, (channel + n.first).to_string()));
        }
    }
    out.push(text(l + TEXT * k, depth - 2.0 * TEXT, n.slot.tag.clone()));
    Some(out)
}
