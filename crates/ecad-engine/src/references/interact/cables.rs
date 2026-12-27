//! The interactive form of Go to Reference, for every reference: a cable's end, a wire's arrow, a contact or a coil.

use crate::ProjectError;
use std::collections::BTreeSet;

use crate::references::commands::cables::{Cablegoto, CablegotoParams};
use ecad_canvas::doc::Handle;
use ecad_canvas::geom::Vec2;
use ecad_canvas::{Accept, Input, Interactive, Prompt, Session, Step};
use ecad_model::RepresentationId;

use crate::pointer::pick::{can_start, in_range, pick, pick_radius, pt, read};
use crate::project::{Mapped, Project};
use crate::properties::forms::{R, Safe, not_a_point, other, safely};
use ecad_electrical::commands::input::OUT_OF_RANGE;

/// The reference a mapped object is part of: its point item or its derived text.
fn reference_named(p: &Project, m: Mapped) -> Option<RepresentationId> {
    let doc = p.ledger.document();
    match m {
        Mapped::RefText(r) => Some(r),
        Mapped::Item(i) => doc.representation_of_item(i).filter(|(_, r)| ecad_electrical::references::cables::is_reference(r)).map(|(id, _)| id),
        _ => None,
    }
}

// ---------------------------------------------------------------- Go to Reference

/// `cablegoto`: jump at once for a selected reference, else click one; with several other ends, the one chosen.
pub(crate) fn cablegoto(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    Ok(Box::new(Safe(Goto::default())))
}

#[derive(Default)]
struct Goto {
    /// The arrow chosen and its other ends with their words, when it has several.
    ends: Option<(RepresentationId, Vec<(String, RepresentationId)>)>,
}

/// What Go to Reference found (it goes beyond cables).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Found {
    /// A cable reference end, and whether it is an orphan.
    Cable(RepresentationId, bool),
    /// A device reference source (a contact, its text, a coil, a table row) and the row's contact.
    Device(RepresentationId, Option<RepresentationId>),
}

const NOT_A_REFERENCE: &str = "That is not a reference: click a cable reference, a contact, a coil or a contact table row.";
const NOTHING_TO_GO: &str = "Nothing there. Click a cable reference, a contact or a coil.";
const ORPHAN: &str = "This reference has no other end (orphan); add its other end on another page with Add reference.";

impl Goto {
    /// The reference under a handle: a cable reference end and whether it has another end, else
    /// a device reference source.
    fn named(s: &Session, h: Handle) -> Result<Found, ProjectError> {
        read(s, |p, page| {
            let view = p.pages.get(&page).ok_or(ProjectError::refused(NOT_A_REFERENCE))?;
            let m = view.map.get(h).ok_or(ProjectError::refused(NOT_A_REFERENCE))?;
            if let Some(r) = reference_named(p, m) {
                let orphan = ecad_electrical::references::cables::all(p.ledger.document()).iter().find(|x| x.reference == r).is_none_or(|x| x.orphan);
                return Ok(Found::Cable(r, orphan));
            }
            let (r, t) = crate::references::interact::devices::device_source(p, &view.map, h).ok_or(ProjectError::refused(NOT_A_REFERENCE))?;
            Ok(Found::Device(r, t))
        })
    }

    fn go(&mut self, s: &mut Session, f: Found) -> R<Step> {
        match f {
            Found::Device(r, None) if self.several(s, r) => Ok(Step::Continue),
            Found::Cable(_, true) => Err(other(ORPHAN)),
            Found::Cable(r, false) => Self::jump(s, r),
            Found::Device(r, t) => crate::references::interact::devices::jump(s, r, t),
        }
    }

    /// Whether arrow `r` has several other ends: then they are asked for.
    fn several(&mut self, s: &Session, r: RepresentationId) -> bool {
        let ends = read(s, |p, _| Ok(ecad_electrical::continuations::end_choices(p.ledger.document(), r))).unwrap_or_default();
        self.ends = (ends.len() > 1).then_some((r, ends));
        self.ends.is_some()
    }

    fn jump(s: &mut Session, r: RepresentationId) -> R<Step> {
        let there = crate::commands::call::<Cablegoto>(s, CablegotoParams { reference: r }).map_err(|e| other(e.to_string()))?;
        s.echo(there.message);
        Ok(Step::Done)
    }

    /// The reference end under a click: a reference point or text inside the pick box first (a
    /// continued end's middle wire starts exactly on its point and would win the generic pick),
    /// then whatever the generic pick finds.
    fn under(s: &Session, p: Vec2) -> Result<Found, ProjectError> {
        let radius = pick_radius(s).unwrap_or(0.0);
        let direct = read(s, |proj, page| {
            let doc = proj.ledger.document();
            Ok(crate::references::draw::cables::reference_at(doc, page, pt(p), radius).map(|r| {
                let orphan = ecad_electrical::references::cables::all(doc).iter().find(|x| x.reference == r).is_none_or(|x| x.orphan);
                Found::Cable(r, orphan)
            }))
        })?;
        if let Some(found) = direct {
            return Ok(found);
        }
        let h = pick(s, p).ok_or(ProjectError::refused(NOTHING_TO_GO))?;
        Self::named(s, h)
    }

    fn step(&mut self, s: &mut Session, i: Input) -> R<Step> {
        if let Some((source, ends)) = &self.ends {
            let typed = match i {
                Input::Text(t) | Input::Keyword(t) => t,
                Input::Enter => ends.first().map(|(w, _)| w.clone()).unwrap_or_default(),
                _ => return Ok(Step::Continue),
            };
            let end = ends.iter().find(|(w, _)| *w == typed || w.split("  ").next() == Some(typed.trim()));
            let to = end.map(|(_, r)| *r).ok_or_else(|| other("Pick one of the ends shown."))?;
            return crate::references::interact::devices::jump(s, *source, Some(to));
        }
        match i {
            Input::Point(p) if !in_range(p) => Err(other(OUT_OF_RANGE)),
            Input::Point(p) => {
                let f = Self::under(s, p).map_err(other)?;
                self.go(s, f)
            }
            Input::Enter => Ok(Step::Done),
            Input::Text(t) => Err(not_a_point(&t)),
            _ => Ok(Step::Continue),
        }
    }
}

impl Interactive for Goto {
    fn name(&self) -> &'static str {
        "CABLEGOTO"
    }
    /// Step 0: one selected reference (its point or its text) jumps at once.
    fn begin(&mut self, s: &mut Session) -> R<Step> {
        safely(s, "cablegoto", |s| {
            let sel = s.selection();
            let found: BTreeSet<Found> = sel.iter().take(crate::commands::MAX_HANDLES).filter_map(|h| Self::named(s, *h).ok()).collect();
            match found.iter().next() {
                Some(Found::Cable(r, false)) if found.len() == 1 => Self::jump(s, *r),
                Some(Found::Cable(_, true)) if found.len() == 1 => {
                    s.echo(ORPHAN);
                    Ok(Step::Continue)
                }
                Some(f @ Found::Device(..)) if found.len() == 1 => self.go(s, *f),
                _ => Ok(Step::Continue),
            }
        })
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        match &self.ends {
            Some((_, ends)) => {
                let words: Vec<String> = ends.iter().map(|(w, _)| w.clone()).collect();
                let first = words.first().cloned().unwrap_or_default();
                Prompt::new("Go to which end?", Accept::TEXT).offer(words).default(first)
            }
            None => Prompt::new("Select a reference", Accept::POINT),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, "cablegoto", |s| self.step(s, i))
    }
}
