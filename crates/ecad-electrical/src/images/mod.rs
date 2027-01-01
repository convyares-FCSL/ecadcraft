//! Images kept in the project: their names, where each is used, and the ops that remove one.
//!
//! This module excludes reading a picture and its bytes (ecad-engine `images`).

pub mod commands;
pub(crate) mod lost;

use std::collections::BTreeSet;

use ecad_model::document::sheet::{self, FRAME_CATALOGUE};
use ecad_model::objects::image::{ImageName, MAX_NAME};
use ecad_model::objects::panel::QuarterTurn;
use ecad_model::objects::styles::{FrameStyle, StyleBody, StyleLayer};
use ecad_model::objects::title_block::BlockItem;
use ecad_model::{Device, DeviceId, Document, Image, ImageId, Op, PageId, PlacedImage, PlacedImageId, ProjectSettings, StyleRecord, StyleRef};

use crate::error::CmdError;

/// Dots per inch an image is placed at when no size is given.
const PLACED_DPI: f64 = 150.0;
/// The most of a sheet's width and height an image takes when no size is given.
const MOST_OF_SHEET: f64 = 0.5;

/// The width and height, in mm before the turn, `image` is placed at on `page` when none is given: 150 dots per inch,
/// or smaller to take at most half the sheet each way.
pub fn placed_size(doc: &Document, page: PageId, image: &Image, turn: QuarterTurn) -> [f64; 2] {
    let spec = sheet::sheet_of(doc, page);
    let [w, h] = image.px.map(|v| f64::from(v) * 25.4 / PLACED_DPI);
    let (across, up) = if turn.is_sideways() { (h, w) } else { (w, h) };
    let fits = (f64::from(spec.width) * MOST_OF_SHEET / across).min(f64::from(spec.height) * MOST_OF_SHEET / up).min(1.0);
    [w * fits, h * fits]
}

/// The images on `page`, in the order they were placed.
pub fn on_page(doc: &Document, page: PageId) -> impl Iterator<Item = (PlacedImageId, &PlacedImage)> {
    doc.placed_images().iter().filter(move |(_, p)| p.page == page).map(|(id, p)| (*id, p))
}

/// Every image, by its name.
pub fn by_name(doc: &Document) -> Vec<ImageId> {
    let mut all: Vec<(String, ImageId)> = doc.images().iter().map(|(id, i)| (i.name.to_lowercase(), *id)).collect();
    all.sort();
    all.into_iter().map(|(_, id)| id).collect()
}

/// Where image `id` is placed, in page order.
pub fn placed(doc: &Document, id: ImageId) -> Vec<PlacedImageId> {
    let order = doc.page_order();
    let mut out: Vec<(usize, PlacedImageId)> = doc
        .placed_images()
        .iter()
        .filter(|(_, p)| p.image == id)
        .map(|(k, p)| (order.iter().position(|x| *x == p.page).unwrap_or(usize::MAX), *k))
        .collect();
    out.sort_unstable();
    out.into_iter().map(|(_, k)| k).collect()
}

/// The devices that link to image `id`.
pub fn devices_with(doc: &Document, id: ImageId) -> Vec<DeviceId> {
    doc.devices().iter().filter(|(_, d)| d.images.contains(&id)).map(|(k, _)| *k).collect()
}

/// The frames whose title block has image `id` as a logo, with the record each is in.
fn frames_with(doc: &Document, id: ImageId) -> Vec<(StyleLayer, &StyleRef, &StyleRecord)> {
    let own = [StyleLayer::Project, StyleLayer::Standard]
        .into_iter()
        .flat_map(|l| ecad_model::registry::styles::records(doc, l, FRAME_CATALOGUE).map(move |(k, r)| (l, k, r)));
    own.filter(|(_, _, r)| r.title_block().is_some_and(|b| b.logos().any(|i| i == id))).collect()
}

/// The frames whose title block has image `id` as a logo, each with its name.
pub fn title_blocks_with(doc: &Document, id: ImageId) -> Vec<(StyleRef, String)> {
    let named = |id: &StyleRef, r: &StyleRecord| r.name.as_ref().map_or_else(|| id.text(), ToString::to_string);
    frames_with(doc, id).into_iter().map(|(_, f, r)| (f.clone(), named(f, r))).collect()
}

/// The images shown as logos on `pages`: the project's, and those the pages' title blocks name.
pub fn logos_on(doc: &Document, pages: &[PageId]) -> BTreeSet<ImageId> {
    let blocks: BTreeSet<StyleRef> = pages.iter().map(|p| sheet::title_block_style(doc, *p)).collect();
    doc.settings().logo.into_iter().chain(blocks.iter().flat_map(|b| sheet::frame_logos(doc, b))).collect()
}

/// The width and height `image` is drawn at to fit a box `w` wide and `h` high, its shape kept.
pub fn fitted(image: &Image, w: f64, h: f64) -> [f64; 2] {
    let [pw, ph] = image.px.map(f64::from);
    let k = (w / pw).min(h / ph);
    [pw * k, ph * k]
}

/// Where image `id` is used, in words: each page once (`page 3`), each device by its tag, then where it is a
/// logo.
pub fn used_words(doc: &Document, id: ImageId) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for p in placed(doc, id).iter().filter_map(|p| doc.placed_images().get(p)) {
        let words = format!("page {}", ecad_model::document::book::page_number(doc, p.page));
        if !out.contains(&words) {
            out.push(words);
        }
    }
    out.extend(devices_with(doc, id).into_iter().map(|d| crate::devices::tags::tag_words(doc, d)));
    if doc.settings().logo == Some(id) {
        out.push("the project's logo".into());
    }
    out.extend(title_blocks_with(doc, id).into_iter().map(|(_, n)| format!("title block {n}")));
    out
}

/// The ops that remove image `id`: from every page, device and title block it is on, then itself.
pub fn removal(doc: &Document, id: ImageId) -> Vec<Op> {
    let Some(image) = doc.images().get(&id) else { return Vec::new() };
    let mut ops: Vec<Op> = placed(doc, id)
        .into_iter()
        .filter_map(|p| Some(Op::DeletePlacedImage { id: p, placed: Box::new(doc.placed_images().get(&p)?.clone()) }))
        .collect();
    for d in devices_with(doc, id) {
        if let Some(before) = doc.devices().get(&d) {
            let after = Device { images: before.images.iter().copied().filter(|i| *i != id).collect(), ..before.clone() };
            ops.push(Op::ModifyDevice { id: d, before: before.clone(), after });
        }
    }
    if doc.settings().logo == Some(id) {
        let before = doc.settings().clone();
        ops.push(Op::SetProjectSettings { after: ProjectSettings { logo: None, ..before.clone() }, before });
    }
    for (layer, frame, before) in frames_with(doc, id) {
        let mut after = before.clone();
        if let StyleBody::Frame(FrameStyle { title_block: Some(b), .. }) = &mut after.body {
            for item in &mut b.items {
                if let BlockItem::Logo { image, .. } = item
                    && *image == Some(id)
                {
                    *image = None;
                }
            }
        }
        ops.push(Op::SetStyle { layer, catalogue: FRAME_CATALOGUE, id: frame.clone(), before: Some(before.clone()), after: Some(after) });
    }
    ops.push(Op::DeleteImage { id, image: Box::new(image.clone()) });
    ops
}

/// `text` as an image's name: on one line and not too long.
///
/// # Errors
/// A blank name, a hidden character, or one longer than [`MAX_NAME`] characters.
pub fn name_of(text: &str) -> Result<ImageName, CmdError> {
    let text = text.trim();
    if text.is_empty() {
        return Err(CmdError::input("Give the image a name."));
    }
    text.parse().map_err(|_| CmdError::input(format!("The name is longer than {MAX_NAME} characters or holds a hidden character.")))
}

/// Whether another image than `but` has the name `name`, in any case.
pub fn name_taken(doc: &Document, name: &str, but: Option<ImageId>) -> bool {
    doc.images().iter().any(|(k, i)| Some(*k) != but && i.name.to_lowercase() == name.to_lowercase())
}

/// `name`, or with the first free number after it (`Logo 2`) when an image has it.
///
/// # Errors
/// As [`name_of`].
pub fn free_name(doc: &Document, name: &str) -> Result<ImageName, CmdError> {
    let name = name_of(name)?;
    if !name_taken(doc, &name, None) {
        return Ok(name);
    }
    let stem: String = name.chars().take(MAX_NAME - 8).collect();
    let free = (2..=doc.images().len() + 2).map(|n| format!("{stem} {n}")).find(|n| !name_taken(doc, n, None));
    name_of(&free.unwrap_or(stem))
}

/// The image called `name`, in any case.
///
/// # Errors
/// No image is called that.
pub fn image_named(doc: &Document, name: &str) -> Result<ImageId, CmdError> {
    let name = name.trim().to_lowercase();
    let found = doc.images().iter().find(|(_, i)| i.name.to_lowercase() == name).map(|(k, _)| *k);
    found.ok_or_else(|| CmdError::not_found("image", format!("No image is called {name:?}; `images` lists them.")))
}

/// `placed` with its height for a picture of `to` pixels where it had one of `from`: its width and a stretch it had stay.
pub fn reshaped(placed: &PlacedImage, from: [u32; 2], to: [u32; 2]) -> PlacedImage {
    let shape = |px: [u32; 2]| f64::from(px[1]) / f64::from(px[0]);
    let [w, h] = placed.size;
    PlacedImage { size: [w, h * shape(to) / shape(from)], ..placed.clone() }
}
