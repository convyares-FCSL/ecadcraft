//! The rulers of the title block editor: one over the block with its columns, one beside it with its rows. Each part says its size on the sheet
//! and where that comes from.
//!
//! # Semantics
//! - A click on a part picks it for the right panel ([`super::tracks`]). A column the sheet has no room for stands beside the others, so that it
//!   can be picked too.
//! - An edge between two parts is dragged to another line of the block: what is drawn stays where it is.

use ecad_model::LengthUnit;
use ecad_model::document::sheet::unit_scale;
use ecad_model::objects::title_block::{Axis, Fitted, Span, Track, TrackSize};
use ecad_text_macros::tr;
use ecad_widgets::tokens::{fade, line, space, ui_type};
use eframe::egui::{self, Align2, Painter, Pos2, Rect, Sense, Stroke, pos2, vec2};

use super::{Editor, View, draft};
use crate::shell::bar;

/// The stable id of a part: this, `column` or `row`, and its number from the left or the top.
pub const RULER: &str = "library.tb.ruler";
/// The height of the ruler over the block, the width of the one beside it, and their distance from the paper.
pub(super) const HEIGHT: f32 = 42.0;
pub(super) const WIDTH: f32 = 116.0;
pub(super) const GAP: f32 = 8.0;
/// The width of a part that the sheet has no room for.
const OUT_W: f32 = 92.0;
/// How near an edge the pointer takes hold of it, and how near a line of the block an edge goes to it, pixels.
const EDGE_NEAR: f32 = 4.0;
const LINE_NEAR: f32 = 6.0;

/// An edge being dragged: before which part, and where it is now, in the sheet's millimetres.
#[derive(Debug, Clone, Copy)]
pub(super) struct Edge {
    axis: Axis,
    before: usize,
    at: f64,
}

/// The number of part `i` of `count` as it is read: columns from the left, rows from the top.
pub fn number_of(axis: Axis, i: usize, count: usize) -> usize {
    match axis {
        Axis::Columns => i + 1,
        Axis::Rows => count.saturating_sub(i),
    }
}

/// The stable id of the part with the number `n`.
pub fn part_id(axis: Axis, n: usize) -> String {
    format!("{RULER}.{}.{n}", if axis == Axis::Columns { "column" } else { "row" })
}

/// The stable id of the edge before part `i`, as the block holds them.
pub fn edge_id(axis: Axis, i: usize) -> String {
    format!("{RULER}.{}.edge.{i}", if axis == Axis::Columns { "column" } else { "row" })
}

/// Where a size comes from, in a word or two.
fn source(size: TrackSize) -> &'static str {
    match size {
        TrackSize::Drawn => tr!("inspector.layout_tab.as_drawn"),
        TrackSize::Rest => tr!("title_blocks.rulers.what_is_left"),
        _ => tr!("publish.settings"),
    }
}

/// `mm` as a number in `unit`, to a tenth of a millimetre.
fn number(mm: f64, unit: LengthUnit) -> String {
    let places = if unit == LengthUnit::Inch { 1000.0 } else { 10.0 };
    format!("{}", (mm * unit_scale(unit) * places).round() / places)
}

/// What a part says of its size on the sheet: `80`, or `76 of 80` where the sheet has not the room.
pub(super) fn size_words(span: &Span, unit: LengthUnit) -> String {
    let now = number(span.size(), unit);
    match span.asks.map(|a| number(a, unit)).filter(|asks| *asks != now) {
        Some(asks) => tr!("title_blocks.rulers.of", now = now, asks = asks),
        None => now,
    }
}

/// The ruler of `axis` beside the paper, its parts side by side.
fn strip(axis: Axis, area: Rect, paper: Rect) -> Rect {
    match axis {
        Axis::Columns => {
            let low = (paper.top() - GAP).max(area.top() + HEIGHT + space::XS);
            Rect::from_min_max(pos2(area.left(), low - HEIGHT), pos2(area.right(), low))
        }
        Axis::Rows => {
            let right = (paper.left() - GAP).max(area.left() + WIDTH + space::XS);
            Rect::from_min_max(pos2(right - WIDTH, area.top()), pos2(right, area.bottom()))
        }
    }
}

/// The part of `strip` from `a` to `b` on the sheet.
fn cell(axis: Axis, strip: Rect, v: View, (a, b): (f64, f64)) -> Rect {
    match axis {
        Axis::Columns => Rect::from_x_y_ranges(v.at(a, 0.0).x..=v.at(b, 0.0).x, strip.y_range()),
        Axis::Rows => Rect::from_x_y_ranges(strip.x_range(), v.at(0.0, b).y..=v.at(0.0, a).y),
    }
}

/// The edge of an item nearest to `at`, where one is near enough; else `at` on the grid.
fn to_line(fitted: &Fitted, axis: Axis, at: f64, k: f32, snap: bool) -> f64 {
    let ends = fitted.layout.items.iter().filter_map(|i| i.bounds()).flat_map(|b| match axis {
        Axis::Columns => [b.x, b.right()],
        Axis::Rows => [b.y, b.top()],
    });
    let near = ends.map(|e| ((e - at).abs(), e)).min_by(|a, b| a.0.total_cmp(&b.0));
    near.filter(|(d, _)| *d < f64::from(LINE_NEAR / k)).map_or_else(|| draft::snap(at, snap), |(_, e)| e)
}

/// Draw both rulers of the block `fitted` beside `paper`, and take what is done with them. What was refused is in [`Editor::notice`].
pub(super) fn show(ui: &mut egui::Ui, ed: &mut Editor, v: View, area: Rect, paper: Rect, fitted: &Fitted) {
    let p = ui.painter_at(area);
    for axis in [Axis::Columns, Axis::Rows] {
        let (Some(tracks), size) = (ed.draft.as_ref().map(|d| d.block().tracks(axis)), fitted.layout.size) else { return };
        let all = if axis == Axis::Columns { size.0 } else { size.1 };
        let spans = match axis {
            Axis::Columns => &fitted.columns,
            Axis::Rows => &fitted.rows,
        };
        // A block that says nothing of its columns is one of them.
        let whole = [Span { drawn: (0.0, all), now: (0.0, all), asks: Some(all) }];
        let spans = if spans.is_empty() { &whole[..] } else { spans };
        let strip = strip(axis, area, paper);
        guides(&p, axis, v, strip, spans, size);
        let mut left_out = 0;
        for (i, (track, span)) in tracks.iter().zip(spans).enumerate() {
            let at = if span.is_out() {
                left_out += 1;
                beside(axis, strip, v, left_out)
            } else {
                cell(axis, strip, v, span.now)
            };
            part(ui, &p, ed, (axis, i, tracks.len()), at, (track, span));
        }
        edges(ui, &p, ed, axis, v, strip, (&tracks, spans), fitted);
    }
}

/// Where the `n`th part that is left out stands: before the first that is there.
fn beside(axis: Axis, strip: Rect, v: View, n: usize) -> Rect {
    let n = n as f32;
    match axis {
        Axis::Columns => Rect::from_min_size(pos2(v.at(0.0, 0.0).x - n * (OUT_W + GAP), strip.top()), vec2(OUT_W, strip.height())),
        Axis::Rows => Rect::from_min_size(pos2(strip.left(), v.at(0.0, 0.0).y + GAP + (n - 1.0) * (HEIGHT + GAP)), vec2(strip.width(), HEIGHT)),
    }
}

/// Dashes from the edges of the parts to the block.
fn guides(p: &Painter, axis: Axis, v: View, strip: Rect, spans: &[Span], size: (f64, f64)) {
    let ink = Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(ecad_widgets::SHELL.text_3));
    let ends = spans.iter().filter(|s| !s.is_out()).flat_map(|s| [s.now.0, s.now.1]);
    for at in ends {
        let (a, b) = match axis {
            Axis::Columns => (pos2(v.at(at, 0.0).x, strip.bottom()), v.at(at, size.1)),
            Axis::Rows => (pos2(strip.right(), v.at(0.0, at).y), v.at(0.0, at)),
        };
        p.extend(egui::Shape::dashed_line(&[a, b], ink, 4.0, 3.0));
    }
}

fn part(ui: &mut egui::Ui, p: &Painter, ed: &mut Editor, (axis, i, count): (Axis, usize, usize), at: Rect, (track, span): (&Track, &Span)) {
    let s = ecad_widgets::SHELL;
    let c = ecad_widgets::color;
    let picked = ed.canvas.track == Some((axis, i));
    let (top, under) = if span.is_out() {
        let least = number(track.least.unwrap_or_default(), ed.unit);
        (tr!("reports.bom_setup.wires_out").to_string(), tr!("title_blocks.rulers.below", least = least, unit = ed.unit.sign()))
    } else {
        (size_words(span, ed.unit), source(track.size).to_string())
    };
    let seen = at.intersect(p.clip_rect());
    if !seen.is_positive() {
        return;
    }
    let n = number_of(axis, i, count);
    let id = part_id(axis, n);
    let r = ui.interact(seen, egui::Id::unique(&id), Sense::click_and_drag()).on_hover_cursor(egui::CursorIcon::PointingHand);
    let name = if axis == Axis::Columns { tr!("title_blocks.tracks.column") } else { tr!("inspector.row") };
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, picked, format!("{name} {n}: {top}, {under}")));
    ecad_widgets::prim::author_id(&r, &id);
    let ground = if picked {
        s.accent_soft
    } else if r.hovered() {
        s.hover
    } else {
        s.raised
    };
    p.rect_filled(at, 0.0, c(ground));
    let edge = if picked { Stroke::new(line::SELECTED_PX, c(s.accent)) } else { Stroke::new(line::HAIRLINE_PX, c(s.line_strong)) };
    if span.is_out() {
        let corners = [at.left_top(), at.right_top(), at.right_bottom(), at.left_bottom(), at.left_top()];
        p.extend(egui::Shape::dashed_line(&corners, edge, 4.0, 3.0));
    } else {
        p.rect_stroke(at, 0.0, edge, egui::StrokeKind::Middle);
    }
    let (ink, ink_2) = if picked { (s.accent_text, s.accent_text) } else { (s.text, s.text_2) };
    words(ui, p, axis, at, [(&top, c(ink)), (&under, c(ink_2))]);
    if r.clicked() {
        ed.canvas.track = Some((axis, i));
        ed.notice = None;
        if let Some(d) = ed.draft.as_mut() {
            d.selected.clear();
        }
    }
}

/// The size of a part over where it comes from, in a column; side by side in a row. What has no room is left out, the size last.
fn words(ui: &egui::Ui, p: &Painter, axis: Axis, at: Rect, [(top, ink), (under, ink_2)]: [(&str, egui::Color32); 2]) {
    let [big, small] = [ui_type::BODY_EMPHASIS, ui_type::SMALL].map(|t| bar::font(ui, t));
    let (w, w2) = (bar::text_width(ui, top, ui_type::BODY_EMPHASIS), bar::text_width(ui, under, ui_type::SMALL));
    let room = at.width() - 2.0 * space::XS;
    match axis {
        Axis::Columns => {
            let both = w2 <= room;
            let y = |up: f32| at.center().y + if both { up } else { 0.0 };
            if w <= room {
                p.text(pos2(at.center().x, y(-9.0)), Align2::CENTER_CENTER, top, big, ink);
            }
            if both {
                p.text(pos2(at.center().x, y(9.0)), Align2::CENTER_CENTER, under, small, ink_2);
            }
        }
        Axis::Rows if at.height() >= ui_type::BODY_EMPHASIS.size => {
            let (left, right) = (at.left() + space::S, at.right() - space::S);
            p.text(pos2(left, at.center().y), Align2::LEFT_CENTER, top, big, ink);
            if left + w + space::XS + w2 <= right {
                p.text(pos2(right, at.center().y), Align2::RIGHT_CENTER, under, small, ink_2);
            }
        }
        Axis::Rows => {}
    }
}

/// The edges between the parts that are there: each is dragged to another place in the block. One beside a part with its size from Settings is
/// where that size puts it, and stays.
#[allow(clippy::too_many_arguments)]
fn edges(ui: &mut egui::Ui, p: &Painter, ed: &mut Editor, axis: Axis, v: View, strip: Rect, (tracks, spans): (&[Track], &[Span]), fitted: &Fitted) {
    if ed.draft.as_ref().is_none_or(|d| d.builtin) {
        return;
    }
    let on_axis = |q: Pos2| if axis == Axis::Columns { v.mm(q).0 } else { v.mm(q).1 };
    for (i, pair) in spans.windows(2).enumerate() {
        let (Some(a), Some(b)) = (pair.first(), pair.last()) else { continue };
        let set = |k: usize| tracks.get(k).is_some_and(|t| t.size.is_of_row().is_some());
        if a.is_out() || b.is_out() || set(i) || set(i + 1) {
            continue;
        }
        let before = i + 1;
        let hold = cell(axis, strip, v, (b.now.0, b.now.0)).expand2(if axis == Axis::Columns { vec2(EDGE_NEAR, 0.0) } else { vec2(0.0, EDGE_NEAR) });
        let hold = hold.intersect(p.clip_rect());
        if !hold.is_positive() {
            continue;
        }
        let way = if axis == Axis::Columns { egui::CursorIcon::ResizeHorizontal } else { egui::CursorIcon::ResizeVertical };
        let id = edge_id(axis, before);
        let r = ui.interact(hold, egui::Id::unique(&id), Sense::drag()).on_hover_cursor(way);
        ecad_widgets::prim::author_id(&r, &id);
        if let Some(q) = r.interact_pointer_pos().filter(|_| r.dragged()) {
            ed.canvas.edge = Some(Edge { axis, before, at: to_line(fitted, axis, on_axis(q), v.k, ed.snap) });
        }
        let Some(edge) = ed.canvas.edge.filter(|e| e.axis == axis && e.before == before) else { continue };
        let accent = ecad_widgets::color(ecad_widgets::SHELL.accent);
        let w = fitted.layout.size.0;
        let ends = match axis {
            Axis::Columns => [pos2(v.at(edge.at, 0.0).x, strip.top()), v.at(edge.at, 0.0)],
            Axis::Rows => [pos2(strip.left(), v.at(0.0, edge.at).y), v.at(w, edge.at)],
        };
        p.line_segment(ends, Stroke::new(line::SELECTED_PX, accent));
        if r.drag_stopped() {
            ed.canvas.edge = None;
            let at = fitted.edge_at(axis, edge.at);
            ed.change(|b| b.track_edge(axis, before, at));
        }
    }
}

/// Tint the picked part over the block itself.
pub(super) fn tint(p: &Painter, track: Option<(Axis, usize)>, v: View, fitted: &Fitted) {
    let Some((axis, i)) = track else { return };
    let (w, h) = fitted.layout.size;
    let (across, up) = match axis {
        Axis::Columns => (fitted.columns.get(i).map_or((0.0, w), |s| s.now), (0.0, h)),
        Axis::Rows => ((0.0, w), fitted.rows.get(i).map_or((0.0, h), |s| s.now)),
    };
    let accent = ecad_widgets::color(ecad_widgets::SHELL.accent);
    p.rect_filled(Rect::from_two_pos(v.at(across.0, up.0), v.at(across.1, up.1)), 0.0, accent.gamma_multiply(fade::HALF * 0.25));
}
