//! The single-line tools, `singlelinesymbol`, `singlelinesupply`, `singlelineway`, `singlelinefeed` and `singlelinebusbar` with no
//! parameters: each draws one kind of thing and goes on until Enter.
//!
//! - **Symbol**: the symbol chosen is on the pointer; a click puts it down for the device chosen.
//! - **Supply** and **way**: the library's symbol is on the pointer; a click puts it down.
//! - **Line**: the first click takes a point of a symbol or a busbar; each click on nothing is a bend; a click on another end draws
//!   it.
//! - **Busbar**: two clicks, level or upright.
//!
//! What the next one says is [`super::next::Choice`], which the tool card sets too.

use ecad_canvas::doc::EntityKind;
use ecad_canvas::geom::Vec2;
use ecad_canvas::{Accept, Input, Interactive, Prompt, Says, Session, Step};
use ecad_electrical::CmdError;
use ecad_electrical::commands::input::{Bounded, OUT_OF_RANGE, Point, TextOrNumber};
use ecad_electrical::devices::commands::place as rules;
use ecad_electrical::devices::tags::tag_words;
use ecad_electrical::single_line::commands as rules_of;
use ecad_electrical::single_line::commands::{
    MAX_BENDS, NO_END, Singlelinebusbar, SinglelinebusbarParams, Singlelinefeed, SinglelinefeedParams, Singlelinesupply, SinglelinesupplyParams,
    Singlelinesymbol, SinglelinesymbolParams, Singlelineway, SinglelinewayParams,
};
use ecad_electrical::single_line::{CONDUCTORS, SUPPLY_SYMBOL, WAY_SYMBOL, end_near, path_through, points_of, read_conductors, squared, symbols_on};
use ecad_model::geometry::units::{Degrees, Radians};
use ecad_model::{Document, Placement, Pt};

use super::next::{CableChosen, Choice, DeviceChosen, offered};
use crate::pointer::pick::{can_start, in_range, pixel, pt, read};
use crate::pointer::preview::{CONNECTION_POINT_RING_PX, RING_PX, line_kind, ring_kind};
use crate::properties::forms::{R, Safe, commit_of, not_a_point, other, safely};

const SYMBOL: &str = "Symbol";
const DEVICE: &str = "Device";
const NEW_DEVICE: &str = "NewDevice";
const TURN: &str = "Turn";
const CABLE: &str = "Cable";
const NEW_CABLE: &str = "NewCable";
const TYPE: &str = "Type";
const FEED: &str = "Feed";
const PICKED: &str = "Conductors";
const NAME: &str = "Name";
const SUPPLY: &str = "Supply";
const RATED: &str = "Rated";
const POWER: &str = "Power";
const CURRENT: &str = "Current";
const SPARE: &str = "Spare";
/// What a person reads for the options said in more than their word.
const NAMES: [(&str, &str); 5] =
    [(NEW_DEVICE, "New device"), (NEW_CABLE, "New cable"), (TYPE, "Cable type"), (FEED, "No cable"), (RATED, "Rated current")];

/// How near a click takes an end, screen pixels.
const NEAR_PX: f64 = 12.0;

/// What the tool draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Draws {
    Symbol,
    Supply,
    Way,
    Line,
    Busbar,
}

impl Draws {
    fn id(self) -> &'static str {
        match self {
            Draws::Symbol => "singlelinesymbol",
            Draws::Supply => "singlelinesupply",
            Draws::Way => "singlelineway",
            Draws::Line => "singlelinefeed",
            Draws::Busbar => "singlelinebusbar",
        }
    }
}

/// What the tool asks besides places.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Asks {
    Symbol,
    Device,
    NewDevice,
    Cable,
    NewCable,
    Type,
    Conductors,
    Name,
    Supply,
    Rated,
    Power,
    Current,
}

struct Tool {
    draws: Draws,
    asks: Option<Asks>,
    /// The places clicked so far.
    clicked: Vec<Pt>,
}

fn start(s: &Session, draws: Draws) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    read(s, |p, page| match ecad_electrical::single_line::is_page(p.ledger.document(), page) {
        true => Ok(()),
        false => Err(crate::ProjectError::refused(ecad_electrical::single_line::commands::NOT_THE_PAGE)),
    })
    .map_err(other)?;
    Ok(Box::new(Safe(Tool { draws, asks: None, clicked: Vec::new() })))
}

pub(crate) fn symbol(s: &Session) -> R<Box<dyn Interactive>> {
    start(s, Draws::Symbol)
}

pub(crate) fn supply(s: &Session) -> R<Box<dyn Interactive>> {
    start(s, Draws::Supply)
}

pub(crate) fn way(s: &Session) -> R<Box<dyn Interactive>> {
    start(s, Draws::Way)
}

pub(crate) fn line(s: &Session) -> R<Box<dyn Interactive>> {
    start(s, Draws::Line)
}

pub(crate) fn busbar(s: &Session) -> R<Box<dyn Interactive>> {
    start(s, Draws::Busbar)
}

/// `f` on the tool's choice.
fn choice<T>(s: &mut Session, f: impl FnOnce(&mut Choice, &Document) -> Result<T, CmdError>) -> R<T> {
    crate::commands::in_project(s, |p, _, _| f(&mut p.defaults.single_line, p.ledger.document())).map_err(other)
}

fn chosen(s: &Session) -> R<Choice> {
    read(s, |p, _| Ok(p.defaults.single_line.clone())).map_err(other)
}

/// The end a click at `at` takes, with where it is.
fn end_at(s: &Session, at: Pt) -> Option<Pt> {
    let near = NEAR_PX * pixel(s)?;
    read(s, |p, page| Ok(end_near(p.ledger.document(), page, at, near).map(|(_, at)| at))).ok().flatten()
}

impl Tool {
    fn place_symbol(&self, s: &mut Session, at: Pt) -> R<()> {
        let c = chosen(s)?;
        let symbol = c.symbol.ok_or_else(|| other("No single-line symbols here: open a library that has them."))?;
        let (device, tag) = match c.device {
            DeviceChosen::New(tag) => (None, Some(tag).filter(|t| !t.trim().is_empty())),
            DeviceChosen::Of(Some(d)) => (Some(d.hex()), None),
            DeviceChosen::Of(None) => return Err(other("Choose the device this symbol stands for, or a new one.")),
        };
        let rotation = (c.turns > 0).then(|| Degrees(90.0 * f64::from(c.turns)));
        let params = SinglelinesymbolParams { symbol, at: Point(at), rotation, mirror: None, device, tag, page: None };
        commit_of::<Singlelinesymbol>(s, &params)?;
        // A library's symbol is the project's from now on; one of ECAD's own keeps its key.
        crate::commands::in_project(s, |p, _, _| {
            let name = params.symbol.clone();
            let own = ecad_electrical::symbols::catalogue::by_key(&name).is_some();
            if let Ok((Some(id), _)) = super::commands::symbol_named(p, &name)
                && !own
            {
                p.defaults.single_line.symbol = Some(id.hex());
            }
            p.defaults.single_line.used();
            Ok::<_, CmdError>(())
        })
        .map_err(other)
    }

    /// Puts down the supply or a way at `at`.
    fn place_end(&self, s: &mut Session, at: Pt) -> R<()> {
        let c = chosen(s)?;
        let name = c.name_said();
        if self.draws == Draws::Supply {
            commit_of::<Singlelinesupply>(s, &SinglelinesupplyParams { at: Point(at), name, fault_level: None, symbol: None, page: None })?;
        } else {
            let (power, current) = c.way_said();
            let (power, current) = (power.map(TextOrNumber::Text), current.map(TextOrNumber::Text));
            let spare = c.spare.then_some(true);
            commit_of::<Singlelineway>(s, &SinglelinewayParams { at: Point(at), name, power, current, spare, symbol: None, page: None })?;
        }
        choice(s, |c, _| {
            c.used();
            Ok(())
        })
    }

    fn draw_line(&mut self, s: &mut Session, to: Pt) -> R<()> {
        let c = chosen(s)?;
        let Some((from, via)) = self.clicked.split_first() else { return Ok(()) };
        let cable = match &c.cable {
            CableChosen::Of(None) => return Err(other("Choose the cable this line stands for, a new one, or no cable.")),
            CableChosen::Of(k) => k.map(|k| k.hex()),
            CableChosen::New { .. } | CableChosen::Feed => None,
        };
        let via: Vec<Point> = via.iter().copied().map(Point).collect();
        let params = SinglelinefeedParams {
            from: Point(*from),
            to: Point(to),
            via: (!via.is_empty()).then_some(Bounded(via)),
            cable,
            new_cable: c.new_cable(),
            conductors: c.conductors.map(ecad_electrical::single_line::conductor_words),
            page: None,
        };
        commit_of::<Singlelinefeed>(s, &params)?;
        self.clicked.clear();
        choice(s, |c, _| {
            c.used();
            Ok(())
        })
    }

    fn draw_busbar(&mut self, s: &mut Session, from: Pt, to: Pt) -> R<()> {
        let c = chosen(s)?;
        let (name, (supply, rated)) = (c.name_said(), c.busbar_said());
        let rated_current = rated.map(TextOrNumber::Text);
        let params = SinglelinebusbarParams { from: Point(from), to: Point(squared(from, to)), name, supply, rated_current, page: None };
        commit_of::<Singlelinebusbar>(s, &params)?;
        self.clicked.clear();
        choice(s, |c, _| {
            c.used();
            Ok(())
        })
    }

    fn click(&mut self, s: &mut Session, at: Pt) -> R<Step> {
        match self.draws {
            Draws::Symbol => self.place_symbol(s, at)?,
            Draws::Supply | Draws::Way => self.place_end(s, at)?,
            Draws::Line => match (end_at(s, at), self.clicked.is_empty()) {
                (Some(end), true) => self.clicked.push(end),
                (None, true) => return Err(other(NO_END)),
                (Some(end), false) => self.draw_line(s, end)?,
                (None, false) if self.clicked.len() > MAX_BENDS => return Err(other("That line has no room for more bends.")),
                (None, false) => self.clicked.push(at),
            },
            Draws::Busbar => match self.clicked.first().copied() {
                None => self.clicked.push(at),
                Some(from) => self.draw_busbar(s, from, at)?,
            },
        }
        Ok(Step::Continue)
    }

    fn option(&mut self, s: &mut Session, k: &str) -> R<Step> {
        let asks = match (self.draws, k) {
            (Draws::Symbol, SYMBOL) => Asks::Symbol,
            (Draws::Symbol, DEVICE) => Asks::Device,
            (Draws::Symbol, NEW_DEVICE) => Asks::NewDevice,
            (Draws::Symbol, TURN) => {
                choice(s, |c, _| {
                    c.turns = (c.turns + 1) % 4;
                    Ok(())
                })?;
                return Ok(Step::Continue);
            }
            (Draws::Line, CABLE) => Asks::Cable,
            (Draws::Line, NEW_CABLE) => Asks::NewCable,
            (Draws::Line, TYPE) => Asks::Type,
            (Draws::Line, PICKED) => Asks::Conductors,
            (Draws::Line, FEED) => {
                choice(s, |c, _| {
                    c.cable = CableChosen::Feed;
                    Ok(())
                })?;
                return Ok(Step::Continue);
            }
            (Draws::Supply | Draws::Way | Draws::Busbar, NAME) => Asks::Name,
            (Draws::Busbar, SUPPLY) => Asks::Supply,
            (Draws::Busbar, RATED) => Asks::Rated,
            (Draws::Way, POWER) => Asks::Power,
            (Draws::Way, CURRENT) => Asks::Current,
            (Draws::Way, SPARE) => {
                choice(s, |c, _| {
                    c.spare = !c.spare;
                    Ok(())
                })?;
                return Ok(Step::Continue);
            }
            _ => return Err(not_a_point(k)),
        };
        self.asks = Some(asks);
        Ok(Step::Continue)
    }

    fn answer(&mut self, s: &mut Session, asks: Asks, text: &str) -> R<Step> {
        let text = text.trim();
        if asks == Asks::Symbol {
            crate::commands::in_project(s, |p, _, _| {
                let all = offered(p);
                let named = all.iter().find(|o| o.name.eq_ignore_ascii_case(text) || o.key == text);
                let key = match named {
                    Some(o) => o.key.clone(),
                    None => super::commands::symbol_named(p, text).map(|(id, _)| id.map_or_else(|| text.to_string(), |id| id.hex()))?,
                };
                p.defaults.single_line.symbol = Some(key);
                Ok::<_, CmdError>(())
            })
            .map_err(other)?;
        } else {
            choice(s, |c, doc| {
                let typed = text.to_string();
                match asks {
                    Asks::Symbol => {}
                    Asks::Device => match rules::project_target(doc, None, Some(text))?.0 {
                        Some(d) => c.device = DeviceChosen::Of(Some(d)),
                        None => return Err(CmdError::refused(format!("No device is tagged {text}."))),
                    },
                    Asks::NewDevice => c.device = DeviceChosen::New(typed),
                    Asks::Cable => c.cable = CableChosen::Of(Some(ecad_electrical::cables::commands::cables::cable_named(doc, text)?)),
                    Asks::NewCable | Asks::Type => {
                        let (was_tag, was_type, length) = match std::mem::replace(&mut c.cable, CableChosen::Feed) {
                            CableChosen::New { tag, cable_type, length } => (tag, cable_type, length),
                            CableChosen::Of(_) | CableChosen::Feed => Default::default(),
                        };
                        let (tag, cable_type) = if asks == Asks::Type { (was_tag, typed) } else { (typed, was_type) };
                        c.cable = CableChosen::New { tag, cable_type, length };
                    }
                    Asks::Conductors => c.conductors = Some(read_conductors(text)?),
                    Asks::Name => c.name = typed,
                    Asks::Supply => {
                        rules_of::busbar(None, Some(text), None)?;
                        c.supply = typed;
                    }
                    Asks::Rated => {
                        rules_of::busbar(None, None, Some(text))?;
                        c.rated = typed;
                    }
                    Asks::Power => {
                        rules_of::way(None, Some(text), None, false)?;
                        c.power = typed;
                    }
                    Asks::Current => {
                        rules_of::way(None, None, Some(text), false)?;
                        c.current = typed;
                    }
                }
                Ok(())
            })?;
        }
        self.asks = None;
        Ok(Step::Continue)
    }

    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        match (i, self.asks) {
            (Input::Keyword(t) | Input::Text(t), Some(asks)) => self.answer(s, asks, &t),
            (Input::Keyword(k), None) => self.option(s, &k),
            (Input::Text(t), None) => Err(not_a_point(&t)),
            (Input::Point(p), None) if in_range(p) => self.click(s, pt(p)),
            (Input::Point(_), None) => Err(other(OUT_OF_RANGE)),
            (Input::Enter, None) => Ok(Step::Done),
            // Nothing typed: as it was.
            (Input::Enter, Some(_)) => {
                self.asks = None;
                Ok(Step::Continue)
            }
            _ => Ok(Step::Continue),
        }
    }

    /// What a question is answered with.
    fn answers(&self, s: &Session, asks: Asks) -> Vec<String> {
        read(s, |p, page| {
            let doc = p.ledger.document();
            Ok(match asks {
                Asks::Symbol => offered(p).into_iter().map(|o| o.name).collect(),
                Asks::Device => doc.devices().keys().map(|d| tag_words(doc, *d)).collect(),
                Asks::Cable => ecad_electrical::cables::commands::cables::picker(doc, page).into_iter().map(|c| c.tag).collect(),
                Asks::Type => {
                    ecad_model::registry::styles::rows(doc, &ecad_electrical::styles::cable::CATALOGUE).into_iter().map(|r| r.name).collect()
                }
                Asks::Conductors => CONDUCTORS.iter().map(|(w, _)| (*w).to_string()).collect(),
                Asks::NewDevice | Asks::NewCable | Asks::Name | Asks::Supply | Asks::Rated | Asks::Power | Asks::Current => Vec::new(),
            })
        })
        .unwrap_or_default()
    }

    /// The symbol chosen with its insertion point at `at`, and the points lines end on.
    fn symbol_ghost(&self, s: &Session, at: Pt, px: f64) -> Option<Vec<EntityKind>> {
        read(s, |p, _| {
            let c = &p.defaults.single_line;
            let (key, turns) = match self.draws {
                Draws::Supply => (super::commands::ready_made(p, SUPPLY_SYMBOL).ok(), 0),
                Draws::Way => (super::commands::ready_made(p, WAY_SYMBOL).ok(), 0),
                Draws::Symbol | Draws::Line | Draws::Busbar => (c.symbol.clone(), c.turns),
            };
            let Some(key) = key else { return Ok(None) };
            let Ok((_, def)) = super::commands::symbol_named(p, &key) else { return Ok(None) };
            let pl = Placement { origin: at, rotation: Radians::from(Degrees(90.0 * f64::from(turns))), mirror: false, scale: 1.0 };
            let drawn = ecad_electrical::symbols::catalogue::on_page(&def).iter().filter_map(|g| ecad_model::geometry::geom::placed(g, &pl));
            let mut out: Vec<EntityKind> = drawn.map(|g| crate::convert::kind_for_primitive(&g)).collect();
            out.extend(def.connection_points.iter().map(|t| ring_kind(pl.apply(t.at), CONNECTION_POINT_RING_PX, px)));
            Ok(Some(out))
        })
        .ok()
        .flatten()
    }

    fn line_ghost(&self, s: &Session, at: Pt, px: f64) -> Vec<EntityKind> {
        let end = end_at(s, at);
        let mut out = Vec::new();
        if let Some(end) = end {
            out.push(ring_kind(end, RING_PX, px));
        }
        if self.clicked.is_empty() {
            // Where a line can start.
            let rings = |p: &crate::Project, page| {
                let doc = p.ledger.document();
                symbols_on(doc, page).flat_map(|x| points_of(doc, &x).map(|(_, at)| at).collect::<Vec<_>>()).collect::<Vec<Pt>>()
            };
            let all = read(s, |p, page| Ok(rings(p, page))).unwrap_or_default();
            out.extend(all.into_iter().map(|at| ring_kind(at, CONNECTION_POINT_RING_PX, px)));
            return out;
        }
        let through: Vec<Pt> = self.clicked.iter().copied().chain([end.unwrap_or(at)]).collect();
        let path = path_through(&through);
        out.extend(path.iter().zip(path.iter().skip(1)).map(|(a, b)| line_kind(*a, *b)));
        out
    }
}

impl Interactive for Tool {
    fn name(&self) -> &'static str {
        match self.draws {
            Draws::Symbol => "SINGLE-LINE SYMBOL",
            Draws::Supply => "SINGLE-LINE SUPPLY",
            Draws::Way => "SINGLE-LINE WAY",
            Draws::Line => "SINGLE-LINE FEED",
            Draws::Busbar => "SINGLE-LINE BUSBAR",
        }
    }
    fn begin(&mut self, s: &mut Session) -> R<Step> {
        crate::commands::in_project(s, |p, _, _| {
            let all = offered(p);
            p.defaults.single_line.follow(p.ledger.document(), &all);
            Ok::<_, CmdError>(())
        })
        .map_err(other)?;
        Ok(Step::Continue)
    }
    fn prompt(&self, s: &Session) -> Prompt {
        let place = |m: &str, k: &[&'static str]| Prompt::new(m, Accept::POINT).kw(k).named(&NAMES).on_grid();
        let Some(asks) = self.asks else {
            return match (self.draws, self.clicked.is_empty()) {
                (Draws::Symbol, _) => place("Specify where the symbol goes", &[SYMBOL, DEVICE, NEW_DEVICE, TURN]),
                (Draws::Supply, _) => place("Specify where the supply goes", &[NAME]),
                (Draws::Way, _) => place("Specify where the way goes", &[NAME, POWER, CURRENT, SPARE]),
                (Draws::Line, true) => place("Specify a symbol's point or a busbar to start from", &[CABLE, NEW_CABLE, TYPE, FEED, PICKED]),
                (Draws::Line, false) => place("Specify the other end, or a bend", &[CABLE, NEW_CABLE, TYPE, FEED, PICKED]),
                (Draws::Busbar, true) => place("Specify the start of the busbar", &[NAME, SUPPLY, RATED]),
                (Draws::Busbar, false) => place("Specify the end of the busbar", &[NAME, SUPPLY, RATED]),
            };
        };
        let words = match asks {
            Asks::Symbol => "Single-line symbol",
            Asks::Device => "Device it stands for",
            Asks::NewDevice => "Tag of the new device (blank: the next)",
            Asks::Cable => "Cable it stands for",
            Asks::NewCable => "Tag of the new cable (blank: the next)",
            Asks::Type => "Cable type",
            Asks::Conductors => "Conductors, such as 3+N+PE",
            Asks::Name => match self.draws {
                Draws::Supply => "Name of the supply",
                Draws::Way => "What the way goes to",
                Draws::Symbol | Draws::Line | Draws::Busbar => "Name of the busbar",
            },
            Asks::Rated => "Rated current of the busbar, such as 250 A",
            Asks::Power => "Rated power, such as 15 kW",
            Asks::Current => "Rated current, such as 32 A",
            Asks::Supply => "Supply, such as 400/230 V 3~ 50 Hz",
        };
        let text = Accept { point: false, number: false, text: true, select: false, enter: true };
        Prompt::new(words, text).offer(self.answers(s, asks))
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, self.draws.id(), |s| self.step(s, i))
    }
    /// Escape goes back from a question, and takes back the last place clicked.
    fn takes_back(&self, _s: &Session) -> bool {
        self.asks.is_some() || !self.clicked.is_empty()
    }
    fn back(&mut self, _s: &mut Session) {
        if self.asks.take().is_none() {
            self.clicked.pop();
        }
    }
    fn preview(&self, s: &Session, cursor: Vec2) -> Vec<EntityKind> {
        let Some(px) = pixel(s).filter(|_| self.asks.is_none() && in_range(cursor)) else { return Vec::new() };
        let at = pt(cursor);
        match self.draws {
            Draws::Symbol | Draws::Supply | Draws::Way => self.symbol_ghost(s, at, px).unwrap_or_default(),
            Draws::Line => self.line_ghost(s, at, px),
            Draws::Busbar => self.clicked.first().map(|a| line_kind(*a, squared(*a, at))).into_iter().collect(),
        }
    }
    fn says(&self, s: &Session, cursor: Vec2) -> Option<Says> {
        if self.asks.is_some() || !in_range(cursor) {
            return None;
        }
        let c = chosen(s).ok()?;
        let doc_words = |f: &dyn Fn(&Document) -> String| read(s, |p, _| Ok(f(p.ledger.document()))).ok();
        let text = match self.draws {
            Draws::Symbol => match c.device {
                DeviceChosen::Of(Some(d)) => doc_words(&|doc| format!("stands for {}", tag_words(doc, d)))?,
                DeviceChosen::Of(None) => return Some(Says { text: "choose its device".into(), refused: true }),
                DeviceChosen::New(t) if t.trim().is_empty() => "a new device".to_string(),
                DeviceChosen::New(t) => format!("a new device, {}", t.trim()),
            },
            Draws::Line => match c.cable {
                CableChosen::Of(Some(k)) => doc_words(&|doc| ecad_electrical::cables::cable_title(doc, k))?,
                CableChosen::Of(None) => return Some(Says { text: "choose its cable".into(), refused: true }),
                CableChosen::New { .. } => "a new cable".to_string(),
                CableChosen::Feed => "no cable".to_string(),
            },
            Draws::Way if c.spare => "spare".to_string(),
            Draws::Supply | Draws::Way | Draws::Busbar => return None,
        };
        Some(Says { text, refused: false })
    }
}
