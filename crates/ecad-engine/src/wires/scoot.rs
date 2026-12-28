//! Scoot's form: pick what stands on wires (or start with it selected), and it follows the pointer along them until the
//! next click. It stays on for the next pick until Esc. A wire's number is moved by Move text's own form.

use std::collections::BTreeSet;

use ecad_canvas::doc::{Entity, Handle};
use ecad_canvas::geom::{Mat3, Vec2};
use ecad_canvas::{Accept, Input, Interactive, Prompt, Says, Session, Step};
use ecad_electrical::commands::input::OUT_OF_RANGE;
use ecad_electrical::wires::commands::scoot::{Scoot as Command, ScootParams};
use ecad_electrical::wires::scoot::{Reach, lines, reach, stands_on_wires};
use ecad_model::{ItemKind, Primitive, Pt, RepresentationId};

use crate::ProjectError;
use crate::pointer::pick::{can_start, in_range, pick, pick_radius, pt, read};
use crate::pointer::preview::{ATTACHED_ACI, preview_entity};
use crate::project::Mapped;
use crate::properties::forms::{R, Safe, not_a_point, other, safely};
use crate::styles::interact::TextPlace;

/// A prompt that starts so takes a click where it is, not on the grid.
const PICK: &str = "Select a device, terminal, arrow, cable mark or wire number to slide";
const NOTHING: &str = "Nothing there that slides. Pick a device, terminal, arrow, cable mark or wire number.";

/// `scoot`: slide what stands on wires along them, one after the other.
pub(crate) fn scoot(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    Ok(Box::new(Safe(Scoot::default())))
}

/// What follows the pointer.
struct Held {
    moving: BTreeSet<RepresentationId>,
    /// Where the pointer has it at its own place.
    from: Pt,
    reach: Reach,
    /// All that is drawn of it.
    parts: Vec<Handle>,
}

#[derive(Default)]
struct Scoot {
    held: Option<Held>,
    number: Option<TextPlace>,
}

impl Scoot {
    /// What is drawn as `h`, when it can stand on wires.
    fn drawing_of(s: &Session, h: Handle) -> Option<RepresentationId> {
        read(s, |p, page| {
            let doc = p.ledger.document();
            let Some(map) = p.pages.get(&page).map(|v| &v.map) else { return Ok(None) };
            let rep = match map.get(h) {
                Some(Mapped::Item(i)) => doc.representation_of_item(i).map(|(id, _)| id),
                Some(Mapped::Marker(id, _)) => Some(id),
                _ => map.tag_text_of(h).map(|(id, _)| id),
            };
            Ok(rep.filter(|id| doc.representations().get(id).is_some_and(stands_on_wires)))
        })
        .ok()
        .flatten()
    }

    /// The symbol with a connection point at `p`.
    fn with_a_point_at(s: &Session, p: Vec2) -> Option<RepresentationId> {
        let near = pick_radius(s)?;
        read(s, |proj, page| {
            let doc = proj.ledger.document();
            let shown = ecad_model::connectivity::derive::connection_point_positions(doc, page);
            let at = shown.into_iter().map(|(_, id, at)| (id, at.dist(pt(p)))).filter(|(_, d)| *d <= near);
            Ok(at.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(id, _)| id).filter(|id| doc.representations().get(id).is_some_and(stands_on_wires)))
        })
        .ok()
        .flatten()
    }

    /// Takes hold of `moving`, by `from` or by its own middle.
    fn hold(&mut self, s: &Session, moving: BTreeSet<RepresentationId>, from: Option<Pt>) -> R<Step> {
        let held = read(s, |p, page| {
            let doc = p.ledger.document();
            let reach = reach(doc, page, &moving, p.tolerance)?;
            let map = &p.pages.get(&page).ok_or(ProjectError::refused(NOTHING))?.map;
            let of = |h: Handle| match map.get(h) {
                Some(Mapped::Item(i)) => doc.representation_of_item(i).map(|(id, _)| id),
                Some(Mapped::Marker(id, _)) => Some(id),
                _ => map.tag_text_of(h).map(|(id, _)| id).or_else(|| map.device_reference_part(h).map(|(id, _)| id)),
            };
            let parts = map.handles().filter(|h| of(*h).is_some_and(|id| moving.contains(&id))).collect();
            Ok(Held { from: from.unwrap_or_else(|| reach.middle()), reach, parts, moving })
        });
        self.held = Some(held.map_err(other)?);
        Ok(Step::Continue)
    }

    /// How far a click at `p` takes it, and what stops it there.
    fn by(held: &Held, p: Vec2) -> (f64, Option<ecad_electrical::wires::scoot::Stop>) {
        held.reach.go(held.reach.along(held.from, pt(p)))
    }

    fn set(&mut self, s: &mut Session, by: f64) -> R<Step> {
        let Some(held) = &self.held else { return Ok(Step::Continue) };
        let params = ScootParams { representations: held.moving.iter().copied().collect(), by };
        crate::commands::call::<Command>(s, params).map_err(|e| other(e.to_string()))?;
        self.held = None;
        s.set_selection(Vec::new());
        Ok(Step::Continue)
    }

    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        if let Some(number) = &mut self.number {
            if number.input(s, i)? == Step::Done {
                self.number = None;
                s.set_selection(Vec::new());
            }
            return Ok(Step::Continue);
        }
        match i {
            Input::Point(p) if !in_range(p) => Err(other(OUT_OF_RANGE)),
            Input::Point(p) => {
                if let Some(held) = &self.held {
                    let by = Self::by(held, p).0;
                    return self.set(s, by);
                }
                let h = pick(s, p);
                if let Some(number) = h.and_then(|h| TextPlace::holding(s, h)) {
                    self.number = Some(number?);
                    return Ok(Step::Continue);
                }
                // A wire ends on the point of a symbol: the symbol is meant.
                let rep = h.and_then(|h| Self::drawing_of(s, h)).or_else(|| Self::with_a_point_at(s, p));
                self.hold(s, [rep.ok_or_else(|| other(NOTHING))?].into(), Some(pt(p)))
            }
            // A length typed goes the way the pointer is.
            Input::Text(t) => {
                let (Some(held), Ok(far)) = (&self.held, t.trim().parse::<f64>()) else { return Err(not_a_point(&t)) };
                let back = held.reach.along(held.from, pt(s.cursor)) < 0.0;
                self.set(s, if back { -far } else { far })
            }
            Input::Enter | Input::Cancel => Ok(Step::Done),
            _ => Ok(Step::Continue),
        }
    }
}

impl Interactive for Scoot {
    fn name(&self) -> &'static str {
        "SCOOT"
    }
    fn title(&self) -> Option<&'static str> {
        self.number.as_ref().and_then(Interactive::title)
    }
    fn prompt(&self, s: &Session) -> Prompt {
        match (&self.number, &self.held) {
            (Some(n), _) => n.prompt(s),
            (None, None) => Prompt::new(PICK, Accept::POINT),
            (None, Some(_)) => Prompt::new("Click its new place along the wires, or type how far", Accept::POINT_OR_NUMBER).length(),
        }
    }
    /// What is selected slides at once: the symbols and marks together, or one wire's number.
    fn begin(&mut self, s: &mut Session) -> R<Step> {
        let selected = s.selection();
        let moving: BTreeSet<RepresentationId> = selected.iter().filter_map(|h| Self::drawing_of(s, *h)).collect();
        if !moving.is_empty() {
            return self.hold(s, moving, None);
        }
        if let Some(number) = selected.first().and_then(|h| TextPlace::holding(s, *h)) {
            self.number = Some(number?);
        }
        Ok(Step::Continue)
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, "scoot", |s| self.step(s, i))
    }
    fn leaves(&self, s: &Session) -> Vec<Handle> {
        if let Some(n) = &self.number {
            return n.leaves(s);
        }
        let Some(held) = &self.held else { return Vec::new() };
        let mut out = held.parts.clone();
        let lines = read(s, |p, page| {
            let doc = p.ledger.document();
            let Some(map) = p.pages.get(&page).map(|v| &v.map) else { return Ok(Vec::new()) };
            let changed = lines(doc, page, &held.moving, held.reach.step(1.0));
            let item = |r| ecad_electrical::wires::routes::route_item(doc, r).and_then(|(_, i, _)| map.item(i));
            Ok(changed.into_keys().filter_map(item).collect())
        });
        out.extend(lines.unwrap_or_default());
        out
    }
    /// What slides, its wires, and a bar on each side where it stops.
    fn preview_objects(&self, s: &Session, cursor: Vec2) -> Vec<Entity> {
        if let Some(n) = &self.number {
            return n.preview_objects(s, cursor);
        }
        let (Some(held), Ok(d)) = (&self.held, s.doc()) else { return Vec::new() };
        let step = held.reach.step(Self::by(held, cursor).0);
        let by = Mat3::translate(Vec2::new(step.x, step.y));
        let mut out: Vec<Entity> = Vec::new();
        let wires = read(s, |p, page| {
            let doc = p.ledger.document();
            let Some(map) = p.pages.get(&page).map(|v| &v.map) else { return Ok(Vec::new()) };
            let mut out = Vec::new();
            for (r, route) in lines(doc, page, &held.moving, step) {
                if let Some((_, i, item)) = ecad_electrical::wires::routes::route_item(doc, r)
                    && let (ItemKind::Primitive(_), Some(h)) = (&item.kind, map.item(i))
                {
                    out.push((h, route.points));
                }
            }
            Ok(out)
        });
        for (h, vertices) in wires.unwrap_or_default() {
            let line = Primitive::Polyline { vertices, closed: false, bulges: ecad_model::Bulges::STRAIGHT };
            out.extend(d.entity(h).map(|e| Entity { kind: crate::convert::kind_for_primitive(&line), ..Entity::clone(e) }));
        }
        out.extend(held.parts.iter().filter_map(|h| d.entity(*h)).map(|e| {
            let mut e = Entity::clone(e);
            e.kind.transform(&by);
            e
        }));
        let bar = |(a, b)| preview_entity(s, crate::convert::kind_for_primitive(&Primitive::Line { a, b }), ATTACHED_ACI);
        out.extend(held.reach.bars().into_iter().map(bar));
        out
    }
    fn says(&self, s: &Session, cursor: Vec2) -> Option<Says> {
        let held = self.held.as_ref()?;
        let (by, stop) = Self::by(held, cursor);
        let read_in = s.read_in();
        let far = (by.abs() * read_in.scale * 1000.0).round() / 1000.0;
        let text = format!("{far} {}", read_in.unit);
        Some(Says { text: stop.map_or(text.clone(), |w| format!("{text}. {}", w.words())), refused: false })
    }
}
