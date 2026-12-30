//! Folder start numbers, Renumber pages, deleting a
//! page, and the Checks rows of page types and folder starts.
//!
//! # Semantics
//! - A folder's **start number** is the project property `folder.<folder id>.start`: 1 to 6
//!   digits, leading zeros setting the width. Setting it renumbers nothing. The first page added
//!   to a folder with one takes it (`ecad_engine::pages::commands::sheets::new_page_ops_at`).
//! - **Renumber pages** walks the book order. The first page in a folder with a start number begins that folder's
//!   **run**; every other page is numbered on from the page before it, so a folder with no start number goes on where the
//!   one before it stopped. The pages before any such folder are the book's run, from `1`. Each run counts from its start
//!   by the project's step. A number given in this renumber, a
//!   continuation sheet's number, or a number in another run's span is skipped, never
//!   refused. One transaction; nothing written when nothing changes.
//! - `deletepage` removes generated pages only: they store nothing but their properties, so undo
//!   restores them exactly. A drawn page is refused before anything is written.
//!
//! # Update map
//! The Checks rows here ([`check_rows`]) are worked out again only after an effect [`touches_checks`]
//! names: a `folder.*.start` property, a page's folder or type, a page or folder added or removed,
//! a page type record. Renumber runs on request (O(pages)).

use std::collections::{BTreeMap, BTreeSet};

use crate::CmdError;
use ecad_model::document::book::{self, Book, MAX_FOLDER_DEPTH};
use ecad_model::{Document, FolderId, ObjectRef, PageId, StyleRef};
use serde_json::{Value, json};

use crate::checks::{About, Check, Fill, Kind, Object, Sentence};
use crate::pages::generated;
use crate::reports::kept::ReportModels;
use crate::styles::page as ptype;
use ecad_model::GenKind;

/// Most characters of a page number.
pub(crate) const MAX_NUMBER_CHARS: usize = 12;

/// Most characters of a start number.
pub(crate) const MAX_START_DIGITS: usize = 6;
/// The refusal for a start number that is not 1–6 digits.
pub const BAD_START: &str = "A start number is 1 to 6 digits.";
/// The refusal for deleting a panel layout page: it goes with its enclosure.
pub const LAYOUT_PAGE: &str = "A panel layout page goes with its enclosure: delete the enclosure (deleteenclosure {\"location\": \"+CP1\"}).";
/// Whether `deletepage` takes `page`: any page but a panel layout page (which goes with its enclosure), and the drilling drawing of a
/// fitted plate. What is drawn on it goes with it, as erasing all of it would take it.
pub fn deletable(doc: &Document, page: PageId) -> bool {
    doc.pages().get(&page).is_some_and(|p| !matches!(p.kind, ecad_model::PageKind::PanelLayout { .. }) || p.kind.plate().is_some())
}

/// Why a panel layout page is not duplicated.
pub const LAYOUT_ONCE: &str =
    "A panel layout page is not duplicated: its enclosure has one layout. Add a page of one of its rails instead (New page).";

/// What is drawn on `page` that a copy of it leaves out, as a paste does.
pub fn not_copied(doc: &Document, page: PageId) -> Vec<&'static str> {
    let drawn = |what: &dyn Fn(ecad_model::Subject) -> bool| doc.representations_on(page).any(|(_, r)| what(r.subject));
    let aid = |wanted: fn(&ecad_model::objects::aid::Aid) -> bool| {
        drawn(&|s| matches!(s, ecad_model::Subject::Aid(a) if doc.aids().get(&a).is_some_and(wanted)))
    };
    [
        (drawn(&|s| matches!(s, ecad_model::Subject::Cable(_))), "cables"),
        (aid(|a| matches!(a, ecad_model::objects::aid::Aid::Continuation { .. })), "reference arrows"),
        (aid(|a| matches!(a, ecad_model::objects::aid::Aid::Box(_))), "location boxes"),
        (aid(|a| a.as_outline().is_some()), "device outlines"),
        (aid(|a| a.as_overview().is_some()), "PLC overviews"),
        (doc.underlay_on(page).is_some(), "the background drawing"),
    ]
    .into_iter()
    .filter_map(|(there, what)| there.then_some(what))
    .collect()
}

/// Whether `t` is a start number: 1 to 6 ASCII digits.
pub(crate) fn is_start(t: &str) -> bool {
    t.len() <= MAX_START_DIGITS && ecad_model::naming::words::is_digits(t)
}

/// `folder`'s start number (`Folder.start`), when it has a valid one.
pub fn start_of(doc: &Document, folder: FolderId) -> Option<String> {
    doc.folders().get(&folder)?.start.as_ref().map(|s| s.as_str().trim()).filter(|s| is_start(s)).map(str::to_string)
}

/// Each page in book order with the run it is numbered in: that of the last folder with a start number begun at or before it,
/// `None` the book's own from 1. A folder's run begins at the first page in it or in a folder inside it, unless a nearer
/// folder has a start number of its own.
fn page_runs(doc: &Document, book: &Book) -> Vec<(PageId, Option<FolderId>)> {
    let mut entered: BTreeSet<FolderId> = BTreeSet::new();
    let mut run = None;
    let numbered = book.order.iter().map(|page| {
        let path = book::folder_path(doc, *page);
        if let Some(started) = path.iter().rev().find(|f| start_of(doc, **f).is_some())
            && !entered.contains(started)
        {
            run = Some(*started);
        }
        entered.extend(path);
        (*page, run)
    });
    numbered.collect()
}

/// Whether `page` is in `folder` or one of its sub-folders.
fn within(doc: &Document, page: PageId, folder: FolderId) -> bool {
    let mut at = book::folder_of(doc, page).filter(|f| doc.folders().contains_key(f));
    for _ in 0..=MAX_FOLDER_DEPTH {
        match at {
            Some(f) if f == folder => return true,
            Some(f) => at = doc.folders().get(&f).and_then(|x| x.parent),
            None => return false,
        }
    }
    false
}

/// A run's start: its value and width (`01` → 1, width 2).
fn start_value(doc: &Document, run: Option<FolderId>) -> (u64, usize) {
    run.and_then(|f| start_of(doc, f)).and_then(|s| s.parse::<u64>().ok().map(|n| (n, s.len()))).unwrap_or((1, 1))
}

fn fmt(n: u64, width: usize) -> String {
    format!("{n:0width$}")
}

/// One run's pages in book order, with their sheet counts.
type Runs = BTreeMap<Option<FolderId>, Vec<(PageId, usize)>>;

fn runs(doc: &Document, book: &Book, reports: Option<&ReportModels>) -> Runs {
    let mut out: Runs = BTreeMap::new();
    for (p, run) in page_runs(doc, book) {
        out.entry(run).or_default().push((p, generated::sheets_of(doc, p, reports).max(1)));
    }
    out
}

/// The numbers each run would give if nothing else were in the way: its span, from its start by
/// the step, a multi-sheet page taking one number per sheet.
fn spans(doc: &Document, runs: &Runs) -> BTreeMap<Option<FolderId>, BTreeSet<u64>> {
    let step = u64::from(doc.settings().page_number_step().max(1));
    runs.iter()
        .map(|(run, pages)| {
            let (mut n, _) = start_value(doc, *run);
            let mut set = BTreeSet::new();
            for (_, k) in pages {
                for i in 0..*k as u64 {
                    set.insert(n.saturating_add(i));
                }
                n = n.saturating_add(*k as u64 - 1).saturating_add(step);
            }
            (*run, set)
        })
        .collect()
}

/// Where two runs' spans meet: the run that reaches into the other, the other, and the first
/// number they share. Each pair once, the earlier start first.
pub fn overlaps(doc: &Document, reports: Option<&ReportModels>) -> Vec<(Option<FolderId>, Option<FolderId>, u64)> {
    let book = Book::of(doc);
    let rs = runs(doc, book, reports);
    let sp = spans(doc, &rs);
    let mut out = Vec::new();
    let keys: Vec<Option<FolderId>> = sp.keys().copied().collect();
    for (i, a) in keys.iter().enumerate() {
        for b in keys.iter().skip(i + 1) {
            let (Some(sa), Some(sb)) = (sp.get(a), sp.get(b)) else { continue };
            if let Some(n) = sa.intersection(sb).next() {
                let (lo, hi) = if start_value(doc, *a).0 <= start_value(doc, *b).0 { (*a, *b) } else { (*b, *a) };
                out.push((lo, hi, *n));
            }
        }
    }
    out
}

/// The overlap row's words: `Folder Schematic's numbers run into Terminal's.`
pub(crate) fn overlap_sentence(doc: &Document, from: Option<FolderId>, into: Option<FolderId>, n: u64) -> Sentence {
    let name = |run: Option<FolderId>| run.and_then(|f| doc.folders().get(&f)).map(|f| f.name.to_string());
    let width = start_value(doc, into).1;
    let said = match (name(from), name(into)) {
        (Some(a), Some(b)) => Sentence::new("Folder {from}'s numbers run into {into}'s ({n}).").with("from", Fill::own(a)).with("into", Fill::own(b)),
        (Some(a), None) => Sentence::new("Folder {from}'s numbers run into the book's ({n}).").with("from", Fill::own(a)),
        (None, Some(b)) => Sentence::new("The book's numbers run into {into}'s ({n}).").with("into", Fill::own(b)),
        (None, None) => Sentence::new("The book's numbers run into the book's ({n})."),
    };
    // Which number they meet at is a place, not a fact: it moves with every page added.
    said.with("n", Fill::names(from.into_iter().chain(into).map(About::Folder), fmt(n, width)))
}

/// What [`renumber`] would write: each page whose number changes, with its new number.
pub fn renumber(doc: &Document, reports: Option<&ReportModels>, scope: Option<FolderId>) -> Vec<(PageId, String)> {
    let book = Book::of(doc);
    let step = u64::from(doc.settings().page_number_step().max(1));
    let rs = runs(doc, book, reports);
    let sp = spans(doc, &rs);
    let in_scope = |p: PageId| scope.is_none_or(|f| within(doc, p, f));
    // Numbers in use that stay: every sheet of the pages outside the scope.
    let mut used: BTreeSet<String> = book
        .order
        .iter()
        .filter(|p| !in_scope(**p))
        .flat_map(|p| generated::sheet_numbers(doc, book, *p, reports))
        .map(|n| n.to_ascii_lowercase())
        .collect();
    let mut out = Vec::new();
    // Lowest start first; a run skips past the spans of the runs that start after it (Schematic
    // past 299 skips Terminal's 300s), never the other way round.
    let mut order: Vec<(&Option<FolderId>, &Vec<(PageId, usize)>)> = rs.iter().collect();
    order.sort_by_key(|(run, _)| start_value(doc, **run).0);
    for (run, pages) in order {
        let (mut n, width) = start_value(doc, *run);
        let mine = start_value(doc, *run).0;
        let others: BTreeSet<u64> =
            sp.iter().filter(|(r, _)| *r != run && start_value(doc, **r).0 > mine).flat_map(|(_, s)| s.iter().copied()).collect();
        for (p, k) in pages {
            let k64 = *k as u64;
            if !in_scope(*p) {
                // It keeps its number, and the next goes on from it.
                if let Some(kept) = book.number(doc, *p).parse::<u64>().ok().filter(|m| *m >= mine) {
                    n = kept.saturating_add(k64 - 1).saturating_add(step);
                }
                continue;
            }
            // Bounded: each step passes at least one blocked number, and there are at most
            // (pages + their sheets) of them.
            let mut tries = 0usize;
            loop {
                let free = (0..k64).all(|i| {
                    let m = n.saturating_add(i);
                    !others.contains(&m) && !used.contains(&fmt(m, width).to_ascii_lowercase())
                });
                let fits = fmt(n.saturating_add(k64.saturating_sub(1)), width).len() <= MAX_NUMBER_CHARS;
                if (free && fits) || tries > 1_000_000 {
                    break;
                }
                n = n.saturating_add(1);
                tries += 1;
            }
            let number = fmt(n, width);
            for i in 0..k64 {
                used.insert(fmt(n.saturating_add(i), width).to_ascii_lowercase());
            }
            let stored = book::stored_number(doc, *p);
            if stored.is_none_or(|s| s != number) {
                out.push((*p, number));
            }
            n = n.saturating_add(k64 - 1).saturating_add(step);
        }
    }
    // Book order, so the transaction reads front to back.
    let pos: BTreeMap<PageId, usize> = book.order.iter().enumerate().map(|(i, p)| (*p, i)).collect();
    out.sort_by_key(|(p, _)| pos.get(p).copied().unwrap_or(usize::MAX));
    out
}

/// The type `newpage` gives a page: `type` read as a page type ID or name,
/// checked against `generated`. `Ok(None)`: no type and no generated kind (a page as before).
///
/// # Errors
/// In words: no such type, a generated-only type with no kind, a kind the type does not hold.
pub(crate) fn newpage_type(doc: &Document, ty: Option<&str>, kind: Option<GenKind>) -> Result<Option<StyleRef>, CmdError> {
    let Some(t) = ty.map(str::trim).filter(|t| !t.is_empty()) else {
        return Ok(kind.map(|k| ptype::derived(Some(k))));
    };
    let id = crate::styles::find(doc, &crate::styles::page::CATALOGUE, t)?;
    if ptype::panel_only(&id) {
        return Err(CmdError::refused(ptype::PANEL_BY_LOCATION));
    }
    match kind {
        None if ptype::generated_only(&id) => Err(CmdError::refused(ptype::generated_refusal(doc, &id))),
        Some(k) if ptype::draw_of(doc, &id).holds != ptype::holds_of_kind(k) => Err(CmdError::refused(ptype::kind_refusal(k))),
        _ => Ok(Some(id)),
    }
}

/// A fix of a page type or folder start row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PageFix {
    /// **Use its usual type**: clear the page's own `page.type`, so it takes its derived type.
    UseDerived(PageId),
    /// **Remove**: clear a folder start key (the folder may be gone).
    RemoveStart(FolderId),
}

impl PageFix {
    /// The button's words.
    pub fn label(self) -> &'static str {
        match self {
            PageFix::UseDerived(_) => "Use its usual type",
            PageFix::RemoveStart(_) => "Remove",
        }
    }

    /// The command and parameters the fix runs (one transaction).
    pub fn command(self) -> (&'static str, Value) {
        match self {
            PageFix::UseDerived(p) => {
                ("setdefault", json!({"key": ecad_model::document::sheet::PAGE_TYPE_KEY, "level": "page", "page": p.hex(), "reset": true}))
            }
            PageFix::RemoveStart(f) => ("folderprops", json!({"folder": f.hex(), "start": null})),
        }
    }

    /// The command as one line (the Checks panel runs it through the command path).
    pub fn line(self) -> String {
        let (c, p) = self.command();
        format!("{c} {p}")
    }
}

/// Whether `effect` changes which pages have checks and references off: a
/// page's type moved to or from such a type, such a page added or removed, a type record whose
/// `checks` changed. Looked up in `doc` (call it on the state before and after).
pub(crate) fn checks_changed(doc: &Document, effect: &ecad_model::document::effect::Effect<'_>) -> bool {
    use ecad_model::document::effect::Effect;
    let off = |page: &ecad_model::Page| !ecad_model::document::sheet::type_checks(doc, &ecad_model::document::sheet::page_type_of(doc, page));
    match effect {
        Effect::Page { before: Some(b), after: Some(a), index_before: None, index_after: None, .. } => {
            b.page_type != a.page_type && (off(b) || off(a))
        }
        // Added, removed, or both (a move).
        Effect::Page { before, after, .. } => before.is_some_and(off) || after.is_some_and(off),
        Effect::Style { catalogue: ecad_model::StyleCatalogue::Page, before, after, .. } => {
            let c = |r: Option<&ecad_model::StyleRecord>| r.and_then(|r| r.body.page()).and_then(|p| p.checks);
            c(*before) != c(*after)
        }
        Effect::Layer { .. }
        | Effect::Item { .. }
        | Effect::Device { .. }
        | Effect::DeviceDefinition { .. }
        | Effect::ConnectionPoint { .. }
        | Effect::Rep { .. }
        | Effect::Wire { .. }
        | Effect::Route { .. }
        | Effect::Cable { .. }
        | Effect::Prop { .. }
        | Effect::Definition { .. }
        | Effect::Settings { .. }
        | Effect::Version { .. }
        | Effect::Folder { .. }
        | Effect::Style { .. }
        | Effect::Standard { .. }
        | Effect::FieldRule { .. }
        | Effect::CheckChoice
        | Effect::BomOrder
        | Effect::OutputSet
        | Effect::Report
        | Effect::Designation { .. }
        | Effect::Project { .. }
        | Effect::Aid { .. }
        | Effect::LoosePart { .. }
        | Effect::Enclosure { .. }
        | Effect::PanelItem { .. }
        | Effect::Underlay { .. }
        | Effect::Image { .. }
        | Effect::Attachment { .. }
        | Effect::PlacedImage { .. }
        | Effect::DeviceLink { .. } => false,
    }
}

/// Whether `effect` can change [`check_rows`].
pub(crate) fn touches_checks(effect: &ecad_model::document::effect::Effect<'_>) -> bool {
    use ecad_model::document::effect::Effect;
    match effect {
        Effect::Page { before: Some(before), after: Some(after), index_before: None, index_after: None, .. } => {
            before.folder != after.folder || before.number != after.number || before.page_type != after.page_type
        }
        // Added, removed, or both (a move).
        Effect::Page { .. } | Effect::Folder { .. } => true,
        Effect::Settings { before, after } => before.page_number_step != after.page_number_step,
        Effect::Style { catalogue, .. } => *catalogue == ecad_model::StyleCatalogue::Page,
        Effect::Layer { .. }
        | Effect::Item { .. }
        | Effect::Device { .. }
        | Effect::DeviceDefinition { .. }
        | Effect::ConnectionPoint { .. }
        | Effect::Rep { .. }
        | Effect::Wire { .. }
        | Effect::Route { .. }
        | Effect::Cable { .. }
        | Effect::Prop { .. }
        | Effect::Definition { .. }
        | Effect::Version { .. }
        | Effect::Standard { .. }
        | Effect::FieldRule { .. }
        | Effect::CheckChoice
        | Effect::BomOrder
        | Effect::OutputSet
        | Effect::Report
        | Effect::Designation { .. }
        | Effect::Project { .. }
        | Effect::Aid { .. }
        | Effect::LoosePart { .. }
        | Effect::Enclosure { .. }
        | Effect::PanelItem { .. }
        | Effect::Underlay { .. }
        | Effect::Image { .. }
        | Effect::Attachment { .. }
        | Effect::PlacedImage { .. }
        | Effect::DeviceLink { .. } => false,
    }
}

/// The Checks rows for page types: a page type that is not found, a type field
/// that is not read, a folder start key that is not read, runs that overlap.
pub fn check_rows(doc: &Document) -> Vec<Check> {
    let mut out = Vec::new();
    let row = |kind, page, said: Sentence| Check { kind, page, at: None, object: Object::None, said, fix: None };
    // A `page.type` naming no type, through the style-choice index (explicit choices only).
    for (value, key, o) in doc.style_choices() {
        if key != ecad_model::document::sheet::PAGE_TYPE_KEY {
            continue;
        }
        let ObjectRef::Page(p) = o else { continue };
        if StyleRef::parse(value).is_some_and(|id| ecad_model::document::sheet::page_type_exists(doc, &id)) {
            continue;
        }
        let used = ecad_model::registry::styles::name(doc, &crate::styles::page::CATALOGUE, &ptype::type_of(doc, p));
        let said = Sentence::new("Page {page}: page type {value} not found; drawn as {used}")
            .with("page", Fill::own(book::page_number(doc, p)))
            .with("value", format!("{value:?}"))
            .with("used", used);
        let mut r = row(Kind::PageTypeUnknown, Some(p), said);
        r.fix = Some(crate::checks::Fix::Page(PageFix::UseDerived(p)));
        out.push(r);
    }
    // A type record holds typed values only; a value its field does not take
    // does not read, so there is nothing to report about type records here.
    // Folder start numbers that are not 1–6 digits (a page number is stored).
    for (id, f) in doc.folders() {
        if f.start.as_ref().is_some_and(|s| !is_start(s.as_str().trim())) {
            let mut r = row(
                Kind::FolderStartUnknown,
                None,
                Sentence::new("Folder {name}'s start number is not 1 to 6 digits").with("name", Fill::name(About::Folder(*id), f.name.to_string())),
            );
            r.fix = Some(crate::checks::Fix::Page(PageFix::RemoveStart(*id)));
            out.push(r);
        }
    }
    // Runs that reach each other.
    for (a, b, n) in overlaps(doc, None) {
        let page = runs_first_page(doc, b);
        out.push(row(Kind::FolderRunsOverlap, page, overlap_sentence(doc, a, b, n)));
    }
    out
}

fn runs_first_page(doc: &Document, run: Option<FolderId>) -> Option<PageId> {
    page_runs(doc, Book::of(doc)).into_iter().find(|(_, r)| *r == run).map(|(p, _)| p)
}

/// Every folder start number: folder → start, for the Book.
pub fn starts(doc: &Document) -> BTreeMap<FolderId, String> {
    doc.folder_order().iter().filter_map(|f| start_of(doc, *f).map(|s| (*f, s))).collect()
}

/// The start number a new folder is offered: the next hundred above every page number's leading
/// digits and every folder start in use (`01`, `100`–`155`, `600`, `700` → `800`; an empty book →
/// `100`), capped at a start's six digits.
pub fn next_start(doc: &Document) -> String {
    let lead = |t: &str| t.chars().take_while(char::is_ascii_digit).collect::<String>().parse::<u64>().ok();
    let pages = doc.pages().values().filter_map(|p| p.number.as_ref().and_then(|n| lead(&n.to_string())));
    let starts = doc.folder_order().iter().filter_map(|f| start_of(doc, *f)).filter_map(|s| lead(&s));
    let high = pages.chain(starts).max().unwrap_or(0);
    let next = (high / 100).saturating_add(1).saturating_mul(100);
    next.min(999_999).to_string()
}

/// Every folder as a path of names from the top (`Control / Motors`), in path order: what a
/// person picks a folder by.
pub fn folder_paths(doc: &Document) -> Vec<(FolderId, String)> {
    let mut out: Vec<(FolderId, String)> = doc
        .folder_order()
        .iter()
        .filter_map(|id| {
            let mut names = Vec::new();
            let mut at = Some(*id);
            for _ in 0..=MAX_FOLDER_DEPTH {
                let Some(f) = at else { break };
                let folder = doc.folders().get(&f)?;
                names.push(folder.name.to_string());
                at = folder.parent;
            }
            names.reverse();
            Some((*id, names.join(" / ")))
        })
        .collect();
    out.sort_by(|a, b| a.1.cmp(&b.1));
    out
}
