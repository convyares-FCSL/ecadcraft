//! Wire.

use super::{R, Safe, commit, hex_of, not_a_point, other, safely};
use crate::ProjectError;
use crate::commands::{MAX_WIRE_POINTS, on_project};
use crate::pointer::pick::{can_start, capture_at, connection_point_for, from_cursor, in_range, pick_radius, pixel, pt, read, v2};
use crate::pointer::preview::{
    ATTACHED_ACI, REFUSE_ACI, RING_PX, capture_preview, capture_says, coloured_wire, line_kind, preview_entity, ring_kind,
};
use crate::wires::in_line::Meets;
use ecad_canvas::doc::{Entity, EntityKind};
use ecad_canvas::geom::Vec2;
use ecad_canvas::{Accept, Input, Interactive, Prompt, Says, Session, Step};
use ecad_electrical::commands::input::OUT_OF_RANGE;
use ecad_electrical::styles::wire::CATALOGUE;
use ecad_electrical::terminal_strips::terminal_blocks::connection_point_name;
use ecad_electrical::wires::by_hand::ByHand;
use ecad_electrical::wires::cut_words::through_said;
use ecad_model::Pt;
use serde_json::{Value, json};

/// `wire`: click points; each run between clicks is orthogonal, its corner picked by the mouse and kept off the bodies
/// of the symbols its ends are on; an end on a connection point attaches. A click on a connection point after the
/// first point commits the wire and starts the next one there, and one on another wire commits it with nothing begun; a
/// double-click or Enter commits it with an open end. Esc and Undo take back the last click and its corners; with no point
/// left Esc ends the tool. A double-click on the connection point the next one starts from drops that start too, and Enter
/// there ends. The next wire never runs across the symbol it starts on: clicking another of that symbol's points starts a
/// wire there instead.
pub(crate) fn wire(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    // Joining starts on (the registered default) every time the tool starts.
    let join = read(s, |p, _| Ok(ecad_electrical::wires::commands::wires::join_by_default(p.ledger.document()))).map_err(other)?;
    Ok(Box::new(Safe(Wire { join, ..Wire::default() })))
}

#[derive(Default)]
struct Wire {
    points: Vec<Pt>,
    /// For each point, whether it is a corner the tool put in (an orthogonal run's elbow), not a click: Undo takes
    /// it back with its click.
    corner: Vec<bool>,
    /// The first point is on a connection point.
    first_on_connection_point: bool,
    /// The connection point the first point is on.
    first_point: Option<ecad_model::ConnectionPointId>,
    /// The first point is where the last wire ended on a connection point: the next wire starts there.
    chained: bool,
    /// Where the last wire ended on another one: the second click of a double-click there starts nothing.
    ended: Option<Pt>,
    /// Asking for the potential of new wires.
    asking_potential: bool,
    /// Ends that meet other wires join them (the Join keyword turns it off).
    join: bool,
    /// Asking for the wire type of new wires.
    asking_wire_type: bool,
}

/// Where a click lands: the place, its connection point, and whether it is on another wire that the end joins.
struct Landing {
    at: Pt,
    point: Option<ecad_model::ConnectionPointId>,
    wire: bool,
}

/// Said when a click goes on from a point just reached to another point of the same symbol.
const ACROSS: &str =
    "A new wire starts here: a wire does not go on across the symbol it reached. To link two points of one symbol, start a wire on the first.";

/// The page's quiet ends (cable reference ends): never joined.
fn quiet_on(p: &crate::project::Project, page: ecad_model::PageId) -> Vec<Pt> {
    crate::wires::commands::quiet_ends(p, page)
}

/// The Wire tool's potential for this session (`None`: auto).
fn wire_potential(s: &Session) -> Option<String> {
    read(s, |p, _| Ok(p.defaults.wire_potential.clone())).ok().flatten()
}

/// What the Wire tool gives new wires by hand.
fn by_hand(s: &Session) -> ByHand {
    read(s, |p, _| Ok(p.defaults.wire_by_hand.clone())).unwrap_or_default()
}

/// The name of the wire type given by hand; `auto` with none.
fn type_name(s: &Session) -> String {
    let id = by_hand(s).wire_type;
    let name = id.and_then(|id| read(s, |p, _| Ok(ecad_model::registry::styles::name(p.ledger.document(), &CATALOGUE, &id))).ok());
    name.unwrap_or_else(|| "auto".into())
}

/// Said of a line that has no wire yet to keep what is given by hand on.
pub(crate) const NOT_KEPT: &str =
    "The wire type, colour or size by hand is not kept on a line with an open end: set it in Properties once the line joins two points.";

impl Wire {
    /// Whether `target` is on the symbol the last wire ended on, while the tool goes on from there: a wire to it would run
    /// across that symbol. A wire the person started on a point of its own may link two points of one symbol.
    fn back_across(&self, s: &Session, target: Option<ecad_model::ConnectionPointId>) -> bool {
        let (true, Some(from), Some(to)) = (self.chained, self.first_point, target) else { return false };
        read(s, |p, page| {
            let doc = p.ledger.document();
            let shown = ecad_model::connectivity::derive::connection_point_positions(doc, page);
            let on = |t| shown.iter().filter(move |(x, _, _)| *x == t).map(|(_, r, _)| *r);
            Ok(on(from).any(|a| on(to).any(|b| a == b)))
        })
        .unwrap_or(false)
    }

    /// The place on another wire a click at `p` lands on: an open end near it, else the wire's nearest place. None with Join
    /// off. A typed point is on a wire only where it lies on it.
    fn on_wire(&self, s: &Session, p: Vec2) -> Option<Pt> {
        if !self.join || !in_range(p) {
            return None;
        }
        let near = pick_radius(s).unwrap_or(0.0).max(crate::pointer::pick::near_wire(s));
        let along = if from_cursor(s, p) { near } else { crate::pointer::pick::near_wire(s) };
        read(s, |proj, page| {
            let doc = proj.ledger.document();
            let end = ecad_electrical::wires::joining::open_end_near(doc, page, pt(p), near, &quiet_on(proj, page));
            Ok(end.or_else(|| ecad_electrical::wires::placing::route_at(doc, page, pt(p), along, None).map(|on| on.at)))
        })
        .ok()
        .flatten()
    }

    /// Where a click at `p` lands.
    fn landing(&self, s: &Session, p: Vec2) -> Landing {
        if let Some((t, at, _)) = connection_point_for(s, p) {
            return Landing { at, point: Some(t), wire: false };
        }
        let on = self.on_wire(s, p);
        Landing { at: on.unwrap_or_else(|| pt(p)), point: None, wire: on.is_some() }
    }

    fn finish(&mut self, s: &mut Session) -> R<Step> {
        let points: Vec<[f64; 2]> = self.points.iter().map(|p| [p.x, p.y]).collect();
        let mut params = json!({ "points": points });
        if let Some(pot) = wire_potential(s) {
            params["potential"] = json!(pot);
        }
        if !self.join {
            params["join"] = json!(false);
        }
        let by_hand = by_hand(s);
        for (key, value) in [
            ("wire_type", by_hand.wire_type.as_ref().map(ecad_model::StyleRef::text)),
            ("colour", by_hand.colours.as_ref().map(ToString::to_string)),
            ("size", by_hand.size.map(|x| x.to_string())),
        ] {
            if let Some(v) = value {
                params[key] = json!(v);
            }
        }
        // A refusal draws nothing; the tool keeps its points, so the user can
        // type J and finish.
        let r = match commit(s, "wire", &params) {
            Ok(r) => r,
            Err(e) => {
                s.echo(e.to_string());
                return Ok(Step::Continue);
            }
        };
        let attached: Vec<(String, String)> =
            r.get("attached").and_then(Value::as_array).into_iter().flatten().map(|a| (hex_of(a, "end"), hex_of(a, "connection_point"))).collect();
        let names = read(s, |p, _| {
            let doc = p.ledger.document();
            Ok(attached
                .iter()
                .map(|(end, t)| {
                    let name = ecad_model::hex_id(t).map_or_else(|| t.clone(), |t| connection_point_name(doc, t.into()));
                    (end.clone(), name)
                })
                .collect::<Vec<_>>())
        })
        .unwrap_or_default();
        let number = r.get("number").and_then(Value::as_str).unwrap_or("?");
        let entry = |key: &str, e: &str| {
            r.get(key).and_then(Value::as_array).and_then(|a| a.iter().find(|x| x.get("end").and_then(Value::as_str) == Some(e)).cloned())
        };
        let outcome: Vec<String> = ["A", "B"]
            .iter()
            .map(|e| {
                if let Some(j) = entry("joined", e) {
                    if j.get("how").and_then(Value::as_str) == Some("merged") {
                        return format!("end {e} joins wire {number} (now one wire)");
                    }
                    return format!("end {e} lands on a wire there (a T)");
                }
                match names.iter().find(|(end, _)| end == e) {
                    Some((_, name)) => format!("end {e} attached to {name}"),
                    None => format!("end {e} not attached"),
                }
            })
            .collect();
        s.echo(format!("Wire {number} drawn; {}.", outcome.join(", ")));
        if !by_hand.is_empty() && r.get("wire").is_none_or(Value::is_null) {
            s.echo(NOT_KEPT);
        }
        let through: ecad_electrical::wires::commands::through::Through = serde_json::from_value(r).unwrap_or_default();
        through_said(&through).into_iter().for_each(|m| s.echo(m));
        // The tool stays on for the next wire until Esc.
        self.restart();
        Ok(Step::Continue)
    }

    /// Ready for the next wire: no points.
    fn restart(&mut self) {
        self.points.clear();
        self.corner.clear();
        self.first_on_connection_point = false;
        self.first_point = None;
        self.chained = false;
    }

    /// The corners of the run from `last` to `to` (on connection point `target`, if any), the mouse at `mouse`: clear of
    /// the page's symbols and wires ([`ecad_electrical::wires::router::corners`]).
    /// With Join on, an end whose pin already has its wire leaving straight out moves onto that wire (a junction).
    fn corners(
        &self, s: &Session, last: Pt, to: Pt, mouse: Pt, target: Option<ecad_model::ConnectionPointId>,
    ) -> ecad_electrical::wires::router::Run {
        let start = self.first_point.filter(|_| self.points.len() == 1);
        let bodies = read(s, |p, page| {
            let doc = p.ledger.document();
            let body = |t: Option<ecad_model::ConnectionPointId>| t.and_then(|t| ecad_electrical::wires::placing::body_of(doc, page, t));
            Ok((body(start), body(target), p.obstacles(page)))
        });
        let (start, end, o) = bodies.unwrap_or_default();
        // A leg drawn straight is kept as drawn unless it lies along a wire already there.
        let lined_up = (last.x - to.x).abs() < 1e-9 || (last.y - to.y).abs() < 1e-9;
        if lined_up && ecad_electrical::wires::router::straight_clear(last, to, &o) {
            return ecad_electrical::wires::router::Run { start: last, corners: Vec::new(), end: to };
        }
        ecad_electrical::wires::router::run(last, to, mouse, start, end, &o, self.join)
    }

    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        if self.asking_wire_type {
            let choice = match &i {
                Input::Enter | Input::Cancel => {
                    self.asking_wire_type = false;
                    return Ok(Step::Continue);
                }
                Input::Keyword(k) | Input::Text(k) => k.trim().to_string(),
                _ => return Ok(Step::Continue),
            };
            self.asking_wire_type = false;
            if choice.eq_ignore_ascii_case("auto") || choice.is_empty() {
                on_project(s, |p, _, _| {
                    p.defaults.wire_by_hand.wire_type = None;
                    Ok(())
                })?;
                s.echo("New wires: wire type auto (from their potential).");
                return Ok(Step::Continue);
            }
            let id =
                read(s, |p, _| ecad_electrical::styles::find(p.ledger.document(), &CATALOGUE, &choice).map_err(ProjectError::from)).map_err(other)?;
            on_project(s, |p, _, _| {
                p.defaults.wire_by_hand.wire_type = Some(id);
                Ok(())
            })?;
            s.echo(format!("New wires: wire type {}.", type_name(s)));
            return Ok(Step::Continue);
        }
        if self.asking_potential {
            let choice = match &i {
                Input::Enter => {
                    return {
                        self.asking_potential = false;
                        Ok(Step::Continue)
                    };
                }
                Input::Cancel => {
                    return {
                        self.asking_potential = false;
                        Ok(Step::Continue)
                    };
                }
                Input::Keyword(k) | Input::Text(k) => k.trim().to_string(),
                _ => return Ok(Step::Continue),
            };
            let value = if choice.eq_ignore_ascii_case("auto") || choice.is_empty() {
                None
            } else {
                Some(ecad_model::connectivity::wiring::valid_text("potential", Some(&choice)).map_err(|e| other(e.to_string()))?.unwrap_or_default())
            };
            on_project(s, |p, _, _| {
                // A table name is written as the table spells it.
                let v = value.map(|v| p.ledger.document().settings().wiring.potential(&v).map_or(v, |r| r.name.to_string()));
                p.defaults.wire_potential = v;
                Ok(())
            })?;
            self.asking_potential = false;
            let shown = wire_potential(s).unwrap_or_else(|| "auto".into());
            s.echo(format!("New wires: potential {shown}."));
            return Ok(Step::Continue);
        }
        match i {
            Input::Keyword(k) if k == "Potential" => {
                self.asking_potential = true;
                Ok(Step::Continue)
            }
            Input::Keyword(k) if k == "Wire type" && self.points.is_empty() => {
                self.asking_wire_type = true;
                Ok(Step::Continue)
            }
            Input::Keyword(k) if k == "Join" => {
                self.join = !self.join;
                s.echo(if self.join { "Joining is on." } else { "Joining is off: wire ends stay open where they meet other wires." });
                Ok(Step::Continue)
            }
            Input::Point(p) => {
                if !in_range(p) {
                    return Err(other(OUT_OF_RANGE));
                }
                let Landing { at: q, point: target, wire } = self.landing(s, p);
                if self.ended.take().is_some_and(|e| e.near(q, 1e-9)) {
                    return Ok(Step::Continue);
                }
                // The same point again (a double-click) ends the line there, with an open end; it never
                // adds a zero-length segment. On the point a wire just ended on, it ends the chain.
                if self.points.last().is_some_and(|l| l.near(q, 1e-12)) {
                    if self.points.len() >= 2 {
                        return self.finish(s);
                    }
                    if self.chained {
                        self.restart();
                    }
                    return Ok(Step::Continue);
                }
                if self.back_across(s, target) {
                    self.restart();
                    self.points.push(q);
                    self.corner.push(false);
                    self.first_on_connection_point = true;
                    self.first_point = target;
                    s.echo(ACROSS);
                    return Ok(Step::Continue);
                }
                if self.points.len() >= MAX_WIRE_POINTS {
                    s.echo(format!("A wire has at most {MAX_WIRE_POINTS} points; press Enter to finish."));
                    return Ok(Step::Continue);
                }
                // The run from the last point is orthogonal, off the symbols' bodies: its corners.
                let mut q = q;
                if let Some(last) = self.points.last().copied() {
                    let run = self.corners(s, last, q, pt(p), target);
                    if self.points.len() + run.corners.len() >= MAX_WIRE_POINTS {
                        s.echo(format!("A wire has at most {MAX_WIRE_POINTS} points; press Enter to finish."));
                        return Ok(Step::Continue);
                    }
                    // A first point on a pin whose wire already leaves it straight out: the wire starts on that wire.
                    if self.points.len() == 1
                        && !run.start.near(last, 1e-12)
                        && let Some(first) = self.points.first_mut()
                    {
                        *first = run.start;
                        self.first_on_connection_point = false;
                    }
                    for c in run.corners {
                        self.points.push(c);
                        self.corner.push(true);
                    }
                    // An end on such a pin ends on its wire.
                    q = run.end;
                }
                self.points.push(q);
                self.corner.push(false);
                if self.points.len() == 1 {
                    self.first_on_connection_point = target.is_some();
                    self.first_point = target;
                    return Ok(Step::Continue);
                }
                if target.is_none() && !wire {
                    return Ok(Step::Continue);
                }
                // On a connection point the wire is drawn, and the next starts there; on another wire nothing is begun.
                let step = self.finish(s)?;
                if !self.points.is_empty() {
                    return Ok(step);
                }
                if target.is_none() {
                    self.ended = Some(q);
                } else {
                    self.points.push(q);
                    self.corner.push(false);
                    self.first_on_connection_point = true;
                    self.first_point = target;
                    self.chained = true;
                }
                Ok(step)
            }
            Input::Keyword(k) if k == "Undo" => {
                if self.takes_back(s) {
                    self.back(s);
                }
                Ok(Step::Continue)
            }
            Input::Enter => match self.points.len() {
                0 => Ok(Step::Done),
                // Only the start the last wire left: nothing begun, the tool ends.
                1 if self.chained => Ok(Step::Done),
                1 => {
                    s.echo("A wire needs at least two points; nothing was drawn.");
                    self.restart();
                    Ok(Step::Continue)
                }
                _ => self.finish(s),
            },
            Input::Text(t) => Err(not_a_point(&t)),
            _ => Ok(Step::Continue),
        }
    }

    /// The line with its next click at `cursor`; `None` where that click starts another wire.
    fn path(&self, s: &Session, cursor: Vec2) -> Option<Vec<Pt>> {
        let last = self.points.last().filter(|_| in_range(cursor))?;
        let to = self.landing(s, cursor);
        if self.back_across(s, to.point) {
            return None;
        }
        let run = self.corners(s, *last, to.at, pt(cursor), to.point);
        let before = self.points.iter().copied().take(self.points.len() - 1);
        Some(before.chain([run.start]).chain(run.corners).chain([run.end]).collect())
    }

    /// The line with its next click at `cursor`, as the legs of a band where its colour is not known, or in its colours: those
    /// by hand, else those of its potential or of the net it starts on.
    fn drawn(&self, s: &Session, cursor: Vec2) -> Result<Vec<Entity>, Vec<Pt>> {
        if self.points.is_empty() {
            return Err(Vec::new());
        }
        let path = if in_range(cursor) { self.path(s, cursor).unwrap_or_default() } else { self.points.clone() };
        let coloured = read(s, |p, _| {
            let doc = p.ledger.document();
            let own = p.defaults.wire_potential.clone();
            let potential = own.or_else(|| ecad_electrical::wires::joining::point_potential(doc, self.first_point?));
            let colours = p.defaults.wire_by_hand.colours_on(doc, potential.as_deref());
            Ok(colours.and_then(|c| coloured_wire(s, &path, (doc.colours(), &c), p.display.sheet)))
        });
        coloured.ok().flatten().ok_or(path)
    }

    /// The symbols the line runs through with its next click at `cursor`.
    fn through(&self, s: &Session, cursor: Vec2) -> Option<Meets> {
        let path = self.path(s, cursor)?;
        let potential = wire_potential(s);
        read(s, |p, page| Ok(Meets::drawn(p.ledger.document(), page, vec![(path, potential)]))).ok()
    }

    /// How a line ending at `cursor` meets another wire: where, in a word, and whether it is refused. An end on the other's
    /// open end joins it (`join`), one on its interior or on two or more ends lands on it (a T), and a refused merge says
    /// why; with Join off, nothing.
    fn meets(&self, s: &Session, cursor: Vec2) -> Option<(Pt, String, bool)> {
        pixel(s)?;
        let at = self.on_wire(s, cursor)?;
        let potential = wire_potential(s);
        let seen = read(s, |p, page| {
            Ok(ecad_electrical::wires::joining::join_preview(p.ledger.document(), page, at, &quiet_on(p, page), potential.as_deref()))
        });
        seen.ok().flatten()
    }
}

impl Interactive for Wire {
    fn name(&self) -> &'static str {
        "WIRE"
    }
    fn prompt(&self, s: &Session) -> Prompt {
        if self.asking_wire_type {
            let names = read(s, |p, _| {
                let doc = p.ledger.document();
                Ok(ecad_model::registry::styles::rows(doc, &CATALOGUE).into_iter().map(|r| r.name).collect::<Vec<_>>())
            });
            // Whole names to pick from: `auto` is no option with a short form, which a type could be called.
            let offered = std::iter::once("auto".to_string()).chain(names.unwrap_or_default()).collect();
            return Prompt::new("Wire type for new wires", Accept::TEXT).offer(offered).default(type_name(s));
        }
        if self.asking_potential {
            let names = read(s, |p, _| Ok(crate::wires::commands::potential_choices(p))).unwrap_or_default();
            // The potentials are the prompt's keywords, to pick in the tool card.
            let keys: Vec<&str> = names.iter().map(String::as_str).collect();
            let mut p = Prompt::new("Potential for new wires", Accept::TEXT).kw(&keys);
            p.default = Some(wire_potential(s).unwrap_or_else(|| "auto".into()));
            return p;
        }
        match self.points.last() {
            None => {
                let mut p = Prompt::new("Specify first point of wire", Accept::POINT).kw(&["Potential", "Wire type", "Join"]);
                p.default = Some(wire_potential(s).unwrap_or_else(|| "auto".into()));
                p
            }
            Some(last) => {
                // With a segment drawn, the prompt says what Enter and Esc do to it: Enter keeps
                // the line with an open end here, Esc takes back its last corner.
                let text = match (self.points.len() >= 2, self.join) {
                    (false, true) => "Specify next point",
                    (false, false) => "Specify next point (join off)",
                    (true, true) => "Specify next point (double-click or Enter: end the line here; Esc: one corner back)",
                    (true, false) => "Specify next point (join off; double-click or Enter: end the line here; Esc: one corner back)",
                };
                Prompt::new(text, Accept::POINT).kw(&["Potential", "Undo", "Join"]).base(v2(*last))
            }
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, "wire", |s| self.step(s, i))
    }
    fn takes_back(&self, _s: &Session) -> bool {
        self.asking_potential || self.asking_wire_type || !self.points.is_empty()
    }
    /// Closes a question, or takes back the last click and the corners it put in.
    fn back(&mut self, _s: &mut Session) {
        if self.asking_potential || self.asking_wire_type {
            (self.asking_potential, self.asking_wire_type) = (false, false);
            return;
        }
        self.points.pop();
        self.corner.pop();
        while self.corner.last() == Some(&true) {
            self.points.pop();
            self.corner.pop();
        }
        if self.points.is_empty() {
            self.restart();
        }
    }
    /// Another tool starting with a line begun: it is dropped, and the person is told so.
    fn cancelled(&mut self, s: &mut Session) {
        match self.points.len() {
            0 => {}
            // The start the last wire left on its connection point: nothing was begun.
            1 if self.chained => {}
            1 => s.echo("The wire just begun was dropped; nothing was drawn."),
            _ => s.echo("The line not finished was dropped; nothing was drawn. Double-click or Enter keeps a line with an open end."),
        }
    }
    /// The wire so far, and the rubber band to the cursor (or to the connection point it captures), in orthogonal legs.
    fn preview(&self, s: &Session, cursor: Vec2) -> Vec<EntityKind> {
        let path = self.drawn(s, cursor).err().unwrap_or_default();
        path.windows(2).filter_map(|w| Some(line_kind(*w.first()?, *w.get(1)?))).collect()
    }
    /// Why the line can't be wired to a symbol it runs through, else the name of the connection point, or how the line meets the
    /// wire, that a click would land on, else the symbol it runs through.
    fn says(&self, s: &Session, cursor: Vec2) -> Option<Says> {
        let through = self.through(s, cursor).and_then(|m| m.says());
        if through.as_ref().is_some_and(|t| t.refused) {
            return through;
        }
        capture_says(s, cursor).or_else(|| self.meets(s, cursor).map(|(_, text, refused)| Says { text, refused })).or(through)
    }
    /// The attach ring of a captured connection point, or of the wire the line meets; a dot on a first point that
    /// attaches.
    fn preview_objects(&self, s: &Session, cursor: Vec2) -> Vec<Entity> {
        let captured = capture_at(s, cursor);
        let mut out = self.drawn(s, cursor).unwrap_or_default();
        out.extend(captured.as_ref().map(|c| capture_preview(s, c, ATTACHED_ACI)).unwrap_or_default());
        out.extend(self.through(s, cursor).map(|m| m.shown(s)).unwrap_or_default());
        if captured.is_none()
            && let (Some(px), Some((at, _, refused))) = (pixel(s), self.meets(s, cursor))
        {
            out.push(preview_entity(s, ring_kind(at, RING_PX, px), if refused { REFUSE_ACI } else { ATTACHED_ACI }));
        }
        if let (true, Some(first), Some(px)) = (self.first_on_connection_point, self.points.first(), pixel(s)) {
            out.extend([4.0, 2.0].map(|d| preview_entity(s, ring_kind(*first, d, px), ATTACHED_ACI)));
        }
        out
    }
}
