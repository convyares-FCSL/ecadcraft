//! DXF export: each page in scope as a DXF file, written by [`super::dxf_file`].
//!
//! # Semantics
//! - A page is projected as the Print Book prints it ([`super::printbook::printed_page`]): frame,
//!   title block, derived texts, cable views and generated content, with the print's colour rule
//!   (colour: wire and style colours, the rest ink). Mono is all ink: every entity and layer is
//!   colour 7, as a DXF has no plot style to make it so.
//! - One file per page; a generated page that runs onto several sheets gives one file per sheet,
//!   each as the page window shows that sheet. The sheet's lower-left corner is the origin and the
//!   drawing is at 1:1 in the project's length unit, all in model space.
//! - Before writing, the drawing is made ready for a CAD reader ([`tidy`]): what would not print
//!   (connection point marks) is left out, in blocks too, with its layers; every layer is on and
//!   unlocked; a symbol's block is named by its symbol; the sheet font's styles name its font
//!   files (other families stay as family names); the header says the units and the sheet's
//!   limits. Images are left out; the export says so in its notes.
//! - Before DXF 2007 text is in one code page; the writer keeps a character outside it as a
//!   `\U+XXXX` escape, which CAD readers show as the character.
//! - Files are named `<project> <sheet number> <page title>.dxf` ([`file_name`]): the project's
//!   output name ([`super::output_stem`]), the sheet number with its leading digits zero-padded to
//!   one width across the export ([`padded_numbers`]; a continuation sheet has its own number),
//!   and the title. Only letters, digits, spaces, `-`, `_` and `.` are kept, so the names are safe
//!   on Windows and Linux and in mail and archives; names are unique within one export.
//! - Writing is all or nothing as far as the file system allows ([`write_all`]): every file is
//!   built, every file it replaces is checked, then each is written beside its place and moved
//!   into place. Exporting reads the project and records nothing.
//!
//! Excluded: DWG, binary DXF, paper-space layouts, block attributes, an exploded choice and
//! embedding fonts. A DXF holds a drawing, not a project: no devices, connections or ids.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ecad_canvas::doc::{Drawing, Entity, EntityKind, EntityStore, HVal, PictureFiles, color::Color};
use ecad_canvas::geom::Vec3;
use ecad_model::{CableId, Document, LengthUnit, PageId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ProjectError;
use ecad_electrical::pages::frames::AsOf;
use ecad_electrical::reports::kept::ReportModels;
use ecad_store::disk;

/// A DXF version the writer offers.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DxfVersion {
    /// DXF 2000 (AC1015): read by the oldest programs; text in one code page, other characters
    /// as `\U+` escapes.
    #[serde(rename = "2000")]
    V2000,
    /// DXF 2004 (AC1018); text in one code page, other characters as `\U+` escapes.
    #[serde(rename = "2004")]
    V2004,
    /// DXF 2007 (AC1021): the first with UTF-8 text.
    #[serde(rename = "2007")]
    V2007,
    /// DXF 2010 (AC1024).
    #[serde(rename = "2010")]
    V2010,
    /// DXF 2013 (AC1027).
    #[serde(rename = "2013")]
    V2013,
    /// DXF 2018 (AC1032), the default.
    #[default]
    #[serde(rename = "2018")]
    V2018,
}

impl DxfVersion {
    /// Every version, oldest first.
    pub const ALL: [DxfVersion; 6] =
        [DxfVersion::V2000, DxfVersion::V2004, DxfVersion::V2007, DxfVersion::V2010, DxfVersion::V2013, DxfVersion::V2018];

    /// The writer's version.
    pub fn writer(self) -> craft_dxf::Version {
        match self {
            DxfVersion::V2000 => craft_dxf::Version::R2000,
            DxfVersion::V2004 => craft_dxf::Version::R2004,
            DxfVersion::V2007 => craft_dxf::Version::R2007,
            DxfVersion::V2010 => craft_dxf::Version::R2010,
            DxfVersion::V2013 => craft_dxf::Version::R2013,
            DxfVersion::V2018 => craft_dxf::Version::R2018,
        }
    }

    /// The year, as the person says it: `2018`.
    pub fn words(self) -> &'static str {
        match self {
            DxfVersion::V2000 => "2000",
            DxfVersion::V2004 => "2004",
            DxfVersion::V2007 => "2007",
            DxfVersion::V2010 => "2010",
            DxfVersion::V2013 => "2013",
            DxfVersion::V2018 => "2018",
        }
    }
}

/// Export options.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Options {
    /// Wire and style colours kept; else everything in ink (colour 7).
    pub colour: bool,
    pub version: DxfVersion,
    /// Whether the drawing changed since the newest issue, so the title blocks show the pending marker; and the day the
    /// pages say they were exported.
    pub when: AsOf,
    /// Sheet text semi-bold as on screen, or in its family's regular face.
    pub text_weight: crate::styles::draw::TextWeight,
    /// The pages show Wire order, so the files do.
    pub wire_order: bool,
}

/// One DXF file made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DxfFile {
    /// Its file name (no folder).
    pub name: String,
    pub page: PageId,
    /// The sheet's number as the book shows it (a continuation sheet's own: `401`).
    pub number: String,
    /// Which sheet of the page (1-based; 1 for every page that is not a long generated page).
    pub sheet: usize,
    pub bytes: Vec<u8>,
}

/// The font file of a face of the sheet font, as a CAD reader looks it up: `Barlow Semi
/// Condensed` is `BarlowSemiCondensed-Regular.ttf`, `Barlow Semi Condensed Bold` (the face a machine
/// with the whole family installed draws bold with) `BarlowSemiCondensed-Bold.ttf`. `None` for
/// another family.
pub(super) fn sheet_font_file(font: &str) -> Option<String> {
    let family = ecad_model::palette::sheet_font::FAMILY;
    let font = font.trim();
    let head = font.get(..family.len()).filter(|h| h.eq_ignore_ascii_case(family))?;
    let rest = font.get(head.len()..).unwrap_or_default();
    if !rest.is_empty() && !rest.starts_with(' ') {
        return None;
    }
    // Each word starts upper-case, as the family's files are named (`SemiBold`, `Bold`).
    let face: String = rest.split_whitespace().flat_map(|w| w.chars().take(1).flat_map(char::to_uppercase).chain(w.chars().skip(1))).collect();
    let face = if face.is_empty() { "Regular".to_string() } else { face };
    Some(format!("{}-{face}.ttf", family.split_whitespace().collect::<String>()))
}

/// Layers that do not plot but stay, as every DXF has them: their content is written too.
const KEPT_NON_PLOTTING: &[&str] = &["0", "Defpoints"];

/// Make the projected `d` of `page` ready for a CAD reader, in place (see the module's semantics);
/// `colour` false puts everything in ink.
pub(crate) fn tidy(d: &mut Drawing, doc: &Document, page: PageId, colour: bool) {
    // What would not print is not written: the content of every layer that does not plot.
    let dropped: BTreeSet<String> =
        d.layers.iter().filter(|l| !l.plot && !KEPT_NON_PLOTTING.iter().any(|k| k.eq_ignore_ascii_case(&l.name))).map(|l| l.name.clone()).collect();
    let keep = |layer: &str| !dropped.contains(layer);
    // Symbols' blocks are named by their symbol.
    let mut taken: BTreeSet<String> =
        d.blocks.keys().filter(|n| crate::convert::definition_of_block(n).is_none()).map(|n| n.to_lowercase()).collect();
    let mut renamed: BTreeMap<String, String> = BTreeMap::new();
    for name in d.blocks.keys() {
        let Some(def) = crate::convert::definition_of_block(name).and_then(|id| doc.definitions().get(&id)) else { continue };
        let new = unique(&block_name(def.name.as_ref()), &mut taken);
        renamed.insert(name.clone(), new);
    }
    let rename = |kind: &mut EntityKind| {
        if let EntityKind::Insert(i) = kind
            && let Some(n) = renamed.get(&i.block)
        {
            i.block.clone_from(n);
        }
    };
    let old_blocks = std::mem::take(&mut *d.blocks);
    for (name, b) in old_blocks {
        let mut b = Arc::unwrap_or_clone(b);
        let mut store = EntityStore::new();
        for e in b.entities.iter().filter(|e| keep(&e.common.layer)) {
            let mut e = (**e).clone();
            rename(&mut e.kind);
            // Mono: a part's own colour is ink; ByBlock and ByLayer follow the insert and the layer.
            if !colour && matches!(e.common.color, Color::Index(_) | Color::True(_)) {
                e.common.color = Color::Index(7);
            }
            store.push(e);
        }
        b.entities = store;
        let name = renamed.get(&name).cloned().unwrap_or(name);
        b.name.clone_from(&name);
        d.blocks.insert(name, Arc::new(b));
    }
    let mut store = EntityStore::new();
    let written = |e: &Entity| keep(&e.common.layer) && !matches!(e.kind, EntityKind::Picture(_));
    for e in d.model.iter().filter(|e| written(e)) {
        let mut e = (**e).clone();
        rename(&mut e.kind);
        store.push(e);
    }
    d.model = store;
    // A device's group keeps only the members still written, and is picked as one: a moved device takes all its lines along.
    let model = &d.model;
    for g in &mut d.groups {
        g.members.retain(|h| model.get(*h).is_some());
        g.selectable = true;
    }
    d.groups.retain(|g| !g.members.is_empty());
    d.layers.retain(|l| !dropped.contains(&l.name));
    for l in d.layers.iter_mut() {
        l.on = true;
        l.frozen = false;
        l.locked = false;
        if !colour {
            l.color = Color::Index(7);
        }
    }
    // Units and the sheet.
    let unit = doc.settings().length_unit;
    let (insunits, measurement) = match unit {
        LengthUnit::Millimetre => (4, 1),
        LengthUnit::Inch => (1, 0),
    };
    d.header.set_i64("INSUNITS", insunits);
    d.header.set_i64("MEASUREMENT", measurement);
    let spec = ecad_model::document::sheet::sheet_of(doc, page);
    let k = ecad_model::document::sheet::unit_scale(unit);
    d.header.set("LIMMIN", HVal::Point(Vec3::ZERO));
    d.header.set("LIMMAX", HVal::Point(Vec3::new(f64::from(spec.width) * k, f64::from(spec.height) * k, 0.0)));
    d.header.set_i64("LWDISPLAY", 1);
}

/// Characters a DXF symbol name may not hold.
const NOT_IN_NAMES: &[char] = &['<', '>', '/', '\\', '"', ':', ';', '?', '*', '|', ',', '=', '`'];
/// Longest block name written.
const MAX_BLOCK_NAME: usize = 200;

/// A symbol's name as a DXF block name: the characters a name may not hold become `_` (so it
/// never starts with `*`, an anonymous block), and it is never empty.
fn block_name(symbol: &str) -> String {
    let mut s: String = symbol.chars().map(|c| if NOT_IN_NAMES.contains(&c) || c.is_control() { '_' } else { c }).take(MAX_BLOCK_NAME).collect();
    s = s.trim().to_string();
    if s.is_empty() {
        s.push_str("Symbol");
    }
    s
}

/// `name`, or `name (2)`, `name (3)`… the first not in `taken` (without case); taken from then on.
fn unique(name: &str, taken: &mut BTreeSet<String>) -> String {
    let mut out = name.to_string();
    let mut n = 2;
    while taken.contains(&out.to_lowercase()) {
        out = format!("{name} ({n})");
        n += 1;
    }
    taken.insert(out.to_lowercase());
    out
}

/// Names Windows keeps for devices; a file may not be named so, with any extension.
const RESERVED: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5",
    "LPT6", "LPT7", "LPT8", "LPT9",
];
/// Longest file name stem written, in characters.
pub const MAX_FILE_STEM: usize = 120;

/// The file name of the sheet numbered `number` titled `title` of `project`: `demo 01 Supply.dxf`,
/// `demo 401 Parts list.dxf`. Letters, digits, spaces, `-`, `_` and `.` are kept; brackets are
/// dropped; any other character becomes `_` (`Panel +CP1 (3D)` is `Panel _CP1 3D`); a run of `_`
/// or of spaces becomes one.
/// No trailing dot or space; a Windows device name gets a `_` after it (`CON_.1.dxf`); cut to
/// [`MAX_FILE_STEM`]. An empty part is left out.
pub fn file_name(project: &str, number: &str, title: &str) -> String {
    let stem = [project, number, title].iter().map(|t| t.trim()).filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
    let mut s = String::new();
    for c in stem.chars() {
        let c = match c {
            '(' | ')' | '[' | ']' | '{' | '}' => continue,
            c if c.is_alphanumeric() || matches!(c, '-' | '.') => c,
            c if c.is_whitespace() => ' ',
            _ => '_',
        };
        // One `_` or space in a row.
        if matches!(c, '_' | ' ') && s.ends_with(c) {
            continue;
        }
        s.push(c);
    }
    let mut s = cut(s.trim_start(), MAX_FILE_STEM);
    if s.is_empty() {
        s.push_str("page");
    }
    let base = s.split('.').next().unwrap_or_default().trim_end();
    if RESERVED.iter().any(|r| r.eq_ignore_ascii_case(base)) {
        s.insert(base.len(), '_');
    }
    format!("{}.dxf", cut(&s, MAX_FILE_STEM))
}

/// `numbers` with their leading digits zero-padded to the widest leading run among them, and at
/// least two: `1`, `2`, `10` are `01`, `02`, `10`; `1000`, `5a` are `1000`, `0005a`. A number that does
/// not start with a digit stays as it is. File names then sort in book order.
#[must_use]
pub fn padded_numbers(numbers: &[String]) -> Vec<String> {
    let lead = |n: &str| n.trim().chars().take_while(char::is_ascii_digit).count();
    let width = numbers.iter().map(|n| lead(n)).max().unwrap_or(0).max(2);
    numbers
        .iter()
        .map(|n| match lead(n) {
            0 => n.trim().to_string(),
            l => format!("{}{}", "0".repeat(width.saturating_sub(l)), n.trim()),
        })
        .collect()
}

/// `s` cut to at most `max` characters, with no trailing dot or space.
fn cut(s: &str, max: usize) -> String {
    let mut s: String = s.chars().take(max).collect();
    while s.ends_with(['.', ' ']) {
        s.pop();
    }
    s
}

/// `stem`, or `stem (2)`, `stem (3)`… the first not in `taken` (without case), each at most
/// [`MAX_FILE_STEM`] characters; taken from then on.
fn unique_stem(stem: &str, taken: &mut BTreeSet<String>) -> String {
    let mut out = stem.to_string();
    let mut n = 2;
    while taken.contains(&out.to_lowercase()) {
        let suffix = format!(" ({n})");
        out = format!("{}{suffix}", cut(stem, MAX_FILE_STEM.saturating_sub(suffix.chars().count())));
        n += 1;
    }
    taken.insert(out.to_lowercase());
    out
}

/// Export `pages` of `doc`: one DXF per page (per sheet of a long generated page), in book order,
/// in memory, each named by `project`, its padded sheet number and its title ([`file_name`]). A panel's pictures from 3D
/// come from `files` ([`crate::Project::images_for`]); a DXF holds no images.
/// `progress(done, total)` is called before each file; `false` stops with nothing made.
///
/// # Errors
/// No page, a page that cannot be projected, the writer's error, or stopped.
pub fn export(
    doc: &Document, project: &str, pages: &[PageId], files: &PictureFiles, fan: &BTreeSet<CableId>, tol: f64, reports: Option<&ReportModels>,
    o: Options, progress: &mut dyn FnMut(usize, usize) -> bool,
) -> Result<Vec<DxfFile>, ProjectError> {
    if pages.is_empty() {
        return Err(ProjectError::refused("No page matches."));
    }
    // A headless export names the sheet font as the window does.
    crate::styles::draw::register_sheet_font();
    let plan: Vec<(PageId, usize)> =
        pages.iter().flat_map(|p| (0..ecad_electrical::pages::generated::sheets_of(doc, *p, reports).max(1)).map(move |i| (*p, i))).collect();
    let book = ecad_model::document::book::Book::of(doc);
    let numbers: Vec<String> = plan
        .iter()
        .map(|(page, sheet)| {
            ecad_electrical::pages::generated::sheet_numbers(doc, &book, *page, reports)
                .get(*sheet)
                .cloned()
                .unwrap_or_else(|| book.number(doc, *page))
        })
        .collect();
    let padded = padded_numbers(&numbers);
    let mut out = Vec::new();
    let mut taken = BTreeSet::new();
    for (n, ((page, sheet), (number, shown))) in plan.iter().zip(numbers.into_iter().zip(padded)).enumerate() {
        if !progress(n, plan.len()) {
            return Err(ProjectError::refused("Export stopped; nothing written."));
        }
        let parts = crate::pages::generated::shown_parts(doc, *page, reports, o.when, *sheet);
        let (mut d, _) = super::printbook::printed_page(doc, *page, files, fan, tol, &parts, reports, o.colour, o.wire_order)?;
        tidy(&mut d, doc, *page, o.colour);
        if o.text_weight == crate::styles::draw::TextWeight::Regular {
            crate::styles::draw::plain_text(&mut d, doc);
        }
        let bytes = super::dxf_file::write(&d, o.version.writer())?;
        let title = doc.pages().get(page).map(|p| p.title.to_string()).unwrap_or_default();
        let name = file_name(project, &shown, &title);
        let name = format!("{}.dxf", unique_stem(name.trim_end_matches(".dxf"), &mut taken));
        out.push(DxfFile { name, page: *page, number, sheet: sheet + 1, bytes });
    }
    Ok(out)
}

/// Write `files` into `folder` (made if missing), replacing files of the same names. Every file to
/// be replaced is checked first: a folder in its place, a file another program holds open or a
/// read-only file refuses the export with nothing written. Then each is written beside its place
/// and moved there only once all are written, so a file that cannot be written leaves the folder
/// as it was. Only a move that fails after others succeeded (a file opened between the check and
/// the move) leaves the files before it replaced. Returns the paths written, in order.
///
/// # Errors
/// The file system's error, in words, naming the file.
pub fn write_all(folder: &str, files: &[DxfFile]) -> Result<Vec<String>, ProjectError> {
    let dir = std::path::Path::new(folder);
    disk::create_dir_all(dir).map_err(|e| ProjectError::refused(format!("{folder}: {e}")))?;
    // A folder in a file's place cannot be replaced: refuse before writing anything.
    if let Some(f) = files.iter().find(|f| disk::is_folder(&dir.join(&f.name))) {
        return Err(ProjectError::refused(format!("{}: a folder of that name is in the way", dir.join(&f.name).display())));
    }
    for f in files {
        let target = dir.join(&f.name);
        disk::check_replaceable(&target).map_err(|e| ProjectError::refused(format!("{}: cannot be replaced ({e})", target.display())))?;
    }
    let mut staged: Vec<(std::path::PathBuf, std::path::PathBuf)> = Vec::new();
    let undo = |staged: &[(std::path::PathBuf, std::path::PathBuf)]| {
        for (tmp, _) in staged {
            let _ = disk::remove_file(tmp);
        }
    };
    for f in files {
        let target = dir.join(&f.name);
        let tmp = disk::temp_path(&target);
        if let Err(e) = disk::write_new_file(&tmp, &f.bytes) {
            undo(&staged);
            return Err(ProjectError::refused(format!("{}: {e}", target.display())));
        }
        staged.push((tmp, target));
    }
    let mut written = Vec::new();
    for (i, (tmp, target)) in staged.iter().enumerate() {
        if let Err(e) = disk::replace(tmp, target) {
            undo(staged.get(i..).unwrap_or_default());
            return Err(ProjectError::refused(format!("{}: {e}", target.display())));
        }
        written.push(target.to_string_lossy().into_owned());
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_names_keep_the_symbol_and_lose_what_dxf_refuses() {
        assert_eq!(block_name("NO contact"), "NO contact");
        assert_eq!(block_name("a/b:c"), "a_b_c");
        assert_eq!(block_name("*x"), "_x", "never an anonymous block");
        assert_eq!(block_name("  "), "Symbol");
    }

    #[test]
    fn the_sheet_fonts_faces_name_their_files() {
        assert_eq!(sheet_font_file("Barlow Semi Condensed").as_deref(), Some("BarlowSemiCondensed-Regular.ttf"));
        assert_eq!(sheet_font_file("Barlow Semi Condensed SemiBold").as_deref(), Some("BarlowSemiCondensed-SemiBold.ttf"));
        assert_eq!(sheet_font_file("barlow semi condensed bold").as_deref(), Some("BarlowSemiCondensed-Bold.ttf"));
        assert_eq!(sheet_font_file("Barlow Semi CondensedX"), None);
        assert_eq!(sheet_font_file("Arial"), None);
    }

    #[test]
    fn unique_file_stems_stay_within_the_cut() {
        let mut taken = BTreeSet::new();
        let long = "x".repeat(MAX_FILE_STEM);
        assert_eq!(unique_stem(&long, &mut taken), long);
        let second = unique_stem(&long, &mut taken);
        assert_eq!(second.chars().count(), MAX_FILE_STEM);
        assert!(second.ends_with(" (2)"), "{second}");
    }

    #[test]
    fn unique_names_count_from_two_without_case() {
        let mut taken = BTreeSet::new();
        assert_eq!(unique("Coil", &mut taken), "Coil");
        assert_eq!(unique("coil", &mut taken), "coil (2)");
        assert_eq!(unique("Coil", &mut taken), "Coil (3)");
    }
}
