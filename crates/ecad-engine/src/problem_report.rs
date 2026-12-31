//! The files a person takes along with a report of a problem: a picture of the window, pictures of their own and the project
//! file, put in one folder of ECAD's own on this computer, to be dragged into the report.
//!
//! # Semantics
//! - The folder holds the files of one report: those of the report before are deleted first.
//! - A file's name says only what it is (`window.png`, `picture-1.png`, `project.zip`): no name of a person, folder or project.
//! - The project goes as a `.zip`, a kind of file the place reports are made at takes.
//! - A picture of the person's own is made ready as one for a page is: upright, at most 2000 pixels, without its camera data.
//! - The program gives the way a file is written ([`Keep`]), so that only this person can read it.
//!
//! This module sends nothing and excludes the report's text (the app).

use std::path::{Path, PathBuf};

use craft_image_codecs::{ChannelLayout, EncodeOptions, Format, Image, encode};
use ecad_canvas::pictures::Pixels;
use ecad_model::objects::image::ImageMedia;
use ecad_store::disk;

use crate::ProjectError;
use crate::images::shrink;
use crate::recents::pictures::Keep;

/// The folder's name in the settings folder.
pub const FOLDER: &str = "problem-report";
/// The names of the window's picture and of the project.
pub const WINDOW: &str = "window.png";
pub const PROJECT: &str = "project.zip";

/// A picture that goes with a report.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    /// The file, as it goes.
    pub bytes: Vec<u8>,
    /// Its ending: `png` or `jpg`.
    pub ending: &'static str,
    /// It read, to be shown.
    pub pixels: Pixels,
}

fn refused(e: impl std::fmt::Display) -> ProjectError {
    ProjectError::refused(e.to_string())
}

/// The picture file at `path`, made ready to go.
///
/// # Errors
/// It cannot be read, or is no PNG or JPEG picture.
pub fn picture(path: &Path) -> Result<Picture, ProjectError> {
    let bytes = disk::read_all(path, shrink::MAX_FILE as u64).map_err(refused)?;
    let ready = shrink::ready(&bytes, shrink::Keep::Smaller).map_err(refused)?;
    let pixels = ecad_canvas::pictures::read(&ready.bytes, u32::MAX).ok_or_else(|| ProjectError::refused("The picture cannot be read."))?;
    let ending = if ready.media == ImageMedia::Jpeg { "jpg" } else { "png" };
    Ok(Picture { bytes: ready.bytes, ending, pixels })
}

/// A PNG file of `rgb`, three bytes a pixel.
///
/// # Errors
/// The bytes are not `size` pixels.
pub fn png(size: [u32; 2], rgb: Vec<u8>) -> Result<Vec<u8>, ProjectError> {
    let [width, height] = size;
    let image = Image::from_u8(width, height, ChannelLayout::Rgb, rgb).map_err(refused)?;
    encode(&image, Format::Png, &EncodeOptions::default()).map_err(refused)
}

/// How large the project file at `path` is, in bytes; none when there is none.
pub fn project_size(path: &Path) -> Option<u64> {
    disk::len(path).ok()
}

/// The project file at `path` as a `.zip`.
///
/// # Errors
/// It cannot be read.
pub fn project_zip(path: &Path) -> Result<Vec<u8>, ProjectError> {
    let bytes = disk::read(path).map_err(refused)?;
    let name = format!("project.{}", ecad_file::binding::ENDING);
    ecad_electrical::lists::xlsx::zipped(&[(name, bytes)]).map_err(refused)
}

/// Put `files`, each a name and its bytes, in the report's folder under `settings`, in place of what is there. The folder; none
/// when there are no files, and then there is no folder either.
///
/// # Errors
/// The files before cannot be deleted or these not written: none is left then.
pub fn put(settings: &Path, files: &[(String, Vec<u8>)], keep: Keep) -> Result<Option<PathBuf>, ProjectError> {
    let folder = settings.join(FOLDER);
    let clear = || if disk::is_folder(&folder) { disk::remove_dir_all(&folder) } else { Ok(()) };
    clear().map_err(refused)?;
    for (name, bytes) in files {
        if let Err(e) = keep(&folder.join(name), bytes) {
            let _ = clear();
            return Err(refused(e));
        }
    }
    Ok((!files.is_empty()).then_some(folder))
}
