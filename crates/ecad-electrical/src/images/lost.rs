//! The kept pictures whose bytes are lost.

use std::collections::BTreeMap;

use ecad_model::objects::image::AssetHash;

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
