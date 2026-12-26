//! The click-based forms: Draw a Potential, Join Wires, Edit Wire Number and Renumber Wires.
//! Each resolves its values from clicks and typed text, then commits the command's JSON form.

use crate::ProjectError;
use ecad_canvas::doc::{Entity, EntityKind};
use ecad_canvas::geom::Vec2;
use ecad_canvas::{Accept, Input, Interactive, Prompt, Session, Step};
use ecad_model::{Pt, WireId};
use serde_json::{Value, json};

use crate::pointer::pick::{can_start, in_range, pick_radius, pt, read};
use crate::pointer::preview::{ATTACHED_ACI, preview_entity};
use crate::properties::forms::{R, Safe, commit, not_a_point, other, safely};
use ecad_electrical::commands::input::OUT_OF_RANGE;

/// The wire under a click (within the pick radius), and its number.
fn wire_under(s: &Session, p: Vec2) -> R<(WireId, Pt, String)> {
    let tol = pick_radius(s).unwrap_or(ecad_electrical::wires::ON_WIRE).max(ecad_electrical::wires::ON_WIRE);
    read(s, |proj, page| {
        let doc = proj.ledger.document();
        let on =
            ecad_electrical::wires::placing::route_at(doc, page, pt(p), tol, None).ok_or(ProjectError::refused("Nothing there. Click a wire."))?;
        let w = ecad_electrical::wires::routes::wire_of_route(doc, on.route)
            .ok_or(ProjectError::refused("That line joins no connection points yet. Click a wire."))?;
        Ok((w, on.at, ecad_electrical::wires::words::number_or_none(doc, w)))
    })
    .map_err(other)
}

/// The route of `w` on the active page, highlighted.
fn highlight(s: &Session, w: WireId) -> Vec<Entity> {
    let route = read(s, |p, page| {
        let doc = p.ledger.document();
        Ok(ecad_electrical::wires::routes::route_of_wire_on(doc, w, page).and_then(|r| doc.routes().get(&r)).map(|r| r.points.clone()))
    });
    match route {
        Ok(Some(points)) => {
            let prim = ecad_model::Primitive::Polyline { vertices: points, closed: false, bulges: ecad_model::Bulges::STRAIGHT };
            vec![preview_entity(s, crate::convert::kind_for_primitive(&prim), ATTACHED_ACI)]
        }
        _ => Vec::new(),
    }
}

// ---------------------------------------------------------------- Join Wires

/// `joinwires`: click where wire ends meet, until Enter.
pub(crate) fn joinwires(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    Ok(Box::new(Safe(JoinWires)))
}

struct JoinWires;

impl JoinWires {
    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        match i {
            Input::Point(p) => {
                if !in_range(p) {
                    return Err(other(OUT_OF_RANGE));
                }
                let r = commit(s, "joinwires", &json!({"at": [p.x, p.y]}))?;
                let line = if r.get("how").and_then(Value::as_str) == Some("merged") {
                    "The two wires are now one wire."
                } else {
                    "The wire ends there now land on the line."
                };
                s.echo(line);
                Ok(Step::Continue)
            }
            Input::Enter | Input::Cancel => Ok(Step::Done),
            Input::Text(t) => Err(not_a_point(&t)),
            _ => Ok(Step::Continue),
        }
    }
}

impl Interactive for JoinWires {
    fn name(&self) -> &'static str {
        "JOINWIRES"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        Prompt::new("Click where wire ends meet", Accept::POINT)
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, "joinwires", |s| self.step(s, i))
    }
    fn preview(&self, _s: &Session, _cursor: Vec2) -> Vec<EntityKind> {
        Vec::new()
    }
}

// ---------------------------------------------------------------- Turn

/// `wireorder`: click a T to wire it the next way round, until Enter.
pub(crate) fn wireorder(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    Ok(Box::new(Safe(Turn)))
}

struct Turn;

impl Turn {
    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        match i {
            Input::Point(p) => {
                let tol = pick_radius(s).unwrap_or(ecad_electrical::wires::ON_WIRE).max(ecad_electrical::wires::ON_WIRE);
                let tee = read(s, |proj, page| Ok(ecad_electrical::wires::tee_marks::tee_at(proj.ledger.document(), page, pt(p), tol)));
                let Some((line, end)) = tee.map_err(other)? else {
                    return Err(other("No T there. Click where a line ends on another line."));
                };
                let r = commit(s, "wireorder", &json!({"line": line.hex(), "end": if end == 0 { "A" } else { "B" }}))?;
                let points = r.pointer("/run/points").and_then(Value::as_array).into_iter().flatten();
                let words: Vec<&str> = points.filter_map(|x| x.get("label").and_then(Value::as_str)).collect();
                s.echo(format!("Wired {}.", words.join(" \u{2192} ")));
                Ok(Step::Continue)
            }
            Input::Enter | Input::Cancel => Ok(Step::Done),
            Input::Text(t) => Err(not_a_point(&t)),
            _ => Ok(Step::Continue),
        }
    }
}

impl Interactive for Turn {
    fn name(&self) -> &'static str {
        "WIREORDER"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        Prompt::new("Click a T to wire it the next way", Accept::POINT)
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, "wireorder", |s| self.step(s, i))
    }
}

// ---------------------------------------------------------------- Draw a Potential

/// `potentialline`: pick the potential, then click where its line starts and where it ends; the next line is of the same
/// potential until **Potential** asks again. Enter or Esc ends.
pub(crate) fn potentialline(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    Ok(Box::new(Safe(PotentialLine::default())))
}

#[derive(Default)]
struct PotentialLine {
    /// The potential to draw; none while it is asked.
    potential: Option<String>,
    from: Option<Pt>,
}

impl PotentialLine {
    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        let Some(potential) = self.potential.clone() else {
            let (Input::Keyword(k) | Input::Text(k)) = &i else {
                return Ok(if matches!(i, Input::Enter | Input::Cancel) { Step::Done } else { Step::Continue });
            };
            let name = ecad_model::connectivity::wiring::valid_text("potential", Some(k.trim())).map_err(|e| other(e.to_string()))?;
            // A name in the table is written as the table spells it.
            self.potential = name.map(|n| {
                let row = read(s, |p, _| Ok(p.ledger.document().settings().wiring.potential(&n).map(|r| r.name.to_string())));
                row.ok().flatten().unwrap_or(n)
            });
            return Ok(Step::Continue);
        };
        match i {
            Input::Keyword(k) if k == "Potential" => {
                (self.potential, self.from) = (None, None);
                Ok(Step::Continue)
            }
            Input::Point(p) => {
                if !in_range(p) {
                    return Err(other(OUT_OF_RANGE));
                }
                let at = crate::pointer::pick::connection_point_for(s, p).map_or(pt(p), |(_, at, _)| at);
                let Some(from) = self.from else {
                    self.from = Some(at);
                    return Ok(Step::Continue);
                };
                if from.near(at, 1e-9) {
                    return Ok(Step::Continue);
                }
                match commit(s, "potentialline", &json!({"potential": potential, "from": [from.x, from.y], "to": [at.x, at.y]})) {
                    Ok(_) => {
                        self.from = None;
                        s.echo(format!("{potential} drawn. End wires on it to join them."));
                    }
                    // Nothing is drawn; its start stays for another end.
                    Err(e) => s.echo(e.to_string()),
                }
                Ok(Step::Continue)
            }
            Input::Enter | Input::Cancel => Ok(Step::Done),
            Input::Text(t) => Err(not_a_point(&t)),
            _ => Ok(Step::Continue),
        }
    }
}

impl Interactive for PotentialLine {
    fn name(&self) -> &'static str {
        "POTENTIALLINE"
    }
    fn prompt(&self, s: &Session) -> Prompt {
        match (&self.potential, self.from) {
            (None, _) => {
                let names = read(s, |p, _| Ok(crate::wires::commands::potential_choices(p))).unwrap_or_default();
                let keys: Vec<&str> = names.iter().map(String::as_str).filter(|n| *n != "auto").collect();
                Prompt::new("Potential to draw (pick one, or type a new name)", Accept::TEXT).kw(&keys)
            }
            (Some(p), from) => {
                let text = if from.is_none() { "Specify where the line starts" } else { "Specify where the line ends" };
                let mut prompt = Prompt::new(text, Accept::POINT).kw(&["Potential"]);
                prompt.default = Some(p.clone());
                if let Some(from) = from { prompt.base(crate::pointer::pick::v2(from)) } else { prompt }
            }
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, "potentialline", |s| self.step(s, i))
    }
    fn preview(&self, _s: &Session, cursor: Vec2) -> Vec<EntityKind> {
        let Some(from) = self.from.filter(|_| in_range(cursor)) else { return Vec::new() };
        vec![crate::pointer::preview::line_kind(from, ecad_electrical::wires::router::squared(from, pt(cursor)))]
    }
}

// ---------------------------------------------------------------- Edit Wire Number

/// `wirenumber`: click a wire, or have one picked (its line or its number), and type its number; a number another net uses
/// offers the choices.
pub(crate) fn wirenumber(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    let picked = read(s, |p, page| {
        let wires = crate::properties::props::selected_wires(p, page, &s.selection());
        let one = wires.first().copied().filter(|_| wires.len() == 1);
        Ok(one.map(|w| (w, ecad_electrical::wires::words::number_or_none(p.ledger.document(), w))))
    });
    Ok(Box::new(Safe(WireNumber { picked: picked.map_err(other)?, conflict: None })))
}

struct WireNumber {
    /// The wire and its net's number.
    picked: Option<(WireId, String)>,
    /// A typed number another net uses, waiting for the choice.
    conflict: Option<String>,
}

impl WireNumber {
    fn fix(&mut self, s: &mut Session, w: WireId, value: Value, conflict: Option<&str>) -> R<Step> {
        let mut params = json!({"wire": w.hex(), "value": value});
        if let Some(c) = conflict {
            params["conflict"] = json!(c);
        }
        match commit(s, "wirenumber", &params) {
            Ok(r) => {
                let n = r.get("number").and_then(Value::as_str).unwrap_or("?").to_string();
                let fixed = r.get("fixed").and_then(Value::as_bool).unwrap_or(false);
                if let Some(other_n) = r.get("swapped").and_then(Value::as_str) {
                    s.echo(format!("Swapped: this net is now {n} (fixed), the other {other_n}."));
                } else if r.get("merged").is_some() {
                    s.echo(format!("The nets are joined by continuations {n}; the net is {n} (fixed)."));
                } else if fixed {
                    s.echo(format!("Wire number {n} fixed on the whole net."));
                } else {
                    s.echo(format!("Wire number {n} released; it stays as an automatic number."));
                }
                Ok(Step::Done)
            }
            Err(e) => {
                let text = e.to_string();
                if conflict.is_none() && text.contains("is used by another net") {
                    // Never a dead end: ask which way.
                    s.echo(text);
                    self.conflict = value.as_str().map(str::to_string);
                    self.picked = Some((w, String::new()));
                    return Ok(Step::Continue);
                }
                Err(e)
            }
        }
    }

    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        if let (Some((w, _)), Some(v)) = (self.picked.clone(), self.conflict.clone()) {
            let choice = match &i {
                Input::Keyword(k) | Input::Text(k) => k.trim().to_ascii_lowercase(),
                Input::Enter => "another".into(),
                Input::Cancel => return Ok(Step::Done),
                _ => return Ok(Step::Continue),
            };
            let c = match choice.chars().next() {
                Some('s') => "swap",
                Some('a') | Some('c') => "another",
                Some('m') => "merge",
                _ => return Err(other("Type S (swap), A (another number) or M (merge).")),
            };
            self.conflict = None;
            return self.fix(s, w, json!(v), Some(c)).inspect_err(|_| {
                self.conflict = Some(v.clone());
            });
        }
        match (self.picked.clone(), i) {
            (None, Input::Point(p)) => {
                if !in_range(p) {
                    return Err(other(OUT_OF_RANGE));
                }
                let (w, _, number) = wire_under(s, p)?;
                self.picked = Some((w, number));
                Ok(Step::Continue)
            }
            (None, Input::Enter | Input::Cancel) => Ok(Step::Done),
            (None, Input::Text(t)) => Err(not_a_point(&t)),
            (None, _) => Ok(Step::Continue),
            (Some((_, n)), Input::Enter) => {
                s.echo(format!("Wire number {n} unchanged."));
                Ok(Step::Done)
            }
            (Some(_), Input::Cancel) => Ok(Step::Done),
            (Some((w, _)), Input::Text(t)) => {
                // `.` releases a fixed number.
                let value = if t.trim() == "." { Value::Null } else { json!(t.trim()) };
                self.fix(s, w, value, None)
            }
            (Some(_), _) => Ok(Step::Continue),
        }
    }
}

impl Interactive for WireNumber {
    fn name(&self) -> &'static str {
        "WIRENUMBER"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        match (&self.picked, &self.conflict) {
            (Some(_), Some(v)) => {
                let mut p =
                    Prompt::new(format!("{v} is used by another net. Swap, use another or merge?"), Accept::TEXT).kw(&["Swap", "Another", "Merge"]);
                p.default = Some("Another".into());
                p
            }
            (Some((_, n)), None) => {
                let mut p = Prompt::new("Wire number (. releases a fixed one)", Accept::TEXT);
                p.default = Some(n.clone());
                p
            }
            (None, _) => Prompt::new("Click a wire", Accept::POINT),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, "wirenumber", |s| self.step(s, i))
    }
    fn preview_objects(&self, s: &Session, _cursor: Vec2) -> Vec<Entity> {
        self.picked.as_ref().map(|(w, _)| highlight(s, *w)).unwrap_or_default()
    }
}

// ---------------------------------------------------------------- Renumber Wires

/// `renumberwires`: asks which nets, then renumbers them in one transaction.
pub(crate) fn renumberwires(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    Ok(Box::new(Safe(Renumber)))
}

struct Renumber;

impl Renumber {
    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        let scope = match &i {
            Input::Enter => "unnumbered".to_string(),
            Input::Keyword(k) | Input::Text(k) => match k.trim().to_ascii_lowercase().chars().next() {
                Some('a') => "all".into(),
                Some('u') => "unnumbered".into(),
                _ => return Err(other("Type U (unnumbered nets) or A (all automatic numbers).")),
            },
            Input::Cancel => return Ok(Step::Done),
            _ => return Ok(Step::Continue),
        };
        let r = commit(s, "renumberwires", &json!({"scope": scope}))?;
        let n = r.get("renumbered").and_then(Value::as_u64).unwrap_or(0);
        s.echo(match n {
            0 => "No net needed a new number.".to_string(),
            1 => "1 net renumbered; fixed numbers are unchanged.".to_string(),
            n => format!("{n} nets renumbered; fixed numbers are unchanged."),
        });
        Ok(Step::Done)
    }
}

impl Interactive for Renumber {
    fn name(&self) -> &'static str {
        "RENUMBERWIRES"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        let mut p = Prompt::new("Renumber which wires?", Accept::TEXT).kw(&["Unnumbered", "All"]);
        p.default = Some("Unnumbered".into());
        p
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, "renumberwires", |s| self.step(s, i))
    }
}
