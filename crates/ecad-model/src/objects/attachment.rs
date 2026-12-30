//! Attachments: files kept in the project that are no pictures. A test of the simulation is one, and the setup that its tests share.
//!
//! # Semantics
//! - An [`Attachment`] is an item of the project in `Document.attachments`, by [`AttachmentId`](crate::AttachmentId). Its bytes are in
//!   the project file's `assets` table once, named by [`AssetHash`]. The document and its history hold what it is, its name and the
//!   hash, never the bytes, so that a changed test is one short step and opening a project reads none of them.
//! - It is put in, changed and taken out by `CreateAttachment`, `ModifyAttachment` and `DeleteAttachment`. The bytes stay in the file as
//!   long as a step, a branch or a revision names them: undo and older revisions find the test they had.
//! - Its name is here alone and not in the bytes: a merge names one of two anew without them.
//! - No two tests share a name, in any case, and there is one shared setup at most.
//!
//! Excluded: what the bytes say, which `ecad-simulation` reads and checks before they are taken in.

use serde::{Deserialize, Serialize};

pub use crate::document::doc::settings::ContentHash as AssetHash;
use crate::naming::text::Text;

/// Most characters of an attachment's name.
pub const MAX_NAME: usize = 200;
/// The media type of every attachment's bytes.
pub const MEDIA: &str = "application/json";

/// An attachment's name.
pub type AttachmentName = Text<MAX_NAME>;

crate::word_enum! {
    /// What an attachment is.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum AttachmentKind {
        /// A test of the simulation.
        Test,
        /// The setup that the tests of the simulation share.
        SimulationSetup,
    }
}

impl AttachmentKind {
    /// It in words, to begin a line with.
    pub fn name(self) -> &'static str {
        match self {
            AttachmentKind::Test => "Test",
            AttachmentKind::SimulationSetup => "Simulation setup",
        }
    }
}

/// A file kept in the project (stored intent).
///
/// # Example
/// ```
/// use ecad_model::objects::attachment::{AssetHash, Attachment, AttachmentKind};
///
/// let test = Attachment { name: "Pump starts".parse().unwrap(), kind: AttachmentKind::Test, hash: AssetHash([7; 32]), bytes: 410 };
/// assert!(test.problem().is_none());
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Attachment {
    pub name: AttachmentName,
    pub kind: AttachmentKind,
    /// The kept bytes, in the file's `assets` table.
    pub hash: AssetHash,
    /// Their size.
    pub bytes: u64,
}

impl Attachment {
    /// Why it is not well formed, if it is not: a name that is blank, or nothing in it.
    pub fn problem(&self) -> Option<String> {
        if self.name.trim().is_empty() {
            return Some("its name is blank".into());
        }
        (self.bytes == 0).then(|| "it has no bytes".into())
    }
}
