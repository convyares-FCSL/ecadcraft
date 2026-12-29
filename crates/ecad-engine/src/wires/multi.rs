//! Multi-wire: several parallel wires drawn in one go, as a command and as a tool.
//!
//! What a set takes at its ends and how it runs is [`ecad_electrical::wires::multi`]'s. The tool's choices (which wires,
//! their spacing, the turn) are the project's session defaults ([`Choice`]), which the window's strip shows and changes
//! while the tool runs.

use ecad_canvas::doc::{Entity, EntityKind};
use ecad_canvas::geom::Vec2;
use ecad_canvas::{Accept, Input, Interactive, Prompt, Says, Session, Step};
use ecad_electrical::CmdError;
use ecad_electrical::commands::input::{Bounded, OUT_OF_RANGE, Point};
use ecad_electrical::commands::run::{Reply, Request};
use ecad_electrical::wires::commands::connect::EndParam;
use ecad_electrical::wires::commands::through::Through;
use ecad_electrical::wires::multi::hold::Look;
use ecad_electrical::wires::multi::plan::{self, Common};
use ecad_electrical::wires::multi::set::{Draft, Drawn};
use ecad_electrical::wires::multi::{Chosen, Hold, MAX_WIRES, Met, Part, Turn, Wires, hold};
use ecad_electrical::wires::placing::route_at;
use ecad_electrical::wires::{ON_WIRE, routes};
use ecad_model::document::sheet::unit_scale;
use ecad_model::{Document, PageId, Pt, RouteId, WireId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::Command;
use crate::commands::{MAX_WIRE_POINTS, in_project, on_project, plain_style};
use crate::pointer::pick::{can_start, connection_point_for, in_range, pick_radius, pixel, pt, read, v2};
use crate::pointer::preview::{ATTACHED_ACI, RING_PX, line_kind, preview_entity, ring_kind};
use crate::project::Project;
use crate::properties::forms::{R, Safe, not_a_point, other, safely};
use crate::wires::commands::{Attached, JoinedEnd};
use crate::wires::in_line::Meets;

// ---------------------------------------------------------------- the choices

/// What Multi-wire draws next.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice {
    pub wires: Wires,
    /// How many wires [`Wires::Other`] is.
    pub other: usize,
    /// The spacing in an empty place, in millimetres; none: the project's.
    pub spacing_mm: Option<f64>,
    pub turn: Turn,
}

impl Default for Choice {
    fn default() -> Self {
        Choice { wires: Wires::default(), other: 8, spacing_mm: None, turn: Turn::default() }
    }
}

impl Choice {
    /// The spacing in an empty place, in the project's length unit.
    pub fn spacing(&self, doc: &Document) -> f64 {
        self.spacing_mm.map_or_else(|| ecad_electrical::defaults::wires::set_spacing(doc), |mm| mm * unit_scale(doc.settings().length_unit))
    }

    /// Sets the spacing, in the project's length unit; anything that is no distance is left out.
    pub fn space(&mut self, doc: &Document, spacing: f64) {
        if spacing.is_finite() && spacing > 0.0 {
            self.spacing_mm = Some(spacing / unit_scale(doc.settings().length_unit));
        }
    }
}

// ---------------------------------------------------------------- multiwire

/// Several parallel wires in one step of undo. `points` is the first wire's route; the others run beside it, below it
/// across the page and to its right up and down. An end on a device's connection point takes that one and the next ones of
/// the device in order, one on a wire a T on it and on the next beside it, and the set takes their spacing. Say which wires
/// with `kind`, or `potentials` (their number and names), or `wires` (their number, the potentials those of what they
/// meet).
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MultiwireParams {
    /// The first wire's route: 2 to 4,096 [x, y] points. Two points not in line are joined by a run clear of the page.
    pub points: Bounded<Point, 2, { MAX_WIRE_POINTS }>,
    /// Which wires; `other` is as many as `wires` says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<Wires>,
    /// How many wires, 2 to 64.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wires: Option<usize>,
    /// Each wire's potential, in order (`null`: that of what it meets).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub potentials: Option<Vec<Option<String>>>,
    /// How far apart they are in an empty place, in the project's length unit (default: the project's `wire.set_spacing`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing: Option<f64>,
    /// How they turn: `lanes`, none crossing (the default), or `first_stays`, the first on the left or on top after it too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn: Option<Turn>,
    /// The turn at each point between the first and the last, where they differ.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turns: Option<Vec<Turn>>,
}

/// One wire of the set.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct SetWire {
    /// Its line.
    pub route: RouteId,
    /// The wire the line carries (none: it connects nothing yet).
    pub wire: Option<WireId>,
    /// The wire's number.
    pub number: Option<String>,
    /// The potential given to it.
    pub potential: Option<String>,
    /// Its corners and ends.
    pub points: Vec<Point>,
    /// Its ends on connection points.
    pub attached: Vec<Attached>,
    /// Its ends on other lines.
    pub joined: Vec<JoinedEnd>,
}

/// What `multiwire` drew.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct MultiwireReply {
    /// The wires, in order.
    pub wires: Vec<SetWire>,
    /// How far the second is from the first.
    pub spacing: f64,
    /// The symbols they run through.
    #[serde(flatten)]
    pub through: Through,
}
impl Reply for MultiwireReply {}

/// `multiwire`: draw several parallel wires.
pub enum Multiwire {}
impl Request for Multiwire {
    const ID: &'static str = "multiwire";
    type Params = MultiwireParams;
    type Reply = MultiwireReply;
}

/// The potentials `params` ask for, one for each wire.
fn asked(doc: &Document, params: &MultiwireParams) -> Result<Vec<Option<String>>, CmdError> {
    let count = params.wires.or(params.potentials.as_ref().map(Vec::len));
    let potentials = match (&params.potentials, params.kind) {
        (Some(p), _) => p.clone(),
        (None, Some(Wires::Other)) | (None, None) => {
            let n = count.ok_or(CmdError::input("Say which wires with kind, potentials or wires."))?;
            vec![None; n]
        }
        (None, Some(kind)) => kind.potentials(doc, 0, &Chosen::new()).map_err(|part| {
            let offers: Vec<String> = part.offers(doc).into_iter().map(|o| o.join(" ")).collect();
            CmdError::refused(format!("The project has several to choose from: {}. Name each wire's with potentials.", offers.join(", ")))
        })?,
    };
    if !(2..=MAX_WIRES).contains(&potentials.len()) || count.is_some_and(|n| n != potentials.len()) {
        return Err(CmdError::input(format!("A set has 2 to {MAX_WIRES} wires, and a potential (or null) for each.")));
    }
    Ok(potentials)
}

impl Command for Multiwire {
    fn run(params: MultiwireParams, s: &mut Session) -> Result<MultiwireReply, CmdError> {
        in_project(s, |p, pg, page| {
            let quiet = crate::wires::commands::quiet_ends(p, page);
            let doc = p.ledger.document();
            let potentials = asked(doc, &params)?;
            let spacing = params.spacing.unwrap_or_else(|| ecad_electrical::defaults::wires::set_spacing(doc));
            if !(spacing.is_finite() && spacing > 0.0) {
                return Err(CmdError::input("The spacing is a distance above 0."));
            }
            let look = Look { wires: potentials.len(), potentials: &potentials, spacing, tolerance: p.tolerance, quiet: &quiet };
            let drawn = along(&Draft::new(doc, page, look), &params);
            if !drawn.sound || drawn.wires.len() != potentials.len() {
                return Err(CmdError::refused("There is no room for the wires to turn there. Nothing was drawn."));
            }
            let given = plan::given(doc, &potentials, [&drawn.start, &drawn.end]);
            let common = Common { page, style: plain_style(p), tolerance: p.tolerance, quiet: &quiet, max_points: MAX_WIRE_POINTS };
            let (mut ops, plans) = plan::plan(doc, &mut p.ids, &common, &drawn.wires, &given)?;
            let through = ecad_electrical::wires::dropped::through(&mut p.ledger, &mut p.ids, page, &ops)?;
            ops.extend(through.ops.iter().cloned());
            p.apply_edit(pg, "multiwire", "Multi-wire", ops)?;
            let doc = p.ledger.document();
            let wires = plans
                .into_iter()
                .zip(given)
                .map(|(plan, potential)| {
                    let wire = plan.wire.filter(|w| doc.wires().contains_key(w)).or_else(|| routes::wire_of_route(doc, plan.route));
                    SetWire {
                        route: plan.route,
                        wire,
                        number: wire.and_then(|w| ecad_electrical::wires::commands::wires::number_of(doc, w)),
                        potential,
                        points: doc.routes().get(&plan.route).map(|r| r.points.iter().copied().map(Point).collect()).unwrap_or_default(),
                        joined: plan.joined.iter().map(|(e, x, how)| JoinedEnd { end: (*e).into(), route: *x, how: *how }).collect(),
                        attached: plan.attached.iter().map(|(e, t)| Attached { end: EndParam::from(*e), connection_point: *t }).collect(),
                    }
                })
                .collect();
            Ok(MultiwireReply { wires, spacing: drawn.spacing, through: ecad_electrical::wires::cut_words::through(doc, &through) })
        })
    }
}

/// The set along the points of `params`.
fn along(draft: &Draft<'_>, params: &MultiwireParams) -> Drawn {
    let turn = params.turn.unwrap_or_default();
    let of = |i: usize| params.turns.as_ref().and_then(|t| t.get(i.checked_sub(1)?).copied()).unwrap_or(turn);
    let points: Vec<Pt> = params.points.0.iter().map(|p| p.0).collect();
    let square = |a: &Pt, b: &Pt| (a.x - b.x).abs() < 1e-9 || (a.y - b.y).abs() < 1e-9;
    if points.windows(2).all(|w| matches!(w, [a, b] if square(a, b))) {
        let turns: Vec<Turn> = (0..points.len()).map(of).collect();
        return draft.draw(&points, &turns, None, turn, true);
    }
    let mut drawn = Drawn { path: points.iter().take(1).copied().collect(), turns: vec![turn], ..Drawn::default() };
    for (i, to) in points.iter().enumerate().skip(1) {
        drawn = draft.draw(&drawn.path, &drawn.turns, Some((*to, *to)), of(i), i + 1 == points.len());
    }
    drawn
}

// ---------------------------------------------------------------- the tool

/// The keyword that turns the corners from here on the other way.
pub const TURN: &str = "Turn";

/// `multiwire`: click the first wire's way; a click on a connection point or on a wire, a double-click or Enter draws the
/// set. Esc and Undo take back the last click; with none left Esc ends the tool.
pub(crate) fn multiwire(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    Ok(Box::new(Safe(Multi::default())))
}

#[derive(Default)]
struct Multi {
    /// The first wire so far, and the turn at each point.
    points: Vec<Pt>,
    turns: Vec<Turn>,
    /// For each point, whether the tool put it in: Undo takes it back with its click.
    corner: Vec<bool>,
    /// Where the last set ended: the second click of a double-click there starts nothing.
    ended: Option<Pt>,
}

/// Where a click goes: the place, whether it is on a connection point, and whether it is on a wire.
#[derive(Clone, Copy)]
struct Target {
    at: Pt,
    point: bool,
    wire: bool,
}

/// The potentials of the wires chosen, or the part a potential has to be picked for.
fn potentials(p: &Project) -> Result<Vec<Option<String>>, Part> {
    let c = &p.defaults.multi;
    c.wires.potentials(p.ledger.document(), c.other, &p.defaults.multi_chosen)
}

/// What is asked before the set can be drawn: which of several potentials a part is.
fn question(s: &Session) -> Option<(Part, Vec<String>)> {
    read(s, |p, _| Ok(potentials(p).err().map(|part| (part, part.offers(p.ledger.document())))))
        .ok()
        .flatten()
        .map(|(part, offers)| (part, offers.into_iter().map(|o| o.join(" ")).collect()))
}

impl Multi {
    fn target(s: &Session, p: Vec2) -> Target {
        if let Some((_, at, _)) = connection_point_for(s, p) {
            return Target { at, point: true, wire: false };
        }
        let near = pick_radius(s).unwrap_or(ON_WIRE).max(ON_WIRE);
        let on = read(s, |proj, page| {
            let (doc, quiet) = (proj.ledger.document(), crate::wires::commands::quiet_ends(proj, page));
            let end = ecad_electrical::wires::joining::open_end_near(doc, page, pt(p), near, &quiet);
            Ok(end.or_else(|| route_at(doc, page, pt(p), near, None).map(|on| on.at)))
        });
        match on.ok().flatten() {
            Some(at) => Target { at, point: false, wire: true },
            None => Target { at: pt(p), point: false, wire: false },
        }
    }

    /// `f` with the set as it is chosen now, on its page.
    fn with<T>(s: &Session, f: impl FnOnce(&Draft<'_>, Turn, &Document) -> T) -> Option<T> {
        read(s, |p, page: PageId| {
            let doc = p.ledger.document();
            let quiet = crate::wires::commands::quiet_ends(p, page);
            let c = &p.defaults.multi;
            let wires = c.wires.count(c.other);
            let potentials = potentials(p).unwrap_or_else(|_| vec![None; wires]);
            let look = Look { wires, potentials: &potentials, spacing: c.spacing(doc), tolerance: p.tolerance, quiet: &quiet };
            Ok(f(&Draft::new(doc, page, look), c.turn, doc))
        })
        .ok()
    }

    /// The set with its next click at `to`.
    fn drawn(&self, s: &Session, to: Target, mouse: Vec2) -> Option<Drawn> {
        Self::with(s, |draft, turn, _| draft.draw(&self.points, &self.turns, Some((to.at, pt(mouse))), turn, to.point || to.wire))
    }

    fn restart(&mut self, s: &mut Session) {
        self.points.clear();
        self.turns.clear();
        self.corner.clear();
        let _ = on_project(s, |p, _, _| {
            p.defaults.multi_taken = None;
            Ok(())
        });
    }

    /// Draws the set along `path`.
    fn finish(&mut self, s: &mut Session, path: &[Pt], turns: &[Turn]) -> R<Step> {
        let params = read(s, |p, _| {
            let c = &p.defaults.multi;
            Ok(MultiwireParams {
                points: Bounded(path.iter().copied().map(Point).collect()),
                kind: None,
                wires: Some(c.wires.count(c.other)),
                potentials: potentials(p).ok(),
                spacing: Some(c.spacing(p.ledger.document())),
                turn: Some(c.turn),
                turns: Some(turns.iter().copied().skip(1).collect()),
            })
        })
        .map_err(other)?;
        match crate::commands::call::<Multiwire>(s, params) {
            Ok(r) => {
                let on = |w: &SetWire, end: EndParam| w.attached.iter().any(|a| a.end == end) || w.joined.iter().any(|j| j.end == end);
                let connected = r.wires.iter().flat_map(|w| [EndParam::A, EndParam::B].map(|end| on(w, end))).filter(|on| *on).count();
                let ends = match connected {
                    0 => String::new(),
                    1 => ", 1 end connected".to_string(),
                    n => format!(", {n} ends connected"),
                };
                s.echo(format!("{} wires drawn{ends}.", r.wires.len()));
                ecad_electrical::wires::cut_words::through_said(&r.through).into_iter().for_each(|m| s.echo(m));
                self.ended = path.last().copied();
                self.restart(s);
            }
            // Nothing is drawn; the points stay for another end.
            Err(e) => s.echo(e.to_string()),
        }
        Ok(Step::Continue)
    }

    fn click(&mut self, s: &mut Session, p: Vec2) -> R<Step> {
        if !in_range(p) {
            return Err(other(OUT_OF_RANGE));
        }
        let to = Self::target(s, p);
        if self.ended.take().is_some_and(|e| e.near(to.at, 1e-9)) {
            return Ok(Step::Continue);
        }
        let Some(last) = self.points.last().copied() else {
            self.points.push(to.at);
            self.corner.push(false);
            let taken = Self::with(s, |draft, turn, _| {
                let on = draft.hold(to.at, None);
                self.turns.push(turn);
                let one = draft.draw(&[to.at], &[turn], Some((Pt::new(to.at.x + 1.0, to.at.y), pt(p))), turn, false);
                (on.found() > 1).then_some(one.spacing)
            });
            on_project(s, |p, _, _| {
                p.defaults.multi_taken = taken.flatten();
                Ok(())
            })?;
            return Ok(Step::Continue);
        };
        if last.near(to.at, 1e-9) {
            if self.points.len() < 2 {
                return Ok(Step::Continue);
            }
            let (path, turns) = (self.points.clone(), self.turns.clone());
            return self.finish(s, &path, &turns);
        }
        let Some(drawn) = self.drawn(s, to, p) else { return Ok(Step::Continue) };
        if drawn.wires.is_empty() {
            s.echo("There is no room for the wires to turn there.");
            return Ok(Step::Continue);
        }
        if drawn.path.len() > MAX_WIRE_POINTS {
            s.echo(format!("A wire has at most {MAX_WIRE_POINTS} points; press Enter to finish."));
            return Ok(Step::Continue);
        }
        if to.point || to.wire {
            return self.finish(s, &drawn.path, &drawn.turns);
        }
        self.corner.resize(drawn.path.len() - 1, true);
        self.corner.push(false);
        // The turn at the place clicked is the one chosen when the wires leave it.
        (self.points, self.turns) = (drawn.path, drawn.turns);
        Ok(Step::Continue)
    }

    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        if let Some((part, offers)) = question(s) {
            let answer = match &i {
                Input::Keyword(k) | Input::Text(k) => k.trim().to_string(),
                Input::Enter => offers.first().cloned().unwrap_or_default(),
                Input::Cancel => return Ok(Step::Done),
                _ => return Ok(Step::Continue),
            };
            let Some(chosen) = offers.into_iter().find(|o| o.eq_ignore_ascii_case(&answer)) else { return Err(other("Pick one of the potentials.")) };
            on_project(s, |p, _, _| {
                let first = part.offers(p.ledger.document()).into_iter().find(|o| o.join(" ") == chosen).and_then(|o| o.into_iter().next());
                p.defaults.multi_chosen.extend(first.map(|f| (part, f)));
                Ok(())
            })?;
            return Ok(Step::Continue);
        }
        match i {
            Input::Point(p) => {
                // The corner at the last click turns as chosen now.
                let turn = read(s, |p, _| Ok(p.defaults.multi.turn)).unwrap_or_default();
                if let Some(t) = self.turns.last_mut() {
                    *t = turn;
                }
                self.click(s, p)
            }
            Input::Keyword(k) if k == TURN => {
                on_project(s, |p, _, _| {
                    p.defaults.multi.turn = p.defaults.multi.turn.other();
                    Ok(())
                })?;
                Ok(Step::Continue)
            }
            Input::Keyword(k) if k == "Undo" => {
                if self.takes_back(s) {
                    self.back(s);
                }
                Ok(Step::Continue)
            }
            Input::Enter => match self.points.len() {
                0 => Ok(Step::Done),
                1 => {
                    s.echo("The wires need at least two points; nothing was drawn.");
                    self.restart(s);
                    Ok(Step::Continue)
                }
                _ => {
                    let (path, turns) = (self.points.clone(), self.turns.clone());
                    self.finish(s, &path, &turns)
                }
            },
            Input::Text(t) => Err(not_a_point(&t)),
            _ => Ok(Step::Continue),
        }
    }

    /// The wires with their next click at `cursor`.
    fn paths(&self, s: &Session, cursor: Vec2) -> Option<Drawn> {
        if self.points.is_empty() || !in_range(cursor) {
            return None;
        }
        let to = Self::target(s, cursor);
        if self.points.last().is_some_and(|l| l.near(to.at, 1e-9)) {
            return Self::with(s, |draft, turn, _| draft.draw(&self.points, &self.turns, None, turn, true)).filter(|_| self.points.len() > 1);
        }
        self.drawn(s, to, cursor)
    }

    /// The symbols the wires run through with their next click at `cursor`.
    fn through(&self, s: &Session, cursor: Vec2) -> Option<Meets> {
        let drawn = self.paths(s, cursor)?;
        read(s, |p, page| {
            let given = potentials(p).unwrap_or_default();
            let paths = drawn.wires.into_iter().enumerate().map(|(i, w)| (w, given.get(i).cloned().flatten())).collect();
            Ok(Meets::drawn(p.ledger.document(), page, paths))
        })
        .ok()
    }

    /// What the pointer is over: where each wire of the set would start or end, once a click there takes more than one.
    fn over(&self, s: &Session, cursor: Vec2) -> Option<(Hold, String)> {
        let to = Self::target(s, cursor);
        if !(in_range(cursor) && (to.point || to.wire)) {
            return None;
        }
        Self::with(s, |draft, _, doc| {
            let on = draft.hold(to.at, self.points.last().copied());
            let names: Vec<String> = on
                .on
                .iter()
                .filter_map(|m| match m {
                    Met::Free => None,
                    Met::Point(t) => Some(ecad_electrical::terminal_strips::terminal_blocks::connection_point_name(doc, *t)),
                    Met::Line(r) => Some(
                        routes::wire_of_route(doc, *r)
                            .and_then(|w| ecad_electrical::wires::commands::wires::number_of(doc, w))
                            .or_else(|| ecad_electrical::wires::joining::line_potential(doc, *r))
                            .unwrap_or_else(|| "?".into()),
                    ),
                })
                .collect();
            let shown = if names.len() > 4 { format!("{} … {}", names[0], names[names.len() - 1]) } else { names.join(", ") };
            let what = if on.kind == hold::Kind::Lines { "tee" } else { "->" };
            let free = on.on.len() - on.found();
            let rest = match free {
                0 => String::new(),
                1 => "; 1 wire is free".to_string(),
                n => format!("; {n} wires are free"),
            };
            (on, format!("{what} {shown}{rest}"))
        })
        .filter(|(on, _)| !on.at.is_empty())
    }
}

/// How a part is asked for.
fn asks(part: Part) -> &'static str {
    match part {
        Part::Phases => "Which three phases?",
        Part::Phase => "Which phase?",
        Part::Neutral => "Which neutral?",
        Part::Earth => "Which earth?",
        Part::Plus => "Which plus?",
        Part::Minus => "Which minus?",
    }
}

impl Interactive for Multi {
    fn name(&self) -> &'static str {
        "MULTIWIRE"
    }
    fn prompt(&self, s: &Session) -> Prompt {
        if let Some((part, offers)) = question(s) {
            let keys: Vec<&str> = offers.iter().map(String::as_str).collect();
            return Prompt::new(asks(part), Accept::TEXT).kw(&keys);
        }
        match self.points.last() {
            None => Prompt::new("Specify first point of the first wire", Accept::POINT).kw(&[TURN]),
            Some(last) => {
                let text = if self.points.len() < 2 {
                    "Specify next point"
                } else {
                    "Specify next point (double-click or Enter: end the wires here; Esc: one corner back)"
                };
                Prompt::new(text, Accept::POINT).kw(&[TURN, "Undo"]).base(v2(*last))
            }
        }
    }
    fn begin(&mut self, s: &mut Session) -> R<Step> {
        self.restart(s);
        Ok(Step::Continue)
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, "multiwire", |s| self.step(s, i))
    }
    fn takes_back(&self, _s: &Session) -> bool {
        !self.points.is_empty()
    }
    fn back(&mut self, s: &mut Session) {
        loop {
            self.points.pop();
            self.turns.pop();
            self.corner.pop();
            if self.corner.last() != Some(&true) {
                break;
            }
        }
        if self.points.is_empty() {
            self.restart(s);
        }
    }
    fn cancelled(&mut self, s: &mut Session) {
        if self.points.len() > 1 {
            s.echo("The wires not finished were dropped; nothing was drawn. Double-click or Enter keeps them with open ends.");
        }
        self.restart(s);
    }
    /// Every wire of the set, as a click there would draw it.
    fn preview(&self, s: &Session, cursor: Vec2) -> Vec<EntityKind> {
        let legs = |w: &Vec<Pt>| w.windows(2).filter_map(|x| if let [a, b] = x { Some(line_kind(*a, *b)) } else { None }).collect::<Vec<_>>();
        self.paths(s, cursor).map(|d| d.wires.iter().flat_map(legs).collect()).unwrap_or_default()
    }
    fn says(&self, s: &Session, cursor: Vec2) -> Option<Says> {
        let through = self.through(s, cursor).and_then(|m| m.says());
        if through.as_ref().is_some_and(|t| t.refused) {
            return through;
        }
        self.over(s, cursor).map(|(_, text)| Says { text, refused: false }).or(through)
    }
    /// A ring on each place a click would take, and what the wires run through.
    fn preview_objects(&self, s: &Session, cursor: Vec2) -> Vec<Entity> {
        let mut out = self.through(s, cursor).map(|m| m.shown(s)).unwrap_or_default();
        if let (Some((on, _)), Some(px)) = (self.over(s, cursor), pixel(s)) {
            let taken = on.at.iter().zip(&on.on).filter(|(_, m)| **m != Met::Free);
            out.extend(taken.map(|(p, _)| preview_entity(s, ring_kind(*p, RING_PX, px), ATTACHED_ACI)));
        }
        out
    }
}
