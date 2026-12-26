//! `drawtable`: a table drawn on the active page as plain lines and single-line texts, in one transaction.
//!
//! # Semantics
//! - The result is ordinary drawing: one line per grid line (every row and column edge, across the whole table) and
//!   one free text per filled cell, left-aligned a padding in from the cell's left edge and centred on its row. It
//!   is not a table object: nothing records that these lines and texts were a table, and nothing works it out
//!   later. To change it, edit the lines and texts, or erase it and draw it again.
//! - Each cell's text must fit its cell: a text wider than its column (less the padding on both sides), or taller
//!   than its row, is refused, so a printed table never runs one cell into the next.
//! - Lists that follow the project (devices, cables, terminals…) are generated pages, not drawn tables.

use ecad_model::geometry::units::Radians;
use ecad_model::look::TextKind;
use ecad_model::registry::Scope;
use ecad_model::{Item, ItemId, ItemKind, Op, PageId, Primitive, Pt, TextHAlign, TextVAlign};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::{MAX_COORD, Point};
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;

/// The most columns and rows one table may have.
pub const MAX_COLUMNS: usize = 50;
pub const MAX_ROWS: usize = 200;
/// The widest column and tallest row, in drawing units.
pub const MAX_SIZE: f64 = 1000.0;
/// The longest cell text, in characters.
pub const MAX_CELL: usize = 200;
/// The gap between a cell's left and right edges and its text, in drawing units.
pub const PADDING: f64 = 1.0;

/// What the reply says the drawing is.
pub const PLAIN: &str = "Drawn as plain lines and single-line texts, not an editable table: change it by editing those lines and \
                         texts, or erase it and draw it again.";

/// Refusals.
pub const NO_COLUMNS: &str = "A table needs 1 to 50 columns.";
pub const NO_ROWS: &str = "A table needs 1 to 200 rows.";
pub const BAD_SIZE: &str = "A column width or row height is more than 0 and at most 1000.";
pub const BAD_HEIGHT: &str = "A text height is 0.5 to 10 mm.";

/// A table drawn on the active page in one transaction: its grid as plain lines and each cell's text as a
/// single-line free text. The result is not an editable table: it is ordinary lines and texts, and nothing later
/// treats them as a table. Refused when a cell's text does not fit its cell.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DrawtableParams {
    /// The table's top-left corner.
    pub at: Point,
    /// Each column's width, left to right (1 to 50 columns).
    pub columns: Vec<f64>,
    /// Each row's height, top to bottom (1 to 200 rows).
    pub rows: Vec<f64>,
    /// The cells' texts, row by row and left to right; a row or cell left out, or an empty text, is an empty cell.
    /// One line each, at most 200 characters.
    #[serde(default)]
    pub cells: Vec<Vec<String>>,
    /// The texts' height (default: the free text style's).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<f64>,
}

/// What `drawtable` answers: what it drew, and that it is plain drawing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct DrawtableReply {
    /// The page it is drawn on.
    pub page: PageId,
    /// The grid lines drawn.
    pub lines: Vec<ItemId>,
    /// The cell texts drawn.
    pub texts: Vec<ItemId>,
    /// That the result is plain lines and texts, not an editable table.
    pub note: String,
}
impl Reply for DrawtableReply {}

/// `drawtable`: a table drawn as plain lines and texts.
pub enum Drawtable {}
impl Request for Drawtable {
    const ID: &'static str = "drawtable";
    type Params = DrawtableParams;
    type Reply = DrawtableReply;
}

/// The sizes, checked: finite, more than 0 and at most [`MAX_SIZE`], their count from 1 to `most`.
fn sizes(v: &[f64], most: usize, none: &'static str) -> Result<(), CmdError> {
    if v.is_empty() || v.len() > most {
        return Err(CmdError::input(none));
    }
    if v.iter().any(|s| !(s.is_finite() && *s > 0.0 && *s <= MAX_SIZE)) {
        return Err(CmdError::input(BAD_SIZE));
    }
    Ok(())
}

impl Generic for Drawtable {
    const TITLE: &'static str = "Draw Table";

    fn check(p: &DrawtableParams, _registry: &ecad_model::registry::data::Registry) -> Result<(), CmdError> {
        p.at.within(MAX_COORD, "at")?;
        sizes(&p.columns, MAX_COLUMNS, NO_COLUMNS)?;
        sizes(&p.rows, MAX_ROWS, NO_ROWS)?;
        if p.height.is_some_and(|h| !(0.5..=10.0).contains(&h)) {
            return Err(CmdError::input(BAD_HEIGHT));
        }
        if p.cells.len() > p.rows.len() {
            return Err(CmdError::input(format!("`cells` has {} rows; the table has {}.", p.cells.len(), p.rows.len())));
        }
        for (r, row) in p.cells.iter().enumerate() {
            if row.len() > p.columns.len() {
                return Err(CmdError::input(format!("Row {} has {} cells; the table has {} columns.", r + 1, row.len(), p.columns.len())));
            }
            for (c, text) in row.iter().enumerate() {
                if text.chars().count() > MAX_CELL || text.contains(['\n', '\r']) {
                    return Err(CmdError::input(format!(
                        "The text in row {}, column {} is one line of at most {MAX_CELL} characters.",
                        r + 1,
                        c + 1
                    )));
                }
            }
        }
        Ok(())
    }

    fn run(p: DrawtableParams, cx: &mut Cx<'_>) -> Result<Outcome<DrawtableReply>, CmdError> {
        let at = p.at.within(MAX_COORD, "at")?;
        let page = cx.page.ok_or(CmdError::refused("page view not found"))?;
        let mut style = cx.look.style(cx.doc, TextKind::Free, Scope::project());
        if let Some(h) = p.height {
            style.height = h;
        }
        let height = style.height;
        let width: f64 = p.columns.iter().sum();
        let depth: f64 = p.rows.iter().sum();
        // Column edges left to right, row edges top to bottom.
        let xs: Vec<f64> = std::iter::once(at.x).chain(p.columns.iter().scan(at.x, |x, w| Some(*x + w))).collect();
        let ys: Vec<f64> = std::iter::once(at.y).chain(p.rows.iter().scan(at.y, |y, h| Some(*y - h))).collect();
        let mut ops = Vec::new();
        let line = |ops: &mut Vec<Op>, ids: &mut ecad_model::IdAllocator, a: Pt, b: Pt| -> ItemId {
            let id: ItemId = ids.fresh();
            ops.push(Op::AddItem { id, item: Item { page, style: cx.plain.clone(), kind: ItemKind::Primitive(Primitive::Line { a, b }) } });
            id
        };
        let mut lines = Vec::new();
        for y in &ys {
            lines.push(line(&mut ops, cx.ids, Pt::new(at.x, *y), Pt::new(at.x + width, *y)));
        }
        for x in &xs {
            lines.push(line(&mut ops, cx.ids, Pt::new(*x, at.y), Pt::new(*x, at.y - depth)));
        }
        let mut texts = Vec::new();
        for (r, row) in p.cells.iter().enumerate() {
            for (c, value) in row.iter().enumerate() {
                if value.trim().is_empty() {
                    continue;
                }
                let (Some(x), Some(w), Some(top), Some(h)) = (xs.get(c), p.columns.get(c), ys.get(r), p.rows.get(r)) else { continue };
                let wide = cx.look.width(cx.doc, TextKind::Free, style, value);
                if wide > w - 2.0 * PADDING || height > *h {
                    return Err(CmdError::refused(format!(
                        "The text in row {}, column {} does not fit its cell: it needs {:.1} wide and {:.1} high, the cell holds {:.1} by {:.1}.",
                        r + 1,
                        c + 1,
                        wide + 2.0 * PADDING,
                        height,
                        w,
                        h
                    )));
                }
                let id: ItemId = cx.ids.fresh();
                let text = Primitive::Text {
                    at: Pt::new(x + PADDING, top - h / 2.0),
                    height,
                    rotation: Radians(0.0),
                    value: value.clone(),
                    halign: TextHAlign::Left,
                    valign: TextVAlign::Middle,
                    width: None,
                };
                ops.push(Op::AddItem { id, item: Item { page, style: cx.plain.clone(), kind: ItemKind::Primitive(text) } });
                texts.push(id);
            }
        }
        Ok(Outcome::edit_then("Draw table", ops, move |_| DrawtableReply { page, lines, texts, note: PLAIN.into() }))
    }
}
