//! DXF export: each page in scope as a DXF file, through CADCraft's DXF writer. ECAD writes no
//! DXF itself.
//!
//! # Semantics
//! - A page is projected as the Print Book prints it ([`super::printbook::printed_page`]): frame,
//!   title block, derived texts, cable views and generated content, with the print's colour rule
//!   (colour: wire and style colours, the rest ink; mono: all ink).
//! - One file per page; a generated page that runs onto several sheets gives one file per sheet,
//!   each as the page window shows that sheet. The sheet's lower-left corner is the origin and the
//!   drawing is at 1:1 in the project's length unit, all in model space.
//! - Before writing, the drawing is made ready for a CAD reader ([`tidy`]): what would not print
//!   (connection point marks) is left out, in blocks too, with its layers; every layer is on and
//!   unlocked; a symbol's block is named by its symbol; text styles name font files; the header
//!   says the units and the sheet's limits.
//! - Files are named `<sheet number> <page title>.dxf` ([`file_name`]; a continuation sheet has
//!   its own number), made safe on Windows and
//!   Linux and unique within one export.
//! - Writing is all or nothing as far as the file system allows ([`write_all`]): every file is
//!   built, then written beside its place, then moved into place. Exporting reads the project and
//!   records nothing.
//!
//! Excluded: DWG, binary DXF, paper-space layouts, block attributes, an exploded choice and
//! embedding fonts. A DXF holds a drawing, not a project: no devices, connections or ids.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use cadcraft_engine::doc::{Drawing, EntityKind, EntityStore, HVal};
use cadcraft_engine::geom::Vec3;
use ecad_model::{CableId, Document, LengthUnit, PageId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ProjectError;
use ecad_electrical::reports::kept::ReportModels;
use ecad_store::disk;

/// A DXF version the writer offers.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DxfVersion {
    /// DXF 2000 (AC1015): read by the oldest programs; text in one code page.
    #[serde(rename = "2000")]
    V2000,
    /// DXF 2004 (AC1018); text in one code page.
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
    pub fn writer(self) -> cadcraft_io::Version {
        match self {
            DxfVersion::V2000 => cadcraft_io::Version::R2000,
            DxfVersion::V2004 => cadcraft_io::Version::R2004,
            DxfVersion::V2007 => cadcraft_io::Version::R2007,
            DxfVersion::V2010 => cadcraft_io::Version::R2010,
            DxfVersion::V2013 => cadcraft_io::Version::R2013,
            DxfVersion::V2018 => cadcraft_io::Version::R2018,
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

    /// Whether text is UTF-8 (2007 and later); before, it is in one code page.
    pub fn utf8(self) -> bool {
        !matches!(self, DxfVersion::V2000 | DxfVersion::V2004)
    }
}

/// Export options.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Options {
    /// Wire and style colours kept; else everything in ink.
    pub colour: bool,
    pub version: DxfVersion,
    /// The drawing changed since the newest issue: the title blocks show the pending marker.
    pub pending: bool,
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

/// What an export made.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Exported {
    pub files: Vec<DxfFile>,
    /// What the export noted, in words (characters a pre-2007 file cannot hold).
    pub notes: Vec<String>,
}

/// The sheet font's faces and their font files, as a CAD reader looks them up.
fn sheet_font_files() -> [(String, &'static str); 2] {
    let family = ecad_model::palette::sheet_font::FAMILY;
    [(family.to_string(), "BarlowSemiCondensed-Regular.ttf"), (format!("{family} SemiBold"), "BarlowSemiCondensed-SemiBold.ttf")]
}

/// Layers that do not plot but stay, as every DXF has them: their content is written too.
const KEPT_NON_PLOTTING: &[&str] = &["0", "Defpoints"];

/// Make the projected `d` of `page` ready for a CAD reader, in place (see the module's semantics).
pub(crate) fn tidy(d: &mut Drawing, doc: &Document, page: PageId) {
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
            store.push(e);
        }
        b.entities = store;
        let name = renamed.get(&name).cloned().unwrap_or(name);
        b.name.clone_from(&name);
        d.blocks.insert(name, Arc::new(b));
    }
    let mut store = EntityStore::new();
    for e in d.model.iter().filter(|e| keep(&e.common.layer)) {
        let mut e = (**e).clone();
        rename(&mut e.kind);
        store.push(e);
    }
    d.model = store;
    // A device's group keeps only the members still written.
    let model = &d.model;
    for g in &mut d.groups {
        g.members.retain(|h| model.get(*h).is_some());
    }
    d.groups.retain(|g| !g.members.is_empty());
    d.layers.retain(|l| !dropped.contains(&l.name));
    for l in d.layers.iter_mut() {
        l.on = true;
        l.frozen = false;
        l.locked = false;
    }
    // Text styles name font files: the sheet font's own, and a Linux font's Windows one.
    let files = sheet_font_files();
    for s in &mut d.text_styles {
        if let Some((_, file)) = files.iter().find(|(face, _)| face.eq_ignore_ascii_case(&s.font)) {
            s.font = (*file).to_string();
        }
    }
    d.portable_fonts = true;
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

/// The file name of the sheet numbered `number` titled `title`: `100 Supply.dxf`, `401 Parts
/// list.dxf` (a continuation sheet has its own number). Characters a file name may not hold on Windows or Linux become `_`;
/// no trailing dot or space; a Windows device name gets a `_`; cut to [`MAX_FILE_STEM`].
pub fn file_name(number: &str, title: &str) -> String {
    let stem = if title.trim().is_empty() { number.trim().to_string() } else { format!("{} {}", number.trim(), title.trim()) };
    let mut s: String = stem
        .chars()
        .map(|c| if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() { '_' } else { c })
        .take(MAX_FILE_STEM)
        .collect();
    while s.ends_with(['.', ' ']) {
        s.pop();
    }
    if s.is_empty() {
        s.push_str("page");
    }
    let base = s.split('.').next().unwrap_or_default().trim_end();
    if RESERVED.iter().any(|r| r.eq_ignore_ascii_case(base)) {
        s.push('_');
    }
    format!("{s}.dxf")
}

/// How many texts of `d` (model space and blocks) hold a character a pre-2007 file cannot: one
/// beyond Latin-1, which the writer's code page does not have.
fn texts_beyond_code_page(d: &Drawing) -> usize {
    let wide = |kind: &EntityKind| matches!(kind, EntityKind::Text(t) if t.value.chars().any(|c| u32::from(c) > 0xFF));
    d.model.iter().filter(|e| wide(&e.kind)).count() + d.blocks.values().flat_map(|b| b.entities.iter()).filter(|e| wide(&e.kind)).count()
}

/// Export `pages` of `doc`: one DXF per page (per sheet of a long generated page), in book order,
/// in memory. `progress(done, total)` is called before each file; `false` stops with nothing made.
///
/// # Errors
/// No page, a page that cannot be projected, the writer's error, or stopped.
pub fn export(
    doc: &Document, pages: &[PageId], fan: &BTreeSet<CableId>, tol: f64, reports: Option<&ReportModels>, o: Options,
    progress: &mut dyn FnMut(usize, usize) -> bool,
) -> Result<Exported, ProjectError> {
    if pages.is_empty() {
        return Err(ProjectError::refused("No page matches."));
    }
    // A headless export names the sheet font as the window does.
    crate::styles::draw::register_sheet_font();
    let plan: Vec<(PageId, usize)> =
        pages.iter().flat_map(|p| (0..ecad_electrical::pages::generated::sheets_of(doc, *p, reports).max(1)).map(move |i| (*p, i))).collect();
    let book = ecad_model::document::book::Book::of(doc);
    let mut out = Exported::default();
    let mut taken = BTreeSet::new();
    let mut wide = 0;
    for (n, (page, sheet)) in plan.iter().enumerate() {
        if !progress(n, plan.len()) {
            return Err(ProjectError::refused("Export stopped; nothing written."));
        }
        let parts = crate::pages::generated::shown_parts(doc, *page, reports, o.pending, *sheet);
        let mut d = super::printbook::printed_page(doc, *page, fan, tol, &parts, o.colour)?;
        tidy(&mut d, doc, *page);
        if !o.version.utf8() {
            wide += texts_beyond_code_page(&d);
        }
        let bytes = cadcraft_io::write_with(&d, "page.dxf", &cadcraft_io::SaveOptions { version: Some(o.version.writer()), binary: false })
            .map_err(|e| ProjectError::refused(e.to_string()))?;
        let number = ecad_electrical::pages::generated::sheet_numbers(doc, &book, *page, reports)
            .get(*sheet)
            .cloned()
            .unwrap_or_else(|| book.number(doc, *page));
        let title = doc.pages().get(page).map(|p| p.title.to_string()).unwrap_or_default();
        let name = file_name(&number, &title);
        let stem = name.trim_end_matches(".dxf");
        let name = format!("{}.dxf", unique(stem, &mut taken));
        out.files.push(DxfFile { name, page: *page, number, sheet: sheet + 1, bytes });
    }
    if wide > 0 {
        out.notes.push(format!(
            "{wide} {} characters DXF {} cannot hold; they are replaced. DXF 2007 or later keeps them.",
            if wide == 1 { "text has" } else { "texts have" },
            o.version.words()
        ));
    }
    Ok(out)
}

/// Write `files` into `folder` (made if missing), replacing files of the same names. Each is first
/// written beside its place and moved there only once all are written, so a file that cannot be
/// written leaves the folder as it was; only a move that fails after others succeeded (the file
/// system changing meanwhile) leaves some files replaced. Returns the paths written, in order.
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
    fn unique_names_count_from_two_without_case() {
        let mut taken = BTreeSet::new();
        assert_eq!(unique("Coil", &mut taken), "Coil");
        assert_eq!(unique("coil", &mut taken), "coil (2)");
        assert_eq!(unique("Coil", &mut taken), "Coil (3)");
    }
}
