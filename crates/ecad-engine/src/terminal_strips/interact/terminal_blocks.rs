//! The interactive forms: Place Terminals and Draw Bridge.
//! Place Terminals also asks for a type, level and number, and places one terminal at a click or a row of them.
//! They only collect and resolve values: the edit is the command's (`terminalblocks`, `bridge`), or that of `place` for
//! one terminal.

use crate::ProjectError;
use ecad_canvas::doc::{Entity, EntityKind};
use ecad_canvas::geom::Vec2;
use ecad_canvas::{Accept, Input, Interactive, Prompt, Says, Session, Step};
use ecad_electrical::CmdError;
use ecad_electrical::commands::input::{OUT_OF_RANGE, Point, schema};
use ecad_electrical::commands::run::{Access, Cx, Generic, Io, Outcome, Pages, Request, State};
use ecad_electrical::terminal_strips::commands::place_blocks::{self, TerminalBlocks, TerminalBlocksParams, TerminalBlocksReply};
use ecad_electrical::terminal_strips::commands::terminal_strips::{MAX_FENCE, bridge_line, on_the_wire};
use ecad_electrical::terminal_strips::connection_point_words;
use ecad_electrical::terminal_strips::terminal_blocks as tt;
use ecad_electrical::wires::on_wire;
use ecad_electrical::wires::placing::{OnRoute, landing_point, route_at};
use ecad_model::geometry::units::{Degrees, Radians};
use ecad_model::{ConnectionPointId, PageId, Placement, Pt};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::commands::on_project;
use crate::devices::commands::PlaceParams;
use crate::generic::Declared;
use crate::pointer::pick::{can_start, connection_point_for, in_range, pick_radius, pixel, pt, read, v2};
use crate::pointer::preview::{ATTACHED_ACI, RING_PX, line_kind, preview_entity, preview_text, ring_kind};
use crate::project::Project;
use crate::properties::forms::{R, Safe, commit, commit_of, not_a_point, other, safely};
use crate::terminal_strips::commands::place_level;
use crate::terminal_strips::next::{Choice, Onto, placed_last};

// ---------------------------------------------------------------- Place Terminals

/// `terminalblocks`: which strip (Enter: the last one used, or a new one), the terminal type, its level and its number,
/// then the place. What it asks for has the last answer already ([`Choice`]), so a click is taken at every question: it
/// places one terminal, or begins the line across the wires.
pub(crate) fn terminal_blocks(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    Ok(Box::new(Safe(PlaceTerminalBlocks { stage: Stage::Strip, first: None })))
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Stage {
    Strip,
    /// The terminal type.
    Type,
    /// The level of a multi-level type.
    Level,
    /// The number of the first terminal (Enter: the next free one).
    Position,
    Place,
}

// The Type prompt's keywords are the types' words.

struct PlaceTerminalBlocks {
    stage: Stage,
    /// The first end of the line across the wires.
    first: Option<Pt>,
}

/// The answers that start a new strip.
const NEW_STRIP: [&str; 2] = ["new", "n"];

/// The choice as it is now.
fn choice(s: &Session) -> Choice {
    read(s, |p, _| Ok(p.defaults.terminals.clone())).unwrap_or_default()
}

/// Change the choice.
fn choose(s: &mut Session, f: impl FnOnce(&mut Choice)) -> R<()> {
    on_project(s, |p, _, _| {
        f(&mut p.defaults.terminals);
        Ok(())
    })
}

/// Where a click at the cursor puts one terminal.
struct Spot {
    at: Pt,
    /// The wire it lands on.
    on: Option<OnRoute>,
    /// The strip terminal that is there already.
    taken: Option<ConnectionPointId>,
}

impl Spot {
    fn of(s: &Session, p: &Project, page: PageId, at: Pt) -> Spot {
        let doc = p.ledger.document();
        let near = pick_radius(s).unwrap_or(0.0).max(on_wire(doc));
        let at = route_at(doc, page, at, near, None).map_or(at, |on| on.at);
        Spot { at, on: landing_point(doc, page, at), taken: ecad_electrical::connectors::strip_connection_point_at(doc, page, at) }
    }
}

/// `terminalblocks` with the tag typed for the new strip it makes. The command itself gives a new strip the next free tag.
struct NewStrip;

#[derive(Serialize, Deserialize, JsonSchema)]
struct NewStripParams {
    tag: String,
    row: TerminalBlocksParams,
}

impl Declared for NewStrip {
    type Params = NewStripParams;
    type Answer = TerminalBlocksReply;
    const ID: &'static str = TerminalBlocks::ID;
    const TITLE: &'static str = TerminalBlocks::TITLE;
    const PAGES: Pages = TerminalBlocks::PAGES;
    const ACCESS: Access = TerminalBlocks::ACCESS;
    const IO: Io = TerminalBlocks::IO;
    const STATE: State = TerminalBlocks::STATE;
    const REPLY: fn() -> Value = schema::<TerminalBlocksReply>;
    fn check(_: &NewStripParams) -> Result<(), CmdError> {
        Ok(())
    }
    fn run(p: NewStripParams, cx: &mut Cx<'_>) -> Result<Outcome<TerminalBlocksReply>, CmdError> {
        let (held, tag) = ecad_electrical::devices::commands::place::strip_target(cx.doc, None, Some(&p.tag))?;
        place_blocks::place(TerminalBlocksParams { strip: held, ..p.row }, tag, cx)
    }
}

impl PlaceTerminalBlocks {
    fn choose_strip(&mut self, s: &mut Session, text: &str) -> R<()> {
        let t = text.trim();
        // `PE` at the strip prompt is a shortcut: a PE terminal, no type prompt.
        if t.eq_ignore_ascii_case("pe") {
            self.stage = Stage::Place;
            return choose(s, |c| c.take_type(tt::pe()));
        }
        let strip = if NEW_STRIP.iter().any(|w| t.eq_ignore_ascii_case(w)) {
            Onto::New(None)
        } else {
            // A tag no device has makes a new strip only when it is written as a tag.
            let found = read(s, |p, _| Choice::read_strip(p.ledger.document(), t).map_err(ProjectError::from))
                .ok()
                .filter(|onto| matches!(onto, Onto::Strip(_)) || t.starts_with('-'));
            found
                .ok_or_else(|| other(format!("No terminal strip \"{t}\". Press Enter for {}, type New, or a strip's tag.", self.default_words(s))))?
        };
        self.stage = Stage::Type;
        choose(s, |c| {
            c.strip = strip;
            c.position = None;
        })
    }

    fn choose_type(&mut self, s: &mut Session, text: &str) -> R<()> {
        let found = read(s, |p, _| {
            let doc = p.ledger.document();
            Ok(tt::by_word(doc, text).ok_or_else(|| format!("No terminal type \"{}\". Type one of {}.", text.trim(), tt::words(doc).join(", "))))
        });
        let t = found.map_err(other)?.map_err(other)?;
        self.stage = if t.multi() {
            Stage::Level
        } else if t.passes_through() {
            Stage::Place
        } else {
            Stage::Position
        };
        choose(s, |c| c.take_type(t))
    }

    fn choose_level(&mut self, s: &mut Session, text: &str) -> R<()> {
        let level = read(s, |p, _| {
            let (doc, c) = (p.ledger.document(), &p.defaults.terminals);
            ecad_electrical::terminal_strips::commands::terminal_strips::level_word(doc, c.on(doc), c.block_type(doc), text)
                .map_err(ProjectError::from)
        })
        .map_err(other)?;
        self.stage = if level.is_some() { Stage::Position } else { Stage::Place };
        choose(s, |c| c.level = level)
    }

    fn choose_position(&mut self, s: &mut Session, text: &str) -> R<()> {
        let position = tt::position_typed(text).map_err(|e| other(e.to_string()))?;
        self.stage = Stage::Place;
        choose(s, |c| c.position = Some(position))
    }

    fn default_words(&self, s: &Session) -> String {
        read(s, |p, _| {
            let c = &p.defaults.terminals;
            Ok(if c.on(p.ledger.document()).is_some() || c.typed_tag().is_some() { c.tag(p) } else { "a new strip".into() })
        })
        .unwrap_or_default()
    }

    /// The first end of the line; none while one terminal is placed at a click.
    fn begun(&self, c: &Choice) -> Option<Pt> {
        self.first.filter(|_| c.across)
    }

    /// The crossings of `from → to` the JSON form would land on, and a line of text.
    fn draw(&self, s: &Session, from: Pt, to: Pt) -> Option<(Vec<(Pt, String)>, String, bool)> {
        read(s, |p, page| {
            if from.near(to, p.tolerance) {
                return Ok(None);
            }
            let (doc, c) = (p.ledger.document(), &p.defaults.terminals);
            let found = ecad_electrical::cables::slash::crossings(doc, page, from, to, p.tolerance);
            let n = found.members.len();
            if n > MAX_FENCE {
                return Ok(Some((Vec::new(), format!("-> refused: {n} wires, at most {MAX_FENCE}"), true)));
            }
            if n == 0 {
                return Ok(Some((Vec::new(), "-> no wires".into(), true)));
            }
            // The label each crossing would get, by the strip's numbering rule.
            let mut chooser = tt::Chooser::new(doc, c.on(doc));
            let mut named = c.position.clone();
            let mut rings: Vec<(Pt, String)> = Vec::new();
            for m in found.members.iter().take(MAX_FENCE) {
                let Ok(pos) = chooser.choose(doc, c.block_type(doc), c.level, named.take().as_deref()) else { break };
                rings.push((m.at, c.label(doc, &pos)));
            }
            let words = if n == 1 { "1 wire".to_string() } else { format!("{n} wires") };
            Ok(Some((rings, format!("-> {words}"), false)))
        })
        .ok()
        .flatten()
    }

    /// Terminals on the wires the line crosses.
    fn row(&self, s: &mut Session, from: Pt, to: Pt) -> R<()> {
        let c = choice(s);
        let on = read(s, |p, _| Ok(c.on(p.ledger.document()))).map_err(other)?;
        let row = TerminalBlocksParams {
            strip: on,
            pe: None,
            ty: Some(tt::TypeWord::of(c.ty)),
            level: Some(c.level.map_or_else(|| "All".to_string(), |n| n.to_string())),
            position: c.position.clone(),
            from: Point(from),
            to: Point(to),
        };
        let r = match c.typed_tag().filter(|_| on.is_none()) {
            None => commit_of::<TerminalBlocks>(s, &row)?,
            Some(tag) => {
                let params = serde_json::to_value(NewStripParams { tag: tag.into(), row }).map_err(|e| other(e.to_string()))?;
                let r = crate::generic::run::<NewStrip>(s, &params)?;
                serde_json::from_value(r).map_err(|e| other(e.to_string()))?
            }
        };
        choose(s, |c| {
            c.strip = Onto::Strip(r.strip);
            c.position = None;
        })
    }

    /// One terminal at `at`, on the wire there if there is one.
    fn one(&self, s: &mut Session, at: Pt) -> R<()> {
        let c = choice(s);
        let (spot, on, taken) = read(s, |p, page| {
            let (doc, spot) = (p.ledger.document(), Spot::of(s, p, page, at));
            let taken = spot.taken.map(|x| connection_point_words(doc, x));
            Ok((spot, c.on(doc), taken))
        })
        .map_err(other)?;
        if let Some(there) = taken {
            return Err(other(format!("{there} is already there. Click elsewhere on the wire.")));
        }
        let params = PlaceParams {
            device: on.map(|c| c.hex()),
            tag: c.typed_tag().filter(|_| on.is_none()).map(str::to_string),
            position: c.position.clone(),
            join_in_line: read(s, |p, _| Ok(p.display.join_in_line)).ok().flatten(),
            ..PlaceParams::at(spot.at)
        };
        let r = place_level(s, &params, c.starter(), spot.at, Degrees::default(), false).map_err(|e| other(e.to_string()))?;
        on_project(s, |p, _, _| {
            p.defaults.terminals.placed(p.ledger.document(), r.device, &r.position);
            Ok(())
        })
    }

    fn click(&mut self, s: &mut Session, q: Pt) -> R<Step> {
        self.stage = Stage::Place;
        let c = choice(s);
        if !c.across {
            self.first = None;
            self.one(s, q)?;
            return Ok(Step::Continue);
        }
        match self.first {
            None => {
                self.first = Some(q);
                Ok(Step::Continue)
            }
            Some(a) if a.near(q, 1e-9) => Ok(Step::Continue),
            Some(a) => {
                self.row(s, a, q)?;
                Ok(Step::Done)
            }
        }
    }

    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        match (self.stage, i) {
            (_, Input::Point(p)) => {
                if !in_range(p) {
                    return Err(other(OUT_OF_RANGE));
                }
                return self.click(s, pt(p));
            }
            (Stage::Strip, Input::Enter) => self.stage = Stage::Type,
            (Stage::Strip, Input::Keyword(k) | Input::Text(k)) => self.choose_strip(s, &k)?,
            (Stage::Type, Input::Enter) => {
                let now = choice(s).ty.key_word();
                self.choose_type(s, now)?;
            }
            (Stage::Type, Input::Keyword(k) | Input::Text(k)) => self.choose_type(s, &k)?,
            (Stage::Level, Input::Enter) => self.stage = Stage::Position,
            (Stage::Level, Input::Keyword(k) | Input::Text(k)) => self.choose_level(s, &k)?,
            (Stage::Position, Input::Enter) => self.stage = Stage::Place,
            (Stage::Position, Input::Keyword(k) | Input::Text(k)) => self.choose_position(s, &k)?,
            (Stage::Place, Input::Enter) => return Ok(Step::Done),
            (Stage::Place, Input::Text(t)) => return Err(not_a_point(&t)),
            _ => {}
        }
        Ok(Step::Continue)
    }

    /// The symbol of one terminal at the cursor, with where it stands and its number.
    fn shown(&self, s: &Session, cursor: Vec2) -> Option<(Vec<EntityKind>, Pt, String)> {
        read(s, |p, page| {
            let (doc, c) = (p.ledger.document(), &p.defaults.terminals);
            let spot = Spot::of(s, p, page, pt(cursor));
            let Some(symbol) = tt::symbol(doc, c.block_type(doc), c.level) else { return Ok(None) };
            let upright = Placement { origin: spot.at, rotation: Radians(0.0), mirror: false, scale: ecad_electrical::symbols::drawn_scale(doc) };
            let placement = spot.on.map_or(upright, |on| on_the_wire(doc, c.starter(), &on, upright).0);
            let shapes = symbol.graphics.iter().filter_map(|g| ecad_model::geometry::geom::placed(g, &placement));
            let label = c.next(doc).map(|n| c.label(doc, &n)).unwrap_or_default();
            Ok(Some((shapes.map(|g| crate::convert::kind_for_primitive(&g)).collect(), spot.at, label)))
        })
        .ok()
        .flatten()
    }
}

impl Interactive for PlaceTerminalBlocks {
    fn name(&self) -> &'static str {
        "TERMINAL_BLOCKS"
    }
    /// The strip and the type start as they were last used.
    fn begin(&mut self, s: &mut Session) -> R<Step> {
        on_project(s, |p, _, _| {
            let (strip, ty) = placed_last(p);
            let c = &mut p.defaults.terminals;
            if let Some(strip) = strip {
                c.strip = Onto::Strip(strip);
            }
            c.take_type(ty.unwrap_or(c.ty));
            Ok(())
        })?;
        Ok(Step::Continue)
    }
    fn prompt(&self, s: &Session) -> Prompt {
        let c = choice(s);
        let first = self.begun(&c);
        let at = |mut p: Prompt| {
            p.on_grid = !c.across;
            p.base = first.map(v2);
            p
        };
        // A bare number is a level's or a terminal's, never a distance.
        let word = Accept { point: true, number: false, text: true, select: false, enter: true };
        let number = Accept { number: true, ..word };
        at(match self.stage {
            _ if first.is_some() => Prompt::new("Second point", Accept::POINT),
            Stage::Strip => {
                let ask = if c.across { "Strip, or first point of the line across the wires" } else { "Strip, or click where the terminal goes" };
                Prompt::new(ask, word).kw(&["New", "PE"]).default(self.default_words(s))
            }
            Stage::Type => {
                let types = read(s, |p, _| {
                    let doc = p.ledger.document();
                    Ok(tt::words(doc).into_iter().zip(tt::types(doc).iter().map(|t| t.name)).collect::<Vec<_>>())
                });
                let names = types.unwrap_or_default();
                let words: Vec<&str> = names.iter().map(|(w, _)| *w).collect();
                let now = if c.ty.offer.is_empty() { "Feedthrough" } else { c.ty.offer };
                Prompt::new("Type, or click on the page", word).kw(&words).named(&names).default(now)
            }
            Stage::Level => {
                let names = read(s, |p, _| {
                    let doc = p.ledger.document();
                    Ok(c.on(doc).map_or_else(|| c.block_type(doc).builtin_level_names(), |strip| tt::level_names(doc, strip, c.block_type(doc))))
                });
                let names = names.unwrap_or_default();
                let words: Vec<&str> = names.iter().map(String::as_str).chain(["All"]).collect();
                Prompt::new("Level, or click on the page", number)
                    .kw(&words)
                    .named(&[("All", "Whole terminal")])
                    .default(words.first().copied().unwrap_or("All"))
            }
            Stage::Position => Prompt::new("Number, or click on the page", number).default("next free"),
            Stage::Place if c.across => Prompt::new("First point of the line across the wires", Accept::POINT),
            Stage::Place => Prompt::new("Click where the terminal goes", Accept::POINT),
        })
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, "terminalblocks", |s| self.step(s, i))
    }
    /// The line so far, or the terminal at the cursor.
    fn preview(&self, s: &Session, cursor: Vec2) -> Vec<EntityKind> {
        let c = choice(s);
        if !in_range(cursor) {
            return Vec::new();
        }
        match self.begun(&c) {
            Some(a) => vec![line_kind(a, pt(cursor))],
            None if c.across => Vec::new(),
            None => self.shown(s, cursor).map(|(symbol, ..)| symbol).unwrap_or_default(),
        }
    }
    /// What a click would place.
    fn says(&self, s: &Session, cursor: Vec2) -> Option<Says> {
        let c = choice(s);
        if !in_range(cursor) {
            return None;
        }
        if c.across {
            return self.draw(s, self.begun(&c)?, pt(cursor)).map(|(_, text, refused)| Says { text, refused });
        }
        read(s, |p, page| {
            let doc = p.ledger.document();
            let there = Spot::of(s, p, page, pt(cursor)).taken.map(|x| format!("{} is already there", connection_point_words(doc, x)));
            Ok(match there.map_or_else(|| c.next(doc).map_err(|e| e.to_string()), Err) {
                Ok(n) => Says { text: format!("-> {}:{}", c.tag(p), c.label(doc, &n)), refused: false },
                Err(why) => Says { text: format!("-> {why}"), refused: true },
            })
        })
        .ok()
    }
    /// A ring at each terminal, and its label.
    fn preview_objects(&self, s: &Session, cursor: Vec2) -> Vec<Entity> {
        let c = choice(s);
        let Some(px) = pixel(s).filter(|_| in_range(cursor)) else { return Vec::new() };
        let rings = if c.across {
            self.begun(&c).and_then(|a| self.draw(s, a, pt(cursor))).map(|(rings, ..)| rings).unwrap_or_default()
        } else {
            self.shown(s, cursor).map(|(_, at, label)| (at, label)).into_iter().collect()
        };
        let mut out = Vec::new();
        for (at, label) in rings {
            out.push(preview_entity(s, ring_kind(at, RING_PX, px), ATTACHED_ACI));
            out.push(preview_text(s, Pt::new(at.x + 6.0 * px, at.y + 6.0 * px), px, label, ATTACHED_ACI));
        }
        out
    }
}

// ---------------------------------------------------------------- Draw Bridge

/// `bridge`: click a terminal, then another; the chain then continues from the second (Enter
/// ends, New starts a fresh pair). The engine passes no Shift state to forms, so continuing is
/// the default rather than Shift-click.
pub(crate) fn bridge(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    Ok(Box::new(Safe(DrawBridge { first: None })))
}

struct DrawBridge {
    first: Option<(ConnectionPointId, Pt, String)>,
}

impl DrawBridge {
    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        match i {
            Input::Point(p) => {
                if !in_range(p) {
                    return Err(other(OUT_OF_RANGE));
                }
                let Some((t, at, _)) = connection_point_for(s, p) else {
                    return Err(other("No terminal there. Click a terminal of a strip (its ring)."));
                };
                let words = read(s, |p, _| Ok(connection_point_words(p.ledger.document(), t))).unwrap_or_default();
                match self.first.take() {
                    None => {
                        self.first = Some((t, at, words));
                        Ok(Step::Continue)
                    }
                    Some((a, at_a, wa)) => {
                        let r = commit(s, "bridge", &json!({"from": a.hex(), "to": t.hex()}));
                        match r {
                            Ok(_) => {
                                self.first = Some((t, at, words));
                                Ok(Step::Continue)
                            }
                            Err(e) => {
                                self.first = Some((a, at_a, wa));
                                Err(e)
                            }
                        }
                    }
                }
            }
            Input::Keyword(k) if k.eq_ignore_ascii_case("new") => {
                self.first = None;
                Ok(Step::Continue)
            }
            Input::Enter => Ok(Step::Done),
            Input::Text(t) => Err(not_a_point(&t)),
            _ => Ok(Step::Continue),
        }
    }
}

impl Interactive for DrawBridge {
    fn name(&self) -> &'static str {
        "BRIDGE"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        match &self.first {
            None => Prompt::new("Select first terminal", Accept::POINT),
            Some((_, at, w)) => {
                let strip = w.split(':').next().unwrap_or(w);
                Prompt::new(format!("Select second terminal of {strip} (from {w}; Enter ends)"), Accept::POINT).kw(&["New"]).base(v2(*at))
            }
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, "bridge", |s| self.step(s, i))
    }
    /// The bridge as it will be drawn, to the terminal under the cursor (else to the cursor).
    fn preview(&self, s: &Session, cursor: Vec2) -> Vec<EntityKind> {
        let Some((from, a, _)) = &self.first else { return Vec::new() };
        if !in_range(cursor) {
            return Vec::new();
        }
        let b = connection_point_for(s, cursor).map_or((None, pt(cursor)), |(t, at, _)| (Some(t), at));
        let pts = read(s, |p, page| Ok(bridge_line(p.ledger.document(), page, (Some(*from), *a), b))).unwrap_or_default();
        pts.windows(2).filter_map(|w| Some(line_kind(*w.first()?, *w.get(1)?))).collect()
    }
}
