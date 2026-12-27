// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! Pictures on the screen: the page, what is dragged, and highlights, by the graphics card where there is one and as
//! egui shapes otherwise.

use std::hash::{DefaultHasher, Hash, Hasher};

use egui::{Color32, Pos2, Rect, Shape, Stroke, vec2};

use super::gpu;
use super::list::{ListKey, preview_options};
use super::pictures;
use super::state::CanvasState;
use super::xf::Xf;
use crate::own::doc::color::{Rgb, aci_rgb};
use crate::own::doc::{Drawing, Handle};
use crate::own::geom::{Bounds2, Mat3, Vec2};
use crate::own::render::{DisplayList, Kind, Mark, Options};

fn color32(c: Rgb) -> Color32 {
    Color32::from_rgb(c.0, c.1, c.2)
}

/// A mark's colour on `bg`, with its transparency.
fn mark_color32(prim: &Mark, bg: Rgb) -> Color32 {
    let c = prim.display_rgb(bg);
    Color32::from_rgba_unmultiplied(c.0, c.1, c.2, prim.alpha())
}

/// Points past the view's edge that a dashed outline is still drawn to: more than one dash
/// period, so a dash cut at the clip edge never shows.
const CLIP_MARGIN: f32 = 16.0;

/// The parts of a world-space polyline within `xf`'s view, as screen points, each with how far
/// along the whole polyline it starts (in points). Clipped in world coordinates, so an outline far
/// larger than the screen costs only what can show, and its points stay precise when zoomed far in.
fn visible_runs(xf: &Xf, pts: &[Vec2]) -> Vec<(Vec<Pos2>, f64)> {
    let vis = xf.world_bounds().expand(f64::from(CLIP_MARGIN) / xf.scale);
    let mut runs: Vec<(Vec<Pos2>, f64)> = Vec::new();
    // World length before the current segment; whether the last run reaches its start.
    let (mut along, mut open) = (0.0, false);
    for w in pts.windows(2) {
        let (Some(&a), Some(&b)) = (w.first(), w.get(1)) else { continue };
        match super::outline::clip_segment(a, b, &vis) {
            Some((p, q)) => {
                match runs.last_mut() {
                    Some((run, _)) if open && p == a => run.push(xf.to_screen(q)),
                    _ => runs.push((vec![xf.to_screen(p), xf.to_screen(q)], (along + a.dist(p)) * xf.scale)),
                }
                open = q == b;
            }
            None => open = false,
        }
        along += a.dist(b);
    }
    runs
}

/// Dashes along a screen polyline that starts `along` points into the outline it is part of, so
/// they sit where they would on the whole outline.
fn dashes(run: &[Pos2], along: f64, stroke: Stroke, dash: f32, gap: f32, out: &mut Vec<Shape>) {
    let period = f64::from(dash + gap);
    let offset = (period - along.rem_euclid(period)) % period;
    out.extend(Shape::dashed_line_with_offset(run, stroke, &[dash], &[gap], offset as f32));
}

/// A dashed rectangle, each edge clipped to `clip` first: one zoomed far larger than the screen gets only the dashes that
/// can show, where they would be on the whole edge, so they don't crawl as the rectangle or the view moves.
pub(super) fn dashed_rect(clip: Rect, r: Rect, stroke: Stroke, dash: f32, gap: f32) -> Vec<Shape> {
    let v = |p: Pos2| Vec2::new(f64::from(p.x), f64::from(p.y));
    let c = clip.expand(CLIP_MARGIN);
    let c = Bounds2::new(v(c.min), v(c.max));
    let mut out = Vec::new();
    let corners = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    for (a, b) in corners.iter().zip(corners.iter().skip(1)) {
        if let Some((p, q)) = super::outline::clip_segment(v(*a), v(*b), &c) {
            let pos = |w: Vec2| Pos2::new(w.x as f32, w.y as f32);
            dashes(&[pos(p), pos(q)], v(*a).dist(p), stroke, dash, gap, &mut out);
        }
    }
    out
}

/// Draws a picture as egui shapes.
pub(super) fn draw_list(p: &egui::Painter, xf: &Xf, list: &DisplayList, bg: Rgb, lwdisplay: bool) {
    let vis = xf.world_bounds();
    let mut shapes: Vec<Shape> = Vec::with_capacity(list.marks.len());
    let px = 1.0 / xf.scale;
    for prim in &list.marks {
        let col = mark_color32(prim, bg);
        let pts = list.points(prim);
        match prim.kind {
            Kind::Polyline => {
                let bb = Bounds2::from_points(pts.iter().copied());
                if !bb.intersects(&vis) {
                    continue;
                }
                let w = gpu::wide_width(prim.lw, lwdisplay).unwrap_or(1.0);
                // Skip sub-pixel objects except as a dot.
                if bb.width() < px && bb.height() < px {
                    shapes.push(Shape::rect_filled(Rect::from_center_size(xf.to_screen(bb.center()), vec2(1.0, 1.0)), 0.0, col));
                    continue;
                }
                let screen: Vec<Pos2> = pts.iter().map(|q| xf.to_screen(*q)).collect();
                if screen.len() == 2 {
                    if let [a, b] = screen.as_slice() {
                        shapes.push(Shape::line_segment([*a, *b], Stroke::new(w, col)));
                    }
                } else {
                    shapes.push(Shape::line(screen, Stroke::new(w, col)));
                }
            }
            Kind::Tris | Kind::Mask => {
                let col = if prim.kind == Kind::Mask { color32(bg) } else { col };
                let mut mesh = egui::Mesh::default();
                for tri in pts.chunks(3) {
                    if let [a, b, c] = tri {
                        let i = mesh.vertices.len() as u32;
                        for q in [a, b, c] {
                            mesh.colored_vertex(xf.to_screen(*q), col);
                        }
                        mesh.add_triangle(i, i + 1, i + 2);
                    }
                }
                if !mesh.vertices.is_empty() {
                    shapes.push(Shape::mesh(mesh));
                }
            }
            Kind::Point => {
                if let Some(q) = pts.first()
                    && vis.contains(*q)
                {
                    shapes.push(Shape::rect_filled(Rect::from_center_size(xf.to_screen(*q), vec2(1.5, 1.5)), 0.0, col));
                }
            }
            // Drawn before, by `super::pictures`.
            Kind::Picture => {}
        }
    }
    p.extend(shapes);
}

/// The highlight held on the graphics card.
#[derive(Default)]
pub(super) struct GpuHighlight {
    key: Option<u64>,
    slot: gpu::MeshSlot,
    origin: Vec2,
}

/// What a highlight shows.
pub(super) struct Highlight<'a> {
    pub(super) handles: &'a [Handle],
    pub(super) color: Color32,
    pub(super) look: Look,
}

/// Highlights the marks `marks` of `list` by the graphics card: its vertex data is made again only when the picture, the
/// objects or the vertex origin change, and only then is `marks` asked.
pub(super) fn draw_highlight_gpu(
    held: &mut GpuHighlight, p: &egui::Painter, xf: &Xf, (list, list_gen): (&DisplayList, u64), what: &Highlight<'_>,
    marks: impl FnOnce() -> Vec<usize>,
) {
    let Highlight { handles, color, look } = *what;
    let hash = |o: Vec2| {
        let mut h = DefaultHasher::new();
        (list_gen, handles, o.x.to_bits(), o.y.to_bits(), color.to_array(), look.width.to_bits(), look.dashed).hash(&mut h);
        h.finish()
    };
    let view_height = f64::from(xf.rect.height()) / xf.scale.max(1e-300);
    let reuse = held.key == Some(hash(held.origin)) && gpu::origin_usable(held.origin, &list.bounds, xf.center, view_height);
    let origin = if reuse { held.origin } else { gpu::choose_origin(&list.bounds, xf.center, view_height) };
    let key = hash(origin);
    if held.key != Some(key) {
        let mesh = gpu::build_highlight_mesh(list, &marks(), origin, color.to_array(), look.width, look.dashed);
        if let Ok(mut slot) = held.slot.lock() {
            *slot = Some(mesh);
        }
        held.key = Some(key);
        held.origin = origin;
    }
    let dash = if look.dashed { DASH + GAP } else { 0.0 };
    p.add(callback(xf, key, &held.slot, origin, Mat3::IDENTITY, gpu::LAYER_HIGHLIGHT, dash));
}

/// The paint callback that draws the mesh `key` of `slot`, made at `origin` and moved by `m`.
fn callback(xf: &Xf, key: u64, slot: &gpu::MeshSlot, origin: Vec2, m: Mat3, layer: usize, dash: f32) -> egui::PaintCallback {
    let center = xf.rect.center();
    egui_wgpu::Callback::new_paint_callback(
        xf.rect,
        gpu::CanvasCallback {
            key,
            slot: slot.clone(),
            offset: [(origin.x - xf.center.x) as f32, (origin.y - xf.center.y) as f32],
            scale: xf.scale as f32,
            center: [center.x, center.y],
            layer,
            xform: xf.gpu_xform(origin, m),
            dash,
        },
    )
}

/// What is dragged, and how: the drawing the shapes are in, the drag, and the look.
pub(super) struct Dragged<'a> {
    pub(super) doc: &'a Drawing,
    pub(super) drag: &'a crate::own::session::Drag,
    pub(super) bg: Rgb,
    pub(super) transparency: bool,
}

/// Draws the dragged objects as the page itself is drawn: they go to the graphics card once (again only when the page,
/// the objects or the zoom band change), and each frame only moves them.
pub(super) fn draw_drag_gpu(c: &mut CanvasState, p: &egui::Painter, xf: &Xf, what: &Dragged<'_>) {
    let Dragged { doc, drag, bg, transparency } = *what;
    // Tessellate for a power-of-two zoom band so zooming mid-drag rebuilds only every 2x.
    let band = xf.scale.max(1e-300).log2().round() as i32;
    let key = {
        let mut h = DefaultHasher::new();
        (c.key, band, bg.0, bg.1, bg.2, &drag.handles, transparency).hash(&mut h);
        if drag.clipboard {
            std::ptr::from_ref(doc).hash(&mut h);
        }
        h.finish()
    };
    if c.drag_key != Some(key) {
        let band_scale = 2f64.powi(band);
        let opts = Options { transparency, ..preview_options(band_scale) };
        let list = if drag.clipboard {
            crate::own::render::build_entities(doc, doc.model.iter().map(|e| e.as_ref()), &opts)
        } else {
            crate::own::render::build_entities(doc, drag.handles.iter().filter_map(|h| doc.entity(*h)).map(|e| e.as_ref()), &opts)
        };
        let origin = if list.bounds.is_empty() { Vec2::ZERO } else { list.bounds.center() };
        let mesh = gpu::build_mesh(&list, origin, bg, false);
        c.drag_pictures = pictures::of(&list);
        if let Ok(mut slot) = c.drag_slot.lock() {
            *slot = Some(mesh);
        }
        c.drag_key = Some(key);
        c.drag_origin = origin;
    }
    pictures::draw(&mut c.pictures, p, xf, &c.drag_pictures, &drag.matrix);
    p.add(callback(xf, key, &c.drag_slot, c.drag_origin, drag.matrix, gpu::LAYER_DRAG, 0.0));
}

/// Identifies the GPU vertex data of list `key` / `list_gen` converted at `origin` against `bg`.
pub(super) fn list_mesh_key(key: &ListKey, list_gen: u64, origin: Vec2, bg: Rgb, lwdisplay: bool) -> u64 {
    let mut h = DefaultHasher::new();
    (key, list_gen, origin.x.to_bits(), origin.y.to_bits(), bg.0, bg.1, bg.2, lwdisplay).hash(&mut h);
    h.finish()
}

/// Draws the page by the graphics card, sending it there when it changed.
pub(super) fn draw_list_gpu(c: &mut CanvasState, p: &egui::Painter, xf: &Xf, bg: Rgb, lwdisplay: bool) {
    let Some(list) = &c.list else { return };
    let view_height = f64::from(xf.rect.height()) / xf.scale.max(1e-300);
    let reuse = c.mesh_key == Some(list_mesh_key(&c.key, c.list_gen, c.mesh_origin, bg, lwdisplay))
        && gpu::origin_usable(c.mesh_origin, &list.bounds, xf.center, view_height);
    let origin = if reuse { c.mesh_origin } else { gpu::choose_origin(&list.bounds, xf.center, view_height) };
    let key = list_mesh_key(&c.key, c.list_gen, origin, bg, lwdisplay);
    if c.mesh_key != Some(key) {
        let mesh = gpu::build_mesh(list, origin, bg, lwdisplay);
        if let Ok(mut slot) = c.mesh_slot.lock() {
            *slot = Some(mesh);
        }
        c.mesh_key = Some(key);
        c.mesh_origin = origin;
    }
    p.add(callback(xf, key, &c.mesh_slot, origin, Mat3::IDENTITY, gpu::LAYER_DRAWING, 0.0));
}

/// The dashes of a highlight and the gaps between them, in points.
const DASH: f32 = 6.0;
const GAP: f32 = 4.0;

/// How a highlight is drawn: lines `width` points wide, and either solid with areas filled or dashed with areas outlined.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Look {
    pub(super) width: f32,
    pub(super) dashed: bool,
}

impl Look {
    pub(super) const SELECTED: Look = Look { width: 1.5, dashed: false };
    /// The object under the pointer.
    pub(super) const HOVERED: Look = Look { width: 2.0, dashed: true };
}

/// Highlights the marks `marks` of `list` in `color` as egui shapes. A mask is always outlined, since filling it would
/// hide the page under it.
pub(super) fn draw_highlight(p: &egui::Painter, xf: &Xf, list: &DisplayList, marks: &[usize], color: Color32, look: Look) {
    let stroke = Stroke::new(look.width, color);
    let screen_line = |pts: Vec<Pos2>, along: f64, out: &mut Vec<Shape>| {
        if look.dashed {
            dashes(&pts, along, stroke, DASH, GAP, out);
        } else {
            out.push(Shape::line(pts, stroke));
        }
    };
    // Only the part of an outline in view.
    let line = |pts: &[Vec2], out: &mut Vec<Shape>| {
        for (run, along) in visible_runs(xf, pts) {
            screen_line(run, along, out);
        }
    };
    let mut shapes = Vec::new();
    let mut fill = egui::Mesh::default();
    let fill_color = color.gamma_multiply(gpu::HIGHLIGHT_FILL_ALPHA);
    for prim in marks.iter().filter_map(|&i| list.marks.get(i)) {
        let pts = list.points(prim);
        match prim.kind {
            Kind::Polyline | Kind::Picture => line(pts, &mut shapes),
            Kind::Point => {
                if let Some(q) = pts.first() {
                    shapes.push(Shape::circle_stroke(xf.to_screen(*q), 3.0, Stroke::new(1.0, color)));
                }
            }
            Kind::Tris if !look.dashed => {
                for q in pts.as_chunks::<3>().0.iter().flatten() {
                    let i = fill.vertices.len() as u32;
                    fill.colored_vertex(xf.to_screen(*q), fill_color);
                    fill.indices.push(i);
                }
            }
            Kind::Tris | Kind::Mask => {
                for outline in super::outline::fill_outlines(pts) {
                    line(&outline, &mut shapes);
                }
            }
        }
    }
    if !fill.is_empty() {
        shapes.push(Shape::mesh(fill));
    }
    p.extend(shapes);
}

/// How strong a selection window's ground is.
const AREA: f32 = 0.25;

/// The colour a selection window is filled with; `crossing`: one that also takes what it only touches.
pub(super) fn selection_area_fill(crossing: bool) -> Color32 {
    color32(aci_rgb(if crossing { 100 } else { 150 })).gamma_multiply(AREA)
}

#[cfg(test)]
mod highlight_stability_tests {
    use super::*;
    use egui::pos2;

    fn frame(list: &DisplayList, look: Look, pointer: Pos2) -> Vec<egui::epaint::ClippedShape> {
        let ctx = egui::Context::default();
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(600.0, 400.0));
        let input = egui::RawInput { screen_rect: Some(rect), events: vec![egui::Event::PointerMoved(pointer)], ..Default::default() };
        let mut output = ctx.run_ui(input, |ui| {
            draw_highlight(ui.painter(), &Xf { rect, center: Vec2::ZERO, scale: 11.0 }, list, &[0], Color32::LIGHT_BLUE, look);
        });
        let shapes = std::mem::take(&mut output.shapes);
        output.textures_delta.clear();
        shapes
    }

    // Compare visible dash segments, not their submission order or endpoint direction.
    fn dash_positions(shapes: &[egui::epaint::ClippedShape]) -> Vec<((u32, u32), (u32, u32))> {
        let mut segments: Vec<_> = shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::LineSegment { points: [a, b], stroke } if stroke.color == Color32::LIGHT_BLUE => {
                    let (a, b) = ((a.x.to_bits(), a.y.to_bits()), (b.x.to_bits(), b.y.to_bits()));
                    Some(if a < b { (a, b) } else { (b, a) })
                }
                _ => None,
            })
            .collect();
        segments.sort_unstable();
        segments
    }

    #[test]
    fn moving_the_pointer_does_not_move_cpu_fill_highlight_dashes() {
        let p = |x, y| Vec2::new(x, y);
        let mut list = DisplayList { tris: vec![p(0.0, 0.0), p(7.0, 0.0), p(7.0, 3.0), p(0.0, 0.0), p(7.0, 3.0), p(0.0, 3.0)], ..Default::default() };
        list.marks.push(Mark {
            handle: Handle(256),
            color: Rgb(255, 255, 255),
            aci7: true,
            lw: 0.0,
            transparency: 0,
            kind: Kind::Tris,
            start: 0,
            len: 6,
            layer: None,
        });
        for kind in [Kind::Tris, Kind::Mask] {
            for mark in &mut list.marks {
                mark.kind = kind;
            }
            for width in [1.0, 1.5, 2.0] {
                let look = Look { width, dashed: true };
                let expected = dash_positions(&frame(&list, look, pos2(320.0, 190.0)));
                assert!(!expected.is_empty());
                for i in 0..32 {
                    assert_eq!(
                        dash_positions(&frame(&list, look, pos2(320.0 + i as f32, 190.0))),
                        expected,
                        "pointer movement changes only the cursor, not the dashed contour"
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod zoomed_highlight_tests {
    use super::*;
    use egui::pos2;

    /// A one-segment polyline from `a` to `b`.
    fn line(a: Vec2, b: Vec2) -> DisplayList {
        let mut list = DisplayList { verts: vec![a, b], ..Default::default() };
        list.marks.push(Mark {
            handle: Handle(256),
            color: Rgb(255, 255, 255),
            aci7: true,
            lw: 0.0,
            transparency: 0,
            kind: Kind::Polyline,
            start: 0,
            len: 2,
            layer: None,
        });
        list
    }

    const SCREEN: Rect = Rect { min: Pos2::ZERO, max: Pos2 { x: 600.0, y: 400.0 } };

    /// The dash segments `draw_highlight` makes for `list` in `xf`.
    fn dashes_of(list: &DisplayList, xf: &Xf) -> Vec<[Pos2; 2]> {
        let ctx = egui::Context::default();
        let input = egui::RawInput { screen_rect: Some(SCREEN), ..Default::default() };
        let mut output = ctx.run_ui(input, |ui| draw_highlight(ui.painter(), xf, list, &[0], Color32::LIGHT_BLUE, Look { width: 1.0, dashed: true }));
        output.textures_delta.clear();
        output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::LineSegment { points, .. } => Some(*points),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_zoomed_in_highlight_dashes_only_what_shows() {
        let list = line(Vec2::new(-1000.0, 0.0), Vec2::new(1000.0, 0.0));
        // The smaller zoom first, so a regression fails here instead of filling memory at 1e9.
        for scale in [1e3, 1e9] {
            let n = dashes_of(&list, &Xf { rect: SCREEN, center: Vec2::new(0.3, 0.0), scale }).len();
            assert!((50..=70).contains(&n), "scale {scale}: {n} dashes for 600 points of line");
        }
    }

    /// A line running off screen keeps its dashes where they are on the whole line, so they don't
    /// crawl along it when the view pans.
    #[test]
    fn clipped_dashes_stay_where_the_whole_line_puts_them() {
        let list = line(Vec2::new(0.0, 0.0), Vec2::new(1000.0, 0.0));
        for x in [500.3, 512.9, 731.0] {
            let xf = Xf { rect: SCREEN, center: Vec2::new(x, 0.0), scale: 1.0 };
            let whole = Shape::dashed_line(
                &[xf.to_screen(Vec2::ZERO), xf.to_screen(Vec2::new(1000.0, 0.0))],
                Stroke::new(1.0, Color32::LIGHT_BLUE),
                6.0,
                4.0,
            );
            let on_screen = |p: &[Pos2; 2]| p.iter().all(|q| SCREEN.contains(*q));
            let expected: Vec<[Pos2; 2]> = whole
                .iter()
                .filter_map(|s| match s {
                    Shape::LineSegment { points, .. } => Some(*points).filter(on_screen),
                    _ => None,
                })
                .collect();
            let got: Vec<[Pos2; 2]> = dashes_of(&list, &xf).into_iter().filter(on_screen).collect();
            assert!(!expected.is_empty());
            assert_eq!(got.len(), expected.len(), "centre {x}");
            for (g, e) in got.iter().zip(&expected) {
                assert!(g.iter().zip(e).all(|(a, b)| a.distance(*b) < 1e-3), "centre {x}: {g:?} vs {e:?}");
            }
        }
    }

    /// A rectangle edge running off screen keeps its dashes where they are on the whole edge.
    #[test]
    fn clipped_rectangle_edges_keep_their_dashes() {
        let stroke = Stroke::new(1.0, Color32::GRAY);
        let segments = |shapes: Vec<Shape>| -> Vec<[Pos2; 2]> {
            shapes
                .into_iter()
                .filter_map(|s| match s {
                    // The top edge's dashes that are wholly on screen.
                    Shape::LineSegment { points, .. } if points.iter().all(|q| SCREEN.contains(*q) && q.y == 100.0) => Some(points),
                    _ => None,
                })
                .collect()
        };
        for left in [-500.3, -517.9, -1200.0] {
            let r = Rect::from_min_max(pos2(left, 100.0), pos2(400.0, 300.0));
            let expected = segments(Shape::dashed_line(&[r.left_top(), r.right_top()], stroke, 4.0, 4.0));
            let got = segments(dashed_rect(SCREEN, r, stroke, 4.0, 4.0));
            assert!(!expected.is_empty());
            assert_eq!(got.len(), expected.len(), "left edge at {left}");
            for (g, e) in got.iter().zip(&expected) {
                assert!(g.iter().zip(e).all(|(a, b)| a.distance(*b) < 1e-3), "left edge at {left}: {g:?} vs {e:?}");
            }
        }
    }

    /// A dashed rectangle far larger than the screen gets dashes only along the edges that show.
    #[test]
    fn a_huge_dashed_rectangle_dashes_only_what_shows() {
        let stroke = Stroke::new(1.0, Color32::GRAY);
        // Its left edge runs through the screen; the other three are far off it. The smaller one
        // first, so a regression fails here instead of filling memory with the larger one.
        for far in [1e6, 1e9] {
            let huge = Rect::from_min_max(pos2(300.0, -far), pos2(far, far));
            let n = dashed_rect(SCREEN, huge, stroke, 4.0, 4.0).len();
            assert!((50..=60).contains(&n), "{far}: {n} dashes along 432 points of edge");
        }
        // A rectangle inside the screen keeps all four edges.
        let small = Rect::from_min_max(pos2(100.0, 100.0), pos2(180.0, 140.0));
        assert_eq!(dashed_rect(SCREEN, small, stroke, 4.0, 4.0).len(), 10 + 5 + 10 + 5);
        // Off screen, nothing.
        assert!(dashed_rect(SCREEN, small.translate(egui::vec2(5000.0, 0.0)), stroke, 4.0, 4.0).is_empty());
    }
}
