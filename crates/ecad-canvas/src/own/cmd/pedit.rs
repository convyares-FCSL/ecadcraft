// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! PEDIT: a polyline opened, closed, or lengthened by the shapes that meet its ends.

use std::sync::Arc as Shared;

use serde_json::{Value, json};

use super::history::take_back;
use super::join::join;
use super::params::{bad, say, str_param, targets};
use super::path::Path;
use super::pline::poly;
use super::select::{SelectPhase, Selected, free, pick_one};
use crate::own::doc::{Drawing, EntityKind, Handle};
use crate::own::geom::{PolyVertex, Segment, arc_to_bulge};
use crate::own::session::{Accept, CommandSpec, Input, Interactive, Prompt, Result, Session, Step};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("pedit", "Polyline", run)
            .menu(&["Modify", "Object", "Polyline"])
            .alias(&["pe"])
            .params("{handle, option: close|open|join, handles2? (join: the shapes to take in)} (a line or an arc becomes a polyline)")
            .interactive(|_| Ok(Box::new(PolylineM { ask: Ask::Shape, before: Vec::new() }))),
    ]
}

/// Makes a line or an arc a polyline of one piece; a polyline stays as it is.
fn as_polyline(d: &mut Drawing, h: Handle) -> Result<()> {
    let kind = free(d, h)?;
    if matches!(kind, EntityKind::LwPolyline(_)) {
        return Ok(());
    }
    let path = Path::of(kind).filter(|p| !p.closed);
    let Some([piece]) = path.as_ref().map(|p| &p.segments[..]) else { return Err(say("Object selected is not a polyline.")) };
    let bulge = if let Segment::Arc { arc, .. } = piece { arc_to_bulge(arc.sweep()) } else { 0.0 };
    let line = poly(vec![PolyVertex::with_bulge(piece.start(), bulge), PolyVertex::new(piece.end())], false, 0.0);
    Ok(d.modify_entity(h, |e| e.kind = line)?)
}

fn set_closed(d: &mut Drawing, h: Handle, closed: bool) -> Result<()> {
    as_polyline(d, h)?;
    let close = |k: &mut EntityKind| {
        if let EntityKind::LwPolyline(p) = k {
            p.closed = closed && p.vertices.len() > 1;
        }
    };
    Ok(d.modify_entity(h, |e| close(&mut e.kind))?)
}

fn is_closed(s: &Session, h: Handle) -> bool {
    s.doc().ok().and_then(|d| d.entity(h)).is_some_and(|e| matches!(&e.kind, EntityKind::LwPolyline(p) if p.closed))
}

/// Takes in those of `others` that meet an end, one after the other, and gives how many.
fn take_in(s: &mut Session, h: Handle, others: &[Handle]) -> Result<usize> {
    as_polyline(s.doc_mut()?, h)?;
    if is_closed(s, h) {
        return Err(say("Cannot join to a closed polyline."));
    }
    let before = s.doc()?.model.len();
    let others = others.iter().copied().filter(|o| *o != h && s.doc().is_ok_and(|d| free(d, *o).is_ok()));
    let shapes: Vec<Handle> = std::iter::once(h).chain(others).collect();
    if shapes.len() > 1 && meets(s, &shapes)? {
        join(s, &shapes)?;
    }
    Ok(before - s.doc()?.model.len())
}

/// Whether one of the others has an end at an end of the first.
fn meets(s: &Session, shapes: &[Handle]) -> Result<bool> {
    let d = s.doc()?;
    let ends = |h: &Handle| {
        let path = Path::of(&d.entity(*h)?.kind).filter(|p| !p.closed)?;
        Some([path.segments.first()?.start(), path.segments.last()?.end()])
    };
    let Some(((first, others), mine)) = shapes.split_first().and_then(|(h, others)| Some(((h, others), ends(h)?))) else { return Ok(false) };
    debug_assert!(!others.contains(first));
    Ok(others.iter().filter_map(ends).flatten().any(|p| mine.iter().any(|m| m.near(p, 1e-6))))
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let h = targets(s, p)?.first().copied().ok_or_else(|| bad("pedit", "`handle` is required"))?;
    match str_param(p, "option").map(str::to_ascii_lowercase).as_deref() {
        Some("close") => set_closed(s.doc_mut()?, h, true)?,
        Some("open") => set_closed(s.doc_mut()?, h, false)?,
        Some("join") => {
            let others = p.get("handles2").map(|v| targets(s, &json!({ "handles": v }))).transpose()?.unwrap_or_default();
            return Ok(json!({ "handle": h.hex(), "joined": take_in(s, h, &others)? }));
        }
        _ => return Err(bad("pedit", "`option` must be close, open or join")),
    }
    Ok(json!({ "handle": h.hex() }))
}

enum Ask {
    Shape,
    /// Whether this line or arc becomes a polyline.
    Convert(Handle),
    Change(Handle),
    Join(Handle, SelectPhase),
}

struct PolylineM {
    ask: Ask,
    before: Vec<Shared<Drawing>>,
}

impl PolylineM {
    fn shape(s: &Session, h: Handle) -> Result<Ask> {
        match free(s.doc()?, h)? {
            EntityKind::LwPolyline(_) => Ok(Ask::Change(h)),
            EntityKind::Line(_) | EntityKind::Arc(_) => Ok(Ask::Convert(h)),
            _ => Err(say("Object selected is not a polyline.")),
        }
    }
}

impl Interactive for PolylineM {
    fn name(&self) -> &'static str {
        "PEDIT"
    }
    fn begin(&mut self, s: &mut Session) -> Result<Step> {
        if let [h] = s.selection()[..]
            && let Ok(ask) = Self::shape(s, h)
        {
            self.ask = ask;
        }
        Ok(Step::Continue)
    }
    fn prompt(&self, s: &Session) -> Prompt {
        match &self.ask {
            Ask::Shape => Prompt::new("Select polyline", Accept::POINT),
            Ask::Convert(_) => {
                Prompt::new("Object selected is not a polyline. Do you want to turn it into one?", Accept::KEYWORD).kw(&["Yes", "No"]).default("Yes")
            }
            Ask::Change(h) => {
                let first = if is_closed(s, *h) { "Open" } else { "Close" };
                Prompt::new("Enter an option", Accept::KEYWORD).kw(&[first, "Join", "Undo"])
            }
            Ask::Join(_, select) => select.prompt(),
        }
    }
    fn cancelled(&mut self, s: &mut Session) {
        s.set_selection(Vec::new());
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        let before = s.state()?.doc.clone();
        let next = match (&mut self.ask, i) {
            (Ask::Shape, Input::Point(p)) => {
                let h = pick_one(s, p)?;
                let ask = Self::shape(s, h)?;
                s.set_selection(vec![h]);
                ask
            }
            (Ask::Convert(_), Input::Keyword(k)) if k == "No" => return Ok(Step::Done),
            (Ask::Convert(h), _) => {
                as_polyline(s.doc_mut()?, *h)?;
                Ask::Change(*h)
            }
            (Ask::Change(h), Input::Keyword(k)) => match k.as_str() {
                "Join" => Ask::Join(*h, SelectPhase::default()),
                "Undo" => {
                    let h = *h;
                    take_back(s, &mut self.before)?;
                    Ask::Change(h)
                }
                k => {
                    set_closed(s.doc_mut()?, *h, k == "Close")?;
                    self.before.push(before);
                    Ask::Change(*h)
                }
            },
            (Ask::Join(h, select), i) => {
                match select.feed(s, &i) {
                    Selected::More => return Ok(Step::Continue),
                    Selected::Nothing => {}
                    Selected::Done => {
                        let joined = take_in(s, *h, &select.picked)?;
                        self.before.push(before);
                        s.echo(format!("{joined} segments added to polyline"));
                    }
                }
                s.set_selection(vec![*h]);
                Ask::Change(*h)
            }
            (_, Input::Enter) => {
                s.set_selection(Vec::new());
                return Ok(Step::Done);
            }
            _ => return Ok(Step::Continue),
        };
        self.ask = next;
        Ok(Step::Continue)
    }
}
