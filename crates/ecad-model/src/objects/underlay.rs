//! Underlays: a DXF shown on a page under everything else there, as a plain background.
//!
//! # Semantics
//! - An [`Underlay`] sits on one page of any kind (at most one per page). Its DXF is kept in the project file's
//!   `assets` table, named by [`AssetHash`]; `source` is the path a person gave, kept to say where it came from. An
//!   underlay placed from data (an agent's) has none.
//! - Underlays are kept in `Document.underlays` by [`UnderlayId`](crate::UnderlayId), made, changed and removed by
//!   `CreateUnderlay`, `ModifyUnderlay` and `DeleteUnderlay` (the whole record before and after).
//! - It means nothing electrical: it names no device and no enclosure.
//!
//! This module excludes reading a DXF (the engine's import) and how an underlay is drawn.

use serde::{Deserialize, Serialize};

pub use crate::document::doc::settings::ContentHash as AssetHash;
use crate::geometry::geom::Pt;
use crate::naming::id::PageId;
use crate::naming::text::Text;

/// Most characters of a path an underlay keeps.
pub const MAX_PATH: usize = 1024;
/// The farthest an underlay's corner may be from its page's, in paper millimetres.
pub const MAX_AT_MM: f64 = 10_000.0;
/// The smallest and largest scale an underlay is drawn at (paper mm per mm of the DXF).
pub const SCALE_RANGE: (f64, f64) = (0.01, 100.0);

/// The media type of a kept DXF.
pub const DXF_MEDIA: &str = "image/vnd.dxf";

/// A file's bytes kept in the project (an underlay's DXF), with its media type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub media: String,
    pub bytes: std::sync::Arc<[u8]>,
}

/// A path as a person gave it.
pub type SourcePath = Text<MAX_PATH>;

/// A DXF on a page as its background (stored intent).
///
/// # Semantics
/// `at` is where the bottom-left corner of what the DXF holds sits on the page, in paper millimetres. `scale` is paper mm per mm of the DXF (1.0
/// draws it as drawn).
///
/// # Example
/// ```
/// use ecad_model::objects::underlay::AssetHash;
/// use ecad_model::{PageId, Pt, Underlay};
/// let u = Underlay { page: PageId(1), source: None, dxf: AssetHash([7; 32]), at: Pt::new(20.0, 30.0), scale: 0.5 };
/// assert!(u.problem().is_none());
/// assert!(Underlay { scale: 0.0, ..u }.problem().is_some());
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Underlay {
    /// The page it is drawn on.
    pub page: PageId,
    /// The DXF's path as given; `None` for an underlay placed from data.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<SourcePath>,
    /// The kept copy of the DXF, in the file's `assets` table.
    pub dxf: AssetHash,
    pub at: Pt,
    pub scale: f64,
}

impl Underlay {
    /// Why it is not well formed, if it is not: a scale outside [`SCALE_RANGE`], or a position that is not a finite
    /// number within ± [`MAX_AT_MM`].
    pub fn problem(&self) -> Option<String> {
        if !(self.scale.is_finite() && self.scale >= SCALE_RANGE.0 && self.scale <= SCALE_RANGE.1) {
            return Some("its scale must be from 0.01 to 100".into());
        }
        if !(self.at.x.is_finite() && self.at.y.is_finite() && self.at.x.abs() <= MAX_AT_MM && self.at.y.abs() <= MAX_AT_MM) {
            return Some("its position must be a number within 10000 mm".into());
        }
        None
    }
}
