//! Images: pictures kept in the project, and where each is placed on a page.
//!
//! # Semantics
//! - An [`Image`] is an item of the project in `Document.images`, by [`ImageId`](crate::ImageId). Its bytes are in the
//!   project file's `assets` table once, named by [`AssetHash`]: two images of one picture share them. The document and
//!   its history hold the image and the hash, never the bytes, so opening a project reads no picture.
//! - An image is made, changed and removed by `CreateImage`, `ModifyImage` and `DeleteImage` (the whole record before
//!   and after). The bytes stay in the file when an image goes: undo and History show it again.
//! - A [`PlacedImage`] puts an image on a page, in `Document.placed_images` by
//!   [`PlacedImageId`](crate::PlacedImageId). One image may be placed any number of times.
//! - A device links to images of it in [`Device::images`](crate::Device::images).
//! - [`ImageMedia`] says what the bytes are. Another kind of kept file is another word of it.
//!
//! This module excludes reading and shrinking a picture (ecad-engine `images`), and how one is drawn.

use serde::{Deserialize, Serialize};

pub use crate::document::doc::settings::ContentHash as AssetHash;
use crate::geometry::geom::Pt;
use crate::naming::id::{ImageId, LayerId, PageId};
use crate::naming::text::Text;
use crate::objects::panel::{MAX_MM, QuarterTurn};

/// Most characters of an image's name.
pub const MAX_NAME: usize = 200;
/// Most images one device links to.
pub const MAX_DEVICE_IMAGES: usize = 50;

/// An image's name.
pub type ImageName = Text<MAX_NAME>;

crate::word_enum! {
    /// What a kept image's bytes are, as its media type.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum ImageMedia {
        #[strum(serialize = "image/png")]
        Png,
        #[strum(serialize = "image/jpeg")]
        Jpeg,
    }
}

/// What a file was before it was made smaller to keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Before {
    pub media: ImageMedia,
    /// Its width and height in pixels, upright.
    pub px: [u32; 2],
    /// Its size in bytes.
    pub bytes: u64,
}

/// A picture kept in the project (stored intent).
///
/// # Example
/// ```
/// use ecad_model::objects::image::{AssetHash, Image, ImageMedia};
///
/// let logo = Image { name: "Logo".parse().unwrap(), hash: AssetHash([7; 32]), media: ImageMedia::Png, px: [600, 200], bytes: 4_100, before: None };
/// assert!(logo.problem().is_none());
/// assert_eq!(serde_json::to_value(&logo).unwrap()["media"], "image/png");
/// ```
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Image {
    pub name: ImageName,
    /// The kept bytes, in the file's `assets` table.
    pub hash: AssetHash,
    pub media: ImageMedia,
    /// Its width and height in pixels, upright.
    pub px: [u32; 2],
    /// The size of the kept bytes.
    pub bytes: u64,
    /// What the file was, when it was not kept as it came.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<Before>,
}

impl Image {
    /// Why it is not well formed, if it is not: a name that is blank, or a size of nothing.
    pub fn problem(&self) -> Option<String> {
        if self.name.trim().is_empty() {
            return Some("its name is blank".into());
        }
        if self.px.contains(&0) || self.bytes == 0 {
            return Some("it has no pixels or no bytes".into());
        }
        None
    }
}

/// An image on a page (stored intent).
///
/// # Semantics
/// `at` is its middle on the page, in paper millimetres, so a turn leaves it where it is. `size` is its width and
/// height before the turn. It need not have the picture's own shape: then it is drawn stretched.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlacedImage {
    pub image: ImageId,
    pub page: PageId,
    pub at: Pt,
    pub size: [f64; 2],
    /// Its turn, anticlockwise.
    #[serde(default, skip_serializing_if = "is_upright")]
    pub turn: QuarterTurn,
    pub layer: LayerId,
}

fn is_upright(t: &QuarterTurn) -> bool {
    *t == QuarterTurn::R0
}

impl PlacedImage {
    /// Why it is not well formed, if it is not: a size that is not more than 0 and at most [`MAX_MM`], or a position
    /// that is not a number within ± that.
    pub fn problem(&self) -> Option<String> {
        if !self.size.iter().all(|v| v.is_finite() && *v > 0.0 && *v <= MAX_MM) {
            return Some(format!("its size is not more than 0 and at most {MAX_MM} mm"));
        }
        if ![self.at.x, self.at.y].iter().all(|v| v.is_finite() && v.abs() <= MAX_MM) {
            return Some(format!("its position is not a number within ± {MAX_MM} mm"));
        }
        None
    }

    /// The room it takes on the page: width and height as turned.
    pub fn room(&self) -> [f64; 2] {
        let [w, h] = self.size;
        if self.turn.is_sideways() { [h, w] } else { [w, h] }
    }
}
