//! Title block layouts: the typed body a `frame` style
//! record carries.
//!
//! # Semantics
//! - A [`TitleBlockLayout`] is the block's size and its items in drawing order: lines, static
//!   texts, fields (a box showing one bound value), a revision table and logos. Coordinates
//!   are millimetres from the block's bottom-left corner, whatever the project's length unit.
//! - It may say more, each left out when it is not used: its columns and rows with where their sizes come from, and another arrangement for a
//!   narrow sheet ([`fit`]); a text style in place of a height ([`TextDraw::style`]); a field's own caption; and rows of a table from Settings
//!   ([`RevRows`]). [`TitleBlockLayout::fitted`] works them out for a sheet.
//! - A [`Binding`] names what a field shows (`project:drawing_number`, `page:number`,
//!   `revision:ecr`, `print:sheet`). It is written as that text. Strict: an
//!   unknown source word, a binding without its `source:`, a revision binding naming no revision
//!   field, or an unknown item kind is a read error.
//! - The frame style holding a title block is typed (`crate::objects::styles::FrameStyle`):
//!   an unknown body field is a read error too.
//! - Bounds (house rule 12): [`TitleBlockLayout::check`] refuses a breach in words (commands);
//!   [`TitleBlockLayout::usable`] is what drawing uses: items past [`MAX_ITEMS`] or breaking a
//!   bound are skipped and counted, never a panic.
//!
//! This module only holds data and its shape rules. Drawing, binding values and the built-in
//! house block are `ecad-engine`'s (`title_block`).

pub mod fit;
mod tracks;

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::Primitive;
use crate::naming::id::ImageId;
pub use fit::{BlockText, Fit, Fitted, Narrow, Span, Track, TrackSize};
pub use tracks::Axis;

/// Most items in one block. Guard: a hostile file cannot make a block unbounded, and it bounds
/// the cost of drawing a frame and of the editor's frame.
pub const MAX_ITEMS: usize = 512;
/// Most shapes in one logo. Guard: a logo that would slow every page's frame.
pub const MAX_LOGO_PRIMS: usize = 2_000;
/// Most logo shapes in one body.
pub const MAX_BODY_PRIMS: usize = 4_000;
/// Longest text, label, binding key or logo name, in characters. Guard: unbounded records.
pub const MAX_BODY_TEXT: usize = 256;
/// Largest coordinate, in millimetres (the widest sheet). Guard: huge geometry.
pub const MAX_COORD_MM: f64 = 2_400.0;
/// Smallest box side, in millimetres.
pub const MIN_BOX_MM: f64 = 0.5;
/// Tallest block, in millimetres. Guard: a block taller than any sheet.
pub const MAX_BLOCK_HEIGHT_MM: f64 = 400.0;
/// Most rows of a revision table.
pub const MAX_TABLE_ROWS: u8 = 20;
/// Longest "If empty" text, in characters.
pub const MAX_IF_EMPTY_TEXT: usize = 32;
/// Smallest and largest text size a block accepts, in millimetres.
pub const MIN_TEXT_MM: f64 = 1.0;
pub const MAX_TEXT_MM: f64 = 20.0;
/// The most lines of a text.
pub const MAX_TEXT_LINES: u8 = 4;

/// A title block: its size (width × height, mm) and its items in drawing order.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct TitleBlockLayout {
    pub size: (f64, f64),
    /// Its columns from the left; none: it is as wide as it is drawn.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub columns: Vec<Track>,
    /// Its rows from the bottom.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<Track>,
    /// Its arrangement for a narrow sheet.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub narrow: Option<Narrow>,
    #[serde(default)]
    pub items: Vec<BlockItem>,
}

/// A rectangle in millimetres from the block's bottom-left corner.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Rect {
        Rect { x, y, w, h }
    }
    /// Right edge.
    pub fn right(&self) -> f64 {
        self.x + self.w
    }
    /// Top edge.
    pub fn top(&self) -> f64 {
        self.y + self.h
    }
    /// Whether every number is finite and the box is inside `0..=MAX_COORD_MM` with sides of at
    /// least [`MIN_BOX_MM`].
    pub(crate) fn sane(&self) -> bool {
        [self.x, self.y, self.w, self.h].iter().all(|v| v.is_finite())
            && self.x >= 0.0
            && self.y >= 0.0
            && self.w >= MIN_BOX_MM
            && self.h >= MIN_BOX_MM
            && self.right() <= MAX_COORD_MM
            && self.top() <= MAX_COORD_MM
    }
}

/// A line's weight: the frame's inner or border weight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineWeight {
    #[default]
    Thin,
    Thick,
}

/// Horizontal alignment of a text in its box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    #[default]
    Left,
    Centre,
    Right,
}

/// A text's colour: ink, or red (house style: the status).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ink {
    #[default]
    Ink,
    Red,
}

/// How a text or a field's value looks.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "StoredDraw", into = "StoredDraw")]
pub struct TextDraw {
    /// Cap height, mm. With a text style it is not stored, and stands for nothing until the block is laid out ([`TextDraw::settle`]).
    pub size: f64,
    /// The text style it takes its height and weight from, in place of `size` and `bold`.
    pub style: Option<BlockText>,
    pub bold: bool,
    pub align: Align,
    pub colour: Ink,
    /// The most lines it takes, 1 to [`MAX_TEXT_LINES`]: another one when its box does not hold it, before it is made narrower.
    pub lines: u8,
}

impl Default for TextDraw {
    fn default() -> Self {
        TextDraw { size: 2.5, style: None, bold: false, align: Align::Left, colour: Ink::Ink, lines: 1 }
    }
}

/// A [`TextDraw`] as it is stored: with a height or a text style, never both.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename = "TextDraw")]
struct StoredDraw {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    size: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    style: Option<BlockText>,
    #[serde(default, skip_serializing_if = "is_false")]
    bold: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    align: Align,
    #[serde(default, skip_serializing_if = "is_default")]
    colour: Ink,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lines: Option<u8>,
}

impl TryFrom<StoredDraw> for TextDraw {
    type Error = &'static str;

    fn try_from(s: StoredDraw) -> Result<Self, Self::Error> {
        let size = match (s.size, s.style) {
            (Some(size), None) => size,
            (None, Some(_)) if !s.bold => TextDraw::default().size,
            (None, Some(_)) => return Err("a text with a text style is as bold as the style says: leave out `bold`"),
            _ => return Err("a text has a `size` in millimetres or a text `style`, and not both"),
        };
        let lines = s.lines.unwrap_or(1);
        if !(1..=MAX_TEXT_LINES).contains(&lines) {
            return Err("a text has 1 to 4 `lines`");
        }
        Ok(TextDraw { size, style: s.style, bold: s.bold, align: s.align, colour: s.colour, lines })
    }
}

impl From<TextDraw> for StoredDraw {
    fn from(d: TextDraw) -> Self {
        let styled = d.style.is_some();
        StoredDraw {
            size: (!styled).then_some(d.size),
            style: d.style,
            bold: d.bold && !styled,
            align: d.align,
            colour: d.colour,
            lines: Some(d.lines).filter(|n| *n != 1),
        }
    }
}

fn is_false(b: &bool) -> bool {
    !*b
}

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

/// What a field shows when its value is empty.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IfEmpty {
    #[default]
    Blank,
    Dash,
    /// The missing mark (`?`).
    Missing,
    /// A short text (at most [`MAX_IF_EMPTY_TEXT`] characters).
    Text(String),
}

/// Where the newest revision sits in a revision table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Newest {
    #[default]
    Top,
    Bottom,
}

/// How many rows a revision table has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RevRows {
    Count(u8),
    /// As many as the title block's **Revision rows** in Settings.
    Settings,
}

impl RevRows {
    /// The word that is stored for [`RevRows::Settings`].
    const WORD: &'static str = "settings";

    /// The rows, `settings` of them for a table that takes them from there.
    pub fn count(self, settings: u8) -> u8 {
        match self {
            RevRows::Count(n) => n,
            RevRows::Settings => settings,
        }
    }
}

impl Serialize for RevRows {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            RevRows::Count(n) => s.serialize_u8(*n),
            RevRows::Settings => s.serialize_str(RevRows::WORD),
        }
    }
}

impl<'de> Deserialize<'de> for RevRows {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Stored {
            Count(u8),
            Word(String),
        }
        match Stored::deserialize(d) {
            Ok(Stored::Count(n)) => Ok(RevRows::Count(n)),
            Ok(Stored::Word(w)) if w == RevRows::WORD => Ok(RevRows::Settings),
            _ => Err(serde::de::Error::custom(format!("the rows of a revision table are 1 to {MAX_TABLE_ROWS}, or \"{}\"", RevRows::WORD))),
        }
    }
}

crate::word_enum! {
    /// A binding's source.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum Source {
        Project,
        Page,
        Revision,
        Print,
    }
}

/// A revision field a binding or a revision table column names: a built-in
/// field or a custom one.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RevisionColumn {
    Field(crate::document::project::RevField),
    Custom(crate::document::project::CustomField),
}

impl RevisionColumn {
    /// The column `word` names (`rev`, `ecr`), if it names a revision field.
    pub fn parse(word: &str) -> Option<RevisionColumn> {
        match <crate::document::project::RevField as crate::Word>::parse(word) {
            Some(f) => Some(RevisionColumn::Field(f)),
            None => crate::document::project::CustomField::new(word).map(RevisionColumn::Custom),
        }
    }

    /// Its word.
    pub fn word(&self) -> &str {
        match self {
            RevisionColumn::Field(f) => crate::Word::word(*f),
            RevisionColumn::Custom(c) => c.as_str(),
        }
    }
}

/// Why a binding does not read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BindingError {
    #[error("\"{0}\" is not source:key")]
    NoSource(String),
    #[error("\"{0}\" is not a binding source; use project, page, revision or print")]
    Source(String),
    #[error("\"{key}\" is not a {of} key")]
    Key { of: &'static str, key: String },
}

crate::word_enum! {
    #[user_fields]
    /// A page value a field shows.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum PageField {
        Title,
        Number,
        Next,
        Total,
        /// The number and the total in one: `2 of 14`.
        Sheet,
        Function,
        Location,
    }
}

impl PageField {
    /// The user field it shows, if it is one: blank while the field has no name.
    pub fn user_no(self) -> Option<crate::objects::user::UserFieldNo> {
        if let PageField::User(n) = self { Some(n) } else { None }
    }
}

crate::word_enum! {
    /// A print value a field shows.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum PrintField {
        Sheet,
    }
}

/// Longest project key a field may name, in characters.
pub const MAX_PROJECT_KEY: usize = 32;

/// A project key a field shows (`title`, `drawing_number`, `company`, any project property):
/// 1 to [`MAX_PROJECT_KEY`] characters of `a-z 0-9 _ .`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProjectKey(Box<str>);

impl ProjectKey {
    /// `key`, if a field may name it.
    pub fn new(key: &str) -> Option<ProjectKey> {
        let ok = !key.is_empty() && key.len() <= MAX_PROJECT_KEY && key.bytes().all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'.'));
        ok.then(|| ProjectKey(key.into()))
    }

    /// The key of a field of the project's info (its words are keys by construction).
    pub fn of_info(f: crate::document::project::InfoField) -> ProjectKey {
        ProjectKey(crate::Word::word(f).into())
    }

    /// The key.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What a field shows: each source with its own typed key, written
/// `source:key`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Binding {
    Project(ProjectKey),
    Page(PageField),
    Revision(RevisionColumn),
    Print(PrintField),
}

impl Binding {
    /// The binding of `key` under `source`.
    ///
    /// # Errors
    /// [`BindingError::Key`] when `key` is not a key of `source`.
    pub fn of(source: Source, key: &str) -> Result<Binding, BindingError> {
        let bad = || BindingError::Key { of: crate::Word::word(source), key: key.to_string() };
        Ok(match source {
            Source::Project => Binding::Project(ProjectKey::new(key).ok_or_else(bad)?),
            Source::Page => Binding::Page(<PageField as crate::Word>::parse(key).ok_or_else(bad)?),
            Source::Revision => Binding::Revision(RevisionColumn::parse(key).ok_or_else(bad)?),
            Source::Print => Binding::Print(<PrintField as crate::Word>::parse(key).ok_or_else(bad)?),
        })
    }

    /// Read `source:key`.
    ///
    /// # Errors
    /// [`BindingError`]: no colon, an unknown source word, or a key its source does not have.
    pub fn parse(text: &str) -> Result<Binding, BindingError> {
        let (s, k) = text.split_once(':').ok_or_else(|| BindingError::NoSource(text.to_string()))?;
        let source = <Source as crate::Word>::parse(s.trim()).ok_or_else(|| BindingError::Source(s.trim().to_string()))?;
        Binding::of(source, k.trim())
    }

    /// Its source.
    pub fn source(&self) -> Source {
        match self {
            Binding::Project(_) => Source::Project,
            Binding::Page(_) => Source::Page,
            Binding::Revision(_) => Source::Revision,
            Binding::Print(_) => Source::Print,
        }
    }

    /// Its key's word (`drawing_number`, `number`, `ecr`, `sheet`).
    pub fn key(&self) -> &str {
        match self {
            Binding::Project(k) => k.as_str(),
            Binding::Page(f) => crate::Word::word(*f),
            Binding::Revision(c) => c.word(),
            Binding::Print(f) => crate::Word::word(*f),
        }
    }

    /// The revision column a revision binding shows.
    pub fn revision_column(&self) -> Option<&RevisionColumn> {
        match self {
            Binding::Revision(c) => Some(c),
            Binding::Project(_) | Binding::Page(_) | Binding::Print(_) => None,
        }
    }

    /// `source:key`.
    pub fn text(&self) -> String {
        format!("{}:{}", crate::Word::word(self.source()), self.key())
    }
}

impl fmt::Display for Binding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text())
    }
}

impl Serialize for Binding {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.text())
    }
}

impl<'de> Deserialize<'de> for Binding {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        Binding::parse(&text).map_err(serde::de::Error::custom)
    }
}

/// One item of a title block, in drawing order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum BlockItem {
    Line {
        a: (f64, f64),
        b: (f64, f64),
        #[serde(default, skip_serializing_if = "is_default")]
        weight: LineWeight,
    },
    /// Anything else drawn: a polyline, a rectangle, a circle or an arc.
    Shape {
        shape: Primitive,
        #[serde(default, skip_serializing_if = "is_default")]
        weight: LineWeight,
    },
    Text {
        at: Rect,
        text: String,
        #[serde(default)]
        draw: TextDraw,
    },
    Field {
        at: Rect,
        bind: Binding,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        /// Its caption is the field's own, in the language of the drawing, in place of a typed `label`.
        #[serde(default, skip_serializing_if = "is_false")]
        own_caption: bool,
        #[serde(default)]
        draw: TextDraw,
        #[serde(default, skip_serializing_if = "is_default")]
        if_empty: IfEmpty,
    },
    RevTable {
        at: Rect,
        rows: RevRows,
        #[serde(default = "yes")]
        header: bool,
        #[serde(default, skip_serializing_if = "is_default")]
        newest: Newest,
    },
    /// A logo, fitted into `at` keeping its proportions: the image it names, else its own drawing, else the project's
    /// logo ([`ProjectSettings::logo`](crate::ProjectSettings::logo)).
    Logo {
        at: Rect,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        name: String,
        #[serde(default)]
        prims: Vec<Primitive>,
        /// An image kept in the project.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        image: Option<ImageId>,
    },
}

fn yes() -> bool {
    true
}

impl BlockItem {
    /// The item's box, or for a line or a shape the box it fills.
    pub fn bounds(&self) -> Option<Rect> {
        match self {
            BlockItem::Line { a, b, .. } => Some(Rect::new(a.0.min(b.0), a.1.min(b.1), (a.0 - b.0).abs(), (a.1 - b.1).abs())),
            BlockItem::Shape { shape, .. } => {
                let (lo, hi) = crate::geometry::geom::extents(std::slice::from_ref(shape))?;
                Some(Rect::new(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y))
            }
            BlockItem::Text { at, .. } | BlockItem::Field { at, .. } | BlockItem::RevTable { at, .. } | BlockItem::Logo { at, .. } => Some(*at),
        }
    }

    /// The item's word, for messages: `line`, `shape`, `text`, `field`, `revision table`, `logo`.
    pub fn word(&self) -> &'static str {
        match self {
            BlockItem::Line { .. } => "line",
            BlockItem::Shape { .. } => "shape",
            BlockItem::Text { .. } => "text",
            BlockItem::Field { .. } => "field",
            BlockItem::RevTable { .. } => "revision table",
            BlockItem::Logo { .. } => "logo",
        }
    }

    /// Why this item breaks a bound, in words; `None` when it keeps them.
    pub fn fault(&self) -> Option<String> {
        let coord = |v: f64| v.is_finite() && (0.0..=MAX_COORD_MM).contains(&v);
        let draw_ok = |l: &TextDraw| l.size.is_finite() && (MIN_TEXT_MM..=MAX_TEXT_MM).contains(&l.size);
        let long = |s: &str| s.chars().count() > MAX_BODY_TEXT;
        match self {
            BlockItem::Line { a, b, .. } => {
                (![a.0, a.1, b.0, b.1].into_iter().all(coord)).then(|| format!("A line's ends must be 0 to {MAX_COORD_MM} mm."))
            }
            BlockItem::Shape { shape, .. } => {
                let drawn = !matches!(shape, Primitive::Text { .. } | Primitive::Point { .. }) && prim_sane(shape);
                let within = |r: Rect| [r.x, r.y, r.right(), r.top()].into_iter().all(coord);
                (!(drawn && self.bounds().is_some_and(within)))
                    .then(|| format!("A shape is a line, a polyline, a circle or an arc, all of it from 0 to {MAX_COORD_MM} mm."))
            }
            BlockItem::Text { at, text, draw } => {
                if !at.sane() {
                    Some(box_words())
                } else if long(text) {
                    Some(format!("A text is longer than {MAX_BODY_TEXT} characters."))
                } else if !draw_ok(draw) {
                    Some(size_words())
                } else {
                    None
                }
            }
            BlockItem::Field { at, bind, label, own_caption, draw, if_empty } => {
                if !at.sane() {
                    Some(box_words())
                } else if long(bind.key()) || bind.key().is_empty() || label.as_deref().is_some_and(long) {
                    Some(format!("A field's key must be 1 to {MAX_BODY_TEXT} characters, and its label at most {MAX_BODY_TEXT}."))
                } else if *own_caption && label.is_some() {
                    Some("A field has its own caption or a typed one, not both.".to_string())
                } else if !draw_ok(draw) {
                    Some(size_words())
                } else if matches!(if_empty, IfEmpty::Text(t) if t.chars().count() > MAX_IF_EMPTY_TEXT) {
                    Some(format!("An \"if empty\" text is at most {MAX_IF_EMPTY_TEXT} characters."))
                } else {
                    None
                }
            }
            BlockItem::RevTable { at, rows, .. } => {
                if !at.sane() {
                    Some(box_words())
                } else if !(1..=MAX_TABLE_ROWS).contains(&rows.count(1)) {
                    Some(format!("A revision table has 1 to {MAX_TABLE_ROWS} rows."))
                } else {
                    None
                }
            }
            BlockItem::Logo { at, name, prims, .. } => {
                if !at.sane() {
                    Some(box_words())
                } else if long(name) {
                    Some(format!("A logo's name is at most {MAX_BODY_TEXT} characters."))
                } else if prims.len() > MAX_LOGO_PRIMS {
                    Some(logo_words(prims.len()))
                } else if !prims.iter().all(prim_sane) {
                    Some("A logo holds a shape with numbers that are not finite.".to_string())
                } else {
                    None
                }
            }
        }
    }
}

/// The refusal for a logo with too many shapes.
pub fn logo_words(n: usize) -> String {
    format!("The logo has {} shapes; {} at most. Simplify it first.", group(n), group(MAX_LOGO_PRIMS))
}

/// The bound of a title block a layout breaks ([`TitleBlockLayout::check`]).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LayoutError {
    #[error("A block is 1 to {MAX_COORD_MM} mm wide and 1 to {MAX_BLOCK_HEIGHT_MM} mm high.")]
    Size,
    /// Its columns or rows break a rule, in words.
    #[error("{0}")]
    Tracks(String),
    #[error("A narrower arrangement is for a frame below 1 to {MAX_COORD_MM} mm, and has none of its own.")]
    Narrow,
    /// What its narrower arrangement breaks.
    #[error("In the arrangement for narrow sheets: {0}")]
    InNarrow(Box<LayoutError>),
    #[error("A block holds at most {MAX_ITEMS} items; this one has {0}.")]
    TooManyItems(usize),
    /// Item `number` (from 1), of kind `word`, breaks its own bound.
    #[error("Item {number} ({word}): {fault}")]
    Item { number: usize, word: &'static str, fault: String },
    /// The logos together have this many shapes.
    #[error("The logos have {} shapes together; {} at most.", group(*.0), group(MAX_BODY_PRIMS))]
    LogoShapes(usize),
}

/// `3400` → `3 400`.
pub fn group(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

fn box_words() -> String {
    format!("A box must be inside 0 to {MAX_COORD_MM} mm, with sides of at least {MIN_BOX_MM} mm.")
}

fn size_words() -> String {
    format!("A text size must be {MIN_TEXT_MM} to {MAX_TEXT_MM} mm.")
}

fn prim_sane(p: &Primitive) -> bool {
    let pt = |p: &crate::Pt| p.x.is_finite() && p.y.is_finite() && p.x.abs() < 1e9 && p.y.abs() < 1e9;
    let n = |v: f64| v.is_finite() && v.abs() < 1e9;
    match p {
        Primitive::Line { a, b } => pt(a) && pt(b),
        Primitive::Polyline { vertices, .. } => vertices.len() <= 10_000 && vertices.iter().all(pt),
        Primitive::Arc { center, radius, start, end } => pt(center) && n(*radius) && n(*start) && n(*end),
        Primitive::Circle { center, radius } => pt(center) && n(*radius),
        Primitive::Text { at, height, rotation, value, .. } => pt(at) && n(*height) && n(rotation.0) && value.chars().count() <= MAX_BODY_TEXT,
        Primitive::Point { at } => pt(at),
    }
}

/// What [`TitleBlockLayout::usable`] skipped, for Checks (`title-binding-unknown`'s family).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Skipped {
    /// Items past [`MAX_ITEMS`], breaking a bound, past the body's shape budget, or unknown.
    pub items: usize,
}

impl TitleBlockLayout {
    /// An empty block of `w` × `h` mm.
    pub fn blank(w: f64, h: f64) -> TitleBlockLayout {
        TitleBlockLayout { size: (w, h), ..TitleBlockLayout::default() }
    }

    /// Whether the size keeps its bounds: 1–2 400 mm wide, 1–400 mm high.
    pub fn size_ok(&self) -> bool {
        let (w, h) = self.size;
        w.is_finite() && h.is_finite() && (1.0..=MAX_COORD_MM).contains(&w) && (1.0..=MAX_BLOCK_HEIGHT_MM).contains(&h)
    }

    /// The block's height for keep-out: its height when the size keeps its bounds, else `None`.
    pub fn height(&self) -> Option<f64> {
        self.size_ok().then_some(self.size.1)
    }

    /// Whether the block keeps every bound of a title block (size, text sizes, row counts).
    ///
    /// # Errors
    /// The first bound broken ([`LayoutError`]; commands refuse with it, nothing is written).
    pub fn check(&self) -> Result<(), LayoutError> {
        if !self.size_ok() {
            return Err(LayoutError::Size);
        }
        if let Some(fault) = self.track_fault() {
            return Err(LayoutError::Tracks(fault));
        }
        if let Some(n) = &self.narrow {
            if !n.below.is_finite() || !(1.0..=MAX_COORD_MM).contains(&n.below) || n.block.narrow.is_some() {
                return Err(LayoutError::Narrow);
            }
            n.block.check().map_err(|e| LayoutError::InNarrow(Box::new(e)))?;
        }
        if self.items.len() > MAX_ITEMS {
            return Err(LayoutError::TooManyItems(self.items.len()));
        }
        let mut prims = 0usize;
        for (i, item) in self.items.iter().enumerate() {
            if let Some(fault) = item.fault() {
                return Err(LayoutError::Item { number: i + 1, word: item.word(), fault });
            }
            if let BlockItem::Logo { prims: p, .. } = item {
                prims += p.len();
            }
        }
        if prims > MAX_BODY_PRIMS {
            return Err(LayoutError::LogoShapes(prims));
        }
        Ok(())
    }

    /// The items drawing uses, in order, and how many were skipped: the first [`MAX_ITEMS`]
    /// that keep their bounds, logos only while the body's shape budget lasts. Never fails;
    /// allocates only the index list.
    pub fn usable(&self) -> (Vec<usize>, Skipped) {
        let mut out = Vec::new();
        let mut skipped = Skipped { items: self.items.len().saturating_sub(MAX_ITEMS) };
        let mut prims = 0usize;
        for (i, item) in self.items.iter().enumerate().take(MAX_ITEMS) {
            if item.fault().is_some() {
                skipped.items += 1;
                continue;
            }
            if let BlockItem::Logo { prims: p, .. } = item {
                if prims + p.len() > MAX_BODY_PRIMS {
                    skipped.items += 1;
                    continue;
                }
                prims += p.len();
            }
            out.push(i);
        }
        (out, skipped)
    }

    /// The arrangement for narrow sheets, or the other one; the block itself when it has none for them.
    pub fn of(&self, narrow: bool) -> &TitleBlockLayout {
        self.narrow.as_ref().filter(|_| narrow).map_or(self, |n| &n.block)
    }

    /// [`Self::of`], to change it.
    pub fn of_mut(&mut self, narrow: bool) -> &mut TitleBlockLayout {
        if !narrow || self.narrow.is_none() {
            return self;
        }
        // There is one: nothing is made.
        &mut self.narrow.get_or_insert_with(|| Narrow { below: MAX_COORD_MM, block: Box::default() }).block
    }

    /// The block and its narrower arrangement.
    pub fn arrangements(&self) -> impl Iterator<Item = &TitleBlockLayout> {
        std::iter::once(self).chain(self.narrow.as_ref().map(|n| &*n.block))
    }

    /// The items of both its arrangements, to change them.
    pub fn all_items_mut(&mut self) -> impl Iterator<Item = &mut BlockItem> {
        self.items.iter_mut().chain(self.narrow.iter_mut().flat_map(|n| n.block.items.iter_mut()))
    }

    /// The images its logos name, in both arrangements.
    pub fn logos(&self) -> impl Iterator<Item = ImageId> {
        let items = self.arrangements().flat_map(|a| a.items.iter().take(MAX_ITEMS));
        items.filter_map(|i| if let BlockItem::Logo { image, .. } = i { *image } else { None })
    }

    /// Every binding a field of the block reads, in both arrangements, in item order (with repeats).
    pub fn bindings(&self) -> impl Iterator<Item = &Binding> {
        self.arrangements().flat_map(|a| a.items.iter().take(MAX_ITEMS)).filter_map(|i| match i {
            BlockItem::Field { bind, .. } => Some(bind),
            _ => None,
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn bindings_read_and_write() {
        let b = Binding::parse("project:drawing_number").unwrap();
        assert_eq!(b, Binding::Project(ProjectKey::new("drawing_number").unwrap()));
        assert_eq!(b.text(), "project:drawing_number");
        assert_eq!(Binding::parse("page:number").unwrap(), Binding::Page(PageField::Number));
        assert_eq!(Binding::parse("print:sheet").unwrap(), Binding::Print(PrintField::Sheet));
        for bad in ["weather:today", "nocolon", "revision:Bad Name", "revision:issued", "page:weather", "print:x", "project:Bad"] {
            assert!(Binding::parse(bad).is_err(), "{bad}");
        }
        let r = Binding::parse("revision:ecr").unwrap();
        assert_eq!(r.revision_column().map(|c| c.word().to_string()).as_deref(), Some("ecr"));
    }

    #[test]
    fn thousands_are_grouped() {
        assert_eq!(group(3400), "3 400");
        assert_eq!(group(2000), "2 000");
        assert_eq!(group(120), "120");
        assert_eq!(group(1_234_567), "1 234 567");
    }
}
