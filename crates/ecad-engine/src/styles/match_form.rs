//! `matchproperties` by hand: pick what to copy from, then what takes it, as often as wanted, then Enter. Each pick
//! commits through the JSON form, so it is one undo step.

use std::collections::BTreeSet;

use ecad_canvas::doc::Handle;
use ecad_canvas::{Accept, Input, Interactive, Prompt, Session, Step};
use ecad_electrical::pages::commands::shapes::shape_of;
use ecad_electrical::styles::commands::matching::{Matchproperties, MatchpropertiesParams};
use ecad_model::{ItemId, Subject, WireId};

use crate::ProjectError;
use crate::pointer::pick::{can_start, pick, read};
use crate::project::Mapped;
use crate::properties::forms::{R, Safe, safely};

const NOTHING_THERE: &str = "Nothing there. Click a wire, a shape or a text.";
const NO_SOURCE: &str = "Only a wire, a shape or a text can be copied from.";
const NOT_WIRED: &str = "That line is no wire yet: join both of its ends first.";
const NO_WIRES: &str = "No wire was picked. A wire's properties go to other wires.";
const NO_SHAPES: &str = "No shape or text was picked. Their properties go to other shapes and texts.";

/// `matchproperties`: pick the source, or start with it selected; then what takes its properties.
pub(crate) fn matching(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    Ok(Box::new(Safe(Matching { from: None })))
}

#[derive(Clone, Copy)]
enum From {
    Wire(WireId),
    Shape(ItemId),
}

struct Matching {
    from: Option<From>,
}

/// What handles draw: wires and shapes; and whether a line among them is no wire yet.
#[derive(Default)]
struct Picked {
    wires: BTreeSet<WireId>,
    shapes: BTreeSet<ItemId>,
    unwired: bool,
}

fn picked(s: &Session, handles: &[Handle]) -> Result<Picked, ProjectError> {
    read(s, |p, page| {
        let map = &p.pages.get(&page).ok_or(ProjectError::refused(NOTHING_THERE))?.map;
        let doc = p.ledger.document();
        let lines = ecad_electrical::wires::routes::LineWires::new(doc);
        let mut out = Picked::default();
        for h in handles {
            let Some(Mapped::Item(i)) = map.get(*h) else { continue };
            match doc.representation_of_item(i).map(|(_, r)| r.subject) {
                Some(Subject::Route(r)) => match lines.wire(r) {
                    Some(w) => drop(out.wires.insert(w)),
                    None => out.unwired = true,
                },
                _ if shape_of(doc, i).is_some() => drop(out.shapes.insert(i)),
                _ => {}
            }
        }
        Ok(out)
    })
}

impl Matching {
    fn take(&mut self, s: &mut Session, handles: &[Handle]) -> Result<(), ProjectError> {
        let got = picked(s, handles)?;
        let Some(from) = self.from else {
            self.from = match (got.wires.first(), got.shapes.first()) {
                (Some(w), _) => Some(From::Wire(*w)),
                (None, Some(i)) => Some(From::Shape(*i)),
                (None, None) => return Err(ProjectError::refused(if got.unwired { NOT_WIRED } else { NO_SOURCE })),
            };
            return Ok(());
        };
        let params = match from {
            From::Wire(_) if got.wires.is_empty() => return Err(ProjectError::refused(if got.unwired { NOT_WIRED } else { NO_WIRES })),
            From::Shape(_) if got.shapes.is_empty() => return Err(ProjectError::refused(NO_SHAPES)),
            From::Wire(w) => MatchpropertiesParams { wire: Some(w), wires: got.wires.into_iter().collect(), ..Default::default() },
            From::Shape(i) => MatchpropertiesParams { shape: Some(i), shapes: got.shapes.into_iter().collect(), ..Default::default() },
        };
        let done = crate::commands::call::<Matchproperties>(s, params).map_err(|e| ProjectError::refused(e.to_string()))?;
        s.echo(format!("{} changed.", done.changed));
        Ok(())
    }
}

impl Interactive for Matching {
    fn name(&self) -> &'static str {
        "MATCHPROPERTIES"
    }
    fn begin(&mut self, s: &mut Session) -> R<Step> {
        let selected = s.selection();
        if !selected.is_empty() {
            // What is selected first is copied from; with nothing of use there it asks.
            let _ = self.take(s, &selected);
            s.set_selection(Vec::new());
        }
        Ok(Step::Continue)
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        Prompt::new(
            if self.from.is_none() { "Select the wire, shape or text to copy from" } else { "Select what takes its properties, or Enter to finish" },
            Accept::SELECT,
        )
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, "matchproperties", |s| {
            let handles = match i {
                Input::Point(p) => pick(s, p).into_iter().collect(),
                Input::Pick(hs) => hs,
                Input::Enter => return Ok(Step::Done),
                _ => return Ok(Step::Continue),
            };
            if handles.is_empty() {
                s.echo(NOTHING_THERE);
            } else if let Err(e) = self.take(s, &handles) {
                s.echo(e.to_string());
            }
            Ok(Step::Continue)
        })
    }
}
