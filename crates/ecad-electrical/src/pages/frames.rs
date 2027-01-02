//! What a page's frame and title block show: the
//! frame's input read from the document, its text styles, the update map of what can change it, and
//! fitting a value in its box. Drawing it is `frame`.

use std::collections::BTreeMap;

use ecad_model::document::book::Book;
use ecad_model::document::sheet::SheetSpec;
use ecad_model::{Document, Image, LengthUnit, ObjectRef, Op, PageId};

use ecad_model::objects::title_block::{Binding, BlockItem, PrintField, RevRows, TitleBlockLayout};

use crate::defaults::lines::THIN;
use crate::defaults::print;
use crate::language::{Language, Prints};
use crate::releases::revisions::Column;
use ecad_model::look::{FrameBlock, FrameDraw, FrameText, Look, TextKind, TextStyle};
use ecad_model::objects::styles::text::Weight;
use ecad_model::registry::Scope;

/// The reserved layer of the frame (`ecad.frame`), locked so the canvas's own commands leave it.
pub const LAYER: &str = "ECAD-FRAME";

/// `ecad.frame`: ACI 7.
pub const FRAME_ACI: u8 = 7;

/// `ecad.frame-label` and `ecad.sheet-edge`: ACI 8.
pub const LABEL_ACI: u8 = 8;

/// Refusal of an edit of the frame.
pub const DERIVED: &str = "The sheet frame is derived; change it in Project settings or the page's Sheet.";

/// Project property keys the title block shows.
pub const TITLE: &str = "title";

/// The text project property `key` holds: a field of the project's info:
/// (`title`, `drawing_number`, `project_number`, `customer`, `site`, `company`, `status`, `cover.notes`), else the free
/// property. The one reader of both.
pub fn project_text(doc: &Document, key: &str) -> Option<String> {
    match <ecad_model::InfoField as ecad_model::Word>::parse(key) {
        Some(f) => doc.project().info.get(f).map(str::to_string),
        None => doc.display().get(key).cloned(),
    }
}

/// `project` with info field `f` set to `value` (`None` or blank clears it).
///
/// # Errors
/// A value the field cannot hold, in words.
pub(crate) fn with_info(
    project: &ecad_model::Project, f: ecad_model::InfoField, value: Option<&str>,
) -> Result<ecad_model::Project, crate::CmdError> {
    let info = project.info.with(f, value).map_err(|e| crate::CmdError::refused(format!("{} is refused: {e}.", ecad_model::Word::word(f))))?;
    Ok(ecad_model::Project { info, ..project.clone() })
}

pub const CUSTOMER: &str = "customer";

pub const DRAWING_NUMBER: &str = "drawing_number";

pub const STATUS: &str = "status";

pub const PROJECT_NUMBER: &str = "project_number";

pub const SITE: &str = "site";

pub const COMPANY: &str = "company";

pub const NOTICE: &str = "notice";

/// When pages are drawn, and for whom: whether the drawing has changed since the newest issued revision, the day, and
/// what an output set has its pages carry.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AsOf {
    pub pending: bool,
    /// The day a print says it was made; none: it says no day.
    pub date: Option<chrono::NaiveDate>,
    /// Whether pages carry the watermark and the print date; none: as the project says.
    pub marks: Option<print::Marks>,
}

/// Everything one page's frame shows.
#[derive(Debug, Clone, PartialEq)]
pub struct FrameInput {
    pub sheet: SheetSpec,
    pub unit: LengthUnit,
    pub project_title: String,
    pub customer: String,
    pub drawing_number: String,
    pub status: String,
    pub page_title: String,
    pub function: String,
    pub location: String,
    pub page: String,
    pub rev: String,
    /// The next page in book order, and its number.
    pub next_page: Option<PageId>,
    pub next: String,
    pub total: String,
    /// The language of the drawings.
    pub language: Language,
    /// Newest issued first, as many as the block's table has rows: each row's values in [`Self::rev_columns`]
    /// order.
    pub revisions: Vec<Vec<String>>,
    /// The project's revision columns.
    pub rev_columns: Vec<crate::releases::revisions::Column>,
    /// Whether the drawing changed since the newest issue ([`FrameInput::as_of`]).
    pub pending: bool,
    /// The words across a page that is not released, light and under the drawing ([`FrameInput::as_of`]).
    pub watermark: Option<String>,
    /// The height of those words, as a share of the frame's shorter side.
    pub watermark_height: f64,
    /// The day it is printed, in the words of its foot ([`FrameInput::as_of`]).
    pub printed: Option<String>,
    /// The weight of the thin lines of a computed page, in hundredths of a millimetre: the triangle of a cloud.
    pub thin: u16,
    /// The triangles of the revision clouds it shows ([`FrameInput::as_of`]).
    pub clouds: Vec<crate::releases::clouds::Triangle>,
    /// The frame's text styles, from the look.
    pub text: FrameText,
    /// The page's frame style (line weights, colour, grid labels).
    pub draw: FrameDraw,
    /// The block the frame draws (its own, or the built-in block for this sheet).
    pub block: FrameBlock,
    /// The project properties the block's fields read, by key (empty when unset): the
    /// block's bound key set.
    pub project: BTreeMap<String, String>,
    /// The newest issued revision's fields the block's fields read (besides `rev`).
    pub newest: BTreeMap<String, String>,
    /// The image each of the block's logos shows, by the item's index: its own, or the project's for one with no drawing.
    pub logos: BTreeMap<usize, Image>,
    /// The page's user fields the block's fields read, those with a name.
    pub user: BTreeMap<ecad_model::UserFieldNo, String>,
    /// Whether its fields show what they are filled from, in place of the value.
    pub names: bool,
    /// The texts of the block that may take more lines than one, by the item's index ([`Self::folded_texts`]).
    pub folded: BTreeMap<usize, Folded>,
}

/// A text of a title block that may take more lines than one, on as many as it needs.
#[derive(Debug, Clone, PartialEq)]
pub struct Folded {
    /// The text that was folded: another one is drawn on one line.
    pub value: String,
    pub lines: Vec<String>,
    /// The height of its letters, in millimetres: as it was, or smaller where the box is too low for so many such lines.
    pub mm: f64,
    /// How much narrower its letters are drawn.
    pub squeeze: f64,
    /// Whether the end of it was cut.
    pub cut: bool,
}

impl Folded {
    /// Each line, and how far its middle stands over the middle of them all, in millimetres.
    pub fn placed(&self) -> impl Iterator<Item = (f64, &str)> {
        let middle = (self.lines.len() as f64 - 1.0) / 2.0;
        self.lines.iter().enumerate().map(move |(i, l)| ((middle - i as f64) * self.mm * LINE_STEP, l.as_str()))
    }
}

/// From the foot of one line of a folded text to that of the next, in heights of its letters.
const LINE_STEP: f64 = 1.5;

impl FrameInput {
    /// What `page`'s frame shows in `doc` (`book`: its book order), in `look`, with its text
    /// styles `text` ([`Look::frame_text`], or its [`FrameText::sizes`] for a rule that only reads
    /// the layout).
    pub fn with(doc: &Document, page: PageId, book: &Book, look: &dyn Look, text: FrameText) -> FrameInput {
        let prop = |k: &str| project_text(doc, k).unwrap_or_default();
        let lang = Language::of(doc);
        let own_header = |c: Column| Column { header: c.shown(lang).to_string(), ..c };
        let rev_columns: Vec<Column> = crate::releases::revisions::columns(doc).into_iter().map(own_header).collect();
        let next_page = book.next(page);
        // Checked there, so the frame and the references always use the same sheet:
        // the frame's own sheet first.
        let sheet = ecad_model::document::sheet::sheet_of(doc, page);
        let draw = look.frame_draw(doc, page);
        // The block may be borrowed from another frame (page, page type, frame).
        let id = ecad_model::document::sheet::title_block_style(doc, page);
        let block = captioned(look.title_block(doc, &id, &sheet, &draw.margins, &text), lang);
        let (project, newest) = crate::title_blocks::bind::read(doc, &block.layout);
        let user = crate::title_blocks::bind::user(doc, page, &block.layout);
        let logos = logos(doc, &block.layout);
        let input = FrameInput {
            language: lang,
            sheet,
            unit: doc.settings().length_unit,
            project_title: prop(TITLE),
            customer: prop(CUSTOMER),
            drawing_number: prop(DRAWING_NUMBER),
            status: prop(STATUS),
            page_title: doc.pages().get(&page).map(|p| p.title.to_string()).unwrap_or_default(),
            // Stored as entry keys of the project's list; the title block shows tags.
            function: crate::locations::designations::shown_text(
                doc,
                crate::locations::designations::Aspect::Function,
                crate::locations::designations::inherited_key(doc, page, crate::locations::designations::Aspect::Function).as_deref(),
            ),
            location: crate::locations::designations::shown_text(
                doc,
                crate::locations::designations::Aspect::Location,
                crate::locations::designations::inherited_key(doc, page, crate::locations::designations::Aspect::Location).as_deref(),
            ),
            page: book.number(doc, page),
            rev: crate::releases::revisions::rev_box(doc, false),
            next_page,
            next: next_page.map_or_else(|| "-".to_string(), |n| book.number(doc, n)),
            total: book.order.len().to_string(),
            revisions: revisions(doc, &block.layout, &rev_columns),
            rev_columns,
            pending: false,
            watermark: None,
            watermark_height: print::draft_height(doc),
            thin: crate::defaults::line_weight(doc, &THIN),
            printed: None,
            clouds: Vec::new(),
            text,
            draw,
            block,
            project,
            newest,
            logos,
            user,
            names: false,
            folded: BTreeMap::new(),
        };
        input.folded_texts(doc, look)
    }

    /// The page's number with the count of pages, in the language of the drawings: `2 of 14`. The number alone where it is none of so many,
    /// such as 400 in a book of 14 pages. Empty for a page with no number.
    pub fn sheet_of(&self) -> String {
        let counts = |t: &str| t.parse::<u32>().ok();
        if !counts(&self.page).zip(counts(&self.total)).is_some_and(|(n, all)| (1..=all).contains(&n)) {
            return self.page.clone();
        }
        self.language.said(&crate::checks::Sentence::new("{page} of {total}").with("page", self.page.as_str()).with("total", self.total.as_str()))
    }

    /// This input with the texts of its block that may take more lines than one on as many as they need, as wide as `look` draws them.
    #[must_use]
    pub fn folded_texts(mut self, doc: &Document, look: &dyn Look) -> FrameInput {
        let folded = |item: &BlockItem| {
            let (at, draw, value, low) = match item {
                BlockItem::Text { at, text, draw } if draw.lines > 1 => (at, draw, text.clone(), 0.0),
                BlockItem::Field { at, bind, label, draw, if_empty, .. } if draw.lines > 1 => {
                    let value = crate::title_blocks::bind::shown(crate::title_blocks::bind::value(&self, bind), if_empty);
                    (at, draw, value, crate::title_blocks::caption_room(&self, label.as_deref()))
                }
                _ => return None,
            };
            let kind = if draw.bold { TextKind::TitleMain } else { TextKind::TitleValue };
            let weight = if draw.bold { Weight::Bold } else { Weight::Regular };
            // Measured at the height of its own style, as a text's width follows its height.
            let of = TextStyle { weight, ..look.style(doc, kind, Scope::project()) };
            let wide = |t: &str| look.width(doc, kind, of, t) / of.height;
            fold(&value, draw.size, draw.lines, (at.w - 2.0 * crate::title_blocks::INSET_MM, at.h - low), &wide)
        };
        let all = self.block.layout.items.iter().enumerate();
        self.folded = all.filter_map(|(i, item)| Some((i, folded(item)?))).collect();
        self
    }
}

/// `value` on at most `most` lines in a box of `room` (across and up, in millimetres) at `mm`, its letters as wide as `wide` says for a
/// height of 1; none for a text that takes one line and no more. It takes the fewest lines that hold it, each parted where the longest is
/// shortest, and is made narrower only where `most` lines do not hold it.
pub fn fold(value: &str, mm: f64, most: u8, room: (f64, f64), wide: &dyn Fn(&str) -> f64) -> Option<Folded> {
    let value = value.trim();
    let words: Vec<(&str, f64)> = value.split_whitespace().map(|w| (w, wide(w))).collect();
    if most < 2 || !(mm > 0.0 && room.0 > 0.0 && room.1 > 0.0) || words.is_empty() {
        return None;
    }
    let most = usize::from(most).min(words.len());
    let on = |n: usize| {
        // So many lines, and room over and under them, for the feet of the letters too.
        let mm = if n == 1 { mm } else { mm.min(room.1 / ((n - 1) as f64 * LINE_STEP + 1.8)) };
        let lines = if n == 1 { vec![value.to_string()] } else { parted(&words, wide(" "), n) };
        let longest = lines.iter().map(|l| wide(l)).fold(0.0, f64::max);
        (lines, mm, (room.0 / (longest * mm)).min(1.0))
    };
    let (lines, mm, squeeze) = (1..=most).map(on).find(|(_, _, squeeze)| *squeeze >= 1.0).unwrap_or_else(|| on(most));
    let cut = squeeze < MIN_WIDTH_FACTOR;
    let whole = room.0 / (mm * MIN_WIDTH_FACTOR);
    let lines = if cut { lines.iter().map(|l| cut_to(l, whole, wide)).collect() } else { lines };
    Some(Folded { value: value.to_string(), lines, mm, squeeze: squeeze.max(MIN_WIDTH_FACTOR), cut })
}

/// `words`, each with its width, on `n` lines so that the longest is as short as can be.
fn parted(words: &[(&str, f64)], space: f64, n: usize) -> Vec<String> {
    let run = |from: usize, to: usize| {
        let of = words.get(from..to).unwrap_or_default();
        of.iter().map(|(_, w)| w).sum::<f64>() + space * of.len().saturating_sub(1) as f64
    };
    // For each count of words: the longest line of the best way to part them, and where its last line starts.
    let first: Vec<(f64, Vec<usize>)> = (0..=words.len()).map(|to| (run(0, to), vec![0])).collect();
    let best = (1..n).fold(first, |before, _| {
        let last_from = |to: usize| {
            let ways = before.iter().enumerate().take(to).skip(1).map(|(from, (w, starts))| (w.max(run(from, to)), starts, from));
            let (w, starts, from) = ways.min_by(|a, b| a.0.total_cmp(&b.0))?;
            Some((w, starts.iter().copied().chain([from]).collect()))
        };
        (0..=words.len()).map(|to| last_from(to).unwrap_or((f64::INFINITY, vec![0]))).collect()
    });
    let starts = best.into_iter().last().map(|(_, s)| s).unwrap_or_default();
    let ends = starts.iter().copied().skip(1).chain([words.len()]);
    let line = |(from, to): (usize, usize)| words.get(from..to).unwrap_or_default().iter().map(|(w, _)| *w).collect::<Vec<_>>().join(" ");
    starts.iter().copied().zip(ends).map(line).collect()
}

/// `text`, or as much of it as `room` holds with `…` at its end.
fn cut_to(text: &str, room: f64, wide: &dyn Fn(&str) -> f64) -> String {
    if wide(text) <= room {
        return text.to_string();
    }
    let ends: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
    let shorter = ends.iter().rev().map(|i| format!("{}…", text.get(..*i).unwrap_or_default().trim_end()));
    shorter.into_iter().find(|t| wide(t) <= room).unwrap_or_else(|| "…".to_string())
}

/// The newest issued revisions, as many as the tables of `layout` can show, each with its values in the order of `columns`.
fn revisions(doc: &Document, layout: &TitleBlockLayout, columns: &[Column]) -> Vec<Vec<String>> {
    let rows = layout.items.iter().filter_map(|i| match i {
        BlockItem::RevTable { rows: RevRows::Count(rows), .. } => Some(*rows),
        _ => None,
    });
    let rows = usize::from(rows.max().unwrap_or(0).min(ecad_model::objects::title_block::MAX_TABLE_ROWS));
    // Dates as the project prints them (`print.date_format`).
    let issued = crate::releases::revisions::issued(doc);
    issued.iter().take(rows).map(|r| columns.iter().map(|c| r.printed(doc, &c.field)).collect()).collect()
}

/// The image each logo of `layout` shows, by the item's index: the one it names, or the project's when it has no drawing of
/// its own.
fn logos(doc: &Document, layout: &TitleBlockLayout) -> BTreeMap<usize, Image> {
    let shown = |item: &BlockItem| match item {
        BlockItem::Logo { image: Some(id), .. } => doc.images().get(id),
        BlockItem::Logo { image: None, prims, .. } if prims.is_empty() => project_logo(doc),
        _ => None,
    };
    layout.items.iter().enumerate().filter_map(|(i, item)| Some((i, shown(item)?.clone()))).collect()
}

/// The project's logo, or the company's ([`crate::images::logo`]).
pub fn project_logo(doc: &Document) -> Option<&Image> {
    doc.images().get(&crate::images::logo(doc)?.image)
}

/// `block` with the captions that are the fields' own, in `lang`. A typed one is a person's words.
fn captioned(mut block: FrameBlock, lang: Language) -> FrameBlock {
    let own = |i: &BlockItem| matches!(i, BlockItem::Field { own_caption: true, .. });
    if block.layout.items.iter().any(own) {
        for item in &mut std::sync::Arc::make_mut(&mut block.layout).items {
            if let BlockItem::Field { label, own_caption: own_caption @ true, bind, .. } = item {
                (*label, *own_caption) = (Some(caption(bind, lang)), false);
            }
        }
    }
    block
}

/// The caption of field `b` in `lang`.
pub fn caption(b: &Binding, lang: Language) -> String {
    match (b, lang) {
        // `Size` over a wire is another word than `Size` of the sheet.
        (Binding::Print(PrintField::Sheet), l) if l != Language::English => l.say("Sheet size").to_string(),
        _ => lang.say(&crate::title_blocks::bind::caption(b)).to_string(),
    }
}

impl FrameInput {
    /// This input, `page`'s, as of `when`: the Rev box marked as the project's `revisions.pending` says, the watermark while
    /// the drawing is not what its newest issued revision holds, the day when the pages say it, and the clouds shown.
    pub fn as_of(mut self, doc: &Document, page: PageId, when: AsOf) -> FrameInput {
        self.pending = when.pending;
        self.clouds = crate::releases::clouds::triangles(doc, page, when.pending, self.text.value.mm);
        self.rev = crate::releases::revisions::rev_box(doc, when.pending);
        let released = !when.pending && doc.project().revisions.iter().any(|r| r.issued);
        let marks = when.marks.unwrap_or_else(|| print::Marks::of_project(doc));
        self.watermark = (marks.watermark && !released).then(|| print::draft_text(doc));
        let day = when.date.filter(|_| marks.print_date);
        self.printed = day.map(|d| {
            let shown = print::date_text(doc, &d.format("%Y-%m-%d").to_string());
            Language::of(doc).said(&crate::checks::Sentence::new("Printed {date}").with("date", shown))
        });
        self
    }

    /// This input on another sheet than its page has, `page` giving the frame: with the block that is drawn there, in `look`. A block a person made
    /// that is too wide for that sheet gives way to that of the frame `sheet`.
    #[must_use]
    pub fn on_sheet(mut self, doc: &Document, page: PageId, look: &dyn Look, sheet: SheetSpec) -> FrameInput {
        let id = ecad_model::document::sheet::title_block_style(doc, page);
        let wide = ecad_model::document::sheet::frame_width(&sheet, &self.draw.margins);
        let mut block = look.title_block(doc, &id, &sheet, &self.draw.margins, &self.text);
        if block.layout.size.0 > wide {
            let own = ecad_model::StyleRef::Builtin("sheet".to_string());
            block = look.title_block(doc, &own, &sheet, &self.draw.margins, &self.text);
        }
        self.sheet = sheet;
        self.with_block(doc, block, look)
    }

    /// This input as it is in frame style `id`, drawn as `draw` on `sheet`: with that frame's title block, in `look`.
    #[must_use]
    pub fn in_frame(mut self, doc: &Document, id: &ecad_model::StyleRef, draw: FrameDraw, sheet: SheetSpec, look: &dyn Look) -> FrameInput {
        let mut block = look.title_block(doc, id, &sheet, &draw.margins, &self.text);
        // The weights of `draw`, which may be of a frame being changed.
        (block.border, block.inner) = (draw.border, draw.inner);
        (self.draw, self.sheet) = (draw, sheet);
        self.with_block(doc, block, look)
    }

    /// This input with the title block `layout`, laid out already, and what its fields read.
    #[must_use]
    pub fn with_layout(self, doc: &Document, layout: TitleBlockLayout, look: &dyn Look) -> FrameInput {
        let block = FrameBlock { layout: layout.into(), ..self.block.clone() };
        self.with_block(doc, block, look)
    }

    /// This input with `block`, and what its fields and its tables read.
    fn with_block(mut self, doc: &Document, block: FrameBlock, look: &dyn Look) -> FrameInput {
        self.block = captioned(block, Language::of(doc));
        (self.project, self.newest) = crate::title_blocks::bind::read(doc, &self.block.layout);
        self.logos = logos(doc, &self.block.layout);
        self.revisions = revisions(doc, &self.block.layout, &self.rev_columns);
        self.folded_texts(doc, look)
    }

    /// The keep-out strip at the bottom of the frame, mm: the block's height
    /// (that of the base's for one with no size), never more than the frame's height. As
    /// `ecad_model::document::sheet::keep_out`.
    pub fn keep_out(&self) -> f64 {
        let h = self.block.layout.height().unwrap_or_else(ecad_model::document::sheet::title_block_height);
        let m = self.draw.margins;
        h.min((f64::from(self.sheet.height) - m.bottom - m.top).max(0.0))
    }
}

/// Whether `ops` can change the frame of `page`, whose frame last showed `shown`:
/// [`touched_by`] on each of their effects.
pub fn touches(ops: &[Op], page: PageId, shown: &FrameInput) -> bool {
    ecad_model::document::effect::Effects::of(ops).iter().any(|e| touched_by(e, page, shown))
}

/// Whether `effect` can change the frame of `page`, whose frame last showed `shown`
/// the frame and title block rows, `FrameView`). Every effect not listed
/// changes nothing there.
pub fn touched_by(effect: &ecad_model::document::effect::Effect<'_>, page: PageId, shown: &FrameInput) -> bool {
    use ecad_model::document::effect::Effect;
    match effect {
        Effect::DeviceLink { .. } => false,
        Effect::Settings { before, after } => before.sheet != after.sheet || before.length_unit != after.length_unit || before.logo != after.logo,
        // The picture of a logo it shows.
        Effect::Image { before, .. } => before.is_some_and(|i| shown.logos.values().any(|l| l == i)),
        // Only what the title block shows: its fields, the defaults pages inherit, and issuing.
        // A text size or the font (the `text.` keys).
        Effect::Prop { object: ObjectRef::Project | ObjectRef::Standard, key, .. } if ecad_model::look::is_reserved_key(key.raw) => true,
        // The frame style choice, and any frame or text style record (the frame's
        // look and its texts' styles).
        Effect::Prop { object: ObjectRef::Project | ObjectRef::Standard, key, .. } if key.raw == ecad_model::document::sheet::FRAME_STYLE_KEY => true,
        // The rows and columns of a title block that have their size there.
        Effect::Prop { object: ObjectRef::Project | ObjectRef::Standard, key, .. }
            if crate::defaults::pages::TITLE_BLOCK_ENTRIES.iter().any(|e| e.key == key.raw) =>
        {
            true
        }
        // The watermark, the print date, how dates read, which clouds are shown and the lines of their triangles.
        Effect::Prop { object: ObjectRef::Project | ObjectRef::Standard, key, .. }
            if [&print::DRAFT, &print::DRAFT_TEXT, &print::DRAFT_HEIGHT, &print::PRINT_DATE, &print::DATE_FORMAT, &print::CURRENT_CLOUDS, &THIN]
                .iter()
                .any(|e| e.key == key.raw) =>
        {
            true
        }
        // A page type's sheet, frame, title block or zones.
        Effect::Style { catalogue, .. } => {
            *catalogue == ecad_model::StyleCatalogue::Frame
                || *catalogue == ecad_model::StyleCatalogue::Text
                || *catalogue == ecad_model::StyleCatalogue::Page
        }
        // Switching one standard for another may change its frame records and
        // its `print.frame.style`.
        Effect::Standard { changed } => *changed,
        // A user field the block shows gets a name or loses it.
        Effect::FieldRule { field, .. } if field.object() == ecad_model::objects::fields::Object::Page => {
            shown.block.layout.bindings().filter_map(crate::title_blocks::bind::user_no).any(|n| Some(n) == field.user_no())
        }
        Effect::FieldRule { .. } | Effect::CheckChoice | Effect::BomOrder | Effect::OutputSet => false,
        // The location of a report's page is its report's.
        Effect::Report => true,
        // An issue (the Rev box and the table), the project's info, the project's
        // default, or a tag the block shows renamed
        Effect::Project { before, after } if crate::releases::revisions::issue_changed(before, after) || before.info != after.info => true,
        Effect::Project { before, after } => crate::locations::designations::Aspect::ALL
            .into_iter()
            .any(|a| crate::locations::designations::default_key(before, a) != crate::locations::designations::default_key(after, a)),
        Effect::Designation { .. } => crate::locations::designations::Aspect::ALL.into_iter().any(|a| {
            let field = match a {
                crate::locations::designations::Aspect::Function => &shown.function,
                crate::locations::designations::Aspect::Location => &shown.location,
            };
            std::iter::once(field).chain(shown.project.values()).any(|v| crate::locations::designations::could_show(effect, a, v))
        }),
        // A project key the block's fields read (its bound key
        // set), and the revision settings; any other key redraws
        // nothing.
        Effect::Prop { object: ObjectRef::Project, key, .. } => {
            shown.project.contains_key(key.raw)
                || key.raw == crate::releases::revisions::COLUMNS_KEY
                || key.raw == crate::releases::revisions::PENDING_KEY
        }
        Effect::Prop { object: ObjectRef::Page(p), .. } => *p == page,
        // A page changed in place; a folder move changes the book order (Next,
        // the numbers of unnumbered pages), a number the Next box of the page before it.
        Effect::Page { id, before: Some(b), after: Some(a), index_before: None, index_after: None } => {
            let ch = b.change(a);
            *id == page || ch.folder || (ch.number && shown.next_page == Some(*id))
        }
        // A page removed and added again: renamed in place changes only its own title box; moved
        // changes the book order (Next, and the numbers of unnumbered pages).
        Effect::Page { id, before: Some(_), after: Some(_), index_before, index_after } => *id == page || index_before != index_after,
        Effect::Page { .. } | Effect::Folder { .. } | Effect::Version { .. } => true,
        Effect::Prop { .. }
        | Effect::Layer { .. }
        | Effect::Item { .. }
        | Effect::Device { .. }
        | Effect::DeviceDefinition { .. }
        | Effect::ConnectionPoint { .. }
        | Effect::Rep { .. }
        | Effect::Wire { .. }
        | Effect::Route { .. }
        | Effect::Cable { .. }
        | Effect::Aid { .. }
        | Effect::LoosePart { .. }
        | Effect::Enclosure { .. }
        | Effect::PanelItem { .. }
        | Effect::Underlay { .. }
        | Effect::Attachment { .. }
        | Effect::PlacedImage { .. }
        | Effect::Definition { .. } => false,
    }
}

/// Roughly how wide a character of the standard font is, per unit height.
pub const CHAR_WIDTH: f64 = 0.8;

/// The narrowest width factor a title-block text is squeezed to before it is cut.
const MIN_WIDTH_FACTOR: f64 = 0.6;

/// How wide `value` is at `height`, mm, before it is narrowed.
pub fn wide(value: &str, height: f64) -> f64 {
    value.chars().count().max(1) as f64 * height * CHAR_WIDTH
}

/// `value` fitted in `room` mm at `height`: narrowed down to
/// `MIN_WIDTH_FACTOR`, then cut with `…`.
pub fn fit(value: &str, height: f64, room: Option<f64>) -> (String, f64) {
    let Some(room) = room.filter(|r| *r > 0.0) else { return (value.to_string(), 1.0) };
    let wide = wide(value, height);
    if wide <= room {
        return (value.to_string(), 1.0);
    }
    let wf = room / wide;
    if wf >= MIN_WIDTH_FACTOR {
        return (value.to_string(), wf);
    }
    let keep = ((room / (height * CHAR_WIDTH * MIN_WIDTH_FACTOR)).floor() as usize).saturating_sub(1).max(1);
    let mut s: String = value.chars().take(keep).collect();
    s.push('…');
    (s, MIN_WIDTH_FACTOR)
}
