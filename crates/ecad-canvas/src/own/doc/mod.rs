// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.

//! A page's drawing: its shapes in draw order, and the layers, line types, text styles, blocks and groups they use.
//!
//! # Semantics
//! - One space: a page has no layouts. Every shape has a [`Handle`], unique in the drawing.
//! - A copy is cheap (an undo step keeps one): shapes and blocks are shared until they are changed.
//! - Layers, line types, text styles and blocks are looked up by name without case; the first of a name counts.
//! - A shape may name a layer, line type, style or block the drawing does not have. It is still drawn and measured
//!   (a missing block as nothing).

use std::sync::Arc as Shared;

mod bounds;
pub mod color;
mod entity;
mod fill;
mod header;
pub mod library;
mod picture;
mod store;
mod tables;
mod wipeout;

pub use bounds::{BlockBoundsCache, MAX_BLOCK_DEPTH, entity_bounds, entity_bounds_cached, extent_bounds, extent_bounds_cached};
pub use entity::{
    Arc, Circle, Common, Entity, EntityKind, HAlign, Handle, Insert, LINE_STEP, Line, Lineweight, LwPolyline, Paragraph, Point, Prim, Solid, Text,
    Transparency, VAlign,
};
pub use fill::{DOT, Fill, FillPattern, MIN_SPACING, fill_dots, fill_lines};
pub use header::{HVal, Header};
pub use picture::{Picture, PictureFiles, Source};
pub use store::EntityStore;
pub use tables::{Block, Group, Layer, Linetype, NamedList, NamedMap, TextStyle};
pub use wipeout::{Corner, Outline, Wipeout};

use super::geom::Bounds2;

/// Why a drawing could not be changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum DocError {
    /// No shape has this handle.
    #[error("no such shape {0:?}")]
    NoEntity(Handle),
}

/// One page's drawing.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawing {
    /// The drawing's settings by name.
    pub header: Header,
    /// The layers, in table order.
    pub layers: NamedList<Layer>,
    /// The line types, in table order.
    pub linetypes: NamedList<Linetype>,
    /// The text styles, in table order.
    pub text_styles: NamedList<TextStyle>,
    /// The blocks by name.
    pub blocks: NamedMap<Shared<Block>>,
    /// The files of the pictures among its shapes, a picture without one being lost, and any others its owner draws it from.
    pub picture_files: PictureFiles,
    /// The shapes, in draw order.
    pub model: EntityStore,
    /// The named groups.
    pub groups: Vec<Group>,
    /// The next free handle.
    pub handseed: u64,
}

impl Default for Drawing {
    fn default() -> Self {
        Drawing::new_metric()
    }
}

impl Drawing {
    /// An empty drawing in millimetres, with layer 0, the solid line type and the default text style.
    pub fn new_metric() -> Self {
        let named = |name: &str| Linetype { name: name.into(), description: String::new(), pattern: Vec::new() };
        Drawing {
            header: Header::metric(),
            layers: vec![Layer::default(), Layer { name: "Defpoints".into(), plot: false, ..Layer::default() }].into(),
            linetypes: vec![named("ByBlock"), named("ByLayer"), Linetype::continuous()].into(),
            text_styles: vec![TextStyle::default()].into(),
            blocks: NamedMap::default(),
            picture_files: PictureFiles::new(),
            model: EntityStore::new(),
            groups: Vec::new(),
            handseed: 0x100,
        }
    }

    /// A handle nothing in the drawing has, now taken.
    pub fn new_handle(&mut self) -> Handle {
        let h = self.next_handle();
        self.handseed = self.handseed.max(h.0.saturating_add(1));
        h
    }

    /// The handle [`Drawing::new_handle`] gives next. Once the numbers run out (a damaged file may name the last one)
    /// it is the lowest that nothing holds.
    pub fn next_handle(&self) -> Handle {
        if (1..u64::MAX).contains(&self.handseed) {
            return Handle(self.handseed);
        }
        Handle((1..u64::MAX).find(|h| !self.handle_in_use(Handle(*h))).unwrap_or(u64::MAX))
    }

    fn handle_in_use(&self, h: Handle) -> bool {
        self.model.contains(h) || self.blocks.values().any(|b| b.entities.contains(h))
    }

    /// Keeps the handles given out from now on clear of `h`.
    pub fn bump_handseed(&mut self, h: Handle) {
        self.handseed = self.handseed.max(h.0.saturating_add(1));
    }

    /// The layer named `name`.
    pub fn layer(&self, name: &str) -> Option<&Layer> {
        self.layers.by_name(name)
    }

    /// The layer named `name`, to change.
    pub fn layer_mut(&mut self, name: &str) -> Option<&mut Layer> {
        self.layers.by_name_mut(name)
    }

    /// The line type named `name`.
    pub fn linetype(&self, name: &str) -> Option<&Linetype> {
        self.linetypes.by_name(name)
    }

    /// The text style named `name`.
    pub fn current_text_style(&self) -> String {
        self.header.str("TEXTSTYLE", &entity::standard())
    }
    pub fn text_style(&self, name: &str) -> Option<&TextStyle> {
        self.text_styles.by_name(name)
    }

    /// The block named `name`.
    pub fn block(&self, name: &str) -> Option<&Shared<Block>> {
        self.blocks.by_name(name)
    }

    /// Adds layer `name` when it is missing; whether it was.
    pub fn ensure_layer(&mut self, name: &str) -> bool {
        let missing = self.layer(name).is_none();
        if missing {
            self.layers.push(Layer::new(name));
        }
        missing
    }

    /// The shape with handle `h`.
    pub fn entity(&self, h: Handle) -> Option<&Shared<Entity>> {
        self.model.get(h)
    }

    /// Changes the shape with handle `h`.
    ///
    /// # Errors
    /// [`DocError::NoEntity`] when there is none.
    pub fn modify_entity<F: FnOnce(&mut Entity)>(&mut self, h: Handle, f: F) -> Result<(), DocError> {
        if self.model.modify(h, f) { Ok(()) } else { Err(DocError::NoEntity(h)) }
    }

    /// Takes the shape with handle `h` out.
    pub fn remove_entity(&mut self, h: Handle) -> Option<Shared<Entity>> {
        self.model.remove(h)
    }

    /// Adds a shape on top of the draw order, and its layer when that is missing; its handle.
    pub fn add(&mut self, common: Common, kind: EntityKind) -> Handle {
        let handle = self.new_handle();
        self.ensure_layer(&common.layer);
        self.model.push(Entity { handle, common, kind });
        handle
    }

    /// Whether a shape shows: itself, and its layer.
    pub fn is_visible(&self, e: &Entity) -> bool {
        e.common.visible && self.layer(&e.common.layer).is_none_or(Layer::visible)
    }

    /// Whether a shape counts in the drawing's extents: on a layer that is off too, on a frozen one not.
    pub fn in_extents(&self, e: &Entity) -> bool {
        e.common.visible && self.layer(&e.common.layer).is_none_or(|l| !l.frozen)
    }

    /// The box round every shape that counts ([`Drawing::in_extents`]).
    pub fn extents(&self) -> Bounds2 {
        let mut cache = BlockBoundsCache::default();
        let counted = self.model.iter().filter(|e| self.in_extents(e));
        counted.fold(Bounds2::EMPTY, |b, e| b.union(&extent_bounds_cached(self, e, &mut cache)))
    }
}

#[cfg(test)]
mod tests;
