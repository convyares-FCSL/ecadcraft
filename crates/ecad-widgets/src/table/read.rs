//! The table's look for a page of text: a heading row and rows as high as their longest cell. The caller lays out and
//! draws the words of a row, so a cell can hold links; [`crate::table::Table`] draws its own heading and row lines with
//! the same functions.
//!
//! Excluded: sorting, picking and editing. A list a person works in is a [`crate::table::Table`].

use egui::{Painter, Rangef, Rect, Role, Sense, Stroke, Ui, WidgetInfo, pos2, vec2};

use crate::color;
use crate::table::Align;
use crate::table::cells;
use crate::tokens::{line, size, space, ui_type};

/// The room a cell keeps free at its left and right, and over and under its words: a row of one line is as high as a
/// table's.
pub const PAD: egui::Vec2 = vec2(space::M, (size::ROW_TABLE - ui_type::BODY.line) / 2.0);

/// The narrowest a column is made, its padding with it.
const LEAST: f32 = 64.0;

/// How wide each column is drawn in a table `wide` wide, from the width `natural` its longest cell has on one line, its
/// padding with it. Columns that ask for less than an equal share keep what they ask for, and the others share the rest;
/// where there is room for all of them, the last column takes what is left.
pub fn widths(natural: &[f32], wide: f32) -> Vec<f32> {
    let mut out: Vec<Option<f32>> = vec![None; natural.len()];
    let (mut room, mut left) = (wide, natural.len());
    while left > 0 {
        let share = room / left as f32;
        let mut settled = false;
        for (w, asked) in out.iter_mut().zip(natural).filter(|(w, _)| w.is_none()) {
            let asked = asked.max(LEAST);
            if asked <= share {
                *w = Some(asked);
                room -= asked;
                left -= 1;
                settled = true;
            }
        }
        if !settled {
            out.iter_mut().filter(|w| w.is_none()).for_each(|w| *w = Some(share.max(LEAST)));
            break;
        }
    }
    let mut out: Vec<f32> = out.into_iter().flatten().collect();
    let spare = wide - out.iter().sum::<f32>();
    if let Some(last) = out.last_mut() {
        *last += spare.max(0.0);
    }
    out
}

/// Each column's part of `row`.
pub fn cells_of(row: Rect, widths: &[f32]) -> impl Iterator<Item = Rect> {
    widths.iter().scan(row.left(), move |x, w| {
        let r = Rect::from_min_size(pos2(*x, row.top()), vec2(*w, row.height()));
        *x += w;
        Some(r)
    })
}

/// The heading row in `row`.
pub fn head(ui: &Ui, row: Rect, widths: &[f32], titles: &[&str]) {
    let ink = color(crate::SHELL.text_2);
    for (i, (cell, title)) in cells_of(row, widths).zip(titles).enumerate() {
        ui.interact(cell, ui.scope_id().with(("head", i)), Sense::hover()).widget_info(|| WidgetInfo::labeled(Role::ColumnHeader, true, *title));
        let g = cells::fitted(ui, title, ui_type::CAPTION, ink, cell.width() - 2.0 * PAD.x);
        ui.painter().galley(cells::place(cell, g.size(), Align::Left), g, ink);
    }
    head_line(ui.painter(), row.x_range(), row.bottom());
}

/// The ground of a row under its words, with the line under it.
pub fn ground(ui: &Ui, row: Rect, hovered: bool) {
    if hovered {
        ui.painter().rect_filled(row, 0.0, color(crate::SHELL.hover));
    }
    row_line(ui.painter(), row.x_range(), row.bottom());
}

/// The line under a table's heading row.
pub(crate) fn head_line(p: &Painter, across: Rangef, bottom: f32) {
    p.hline(across, bottom - 0.5, Stroke::new(line::HAIRLINE_PX, color(crate::SHELL.line_strong)));
}

/// The line under a table's row.
pub(crate) fn row_line(p: &Painter, across: Rangef, bottom: f32) {
    p.hline(across, bottom - 0.5, Stroke::new(line::HAIRLINE_PX, color(crate::SHELL.line)));
}

#[cfg(test)]
mod tests {
    use super::widths;

    #[test]
    fn a_short_column_keeps_its_width_and_the_long_ones_share_the_rest() {
        assert_eq!(widths(&[100.0, 100.0], 600.0), [100.0, 500.0], "the last one takes what is left");
        assert_eq!(widths(&[100.0, 900.0, 900.0], 500.0), [100.0, 200.0, 200.0]);
        assert_eq!(widths(&[10.0, 900.0], 500.0), [64.0, 436.0]);
        assert_eq!(widths(&[900.0; 3], 90.0), [64.0; 3], "never narrower than can be read");
        assert!(widths(&[], 500.0).is_empty());
    }
}
