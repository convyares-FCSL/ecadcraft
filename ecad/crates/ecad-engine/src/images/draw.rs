//! The images on a page as they are drawn, and their bytes read for it.
//!
//! # Semantics
//! - A page's images are projected with their files' bytes ([`ecad_canvas::doc::Picture`]); the canvas reads the pixels.
//! - Projecting reads no bytes itself. [`Project::images_for`] reads those of the pages about to be drawn; a drawing
//!   then holds them, and [`Bytes`] until there is one. An image is read once while any drawing shows it, and leaves
//!   memory with the last.
//! - An image without bytes is lost, and drawn as a frame with its name. So is one no one read before.

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::FRAC_PI_2;
use std::sync::{Arc, LazyLock, Mutex, Weak};

use ecad_canvas::doc::{Common, Entity, EntityKind, Handle, Picture, Source};
use ecad_canvas::geom::Vec2;
use ecad_electrical::CmdError;
use ecad_model::objects::image::{AssetHash, Image, PlacedImage};
use ecad_model::objects::panel::QuarterTurn;
use ecad_model::{Document, PageId, Pt};

use crate::project::Project;

/// The bytes some drawing or [`Bytes`] holds. A hash names the same bytes in every project.
static HELD: LazyLock<Mutex<BTreeMap<AssetHash, Weak<[u8]>>>> = LazyLock::new(Mutex::default);

fn held(hash: &AssetHash) -> Option<Arc<[u8]>> {
    HELD.lock().ok()?.get(hash)?.upgrade()
}

/// The bytes of images about to be drawn: hold it until the drawing is made.
#[derive(Default)]
#[must_use]
pub struct Bytes(Vec<Arc<[u8]>>);

impl Bytes {
    fn add(&mut self, hash: AssetHash, bytes: Arc<[u8]>) {
        if let Ok(mut all) = HELD.lock() {
            all.retain(|_, b| b.strong_count() > 0);
            all.insert(hash, Arc::downgrade(&bytes));
        }
        self.0.push(bytes);
    }

    /// How many images it holds.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// The images on `pages` of `doc`, each once.
fn shown(doc: &Document, pages: &[PageId]) -> BTreeSet<AssetHash> {
    let on = doc.placed_images().values().filter(|p| pages.contains(&p.page));
    on.filter_map(|p| doc.images().get(&p.image)).map(|i| i.hash).collect()
}

impl Project {
    /// Read the images on `pages` of `doc`, a state of this project, for drawing them.
    pub fn images_for(&self, doc: &Document, pages: &[PageId]) -> Bytes {
        let mut out = Bytes::default();
        for hash in shown(doc, pages) {
            if let Some(bytes) = held(&hash).or_else(|| self.read_picture(&hash).ok()) {
                out.add(hash, bytes);
            }
        }
        out
    }

    /// Read image `hash` to show it under the pointer.
    pub(crate) fn image_bytes(&self, hash: AssetHash) -> Bytes {
        let mut out = Bytes::default();
        if let Some(bytes) = held(&hash).or_else(|| self.read_picture(&hash).ok()) {
            out.add(hash, bytes);
        }
        out
    }

    /// The same for one page of the project as it is, telling the checks which are lost.
    pub(crate) fn images_on(&mut self, page: PageId) -> Bytes {
        let mut out = Bytes::default();
        for hash in shown(self.ledger.document(), &[page]) {
            if let Some(bytes) = held(&hash).or_else(|| self.picture(&hash).ok()) {
                out.add(hash, bytes);
            }
        }
        out
    }
}

/// `image` as a canvas picture in the middle `at`.
pub(crate) fn picture(image: &Image, at: Pt, size: [f64; 2], turn: QuarterTurn) -> Picture {
    Picture {
        center: Vec2::new(at.x, at.y),
        size: Vec2::new(size[0], size[1]),
        rotation: FRAC_PI_2
            * match turn {
                QuarterTurn::R0 => 0.0,
                QuarterTurn::R90 => 1.0,
                QuarterTurn::R180 => 2.0,
                QuarterTurn::R270 => 3.0,
            },
        name: image.name.to_string(),
        source: Source { key: image.hash.0, px: image.px, bytes: held(&image.hash) },
    }
}

/// `placed` as it is drawn; `None` when its image or layer is not in the project.
pub(crate) fn entity(doc: &Document, placed: &PlacedImage, h: Handle) -> Option<Entity> {
    let image = doc.images().get(&placed.image)?;
    let common = Common { layer: doc.layers().get(&placed.layer)?.name.to_string(), ..Common::default() };
    Some(Entity { handle: h, common, kind: EntityKind::Picture(picture(image, placed.at, placed.size, placed.turn)) })
}

/// Said when an image would be turned another way.
const QUARTERS: &str = "An image turns by quarter turns only.";
/// Said when an image would get a colour or a line type.
const NO_LOOK: &str = "An image has no colour, line type or thickness.";

/// `placed` as `e` shows it after an edit on the page.
///
/// # Errors
/// What an image cannot be: turned otherwise than by quarter turns, on a layer the project lacks, or of no size.
pub(crate) fn edited(doc: &Document, placed: &PlacedImage, e: &Entity) -> Result<PlacedImage, CmdError> {
    let EntityKind::Picture(p) = &e.kind else { return Err(CmdError::refused("An image stays an image.")) };
    if e.common != (Common { layer: e.common.layer.clone(), ..Common::default() }) {
        return Err(CmdError::refused(NO_LOOK));
    }
    let quarters = p.rotation / FRAC_PI_2;
    if (quarters - quarters.round()).abs() > 1e-6 {
        return Err(CmdError::refused(QUARTERS));
    }
    let turn = match quarters.round().rem_euclid(4.0) as u8 {
        0 => QuarterTurn::R0,
        1 => QuarterTurn::R90,
        2 => QuarterTurn::R180,
        _ => QuarterTurn::R270,
    };
    let layer = doc.layers().iter().find(|(_, l)| l.name.eq_ignore_ascii_case(&e.common.layer)).map(|(id, _)| *id);
    let layer = layer.ok_or_else(|| CmdError::refused(format!("No layer is called {}.", e.common.layer)))?;
    let after = PlacedImage { at: Pt::new(p.center.x, p.center.y), size: [p.size.x, p.size.y], turn, layer, ..placed.clone() };
    match after.problem() {
        Some(why) => Err(CmdError::refused(format!("The image cannot be placed: {why}."))),
        None => Ok(after),
    }
}
