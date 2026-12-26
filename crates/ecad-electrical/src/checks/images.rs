//! The Checks rows of the images whose picture cannot be read: its bytes are gone from the file, or damaged.
//!
//! The document says only which bytes an image needs, so the engine tells which are lost
//! ([`crate::views::Views::set_lost_images`]): missing ones when the project is opened, damaged ones when a picture is
//! first read.

use std::collections::BTreeMap;

use ecad_model::Document;
use ecad_model::objects::image::AssetHash;

use super::{Check, Fill, Kind, Object, Sentence};

/// What is wrong with a kept picture's bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lost {
    /// The file does not hold them.
    Missing,
    /// They are not what was kept.
    Damaged,
}

/// The lost pictures known of, by the hash of their bytes: those of images, and the part views of panels from 3D.
pub type LostImages = BTreeMap<AssetHash, Lost>;

/// One row for each image of `doc` whose picture is lost, at the first page it is on.
pub fn rows(doc: &Document, lost: &LostImages) -> Vec<Check> {
    if lost.is_empty() {
        return Vec::new();
    }
    let row = |id: &ecad_model::ImageId, image: &ecad_model::Image| {
        let said = match lost.get(&image.hash)? {
            Lost::Missing => Sentence::new("The picture of image {name} is missing from the file; use Replace in Library \u{25b8} Images"),
            Lost::Damaged => Sentence::new("The picture of image {name} is damaged; use Replace in Library \u{25b8} Images"),
        };
        let place = crate::images::placed(doc, *id).into_iter().next().and_then(|p| doc.placed_images().get(&p));
        Some(Check {
            kind: Kind::ImageLost,
            page: place.map(|p| p.page),
            at: place.map(|p| p.at),
            object: Object::None,
            said: said.with("name", Fill::from(image.name.to_string())),
            fix: None,
        })
    };
    doc.images().iter().filter_map(|(id, image)| row(id, image)).collect()
}
