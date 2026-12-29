// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! The fonts text is drawn with: finding one by name, and the shapes of its characters.
//!
//! # Semantics
//! - A name is looked for among the program's own faces, then among the installed fonts (`craft-font-catalog`), by family,
//!   full name, or the name of its file, as a drawing from another CAD may give it. A name none of them has may be an SHX
//!   font's, looked for in the folders given with [`Fonts::look_in`].
//! - Another style of a family the program carries is an installed font's only when a font file is named after the
//!   family; without one, nothing waits for the list of installed fonts.
//! - Every measure of a face is in thousandths of its em, whatever units the font file uses.
//! - A text's height is the height of the face's capitals.
//! - A character a face lacks is drawn as one that reads the same, else from another installed font
//!   ([`Fonts::with_char`]).
//! - What was found is kept until the program ends, so every text in a font shares one copy of it.
//!
//! Excluded: choosing which font stands in.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock, PoisonError, RwLock};

use craft_font_catalog::{
    Catalog, FaceData, FaceInfo, FontOutline, GlyphPen, SubsetEmbedding, font_dirs, font_store_dir, is_font_file, subset_embedding,
};
use skrifa::MetadataProvider;
use skrifa::instance::{LocationRef, Size};

use super::shx::{self, ShxFont};
use crate::own::geom::{Bounds2, Vec2};

/// The most points one character's outline may have; past it the character keeps its width and draws nothing.
const MAX_OUTLINE_POINTS: usize = 65_536;

/// The installed fonts looked in for a character the text's own font lacks, best first: Windows', then those of Linux
/// and macOS.
pub const STAND_INS: &[&str] = &[
    "Segoe UI",
    "Segoe UI Symbol",
    "Arial",
    "Tahoma",
    "Leelawadee UI",
    "Microsoft YaHei",
    "Yu Gothic",
    "Malgun Gothic",
    "DejaVu Sans",
    "Noto Sans",
    "Noto Sans Symbols",
    "Noto Sans Symbols 2",
    "Noto Sans Math",
    "Noto Sans Arabic",
    "Noto Sans Hebrew",
    "Noto Sans Thai",
    "Noto Sans CJK SC",
    "Liberation Sans",
    "Helvetica",
    "Arial Unicode MS",
    "PingFang SC",
    "Hiragino Sans",
];

/// Things found once and then shared.
pub(super) struct Kept<K, V>(RwLock<HashMap<K, V>>);

impl<K, V> Default for Kept<K, V> {
    fn default() -> Self {
        Kept(RwLock::default())
    }
}

impl<K: Eq + Hash, V: Clone> Kept<K, V> {
    /// What is kept for `k`, found with `find` the first time. Two threads may both find it; the first one kept wins.
    pub(super) fn get(&self, k: K, find: impl FnOnce(&K) -> V) -> V {
        if let Some(v) = self.0.read().unwrap_or_else(PoisonError::into_inner).get(&k) {
            return v.clone();
        }
        let v = find(&k);
        self.0.write().unwrap_or_else(PoisonError::into_inner).entry(k).or_insert(v).clone()
    }
}

/// The shape of one character or joined character: closed outlines, in thousandths of the em.
#[derive(Debug, Default)]
pub struct Glyph {
    pub outlines: Vec<Vec<Vec2>>,
    /// The box of the outlines; empty when it draws nothing.
    pub bounds: Bounds2,
    /// How far the next character is moved on.
    pub advance: f64,
}

/// How closely a character's outline is followed when it is filled.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(in crate::own) enum Detail {
    Full,
    /// To within this power of two, in thousandths of the em.
    Within(i32),
    /// Only its box: the character is a pixel or two high.
    Box,
}

struct FaceParts {
    data: FaceData,
    /// The font's own units to thousandths of the em.
    scale: f64,
    cap: f64,
    descent: Option<f64>,
    chars: Kept<char, Option<u32>>,
    glyphs: Kept<u32, Arc<Glyph>>,
    filled: Kept<(u32, Detail), Arc<Vec<Vec2>>>,
}

/// One face of a font. Copies share it, and two are equal when they are the same one.
#[derive(Clone)]
pub struct Face(Arc<FaceParts>);

impl PartialEq for Face {
    fn eq(&self, other: &Face) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for Face {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Face").field("bytes", &self.bytes().len()).field("index", &self.index()).finish()
    }
}

impl Face {
    /// The face in `data`; `None` when it is not a font.
    pub fn new(data: FaceData) -> Option<Face> {
        let outline = FontOutline::from_bytes(data.bytes(), data.index(), &[]).ok()?;
        let m = outline.metrics();
        let scale = 1000.0 / f64::from(m.units_per_em.max(1));
        let good = |v: f64| (v.is_finite() && v > 0.0).then_some(v);
        let measured =
            || good(f64::from(data.skrifa()?.glyph_metrics(Size::unscaled(), LocationRef::default()).bounds(outline.glyph_for('H')?.into())?.y_max));
        // Never below one unit: a tiny one would scale a text past any page.
        let cap = m.cap_height.and_then(|c| good(f64::from(c))).or_else(measured).unwrap_or(f64::from(m.ascent) * 0.72);
        let cap = (cap * scale).max(1.0);
        let descent = Some(-f64::from(m.descent) * scale / cap).filter(|r| r.is_finite() && *r > 0.0 && *r < 2.0);
        Some(Face(Arc::new(FaceParts { data, scale, cap, descent, chars: Kept::default(), glyphs: Kept::default(), filled: Kept::default() })))
    }

    /// The whole font file.
    pub fn bytes(&self) -> &[u8] {
        self.0.data.bytes()
    }

    /// Which face of the file it is.
    pub fn index(&self) -> u32 {
        self.0.data.index()
    }

    pub(super) fn data(&self) -> &FaceData {
        &self.0.data
    }

    /// The height of a capital, in thousandths of the em.
    pub fn cap(&self) -> f64 {
        self.0.cap
    }

    /// How far below the baseline the face reaches, as a part of the text's height; `None` when the font does not say.
    pub fn descent(&self) -> Option<f64> {
        self.0.descent
    }

    /// Whether a file may carry the parts of this font it uses.
    pub fn embedding(&self) -> SubsetEmbedding {
        subset_embedding(self.bytes(), self.index())
    }

    /// The number of `c`'s glyph in the font; `None` when it lacks it.
    pub fn glyph_of(&self, c: char) -> Option<u32> {
        self.0.chars.get(c, |c| FontOutline::from_bytes(self.bytes(), self.index(), &[]).ok()?.glyph_for(*c))
    }

    /// The glyph with this number.
    pub fn glyph(&self, id: u32) -> Arc<Glyph> {
        self.0.glyphs.get(id, |id| Arc::new(self.read(*id)))
    }

    /// The triangles that fill a glyph, worked out with `fill` the first time.
    pub(in crate::own) fn filled(&self, id: u32, detail: Detail, fill: impl FnOnce(&Glyph) -> Vec<Vec2>) -> Arc<Vec<Vec2>> {
        self.0.filled.get((id, detail), |_| Arc::new(fill(&self.glyph(id))))
    }

    fn read(&self, id: u32) -> Glyph {
        let mut pen = Pen { scale: self.0.scale, ..Pen::default() };
        if let Ok(o) = FontOutline::from_bytes(self.bytes(), self.index(), &[]) {
            // A space has no outline, and a damaged one keeps what was read of it.
            let _ = o.draw_to(id, &mut pen);
            pen.finish();
        }
        let advance = self.0.data.skrifa().and_then(|f| f.glyph_metrics(Size::unscaled(), LocationRef::default()).advance_width(id.into()));
        Glyph {
            bounds: Bounds2::from_points(pen.outlines.iter().flatten().copied()),
            outlines: pen.outlines,
            advance: advance.map_or(500.0, |a| f64::from(a) * self.0.scale),
        }
    }
}

/// Collects an outline as straight lines.
#[derive(Default)]
struct Pen {
    scale: f64,
    outlines: Vec<Vec<Vec2>>,
    now: Vec<Vec2>,
    points: usize,
}

impl Pen {
    fn at(&self, x: f32, y: f32) -> Vec2 {
        Vec2::new(f64::from(x), f64::from(y)) * self.scale
    }

    fn push(&mut self, p: Vec2) {
        self.points += 1;
        if self.points <= MAX_OUTLINE_POINTS {
            self.now.push(p);
        }
    }

    fn finish(&mut self) {
        let mut now = std::mem::take(&mut self.now);
        if self.points > MAX_OUTLINE_POINTS {
            // Part of an outline would fill wrongly.
            self.outlines.clear();
        } else if now.len() > 2 {
            if let Some(first) = now.first().copied().filter(|f| now.last() != Some(f)) {
                now.push(first);
            }
            self.outlines.push(now);
        }
    }

    /// Points along a curve from the last point, `steps` of them.
    fn curve(&mut self, steps: u32, at: impl Fn(Vec2, f64, f64) -> Vec2) {
        let from = self.now.last().copied().unwrap_or_default();
        for i in 1..=steps {
            let t = f64::from(i) / f64::from(steps);
            self.push(at(from, 1.0 - t, t));
        }
    }
}

impl GlyphPen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.finish();
        self.push(self.at(x, y));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.push(self.at(x, y));
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (c, end) = (self.at(x1, y1), self.at(x, y));
        self.curve(6, |from, s, t| from * (s * s) + c * (2.0 * s * t) + end * (t * t));
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (c, d, end) = (self.at(x1, y1), self.at(x2, y2), self.at(x, y));
        self.curve(8, |from, s, t| from * (s * s * s) + c * (3.0 * s * s * t) + d * (3.0 * s * t * t) + end * (t * t * t));
    }

    fn close(&mut self) {
        self.finish();
    }
}

/// What a text style's font turned out to be.
#[derive(Clone, Debug, PartialEq)]
pub enum Font {
    /// A font file's, drawn as filled outlines.
    File(Face),
    /// An SHX font, drawn as lines.
    Shx(ShxFont),
}

impl Font {
    /// How far below the baseline it reaches, as a part of the text's height; `None` when the font does not say.
    pub fn descent(&self) -> Option<f64> {
        match self {
            Font::File(face) => face.descent(),
            Font::Shx(_) => None,
        }
    }
}

/// A face the program carries itself.
#[derive(Debug, Clone, Copy)]
pub struct OwnFace {
    pub family: &'static str,
    /// `Regular` is also found by the family's name alone.
    pub style: &'static str,
    pub bytes: &'static [u8],
}

/// Which face of which file.
type FaceKey = (Option<PathBuf>, Option<String>, u32);

/// The fonts of this computer and of the program.
pub struct Fonts {
    installed: Arc<Catalog>,
    own: OnceLock<Vec<(OwnFace, Face)>>,
    names: Kept<String, Option<Face>>,
    /// Whether the computer has a file of a family the program carries.
    files: Kept<String, bool>,
    faces: Kept<FaceKey, Option<Face>>,
    stand_ins: Kept<char, Option<Face>>,
    shx: RwLock<ShxFonts>,
}

/// The folders SHX fonts are looked for in, and what was found there.
#[derive(Clone, Default)]
struct ShxFonts {
    folders: Arc<[PathBuf]>,
    found: Arc<Kept<String, Option<ShxFont>>>,
}

/// A name as it is compared: letters and digits, without case.
fn plain(name: &str) -> String {
    name.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

impl Fonts {
    /// The fonts `installed` lists.
    pub fn new(installed: Arc<Catalog>) -> Fonts {
        Fonts {
            installed,
            own: OnceLock::new(),
            names: Kept::default(),
            files: Kept::default(),
            faces: Kept::default(),
            stand_ins: Kept::default(),
            shx: RwLock::default(),
        }
    }

    /// The fonts everything the program draws uses.
    pub fn shared() -> &'static Fonts {
        static SHARED: OnceLock<Fonts> = OnceLock::new();
        SHARED.get_or_init(|| Fonts::new(Arc::clone(Catalog::global())))
    }

    /// Give the program's own faces, once, before any text is drawn; they come before an installed font of the same name.
    /// Whether these are the faces now held: a second call changes nothing.
    pub fn carry(&self, faces: &[OwnFace]) -> bool {
        let read = |f: &OwnFace| Some((*f, Face::new(FaceData::from_static(f.bytes, 0))?));
        self.own.set(faces.iter().filter_map(read).collect()).is_ok()
    }

    /// Start listing the installed fonts on a thread of its own, so the first text in one of them does not wait for all of it.
    pub fn list_ahead(&self) {
        self.installed.scan_in_background();
    }

    /// Whether the installed fonts have been listed.
    pub fn listed(&self) -> bool {
        self.installed.is_ready()
    }

    /// The folders to look for SHX fonts in, the first one first: a drawing's own, and the user's. They take the place of
    /// the ones before. Only files that really lie in them are read.
    pub fn look_in(&self, folders: Vec<PathBuf>) {
        *self.shx.write().unwrap_or_else(PoisonError::into_inner) = ShxFonts { folders: folders.into(), found: Arc::default() };
    }

    /// The font called `name`; `None` for a name no font has, or none.
    pub fn find(&self, name: &str) -> Option<Font> {
        self.face(name).map(Font::File).or_else(|| {
            let file = shx::file_name(name)?;
            let ShxFonts { folders, found } = self.shx.read().unwrap_or_else(PoisonError::into_inner).clone();
            found.get(file, |file| folders.iter().find_map(|f: &PathBuf| ShxFont::read(Path::new(f), file))).map(Font::Shx)
        })
    }

    /// The face of a font file called `name`.
    pub(super) fn face(&self, name: &str) -> Option<Face> {
        let name = name.trim();
        if name.is_empty() || name.eq_ignore_ascii_case(super::BUILTIN_FONT) {
            return None;
        }
        self.names.get(name.to_lowercase(), |name| {
            let want = plain(name);
            let own = self.own.get().into_iter().flatten().find(|(f, _)| {
                let family = plain(f.family);
                want == format!("{family}{}", plain(f.style)) || (f.style.eq_ignore_ascii_case("regular") && want == family)
            });
            if let Some((_, face)) = own {
                return Some(face.clone());
            }
            // Another style of a family the program carries. Asked for by every sheet, and seldom installed: the
            // names of the font files say so at once, where the list of installed fonts reads every file.
            let carried = self.own.get().into_iter().flatten().map(|(f, _)| plain(f.family)).find(|f| want.starts_with(f.as_str()));
            if carried.is_some_and(|family| !self.has_file_of(family)) {
                return None;
            }
            self.installed(name)
        })
    }

    /// Whether a font file whose name starts with `family` ([`plain`]) lies in the computer's font folders.
    fn has_file_of(&self, family: String) -> bool {
        /// How deep the folders are read.
        const DEPTH: usize = 8;
        let env = self.installed.env();
        self.files.get(family, |family| {
            let (mut seen, mut folders) = (HashSet::new(), Vec::new());
            folders.extend(font_dirs(env).into_iter().chain(font_store_dir(env)).map(|f| (f, 0)));
            while let Some((folder, depth)) = folders.pop() {
                // A folder reached twice, also through a link, is read once.
                if depth > DEPTH || !seen.insert(folder.canonicalize().unwrap_or_else(|_| folder.clone())) {
                    continue;
                }
                for path in std::fs::read_dir(&folder).into_iter().flatten().flatten().map(|e| e.path()) {
                    if is_font_file(&path) {
                        if path.file_stem().is_some_and(|s| plain(&s.to_string_lossy()).starts_with(family.as_str())) {
                            return true;
                        }
                    } else if path.is_dir() {
                        folders.push((path, depth + 1));
                    }
                }
            }
            false
        })
    }

    fn installed(&self, name: &str) -> Option<Face> {
        let (stem, extension) = name.rsplit_once('.').filter(|(_, e)| matches!(*e, "ttf" | "otf" | "ttc" | "shx")).unwrap_or((name, ""));
        if extension == "shx" {
            return None;
        }
        let by_file = || {
            let is = |f: &&FaceInfo| f.path.as_ref().and_then(|p| p.file_stem()).is_some_and(|s| s.eq_ignore_ascii_case(stem));
            self.installed.faces().iter().filter(is).min_by_key(|f| f.index).cloned()
        };
        let by_name = || self.installed.resolve(name, "").map(|(f, _)| f);
        // A drawing names a file with its extension; without one, the name is a font's before it is a file's.
        let info = if extension.is_empty() { by_name().or_else(by_file) } else { by_file().or_else(by_name) }?;
        self.load(&info)
    }

    fn load(&self, info: &FaceInfo) -> Option<Face> {
        let key = (info.path.clone(), info.postscript_name.clone(), info.index);
        self.faces.get(key, |_| Face::new(self.installed.load(info).ok()?.into()))
    }

    /// An installed face that has `c`, for a text whose own font lacks it.
    pub fn with_char(&self, c: char) -> Option<Face> {
        let u = u32::from(c);
        // No other font can say what a private character means.
        if c.is_whitespace() || c.is_control() || (0xE000..=0xF8FF).contains(&u) || u >= 0xF_0000 {
            return None;
        }
        self.stand_ins.get(c, |c| STAND_INS.iter().filter_map(|n| self.face(n)).find(|f| f.glyph_of(*c).is_some()))
    }

    /// The families a text may be given, sorted: the installed ones and the program's own.
    pub fn families(&self) -> Vec<String> {
        let shown = |f: &&String| !craft_font_catalog::is_private_family(f);
        let mut all: Vec<String> = self.installed.families().iter().filter(shown).cloned().collect();
        all.extend(self.own.get().into_iter().flatten().map(|(f, _)| f.family.to_string()));
        all.sort_by_key(|f| f.to_lowercase());
        all.dedup();
        all
    }
}
