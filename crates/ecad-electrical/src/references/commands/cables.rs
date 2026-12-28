//! The rules of the commands that read cable references: `cablegoto` (the other end) and `cablereferences` (the list). Each
//! reads the document; the derivations themselves are [`crate::references::cables`]. Adding a reference is
//! [`crate::references::commands::add`].
//!
//! Excludes: opening pages and moving the view (`cablegoto`'s engine half), the interactive forms
//! and the JSON.

use ecad_model::{CableId, Document, ItemId, PageId, Pt, RepresentationId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::run::{Access, Cx, Generic, Outcome, Pages, Reply, Request};
use crate::error::CmdError;
use crate::references::cables;

/// The other end of a reference, as `cablegoto` goes to it.
#[derive(Debug, Clone, PartialEq)]
pub struct OtherEnd {
    /// Its page.
    pub page: PageId,
    /// Its reference representation.
    pub reference: RepresentationId,
    /// Its Point item.
    pub item: ItemId,
    pub at: Pt,
    /// `Page 3, at the other end of cable -W01 (…).`
    pub message: String,
}

/// `cablegoto`: the other end of `reference`.
///
/// # Errors
/// No such reference; it has no other end, or the other end cannot be located.
pub fn other_end(doc: &Document, reference: RepresentationId) -> Result<OtherEnd, CmdError> {
    const NO_OTHER: &str = "this reference has no other end";
    const NOT_LOCATED: &str = "the other end cannot be located";
    let references = cables::all(doc);
    let here = references.iter().find(|r| r.reference == reference).ok_or(CmdError::NotFound(ecad_model::Noun::Reference))?;
    let other = here.partner().ok_or(CmdError::refused(NO_OTHER))?;
    let there = references.iter().find(|r| r.reference == other).ok_or(CmdError::refused(NO_OTHER))?;
    let item = there.item.ok_or(CmdError::refused(NOT_LOCATED))?;
    let at = there.at.ok_or(CmdError::refused(NOT_LOCATED))?;
    let message = format!(
        "{}, at the other end of cable {} ({}).",
        cables::page_words(doc, there.page).replacen("page", "Page", 1),
        crate::cables::cable_title(doc, there.cable),
        there.locator()
    );
    Ok(OtherEnd { page: there.page, reference: other, item, at, message })
}

// ---------------------------------------------------------------------------------------------
// The commands (generic: crate::commands::run). `cablegoto` opens a page, zooms and selects, and
// stays the engine's.

/// Every cable reference, or one cable's. Read only.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CablereferencesParams {
    /// Only this cable's references.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cable: Option<CableId>,
}

/// `cablereferences`' answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CablereferencesReply {
    /// The references, in page order, then column, then ID.
    pub references: Vec<cables::CableReferenceRow>,
}
impl Reply for CablereferencesReply {}

/// `cablereferences`: the cable references.
pub enum Cablereferences {}
impl Request for Cablereferences {
    const ID: &'static str = "cablereferences";
    type Params = CablereferencesParams;
    type Reply = CablereferencesReply;
}

impl Generic for Cablereferences {
    const TITLE: &'static str = "List Cable References";
    const PAGES: Pages = Pages::Any;
    const ACCESS: Access = Access::Reads;

    fn run(p: CablereferencesParams, cx: &mut Cx<'_>) -> Result<Outcome<CablereferencesReply>, CmdError> {
        let doc = cx.doc;
        if let Some(k) = p.cable
            && !doc.cables().contains_key(&k)
        {
            return Err(CmdError::NotFound(ecad_model::Noun::Cable));
        }
        let references: Vec<_> = cables::all(doc).into_iter().filter(|r| p.cable.is_none_or(|k| r.cable == k)).collect();
        Ok(Outcome::answer(CablereferencesReply { references: cables::reference_rows(doc, &references) }))
    }
}
