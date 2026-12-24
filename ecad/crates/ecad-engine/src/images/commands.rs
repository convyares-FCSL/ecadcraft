//! The images' session commands: `addimage`, `replaceimage` and `cleanupimages`.
//!
//! # Semantics
//! - A person names a file (`path`); an agent passes the file's bytes in base64 (`data`).
//! - The picture is made ready first ([`super::shrink`]), so a file that is refused changes nothing.
//! - The step and the bytes go into the project's file at once, when it has one.

use std::path::Path;

use ecad_canvas::Session;
use ecad_electrical::CmdError;
use ecad_electrical::commands::request::{Reply, Request};
use ecad_electrical::images::commands::PictureSize;
use ecad_model::objects::image::AssetHash;
use ecad_model::objects::underlay::Asset;
use ecad_model::{Image, ImageId, Op, Word};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::shrink::{Keep, MAX_FILE, Ready, ready};
use crate::access::Pages;
use crate::commands::in_any_page;
use crate::commands::input::Command;
use crate::project::Project;

/// The file's bytes, from the path or the data given.
fn given(p: &Project, path: Option<&str>, data: Option<&str>) -> Result<Vec<u8>, CmdError> {
    let too_large = || CmdError::refused(format!("The picture is larger than {} MB.", MAX_FILE / (1024 * 1024)));
    match (path, data) {
        (Some(path), None) => {
            let at = crate::underlay::commands::resolve(p, path);
            if ecad_store::disk::len(&at).unwrap_or(0) > MAX_FILE as u64 {
                return Err(too_large());
            }
            ecad_store::disk::read_all(&at, MAX_FILE as u64).map_err(|e| CmdError::refused(format!("Cannot read {}: {e}.", path.trim())))
        }
        (None, Some(data)) => {
            if data.len() > MAX_FILE / 3 * 4 + MAX_FILE / 16 {
                return Err(too_large());
            }
            super::data::bytes_of(data).ok_or_else(|| CmdError::input("`data` is not base64."))
        }
        (Some(_), Some(_)) => Err(CmdError::input("Give `path` or `data`, not both.")),
        (None, None) => Err(CmdError::input("Give the picture: `path` (a PNG or JPEG file) or `data` (its bytes in base64).")),
    }
}

fn keep(original: Option<bool>) -> Keep {
    if original == Some(true) { Keep::Original } else { Keep::Smaller }
}

/// `480 kB`, `1.2 MB`: a file size in words.
pub fn size_words(bytes: u64) -> String {
    let kb = bytes as f64 / 1000.0;
    if kb >= 1000.0 { format!("{:.1} MB", kb / 1000.0) } else { format!("{} kB", kb.ceil()) }
}

/// Put the bytes of `r` with the session's assets.
fn hold(p: &mut Project, r: Ready) -> (AssetHash, Asset) {
    let hash = AssetHash(ecad_file::schema::asset_hash(&r.bytes));
    let asset = Asset { media: r.media.word().to_string(), bytes: r.bytes.into() };
    p.ledger.keep_asset(hash, asset.clone());
    (hash, asset)
}

/// Write the step just made and its bytes now: the recovery journal holds steps and no bytes. A write that fails is
/// said and tried again as any other.
fn write_now(p: &mut Project, pg: &mut Pages<'_>) {
    let _ = p.write_rest(pg);
}

// ---------------------------------------------------------------------------------------------
// addimage

/// Adds a PNG or JPEG picture to the project (`{path | data, name?, keep_original?}`). It is kept once, however often
/// it is placed or added.
///
/// Unless `keep_original` is true it is made smaller: its longest side at most 2000 pixels, photos as JPEG, line art
/// and anything see-through as PNG, turned the right way up, and never more bytes than the file. The camera's data
/// (place, time, device) is left out; `keep_original` keeps it. Refused: a file that is no PNG or JPEG, is damaged, is
/// over 64 MB or has over 100 million pixels.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub struct AddimageParams {
    /// The picture's file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// The file's bytes in base64.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
    /// Its name in the project (default: the file's name). A name that is taken gets a number after it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Keep the file as it is, its camera data with it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_original: Option<bool>,
}

/// The image as kept.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct AddimageReply {
    pub image: ImageId,
    pub name: String,
    #[serde(flatten)]
    pub kept: PictureSize,
    /// What the file was, when it is not what is kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<PictureSize>,
    pub message: String,
}
impl Reply for AddimageReply {}

/// `addimage`: a picture into the project.
pub enum Addimage {}
impl Request for Addimage {
    const ID: &'static str = "addimage";
    type Params = AddimageParams;
    type Reply = AddimageReply;
}

impl Command for Addimage {
    fn run(params: AddimageParams, s: &mut Session) -> Result<AddimageReply, CmdError> {
        in_any_page(s, |p, pg| {
            let bytes = given(p, params.path.as_deref(), params.data.as_deref())?;
            let r = ready(&bytes, keep(params.keep_original))?;
            let file = params.path.as_deref().and_then(|f| Path::new(f.trim()).file_stem()).map(|f| f.to_string_lossy().into_owned());
            let asked = params.name.clone().or(file).unwrap_or_else(|| "Image".into());
            let name = ecad_electrical::images::free_name(p.ledger.document(), &asked)?;
            let (media, px, bytes, before) = (r.media, r.px, r.bytes.len() as u64, r.before);
            let (hash, asset) = hold(p, r);
            let twin = p.ledger.document().images().values().find(|i| i.hash == hash).map(|i| i.name.to_string());
            let id: ImageId = p.ids.fresh();
            let image = Image { name: name.clone(), hash, media, px, bytes, before };
            if let Some(why) = image.problem() {
                return Err(CmdError::refused(format!("The image cannot be added: {why}.")));
            }
            p.apply_edit(pg, Addimage::ID, &format!("Add image {name}"), vec![Op::CreateImage { id, image: Box::new(image) }])?;
            mend(p, pg, hash, &asset);
            write_now(p, pg);
            let mut message = format!("Added image {name}: {} \u{d7} {} pixels, {}", px[0], px[1], size_words(bytes));
            if let Some(b) = before.filter(|b| b.bytes > bytes) {
                message.push_str(&format!(" (the file was {})", size_words(b.bytes)));
            }
            if let Some(twin) = twin {
                message.push_str(&format!("; it is the same picture as {twin} and is kept once"));
            }
            message.push('.');
            pg.echo(message.clone());
            Ok(AddimageReply {
                image: id,
                name: name.to_string(),
                kept: PictureSize::new(media, px, bytes),
                before: before.map(PictureSize::from),
                message,
            })
        })
    }
}

/// Put `asset` back in the file when the copy there is lost.
fn mend(p: &mut Project, pg: &mut Pages<'_>, hash: AssetHash, asset: &Asset) {
    if !p.derived.inputs().lost_images.contains_key(&hash) {
        return;
    }
    let mended = p.file_mut(pg).is_none_or(|f| f.mend_asset(asset).is_ok());
    if mended {
        let mut lost = ecad_electrical::checks::images::LostImages::clone(&p.derived.inputs().lost_images);
        lost.remove(&hash);
        p.set_lost_images(lost);
        // The pages that drew a frame in its place show it again.
        p.refresh_pages(pg, None);
    }
}

// ---------------------------------------------------------------------------------------------
// replaceimage

/// Gives an image another picture (`{image, path | data, keep_original?}`): it changes on every page and device that
/// uses it, and its name stays. On a page it keeps its width; its height follows the new picture's shape. The picture
/// is made ready as `addimage` does.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReplaceimageParams {
    /// The image, by its id or name.
    pub image: ImageId,
    /// The new picture's file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// The file's bytes in base64.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
    /// Keep the file as it is, its camera data with it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_original: Option<bool>,
}

/// The image with its new picture.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct ReplaceimageReply {
    pub image: ImageId,
    pub name: String,
    #[serde(flatten)]
    pub kept: PictureSize,
    /// What the file was, when it is not what is kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<PictureSize>,
    /// False when it is the picture it had; a lost copy is then put back.
    pub changed: bool,
    pub message: String,
}
impl Reply for ReplaceimageReply {}

/// `replaceimage`: another picture for an image.
pub enum Replaceimage {}
impl Request for Replaceimage {
    const ID: &'static str = "replaceimage";
    type Params = ReplaceimageParams;
    type Reply = ReplaceimageReply;
}

impl Command for Replaceimage {
    fn run(params: ReplaceimageParams, s: &mut Session) -> Result<ReplaceimageReply, CmdError> {
        in_any_page(s, |p, pg| {
            let missing = || CmdError::refused("That image is not in the project; `images` lists them.");
            let old = p.ledger.document().images().get(&params.image).ok_or_else(missing)?.clone();
            let bytes = given(p, params.path.as_deref(), params.data.as_deref())?;
            let r = ready(&bytes, keep(params.keep_original))?;
            let (media, px, bytes, before) = (r.media, r.px, r.bytes.len() as u64, r.before);
            let (hash, asset) = hold(p, r);
            let changed = hash != old.hash;
            let name = old.name.to_string();
            let mut message = format!("Image {name} already has this picture.");
            if changed {
                let doc = p.ledger.document();
                let new = Image { hash, media, px, bytes, before, ..old.clone() };
                let mut ops = vec![Op::ModifyImage { id: params.image, before: Box::new(old.clone()), after: Box::new(new) }];
                for (id, x) in doc.placed_images().iter().filter(|(_, x)| x.image == params.image) {
                    let after = ecad_electrical::images::reshaped(x, old.px, px);
                    if after != *x && after.problem().is_none() {
                        ops.push(Op::ModifyPlacedImage { id: *id, before: Box::new(x.clone()), after: Box::new(after) });
                    }
                }
                p.apply_edit(pg, Replaceimage::ID, &format!("Replace the picture of image {name}"), ops)?;
                message = format!("Image {name} has the new picture: {} \u{d7} {} pixels, {}.", px[0], px[1], size_words(bytes));
            }
            mend(p, pg, hash, &asset);
            write_now(p, pg);
            pg.echo(message.clone());
            Ok(ReplaceimageReply {
                image: params.image,
                name,
                kept: PictureSize::new(media, px, bytes),
                before: before.map(PictureSize::from),
                changed,
                message,
            })
        })
    }
}

// ---------------------------------------------------------------------------------------------
// cleanupimages

/// Removes from the project's file the pictures (and drawings from 3D) that nothing needs any more, and says how much
/// that freed. One is needed while a page, a device, a step that undo or History can show, a branch or an issued
/// revision has it. It is not a step and cannot be undone.
#[derive(Serialize, Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
#[schemars(extend("properties" = {}))]
pub struct CleanupimagesParams {}

/// What was removed.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct CleanupimagesReply {
    /// How many files.
    pub removed: usize,
    /// Their bytes together.
    pub freed: u64,
    /// How many are left, all needed.
    pub left: usize,
    pub message: String,
}
impl Reply for CleanupimagesReply {}

/// `cleanupimages`: the bytes nothing needs, out of the file.
pub enum Cleanupimages {}
impl Request for Cleanupimages {
    const ID: &'static str = "cleanupimages";
    type Params = CleanupimagesParams;
    type Reply = CleanupimagesReply;
}

impl Command for Cleanupimages {
    fn run(_: CleanupimagesParams, s: &mut Session) -> Result<CleanupimagesReply, CmdError> {
        in_any_page(s, |p, pg| {
            // The file has every step before it is asked what they name.
            p.write_rest(pg).map_err(CmdError::from)?;
            let file = p.file_mut(pg).ok_or_else(|| CmdError::refused("This project has no file yet, so there is nothing to clean up."))?;
            let freed = file.remove_unused_assets().map_err(|e| CmdError::refused(format!("Nothing was removed: {e}.")))?;
            let message = match (freed.count, freed.left) {
                (0, 0) => "The project keeps no pictures.".to_string(),
                (0, _) => "Nothing was freed: a picture stays in the file while a page, a device, undo or History can still show it.".to_string(),
                (n, _) => format!("Removed {n} from the file: {} freed. Save As makes the file itself smaller.", size_words(freed.bytes)),
            };
            pg.echo(message.clone());
            Ok(CleanupimagesReply { removed: freed.count, freed: freed.bytes, left: freed.left, message })
        })
    }
}
