//! `linksymbols` at the command line: pick the symbol that keeps the tag, then the others of the
//! same device, then Enter. Commits through the JSON form, so it is one undo step.

use cadcraft_engine::doc::Handle;
use cadcraft_engine::{Accept, Input, Interactive, Prompt, Session, Step};
use ecad_electrical::devices::commands::symbol_links::{Linksymbols, LinksymbolsParams};
use ecad_model::{RepresentationId, Subject};

use crate::ProjectError;
use crate::pointer::pick::{can_start, pick, read};
use crate::project::Mapped;
use crate::properties::forms::{R, Safe, other, paper_guard, safely};

const NOTHING_THERE: &str = "Nothing there. Click a symbol of a device.";
const NOT_A_SYMBOL: &str = "That is not a device's symbol.";

/// `linksymbols`: pick the leading symbol, then the others, then Enter.
pub(crate) fn linksymbols(s: &Session) -> R<Box<dyn Interactive>> {
    can_start(s)?;
    Ok(Box::new(Safe(Link { symbols: Vec::new() })))
}

struct Link {
    /// The picked symbols, the leading one first.
    symbols: Vec<RepresentationId>,
}

/// The device symbol drawn by handle `h` on the active page.
fn symbol_of(s: &Session, h: Handle) -> Result<RepresentationId, ProjectError> {
    read(s, |p, page| {
        let map = &p.pages.get(&page).ok_or(ProjectError::refused(NOTHING_THERE))?.map;
        let doc = p.ledger.document();
        let rep = match map.get(h) {
            Some(Mapped::Item(i)) => doc.representation_of_item(i).map(|(id, _)| id),
            Some(Mapped::Tag(r) | Mapped::Marker(r, _)) => Some(r),
            _ => None,
        };
        match rep.and_then(|r| doc.representations().get(&r).map(|x| (r, x))) {
            Some((r, x)) if matches!(x.subject, Subject::Device(_)) && x.form == ecad_model::Form::Symbol => Ok(r),
            _ => Err(ProjectError::refused(NOT_A_SYMBOL)),
        }
    })
}

impl Interactive for Link {
    fn name(&self) -> &'static str {
        "LINKSYMBOLS"
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        match self.symbols.len() {
            0 => Prompt::new("Select the symbol that keeps the tag", Accept::SELECT),
            1 => Prompt::new("Select a symbol to link to it", Accept::SELECT),
            n => Prompt::new(format!("Select another symbol, or Enter to link these {n}"), Accept::SELECT),
        }
    }
    fn input(&mut self, s: &mut Session, i: Input) -> R<Step> {
        paper_guard(s, &i)?;
        safely(s, "linksymbols", |s| {
            let h = match &i {
                Input::Point(p) => pick(s, *p),
                Input::Pick(hs) => hs.first().copied(),
                Input::Enter if self.symbols.len() >= 2 => {
                    let r = crate::commands::call::<Linksymbols>(s, LinksymbolsParams { symbols: self.symbols.clone() })
                        .map_err(|e| other(e.to_string()))?;
                    s.echo(format!("{} symbols of {} linked.", r.linked, r.tag));
                    return Ok(Step::Done);
                }
                Input::Enter => {
                    s.echo("Nothing linked.");
                    return Ok(Step::Done);
                }
                _ => return Ok(Step::Continue),
            };
            match h.ok_or(ProjectError::refused(NOTHING_THERE)).and_then(|h| symbol_of(s, h)) {
                Ok(r) if self.symbols.contains(&r) => s.echo("That symbol is already picked."),
                Ok(r) => self.symbols.push(r),
                Err(e) => s.echo(e.to_string()),
            }
            Ok(Step::Continue)
        })
    }
}
