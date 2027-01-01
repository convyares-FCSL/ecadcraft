//! The page, project, folder and revision commands' rules:
//! folders, page numbers and page properties, project properties and
//! settings, the tag style, and the pending revision and its issue. Each function reads the
//! document and returns the ops to commit and what to report.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

use ecad_model::document::book::{self, Book, FUNCTION_KEY, LOCATION_KEY, MAX_FOLDER_DEPTH, PageNo};
use ecad_model::document::page::{PageKind, PageTitle};
use ecad_model::document::sheet::SheetSpec;
use ecad_model::naming::tag::{self, CASE_KEY, Case, DASH_KEY, TAG_KEY};
use ecad_model::{
    DeviceId, Document, Folder, FolderId, IdAllocator, Ledger, ObjectRef, Op, Page, PageId, ProjectSettings, Properties, ReferenceStyle, StyleRef,
};

use crate::defaults::strip_pages;
use crate::error::{CmdError, msg};
use crate::locations::designations::{self, Aspect, Pending};
use crate::pages::frames::{COMPANY, CUSTOMER, DRAWING_NUMBER, NOTICE, PROJECT_NUMBER, SITE, STATUS, TITLE};
use crate::pages::laid_out::ReportPages;
use crate::pages::page_types::MAX_NUMBER_CHARS;
use crate::releases::revisions::{self, FIELDS, Revision};
use crate::symbols::proposals::{self, Mode, Planned};
use ecad_model::GenKind;

/// Most characters in a page title.
pub const MAX_PAGE_TITLE: usize = ecad_model::document::page::MAX_PAGE_TITLE;
/// The project property keys the dialog and the title block use, in order.
pub const PROJECT_KEYS: [&str; 10] = [TITLE, DRAWING_NUMBER, PROJECT_NUMBER, CUSTOMER, SITE, COMPANY, NOTICE, STATUS, FUNCTION_KEY, LOCATION_KEY];
/// Most characters of a free property key.
pub const MAX_KEY_CHARS: usize = 40;
/// The page-number step's range.
pub(crate) const MAX_STEP: u32 = ecad_model::naming::builtins::MAX_PAGE_NUMBER_STEP;

/// A `SetProperty` of `key` on `object` (whose properties are `props`) to `after`, when it changes.
fn set(object: ObjectRef, props: Option<&Properties>, key: &str, after: Option<String>) -> Option<Op> {
    let before = props.and_then(|p| p.get(key)).cloned();
    (before != after).then(|| Op::SetProperty { object, key: key.to_string(), before, after })
}

/// A value under the property rules (trimmed, 200 characters, no control characters; `function`
/// starts with `=`, `location` with `+`; empty clears).
fn value(doc: &Document, key: &str, v: Option<&str>) -> Result<Option<String>, CmdError> {
    crate::devices::json::property_value(doc, key, v)
}

/// What a page's or the project's new function or location does (`proposal`; none proposes).
pub(crate) fn proposal_mode(word: Option<proposals::ProposalWord>) -> Mode {
    word.map_or(Mode::Propose, Mode::from)
}

/// A page title: 1 to [`MAX_PAGE_TITLE`] characters after trimming, one line, no hidden
/// characters ([`PageTitle`]).
///
/// # Errors
/// [`msg::PAGE_TITLE`].
pub fn page_title(text: &str) -> Result<PageTitle, CmdError> {
    PageTitle::new(text).map_err(|_| CmdError::refused(msg::PAGE_TITLE))
}

// ---------------------------------------------------------------- folders

/// A folder name: 1 to [`ecad_model::MAX_FOLDER_NAME`] characters after trimming, no control or hidden
/// characters.
///
/// # Errors
/// In words.
pub fn folder_name(text: &str) -> Result<ecad_model::FolderName, CmdError> {
    ecad_model::FolderName::new(text).map_err(|_| CmdError::refused(msg::FOLDER_NAME))
}

/// That folder `f`, when given, exists.
///
/// # Errors
/// [`CmdError::NotFound`].
pub fn check_folder(doc: &Document, f: Option<FolderId>) -> Result<(), CmdError> {
    match f {
        Some(f) if !doc.folders().contains_key(&f) => Err(CmdError::NotFound(ecad_model::Noun::Folder)),
        _ => Ok(()),
    }
}

/// The folder `f`.
fn folder(doc: &Document, f: FolderId) -> Result<Folder, CmdError> {
    doc.folders().get(&f).cloned().ok_or(CmdError::NotFound(ecad_model::Noun::Folder))
}

/// The folders whose parent is `parent`, in folder order.
fn siblings(doc: &Document, parent: Option<FolderId>) -> Vec<FolderId> {
    doc.folder_order().iter().copied().filter(|f| doc.folders().get(f).is_some_and(|x| x.parent == parent)).collect()
}

fn check_sibling_name(doc: &Document, parent: Option<FolderId>, name: &str, except: Option<FolderId>) -> Result<(), CmdError> {
    let clash = siblings(doc, parent)
        .into_iter()
        .filter(|f| Some(*f) != except)
        .any(|f| doc.folders().get(&f).is_some_and(|x| x.name.eq_ignore_ascii_case(name)));
    if clash {
        return Err(CmdError::refused(format!("There is already a folder \"{name}\" here.")));
    }
    Ok(())
}

fn too_deep() -> CmdError {
    CmdError::refused(format!("Folders nest at most {MAX_FOLDER_DEPTH} deep."))
}

fn depth_of(doc: &Document, parent: Option<FolderId>) -> usize {
    parent.and_then(|p| book::folder_depth(doc, p)).unwrap_or(0)
}

/// How many levels `folder` and its sub-folders take (1 for a folder with none).
fn height(doc: &Document, folder: FolderId) -> usize {
    let mut best = 1;
    let mut todo = vec![(folder, 1usize)];
    let mut seen = BTreeSet::new();
    while let Some((f, h)) = todo.pop() {
        if !seen.insert(f) || h > MAX_FOLDER_DEPTH + 1 {
            continue;
        }
        best = best.max(h);
        todo.extend(doc.subfolders(f).into_iter().map(|c| (c, h + 1)));
    }
    best
}

/// `newfolder`: a folder `name` (as [`folder_name`] gives it) in `parent`, last in folder order.
/// Its id and the op.
///
/// # Errors
/// No such parent, a sibling of that name, or too deep.
pub(crate) fn new_folder(
    doc: &Document, ids: &mut IdAllocator, name: &ecad_model::FolderName, parent: Option<FolderId>,
) -> Result<(FolderId, Op), CmdError> {
    check_folder(doc, parent)?;
    check_sibling_name(doc, parent, name, None)?;
    if depth_of(doc, parent) + 1 > MAX_FOLDER_DEPTH {
        return Err(too_deep());
    }
    let id: FolderId = ids.fresh();
    let index = doc.folder_order().len();
    Ok((id, Op::AddFolder { id, folder: Folder::new(name.clone(), parent), index }))
}

/// `renamefolder`: the op renaming `folder` to `name`; `None` when it already has that name.
///
/// # Errors
/// No such folder, or a sibling of that name.
pub(crate) fn rename_folder(doc: &Document, f: FolderId, name: &ecad_model::FolderName) -> Result<Option<Op>, CmdError> {
    let old = folder(doc, f)?;
    if old.name == *name {
        return Ok(None);
    }
    check_sibling_name(doc, old.parent, name, Some(f))?;
    let after = Folder { name: name.clone(), ..old.clone() };
    Ok(Some(Op::ModifyFolder { id: f, before: old, after }))
}

/// The index in the folder order that puts `folder` at 1-based `index` among `parent`'s other
/// sub-folders (default last), in the order with `folder` removed.
fn folder_slot(doc: &Document, folder: FolderId, parent: Option<FolderId>, index: Option<usize>) -> usize {
    let order: Vec<FolderId> = doc.folder_order().iter().copied().filter(|f| *f != folder).collect();
    let sibs: Vec<FolderId> = order.iter().copied().filter(|f| doc.folders().get(f).is_some_and(|x| x.parent == parent)).collect();
    let pos = |f: &FolderId| order.iter().position(|x| x == f).unwrap_or(order.len());
    match index.and_then(|i| i.checked_sub(1)).and_then(|i| sibs.get(i)) {
        Some(f) => pos(f),
        None => sibs.last().map_or(order.len(), |f| pos(f) + 1),
    }
}

/// `movefolder`: the ops moving `f` into `parent` (None: the top level) at 1-based `index` among
/// its new siblings (default last); none when nothing changes.
///
/// # Errors
/// No such folder or parent, into itself, a sibling of that name, or too deep.
pub(crate) fn move_folder(doc: &Document, f: FolderId, parent: Option<FolderId>, index: Option<usize>) -> Result<Vec<Op>, CmdError> {
    let old = folder(doc, f)?;
    check_folder(doc, parent)?;
    // Onto itself or one of its own sub-folders.
    let mut at = parent;
    let mut steps = 0;
    while let Some(x) = at {
        if x == f {
            return Err(CmdError::refused("A folder cannot go inside itself."));
        }
        at = doc.folders().get(&x).and_then(|x| x.parent);
        steps += 1;
        if steps > MAX_FOLDER_DEPTH + 1 {
            break;
        }
    }
    if parent != old.parent {
        check_sibling_name(doc, parent, &old.name, Some(f))?;
    }
    if depth_of(doc, parent) + height(doc, f) > MAX_FOLDER_DEPTH {
        return Err(too_deep());
    }
    let from = doc.folder_order().iter().position(|x| *x == f).ok_or(CmdError::NotFound(ecad_model::Noun::Folder))?;
    let to = folder_slot(doc, f, parent, index);
    if to == from && parent == old.parent {
        return Ok(Vec::new());
    }
    let after = Folder { parent, ..old.clone() };
    Ok(vec![Op::RemoveFolder { id: f, folder: old, index: from }, Op::AddFolder { id: f, folder: after, index: to }])
}

/// What `deletefolder` does.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct DeletedFolder {
    pub ops: Vec<Op>,
    /// How many pages moved to its parent.
    pub pages: usize,
    /// The echo, in words.
    pub message: String,
}

/// `deletefolder`: its pages and sub-folders move to its parent, its start number goes with it.
///
/// # Errors
/// No such folder, or a sub-folder whose name its new place already has.
pub(crate) fn delete_folder(doc: &Document, f: FolderId) -> Result<DeletedFolder, CmdError> {
    let old = folder(doc, f)?;
    let mut ops = Vec::new();
    let pages = doc.pages_in_folder(f);
    for page in &pages {
        if let Some(before) = doc.pages().get(page) {
            let after = Page { folder: old.parent, ..before.clone() };
            ops.push(Op::ModifyPage { id: *page, before: before.clone(), after });
        }
    }
    for sub in doc.subfolders(f) {
        let before = folder(doc, sub)?;
        if check_sibling_name(doc, old.parent, &before.name, Some(f)).is_err() {
            return Err(CmdError::refused(format!("Rename sub-folder \"{}\" first: its new place already has a folder of that name.", before.name)));
        }
        let after = Folder { parent: old.parent, ..before.clone() };
        ops.push(Op::ModifyFolder { id: sub, before, after });
    }
    let index = doc.folder_order().iter().position(|x| *x == f).ok_or(CmdError::NotFound(ecad_model::Noun::Folder))?;
    ops.push(Op::RemoveFolder { id: f, folder: old.clone(), index });
    let to = match old.parent.and_then(|x| doc.folders().get(&x)) {
        Some(x) => format!("\"{}\"", x.name),
        None => "the top level".into(),
    };
    let n = pages.len();
    let message = format!("Folder \"{}\" deleted; its {n} page{} moved to {to}.", old.name, if n == 1 { "" } else { "s" });
    Ok(DeletedFolder { ops, pages: n, message })
}

// ---------------------------------------------------------------- pages

/// The refusal of a page number that does not read.
pub const NUMBER_WORDS: &str = "A page number is 1 to 12 letters, digits or _ (no spaces, `.`, `-` or `/`).";

/// Check a page number against every other page's shown number, continuation
/// sheets of generated pages included.
///
/// # Errors
/// In words.
pub fn check_number(doc: &Document, book: &Book, page: Option<PageId>, number: &str, reports: Option<&ReportPages>) -> Result<(), CmdError> {
    let n = number.chars().count();
    if !(1..=MAX_NUMBER_CHARS).contains(&n) || !number.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(CmdError::refused(NUMBER_WORDS));
    }
    for p in &book.order {
        if Some(*p) != page && book.number(doc, *p).eq_ignore_ascii_case(number) {
            let title = doc.pages().get(p).map(|x| x.title.as_str()).unwrap_or_default();
            return Err(CmdError::in_use(title.to_string(), format!("Page {number} already exists (\"{title}\").")));
        }
    }
    if let Some((owner, i)) = crate::pages::generated::continuation_of(doc, book, number, reports)
        && Some(owner) != page
    {
        return Err(CmdError::refused(crate::pages::generated::continuation_taken(doc, number, owner, i)));
    }
    Ok(())
}

/// `movepage {page | pages, folder, index}`: `pages` moved into `folder` (`None`: the top level) one after another in the order
/// given, the first at `index` (1 = first) among the pages of the folder that stay, by default last. A page already there gives no op.
///
/// # Errors
/// No such folder or page.
pub(crate) fn move_pages_ops(doc: &Document, pages: &[PageId], folder: Option<FolderId>, index: Option<usize>) -> Result<Vec<Op>, CmdError> {
    check_folder(doc, folder)?;
    let moved: BTreeSet<PageId> = pages.iter().copied().collect();
    // The pages of the folder that stay, and the page the moved ones go before.
    let stay = |p: &PageId| !moved.contains(p) && book::folder_of(doc, *p).filter(|f| doc.folders().contains_key(f)) == folder;
    let staying: Vec<PageId> = doc.page_order().iter().copied().filter(stay).collect();
    let before = index.and_then(|i| i.checked_sub(1)).and_then(|i| staying.get(i)).copied();
    let mut after = staying.last().copied();
    let mut order = doc.page_order().to_vec();
    let mut ops = Vec::new();
    let mut done = BTreeSet::new();
    for page in pages.iter().filter(|p| done.insert(**p)) {
        let old = doc.pages().get(page).cloned().ok_or(CmdError::NotFound(ecad_model::Noun::Page))?;
        let from = order.iter().position(|p| p == page).ok_or(CmdError::NotFound(ecad_model::Noun::Page))?;
        order.remove(from);
        let pos = |at: PageId| order.iter().position(|x| *x == at);
        let to = match (before.and_then(pos), after.and_then(pos)) {
            (Some(at), _) => at,
            (None, Some(at)) => at + 1,
            (None, None) => from,
        };
        order.insert(to, *page);
        after = Some(*page);
        let now = Page { folder, ..old.clone() };
        if to != from {
            ops.push(Op::RemovePage { id: *page, page: old, index: from });
            ops.push(Op::AddPage { id: *page, page: now, index: to });
        } else if now != old {
            ops.push(Op::ModifyPage { id: *page, before: old, after: now });
        }
    }
    Ok(ops)
}

/// The kind of page `newpage` makes: a generated page's kind, a terminal
/// plan's style and strip.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct NewPageKind {
    pub generated: Option<GenKind>,
    /// The terminal plan's style.
    pub style: Option<strip_pages::StripPageForm>,
    /// The one strip a terminal plan shows.
    pub strip: Option<DeviceId>,
    /// The report a report page shows.
    pub report: Option<ecad_model::ReportId>,
}

/// `newpage`'s `generated`, `style`, `strip` and `report` read together. A terminal plan page's style is
/// stored as its page-level `terminal_block.plan.style` in the AddPage, so the page is one
/// transaction.
///
/// # Errors
/// A style or strip for a page that is not a terminal plan; a report beside another kind, or a report page that names none.
pub fn new_page_kind(
    generated: Option<GenKind>, style: Option<strip_pages::StripPageForm>, strip: Option<DeviceId>, report: Option<ecad_model::ReportId>,
) -> Result<NewPageKind, CmdError> {
    if style.is_some() && generated != Some(GenKind::TerminalBlocks) {
        return Err(CmdError::input("`style` is for a terminal plan page (`generated: \"terminal_blocks\"`)"));
    }
    // A terminal plan page may show one strip.
    if strip.is_some() && generated != Some(GenKind::TerminalBlocks) {
        return Err(CmdError::input("`strip` is for a terminal plan page (`generated: \"terminal_blocks\"`)"));
    }
    let generated = match (generated, report) {
        (Some(GenKind::Report), None) => return Err(CmdError::input("give the report a report page shows: `report`, by its id or name")),
        (None | Some(GenKind::Report), Some(_)) => Some(GenKind::Report),
        (Some(_), Some(_)) => return Err(CmdError::input("`report` is a page of its own kind; leave out `generated`")),
        (kind, None) => kind,
    };
    Ok(NewPageKind { generated, style, strip, report })
}

/// The type a new page of `kind` gets (`ty`, a page type's ID or name), and its
/// title when none is given and it has no generated kind: the type's name.
///
/// # Errors
/// `strip` is not a terminal strip; no page `after`; the type's refusals.
pub fn new_page_type(
    doc: &Document, kind: &NewPageKind, after: Option<PageId>, ty: Option<&str>,
) -> Result<(Option<StyleRef>, Option<String>), CmdError> {
    if let Some(c) = kind.strip
        && crate::terminal_strips::strip_of(doc, c).is_none()
    {
        return Err(CmdError::refused("That device is not a terminal strip; leave `strip` out to show every strip."));
    }
    if after.is_some_and(|a| !doc.pages().contains_key(&a)) {
        return Err(CmdError::NotFound(ecad_model::Noun::Page));
    }
    let page_type = crate::pages::page_types::newpage_type(doc, ty, kind.generated)?;
    // A page with no kind is titled after its type.
    let title = match (&page_type, kind.generated) {
        (Some(t), None) => Some(ecad_model::registry::styles::name(doc, &crate::styles::page::CATALOGUE, t)),
        _ => None,
    };
    Ok((page_type, title))
}

/// The title a new page of `kind` gets when none is given: its type's name (`of_type`, as [`new_page_type`] gives it), its one
/// strip's, its report's (`of_report`), else its kind's, in the drawing's language.
pub fn new_page_title(doc: &Document, kind: &NewPageKind, of_type: Option<String>, of_report: Option<String>) -> String {
    use crate::language::Prints;
    use crate::terminal_strips::pages::{Style, TITLE as STRIPS, title_of_strip};
    let style = match kind.style {
        Some(strip_pages::StripPageForm::Graphic) => Style::Graphic,
        _ => Style::Table,
    };
    // A plan of one strip is titled by it, so two read apart in the Book.
    of_type.or_else(|| title_of_strip(doc, kind.strip?, style)).or(of_report).unwrap_or_else(|| {
        let words = match kind.generated {
            Some(GenKind::TerminalBlocks) if style == Style::Graphic => STRIPS,
            Some(g) => g.title(),
            None => "new",
        };
        crate::language::Language::of(doc).say(words).to_string()
    })
}

/// Stamp the new page in `ops` (its `AddPage`) with its type (only when it differs from what the
/// kind gives) and its kind, strip and style.
pub fn stamp_new_page(ops: &mut [Op], kind: &NewPageKind, page_type: Option<&StyleRef>) {
    let derived = crate::styles::page::derived(kind.generated);
    for op in ops {
        if let Op::AddPage { page, .. } = op {
            if let Some(t) = page_type.filter(|t| **t != derived) {
                page.page_type = Some(t.clone());
            }
            if let Some(what) = kind.generated {
                page.kind = match (kind.strip, kind.report) {
                    (Some(strip), _) => PageKind::TerminalStrip { strip },
                    (None, Some(report)) => PageKind::Report { report },
                    (None, None) => PageKind::Generated(what),
                };
                if let Some(v) = kind.style {
                    page.display.insert(strip_pages::STYLE.key.into(), ecad_model::Word::word(v).to_string());
                }
            }
        }
    }
}

/// A page renamed or moved: its title, its 1-based position, and the ops (empty when nothing
/// changes).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct PageMoved {
    pub title: String,
    pub index: usize,
    pub ops: Vec<Op>,
}

/// `renamepage`: a `ModifyPage` with only the title
/// changed. The same title changes nothing.
///
/// # Errors
/// A title that does not read ([`page_title`]); no such page.
pub(crate) fn rename_page(doc: &Document, page: PageId, title: &str) -> Result<PageMoved, CmdError> {
    let title = page_title(title)?;
    let old = doc.pages().get(&page).cloned().ok_or(CmdError::NotFound(ecad_model::Noun::Page))?;
    let index = doc.page_order().iter().position(|x| *x == page).ok_or(CmdError::NotFound(ecad_model::Noun::Page))?;
    if old.title == title {
        return Ok(PageMoved { title: title.to_string(), index: index + 1, ops: Vec::new() });
    }
    // The page as it is with only its title changed, so any other field of a page is kept.
    let renamed = Page { title: title.clone(), ..old.clone() };
    let ops = vec![Op::ModifyPage { id: page, before: old, after: renamed }];
    Ok(PageMoved { title: title.to_string(), index: index + 1, ops })
}

/// `movepage {page, index}`: `RemovePage` at the old position + `AddPage`
/// at `index` (1 = first). The same position changes nothing.
///
/// # Errors
/// `index` not from 1 to the number of pages; no such page.
pub(crate) fn move_page_to(doc: &Document, page: PageId, index: Option<usize>) -> Result<PageMoved, CmdError> {
    let n = doc.page_order().len();
    let to = index.filter(|i| (1..=n).contains(i)).ok_or_else(|| CmdError::input(format!("`index` must be a whole number from 1 to {n}")))?;
    let old = doc.pages().get(&page).cloned().ok_or(CmdError::NotFound(ecad_model::Noun::Page))?;
    let from = doc.page_order().iter().position(|x| *x == page).ok_or(CmdError::NotFound(ecad_model::Noun::Page))?;
    let title = old.title.to_string();
    if from + 1 == to {
        return Ok(PageMoved { title, index: to, ops: Vec::new() });
    }
    let ops = vec![Op::RemovePage { id: page, page: old.clone(), index: from }, Op::AddPage { id: page, page: old, index: to - 1 }];
    Ok(PageMoved { title, index: to, ops })
}

/// What `pageprops` writes: each `Some` is given (`Some(None)` clears).
#[derive(Debug, Clone, Default)]
pub struct PageChange {
    pub number: Option<Option<String>>,
    /// The new title, as [`page_title`] gives it.
    pub title: Option<PageTitle>,
    pub function: Option<Option<String>>,
    pub location: Option<Option<String>>,
    pub sheet: Option<Option<String>>,
    /// What a new function or location proposes for the page's device symbols.
    pub mode: Mode,
}

impl PageChange {
    /// Whether anything is written (else `pageprops` only reads).
    pub fn writes(&self) -> bool {
        self.number.is_some() || self.title.is_some() || self.function.is_some() || self.location.is_some() || self.sheet.is_some()
    }
}

/// The ops of a property change, and what a new function or location proposed for device symbols.
#[derive(Debug, Default)]
pub struct PropsPlan {
    /// Every op, the proposals' included.
    pub ops: Vec<Op>,
    pub proposed: Planned,
    /// The echo of a tag-style change (`projectprops`).
    pub message: Option<String>,
}

/// Merge `x` into `into`.
fn absorb(into: &mut Planned, x: Planned) {
    into.ops.extend(x.ops);
    into.set.extend(x.set);
    into.conflicts.extend(x.conflicts);
    into.moved += x.moved;
}

/// The tag of entry `key` of aspect `a`, also when `pending` adds it in this transaction.
fn designation_with(doc: &Document, pending: &Pending, a: Aspect, key: &str) -> String {
    pending.designation_of(doc, a, key).unwrap_or_default()
}

/// `pageprops`: the ops writing `change` to `page`.
///
/// # Errors
/// No such page, a page number in use, a bad function, location or sheet.
pub(crate) fn page_props(
    doc: &Document, ids: &mut IdAllocator, page: PageId, change: &PageChange, reports: Option<&ReportPages>,
) -> Result<PropsPlan, CmdError> {
    let old = doc.pages().get(&page).cloned().ok_or(CmdError::NotFound(ecad_model::Noun::Page))?;
    let book = Book::of(doc);
    let mut ops = Vec::new();
    // Every change goes into one `ModifyPage`, written after the list entries it names.
    let mut now = old.clone();
    if let Some(n) = &change.number {
        let n = n.as_ref().map(|t| t.trim()).filter(|t| !t.is_empty());
        now.number = match n {
            Some(t) => {
                check_number(doc, book, Some(page), t, reports)?;
                Some(PageNo::parse(t).ok_or(CmdError::refused(NUMBER_WORDS))?)
            }
            None => None,
        };
    }
    // A typed tag is stored as its entry's key; an unknown tag
    // adds its entry in the same transaction.
    let mut pending = Pending::default();
    // A new page value proposes itself for the device symbols on
    // the page outside every box carrying that aspect (`proposal`, as `locationbox`).
    let mut proposed = Planned::default();
    for (key, v) in [(FUNCTION_KEY, &change.function), (LOCATION_KEY, &change.location)] {
        let Some(v) = v else { continue };
        let a = Aspect::of_property(key).ok_or(CmdError::refused("not an aspect"))?;
        let stored = match v.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
            Some(t) => Some(pending.store(doc, ids, a, t, &mut ops)?),
            None => None,
        };
        let old = designations::page_key(&old, a);
        if let Some(k) = stored.as_ref().filter(|k| old.as_ref() != Some(*k)) {
            let tag = designation_with(doc, &pending, a, k);
            let spots = proposals::spots_on_page(doc, a, page);
            let x = proposals::plan_change(doc, &proposed.ops, a, &spots, old.as_deref(), k, &tag, &change.mode);
            absorb(&mut proposed, x);
        }
        now = designations::with_page_key(&now, a, stored.as_deref());
    }
    if let Some(v) = &change.sheet {
        let v = v.as_ref().map(|t| t.trim()).filter(|t| !t.is_empty() && !t.eq_ignore_ascii_case("project"));
        now.sheet = match v {
            Some(t) => Some(SheetSpec::parse(t)?),
            None => None,
        };
    }
    if let Some(t) = &change.title {
        now.title = t.clone();
    }
    if now != old {
        ops.push(Op::ModifyPage { id: page, before: old, after: now });
    }
    ops.extend(proposed.ops.iter().cloned());
    Ok(PropsPlan { ops, proposed, message: None })
}

// ---------------------------------------------------------------- project

/// A free project property's key (not one of [`PROJECT_KEYS`], a revision or a folder key).
///
/// # Errors
/// A key written by another command, a reserved key, or not 1 to 40 characters a-z, 0-9 or _.
pub(crate) fn check_free_key(doc: &Document, key: &str) -> Result<(), CmdError> {
    // The project's list of functions and locations changes through its commands.
    if ecad_model::naming::keys::is_reserved_on(ecad_model::naming::keys::Holder::Project, key) && key.starts_with("designation.") {
        return Err(CmdError::refused(
            "Functions and locations are changed with `designationadd`, `designationedit`, `designationmerge` and `designationremove`.",
        ));
    }
    // `text.` keys are written by the text commands only.
    if ecad_model::look::is_reserved_key(key) {
        return Err(CmdError::refused(ecad_model::look::RESERVED_KEY));
    }
    if let Some(rest) = key.strip_prefix(revisions::PREFIX) {
        let n = rest.split('.').next().and_then(|n| n.parse::<u32>().ok());
        if let Some(r) = n.and_then(|n| revisions::list(doc).into_iter().find(|r| r.n == n)).filter(|r| r.issued) {
            return Err(issued_row(&r));
        }
        return Err(CmdError::refused("Revision fields are changed with `revision` (Revisions…)."));
    }
    if PROJECT_KEYS.contains(&key) {
        return Err(CmdError::refused(format!("\"{key}\" is set above.")));
    }
    if key.starts_with("folder") {
        return Err(CmdError::refused(format!("\"{key}\" is reserved.")));
    }
    // The numbering keys are written by `numbering`, Renumber and Finalise.
    if ecad_model::naming::keys::in_area(key, ecad_model::naming::keys::Area::Numbering) {
        return Err(CmdError::refused(format!("\"{key}\" is reserved (Project settings → Numbering).")));
    }
    // The registry's terminal defaults are project properties of their entry's key.
    if ecad_model::naming::keys::in_area(key, ecad_model::naming::keys::Area::TerminalBlock) && crate::defaults::find(key).is_some() {
        return Ok(());
    }
    // The cover's notes and its table editor rows.
    if key == crate::pages::front::NOTES_KEY || key == crate::pages::front::WIRE_ROWS_KEY || key == crate::pages::front::LEGEND_ROWS_KEY {
        return Ok(());
    }
    let n = key.chars().count();
    if !(1..=MAX_KEY_CHARS).contains(&n) || !key.chars().all(|c| matches!(c, 'a'..='z' | '0'..='9' | '_')) {
        return Err(CmdError::refused("A property name is 1 to 40 characters a-z, 0-9 or _."));
    }
    Ok(())
}

/// The value free property `key` stores for `v` (`None` clears it).
fn free_value(doc: &Document, key: &str, v: Option<&str>) -> Result<Option<String>, CmdError> {
    if let Some(m) = crate::terminal_strips::parts::moved_project_key(key) {
        return Err(CmdError::refused(m));
    }
    let Some(t) = v else { return Ok(None) };
    // The cover's notes, one per line, bounded.
    if key == crate::pages::front::NOTES_KEY {
        let lines: Vec<&str> = t.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        if lines.len() > crate::pages::front::MAX_NOTES || lines.iter().any(|l| l.chars().count() > crate::pages::front::MAX_NOTE_CHARS) {
            return Err(CmdError::refused(crate::pages::front::NOTES_TOO_LONG));
        }
        return Ok((!lines.is_empty()).then(|| lines.join("\n")));
    }
    // The cover's table editor rows.
    if key == crate::pages::front::WIRE_ROWS_KEY || key == crate::pages::front::LEGEND_ROWS_KEY {
        crate::pages::front::check_overrides(t)?;
        return Ok((!t.trim().is_empty()).then(|| t.trim_end().to_string()));
    }
    // The registry's terminal defaults (`""` on the separator is none).
    Ok(match crate::defaults::terminal_blocks::setprop_value(key, Some(t)) {
        Some(r) => r?,
        None => value(doc, key, Some(t))?,
    })
}

/// What `projectprops` writes. Each `Some` is given; `Some(None)` clears where that means
/// something.
#[derive(Debug, Clone, Default)]
pub struct ProjectChange {
    /// [`PROJECT_KEYS`] given, in that order.
    pub fields: Vec<(&'static str, Option<String>)>,
    /// Free properties, in order.
    pub props: Vec<(String, Option<String>)>,
    pub provisional: Option<bool>,
    pub sheet: Option<String>,
    pub page_number_step: Option<u64>,
    pub reference_style: Option<ReferenceStyle>,
    pub contact_mirror: Option<ecad_model::ContactMirror>,
    pub tag_padding: Option<u64>,
    pub tag_prefixes: Vec<(String, Option<String>)>,
    pub colour_style: Option<ecad_model::geometry::colour::ColourWords>,
    pub label_height: Option<f64>,
    pub revision_columns: Option<Option<String>>,
    pub revision_page_columns: Option<Option<String>>,
    pub revision_pending: Option<revisions::PendingStyle>,
    /// The revision scheme (refused once anything is issued).
    pub rev_scheme: Option<ecad_model::RevScheme>,
    pub tag_dash: Option<bool>,
    pub tag_case: Option<Case>,
    /// What a new function or location proposes for the device symbols.
    pub mode: Mode,
}

/// Change the project's revision scheme to `scheme`: into the project change already in `ops`, or
/// as one of its own. Nothing when it is the scheme already.
///
/// # Errors
/// Once a revision is issued the scheme cannot change; nor while the pending row's rev is not a
/// rev of the new scheme (clear it first).
pub(crate) fn rev_scheme_op(doc: &Document, ops: &mut [Op], scheme: &ecad_model::RevScheme) -> Result<Option<Op>, CmdError> {
    if *scheme == doc.project().rev_scheme {
        return Ok(None);
    }
    if doc.project().revisions.iter().any(|r| r.issued) || doc.versions().keys().any(|k| k.kind() == ecad_model::PointKind::Revision) {
        return Err(CmdError::refused(ecad_model::RevError::SchemeLocked.to_string()));
    }
    if let Some(rev) = doc.project().revisions.iter().find_map(|r| r.rev).filter(|r| !scheme.admits(*r)) {
        return Err(CmdError::refused(format!(
            "The pending revision's rev {} is not a rev of the new scheme ({}). Clear it first.",
            doc.project().rev_scheme.show(rev),
            scheme.example()
        )));
    }
    if let Some(Op::ModifyProject { after, .. }) = ops.iter_mut().rev().find(|o| matches!(o, Op::ModifyProject { .. })) {
        after.rev_scheme = scheme.clone();
        return Ok(None);
    }
    let after = ecad_model::Project { rev_scheme: scheme.clone(), ..doc.project().clone() };
    Ok(Some(Op::ModifyProject { before: doc.project().clone(), after }))
}

/// Tag padding and prefixes (`projectprops`' `tag_padding` and `tag_prefixes`, named here by
/// `padding_key`) written to `settings`: a prefix equal to its symbol's built-in one, or `None`,
/// goes back to the built-in one.
///
/// # Errors
/// A padding out of 1 to [`tag::MAX_PADDING`], no such symbol, or a bad prefix; nothing is written.
pub(crate) fn tag_settings(
    settings: &mut ProjectSettings, padding_key: &str, padding: Option<u64>, prefixes: &[(String, Option<String>)],
) -> Result<(), CmdError> {
    let padding = match padding {
        None => None,
        Some(n) => Some(
            Some(n)
                .filter(|n| (1..=u64::from(tag::MAX_PADDING)).contains(n))
                .and_then(|n| u8::try_from(n).ok())
                .ok_or_else(|| CmdError::refused(format!("`{padding_key}` must be a whole number from 1 to {}", tag::MAX_PADDING)))?,
        ),
    };
    let (mut busbar, mut cable) = (None, None);
    let mut changes: Vec<(&'static str, Option<String>)> = Vec::new();
    for (k, v) in prefixes {
        let prefix = match v {
            None => None,
            Some(t) => Some(crate::devices::valid_prefix(t).ok_or_else(|| {
                CmdError::refused(format!("A prefix is 1 to {} letters, for example K or SR.", crate::devices::MAX_PREFIX_LETTERS))
            })?),
        };
        // A busbar and a cable have no symbol: their prefixes are project settings of their own.
        match k.as_str() {
            crate::devices::commands::devices::BUSBAR_KEY => busbar = Some(prefix),
            crate::devices::commands::devices::CABLE_KEY => cable = Some(prefix),
            _ => changes.push((ecad_model::Word::word(crate::devices::json::starter(k)?.key), prefix)),
        }
    }
    if let Some(n) = padding {
        settings.tag_padding = Some(n);
    }
    for (k, v) in changes {
        crate::devices::set_starter_prefix(settings, k, v.as_deref());
    }
    if let Some(p) = busbar {
        crate::devices::commands::devices::set_busbar_prefix(settings, p.as_deref());
    }
    if let Some(p) = cable {
        crate::devices::commands::devices::set_cable_prefix(settings, p.as_deref());
    }
    Ok(())
}

/// The ops of `tag_dash` and `tag_case` in `projectprops`: the settings, and
/// one `ModifyDevice` or `ModifyCable` per component or cable tag whose stored text changes (a new dash, or
/// back to upper case). The echo in words. Tags are identities by `tag::key`, which ignores the
/// dash and the case, so no index changes key; each rewrite is an ordinary tag op that every
/// tag-showing view already maps. Merging two branches with different dash settings: the merged
/// `tags.dash` is the branch that changed it, its rewrites come with it, and tags the other branch
/// added keep their own form until the style is set again.
///
/// # Errors
/// A bad case word, or (never expected: the key ignores what changes) two different tags
/// rewritten to the same text.
pub(crate) fn tag_style_ops(doc: &Document, dash: Option<bool>, case: Option<Case>) -> Result<(Vec<Op>, Option<String>), CmdError> {
    let before = crate::defaults::print::tag_style(doc);
    let after = tag::Style { dash: dash.unwrap_or(before.dash), case: case.unwrap_or(before.case), ..before };
    let mut ops = Vec::new();
    if let Some(d) = dash {
        ops.extend(set(ObjectRef::Project, Some(doc.display()), DASH_KEY, Some(ecad_model::naming::words::flag_word(d).to_string())));
    }
    if let Some(c) = case {
        ops.extend(set(ObjectRef::Project, Some(doc.display()), CASE_KEY, Some(ecad_model::Word::word(c).to_string())));
    }
    let rewrite = after.dash != before.dash || (after.case == Case::Upper && before.case == Case::Typed);
    let mut n = 0usize;
    if rewrite {
        let mut seen: HashMap<String, String> = HashMap::new();
        let objects = doc
            .devices()
            .iter()
            .filter_map(|(id, c)| c.tag().map(|t| (ObjectRef::Device(*id), t)))
            .chain(doc.cables().iter().filter_map(|(id, c)| c.tag().map(|t| (ObjectRef::Cable(*id), t))));
        for (object, old) in objects {
            let new = tag::restyle(old, after);
            if let Some(k) = seen.get(&new)
                && *k != tag::key(old)
            {
                return Err(CmdError::refused(format!("Changing the tag style would make two tags {new}; nothing was changed.")));
            }
            seen.insert(new.clone(), tag::key(old));
            if new != old {
                match object {
                    ObjectRef::Device(c) => {
                        if let Some(d) = doc.devices().get(&c) {
                            ops.push(Op::ModifyDevice { id: c, before: d.clone(), after: d.with_tag(Some(&new), d.tag.state().unwrap_or_default()) });
                        }
                    }
                    ObjectRef::Cable(k) => Op::set_cable_property(doc, &mut ops, k, TAG_KEY, Some(new)),
                    _ => ops.push(Op::SetProperty { object, key: TAG_KEY.into(), before: Some(old.to_string()), after: Some(new) }),
                }
                n += 1;
            }
        }
    }
    let rewritten = if n == 1 { "1 tag rewritten".to_string() } else { format!("{n} tags rewritten") };
    let words = if after.dash != before.dash {
        Some(format!("Tag style: {}. {rewritten}.", if after.dash { "leading -" } else { "no leading -" }))
    } else if after.case != before.case {
        Some(match after.case {
            Case::Typed => "Tags typed from now on keep their case; existing tags are unchanged.".to_string(),
            Case::Upper => format!("Tag style: upper case. {rewritten}."),
        })
    } else {
        None
    };
    Ok((ops, words))
}

/// `projectprops`: the ops writing `change`, in one transaction.
///
/// # Errors
/// The first value refused, in words.
pub fn project_props(doc: &Document, ids: &mut IdAllocator, change: &ProjectChange) -> Result<PropsPlan, CmdError> {
    let mut ops = Vec::new();
    let mut pending = Pending::default();
    // A new project value proposes itself for the device symbols
    // whose context falls back to the project (the one project-wide case).
    let mut proposed = Planned::default();
    for (k, v) in &change.fields {
        // The project's function and location are entry keys.
        let aspect = Aspect::of_property(k);
        let after = match (aspect, v.as_deref().map(str::trim).filter(|t| !t.is_empty())) {
            (Some(a), Some(t)) => Some(pending.store(doc, ids, a, t, &mut ops)?),
            (Some(_), None) => None,
            (None, _) => value(doc, k, v.as_deref())?,
        };
        let Some(a) = aspect else {
            // The rest are the project's info.
            let f =
                <ecad_model::InfoField as ecad_model::Word>::parse(k).ok_or_else(|| CmdError::refused(format!("\"{k}\" is not a project field.")))?;
            let before = pending.project(doc).clone();
            let now = crate::pages::frames::with_info(&before, f, after.as_deref())?;
            if now != before {
                ops.push(Op::ModifyProject { before, after: now.clone() });
                pending.set_project(now);
            }
            continue;
        };
        // The project's own function and location are fields of the project.
        let old = designations::default_key(doc.project(), a);
        if let Some(key) = after.as_ref().filter(|key| old.as_ref() != Some(*key)) {
            let tag = designation_with(doc, &pending, a, key);
            let spots = proposals::spots_of_project(doc, a);
            let x = proposals::plan_change(doc, &proposed.ops, a, &spots, old.as_deref(), key, &tag, &change.mode);
            absorb(&mut proposed, x);
        }
        let before = pending.project(doc).clone();
        let now = designations::with_default_key(&before, a, after.as_deref());
        if now != before {
            ops.push(Op::ModifyProject { before, after: now.clone() });
            pending.set_project(now);
        }
    }
    ops.extend(proposed.ops.iter().cloned());
    for (k, v) in &change.props {
        check_free_key(doc, k)?;
        let v = free_value(doc, k, v.as_deref())?;
        // The cover's notes are the project's info.
        if let Some(f) = <ecad_model::InfoField as ecad_model::Word>::parse(k) {
            let before = pending.project(doc).clone();
            let now = crate::pages::frames::with_info(&before, f, v.as_deref())?;
            if now != before {
                ops.push(Op::ModifyProject { before, after: now.clone() });
                pending.set_project(now);
            }
            continue;
        }
        ops.extend(set(ObjectRef::Project, Some(doc.display()), k, v));
    }
    // Provisional tags until Finalise, as `numbering` writes it.
    if let Some(on) = change.provisional {
        ops.extend(set(
            ObjectRef::Project,
            Some(doc.display()),
            tag::PROVISIONAL_SETTING,
            on.then(|| ecad_model::naming::words::flag_word(true).to_string()),
        ));
    }
    let mut settings = doc.settings().clone();
    if let Some(t) = &change.sheet {
        settings.sheet = Some(SheetSpec::parse(t)?);
    }
    if let Some(n) = change.page_number_step {
        let n = u32::try_from(n).ok().filter(|n| (1..=MAX_STEP).contains(n));
        settings.page_number_step =
            Some(n.ok_or_else(|| CmdError::refused(format!("`page_number_step` must be a whole number from 1 to {MAX_STEP}")))?);
    }
    if let Some(s) = change.reference_style {
        settings.reference_style = Some(s);
    }
    if let Some(m) = change.contact_mirror {
        settings.contact_mirror = m;
    }
    tag_settings(&mut settings, "tag_padding", change.tag_padding, &change.tag_prefixes)?;
    // Fix round: how label colours are written, and the label height.
    if let Some(w) = change.colour_style {
        settings.wiring.colour_style = Some(w);
    }
    if let Some(h) = change.label_height {
        settings.wiring.label_height = Some(
            Some(h)
                .filter(|x| ecad_model::connectivity::wiring::LABEL_HEIGHTS.contains(x))
                .ok_or(CmdError::refused("`label_height` must be 0.5 to 10 (millimetres)"))?,
        );
    }
    if settings != *doc.settings() {
        ops.push(Op::SetProjectSettings { before: doc.settings().clone(), after: settings });
    }
    // The revision table's columns and the pending marker.
    if let Some(v) = &change.revision_columns {
        let t = match v.as_deref() {
            None => None,
            Some(t) if t.trim().is_empty() => None,
            Some(t) => {
                revisions::parse_columns(t)?;
                Some(t.trim().to_string())
            }
        };
        ops.extend(set(ObjectRef::Project, Some(doc.display()), revisions::COLUMNS_KEY, t));
    }
    // The revisions page's own columns; `same` (or nothing) follows the title block's.
    if let Some(v) = &change.revision_page_columns {
        let t = match v.as_deref().map(str::trim) {
            None | Some("") | Some(revisions::SAME) => None,
            Some(t) => {
                revisions::parse_columns(t)?;
                Some(t.to_string())
            }
        };
        ops.extend(set(ObjectRef::Project, Some(doc.display()), revisions::PAGE_COLUMNS_KEY, t));
    }
    if let Some(w) = change.revision_pending {
        ops.extend(set(ObjectRef::Project, Some(doc.display()), revisions::PENDING_KEY, Some(ecad_model::Word::word(w).to_string())));
    }
    if let Some(scheme) = &change.rev_scheme {
        let op = rev_scheme_op(doc, &mut ops, scheme)?;
        ops.extend(op);
    }
    // The tag style, and its rewrite of the stored tags.
    let (tag_ops, message) = tag_style_ops(doc, change.tag_dash, change.tag_case)?;
    ops.extend(tag_ops);
    Ok(PropsPlan { ops, proposed, message })
}

// ---------------------------------------------------------------- revisions

/// The refusal of a change to issued revision `r`.
fn issued_row(r: &Revision) -> CmdError {
    CmdError::refused(format!("Rev {} is issued and cannot change.", r.rev()))
}

/// The revision fields `revision` and `issuerevision` write to the pending row. Each `Some` is
/// given; `None` inside clears the field.
#[derive(Debug, Clone, Default)]
pub struct RevisionFields {
    /// Fields of [`FIELDS`] given, in that order, as typed.
    pub standard: Vec<(&'static str, Option<String>)>,
    /// The row the caller means; refused unless it is the pending one.
    pub n: Option<u64>,
    /// Custom fields by name, in order.
    pub custom: Vec<(String, Option<String>)>,
}

/// The ops writing `f` to the pending row. A new pending row gets the suggested rev with its
/// first field.
///
/// # Errors
/// A bad or used rev, a value refused, an issued or unknown row, or a field name issuing sets or
/// that is not a field name.
pub(crate) fn revision_ops(doc: &Document, f: &RevisionFields) -> Result<Vec<Op>, CmdError> {
    let n = revisions::pending_n(doc);
    let mut project = doc.project().clone();
    let mut given = false;
    for (field, v) in &f.standard {
        given = true;
        let v = match v.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
            Some(t) if *field == "rev" => {
                revisions::check_rev(doc, t)?;
                Some(t.to_string())
            }
            other => value(doc, field, other)?,
        };
        project = revisions::with_field(&project, n, field, v.as_deref())?;
    }
    // Custom fields, `fields: {ecr: "ECR-114"}`, on the pending row
    // only; an issued row never changes.
    if let Some(m) = f.n {
        let m = u32::try_from(m).map_err(|_| CmdError::refused("`n` must be a revision row number"))?;
        if m != n {
            return Err(match revisions::list(doc).into_iter().find(|r| r.n == m) {
                Some(r) if r.issued => issued_row(&r),
                _ => CmdError::not_found("revision", format!("There is no pending revision row {m}.")),
            });
        }
    }
    for (field, v) in &f.custom {
        if !FIELDS.contains(&field.as_str()) && !revisions::is_custom_field(field) {
            return Err(CmdError::refused(if field == revisions::ISSUED || field == revisions::RELEASED {
                format!("\"{field}\" is set by issuing.")
            } else {
                format!("\"{field}\" is not a field name. Use 1 to 20 letters, digits or _.")
            }));
        }
        let t = v.as_ref().map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
        let t = match t {
            Some(t) if field == "rev" => {
                revisions::check_rev(doc, &t)?;
                Some(t)
            }
            other => value(doc, field, other.as_deref())?,
        };
        given = true;
        project = revisions::with_field(&project, n, field, t.as_deref())?;
    }
    let row_exists = revisions::pending(doc).is_some();
    let rev_given = f.standard.iter().any(|(k, v)| *k == "rev" && v.is_some());
    if given && !row_exists && !rev_given && revisions::rows(&project).len() >= n as usize {
        project = revisions::with_field(&project, n, "rev", Some(&revisions::pending_rev(doc)))?;
    }
    Ok(revisions::modify(doc.project(), project).into_iter().collect())
}

/// The revision fields given, as the rules take them.
pub fn revision_fields(
    standard: [Option<Option<String>>; 6], n: Option<u64>, custom: Option<std::collections::BTreeMap<String, Option<String>>>,
) -> RevisionFields {
    RevisionFields {
        standard: FIELDS.into_iter().zip(standard).filter_map(|(k, v)| v.map(|v| (k, v))).collect(),
        n,
        custom: custom.map(|m| m.into_iter().collect()).unwrap_or_default(),
    }
}

/// Revisions are issued, and the pending one edited, on a release line only: on another branch (`off_line`, its name),
/// the refusal names the way forward.
pub fn release_line_refusal(off_line: Option<&str>, issuing: bool) -> Option<String> {
    let name = off_line?;
    Some(if issuing {
        format!("Revisions are issued on main. Merge \"{name}\" into main first.")
    } else {
        format!("The pending revision is edited on main; on branch \"{name}\" its fields are read-only.")
    })
}

/// What issuing the pending revision records: the remaining field writes, the
/// row marked issued and `NameVersion { Revision(rev), head }`, worked out before anything is
/// written. With `before` (Finalise's ops) they are one transaction, one history entry, one undo.
#[derive(Debug, Clone, PartialEq)]
pub struct IssuePlan {
    /// The ops of the issue, to be recorded after `before`'s, in the same transaction.
    pub ops: Vec<Op>,
    /// The rev as the project's scheme writes it.
    pub rev: String,
    /// The rev, typed: the issue's [`ecad_model::PointName::Revision`].
    pub point: ecad_model::Rev,
    /// The pending row's number.
    pub n: u32,
    pub date: String,
    /// The transaction the version names: the head before the whole transaction.
    pub head: u64,
}

/// Plan issuing the pending revision of `ledger` with the field writes `f` (as `issuerevision`),
/// on the state `before` (Finalise's ops, or none) leaves. `refusal` is the release line's
/// ([`IssuePlan`] is made on a release line only); `today` gives the date when the row has none.
///
/// # Errors
/// Off a release line, nothing done yet, Rev or Description empty, or a rev used before:
/// in words, each with its way forward.
pub fn plan_issue(
    ledger: &Ledger, refusal: Option<String>, before: &[Op], f: &RevisionFields, today: impl FnOnce() -> Option<String>,
) -> Result<IssuePlan, CmdError> {
    if let Some(r) = refusal {
        return Err(CmdError::refused(r));
    }
    let head = ledger.head();
    if head == 0 {
        return Err(CmdError::refused("Nothing to issue yet."));
    }
    // A preview copies the whole document; with no ops it is the document itself (the Release
    // dialog plans the issue with none, on every view of a large project).
    let preview = |ops: &[Op]| -> Result<std::borrow::Cow<'_, Document>, CmdError> {
        Ok(if ops.is_empty() { std::borrow::Cow::Borrowed(ledger.document()) } else { std::borrow::Cow::Owned(ledger.preview(ops)?) })
    };
    let base = preview(before)?;
    let mut ops = revision_ops(&base, f)?;
    // The pending row as it will be after those writes.
    let all: Vec<Op> = before.iter().chain(&ops).cloned().collect();
    let doc = preview(&all)?;
    let n = revisions::pending_n(&doc);
    let row = revisions::pending(&doc).unwrap_or_default();
    if revisions::NEEDED.iter().any(|f| row.get(f).trim().is_empty()) {
        return Err(CmdError::refused(revisions::FILL_FIRST));
    }
    let rev = row.rev().to_string();
    let point = row.rev_value.ok_or_else(|| CmdError::refused(revisions::FILL_FIRST))?;
    if doc.versions().contains_key(&ecad_model::PointName::Revision(point)) {
        return Err(CmdError::refused(format!("Rev {rev} was issued before; choose another.")));
    }
    let mut date = row.get("date").to_string();
    let mut project = doc.project().clone();
    if date.is_empty() {
        date = today().unwrap_or_default();
        if !date.is_empty() {
            project = revisions::with_field(&project, n, "date", Some(&date))?;
        }
    }
    project = revisions::with_issued(&project, n)?;
    ops.extend(revisions::modify(doc.project(), project));
    ops.push(Op::NameVersion { name: ecad_model::PointName::Revision(point), at: head, description: None });
    Ok(IssuePlan { ops, rev, point, n, date, head })
}

/// The re-issue of the newest issued revision (a quick fix after an issue, such as a text error): its point names
/// the drawing as it is now, its number is kept and its date becomes today's. One transaction, which History shows as
/// the re-issue; the first issue stays in the log. Only the newest issued revision is re-issued.
///
/// # Errors
/// Off a release line, nothing issued yet, or nothing changed since the newest issue: in words.
pub fn plan_reissue(ledger: &Ledger, refusal: Option<String>, today: impl FnOnce() -> Option<String>) -> Result<IssuePlan, CmdError> {
    if let Some(r) = refusal {
        return Err(CmdError::refused(r));
    }
    let doc = ledger.document();
    let newest = revisions::issued(doc).into_iter().next().ok_or_else(|| CmdError::refused("No revision is issued yet: issue one first."))?;
    let point = newest.rev_value.ok_or_else(|| CmdError::refused("The newest issued revision has no rev."))?;
    let rev = newest.rev().to_string();
    let name = ecad_model::PointName::Revision(point);
    let head = ledger.head();
    let Some(&was) = doc.versions().get(&name) else {
        return Err(CmdError::refused(format!("Rev {rev} names no point in this history: issue a new revision instead.")));
    };
    // Right after an issue (or a re-issue) the head is the issue's own step, one past the point.
    if head <= was.saturating_add(1) {
        return Err(CmdError::refused(format!("Nothing has changed since Rev {rev}: there is nothing to re-issue.")));
    }
    let date = today().unwrap_or_default();
    let mut ops = Vec::new();
    if !date.is_empty() {
        let project = revisions::with_field(doc.project(), newest.n, "date", Some(&date))?;
        ops.extend(revisions::modify(doc.project(), project));
    }
    ops.push(Op::UnnameVersion { name: name.clone(), at: was, description: None });
    ops.push(Op::NameVersion { name, at: head, description: None });
    Ok(IssuePlan { ops, rev, point, n: newest.n, date, head })
}

/// The issued revision `rev` as the project's scheme writes it, as `openrevision` opens it.
///
/// # Errors
/// Not a rev of the scheme, or not issued.
pub fn issued(doc: &Document, rev: &str) -> Result<Revision, CmdError> {
    let want = doc.project().rev_scheme.parse(rev).map_err(|e| CmdError::refused(e.to_string()))?;
    revisions::issued(doc).into_iter().find(|r| r.rev_value == Some(want)).ok_or_else(|| CmdError::refused(format!("Rev {rev} has not been issued.")))
}

/// The rev whose issue the ops `undo` would undo (`undoissue`).
///
/// # Errors
/// The last step did not issue a revision.
pub fn undone_issue(undo: &[Op]) -> Result<ecad_model::Rev, CmdError> {
    revisions::issue_in(&revisions::inverse(undo)).map(|(rev, _)| rev).ok_or(CmdError::refused("The last step did not issue a revision; use Undo."))
}

// ---------------------------------------------------------------- page numbers

/// The number a new page gets after the page shown as `before`: its leading
/// digits plus the project's step, skipping numbers in use; with no digits or no page before, its
/// book position `position`. `count` of them, for pages added one after another.
pub fn default_numbers(
    doc: &Document, book: &Book, before: Option<PageId>, position: usize, reports: Option<&ReportPages>, count: usize,
) -> Vec<String> {
    free_numbers(doc, book, before, position, reports, None, count)
}

/// The next `count` numbers free after `before`; from `start`, that start when it is free, else the next free after it. Leading
/// zeros keep their width (`01` gives `01`, `02`), from the start or from the page before.
fn free_numbers(
    doc: &Document, book: &Book, before: Option<PageId>, position: usize, reports: Option<&ReportPages>, start: Option<&str>, count: usize,
) -> Vec<String> {
    // Every sheet's number, continuation sheets included, is in use.
    let used: BTreeSet<String> =
        book.order.iter().flat_map(|p| crate::pages::generated::sheet_numbers(doc, book, *p, reports)).map(|n| n.to_ascii_lowercase()).collect();
    let step = u64::from(doc.settings().page_number_step().max(1));
    let digits = before.map(|p| book.number(doc, p)).map(|n| n.chars().take_while(char::is_ascii_digit).collect::<String>());
    let from_start = start.and_then(|t| t.parse::<u64>().ok().map(|n| (n, t.len())));
    let (mut n, step, width) = match (from_start, digits.as_deref().and_then(|d| d.parse::<u64>().ok().map(|n| (n, d)))) {
        (Some((s, w)), _) => (s, step, w),
        (None, Some((s, d))) => (s.saturating_add(step), step, if d.len() > 1 && d.starts_with('0') { d.len() } else { 0 }),
        (None, None) => (position as u64, 1, 0),
    };
    let mut out = Vec::new();
    for _ in 0..100_000 {
        if out.len() >= count {
            break;
        }
        let t = format!("{n:0width$}");
        if !used.contains(&t) && t.len() <= MAX_NUMBER_CHARS {
            out.push(t);
        }
        n = n.saturating_add(step);
    }
    while out.len() < count {
        out.push(n.to_string());
        n = n.saturating_add(step);
    }
    out
}

/// Where a new page in `folder` goes in book order: the page before it, and its position.
pub(crate) fn new_page_place(doc: &Document, book: &Book, folder: Option<FolderId>) -> (Option<PageId>, usize) {
    let in_folder: Vec<PageId> =
        doc.page_order().iter().copied().filter(|p| book::folder_of(doc, *p).filter(|f| doc.folders().contains_key(f)) == folder).collect();
    if let Some(last) = in_folder.last() {
        let pos = book.position(*last).unwrap_or(0);
        return (Some(*last), pos + 1);
    }
    let Some(f) = folder else { return (None, 1) };
    // An empty folder: the page before the folder in book order.
    let mut before = None;
    for node in &book.nodes {
        match node {
            book::Node::Folder { id, .. } if *id == f => break,
            book::Node::Page { id, .. } => before = Some(*id),
            book::Node::Folder { .. } => {}
        }
    }
    let pos = before.and_then(|p| book.position(p)).unwrap_or(0) + 1;
    (before, pos)
}

/// Where a new page goes: right after `after` in its folder, else
/// last in `folder`. Its folder, its index in the page order, and (the page before it, its book
/// position).
///
/// # Errors
/// No such page to add after.
pub fn new_page_at(
    doc: &Document, book: &Book, folder: Option<FolderId>, after: Option<PageId>,
) -> Result<(Option<FolderId>, usize, (Option<PageId>, usize)), CmdError> {
    Ok(match after {
        Some(a) => {
            let i = doc.page_order().iter().position(|x| *x == a).ok_or(CmdError::NotFound(ecad_model::Noun::Page))?;
            let f = book::folder_of(doc, a).filter(|f| doc.folders().contains_key(f));
            (f, i + 1, (Some(a), book.position(a).unwrap_or(0) + 1))
        }
        None => (folder, doc.page_order().len(), new_page_place(doc, book, folder)),
    })
}

/// The number a new page placed by [`new_page_at`] gets: the first page of a
/// folder with a start number takes it; every other page the next after the page before it.
pub fn next_number(doc: &Document, book: &Book, folder: Option<FolderId>, place: (Option<PageId>, usize), reports: Option<&ReportPages>) -> String {
    next_numbers(doc, book, folder, place, reports, 1).pop().unwrap_or_default()
}

/// [`next_number`] for `count` pages added one after another.
pub fn next_numbers(
    doc: &Document, book: &Book, folder: Option<FolderId>, place: (Option<PageId>, usize), reports: Option<&ReportPages>, count: usize,
) -> Vec<String> {
    let (before, position) = place;
    let first = before.is_none_or(|b| book::folder_of(doc, b).filter(|f| doc.folders().contains_key(f)) != folder);
    let start = folder.filter(|_| first).and_then(|f| crate::pages::page_types::start_of(doc, f));
    free_numbers(doc, book, before, position, reports, start.as_deref(), count)
}

/// A page's properties, as `pageprops` answers.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct PageReply {
    /// The page.
    pub page: PageId,
    /// Its number as shown.
    pub number: String,
    /// The number stored on it (none: it follows its place in the book).
    pub number_stored: Option<String>,
    /// Its position in the book, 1 = first.
    pub position: Option<usize>,
    /// Its title.
    pub title: Option<String>,
    /// Its own function, as a tag (none: the project's).
    pub function: Option<String>,
    /// Its own location, as a tag (none: the project's).
    pub location: Option<String>,
    /// Its own function's entry key.
    pub function_key: Option<String>,
    /// Its own location's entry key.
    pub location_key: Option<String>,
    /// The function it shows: its own, else the project's.
    pub function_shown: Option<String>,
    /// The location it shows: its own, else its enclosure's or its report's, else the project's. None on a page of a report over
    /// more than one location.
    pub location_shown: Option<String>,
    /// Its own sheet (none: the project's).
    pub sheet: Option<String>,
    /// The sheet it shows, in words.
    pub sheet_shown: String,
    /// The folder it is in (none: the top level).
    pub folder: Option<FolderId>,
    /// That folder's path, in words.
    pub folder_path: String,
    /// A generated page's kind.
    pub generated: Option<GenKind>,
    /// Its page type, resolved.
    #[serde(rename = "type")]
    pub page_type: String,
    /// How many sheets it shows.
    pub sheets: usize,
    /// Each sheet's number.
    pub sheet_numbers: Vec<String>,
    /// The whole faces a panel layout page shows, in the order they stand; none for a page of a part of one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub views: Option<ecad_model::objects::panel::ViewSet>,
    /// A panel layout page's scale.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<ecad_model::objects::panel::Scale>,
    /// A panel layout page's cable-entry list: shown or hidden.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable_entry: Option<ecad_model::objects::panel::CableEntry>,
    /// How a panel layout page draws the devices that have a picture from 3D: automatic, on or off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_detail: Option<ecad_model::objects::panel::DeviceDetail>,
    /// The corner a panel layout page's holes are dimensioned from; none for a page that does not dimension them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub holes_from: Option<ecad_model::objects::panel::FaceCorner>,
    /// The fitted plate it is the drilling drawing of.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plate: Option<ecad_model::PanelItemId>,
    /// Its user fields that have a name or a value.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub user_fields: Vec<crate::user_fields::UserField>,
    /// A panel layout page's notes it has no room for, one line each (`pageprops` only).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes_not_shown: Vec<String>,
    /// With a write: false when nothing changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed: Option<bool>,
}
impl crate::commands::request::Reply for PageReply {}

/// The page's properties as `pageprops` reports them.
pub(crate) fn page_reply(doc: &Document, book: &Book, page: PageId, reports: Option<&ReportPages>) -> PageReply {
    let pg = doc.pages().get(&page);
    use crate::locations::designations::{Aspect, inherited_key, page_key};
    let prop = |k: &str| Aspect::of_property(k).and_then(|a| pg.and_then(|x| page_key(x, a)));
    let inherited = |k: &str| Aspect::of_property(k).and_then(|a| inherited_key(doc, page, a));
    let shown = |k: &str, v: Option<String>| v.map(|v| crate::locations::designations::display(doc, k, &v));
    let folder = book::folder_of(doc, page).filter(|f| doc.folders().contains_key(f));
    PageReply {
        page,
        number: book.number(doc, page),
        number_stored: pg.and_then(|x| x.number.as_ref()).map(|n| n.as_str().to_string()),
        position: book.position(page),
        title: pg.map(|x| x.title.as_str().to_string()),
        // Stored as entry keys of the project's list, shown as tags.
        function: shown(FUNCTION_KEY, prop(FUNCTION_KEY)),
        location: shown(LOCATION_KEY, prop(LOCATION_KEY)),
        function_key: prop(FUNCTION_KEY),
        location_key: prop(LOCATION_KEY),
        function_shown: shown(FUNCTION_KEY, inherited(FUNCTION_KEY)),
        location_shown: shown(LOCATION_KEY, inherited(LOCATION_KEY)),
        sheet: pg.and_then(|x| x.sheet).map(|s| s.text()),
        sheet_shown: ecad_model::document::sheet::sheet_of(doc, page).summary(),
        folder,
        folder_path: crate::releases::revisions::folder_path(doc, folder),
        generated: pg.and_then(|x| x.kind.generated_kind()),
        page_type: crate::styles::page::type_of(doc, page).text(),
        sheets: crate::pages::generated::sheets_of(doc, page, reports),
        sheet_numbers: crate::pages::generated::sheet_numbers(doc, book, page, reports),
        views: match pg.map(|x| x.kind) {
            Some(ecad_model::PageKind::PanelLayout { view, .. }) => view.views(),
            _ => None,
        },
        scale: match pg.map(|x| x.kind) {
            Some(ecad_model::PageKind::PanelLayout { scale, .. }) => Some(scale),
            _ => None,
        },
        cable_entry: match pg.map(|x| x.kind) {
            Some(ecad_model::PageKind::PanelLayout { view, .. }) => Some(view.cable_entry),
            _ => None,
        },
        device_detail: match pg.map(|x| x.kind) {
            Some(ecad_model::PageKind::PanelLayout { view, .. }) => Some(view.device_detail),
            _ => None,
        },
        holes_from: match pg.map(|x| x.kind) {
            Some(ecad_model::PageKind::PanelLayout { view, .. }) => view.holes_from,
            _ => None,
        },
        plate: pg.and_then(|x| x.kind.plate()),
        user_fields: pg.map(|x| crate::user_fields::rows(doc, ecad_model::objects::fields::Object::Page, &x.user)).unwrap_or_default(),
        notes_not_shown: Vec::new(),
        changed: None,
    }
}

/// How cross-references are written, in `projectprops`' words.
#[derive(Serialize, Deserialize, JsonSchema, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReferenceStyleWord {
    /// Page and zone (`12.C4`).
    #[serde(rename = "page-zone")]
    Zone,
    /// Page, column and row.
    #[serde(rename = "page-column-row")]
    ColumnRow,
    /// Page and column.
    #[serde(rename = "page-column")]
    Column,
}

impl ReferenceStyleWord {
    /// The word of a reference style.
    pub fn of(s: ReferenceStyle) -> ReferenceStyleWord {
        match s {
            ReferenceStyle::PageColumnRow => ReferenceStyleWord::ColumnRow,
            ReferenceStyle::PageColumn => ReferenceStyleWord::Column,
            ReferenceStyle::PageZone => ReferenceStyleWord::Zone,
        }
    }

    /// The reference style it names.
    pub fn style(self) -> ReferenceStyle {
        match self {
            ReferenceStyleWord::Zone => ReferenceStyle::PageZone,
            ReferenceStyleWord::ColumnRow => ReferenceStyle::PageColumnRow,
            ReferenceStyleWord::Column => ReferenceStyle::PageColumn,
        }
    }
}

/// A column of the revision table.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct RevisionColumn {
    /// The field it shows.
    pub field: String,
    /// Its header.
    pub header: String,
    /// Its width in millimetres on A3 (none: Description, which takes what is left).
    pub width: Option<f64>,
}

/// A row of the revision table.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct RevisionRow {
    /// The rev, as the scheme writes it (empty: unset).
    pub rev: String,
    /// The date, `YYYY-MM-DD` (empty: unset).
    pub date: String,
    /// The description.
    pub description: String,
    /// Who drew it.
    pub drawn: String,
    /// Who checked it.
    pub checked: String,
    /// Who approved it.
    pub approved: String,
    /// The change request.
    pub ecr: String,
    /// When it was drawn, checked and approved, `YYYY-MM-DD` (empty: unset).
    pub drawn_date: String,
    pub checked_date: String,
    pub approved_date: String,
    /// Whether it was issued.
    pub issued: bool,
    /// The release folder, when it was issued by a release.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub released: Option<String>,
    /// What that release's checks left out, in words: the rows ignored and the checks off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checks_left_out: Option<String>,
    /// The project's own columns, by field name.
    #[serde(flatten)]
    pub custom: BTreeMap<String, String>,
}

impl RevisionRow {
    /// The row's own keys, which a custom column never shadows.
    const OWN: [&str; 3] = ["issued", "released", "checks_left_out"];

    fn of(r: &Revision) -> RevisionRow {
        let [rev, date, description, drawn, checked, approved, ecr, drawn_date, checked_date, approved_date] = r.fields.clone();
        let custom = r
            .extra
            .iter()
            .filter(|(k, _)| !FIELDS.contains(&k.as_str()) && !RevisionRow::OWN.contains(&k.as_str()))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let checks_left_out = r.left_out.as_ref().and_then(crate::releases::release::left_out_words);
        RevisionRow {
            rev,
            date,
            description,
            drawn,
            checked,
            approved,
            ecr,
            drawn_date,
            checked_date,
            approved_date,
            issued: r.issued,
            released: r.released.clone(),
            checks_left_out,
            custom,
        }
    }

    /// A text field by name: one of [`FIELDS`] or a custom column (none: the row has no such field).
    pub fn field(&self, name: &str) -> Option<&str> {
        Some(match name {
            "rev" => &self.rev,
            "date" => &self.date,
            "description" => &self.description,
            "drawn" => &self.drawn,
            "checked" => &self.checked,
            "approved" => &self.approved,
            "ecr" => &self.ecr,
            "drawn_date" => &self.drawn_date,
            "checked_date" => &self.checked_date,
            "approved_date" => &self.approved_date,
            other => return self.custom.get(other).map(String::as_str),
        })
    }
}

impl ProjectReply {
    /// A project field of [`PROJECT_KEYS`] by name (none: unset, or not such a field).
    pub fn field(&self, name: &str) -> Option<&str> {
        match name {
            TITLE => self.title.as_deref(),
            DRAWING_NUMBER => self.drawing_number.as_deref(),
            PROJECT_NUMBER => self.project_number.as_deref(),
            CUSTOMER => self.customer.as_deref(),
            SITE => self.site.as_deref(),
            COMPANY => self.company.as_deref(),
            NOTICE => self.notice.as_deref(),
            STATUS => self.status.as_deref(),
            FUNCTION_KEY => self.function.as_deref(),
            LOCATION_KEY => self.location.as_deref(),
            _ => None,
        }
    }
}

/// Everything `projectprops` reports.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct ProjectReply {
    /// The project title.
    pub title: Option<String>,
    /// The drawing number.
    pub drawing_number: Option<String>,
    /// The project number.
    pub project_number: Option<String>,
    /// The customer.
    pub customer: Option<String>,
    /// The site.
    pub site: Option<String>,
    /// The company that makes the drawing.
    pub company: Option<String>,
    /// Its small print, as whose property the drawing is.
    pub notice: Option<String>,
    /// The status.
    pub status: Option<String>,
    /// The project's function, as a tag.
    pub function: Option<String>,
    /// The project's location, as a tag.
    pub location: Option<String>,
    /// Free properties (the cover's notes among them), by key.
    pub props: BTreeMap<String, String>,
    /// The sheet.
    pub sheet: String,
    /// The sheet, in words.
    pub sheet_shown: String,
    /// The page-number step.
    pub page_number_step: u32,
    /// How cross-references are written.
    pub reference_style: ReferenceStyleWord,
    /// Where contact tables go by default.
    pub contact_mirror: ecad_model::ContactMirror,
    /// Digits of a tag's number.
    pub tag_padding: u8,
    /// Whether tags have a leading `-`.
    pub tag_dash: bool,
    /// Whether tags keep the case they are typed in.
    pub tag_case: Case,
    /// The revision table's columns.
    pub revision_columns: Vec<RevisionColumn>,
    /// The revision columns as stored (none: the built-in ones).
    pub revision_columns_stored: Option<String>,
    /// The revisions page's own columns as stored (none: the title block's).
    pub revision_page_columns_stored: Option<String>,
    /// How the pending revision shows.
    pub revision_pending: revisions::PendingStyle,
    /// The revision scheme.
    pub rev_scheme: ecad_model::RevScheme,
    /// The tag prefix of each starter symbol that has a tag (`-K`).
    pub tag_prefixes: BTreeMap<String, String>,
    /// How label colours are written.
    pub colour_style: ecad_model::geometry::colour::ColourWords,
    /// Wire label height in mm.
    pub label_height: f64,
    /// Whether tags are provisional until Finalise.
    pub provisional: bool,
    /// The revision table's rows.
    pub revisions: Vec<RevisionRow>,
    /// The pending revision's rev.
    pub pending_rev: String,
    /// With a write: false when nothing changed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed: Option<bool>,
    /// With a change: the revision columns were narrowed to fit, in words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub narrowed: Option<String>,
    /// With a change: what else was done, in words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}
impl crate::commands::request::Reply for ProjectReply {}

/// Everything `projectprops` reports.
pub(crate) fn project_reply(doc: &Document, registry: &ecad_model::registry::data::Registry) -> ProjectReply {
    let field = |k: &str| match crate::locations::designations::Aspect::of_property(k) {
        // The function and location show their tags (fields of the project).
        Some(a) => crate::locations::designations::default_key(doc.project(), a).map(|v| crate::locations::designations::display(doc, k, &v)),
        None => crate::pages::frames::project_text(doc, k),
    };
    // The cover's notes are written as a free property and stored as the project's info: reported with the free ones.
    let notes = ecad_model::InfoField::Notes;
    let info = doc.project().info.get(notes).map(|v| (ecad_model::Word::word(notes).to_string(), v.to_string()));
    let props = doc
        .display()
        .iter()
        .filter(|(k, _)| {
            !PROJECT_KEYS.contains(&k.as_str())
                && !k.starts_with(revisions::PREFIX)
                && !ecad_model::naming::keys::in_area(k, ecad_model::naming::keys::Area::Numbering)
                && !ecad_model::naming::keys::in_area(k, ecad_model::naming::keys::Area::Tags)
                && !ecad_model::naming::keys::in_area(k, ecad_model::naming::keys::Area::Revisions)
        })
        .map(|(k, v)| (k.clone(), v.clone()))
        .chain(info)
        .collect();
    let style = crate::defaults::print::tag_style(doc);
    let tag_prefixes = crate::devices::commands::devices::prefixes(doc);
    ProjectReply {
        title: field(TITLE),
        drawing_number: field(DRAWING_NUMBER),
        project_number: field(PROJECT_NUMBER),
        customer: field(CUSTOMER),
        site: field(SITE),
        company: field(COMPANY),
        notice: field(NOTICE),
        status: field(STATUS),
        function: field(FUNCTION_KEY),
        location: field(LOCATION_KEY),
        props,
        sheet: doc.settings().sheet().text(),
        sheet_shown: doc.settings().sheet().summary(),
        page_number_step: doc.settings().page_number_step(),
        reference_style: ReferenceStyleWord::of(doc.settings().reference_style()),
        contact_mirror: doc.settings().contact_mirror,
        tag_padding: crate::devices::padding(doc),
        tag_dash: style.dash,
        tag_case: style.case,
        revision_columns: revisions::columns(doc).into_iter().map(|c| RevisionColumn { field: c.field, header: c.header, width: c.width }).collect(),
        revision_columns_stored: doc.display().get(revisions::COLUMNS_KEY).cloned(),
        revision_page_columns_stored: doc.display().get(revisions::PAGE_COLUMNS_KEY).cloned(),
        revision_pending: revisions::PendingStyle::of(doc),
        rev_scheme: doc.project().rev_scheme.clone(),
        tag_prefixes,
        // The wiring settings the Project settings popout edits.
        colour_style: doc.settings().wiring.colour_style(),
        label_height: wire_label_height(doc, registry),
        // Project settings → Numbering.
        provisional: ecad_model::naming::numbering::provisional_on(doc),
        revisions: revisions::list(doc).iter().map(RevisionRow::of).collect(),
        pending_rev: revisions::pending_rev(doc),
        changed: None,
        narrowed: None,
        message: None,
    }
}

/// The wire label cap height the project resolves to, millimetres (its chosen one, its standard's
/// or the built-in).
pub fn wire_label_height(doc: &ecad_model::Document, registry: &ecad_model::registry::data::Registry) -> f64 {
    registry
        .sets()
        .find_map(|s| s.find(ecad_model::look::WIRE_LABEL_HEIGHT_KEY))
        .map_or(0.0, |e| ecad_model::registry::resolve(doc, e, ecad_model::registry::Scope::project()).number())
}
