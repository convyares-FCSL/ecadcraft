// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! SHX fonts: the line fonts of AutoCAD, which a drawing from another office may name. None comes with ECAD; the file is
//! the user's own.
//!
//! # Semantics
//! - `craft-shx` reads the file and draws a character's strokes. Here a character finds its shape in the font, and its
//!   strokes are scaled to a text one high.
//! - Only the last part of a font's name counts, so a path in a drawing leads nowhere.
//! - A file that is damaged, too large or holds no text font is no font: the built-in one draws the text.
//!
//! Excluded: big fonts (a second font of East Asian characters) and text that runs down the page.

use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use craft_shx::parse::{MAX_FILE_BYTES, parse};
use craft_shx::program::{self, outline};
use craft_shx::{ParsedFont, ShxKind};

use super::fonts::Kept;
use crate::own::geom::Vec2;

/// The most points of characters one font keeps; past it a character is worked out each time.
const MAX_KEPT_POINTS: usize = 1 << 20;
/// The most files of a folder looked through.
const MAX_FILES: usize = 10_000;

/// A character's strokes and how far the next one is moved on, for a text one high.
#[derive(Debug)]
pub(super) struct Letter {
    pub strokes: Vec<Vec<Vec2>>,
    pub advance: f64,
}

/// An SHX font. Copies share it, and two are equal when they are the same one.
#[derive(Clone)]
pub struct ShxFont(Arc<Parts>);

struct Parts {
    file: Parsed,
    letters: Kept<char, Option<Arc<Letter>>>,
    points: AtomicUsize,
}

/// The font file as `craft-shx` asks for it.
struct Parsed(ParsedFont);

impl program::Font for Parsed {
    fn kind(&self) -> ShxKind {
        self.0.kind
    }
    fn dual(&self) -> bool {
        self.0.dual
    }
    fn above(&self) -> f64 {
        self.0.above
    }
    fn char_width(&self) -> f64 {
        self.0.char_width
    }
    fn program(&self, number: u16) -> Option<&[u8]> {
        let (from, to) = self.0.records.get(&number)?.program;
        self.0.data.get(from..to)
    }
}

impl PartialEq for ShxFont {
    fn eq(&self, other: &ShxFont) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for ShxFont {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ShxFont").field("name", &self.0.file.0.name).finish()
    }
}

/// The file an SHX font called `name` is in, in lower case; `None` when it can't be one's name. A name without an
/// extension may be one ("txt").
pub(super) fn file_name(name: &str) -> Option<String> {
    let last = name.trim().rsplit(['/', '\\']).next()?.trim().to_ascii_lowercase();
    let bad = |c: char| c == ':' || c.is_control();
    if last.len() > 255 || last.contains(bad) || last.eq_ignore_ascii_case(super::BUILTIN_FONT) {
        return None;
    }
    let stem = last.strip_suffix(".shx").unwrap_or(&last);
    (!stem.is_empty() && !stem.contains('.')).then(|| format!("{stem}.shx"))
}

impl ShxFont {
    /// The font in `bytes`; `None` when it is not a text font.
    pub fn new(bytes: &[u8]) -> Option<ShxFont> {
        let font = parse(bytes).ok()?;
        let good = font.header && font.above.is_finite() && font.above > 0.0;
        good.then(|| ShxFont(Arc::new(Parts { file: Parsed(font), letters: Kept::default(), points: AtomicUsize::new(0) })))
    }

    /// The font in the file called `name`, in any case, that lies in `folder` itself.
    pub(super) fn read(folder: &Path, name: &str) -> Option<ShxFont> {
        let is = |f: &std::fs::DirEntry| f.file_name().to_str().is_some_and(|n| n.eq_ignore_ascii_case(name));
        let path = std::fs::read_dir(folder).ok()?.take(MAX_FILES).filter_map(Result::ok).find(is)?.path();
        // A link may lead out of the folder.
        if path.canonicalize().ok()?.parent() != Some(&folder.canonicalize().ok()?) || !path.is_file() {
            return None;
        }
        let mut bytes = Vec::new();
        File::open(path).ok()?.take(u64::try_from(MAX_FILE_BYTES).ok()?.saturating_add(1)).read_to_end(&mut bytes).ok()?;
        ShxFont::new(&bytes)
    }

    /// How `c` is drawn; `None` when the font lacks it.
    pub(super) fn letter(&self, c: char) -> Option<Arc<Letter>> {
        if self.0.points.load(Ordering::Relaxed) > MAX_KEPT_POINTS {
            return self.draw(c);
        }
        self.0.letters.get(c, |c| {
            let letter = self.draw(*c);
            let points = letter.iter().flat_map(|l| &l.strokes).map(Vec::len).sum();
            self.0.points.fetch_add(points, Ordering::Relaxed);
            letter
        })
    }

    fn draw(&self, c: char) -> Option<Arc<Letter>> {
        let file = &self.0.file;
        let number = self.shapes_for(c).into_iter().flatten().find(|n| *n != 0 && file.0.records.contains_key(n))?;
        let drawn = outline(file, number, false).ok()?;
        let one = 1.0 / file.0.above;
        let strokes = drawn.strokes.iter().map(|s| s.iter().map(|p| Vec2::new(p.x, p.y) * one).collect()).collect();
        Some(Arc::new(Letter { strokes, advance: drawn.advance.x * one }))
    }

    /// The numbers of the shapes that may be `c`, best first. A font numbers them by Unicode or by the Western code page, and
    /// the degree, plus or minus and diameter signs have places of their own.
    fn shapes_for(&self, c: char) -> [Option<u16>; 4] {
        let unicode = self.0.file.0.kind == ShxKind::Unifont && self.0.file.0.encoding == 0;
        let code = u16::try_from(u32::from(c)).ok();
        let (own, western, old) = match c {
            '°' => (256, 0xB0, 127),
            '±' => (257, 0xB1, 128),
            '⌀' | '∅' if unicode => return [code, Some(if c == '⌀' { 0x2205 } else { 0x2300 }), Some(258), Some(129)],
            '⌀' | '∅' => (258, 258, 129),
            _ => return [code.filter(|n| unicode || *n < 0x80 || (0xA0..=0xFF).contains(n)), None, None, None],
        };
        if unicode { [Some(western), Some(own), Some(old), None] } else { [Some(own), Some(western), Some(old), None] }
    }
}
