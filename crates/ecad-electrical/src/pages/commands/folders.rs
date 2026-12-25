//! The generic folder commands: `newfolder`, `renamefolder`, `movefolder` and `deletefolder`. Their
//! rules are [`super::sheets`].

use ecad_model::FolderId;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::sheets::{delete_folder, folder_name, move_folder, new_folder, rename_folder};
use crate::commands::input::nullable;
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;

/// A new folder, last among its siblings.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NewfolderParams {
    /// The folder's name: 1 to 100 characters.
    pub name: String,
    /// The folder it goes in (absent or null: the top level).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<FolderId>,
}

/// A folder and its name, as `newfolder` and `renamefolder` answer.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct FolderReply {
    /// The folder.
    pub folder: FolderId,
    /// Its name now.
    pub name: String,
    /// False when the name was the same (`renamefolder` only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed: Option<bool>,
}
impl Reply for FolderReply {}

/// `newfolder`: a new folder.
pub enum Newfolder {}
impl Request for Newfolder {
    const ID: &'static str = "newfolder";
    type Params = NewfolderParams;
    type Reply = FolderReply;
}

/// Renames a folder; the same name changes nothing.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RenamefolderParams {
    /// The folder.
    pub folder: FolderId,
    /// Its new name: 1 to 100 characters.
    pub name: String,
}

/// `renamefolder`: rename a folder.
pub enum Renamefolder {}
impl Request for Renamefolder {
    const ID: &'static str = "renamefolder";
    type Params = RenamefolderParams;
    type Reply = FolderReply;
}

/// Moves a folder into another folder or to the top level.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MovefolderParams {
    /// The folder.
    pub folder: FolderId,
    /// The folder it goes in, or null for the top level.
    #[serde(deserialize_with = "nullable", skip_serializing_if = "Option::is_none")]
    #[schemars(required, with = "crate::commands::input::OrNull<FolderId>")]
    pub parent: Option<Option<FolderId>>,
    /// Its place among its new siblings, 1 = first (default last).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<usize>,
}

/// What `movefolder` did.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct MovefolderReply {
    /// The folder.
    pub folder: FolderId,
    /// False when it was already there.
    pub changed: bool,
}
impl Reply for MovefolderReply {}

/// `movefolder`: move a folder.
pub enum Movefolder {}
impl Request for Movefolder {
    const ID: &'static str = "movefolder";
    type Params = MovefolderParams;
    type Reply = MovefolderReply;
}

/// Deletes a folder; its pages and sub-folders move to its parent.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeletefolderParams {
    /// The folder.
    pub folder: FolderId,
}

/// What `deletefolder` did.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct DeletefolderReply {
    /// The folder deleted.
    pub folder: FolderId,
    /// How many of its pages moved to its parent.
    pub pages_moved: usize,
    /// What was done, in words.
    pub message: String,
}
impl Reply for DeletefolderReply {}

/// `deletefolder`: delete a folder.
pub enum Deletefolder {}
impl Request for Deletefolder {
    const ID: &'static str = "deletefolder";
    type Params = DeletefolderParams;
    type Reply = DeletefolderReply;
}

impl Generic for Newfolder {
    const TITLE: &'static str = "New Folder";

    fn check(p: &NewfolderParams, _registry: &ecad_model::registry::data::Registry) -> Result<(), CmdError> {
        folder_name(&p.name).map(|_| ())
    }

    fn run(p: NewfolderParams, cx: &mut Cx<'_>) -> Result<Outcome<FolderReply>, CmdError> {
        let name = folder_name(&p.name)?;
        let (folder, op) = new_folder(cx.doc, cx.ids, &name, p.parent)?;
        Ok(Outcome::edit("New folder", vec![op], FolderReply { folder, name: name.as_str().to_string(), changed: None }))
    }
}

impl Generic for Renamefolder {
    const TITLE: &'static str = "Rename Folder";

    fn check(p: &RenamefolderParams, _registry: &ecad_model::registry::data::Registry) -> Result<(), CmdError> {
        folder_name(&p.name).map(|_| ())
    }

    fn run(p: RenamefolderParams, cx: &mut Cx<'_>) -> Result<Outcome<FolderReply>, CmdError> {
        let folder = p.folder;
        let name = folder_name(&p.name)?;
        Ok(match rename_folder(cx.doc, folder, &name)? {
            None => Outcome::answer(FolderReply { folder, name: name.as_str().to_string(), changed: Some(false) }),
            Some(op) => Outcome::edit("Rename folder", vec![op], FolderReply { folder, name: name.as_str().to_string(), changed: Some(true) }),
        })
    }
}

impl Generic for Movefolder {
    const TITLE: &'static str = "Move Folder";

    fn run(p: MovefolderParams, cx: &mut Cx<'_>) -> Result<Outcome<MovefolderReply>, CmdError> {
        let (folder, parent, index) = (p.folder, p.parent.flatten(), p.index);
        let ops = move_folder(cx.doc, folder, parent, index)?;
        let changed = !ops.is_empty();
        Ok(Outcome::edit_if_any("Move folder", ops, MovefolderReply { folder, changed }))
    }
}

impl Generic for Deletefolder {
    const TITLE: &'static str = "Delete Folder";

    fn run(p: DeletefolderParams, cx: &mut Cx<'_>) -> Result<Outcome<DeletefolderReply>, CmdError> {
        let folder = p.folder;
        let done = delete_folder(cx.doc, folder)?;
        let echo = done.message.clone();
        let reply = DeletefolderReply { folder, pages_moved: done.pages, message: done.message };
        Ok(Outcome::edit("Delete folder", done.ops, reply).echo(Some(echo)))
    }
}
