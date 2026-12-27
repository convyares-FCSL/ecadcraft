//! The pictures of the pages the projects were left on, one for each project file, in a folder of ECAD's own on this
//! computer.
//!
//! # Semantics
//! - A picture is found by its project file's path. It is never in the project, nor beside it.
//! - One thread draws, writes, reads, moves and deletes, in the order asked: a picture taken off never comes back from a
//!   write under way.
//! - The program gives the way a file is written ([`Keep`]), so that only this person can read it.
//! - A picture that cannot be written, read or deleted is no picture: nothing is said, and nothing else depends on it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use craft_image_codecs::{ChannelLayout, EncodeOptions, Format, Image, encode};
use ecad_canvas::doc::Drawing;
use ecad_canvas::pictures::Pixels;
use ecad_store::disk;

use crate::pages::preview::{PreviewView, rasterise};

/// The size of a kept picture, in pixels: the shape of an A sheet lying down.
pub const SIZE: [u32; 2] = [488, 345];
/// How many times larger it is drawn before it is averaged down, so that hairlines stay thin.
const FINER: u32 = 3;
/// The largest file read as a picture.
const MAX_FILE: u64 = 8 * 1024 * 1024;
/// The ending of a picture's name.
const ENDING: &str = ".png";

/// Writes a file, making its folder: both only for this person to read. A reader sees the old file or the new one.
pub type Keep = fn(&Path, &[u8]) -> std::io::Result<()>;

/// Called once a picture asked for is there to take, on the pictures' thread.
type Wake = Box<dyn FnOnce() + Send>;

/// A picture as it is kept, and a small one of it.
pub type Read = Option<[Pixels; 2]>;

enum Ask {
    /// The page as it is shown, and the colour of the sheet under it.
    Draw(PathBuf, Arc<Drawing>, [u8; 3]),
    /// The longest side of the small one.
    Read(PathBuf, u32, Wake),
    Forget(PathBuf),
    Move(PathBuf, PathBuf),
    /// Delete every picture but those of these files.
    Only(Vec<PathBuf>),
    /// Answer once all asked before is done.
    Settle(Sender<()>),
}

/// The pictures' folder and the thread that works in it. It ends when this is dropped and all asked is done.
#[derive(Debug)]
pub struct Pictures {
    asks: Sender<Ask>,
    read: Receiver<(PathBuf, Read)>,
}

/// The name of the picture of the project file at `file`: it does not say which project it is.
fn name(file: &Path) -> String {
    let hash = ecad_file::schema::asset_hash(disk::path_key(file).as_bytes());
    hash.iter().take(16).map(|b| format!("{b:02x}")).chain(std::iter::once(ENDING.to_string())).collect()
}

impl Pictures {
    /// The pictures kept in `folder`, written with `keep`. `None` when no thread can be started.
    #[must_use]
    pub fn new(folder: PathBuf, keep: Keep) -> Option<Pictures> {
        let ((asks, asked), (found, read)) = (channel(), channel());
        std::thread::Builder::new().name("ecad-pictures".into()).spawn(move || run(&folder, keep, &asked, &found)).ok()?;
        Some(Pictures { asks, read })
    }

    fn ask(&self, a: Ask) {
        let _ = self.asks.send(a);
    }

    /// Draw `page` on a sheet of colour `sheet` and keep it as the picture of `file`.
    pub fn draw(&self, file: PathBuf, page: Arc<Drawing>, sheet: [u8; 3]) {
        self.ask(Ask::Draw(file, page, sheet));
    }

    /// Read the picture of `file`, and make a small one of it whose longest side is `small`; [`Self::take`] has them once
    /// `wake` was called.
    pub fn read(&self, file: PathBuf, small: u32, wake: impl FnOnce() + Send + 'static) {
        self.ask(Ask::Read(file, small, Box::new(wake)));
    }

    /// Delete the picture of `file`.
    pub fn forget(&self, file: PathBuf) {
        self.ask(Ask::Forget(file));
    }

    /// The project at `from` is at `to`: its picture goes with it.
    pub fn moved(&self, from: PathBuf, to: PathBuf) {
        self.ask(Ask::Move(from, to));
    }

    /// Delete the pictures of all files but `files`.
    pub fn only(&self, files: Vec<PathBuf>) {
        self.ask(Ask::Only(files));
    }

    /// The pictures read since the last call, each with its file; `None` where there is none.
    pub fn take(&self) -> Vec<(PathBuf, Read)> {
        self.read.try_iter().collect()
    }

    /// Wait until all asked is done, at most `most`: as the program ends. Whether it is.
    pub fn settle(&self, most: Duration) -> bool {
        let (done, wait) = channel();
        self.ask(Ask::Settle(done));
        wait.recv_timeout(most).is_ok()
    }
}

fn run(folder: &Path, keep: Keep, asked: &Receiver<Ask>, found: &Sender<(PathBuf, Read)>) {
    let at = |file: &Path| folder.join(name(file));
    for a in asked {
        match a {
            Ask::Draw(file, page, sheet) => {
                // A page that cannot be drawn must not end the thread.
                let png = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| draw(&page, sheet))).ok().flatten();
                if let Some(png) = png {
                    let _ = keep(&at(&file), &png);
                }
            }
            Ask::Read(file, small, wake) => {
                let picture = disk::read_all(&at(&file), MAX_FILE).ok().and_then(|bytes| ecad_canvas::pictures::read(&bytes, SIZE[0]));
                let both = picture.map(|p| [p.at_most(small), p]);
                if found.send((file, both)).is_err() {
                    return;
                }
                wake();
            }
            Ask::Forget(file) => {
                let _ = disk::remove_file(&at(&file));
            }
            Ask::Move(from, to) => {
                if at(&from) != at(&to) {
                    let _ = disk::replace(&at(&from), &at(&to));
                }
            }
            Ask::Only(files) => {
                let names: BTreeSet<String> = files.iter().map(|f| name(f)).collect();
                for p in disk::files_newest_first(folder, ENDING).unwrap_or_default() {
                    if p.file_name().is_some_and(|n| !names.contains(n.to_string_lossy().as_ref())) {
                        let _ = disk::remove_file(&p);
                    }
                }
            }
            Ask::Settle(done) => {
                let _ = done.send(());
            }
        }
    }
}

/// `page` as a picture file of [`SIZE`]; `None` when it cannot be drawn.
fn draw(page: &Drawing, sheet: [u8; 3]) -> Option<Vec<u8>> {
    let [w, h] = SIZE.map(|n| n * FINER);
    let large = rasterise(page, PreviewView::extents(page, w, h), w, h, sheet, 0.0).ok()?;
    let small = Pixels { px: [w, h], rgba: large.rgba }.at_most(SIZE[0]);
    // The sheet covers all of it.
    let rgb: Vec<u8> = small.rgba.as_chunks::<4>().0.iter().flat_map(|[r, g, b, _]| [*r, *g, *b]).collect();
    let image = Image::from_u8(small.px[0], small.px[1], ChannelLayout::Rgb, rgb).ok()?;
    encode(&image, Format::Png, &EncodeOptions::default()).ok()
}
