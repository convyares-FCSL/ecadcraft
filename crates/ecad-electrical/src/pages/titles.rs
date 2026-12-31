//! The titles ECAD gives a generated page and a page of a panel layout, in the drawing language, and the pages that still have
//! the one it gave them.

use crate::checks::{Fill, Sentence};
use crate::language::{Language, Prints};
use crate::panel::names::{RunName, run_names};
use ecad_model::objects::panel::{Crop, PanelView};
use ecad_model::{Document, EnclosureId, GenKind, Op, Page, PageId, PageKind, PageTitle, PanelItemId};

/// What a page of an area of a mounting plate is titled by.
pub(crate) const DETAIL: &str = "detail";

/// What a page of further views of an enclosure is titled by.
pub(crate) const VIEWS: &str = "views";

/// The titles ECAD gives a generated page of kind `page`, in English: the kind's, a graphic terminal plan's, and the name of the
/// ready-made report it shows.
fn titles(page: PageKind) -> impl Iterator<Item = &'static str> {
    let kind = page.generated_kind();
    let graphic = (kind == Some(GenKind::TerminalBlocks)).then_some(crate::terminal_strips::pages::TITLE);
    let report = page.report().and_then(ecad_model::objects::report::shipped_name);
    kind.map(GenKind::title).into_iter().chain(graphic).chain(report)
}

/// The title ECAD gives a panel layout page of the location shown as `code`: `Panel layout +CP1`, and for a page of a
/// part of it `what` that is: `Panel layout +CP1 Rail 2`.
pub(crate) fn panel_title(code: &str, what: Option<Sentence>) -> Sentence {
    match what {
        Some(w) => Sentence::new("Panel layout {location} {what}").with("location", code).with("what", w),
        None => Sentence::new("Panel layout {location}").with("location", code),
    }
}

/// What a page of the rails `rails` of enclosure `e`, or of one of its fitted plates, is titled by: their names, in the order given.
pub(crate) fn rails_shown(doc: &Document, e: EnclosureId, rails: &[PanelItemId]) -> Sentence {
    let names = run_names(doc, e);
    let of = |r: &PanelItemId| names.iter().find(|(x, _)| x == r).map(|(_, n)| n.sentence());
    Sentence::subject(Fill::Saids(rails.iter().filter_map(of).collect()))
}

/// The title of a panel layout page of enclosure `e`, showing `view` of it.
fn title_of_panel(doc: &Document, e: EnclosureId, view: &PanelView) -> Option<Sentence> {
    let what = match (view.plate(), view.crop()) {
        (Some(plate), _) => Some(rails_shown(doc, e, &[plate])),
        (None, None) => (!view.is_overview()).then(|| Sentence::new(VIEWS)),
        (None, Some(crop)) => Some(part_shown(doc, e, crop)?),
    };
    let code = doc.project().location_designation(doc.enclosures().get(&e)?.location)?;
    Some(panel_title(&code, what))
}

/// What the page of part `crop` of a face of enclosure `e` is titled by.
fn part_shown(doc: &Document, e: EnclosureId, crop: Crop) -> Option<Sentence> {
    match crop {
        Crop::Rail(r) => Some(rails_shown(doc, e, &[r])),
        Crop::Rails { first, last } => {
            let rails: Vec<PanelItemId> = run_names(doc, e).into_iter().filter(|(_, n)| matches!(n, RunName::Rail(_))).map(|(r, _)| r).collect();
            let at = |x: PanelItemId| rails.iter().position(|r| *r == x);
            Some(rails_shown(doc, e, rails.get(at(first)?..=at(last)?)?))
        }
        Crop::Rect { .. } => Some(Sentence::new(DETAIL)),
    }
}

/// The title of `page` as ECAD gave it, as a sentence that reads in any language: `None` for one a person named.
fn title_given(doc: &Document, page: &Page) -> Option<Sentence> {
    let lang = Language::of(doc);
    let of_kind = || titles(page.kind).map(Sentence::new);
    let of_panel = || match page.kind {
        PageKind::PanelLayout { enclosure, view, .. } => title_of_panel(doc, enclosure, &view),
        _ => None,
    };
    of_kind().chain(of_panel()).find(|t| lang.said(t) == page.title.as_str())
}

/// A page whose title is still the one ECAD gave it.
#[derive(Debug, Clone, PartialEq)]
pub struct Titled {
    page: PageId,
    said: Sentence,
    title: PageTitle,
}

/// The drawing language of `doc`, and its pages titled by ECAD; one that somebody renamed is not among them.
pub fn titled(doc: &Document) -> (Language, Vec<Titled>) {
    let given = |(id, p): (&PageId, &Page)| Some(Titled { page: *id, said: title_given(doc, p)?, title: p.title.clone() });
    (Language::of(doc), doc.pages().iter().filter_map(given).collect())
}

/// The ops that give each page of `before` ([`titled`] before a change) its title in `doc`'s drawing language, when the
/// change was one of language. A page the change itself renamed keeps that name.
pub fn titles_followed(doc: &Document, before: &(Language, Vec<Titled>)) -> Vec<Op> {
    let lang = Language::of(doc);
    if lang == before.0 {
        return Vec::new();
    }
    let mut ops = Vec::new();
    for t in &before.1 {
        let Some(was) = doc.pages().get(&t.page).filter(|p| p.title == t.title) else { continue };
        let Some(title) = PageTitle::new(&lang.said(&t.said)).ok().filter(|x| *x != t.title) else { continue };
        ops.push(Op::ModifyPage { id: t.page, before: was.clone(), after: Page { title, ..was.clone() } });
    }
    ops
}
