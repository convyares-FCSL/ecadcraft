//! Images kept in the project: a picture read and made ready ([`shrink`]), added, replaced and cleaned up
//! ([`commands`]), and its bytes read back when it is shown.
//!
//! # Semantics
//! - The history holds an image and the hash of its bytes; the bytes are in the file's `assets` table once. Opening a
//!   project asks only whether each image's bytes are there and reads none.
//! - A picture's bytes are read by [`Project::picture`], which checks them against their hash. Bytes that are missing
//!   or damaged are told to the Checks list, and nothing else of the project stops.
//! - The recovery journal holds steps and no bytes, so a step that brings new bytes is written to the file at once.
//! - A page is drawn with the bytes of its images ([`draw`]).
//!
//! This module excludes the images' names, uses and places on pages (ecad-electrical `images`), and reading pixels and
//! drawing them (ecad-canvas `pictures` and `render`).

pub mod commands;
pub(crate) mod data;
pub mod draw;
pub(crate) mod interact;
pub mod shrink;

use std::sync::Arc;

use ecad_canvas::CommandSpec;
use ecad_electrical::checks::images::{Lost, LostImages};
use ecad_electrical::commands::request::Request;
use ecad_model::objects::image::AssetHash;

use crate::commands::input::Typed;
use crate::project::Project;

/// The commands of this module with a typed input.
pub(crate) const TYPED: &[Typed] =
    &[Typed::of::<commands::Addimage>(), Typed::of::<commands::Replaceimage>(), Typed::of::<commands::Cleanupimages>()];

/// The commands this module adds.
pub(crate) fn specs() -> Vec<CommandSpec> {
    use crate::commands::input::typed;
    vec![
        CommandSpec::new(commands::Addimage::ID, "Add Image", typed::<commands::Addimage>),
        CommandSpec::new(commands::Replaceimage::ID, "Replace Image", typed::<commands::Replaceimage>),
        CommandSpec::new(commands::Cleanupimages::ID, "Clean Up Images", typed::<commands::Cleanupimages>).noundo(),
    ]
}

impl Project {
    /// The project as its file holds it, or as the test store does.
    fn stored(&self) -> Option<&ecad_file::Project> {
        self.storage.file.project().or_else(|| self.storage.store.project())
    }

    /// Work out again which images' bytes, and which part views of panels from 3D, the file lacks. Only whether they are there is asked; a picture found
    /// damaged stays so until its bytes are put back.
    pub(crate) fn find_lost_images(&mut self) {
        let doc = self.ledger.document();
        let known = &self.derived.inputs().lost_images;
        let mut lost = LostImages::new();
        for hash in doc.images().values().map(|i| i.hash).chain(ecad_electrical::panel::from_3d::views(doc)) {
            let there = self.ledger.kept_asset(&hash).is_some() || self.stored().is_none_or(|f| f.has_asset(&hash).unwrap_or(true));
            if !there {
                lost.insert(hash, Lost::Missing);
            } else if known.get(&hash) == Some(&Lost::Damaged) {
                lost.insert(hash, Lost::Damaged);
            }
        }
        if lost != **known {
            self.set_lost_images(lost);
        }
    }

    /// The bytes of the picture `hash` (an image's, or a part view), read now and checked; what is wrong with them when they are lost, which the
    /// Checks list then says.
    ///
    /// # Errors
    /// [`Lost`]: the file has no such bytes, or other ones.
    pub(crate) fn picture(&mut self, hash: &AssetHash) -> Result<Arc<[u8]>, Lost> {
        let found = match self.read_picture(hash) {
            Ok(bytes) => return Ok(bytes),
            Err(lost) => lost,
        };
        self.say_lost(hash, found);
        Err(found)
    }

    /// Tell the Checks list what is wrong with the picture `hash`, when something is.
    fn tell_lost(&mut self, hash: &AssetHash) {
        if let Err(found) = self.read_picture(hash) {
            self.say_lost(hash, found);
        }
    }

    pub(crate) fn say_lost(&mut self, hash: &AssetHash, found: Lost) {
        let known = &self.derived.inputs().lost_images;
        if known.get(hash) != Some(&found) {
            let mut lost = LostImages::clone(known);
            lost.insert(*hash, found);
            self.set_lost_images(lost);
        }
    }

    /// [`Project::picture`] without telling the Checks list.
    pub(crate) fn read_picture(&self, hash: &AssetHash) -> Result<Arc<[u8]>, Lost> {
        match self.ledger.asset(hash) {
            Some(a) if ecad_file::schema::asset_hash(&a.bytes) == hash.0 => Ok(a.bytes),
            Some(_) => Err(Lost::Damaged),
            // A row that does not read is damaged; one that is not there is missing.
            None if self.stored().is_some_and(|f| f.has_asset(hash).unwrap_or(false)) => Err(Lost::Damaged),
            None => Err(Lost::Missing),
        }
    }
}
