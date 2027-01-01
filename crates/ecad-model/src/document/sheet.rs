//! Sheets: the size and grid of a page's frame, and where a point lies
//! on that grid.
//!
//! # Semantics
//! - A [`SheetSpec`] is stored in whole millimetres whatever the project's length unit; drawing
//!   geometry divides by 25.4 in an inch project ([`unit_scale`]).
//! - The model origin is the **page's bottom-left corner**, the paper edge: the paper runs from (0, 0) to
//!   (W, H); the frame from (10, 10) to (W − 10, H − 7).
//!   Nothing assumes a title block or a bottom margin of any width.
//! - The grid's zones span the **whole frame**, title-block area included: columns run left to
//!   right from the frame's left edge, **row 1 is the top row**, counted down from the frame's top
//!   edge. A point outside the frame is clamped to the nearest column and row.
//! - By default the columns are **numbered** across the top and the rows **lettered** down the
//!   sides ("zones A–F × 1–8"). A spec may say otherwise.
//! - The project's sheet is [`crate::ProjectSettings::sheet`]; a page may override it with its
//!   `sheet` property ([`SHEET_KEY`]), a text spec ([`SheetSpec::parse`]).
//!
//! This module only computes; it stores nothing and draws nothing (the drawing is
//! `ecad-engine`'s).

use serde::{Deserialize, Serialize};

use crate::naming::id::PageId;
use crate::objects::styles::{StyleCatalogue, StyleLayer, StyleRef};
use crate::{Document, LengthUnit};

/// The page property holding a page's own sheet spec (text, [`SheetSpec::parse`]).
pub const SHEET_KEY: &str = "sheet";

/// Margins in millimetres: left, right and bottom.
pub const MARGIN_MM: f64 = 10.0;
/// The top margin, in millimetres, where the column labels sit.
pub(crate) const TOP_MARGIN_MM: f64 = 7.0;
/// Height of the title block under the drawing area, in millimetres.
pub const TITLE_BLOCK_MM: f64 = 40.0;

/// Smallest and largest sheet: a smaller one cannot hold the title block.
pub const MIN_WIDTH_MM: u32 = 210;
pub const MAX_WIDTH_MM: u32 = 2400;
pub const MIN_HEIGHT_MM: u32 = 210;
pub const MAX_HEIGHT_MM: u32 = 2400;
/// Most columns or rows of a grid (one letter each).
pub const MAX_GRID: u32 = 26;

/// How a grid's columns or rows are labelled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum GridLabels {
    /// `A`, `B`, … `Z`.
    #[default]
    Letters,
    /// `1`, `2`, …
    Numbers,
}

impl GridLabels {
    /// The label of the 1-based column or row `n`.
    pub fn label(self, n: u32) -> String {
        match self {
            GridLabels::Numbers => n.to_string(),
            GridLabels::Letters => letters(n),
        }
    }

    fn word(self) -> &'static str {
        match self {
            GridLabels::Letters => "letters",
            GridLabels::Numbers => "numbers",
        }
    }
}

/// `1 → A`, `26 → Z`, `27 → AA` (0 gives an empty string).
fn letters(mut n: u32) -> String {
    let mut out = Vec::new();
    while n > 0 {
        let rem = (n - 1) % 26;
        out.push(char::from(b'A' + rem as u8));
        n = (n - 1) / 26;
    }
    out.iter().rev().collect()
}

/// A sheet: its paper size in whole millimetres and its grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetSpec {
    pub width: u32,
    pub height: u32,
    pub columns: u32,
    pub rows: u32,
    pub column_labels: GridLabels,
    pub row_labels: GridLabels,
}

/// The preset sheets with their default grids: name, width, height, columns, rows. Each size is landscape, then portrait.
/// The US sizes are in whole millimetres too; [`paper_mm`] has their paper.
pub const PRESETS: [(&str, u32, u32, u32, u32); 22] = [
    ("A4", 297, 210, 6, 4),
    ("A4 portrait", 210, 297, 4, 6),
    ("A3", 420, 297, 8, 6),
    ("A3 portrait", 297, 420, 6, 8),
    ("A2", 594, 420, 12, 8),
    ("A2 portrait", 420, 594, 8, 12),
    ("A1", 841, 594, 16, 12),
    ("A1 portrait", 594, 841, 12, 16),
    ("A0", 1189, 841, 24, 16),
    ("A0 portrait", 841, 1189, 16, 24),
    ("Letter", 279, 216, 6, 4),
    ("Letter portrait", 216, 279, 4, 6),
    ("Legal", 356, 216, 8, 4),
    ("Legal portrait", 216, 356, 4, 8),
    ("Tabloid", 432, 279, 8, 6),
    ("Tabloid portrait", 279, 432, 6, 8),
    ("ANSI C", 559, 432, 12, 8),
    ("ANSI C portrait", 432, 559, 8, 12),
    ("ANSI D", 864, 559, 16, 12),
    ("ANSI D portrait", 559, 864, 12, 16),
    ("ANSI E", 1118, 864, 24, 16),
    ("ANSI E portrait", 864, 1118, 16, 24),
];
/// What a preset turned upright ends in.
const PORTRAIT: &str = " portrait";
/// The US sizes as ANSI names them too.
const ALSO: [(&str, &str); 2] = [("ansi a", "letter"), ("ansi b", "tabloid")];

/// The papers a sheet prints on, smallest first: name, long side and short side in millimetres.
const PAPERS: [(&str, f64, f64); 11] = [
    ("A4", 297.0, 210.0),
    ("A3", 420.0, 297.0),
    ("A2", 594.0, 420.0),
    ("A1", 841.0, 594.0),
    ("A0", 1189.0, 841.0),
    ("Letter", 279.4, 215.9),
    ("Legal", 355.6, 215.9),
    ("Tabloid", 431.8, 279.4),
    ("ANSI C", 558.8, 431.8),
    ("ANSI D", 863.6, 558.8),
    ("ANSI E", 1117.6, 863.6),
];

/// How much a sheet's side in whole millimetres may differ from its paper's.
const PAPER_SLACK_MM: f64 = 0.5;

/// The long and short side of paper `name`, in millimetres; none for a name [`paper_for`] does not give.
pub fn paper_mm(name: &str) -> (f64, f64) {
    PAPERS.iter().find(|p| p.0 == name).map_or((0.0, 0.0), |p| (p.1, p.2))
}

/// The size paper `name` has in a print job: its name in the standard every print system reads (PWG 5101.1); that of A4 for a name
/// [`paper_for`] does not give.
pub fn paper_media(name: &str) -> &'static str {
    match name {
        "A3" => "iso_a3_297x420mm",
        "A2" => "iso_a2_420x594mm",
        "A1" => "iso_a1_594x841mm",
        "A0" => "iso_a0_841x1189mm",
        "Letter" => "na_letter_8.5x11in",
        "Legal" => "na_legal_8.5x14in",
        "Tabloid" => "na_ledger_11x17in",
        "ANSI C" => "na_c_17x22in",
        "ANSI D" => "na_d_22x34in",
        "ANSI E" => "na_e_34x44in",
        _ => "iso_a4_210x297mm",
    }
}

/// The paper a `w` x `h` mm sheet prints on, whether it is that size, and landscape: the paper of its own size, else the
/// smallest ISO A paper that holds it.
pub fn paper_for(w: f64, h: f64) -> (&'static str, bool, bool) {
    let (long, short) = (w.max(h), w.min(h));
    let near = |a: f64, b: f64| (a - b).abs() <= PAPER_SLACK_MM;
    if let Some(p) = PAPERS.iter().find(|p| near(long, p.1) && near(short, p.2)) {
        return (p.0, true, w >= h);
    }
    let holds = |p: &&(&'static str, f64, f64)| p.0.starts_with('A') && !p.0.starts_with("ANSI") && long <= p.1 && short <= p.2;
    (PAPERS.iter().find(holds).map_or("A0", |p| p.0), false, w >= h)
}

impl Default for SheetSpec {
    /// A3 landscape, columns `1`–`8` across the top, rows `A`–`F` down the sides ("zones A–F × 1–8").
    fn default() -> Self {
        SheetSpec { width: 420, height: 297, columns: 8, rows: 6, column_labels: GridLabels::Numbers, row_labels: GridLabels::Letters }
    }
}

/// The refusal for a spec that cannot be read, in words.
pub fn unknown_sheet(text: &str) -> String {
    crate::ParseError::UnknownSheet(text.to_string()).to_string()
}

impl SheetSpec {
    /// The preset `name` (`A3`, `A4 portrait`, `ANSI C`, any case) with its default grid.
    pub fn preset(name: &str) -> Option<SheetSpec> {
        PRESETS.iter().find(|p| p.0.eq_ignore_ascii_case(name)).map(|&(_, width, height, columns, rows)| SheetSpec {
            width,
            height,
            columns,
            rows,
            ..SheetSpec::default()
        })
    }

    /// The preset name of this paper size, if it is one: `A3`, `A4 portrait`.
    pub fn preset_name(&self) -> Option<&'static str> {
        PRESETS.iter().find(|p| p.1 == self.width && p.2 == self.height).map(|p| p.0)
    }

    /// Its size's name without which way up it is, as a title block prints it: `A4`, else `594×420`.
    pub fn size_name(&self) -> String {
        self.preset_name().map_or_else(|| format!("{}×{}", self.width, self.height), |n| n.strip_suffix(PORTRAIT).unwrap_or(n).to_string())
    }

    /// Whether it is higher than wide.
    pub fn is_portrait(&self) -> bool {
        self.height > self.width
    }

    /// The same sheet turned upright, or back: its size and its grid.
    #[must_use]
    pub fn turned(self) -> SheetSpec {
        SheetSpec { width: self.height, height: self.width, columns: self.rows, rows: self.columns, ..self }
    }

    /// Whether the size and grid are within the limits of a sheet (`MIN_WIDTH_MM` to `MAX_HEIGHT_MM`).
    ///
    /// # Errors
    /// The limit broken, in words.
    pub fn check(&self) -> Result<(), crate::ParseError> {
        if !(MIN_WIDTH_MM..=MAX_WIDTH_MM).contains(&self.width) {
            return Err(crate::ParseError::invalid(crate::Parsed::Sheet, format!("The width must be {MIN_WIDTH_MM} to {MAX_WIDTH_MM} mm.")));
        }
        if !(MIN_HEIGHT_MM..=MAX_HEIGHT_MM).contains(&self.height) {
            return Err(crate::ParseError::invalid(crate::Parsed::Sheet, format!("The height must be {MIN_HEIGHT_MM} to {MAX_HEIGHT_MM} mm.")));
        }
        if !(1..=MAX_GRID).contains(&self.columns) || !(1..=MAX_GRID).contains(&self.rows) {
            return Err(crate::ParseError::invalid(crate::Parsed::Sheet, format!("Columns and rows must be 1 to {MAX_GRID}.")));
        }
        Ok(())
    }

    /// Read a text spec: a preset (`A3`, `Letter`, `ANSI C`), landscape unless `portrait` follows, or a size (`594x420`);
    /// then optionally a grid (`12x8`), then optionally the column and row labels (`letters`/`numbers`, in that order).
    /// Words are separated by spaces; `×` may stand for `x`; case does not matter.
    ///
    /// # Errors
    /// [`ParseError::UnknownSheet`](crate::ParseError::UnknownSheet) for text that does not read so;
    /// [`ParseError::Invalid`](crate::ParseError::Invalid) for a size or grid out of range.
    pub fn parse(text: &str) -> Result<SheetSpec, crate::ParseError> {
        let bad = || crate::ParseError::UnknownSheet(text.trim().to_string());
        let lower = text.trim().to_ascii_lowercase().replace('×', "x");
        let mut words = lower.split_whitespace().peekable();
        let mut first = words.next().ok_or_else(bad)?.to_string();
        if first == "ansi" {
            first = format!("{first} {}", words.next().ok_or_else(bad)?);
        }
        let first = ALSO.iter().find(|(also, _)| *also == first).map_or(first.as_str(), |(_, name)| *name);
        let mut spec = match SheetSpec::preset(first) {
            Some(s) => match words.next_if(|w| matches!(*w, "portrait" | "landscape")) {
                Some("portrait") => s.turned(),
                _ => s,
            },
            None => {
                let (w, h) = pair(first).ok_or_else(bad)?;
                let mut s = SheetSpec { width: w, height: h, ..SheetSpec::default() };
                // A custom size keeps the default grid unless a preset of that size has another.
                if let Some(p) = PRESETS.iter().find(|p| p.1 == w && p.2 == h) {
                    (s.columns, s.rows) = (p.3, p.4);
                }
                s
            }
        };
        let mut labels = Vec::new();
        for w in words {
            if let Some((c, r)) = pair(w) {
                if !labels.is_empty() {
                    return Err(bad());
                }
                (spec.columns, spec.rows) = (c, r);
            } else {
                labels.push(match w {
                    "letters" => GridLabels::Letters,
                    "numbers" => GridLabels::Numbers,
                    _ => return Err(bad()),
                });
            }
        }
        match labels.as_slice() {
            [] => {}
            [c] => spec.column_labels = *c,
            [c, r] => (spec.column_labels, spec.row_labels) = (*c, *r),
            _ => return Err(bad()),
        }
        spec.check()?;
        Ok(spec)
    }

    /// The shortest text [`SheetSpec::parse`] reads back as this spec: `A3`, `A3 10x6`,
    /// `594x420 12x8 letters numbers`.
    pub fn text(&self) -> String {
        let preset = PRESETS.iter().find(|p| p.1 == self.width && p.2 == self.height);
        let mut out = match preset {
            Some(p) => p.0.to_string(),
            None => format!("{}x{}", self.width, self.height),
        };
        let (dc, dr) = preset.map_or((8, 6), |p| (p.3, p.4));
        if (self.columns, self.rows) != (dc, dr) {
            out.push_str(&format!(" {}x{}", self.columns, self.rows));
        }
        let d = SheetSpec::default();
        if (self.column_labels, self.row_labels) != (d.column_labels, d.row_labels) {
            out.push_str(&format!(" {} {}", self.column_labels.word(), self.row_labels.word()));
        }
        out
    }

    /// `A3, 8×6` (or `594×420, 12×8`): how the Properties panel names a sheet.
    pub fn summary(&self) -> String {
        let size = self.preset_name().map_or_else(|| format!("{}×{}", self.width, self.height), str::to_string);
        format!("{size}, {}×{}", self.columns, self.rows)
    }
}

/// `594x420` → (594, 420).
fn pair(w: &str) -> Option<(u32, u32)> {
    let (a, b) = w.split_once('x')?;
    Some((a.parse().ok()?, b.parse().ok()?))
}

/// Millimetres to the project's length unit.
pub fn unit_scale(unit: LengthUnit) -> f64 {
    match unit {
        LengthUnit::Millimetre => 1.0,
        LengthUnit::Inch => 1.0 / 25.4,
    }
}

/// The sheet `page` is drawn on: its frame's sheet when the frame
/// sets one, else its own `sheet` property when that reads, else the project's.
///
/// The one place a page's sheet is decided, so the frame, the references, the Devices tab and the
/// Properties panel always agree: the frame's `sheet` field ([`frame_sheet`]), else the page's own
/// spec when it reads and is within the limits ([`SheetSpec::check`]), else the project's when
/// that is within them (a hostile file may hold any numbers), else the default A3.
pub fn sheet_of(doc: &Document, page: PageId) -> SheetSpec {
    frame_sheet(doc, page).unwrap_or_else(|| own_sheet(doc, page))
}

/// The choice key of a page's frame style (`ecad-engine`'s `print.frame.style`).
pub const FRAME_STYLE_KEY: &str = "print.frame.style";
/// The frame style catalogue.
pub const FRAME_CATALOGUE: StyleCatalogue = StyleCatalogue::Frame;
/// The built-in frame style's word.
pub(crate) const BUILTIN_FRAME: &str = "sheet";
/// The built-in frames that have a paper of their own, smallest first: the word of each, and the sheet it is drawn for.
/// The other built-in one ([`FRAME_CATALOGUE`]'s first) takes the page's.
pub const SIZED_FRAMES: [(&str, &str); 3] = [("sheet_a4", "A4"), ("sheet_a3", "A3"), ("sheet_a2", "A2")];

/// The sheet a built-in frame has of its own.
fn sized_frame(id: &StyleRef) -> Option<&'static str> {
    let StyleRef::Builtin(word) = id else { return None };
    SIZED_FRAMES.iter().find(|(id, _)| id == word).map(|(_, sheet)| *sheet)
}

/// The frame field holding the sheet a frame is drawn for.
pub const FRAME_SHEET_FIELD: &str = "sheet";
/// Largest margin, in millimetres.
pub const MAX_MARGIN_MM: f64 = 50.0;

/// Whether `id` names a frame style in `doc`: the built-in, or a record of the project or the
/// standard (within [`crate::objects::styles::MAX_STYLES_PER_CATALOGUE`]).
pub fn frame_exists(doc: &Document, id: &StyleRef) -> bool {
    matches!(id, StyleRef::Builtin(w) if w == BUILTIN_FRAME)
        || sized_frame(id).is_some()
        || crate::objects::styles::bounded_record(doc, StyleLayer::Project, FRAME_CATALOGUE, id).is_some()
        || crate::objects::styles::bounded_record(doc, StyleLayer::Standard, FRAME_CATALOGUE, id).is_some()
}

// --- Page-type steps: the page type's sheet, frame,
// title block and zones, read from stored records only ([`page_type_of`]); every resolver below
// asks them.

/// `page`'s page type, when the page exists.
fn type_of_page(doc: &Document, page: PageId) -> Option<StyleRef> {
    doc.pages.get(&page).map(|p| page_type_of(doc, p))
}

/// Page type `id`'s value read by `get`: the project's record, else the standard's.
fn type_value<T>(doc: &Document, id: &StyleRef, get: impl Fn(&crate::objects::styles::PageType) -> Option<T>) -> Option<T> {
    [StyleLayer::Project, StyleLayer::Standard].into_iter().find_map(|l| type_record(doc, l, id).and_then(|r| r.body.page()).and_then(&get))
}

/// The sheet `page`'s page type sets: [`type_sheet`].
pub fn page_type_sheet(doc: &Document, page: PageId) -> Option<SheetSpec> {
    type_sheet(doc, &type_of_page(doc, page)?)
}

/// The frame style `page`'s page type names (its `frame` field), when it names an existing one.
pub fn page_type_frame(doc: &Document, page: PageId) -> Option<StyleRef> {
    let id = type_of_page(doc, page)?;
    match type_value(doc, &id, |t| t.frame.clone())? {
        crate::objects::styles::page::TypeFrame::Style(f) => Some(f).filter(|f| frame_exists(doc, f)),
        crate::objects::styles::page::TypeFrame::Project => None,
    }
}

/// The frame style whose title block `page`'s page type borrows (its `title_block` field, a frame
/// style ID), when it names an existing one.
pub fn page_type_title_block(doc: &Document, page: PageId) -> Option<StyleRef> {
    let id = type_of_page(doc, page)?;
    match type_value(doc, &id, |t| t.title_block.clone())? {
        crate::objects::styles::page::TypeBlock::Style(f) => Some(f).filter(|f| frame_exists(doc, f)),
        crate::objects::styles::page::TypeBlock::Frame => None,
    }
}

/// The built-in page types that draw no zones.
const ZONELESS_TYPES: [&str; 3] = ["front", "report", "plain"];
/// The built-in page type with checks and references off.
pub(crate) const PLAIN_TYPE: &str = "plain";

/// Whether page type `id` has **Checks and references** on: its record's
/// `checks` field, else the built-in's (Plain off, the others on).
pub fn type_checks(doc: &Document, id: &StyleRef) -> bool {
    type_value(doc, id, |t| t.checks).unwrap_or_else(|| !matches!(id, StyleRef::Builtin(w) if w == PLAIN_TYPE))
}

/// Whether `page` takes part in checks, cross-references and numbering (its page type's
/// [`type_checks`]). A page that does not exist does.
pub fn page_checks(doc: &Document, page: PageId) -> bool {
    type_of_page(doc, page).is_none_or(|id| type_checks(doc, &id))
}

/// The pages whose type has checks and references off: one pass over the pages.
pub fn checks_off_pages(doc: &Document) -> std::collections::BTreeSet<PageId> {
    doc.pages.iter().filter(|(_, p)| !type_checks(doc, &page_type_of(doc, p))).map(|(id, _)| *id).collect()
}

/// Whether `page`'s page type shows zones (its `zones` field): its record's `on`/`off`, else the
/// built-in's (Front sheet, Report and Plain off; the others on). `None` only for a page
/// that does not exist.
pub fn page_type_zones(doc: &Document, page: PageId) -> Option<bool> {
    let id = type_of_page(doc, page)?;
    Some(type_value(doc, &id, |t| t.zones).unwrap_or_else(|| !matches!(&id, StyleRef::Builtin(w) if ZONELESS_TYPES.contains(&w.as_str()))))
}

/// The page property naming a frame style whose title
/// block the page borrows (the border stays its frame's).
pub(crate) const TITLE_BLOCK_KEY: &str = "title_block";

/// The frame style `page` uses: the page's own `print.frame.style`, else its
/// page type's frame, else the project's, else the standard's, else the built-in, each only when
/// it names a frame style that exists. The one frame resolver: `ecad-engine` asks it too.
pub fn frame_style(doc: &Document, page: PageId) -> StyleRef {
    let pick = |v: Option<&String>| v.and_then(|t| StyleRef::parse(t)).filter(|id| frame_exists(doc, id));
    pick(doc.pages.get(&page).and_then(|p| p.display.get(FRAME_STYLE_KEY)))
        .or_else(|| page_type_frame(doc, page).filter(|id| frame_exists(doc, id)))
        .or_else(|| pick(doc.display.get(FRAME_STYLE_KEY)))
        .or_else(|| pick(doc.standard.as_ref().and_then(|s| s.values.get(FRAME_STYLE_KEY))))
        .unwrap_or_else(|| StyleRef::Builtin(BUILTIN_FRAME.to_string()))
}

/// The frame style whose title block `page` draws (no new catalogue):
/// the page's own `title_block`, else its page type's, else its frame ([`frame_style`]), each only
/// when it names a frame style that exists. Its body is the block ([`frame_block`]); none (the
/// built-in, or a frame without one) draws the house block.
pub fn title_block_style(doc: &Document, page: PageId) -> StyleRef {
    let named = |id: Option<StyleRef>| id.filter(|id| frame_exists(doc, id));
    named(doc.pages.get(&page).and_then(|p| p.title_block.clone()))
        .or_else(|| named(page_type_title_block(doc, page)))
        .unwrap_or_else(|| frame_style(doc, page))
}

/// Frame style `id`'s value read by `get`: the project's record, else the standard's (within the
/// bound).
fn frame_value<T>(doc: &Document, id: &StyleRef, get: impl Fn(&crate::objects::styles::FrameStyle) -> Option<T>) -> Option<T> {
    [StyleLayer::Project, StyleLayer::Standard]
        .into_iter()
        .find_map(|l| crate::objects::styles::bounded_record(doc, l, FRAME_CATALOGUE, id).and_then(|r| r.body.frame()).and_then(&get))
}

/// The images the logos of frame style `id`'s own title block name.
pub fn frame_logos(doc: &Document, id: &StyleRef) -> Vec<crate::ImageId> {
    frame_value(doc, id, |f| f.title_block.as_ref().map(|b| b.logos().collect())).unwrap_or_default()
}

/// The sheet frame style `id` is drawn for, when it names one (`None` for the page's own).
pub fn frame_spec(doc: &Document, id: &StyleRef) -> Option<SheetSpec> {
    match frame_value(doc, id, |f| f.sheet) {
        Some(crate::objects::styles::frame::FrameSheet::Sheet(s)) => Some(s),
        Some(crate::objects::styles::frame::FrameSheet::Page) => None,
        None => sized_frame(id).and_then(parse_frame_sheet),
    }
}

/// Frame style `id`'s margins, when a record sets them.
pub fn frame_margins(doc: &Document, id: &StyleRef) -> Option<Margins> {
    frame_value(doc, id, |f| f.margins).map(|m| m.0)
}

/// Frame style `id`'s title block: the project's record's body, else the standard's. `None` for
/// the built-in (its block is computed for the page's sheet) and for a frame without a body.
pub fn frame_block<'a>(doc: &'a Document, id: &StyleRef) -> Option<&'a crate::objects::title_block::TitleBlockLayout> {
    if id.is_builtin() {
        return None;
    }
    [StyleLayer::Project, StyleLayer::Standard]
        .into_iter()
        .find_map(|l| crate::objects::styles::bounded_record(doc, l, FRAME_CATALOGUE, id).and_then(|r| r.title_block()))
}

/// The sheet a frame field value names, when it reads and keeps the limits; empty is none.
pub fn parse_frame_sheet(text: &str) -> Option<SheetSpec> {
    let t = text.trim();
    if t.is_empty() { None } else { SheetSpec::parse(t).ok() }
}

/// Read margins `l,r,b,t` (commas or spaces; each 0 to [`MAX_MARGIN_MM`] mm).
pub fn parse_margins(text: &str) -> Option<Margins> {
    let v: Vec<f64> = text.split([',', ' ']).filter(|w| !w.trim().is_empty()).map(|w| w.trim().parse::<f64>().ok()).collect::<Option<_>>()?;
    let ok = |x: &f64| x.is_finite() && (0.0..=MAX_MARGIN_MM).contains(x);
    match v.as_slice() {
        [l, r, b, t] if [l, r, b, t].into_iter().all(ok) => Some(Margins { left: *l, right: *r, bottom: *b, top: *t }),
        _ => None,
    }
}

/// The written form of margins: `10,10,10,7`.
pub fn margins_text(m: &Margins) -> String {
    let n = |v: f64| if v.fract() == 0.0 { format!("{v:.0}") } else { format!("{v}") };
    format!("{},{},{},{}", n(m.left), n(m.right), n(m.bottom), n(m.top))
}

/// The sheet `page`'s frame sets, if it sets one that reads.
pub fn frame_sheet(doc: &Document, page: PageId) -> Option<SheetSpec> {
    let id = frame_style(doc, page);
    frame_spec(doc, &id)
}

/// The margins of `page`'s frame: its `margins` field when it reads, else the default margins.
pub fn margins_of(doc: &Document, page: PageId) -> Margins {
    let id = frame_style(doc, page);
    frame_margins(doc, &id).unwrap_or_default()
}

/// A text height `height` in drawing units of a project of length unit `unit`, in paper millimetres.
pub fn height_mm(height: f64, unit: LengthUnit) -> f64 {
    let k = unit_scale(unit);
    if k.is_finite() && k > 0.0 { height / k } else { height }
}

/// The width of the frame of `spec` with `margins`, in millimetres.
pub fn frame_width(spec: &SheetSpec, margins: &Margins) -> f64 {
    (f64::from(spec.width) - margins.left - margins.right).max(1.0)
}

/// The keep-out strip at the bottom of `page`'s frame, in millimetres: its own
/// block's height, else the built-in's [`TITLE_BLOCK_MM`]; never more than the frame's height.
pub fn keep_out(doc: &Document, page: PageId) -> f64 {
    let id = title_block_style(doc, page);
    let h = frame_block(doc, &id).and_then(|b| b.height()).unwrap_or(TITLE_BLOCK_MM);
    let spec = sheet_of(doc, page);
    let m = margins_of(doc, page);
    h.min((f64::from(spec.height) - m.bottom - m.top).max(0.0))
}

/// The sheet `page` would have without its frame: its own `sheet` property, else its page type's
/// ([`page_type_sheet`]), else the project's, else A3.
pub fn own_sheet(doc: &Document, page: PageId) -> SheetSpec {
    doc.pages
        .get(&page)
        .and_then(|p| p.sheet)
        .filter(|s| s.check().is_ok())
        .or_else(|| page_type_sheet(doc, page).filter(|s| s.check().is_ok()))
        .unwrap_or_else(|| doc.settings.sheet())
}

// ---------------------------------------------------------------- page types

/// The style-choice key a page's type is indexed under (the field is
/// [`crate::Page::page_type`]), and the registry entry's key.
pub const PAGE_TYPE_KEY: &str = "page.type";
/// The style catalogue of page types.
pub(crate) const PAGE_CATALOGUE: StyleCatalogue = StyleCatalogue::Page;
/// The old page property of a generated page's kind; now [`crate::Page::kind`] (a reserved key).
pub(crate) const GENERATED_KEY: &str = "generated";
/// The six built-in page types, in table order.
pub(crate) const BUILTIN_PAGE_TYPES: [&str; 7] = ["front", "schematic", "network", "singleline", "panel", "report", "plain"];
/// The value a type's `sheet` field holds to take the project's sheet.
pub const PROJECT_SHEET: &str = "project";

/// The type a page with no (usable) page type has (rules 2 and 3): a front
/// kind is `front`, any other generated kind `report`, a panel layout page `panel`, a drawn page `schematic`.
pub fn derived_page_type(kind: crate::PageKind) -> &'static str {
    match kind.generated_kind() {
        Some(g) if g.is_front() => "front",
        Some(_) => "report",
        None if kind.enclosure().is_some() => "panel",
        None => "schematic",
    }
}

/// The page type of `page`: its own page type when that names a type that
/// exists (a built-in one, or a record in the project or the standard), else
/// [`derived_page_type`]. Reads stored records only.
pub fn page_type_of(doc: &Document, page: &crate::Page) -> crate::StyleRef {
    let own = page.page_type.clone().filter(|id| page_type_exists(doc, id));
    own.unwrap_or_else(|| crate::StyleRef::Builtin(derived_page_type(page.kind).to_string()))
}

/// Whether `id` names a page type: a built-in one, or a record (within the bound) in the project
/// or the standard.
pub fn page_type_exists(doc: &Document, id: &crate::StyleRef) -> bool {
    use crate::objects::styles::StyleLayer;
    matches!(id, crate::StyleRef::Builtin(w) if BUILTIN_PAGE_TYPES.contains(&w.as_str()))
        || type_record(doc, StyleLayer::Project, id).is_some()
        || type_record(doc, StyleLayer::Standard, id).is_some()
}

/// The record `layer` holds for page type `id`, within the style bound
/// ([`crate::objects::styles::MAX_STYLES_PER_CATALOGUE`] in ID order, as `ecad-engine` reads them).
fn type_record<'a>(
    doc: &'a Document, layer: crate::objects::styles::StyleLayer, id: &crate::StyleRef,
) -> Option<&'a crate::objects::styles::StyleRecord> {
    use crate::objects::styles::MAX_STYLES_PER_CATALOGUE;
    let map = crate::objects::styles::layer_of(doc, layer)?.get(&PAGE_CATALOGUE)?;
    let r = map.get(id)?;
    if map.len() > MAX_STYLES_PER_CATALOGUE && map.range(..id).take(MAX_STYLES_PER_CATALOGUE).count() >= MAX_STYLES_PER_CATALOGUE {
        return None;
    }
    Some(r)
}

/// The sheet page type `id` stores: the project record's `sheet` field, then
/// the standard record's, when it reads as a sheet within the limits. `None` when neither does or
/// the type takes the project's sheet (`project`, every built-in's value).
pub fn type_sheet(doc: &Document, id: &crate::StyleRef) -> Option<SheetSpec> {
    match type_value(doc, id, |t| t.sheet)? {
        crate::objects::styles::page::TypeSheet::Sheet(s) => Some(s),
        crate::objects::styles::page::TypeSheet::Project => None,
    }
}

/// The frame's distance from the paper edge on each side, in millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Margins {
    pub left: f64,
    pub right: f64,
    pub bottom: f64,
    pub top: f64,
}

impl Default for Margins {
    /// 10 mm left, right and bottom, 7 mm at the top.
    fn default() -> Self {
        Margins { left: MARGIN_MM, right: MARGIN_MM, bottom: MARGIN_MM, top: TOP_MARGIN_MM }
    }
}

/// The corner the zones are counted from (a project setting later; today always [`Corner::TopLeft`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Corner {
    #[default]
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// A sheet's grid in drawing units: where columns and rows are, and their labels.
///
/// The zone counts and label styles come from the [`SheetSpec`]; the margins and the corner the
/// counting starts from are parameters too ([`Grid::with_layout`]), so a later project setting
/// for them needs no change here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grid {
    pub spec: SheetSpec,
    /// Millimetres to drawing units.
    pub k: f64,
    pub margins: Margins,
    pub start: Corner,
}

impl Grid {
    /// The grid of `spec` in a project of length unit `unit`, with the default margins, counted
    /// from the top-left.
    pub fn new(spec: SheetSpec, unit: LengthUnit) -> Grid {
        Grid::with_layout(spec, unit, Margins::default(), Corner::TopLeft)
    }

    /// The grid of `spec` with its own margins and starting corner.
    pub fn with_layout(spec: SheetSpec, unit: LengthUnit, margins: Margins, start: Corner) -> Grid {
        Grid { spec, k: unit_scale(unit), margins, start }
    }

    /// The column number of the `i`-th zone from the left (0-based), as counted from the start
    /// corner.
    pub fn column_number(&self, i: u32) -> u32 {
        let c = self.spec.columns.max(1);
        match self.start {
            Corner::TopLeft | Corner::BottomLeft => i + 1,
            Corner::TopRight | Corner::BottomRight => c.saturating_sub(i),
        }
    }

    /// The row number of the `i`-th zone from the top (0-based), as counted from the start corner.
    pub fn row_number(&self, i: u32) -> u32 {
        let r = self.spec.rows.max(1);
        match self.start {
            Corner::TopLeft | Corner::TopRight => i + 1,
            Corner::BottomLeft | Corner::BottomRight => r.saturating_sub(i),
        }
    }

    /// The grid of `page` in `doc`: its sheet and its frame's margins.
    pub fn of(doc: &Document, page: PageId) -> Grid {
        Grid::with_layout(sheet_of(doc, page), doc.settings.length_unit, margins_of(doc, page), Corner::TopLeft)
    }

    /// The frame's left edge (the grid's first column starts here), in drawing units.
    pub fn frame_left(&self) -> f64 {
        self.margins.left * self.k
    }

    /// The frame's bottom edge, in drawing units.
    pub fn frame_bottom(&self) -> f64 {
        self.margins.bottom * self.k
    }

    /// The frame's top edge (row 1 starts here), in drawing units.
    pub fn frame_top(&self) -> f64 {
        (f64::from(self.spec.height) - self.margins.top) * self.k
    }

    /// Width of the frame (all columns), in drawing units.
    pub fn area_width(&self) -> f64 {
        (f64::from(self.spec.width) - self.margins.left - self.margins.right) * self.k
    }

    /// Height of the frame (all rows, title-block area included), in drawing units.
    pub(crate) fn area_height(&self) -> f64 {
        (f64::from(self.spec.height) - self.margins.bottom - self.margins.top) * self.k
    }

    /// Width of one column.
    pub fn column_width(&self) -> f64 {
        self.area_width() / f64::from(self.spec.columns.max(1))
    }

    /// Height of one row.
    pub fn row_height(&self) -> f64 {
        self.area_height() / f64::from(self.spec.rows.max(1))
    }

    /// The 1-based column of `x`, clamped to the grid; `None` when `x` is not finite.
    pub fn column_of(&self, x: f64) -> Option<u32> {
        let i = index_of(x - self.frame_left(), self.column_width(), self.spec.columns)?;
        Some(self.column_number(i - 1))
    }

    /// The 1-based row of `y` (row 1 at the top), clamped to the grid; `None` when `y` is not
    /// finite.
    pub fn row_of(&self, y: f64) -> Option<u32> {
        let i = index_of(self.frame_top() - y, self.row_height(), self.spec.rows)?;
        Some(self.row_number(i - 1))
    }

    /// The label of column `n`.
    pub fn column_label(&self, n: u32) -> String {
        self.spec.column_labels.label(n)
    }

    /// The label of row `n`.
    pub fn row_label(&self, n: u32) -> String {
        self.spec.row_labels.label(n)
    }
}

fn index_of(v: f64, size: f64, count: u32) -> Option<u32> {
    if !(v.is_finite() && size.is_finite() && size > 0.0) {
        return None;
    }
    let n = ((v / size).floor() + 1.0).clamp(1.0, f64::from(count.max(1)));
    // Finite and within 1..=count here, so the conversion is exact.
    Some(n as u32)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn specs_read_and_write_back() {
        for (text, back) in [
            ("A3", "A3"),
            ("a2", "A2"),
            ("A3 10x6", "A3 10x6"),
            ("594x420 12x8 letters numbers", "A2 letters numbers"),
            ("594x420 12x8 numbers letters", "A2"),
            ("600×400", "600x400"),
            ("1000x500 20x10", "1000x500 20x10"),
            ("a4 landscape", "A4"),
            ("A4 Portrait 3x4", "A4 portrait 3x4"),
            ("297x420", "A3 portrait"),
            ("letter", "Letter"),
            ("ANSI A portrait", "Letter portrait"),
            ("ansi b", "Tabloid"),
            ("ANSI C 10x8 letters numbers", "ANSI C 10x8 letters numbers"),
        ] {
            let s = SheetSpec::parse(text).unwrap();
            assert_eq!(s.text(), back, "{text}");
            assert_eq!(SheetSpec::parse(&s.text()).unwrap(), s);
        }
        for bad in [
            "",
            "A5",
            "ANSI",
            "ANSI F",
            "A3 portrait portrait",
            "594x420 portrait",
            "A3 x",
            "100x100",
            "A3 30x6",
            "A3 letters numbers letters",
            "A3 letters 8x6",
        ] {
            assert!(SheetSpec::parse(bad).is_err(), "{bad}");
        }
        assert_eq!(SheetSpec::parse("A5").unwrap_err().to_string(), unknown_sheet("A5"));
    }

    /// Each preset is landscape or says it is portrait, within the limits, and prints on its own paper.
    #[test]
    fn every_preset_has_its_paper() {
        for (name, w, h, ..) in PRESETS {
            let s = SheetSpec::preset(name).unwrap();
            assert!(s.check().is_ok(), "{name}");
            assert_eq!(s.is_portrait(), name.ends_with(PORTRAIT), "{name}");
            assert_eq!(s.turned().size_name(), s.size_name(), "{name}: the other way up is a preset too, with its grid");
            assert_eq!(SheetSpec::preset(s.turned().preset_name().unwrap()), Some(s.turned()));
            assert_eq!(paper_for(f64::from(w), f64::from(h)), (PAPERS.iter().find(|p| p.0 == s.size_name()).unwrap().0, true, !s.is_portrait()));
        }
        assert_eq!(paper_for(500.0, 300.0), ("A2", false, true), "any other size: the smallest ISO A paper that holds it");
        assert_eq!(paper_for(3000.0, 300.0), ("A0", false, true));
    }

    #[test]
    fn the_a3_grid_places_points() {
        let g = Grid::new(SheetSpec::default(), LengthUnit::Millimetre);
        assert_eq!((g.area_width(), g.area_height(), g.column_width()), (400.0, 280.0, 50.0));
        // Column 3 is x 110..160; row A is y 290 down to 243.3, row F reaches the frame's bottom.
        assert_eq!(g.column_of(130.0), Some(3));
        assert_eq!(g.column_label(3), "3", "columns are numbered across the top");
        assert_eq!(g.column_of(5.0), Some(1));
        assert_eq!(g.column_of(1e9), Some(8));
        assert_eq!(g.row_of(289.0), Some(1));
        assert_eq!(g.row_of(120.0), Some(4));
        assert_eq!(g.row_of(15.0), Some(6), "the title-block area is in the last row");
        assert_eq!(g.row_of(-20.0), Some(6));
        assert_eq!(g.row_label(4), "D", "rows are lettered down the sides");
        assert_eq!(g.column_of(f64::NAN), None);
        assert_eq!(letters(27), "AA");
        // Counted from the bottom-right instead: the same point is in column 6, row C.
        let br = Grid::with_layout(SheetSpec::default(), LengthUnit::Millimetre, Margins::default(), Corner::BottomRight);
        assert_eq!((br.column_of(130.0), br.row_of(120.0)), (Some(6), Some(3)));
    }
}

// ---------------------------------------------------------------- page places

/// A column of a page's grid, numbered as the frame numbers it (1 is the first column counted from
/// the grid's start corner, [`Grid::column_number`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(transparent)]
pub struct PageColumn(pub u32);

/// A row of a page's grid, numbered as the frame numbers it ([`Grid::row_number`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(transparent)]
pub struct PageRow(pub u32);
