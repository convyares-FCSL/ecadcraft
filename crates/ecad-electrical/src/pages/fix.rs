//! What puts a row about a page's type or a folder's start number right.

use ecad_model::{FolderId, PageId};
use serde_json::{Value, json};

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
