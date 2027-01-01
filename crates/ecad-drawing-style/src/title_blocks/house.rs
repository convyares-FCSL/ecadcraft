//! The built-in house block.
//!
//! Our own arrangement of what a good drawing's title block holds: a revision grid with an ECR
//! column, a red status field, the function and location, page, next and total counters, the
//! page title and the drawing number, a logo box with the company under it. Its height is what the libraries give
//! (`page.title_block.height`). Columns from the right: counters, drawing (with its Rev box) and project; the revision
//! table takes the rest, and is left out on a frame too narrow for it. Three rows, the bottom one taking what the two
//! above leave. The columns' and rows' sizes are defaults ([`Sizes`]).
//!
//! The text sizes are the frame's text styles (`FrameText`), so Standards ▸ Text styles still
//! changes them on the built-in.

use ecad_model::document::project::{InfoField, RevField};
use ecad_model::objects::title_block::{
    Align, Binding, BlockItem, IfEmpty, Ink, LineWeight, MAX_TEXT_MM, MIN_TEXT_MM, Newest, PageField, PrintField, ProjectKey, Rect, RevisionColumn,
    TextDraw, TitleBlockLayout,
};

use ecad_electrical::defaults::pages;
use ecad_model::Document;
use ecad_model::look::FrameText;
use ecad_model::registry::{Entry, Scope, resolve};

/// The sizes of the block a project or its standard may set, in millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sizes {
    /// The height of the block.
    height: f64,
    /// The two rows from the top; the third takes what they leave of the block's height.
    top: f64,
    middle: f64,
    /// The columns, right to left, and the Rev box inside the drawing column.
    counters: f64,
    drawing: f64,
    project: f64,
    rev: f64,
    revision_rows: u8,
}

impl Sizes {
    /// `doc`'s sizes (its project's, its standard's, the built-in).
    pub fn of(doc: &Document) -> Sizes {
        let n = |e: &Entry| resolve(doc, e, Scope::project()).number();
        Sizes {
            height: doc.title_block_height(),
            top: n(&pages::TITLE_TOP_ROW),
            middle: n(&pages::TITLE_MIDDLE_ROW),
            counters: n(&pages::TITLE_PAGE_COLUMN),
            drawing: n(&pages::TITLE_DRAWING_COLUMN),
            project: n(&pages::TITLE_PROJECT_COLUMN),
            rev: n(&pages::TITLE_REV_BOX),
            revision_rows: n(&pages::TITLE_REVISION_ROWS).round() as u8,
        }
    }
}

/// Narrowest revision table the house block keeps (mm).
pub(crate) const MIN_TABLE_MM: f64 = 55.0;
/// The narrowest the columns get on a small sheet with wide margins (mm).
const MIN_WIDTH_MM: f64 = 100.0;
/// The share of the project column the Customer box, with the logo over it, takes.
const CUSTOMER_SHARE: f64 = 0.5625;

fn draw(size: f64, bold: bool, align: Align) -> TextDraw {
    // The text styles keep their own bounds; a block keeps its own.
    let size = if size.is_finite() { size.clamp(MIN_TEXT_MM, MAX_TEXT_MM) } else { MIN_TEXT_MM };
    TextDraw { size: (size * 100.0).round() / 100.0, bold, align, colour: Ink::Ink }
}

fn field(at: Rect, bind: Binding, label: &str, draw: TextDraw) -> BlockItem {
    BlockItem::Field { at, bind, label: Some(label.to_string()), draw, if_empty: IfEmpty::Blank }
}

fn page(f: PageField) -> Binding {
    Binding::Page(f)
}

fn info(f: InfoField) -> Binding {
    Binding::Project(ProjectKey::of_info(f))
}

fn line(a: (f64, f64), b: (f64, f64)) -> BlockItem {
    BlockItem::Line { a, b, weight: LineWeight::Thin }
}

/// The house block for a frame `width` mm wide, with `text`'s sizes and its own `sizes`. The revision table takes what the three columns leave.
/// A frame that leaves it less than [`MIN_TABLE_MM`] (portrait A4, Letter and Legal) has none, its Rev box still says the
/// revision, and the columns share the whole width.
pub fn house(width: f64, text: &FrameText, sizes: &Sizes) -> TitleBlockLayout {
    let columns = sizes.counters + sizes.drawing + sizes.project;
    let w = if width.is_finite() { width.max(MIN_WIDTH_MM) } else { columns };
    let table = w >= columns + MIN_TABLE_MM;
    let share = if table { 1.0 } else { w / columns };
    let [counters, drawing, project, rev] = [sizes.counters, sizes.drawing, sizes.project, sizes.rev].map(|c| c * share);
    let (function, customer) = ((sizes.drawing - sizes.rev) / 2.0 * share, sizes.project * CUSTOMER_SHARE * share);
    let h = sizes.height;
    let r = w;
    let (xc, xd, xp) = (r - counters, r - counters - drawing, (r - counters - drawing - project).max(0.0));
    let (y1, y2) = (h - sizes.top, h - sizes.top - sizes.middle);
    // The site and the project number share the top row, one over the other.
    let half = sizes.top / 2.0;
    let value = text.value.mm;
    let main = text.main.mm;
    let mut items = vec![
        BlockItem::Line { a: (0.0, h), b: (r, h), weight: LineWeight::Thick },
        // Column dividers, full height.
        line((xc, 0.0), (xc, h)),
        line((xd, 0.0), (xd, h)),
        line((xp, 0.0), (xp, h)),
        // Row dividers of the three right columns.
        line((xp, y1), (r, y1)),
        line((xp, y2), (r, y2)),
        // Drawing column: Drawing no. | Rev, then Function | Location | Size.
        line((xc - rev, y2), (xc - rev, y1)),
        line((xd + function, 0.0), (xd + function, y2)),
        line((xc - rev, 0.0), (xc - rev, y2)),
        // Project column: the logo | Site over Project number, then Customer | Status.
        line((xp + customer, y1), (xp + customer, h)),
        line((xp + customer, y1 + half), (xd, y1 + half)),
        line((xp + customer, 0.0), (xp + customer, y2)),
        // Counters.
        field(Rect::new(xc, y1, counters, sizes.top), page(PageField::Number), "Page", draw(text.page.mm, text.page.bold(), Align::Centre)),
        field(Rect::new(xc, y2, counters, sizes.middle), page(PageField::Next), "Next", draw(value, text.value.bold(), Align::Centre)),
        field(Rect::new(xc, 0.0, counters, y2), page(PageField::Total), "Of", draw(value, text.value.bold(), Align::Centre)),
        // Drawing.
        field(Rect::new(xd, y1, drawing, sizes.top), page(PageField::Title), "Title", draw(main, text.main.bold(), Align::Left)),
        field(
            Rect::new(xd, y2, drawing - rev, sizes.middle),
            info(InfoField::DrawingNumber),
            "Drawing no.",
            draw(main, text.main.bold(), Align::Left),
        ),
        field(
            Rect::new(xc - rev, y2, rev, sizes.middle),
            Binding::Revision(RevisionColumn::Field(RevField::Rev)),
            "Rev",
            draw(text.rev.mm, text.rev.bold(), Align::Centre),
        ),
        field(Rect::new(xd, 0.0, function, y2), page(PageField::Function), "Function", draw(value, text.value.bold(), Align::Left)),
        field(Rect::new(xd + function, 0.0, function, y2), page(PageField::Location), "Location", draw(value, text.value.bold(), Align::Left)),
        field(Rect::new(xc - rev, 0.0, rev, y2), Binding::Print(PrintField::Sheet), "Size", draw(value, text.value.bold(), Align::Centre)),
        // Project: a logo box and the company, the site and the number, the title, the customer and the status.
        BlockItem::Logo { at: Rect::new(xp + 2.0, y1 + 4.0, customer - 4.0, sizes.top - 5.0), name: String::new(), prims: Vec::new(), image: None },
        BlockItem::Field {
            at: Rect::new(xp + 2.0, y1 + 0.5, customer - 4.0, 3.0),
            bind: info(InfoField::Company),
            label: None,
            draw: draw(text.caption.mm, text.caption.bold(), Align::Centre),
            if_empty: IfEmpty::Blank,
        },
        field(
            Rect::new(xp + customer, y1 + half, project - customer, half),
            info(InfoField::Site),
            "Site",
            draw(value, text.value.bold(), Align::Left),
        ),
        field(
            Rect::new(xp + customer, y1, project - customer, half),
            info(InfoField::ProjectNumber),
            "Project number",
            draw(value, text.value.bold(), Align::Left),
        ),
        field(Rect::new(xp, y2, project, sizes.middle), info(InfoField::Title), "Project title", draw(main, text.main.bold(), Align::Left)),
        field(Rect::new(xp, 0.0, customer, y2), info(InfoField::Customer), "Customer", draw(value, text.value.bold(), Align::Left)),
    ];
    if table {
        // Its header and rows, the newest at the top.
        items.push(BlockItem::RevTable { at: Rect::new(0.0, 0.0, xp, h), rows: sizes.revision_rows, header: true, newest: Newest::Top });
    }
    let mut status = draw(value, text.value.bold(), Align::Left);
    status.colour = Ink::Red;
    items.push(field(Rect::new(xp + customer, 0.0, project - customer, y2), info(InfoField::Status), "Status", status));
    TitleBlockLayout { size: (w, h), items }
}
