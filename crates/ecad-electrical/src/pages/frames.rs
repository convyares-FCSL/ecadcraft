//! What a page's frame and title block show: the
//! frame's input read from the document, its text styles, the update map of what can change it, and
//! fitting a value in its box. Drawing it is `frame`.

use std::collections::BTreeMap;

use ecad_model::document::book::Book;
use ecad_model::document::sheet::SheetSpec;
use ecad_model::{Document, Image, LengthUnit, ObjectRef, Op, PageId};

use ecad_model::objects::title_block::{Binding, BlockItem, PrintField, TitleBlockLayout};

use crate::defaults::lines::THIN;
use crate::defaults::print;
use crate::language::{Language, Prints};
use crate::releases::revisions::Column;
use ecad_model::look::{FrameBlock, FrameDraw, FrameText, Look};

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
    /// How high the project's built-in block is, mm.
    pub builtin_height: f64,
    /// The project properties the block's fields read, by key (empty when unset): the
    /// block's bound key set.
    pub project: BTreeMap<String, String>,
    /// The newest issued revision's fields the block's fields read (besides `rev`).
    pub newest: BTreeMap<String, String>,
    /// The image each of the block's logos shows, by the item's index: its own, or the project's for one with no drawing.
    pub logos: BTreeMap<usize, Image>,
    /// The page's user fields the block's fields read, those with a name.
    pub user: BTreeMap<ecad_model::UserFieldNo, String>,
}

impl FrameInput {
    /// What `page`'s frame shows in `doc` (`book`: its book order), in `look`, with its text
    /// styles `text` ([`Look::frame_text`], or its [`FrameText::sizes`] for a rule that only reads
    /// the layout).
    pub fn with(doc: &Document, page: PageId, book: &Book, look: &dyn Look, text: FrameText) -> FrameInput {
        let prop = |k: &str| project_text(doc, k).unwrap_or_default();
        let issued = crate::releases::revisions::issued(doc);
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
        // The rows the block's tables can show.
        let rows = block
            .layout
            .items
            .iter()
            .filter_map(|i| match i {
                ecad_model::objects::title_block::BlockItem::RevTable { rows, .. } => Some(usize::from(*rows)),
                _ => None,
            })
            .max()
            .unwrap_or(0)
            .min(usize::from(ecad_model::objects::title_block::MAX_TABLE_ROWS));
        FrameInput {
            builtin_height: doc.title_block_height(),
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
            // Dates as the project prints them (`print.date_format`).
            revisions: issued.iter().take(rows).map(|r| rev_columns.iter().map(|c| r.printed(doc, &c.field)).collect()).collect(),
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
        }
    }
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

/// The project's logo.
pub fn project_logo(doc: &Document) -> Option<&Image> {
    doc.images().get(&doc.settings().logo?)
}

/// `block` with its captions in `lang`, when it is the built-in one: those of a block a person made are their words.
fn captioned(mut block: FrameBlock, lang: Language) -> FrameBlock {
    if !block.builtin || lang == Language::English {
        return block;
    }
    for item in &mut std::sync::Arc::make_mut(&mut block.layout).items {
        if let BlockItem::Field { label: Some(label), bind, .. } = item {
            // `Size` over a wire is another word than `Size` of the sheet.
            let english = if *bind == Binding::Print(PrintField::Sheet) { "Sheet size" } else { label.as_str() };
            *label = lang.say(english).to_string();
        }
    }
    block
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
    /// that is too wide for that sheet gives way to the built-in one.
    #[must_use]
    pub fn on_sheet(mut self, doc: &Document, page: PageId, look: &dyn Look, sheet: SheetSpec) -> FrameInput {
        let id = ecad_model::document::sheet::title_block_style(doc, page);
        let wide = ecad_model::document::sheet::frame_width(&sheet, &self.draw.margins);
        let mut block = look.title_block(doc, &id, &sheet, &self.draw.margins, &self.text);
        if !block.builtin && block.layout.size.0 > wide {
            let own = ecad_model::StyleRef::Builtin("sheet".to_string());
            block = look.title_block(doc, &own, &sheet, &self.draw.margins, &self.text);
            self.draw.block = ecad_model::objects::styles::frame::BlockAt::BottomFull;
        }
        self.with_block(doc, block, sheet)
    }

    /// This input as it is in frame style `id`, drawn as `draw` on `sheet`: with that frame's title block, in `look`.
    #[must_use]
    pub fn in_frame(mut self, doc: &Document, id: &ecad_model::StyleRef, draw: FrameDraw, sheet: SheetSpec, look: &dyn Look) -> FrameInput {
        let block = look.title_block(doc, id, &sheet, &draw.margins, &self.text);
        self.draw = draw;
        self.with_block(doc, block, sheet)
    }

    /// This input with `block` on `sheet`, and what its fields read.
    fn with_block(mut self, doc: &Document, block: FrameBlock, sheet: SheetSpec) -> FrameInput {
        self.block = captioned(block, Language::of(doc));
        (self.project, self.newest) = crate::title_blocks::bind::read(doc, &self.block.layout);
        self.logos = logos(doc, &self.block.layout);
        self.sheet = sheet;
        self
    }

    /// The keep-out strip at the bottom of the frame, mm: the block's height
    /// (the built-in's 40 mm), never more than the frame's height. As
    /// `ecad_model::document::sheet::keep_out`.
    pub fn keep_out(&self) -> f64 {
        let h = self.block.layout.height().unwrap_or(self.builtin_height);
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
        // The built-in title block's rows and columns.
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
