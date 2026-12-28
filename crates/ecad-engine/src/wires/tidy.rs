//! Tidy wires' form: the wires selected are drawn again at once; with none selected, each wire clicked is, until Esc.

use std::collections::BTreeSet;

use ecad_canvas::doc::Handle;
use ecad_canvas::{Accept, Input, Interactive, Prompt, Session, Step};
use ecad_electrical::commands::input::OUT_OF_RANGE;
use ecad_electrical::wires::commands::tidy::{Tidywires, TidywiresParams};
use ecad_model::{RouteId, Subject};

use crate::pointer::pick::{can_start, in_range, pick, read};
use crate::project::Mapped;
use crate::properties::forms::{R, Safe, other, safely};

const PICK: &str = "Select a wire to tidy";
const NO_WIRE: &str = "There is no wire there.";

/// `tidywires`: draw the picked wires' lines again.
pub(crate) fn tidywires(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    Ok(Box::new(Safe(Tidy)))
}

struct Tidy;

/// The wires' lines among `handles` on the active page.
fn lines_of(s: &Session, handles: &[Handle]) -> BTreeSet<RouteId> {
    let found = read(s, |p, page| {
        let doc = p.ledger.document();
        let Some(map) = p.pages.get(&page).map(|v| &v.map) else { return Ok(BTreeSet::new()) };
        let line = |h: &Handle| match map.get(*h)? {
            Mapped::Item(i) => match doc.representation_of_item(i)?.1.subject {
                Subject::Route(r) => Some(r),
                _ => None,
            },
            _ => None,
        };
        Ok(handles.iter().filter_map(line).collect())
    });
    found.unwrap_or_default()
}

fn run(s: &mut Session, routes: BTreeSet<RouteId>) -> R<()> {
    let params = TidywiresParams { routes: routes.into_iter().collect() };
    crate::commands::call::<Tidywires>(s, params).map_err(|e| other(e.to_string()))?;
    Ok(())
}

impl Interactive for Tidy {
    fn name(&self) -> &'static str {
        "TIDYWIRES"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        Prompt::new(PICK, Accept::POINT)
    }
    fn begin(&mut self, s: &mut Session) -> R<Step> {
        let lines = lines_of(s, &s.selection().to_vec());
        if lines.is_empty() {
            return Ok(Step::Continue);
        }
        run(s, lines)?;
        Ok(Step::Done)
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        safely(s, "tidywires", |s| match i {
            Input::Point(p) if !in_range(p) => Err(other(OUT_OF_RANGE)),
            Input::Point(p) => {
                let lines = pick(s, p).map(|h| lines_of(s, &[h])).filter(|l| !l.is_empty()).ok_or_else(|| other(NO_WIRE))?;
                run(s, lines)?;
                Ok(Step::Continue)
            }
            Input::Enter | Input::Cancel => Ok(Step::Done),
            _ => Ok(Step::Continue),
        })
    }
}
