//! The generic page commands: `renamepage` and `movepage`. Their rules are
//! [`super::sheets`]; `newpage`, `openpage` and `ecadinspect` need the session and stay the
//! engine's.

use ecad_model::{FolderId, PageId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::sheets::{move_page_ops, move_page_to, page_title, rename_page};
use crate::commands::input::nullable;
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;

/// Renames a page in one transaction; the same title changes nothing.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RenamepageParams {
    /// The page.
    pub page: PageId,
    /// Its new title: 1 to 200 characters, no control characters.
    pub title: String,
}

/// A page renamed or moved, as `renamepage` and `movepage` answer.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct PageMovedReply {
    /// The page.
    pub page: PageId,
    /// Its title (absent when it moved into a folder).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Its position in the book, 1 = first (absent when it moved into a folder).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<usize>,
    /// The folder it moved into, null for the top level (only when it moved into a folder).
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub folder: Option<Option<FolderId>>,
    /// False when nothing changed.
    pub changed: bool,
}
impl Reply for PageMovedReply {}

/// `renamepage`: rename a page.
pub enum Renamepage {}
impl Request for Renamepage {
    const ID: &'static str = "renamepage";
    type Params = RenamepageParams;
    type Reply = PageMovedReply;
}

/// Moves a page to a position (`{page, index}`, 1 = first), or into a folder (`{page, folder, index?}`: null is
/// the top level, 1 = first of its pages, default last). The same position changes nothing.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MovepageParams {
    /// The page.
    pub page: PageId,
    /// Its new position (1 = first); with `folder`, among the folder's pages.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<usize>,
    /// The folder it moves into; null for the top level.
    #[serde(default, deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    pub folder: Option<Option<FolderId>>,
}

/// `movepage`: move a page.
pub enum Movepage {}
impl Request for Movepage {
    const ID: &'static str = "movepage";
    type Params = MovepageParams;
    type Reply = PageMovedReply;
}

impl Generic for Renamepage {
    const TITLE: &'static str = "Rename Page";

    fn check(p: &RenamepageParams, _registry: &ecad_model::registry::data::Registry) -> Result<(), CmdError> {
        page_title(&p.title).map(|_| ())
    }

    fn run(p: RenamepageParams, cx: &mut Cx<'_>) -> Result<Outcome<PageMovedReply>, CmdError> {
        let title = page_title(&p.title)?;
        let page = p.page;
        let done = rename_page(cx.doc, page, title.as_str())?;
        let reply = PageMovedReply { page, title: Some(done.title), index: Some(done.index), folder: None, changed: !done.ops.is_empty() };
        Ok(Outcome::edit_if_any("Rename page", done.ops, reply))
    }
}

impl Generic for Movepage {
    const TITLE: &'static str = "Move Page";

    fn run(p: MovepageParams, cx: &mut Cx<'_>) -> Result<Outcome<PageMovedReply>, CmdError> {
        let (page, index) = (p.page, p.index);
        match p.folder {
            Some(folder) => {
                let ops = move_page_ops(cx.doc, page, folder, index)?;
                let changed = !ops.is_empty();
                let reply = PageMovedReply { page, title: None, index: None, folder: changed.then_some(folder), changed };
                Ok(Outcome::edit_if_any("Move page", ops, reply))
            }
            None => {
                let done = move_page_to(cx.doc, page, index)?;
                let reply = PageMovedReply { page, title: Some(done.title), index: Some(done.index), folder: None, changed: !done.ops.is_empty() };
                Ok(Outcome::edit_if_any("Move page", done.ops, reply))
            }
        }
    }
}
