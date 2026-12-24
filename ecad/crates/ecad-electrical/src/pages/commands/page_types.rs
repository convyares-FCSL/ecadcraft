//! The rules of the page type and folder commands: a folder's start number
//! (`folderprops`), the page numbers `renumberpages` writes, and which generated pages
//! `deletepage` removes. The numbering rules themselves are [`crate::pages::page_types`]; the engine
//! crate's shims bring the reports up to date, open the page shown, commit the ops and answer with
//! their typed replies.

use std::collections::BTreeSet;

use ecad_model::document::book::Book;
use ecad_model::{Document, Folder, FolderId, Op, PageId, PageNo};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::nullable;
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;
use crate::pages::page_types::*;
use crate::reports::kept::ReportModels;

/// Most pages one `deletepage` names.
pub const MAX_PAGES: usize = 1_000;

// ---------------------------------------------------------------------------------------------
// folderprops

/// A start number as written: blank clears it (`None`), else 1 to 6 digits (trimmed).
///
/// # Errors
/// Anything else.
pub(crate) fn start_value(text: &str) -> Result<Option<String>, CmdError> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(None);
    }
    if is_start(t) { Ok(Some(t.to_string())) } else { Err(CmdError::refused(BAD_START)) }
}

/// What `folderprops` reads or writes.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct FolderStart {
    /// The folder's name (`(gone)` for a start key whose folder is gone).
    pub name: String,
    /// The start number before.
    pub before: Option<String>,
    /// With a write: the start number after, and the op (none when it is the same).
    pub write: Option<(Option<String>, Vec<Op>)>,
}

/// `folderprops {folder, start?}`: folder `folder`'s start number, read (`start` absent) or set
/// (`Some(None)` clears it).
///
/// # Errors
/// No such folder (a start key whose folder is gone may only be cleared).
pub(crate) fn plan_folderprops(doc: &Document, folder: FolderId, start: Option<Option<String>>) -> Result<FolderStart, CmdError> {
    let old = doc.folders().get(&folder).ok_or(CmdError::NotFound(ecad_model::Noun::Folder))?;
    let before = old.start.as_ref().map(|s| s.as_str().to_string());
    let write = match start {
        None => None,
        Some(after) => {
            let stored = match after.as_deref() {
                Some(t) => Some(PageNo::parse(t).ok_or(CmdError::refused(BAD_START))?),
                None => None,
            };
            let now = Folder { start: stored, ..old.clone() };
            let ops = if now == *old { Vec::new() } else { vec![Op::ModifyFolder { id: folder, before: old.clone(), after: now }] };
            Some((after, ops))
        }
    };
    Ok(FolderStart { name: old.name.to_string(), before, write })
}

/// A new top-level folder named `name`, starting at `start` when one is given (blank: none): its id and the
/// one op that adds it.
///
/// # Errors
/// A bad name, a sibling of that name, or a bad start number.
pub fn plan_new_folder(doc: &Document, ids: &mut ecad_model::IdAllocator, name: &str, start: Option<&str>) -> Result<(FolderId, Op), CmdError> {
    let name = super::sheets::folder_name(name)?;
    let (id, mut op) = super::sheets::new_folder(doc, ids, &name, None)?;
    if let Some(n) = start.map(str::trim).filter(|t| !t.is_empty()).map(start_value).transpose()?.flatten()
        && let Op::AddFolder { folder, .. } = &mut op
    {
        folder.start = Some(PageNo::parse(&n).ok_or(CmdError::refused(BAD_START))?);
    }
    Ok((id, op))
}

/// The echo of a folder's new start number.
pub(crate) fn start_words(name: &str, after: Option<&str>) -> String {
    match after {
        Some(n) => format!("Folder \"{name}\" starts at {n}. Press Renumber pages to number its pages from it."),
        None => format!("Folder \"{name}\" has no start number now."),
    }
}

// ---------------------------------------------------------------------------------------------
// renumberpages

/// The folder `renumberpages` is limited to, checked.
///
/// # Errors
/// No such folder.
pub(crate) fn folder_scope(doc: &Document, folder: Option<FolderId>) -> Result<Option<FolderId>, CmdError> {
    match folder {
        Some(f) if !doc.folders().contains_key(&f) => Err(CmdError::NotFound(ecad_model::Noun::Folder)),
        f => Ok(f),
    }
}

/// What `renumberpages` records and says.
#[derive(Debug, Clone, PartialEq)]
pub struct Renumbered {
    /// One `SetProperty` of each page's number (empty when already in order).
    pub ops: Vec<Op>,
    /// Each page renumbered and its new number.
    pub pages: Vec<(PageId, String)>,
    /// The folders whose numbers overlap, in words.
    pub overlaps: Vec<String>,
}

/// `renumberpages {folder?}`: each folder from its start number, the rest from 1; with `scope`,
/// that folder and its sub-folders only. `reports` are the generated pages kept.
pub(crate) fn plan_renumber(doc: &Document, reports: Option<&ReportModels>, scope: Option<FolderId>) -> Renumbered {
    let pages = renumber(doc, reports, scope);
    let overlaps = overlaps(doc, reports).into_iter().map(|(a, b, n)| overlap_sentence(doc, a, b, n).english()).collect();
    let ops = pages
        .iter()
        .filter_map(|(page, n)| {
            let before = doc.pages().get(page)?;
            let after = ecad_model::Page { number: ecad_model::PageNo::parse(n), ..before.clone() };
            (after != *before).then(|| Op::ModifyPage { id: *page, before: before.clone(), after })
        })
        .collect();
    Renumbered { ops, pages, overlaps }
}

// ---------------------------------------------------------------------------------------------
// deletepage

/// What `deletepage` records and says.
#[derive(Debug, Clone, PartialEq)]
pub struct Deleted {
    /// The erase of what is drawn on the pages, then one `RemovePage` per page, from the back.
    pub ops: Vec<Op>,
    /// The page to show instead, when the page shown goes.
    pub show: Option<PageId>,
    pub message: String,
}

/// `deletepage {page | pages}`: the pages `pages` removed (one transaction), each with its drawing from 3D and what
/// is drawn on it, with `active` the page shown. `content` gives the ops erasing everything drawn on the pages (and
/// what that erase takes along, such as a device whose last symbol was there), with notes to say; they come first.
///
/// # Errors
/// None named, no such page, a page [`deletable`](crate::pages::page_types::deletable) refuses (a panel layout
/// page), or every page.
pub fn plan_deletepage(
    doc: &Document, pages: &[PageId], active: PageId, content: &dyn Fn(&Document, &BTreeSet<PageId>) -> (Vec<Op>, Vec<String>),
) -> Result<Deleted, CmdError> {
    if pages.is_empty() {
        return Err(CmdError::input("Give the page to delete."));
    }
    let set: BTreeSet<PageId> = pages.iter().copied().collect();
    for page in &set {
        if !doc.pages().contains_key(page) {
            return Err(CmdError::NotFound(ecad_model::Noun::Page));
        }
        if !crate::pages::page_types::deletable(doc, *page) {
            return Err(CmdError::refused(LAYOUT_PAGE));
        }
    }
    let remaining: Vec<PageId> = doc.page_order().iter().copied().filter(|p| !set.contains(p)).collect();
    if remaining.is_empty() {
        return Err(CmdError::refused("A project keeps at least one page."));
    }
    // Remove from the back so each index is the page's place when its op is applied (and undo,
    // reversed, puts them back in order).
    let mut placed: Vec<(usize, PageId)> = doc.page_order().iter().enumerate().filter(|(_, p)| set.contains(p)).map(|(i, p)| (i, *p)).collect();
    placed.sort_by_key(|p| std::cmp::Reverse(p.0));
    let (mut ops, notes) = content(doc, &set);
    let mut words = Vec::new();
    let book = Book::of(doc);
    for (index, page) in &placed {
        let Some(x) = doc.pages().get(page) else { continue };
        words.push(format!("{} ({})", x.title, book.number(doc, *page)));
        if let Some((u, under)) = doc.underlay_on(*page) {
            ops.push(Op::DeleteUnderlay { id: u, underlay: Box::new(under.clone()) });
        }
        for (id, p) in doc.placed_images().iter().filter(|(_, p)| p.page == *page) {
            ops.push(Op::DeletePlacedImage { id: *id, placed: Box::new(p.clone()) });
        }
        ops.push(Op::RemovePage { id: *page, page: x.clone(), index: *index });
    }
    words.reverse();
    // The page shown moves to the page before it when it goes.
    let show = if set.contains(&active) {
        let at = doc.page_order().iter().position(|p| *p == active).unwrap_or(0);
        let earlier = doc.page_order().get(..at).unwrap_or_default().iter().rev().find(|p| !set.contains(p)).copied();
        earlier.or(remaining.first().copied())
    } else {
        None
    };
    let mut message = format!("Removed {}", words.join(", "));
    for n in notes {
        message.push_str("; ");
        message.push_str(n.trim_end_matches('.'));
    }
    message.push_str(". Press u to bring it back.");
    Ok(Deleted { ops, show, message })
}

// ---------------------------------------------------------------------------------------------
// The commands (generic: crate::commands::run). `deletepage` closes the page's view and stays the
// engine's.

/// A folder's start number: 1 to 6 digits ("100"), leading zeros set the width; null or blank clears it. Without
/// `start` it reads it.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FolderpropsParams {
    /// The folder.
    pub folder: FolderId,
    /// The start number, or null to clear it.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub start: Option<Option<String>>,
}

/// A folder's start number, read or written.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct FolderpropsReply {
    /// The folder.
    pub folder: FolderId,
    /// Its name.
    pub name: String,
    /// Its start number now (none: it has none).
    pub start: Option<String>,
    /// With a write: false when it was the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed: Option<bool>,
    /// With a change: what was done, in words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}
impl Reply for FolderpropsReply {}

/// `folderprops`: a folder's start number.
pub enum Folderprops {}
impl Request for Folderprops {
    const ID: &'static str = "folderprops";
    type Params = FolderpropsParams;
    type Reply = FolderpropsReply;
}

/// Renumbers each folder's pages from its start number, the rest from 1; with `folder`, only that folder and its
/// sub-folders. One transaction.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct RenumberpagesParams {
    /// Only this folder and its sub-folders.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<FolderId>,
}

/// A page renumbered and its new number.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct RenumberedPage {
    /// The page.
    pub page: PageId,
    /// Its number now.
    pub number: String,
}

/// What `renumberpages` did.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct RenumberpagesReply {
    /// How many pages were renumbered.
    pub renumbered: usize,
    /// Each page renumbered (absent: none).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pages: Vec<RenumberedPage>,
    /// What was done, in words.
    pub message: String,
    /// The folders whose numbers overlap, in words.
    pub overlaps: Vec<String>,
}
impl Reply for RenumberpagesReply {}

/// `renumberpages`: renumber the pages.
pub enum Renumberpages {}
impl Request for Renumberpages {
    const ID: &'static str = "renumberpages";
    type Params = RenumberpagesParams;
    type Reply = RenumberpagesReply;
}

impl Generic for Folderprops {
    const TITLE: &'static str = "Folder Properties";

    fn check(p: &FolderpropsParams, _registry: &ecad_model::registry::data::Registry) -> Result<(), CmdError> {
        match &p.start {
            Some(Some(t)) => start_value(t).map(|_| ()),
            _ => Ok(()),
        }
    }

    fn run(p: FolderpropsParams, cx: &mut Cx<'_>) -> Result<Outcome<FolderpropsReply>, CmdError> {
        let start = match p.start {
            None => None,
            Some(None) => Some(None),
            Some(Some(t)) => Some(start_value(&t)?),
        };
        let folder = p.folder;
        let planned = plan_folderprops(cx.doc, folder, start)?;
        let name = planned.name;
        let Some((after, ops)) = planned.write else {
            return Ok(Outcome::answer(FolderpropsReply { folder, name, start: planned.before, changed: None, message: None }));
        };
        if ops.is_empty() {
            return Ok(Outcome::answer(FolderpropsReply { folder, name, start: after, changed: Some(false), message: None }));
        }
        let line = start_words(&name, after.as_deref());
        let reply = FolderpropsReply { folder, name, start: after, changed: Some(true), message: Some(line.clone()) };
        Ok(Outcome::edit("Folder start number", ops, reply).echo(Some(line)))
    }
}

impl Generic for Renumberpages {
    const TITLE: &'static str = "Renumber Pages";

    fn run(p: RenumberpagesParams, cx: &mut Cx<'_>) -> Result<Outcome<RenumberpagesReply>, CmdError> {
        let doc = cx.doc;
        let scope = folder_scope(doc, p.folder)?;
        if crate::pages::generated::has_bom_page(doc) {
            cx.derived.reports(doc);
        }
        let plan = plan_renumber(doc, cx.derived.kept_reports(), scope);
        if plan.ops.is_empty() {
            let line = "Page numbers already in order.".to_string();
            let reply = RenumberpagesReply { renumbered: 0, pages: Vec::new(), message: line.clone(), overlaps: plan.overlaps };
            return Ok(Outcome::answer(reply).echo(Some(line)));
        }
        let count = plan.pages.len();
        let pages = plan.pages.into_iter().map(|(page, number)| RenumberedPage { page, number }).collect();
        let line = format!("Renumbered {count} page{}.", if count == 1 { "" } else { "s" });
        let mut lines = vec![line.clone()];
        lines.extend(plan.overlaps.iter().cloned());
        let reply = RenumberpagesReply { renumbered: count, pages, message: line, overlaps: plan.overlaps };
        Ok(Outcome::edit("Renumber pages", plan.ops, reply).echo_lines(lines))
    }
}
