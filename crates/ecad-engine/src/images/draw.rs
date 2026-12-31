//! The images on a page as they are drawn, and the bytes read for it: theirs, and those of its panel's pictures from 3D
//! ([`crate::panel::views`]).
//!
//! # Semantics
//! - A page's images are projected with their files' bytes ([`ecad_canvas::doc::Picture`]); the canvas reads the pixels.
//! - Projecting reads no bytes itself. [`Project::images_for`] reads those of the pages about to be drawn, and the
//!   drawing holds them ([`ecad_canvas::doc::Drawing::picture_files`]). Each is read once while any drawing of its
//!   project shows it, and leaves memory with the last.
//! - An image without bytes is lost, and drawn as a frame with its name. So is one no one read before.

use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::FRAC_PI_2;
use std::sync::{Arc, Mutex, Weak};

use ecad_canvas::doc::{Common, Entity, EntityKind, Handle, Picture, PictureFiles, Source};
use ecad_canvas::geom::Vec2;
use ecad_electrical::CmdError;
use ecad_model::objects::image::{AssetHash, Image, PlacedImage};
use ecad_model::objects::panel::QuarterTurn;
use ecad_model::{Document, PageId, Pt};

use crate::project::Project;

/// The images and views of one project that some drawing of it holds, so that each is read once. One project's own: another may
/// have the same image, sound here and lost there.
#[derive(Default)]
pub struct Held(Mutex<BTreeMap<AssetHash, Weak<[u8]>>>);

impl Held {
    fn get(&self, hash: &AssetHash) -> Option<Arc<[u8]>> {
        self.0.lock().ok()?.get(hash)?.upgrade()
    }

    fn keep(&self, hash: AssetHash, bytes: &Arc<[u8]>) {
        if let Ok(mut all) = self.0.lock() {
            all.retain(|_, b| b.strong_count() > 0);
            all.insert(hash, Arc::downgrade(bytes));
        }
    }
}

/// The images on `pages` of `doc`, the logos in their frames and the views of its panels with them, each once.
fn shown(doc: &Document, pages: &[PageId]) -> BTreeSet<AssetHash> {
    let on = doc.placed_images().values().filter(|p| pages.contains(&p.page));
    let logos = ecad_electrical::images::logos_on(doc, pages);
    let images = on.map(|p| p.image).chain(logos).filter_map(|id| doc.images().get(&id)).map(|i| i.hash);
    images.chain(pages.iter().flat_map(|p| crate::panel::views::shown(doc, *p))).collect()
}

impl Project {
    /// The files of the images and views on `pages` of `doc`, a state of this project, for drawing them.
    pub fn images_for(&self, doc: &Document, pages: &[PageId]) -> PictureFiles {
        shown(doc, pages).into_iter().filter_map(|hash| Some((hash.0, self.image_bytes(&hash)?))).collect()
    }

    /// The files of `images`, those that are not lost.
    pub(crate) fn pictures_of<'a>(&self, images: impl Iterator<Item = &'a Image>) -> PictureFiles {
        images.filter_map(|i| Some((i.hash.0, self.image_bytes(&i.hash)?))).collect()
    }

    /// Image `hash` for showing it; `None` when it is lost.
    pub(crate) fn image_bytes(&self, hash: &AssetHash) -> Option<Arc<[u8]>> {
        let held = &self.storage.images;
        held.get(hash).or_else(|| self.read_picture(hash).ok().inspect(|bytes| held.keep(*hash, bytes)))
    }

    /// [`Project::images_for`] one page of the project as it is, telling the checks which are lost.
    pub(crate) fn images_on(&mut self, page: PageId) -> PictureFiles {
        let shown = shown(self.ledger.document(), &[page]);
        let mut out = PictureFiles::new();
        for hash in shown {
            match self.image_bytes(&hash) {
                Some(bytes) => {
                    out.insert(hash.0, bytes);
                }
                None => self.tell_lost(&hash),
            }
        }
        out
    }
}

/// `image` as a canvas picture in the middle `at`, with its file `bytes`.
pub(crate) fn picture(image: &Image, bytes: Option<Arc<[u8]>>, at: Pt, size: [f64; 2], turn: QuarterTurn) -> Picture {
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
        source: Source { key: image.hash.0, px: image.px, bytes },
    }
}

/// `placed` as it is drawn, with its file from `files`; `None` when its image or layer is not in the project.
pub(crate) fn entity(doc: &Document, placed: &PlacedImage, h: Handle, files: &PictureFiles) -> Option<Entity> {
    let image = doc.images().get(&placed.image)?;
    let common = Common { layer: doc.layers().get(&placed.layer)?.name.to_string(), ..Common::default() };
    Some(Entity {
        handle: h,
        common,
        kind: EntityKind::Picture(picture(image, files.get(&image.hash.0).cloned(), placed.at, placed.size, placed.turn)),
    })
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
    let layer = layer.ok_or_else(|| CmdError::not_found("layer", format!("No layer is called {}.", e.common.layer)))?;
    let after = PlacedImage { at: Pt::new(p.center.x, p.center.y), size: [p.size.x, p.size.y], turn, layer, ..placed.clone() };
    match after.problem() {
        Some(why) => Err(CmdError::refused(format!("The image cannot be placed: {why}."))),
        None => Ok(after),
    }
}
