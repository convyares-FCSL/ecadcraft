//! The built-in house block.
//!
//! Our own arrangement of what a good drawing's title block holds: a revision grid with an ECR
//! column, a red status field, the function and location, page, next and total counters, the
//! page title and the drawing number, a logo box with the company under it. 40 mm high, as the standard block,
//! so nothing on a page moves. Columns from the right: counters 30 mm, drawing 90 mm (its Rev box 25 mm), project
//! 80 mm; the revision table takes the rest, and is left out on a frame too narrow for it. Rows from the top: 15, 12.5 and 12.5 mm.
//!
//! The text sizes are the frame's text styles (`FrameText`), so Standards ▸ Text styles still
//! changes them on the built-in.

use ecad_model::document::project::{InfoField, RevField};
use ecad_model::document::sheet::TITLE_BLOCK_MM;
use ecad_model::objects::title_block::{
    Align, Binding, BlockItem, IfEmpty, Ink, LineWeight, MAX_TEXT_MM, MIN_TEXT_MM, Newest, PageField, PrintField, ProjectKey, Rect, RevisionColumn,
    TextDraw, TitleBlockLayout,
};

use ecad_electrical::pages::frames::TABLE_ROWS;
use ecad_model::look::FrameText;

/// Widths of the fixed columns, right to left (mm).
pub(crate) const COUNTERS_MM: f64 = 30.0;
pub(crate) const DRAWING_MM: f64 = 90.0;
pub(crate) const PROJECT_MM: f64 = 80.0;
/// The Rev box's width (mm): wide enough for `E (draft)` at the Rev size.
pub(crate) const REV_MM: f64 = 25.0;
/// Heights of the rows, top to bottom (mm).
pub(crate) const TOP_ROW_MM: f64 = 15.0;
pub(crate) const ROW_MM: f64 = 12.5;
/// Narrowest revision table the house block keeps (mm).
pub(crate) const MIN_TABLE_MM: f64 = 55.0;
/// The three columns, and the narrowest they get on a small sheet with wide margins (mm).
const WIDTH_MM: f64 = COUNTERS_MM + DRAWING_MM + PROJECT_MM;
const MIN_WIDTH_MM: f64 = 100.0;
/// The Function and Location boxes, and the Customer box with the logo over it (mm).
const FUNCTION_MM: f64 = 32.5;
const CUSTOMER_MM: f64 = 45.0;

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

/// The house block for a frame `width` mm wide, with `text`'s sizes. The revision table takes what the three columns leave.
/// A frame that leaves it less than [`MIN_TABLE_MM`] (portrait A4, Letter and Legal) has none, its Rev box still says the
/// revision, and the columns share the whole width.
pub fn house(width: f64, text: &FrameText) -> TitleBlockLayout {
    let w = if width.is_finite() { width.max(MIN_WIDTH_MM) } else { WIDTH_MM };
    let table = w >= WIDTH_MM + MIN_TABLE_MM;
    let share = if table { 1.0 } else { w / WIDTH_MM };
    let [counters, drawing, project, rev] = [COUNTERS_MM, DRAWING_MM, PROJECT_MM, REV_MM].map(|c| c * share);
    let (function, customer) = (FUNCTION_MM * share, CUSTOMER_MM * share);
    let h = TITLE_BLOCK_MM;
    let r = w;
    let (xc, xd, xp) = (r - counters, r - counters - drawing, (r - counters - drawing - project).max(0.0));
    let (y1, y2) = (h - TOP_ROW_MM, h - TOP_ROW_MM - ROW_MM);
    // The site and the project number share the top row, one over the other.
    let half = TOP_ROW_MM / 2.0;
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
        field(Rect::new(xc, y1, counters, TOP_ROW_MM), page(PageField::Number), "Page", draw(text.page.mm, text.page.bold(), Align::Centre)),
        field(Rect::new(xc, y2, counters, ROW_MM), page(PageField::Next), "Next", draw(value, text.value.bold(), Align::Centre)),
        field(Rect::new(xc, 0.0, counters, ROW_MM), page(PageField::Total), "Of", draw(value, text.value.bold(), Align::Centre)),
        // Drawing.
        field(Rect::new(xd, y1, drawing, TOP_ROW_MM), page(PageField::Title), "Title", draw(main, text.main.bold(), Align::Left)),
        field(Rect::new(xd, y2, drawing - rev, ROW_MM), info(InfoField::DrawingNumber), "Drawing no.", draw(main, text.main.bold(), Align::Left)),
        field(
            Rect::new(xc - rev, y2, rev, ROW_MM),
            Binding::Revision(RevisionColumn::Field(RevField::Rev)),
            "Rev",
            draw(text.rev.mm, text.rev.bold(), Align::Centre),
        ),
        field(Rect::new(xd, 0.0, function, ROW_MM), page(PageField::Function), "Function", draw(value, text.value.bold(), Align::Left)),
        field(Rect::new(xd + function, 0.0, function, ROW_MM), page(PageField::Location), "Location", draw(value, text.value.bold(), Align::Left)),
        field(Rect::new(xc - rev, 0.0, rev, ROW_MM), Binding::Print(PrintField::Sheet), "Size", draw(value, text.value.bold(), Align::Centre)),
        // Project: a logo box and the company, the site and the number, the title, the customer and the status.
        BlockItem::Logo { at: Rect::new(xp + 2.0, y1 + 4.0, customer - 4.0, TOP_ROW_MM - 5.0), name: String::new(), prims: Vec::new(), image: None },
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
        field(Rect::new(xp, y2, project, ROW_MM), info(InfoField::Title), "Project title", draw(main, text.main.bold(), Align::Left)),
        field(Rect::new(xp, 0.0, customer, ROW_MM), info(InfoField::Customer), "Customer", draw(value, text.value.bold(), Align::Left)),
    ];
    if table {
        // Its header and rows, the newest at the top.
        items.push(BlockItem::RevTable { at: Rect::new(0.0, 0.0, xp, h), rows: TABLE_ROWS as u8, header: true, newest: Newest::Top });
    }
    let mut status = draw(value, text.value.bold(), Align::Left);
    status.colour = Ink::Red;
    items.push(field(Rect::new(xp + customer, 0.0, project - customer, ROW_MM), info(InfoField::Status), "Status", status));
    TitleBlockLayout { size: (w, h), items }
}
