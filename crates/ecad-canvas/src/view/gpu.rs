// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! Drawing the page with the graphics card, in an `egui_wgpu` paint callback.
//!
//! A picture becomes vertex data ([`MeshData`]) once for each drawing, zoom band, background and vertex origin, and goes
//! to the card once; each frame only a small view uniform changes. Positions are f32 relative to an origin of their
//! own, so a page far from zero keeps its precision; zoomed far in, the origin follows the view ([`choose_origin`]).
//!
//! Filled triangles are drawn first, then thin lines, then wide lines and dots as quads that keep their width on
//! screen. A mask starts a new group ([`MeshData::breaks`]): it is drawn over everything before it and under everything
//! after it.

use std::sync::{Arc, Mutex};

use crate::own::doc::color::Rgb;
use crate::own::geom::{Bounds2, Vec2};
use crate::own::render::{DisplayList, Kind};
use egui_wgpu::wgpu;
use egui_wgpu::wgpu::util::DeviceExt;

/// Line/triangle vertex: position (2 × f32, relative to the origin) + sRGB colour (4 × u8,
/// premultiplied by its alpha: transparent objects blend with what is under them).
const VERTEX_SIZE: usize = 12;
/// Wide-line / point instance: a, b (2 × f32 each) + colour (4 × u8) + width in points (f32) +
/// length along its polyline before `a`, in world units (f32; dashing).
const INSTANCE_SIZE: usize = 28;
/// Vertices (or instances) per GPU buffer; divisible by 2 and 3 so no primitive straddles two.
const CHUNK: usize = 4_194_300;
/// The side of a dot in points, as when drawn without the graphics card.
const POINT_SIZE: f32 = 1.5;

/// The render pass the page is drawn in.
#[derive(Clone, Copy, Debug)]
pub(super) struct GpuTarget {
    pub(super) format: wgpu::TextureFormat,
    /// The format of the pass's stencil buffer, when it has one: every pipeline used in the pass must name it.
    pub(super) stencil: Option<wgpu::TextureFormat>,
    pub(super) samples: u32,
}

/// The vertex data of one picture, waiting to go to the graphics card.
#[derive(Default)]
pub(super) struct MeshData {
    pub(super) lines: Vec<u8>,
    pub(super) tris: Vec<u8>,
    pub(super) quads: Vec<u8>,
    /// Draw-order breaks, one before each mask: the fill vertices, line vertices and
    /// quad instances drawn before it. Each group is drawn fills, lines, quads in turn.
    pub(super) breaks: Vec<[usize; 3]>,
    /// The vertex buffers already created from this data (see [`MeshData::upload_now`]); the
    /// paint callback then only swaps them in.
    uploaded: Option<Uploaded>,
}

/// GPU buffers made ahead of the frame that draws them.
struct Uploaded {
    lines: Vec<Batch>,
    tris: Vec<Batch>,
    quads: Vec<Batch>,
}

impl MeshData {
    /// Makes the vertex buffers now, on the calling thread, and lets this copy go. Making a buffer fills and copies
    /// it, which a background rebuild keeps off the thread that draws the window.
    pub(super) fn upload_now(&mut self, device: &wgpu::Device) {
        let usage = wgpu::BufferUsages::VERTEX;
        self.uploaded = Some(Uploaded {
            lines: upload(device, "cad_lines", &self.lines, VERTEX_SIZE, usage),
            tris: upload(device, "cad_fills", &self.tris, VERTEX_SIZE, usage),
            quads: upload(device, "cad_quads", &self.quads, INSTANCE_SIZE, usage),
        });
        self.lines = Vec::new();
        self.tris = Vec::new();
        self.quads = Vec::new();
    }

    pub(super) fn line_vertices(&self) -> usize {
        self.lines.len() / VERTEX_SIZE
    }
    pub(super) fn tri_vertices(&self) -> usize {
        self.tris.len() / VERTEX_SIZE
    }
    pub(super) fn quad_instances(&self) -> usize {
        self.quads.len() / INSTANCE_SIZE
    }
}

fn rel(p: Vec2, origin: Vec2) -> [f32; 2] {
    [(p.x - origin.x) as f32, (p.y - origin.y) as f32]
}

fn push_vertex(out: &mut Vec<u8>, p: [f32; 2], c: [u8; 4]) {
    out.extend_from_slice(&p[0].to_le_bytes());
    out.extend_from_slice(&p[1].to_le_bytes());
    out.extend_from_slice(&c);
}

fn push_instance(out: &mut Vec<u8>, a: [f32; 2], b: [f32; 2], c: [u8; 4], width: f32, start: f32) {
    for v in [a[0], a[1], b[0], b[1]] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&c);
    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&start.to_le_bytes());
}

/// How wide a line of weight `lw` is on screen, in points; `None` for one as thin as can be.
pub(super) fn wide_width(lw: f32, lwdisplay: bool) -> Option<f32> {
    if !lwdisplay || lw <= 0.0 {
        return None;
    }
    let w = (lw * 3.78).clamp(1.0, 12.0);
    (w > 1.0).then_some(w)
}

/// `c` with alpha `a`, premultiplied (as the pipelines blend).
fn premultiplied(c: Rgb, a: u8) -> [u8; 4] {
    let k = |v: u8| u8::try_from((u32::from(v) * u32::from(a) + 127) / 255).unwrap_or(v);
    [k(c.0), k(c.1), k(c.2), a]
}

/// How many marks [`build_mesh_until`] counts or converts between two looks at whether to stop.
const MARKS_PER_ASK: usize = 64;

/// The vertex data of `list` relative to `origin`, on a background of colour `bg`. Each array is counted first and made
/// once at its final size.
///
/// `cancelled` is asked before each [`MARKS_PER_ASK`] marks, both while they are counted and while they are converted;
/// once it answers true nothing is made. A picture of no marks never asks.
pub(super) fn build_mesh_until(list: &DisplayList, origin: Vec2, bg: Rgb, lwdisplay: bool, mut cancelled: impl FnMut() -> bool) -> Option<MeshData> {
    let (mut lines, mut quads) = (0usize, 0usize);
    for (i, prim) in list.marks.iter().enumerate() {
        if i.is_multiple_of(MARKS_PER_ASK) && cancelled() {
            return None;
        }
        let n = list.points(prim).len();
        match prim.kind {
            Kind::Polyline if wide_width(prim.lw, lwdisplay).is_some() => quads = quads.saturating_add(n.saturating_sub(1)),
            Kind::Polyline => lines = lines.saturating_add(n.saturating_sub(1).saturating_mul(2)),
            Kind::Point => quads = quads.saturating_add(n.min(1)),
            // A photo or logo is drawn by itself, below the rest.
            Kind::Tris | Kind::Mask | Kind::Picture => {}
        }
    }
    let mut m = MeshData {
        lines: Vec::with_capacity(lines.saturating_mul(VERTEX_SIZE)),
        tris: Vec::with_capacity(list.tris.len().saturating_mul(VERTEX_SIZE)),
        quads: Vec::with_capacity(quads.saturating_mul(INSTANCE_SIZE)),
        breaks: Vec::new(),
        uploaded: None,
    };
    for (i, prim) in list.marks.iter().enumerate() {
        if i.is_multiple_of(MARKS_PER_ASK) && cancelled() {
            return None;
        }
        let col = premultiplied(prim.display_rgb(bg), prim.alpha());
        let pts = list.points(prim);
        match prim.kind {
            Kind::Polyline => match wide_width(prim.lw, lwdisplay) {
                Some(w) => {
                    for s in pts.windows(2) {
                        if let [a, b] = s {
                            push_instance(&mut m.quads, rel(*a, origin), rel(*b, origin), col, w, 0.0);
                        }
                    }
                }
                None => {
                    for s in pts.windows(2) {
                        if let [a, b] = s {
                            push_vertex(&mut m.lines, rel(*a, origin), col);
                            push_vertex(&mut m.lines, rel(*b, origin), col);
                        }
                    }
                }
            },
            Kind::Tris => {
                for t in pts.as_chunks::<3>().0 {
                    for q in t {
                        push_vertex(&mut m.tris, rel(*q, origin), col);
                    }
                }
            }
            Kind::Mask => {
                m.breaks.push([m.tri_vertices(), m.line_vertices(), m.quad_instances()]);
                for t in pts.as_chunks::<3>().0 {
                    for q in t {
                        push_vertex(&mut m.tris, rel(*q, origin), [bg.0, bg.1, bg.2, 255]);
                    }
                }
            }
            Kind::Point => {
                if let Some(q) = pts.first() {
                    let p = rel(*q, origin);
                    push_instance(&mut m.quads, p, p, col, POINT_SIZE, 0.0);
                }
            }
            Kind::Picture => {}
        }
    }
    Some(m)
}

/// [`build_mesh_until`] for a caller with nothing to cancel.
pub(super) fn build_mesh(list: &DisplayList, origin: Vec2, bg: Rgb, lwdisplay: bool) -> MeshData {
    build_mesh_until(list, origin, bg, lwdisplay, || false).unwrap_or_default()
}

/// The vertex data that draws the marks `marks` of `list` in `color`: lines `width` points wide, and filled areas
/// filled, or with `dashed` (the callback's `dash` dashes the lines) outlined. A mask is always outlined, since filling
/// it would hide the page.
pub(super) fn build_highlight_mesh(list: &DisplayList, marks: &[usize], origin: Vec2, color: [u8; 4], width: f32, dashed: bool) -> MeshData {
    let selected = || marks.iter().filter_map(|&i| list.marks.get(i));
    // As many as the loop below draws, kind by kind.
    let (mut tris, mut quads) = (0usize, 0usize);
    let mut outlines = Vec::new();
    for prim in selected() {
        let n = list.points(prim).len();
        match prim.kind {
            Kind::Polyline | Kind::Picture => quads = quads.saturating_add(n.saturating_sub(1)),
            Kind::Point => quads = quads.saturating_add(n.min(1)),
            Kind::Tris if !dashed => tris = tris.saturating_add(n / 3 * 3),
            Kind::Tris | Kind::Mask => {
                let lines = super::outline::fill_outlines(list.points(prim));
                quads = lines.iter().fold(quads, |q, line| q.saturating_add(line.len().saturating_sub(1)));
                outlines.push(lines);
            }
        }
    }
    let mut m = MeshData {
        tris: Vec::with_capacity(tris.saturating_mul(VERTEX_SIZE)),
        quads: Vec::with_capacity(quads.saturating_mul(INSTANCE_SIZE)),
        ..MeshData::default()
    };
    let mut outlines = outlines.into_iter();
    for prim in selected() {
        let pts = list.points(prim);
        match prim.kind {
            Kind::Polyline | Kind::Picture => {
                let mut run = 0.0;
                for s in pts.windows(2) {
                    if let [a, b] = s {
                        push_instance(&mut m.quads, rel(*a, origin), rel(*b, origin), color, width, run as f32);
                        run += a.dist(*b);
                    }
                }
            }
            Kind::Point => {
                if let Some(q) = pts.first() {
                    let p = rel(*q, origin);
                    push_instance(&mut m.quads, p, p, color, 3.0, 0.0);
                }
            }
            Kind::Tris if !dashed => {
                let fill = translucent(color, HIGHLIGHT_FILL_ALPHA);
                for t in pts.as_chunks::<3>().0 {
                    for q in t {
                        push_vertex(&mut m.tris, rel(*q, origin), fill);
                    }
                }
            }
            Kind::Tris | Kind::Mask => {
                for line in outlines.next().unwrap_or_default() {
                    let mut run = 0.0;
                    for s in line.windows(2) {
                        if let [a, b] = s {
                            push_instance(&mut m.quads, rel(*a, origin), rel(*b, origin), color, width, run as f32);
                            run += a.dist(*b);
                        }
                    }
                }
            }
        }
    }
    m
}

/// Maximum drift of a cached vertex origin from `view_center` (in multiples of `view_height`)
/// before re-centering to preserve `f32` GPU vertex precision.
const MAX_ORIGIN_DRIFT_FACTOR: f64 = 512.0;

/// The vertex origin for a picture seen at `view_center` / `view_height`: its centre
/// normally; at deep zoom (the view much smaller than the drawing) a point near the view, snapped
/// to a coarse power-of-two grid so consecutive zoom steps and panning re-upload rarely.
pub(super) fn choose_origin(bounds: &Bounds2, view_center: Vec2, view_height: f64) -> Vec2 {
    let size = bounds.width().max(bounds.height());
    if bounds.is_empty()
        || !view_center.is_finite()
        || view_height.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater)
        || view_height * 2000.0 >= size
    {
        return if bounds.is_empty() { Vec2::ZERO } else { bounds.center() };
    }
    let raw = view_height * 64.0;
    if !raw.is_finite() || raw <= 0.0 {
        return bounds.center();
    }
    let exp = raw.log2().floor().clamp(-1000.0, 1000.0) as i32;
    let step = 2.0_f64.powi(exp);
    if !step.is_finite() || step <= 0.0 {
        return bounds.center();
    }
    let o = Vec2::new((view_center.x / step).round() * step, (view_center.y / step).round() * step);
    if o.is_finite() { o } else { bounds.center() }
}

/// Whether an already uploaded mesh's `origin` is still close enough to `view_center` for `f32`
/// vertex precision at `view_height`, avoiding needless GPU mesh rebuilds while zooming or panning.
pub(super) fn origin_usable(origin: Vec2, bounds: &Bounds2, view_center: Vec2, view_height: f64) -> bool {
    if !origin.is_finite() {
        return false;
    }
    if bounds.is_empty() || !view_center.is_finite() || view_height.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
        return true;
    }
    let size = bounds.width().max(bounds.height());
    if view_height * 2000.0 >= size && origin == bounds.center() {
        return true;
    }
    let d = (view_center.x - origin.x).abs().max((view_center.y - origin.y).abs());
    d.is_finite() && d <= view_height * MAX_ORIGIN_DRIFT_FACTOR
}

/// Pending upload shared between the canvas (producer) and the paint callback (consumer).
pub(super) type MeshSlot = Arc<Mutex<Option<MeshData>>>;

/// Per-frame parameters for the paint callback.
pub(super) struct CanvasCallback {
    /// Identifies the mesh in `slot`; the GPU buffers are rebuilt when it changes.
    pub(super) key: u64,
    pub(super) slot: MeshSlot,
    /// (origin − view centre) in world units.
    pub(super) offset: [f32; 2],
    /// Points per world unit.
    pub(super) scale: f32,
    /// The middle of the drawing area, in points.
    pub(super) center: [f32; 2],
    /// Which buffers to draw: [`LAYER_DRAWING`], [`LAYER_DRAG`] or [`LAYER_HIGHLIGHT`].
    pub(super) layer: usize,
    /// Affine transform applied to the origin-relative positions before `offset`: the linear
    /// part (a, b, c, d as in `Mat3`) and the translation.
    pub(super) xform: [f32; 6],
    /// Dash period in points for wide lines (0 = solid): the selection highlight.
    pub(super) dash: f32,
}

/// The page.
pub(super) const LAYER_DRAWING: usize = 0;
/// The objects being dragged, sent to the card once per drag.
pub(super) const LAYER_DRAG: usize = 1;
/// The selection highlight, rebuilt only when the selection or the drawing changes.
pub(super) const LAYER_HIGHLIGHT: usize = 2;
/// How opaque a filled area is in a highlight: the lines and text on and under it stay visible.
pub(super) const HIGHLIGHT_FILL_ALPHA: f32 = 0.5;

/// `c` at `alpha` opacity, premultiplied (as the pipelines blend).
fn translucent(c: [u8; 4], alpha: f32) -> [u8; 4] {
    let a = alpha.clamp(0.0, 1.0);
    let m = |v: u8| (f32::from(v) * a).round() as u8;
    [m(c[0]), m(c[1]), m(c[2]), m(c[3])]
}

struct Batch {
    buffer: wgpu::Buffer,
    count: u32,
}

/// One uploaded mesh with its own view uniform (each callback's transform differs).
struct Layer {
    uniform: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    key: Option<u64>,
    lines: Vec<Batch>,
    tris: Vec<Batch>,
    quads: Vec<Batch>,
    breaks: Vec<[usize; 3]>,
}

struct Resources {
    line_pipeline: wgpu::RenderPipeline,
    tri_pipeline: wgpu::RenderPipeline,
    quad_pipeline: wgpu::RenderPipeline,
    linear_out: bool,
    layers: Vec<Layer>,
}

const UNIFORM_SIZE: u64 = 80;

const SHADER: &str = r#"
struct View {
    a: vec4<f32>, // offset x, offset y (world), scale (device px per unit), 1 = linear output
    b: vec4<f32>, // canvas centre x, y (device px), screen w, h (device px)
    c: vec4<f32>, // pixels per point, dash period in points (0 = solid)
    d: vec4<f32>, // transform linear part: a, b, c, d (x' = a x + c y, y' = b x + d y)
    e: vec4<f32>, // transform translation x, y (world, origin-relative)
};
@group(0) @binding(0) var<uniform> view: View;

struct VOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) color: vec4<f32>,
    // Device pixels along a wide line from its start (dashing).
    @location(1) along: f32,
};

fn to_px(p: vec2<f32>) -> vec2<f32> {
    let q = vec2<f32>(view.d.x * p.x + view.d.z * p.y, view.d.y * p.x + view.d.w * p.y) + view.e.xy;
    let w = (q + view.a.xy) * view.a.z;
    return vec2<f32>(view.b.x + w.x, view.b.y - w.y);
}

fn px_to_clip(px: vec2<f32>) -> vec4<f32> {
    return vec4<f32>(px.x / view.b.z * 2.0 - 1.0, 1.0 - px.y / view.b.w * 2.0, 0.0, 1.0);
}

// `c` is premultiplied sRGB; a linear target gets it linearised, still premultiplied.
fn out_color(c: vec4<f32>) -> vec4<f32> {
    if (view.a.w > 0.5) {
        let s = c.rgb / max(c.a, 0.0001);
        let lo = s / 12.92;
        let hi = pow((s + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4));
        return vec4<f32>(select(hi, lo, s <= vec3<f32>(0.04045)) * c.a, c.a);
    }
    return c;
}

@vertex
fn vs_line(@location(0) pos: vec2<f32>, @location(1) color: vec4<f32>) -> VOut {
    var o: VOut;
    o.pos = px_to_clip(to_px(pos));
    o.color = out_color(color);
    o.along = 0.0;
    return o;
}

@vertex
fn vs_quad(
    @builtin(vertex_index) vi: u32,
    @location(0) a: vec2<f32>,
    @location(1) b: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) width: f32,
    @location(4) start: f32,
) -> VOut {
    let pa = to_px(a);
    let pb = to_px(b);
    let d = pb - pa;
    let len = length(d);
    var dir = vec2<f32>(1.0, 0.0);
    if (len > 0.0001) {
        dir = d / len;
    }
    let n = vec2<f32>(-dir.y, dir.x);
    // Width arrives in points.
    let hw = 0.5 * width * view.c.x;
    let t = select(0.0, 1.0, vi == 1u || vi == 4u || vi == 5u);
    let s = select(-1.0, 1.0, vi == 2u || vi == 3u || vi == 5u);
    let along = mix(pa - dir * hw, pb + dir * hw, t);
    var o: VOut;
    o.pos = px_to_clip(along + n * hw * s);
    o.color = out_color(color);
    o.along = start * view.a.z + mix(-hw, len + hw, t);
    return o;
}

@fragment
fn fs_main(v: VOut) -> @location(0) vec4<f32> {
    if (view.c.y > 0.0) {
        // 6 on, 4 off (as the CPU selection highlight's dashes).
        if (fract(v.along / (view.c.y * view.c.x)) > 0.6) {
            discard;
        }
    }
    return v.color;
}
"#;

fn vertex_layout() -> wgpu::VertexBufferLayout<'static> {
    const ATTRS: [wgpu::VertexAttribute; 2] = wgpu::vertex_attr_array![0 => Float32x2, 1 => Unorm8x4];
    wgpu::VertexBufferLayout { array_stride: VERTEX_SIZE as u64, step_mode: wgpu::VertexStepMode::Vertex, attributes: &ATTRS }
}

fn instance_layout() -> wgpu::VertexBufferLayout<'static> {
    const ATTRS: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Unorm8x4, 3 => Float32, 4 => Float32];
    wgpu::VertexBufferLayout { array_stride: INSTANCE_SIZE as u64, step_mode: wgpu::VertexStepMode::Instance, attributes: &ATTRS }
}

impl Resources {
    fn new(device: &wgpu::Device, target: GpuTarget) -> Self {
        let module =
            device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("cad_canvas"), source: wgpu::ShaderSource::Wgsl(SHADER.into()) });
        let entry = |binding: u32| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some("cad_canvas"), entries: &[entry(0)] });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("cad_canvas"),
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });
        let layer = || {
            let uniform = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("cad_canvas_view"),
                size: UNIFORM_SIZE,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("cad_canvas"),
                layout: &bgl,
                entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() }],
            });
            Layer { uniform, bind_group, key: None, lines: Vec::new(), tris: Vec::new(), quads: Vec::new(), breaks: Vec::new() }
        };
        // Every pipeline of a pass with a stencil buffer must name its format; none here reads or writes it.
        let depth_stencil = target.stencil.map(|format| wgpu::DepthStencilState {
            format,
            depth_write_enabled: None,
            depth_compare: None,
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        });
        let pipeline = |label: &str, vs: &str, topology: wgpu::PrimitiveTopology, buffer: wgpu::VertexBufferLayout<'static>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(vs),
                    buffers: &[Some(buffer)],
                    compilation_options: Default::default(),
                },
                primitive: wgpu::PrimitiveState { topology, ..Default::default() },
                depth_stencil: depth_stencil.clone(),
                multisample: wgpu::MultisampleState { count: target.samples.max(1), mask: !0, alpha_to_coverage_enabled: false },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: target.format,
                        blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        use wgpu::PrimitiveTopology::{LineList, TriangleList};
        Resources {
            line_pipeline: pipeline("cad_lines", "vs_line", LineList, vertex_layout()),
            tri_pipeline: pipeline("cad_fills", "vs_line", TriangleList, vertex_layout()),
            quad_pipeline: pipeline("cad_quads", "vs_quad", TriangleList, instance_layout()),
            linear_out: target.format.is_srgb(),
            layers: (0..=LAYER_HIGHLIGHT).map(|_| layer()).collect(),
        }
    }
}

fn upload(device: &wgpu::Device, label: &str, bytes: &[u8], stride: usize, usage: wgpu::BufferUsages) -> Vec<Batch> {
    bytes
        .chunks(CHUNK * stride)
        .filter(|c| c.len() >= stride)
        .map(|c| Batch {
            buffer: device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: Some(label), contents: c, usage }),
            count: u32::try_from(c.len() / stride).unwrap_or(0),
        })
        .collect()
}

/// What went wrong on the graphics card: errors nothing caught, and the card being lost (its driver restarted, say).
/// Left alone, the first such error would close the program with unsaved work; [`install`] has them told here instead.
#[derive(Debug, Default)]
pub(super) struct GpuFaults {
    state: Mutex<FaultState>,
}

#[derive(Debug, Default)]
struct FaultState {
    errors: u64,
    errors_seen: u64,
    lost: bool,
    lost_seen: bool,
    last: String,
}

/// What [`GpuFaults::take`] reports.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct GpuFault {
    /// Uncaptured errors so far (an invalid resource can fail again every frame).
    pub(super) errors: u64,
    /// The device was lost: nothing more can be drawn until the app restarts.
    pub(super) lost: bool,
    /// The latest error or device-lost message.
    pub(super) message: String,
}

impl GpuFaults {
    /// Errors logged in full before only every 1000th is (a repeating error would flood the log).
    const LOGGED: u64 = 10;

    pub(super) fn error(&self, message: String) {
        let Ok(mut s) = self.state.lock() else { return };
        s.errors += 1;
        if s.errors <= Self::LOGGED || s.errors % 1000 == 0 {
            log::error!("wgpu error #{}: {message}", s.errors);
        }
        s.last = message;
    }

    pub(super) fn device_lost(&self, reason: wgpu::DeviceLostReason, message: String) {
        // `Destroyed` is the device being dropped on purpose (the app closing), not a failure.
        if reason == wgpu::DeviceLostReason::Destroyed {
            return;
        }
        log::error!("wgpu device lost ({reason:?}): {message}");
        let Ok(mut s) = self.state.lock() else { return };
        s.lost = true;
        s.last = message;
    }

    /// Faults reported since the last call, if any.
    pub(super) fn take(&self) -> Option<GpuFault> {
        let Ok(mut s) = self.state.lock() else { return None };
        if s.errors == s.errors_seen && s.lost == s.lost_seen {
            return None;
        }
        s.errors_seen = s.errors;
        s.lost_seen = s.lost;
        Some(GpuFault { errors: s.errors, lost: s.lost, message: s.last.clone() })
    }
}

/// Sets the renderer up to draw the page in a pass with the stencil buffer `stencil`, if it has one, and `samples` samples
/// per pixel, and has trouble on the graphics card told to `faults`. Once, with the window's render state.
pub(super) fn install(rs: &egui_wgpu::RenderState, faults: &Arc<GpuFaults>, stencil: Option<wgpu::TextureFormat>, samples: u32) -> GpuTarget {
    let f = Arc::clone(faults);
    rs.device.on_uncaptured_error(Arc::new(move |e: wgpu::Error| f.error(e.to_string())));
    let f = Arc::clone(faults);
    rs.device.set_device_lost_callback(move |reason, message| f.device_lost(reason, message));
    let target = GpuTarget { format: rs.target_format, stencil: stencil.filter(|s| s.has_stencil_aspect()), samples: samples.max(1) };
    let res = Resources::new(&rs.device, target);
    rs.renderer.write().callback_resources.insert(res);
    log::info!("page drawn by the graphics card: target {:?}, stencil {:?}, samples {}", rs.target_format, target.stencil, target.samples);
    target
}

/// `wanted` samples per pixel when `adapter` offers that many for every one of `formats` (the window's possible
/// colour formats and its depth-stencil format), else 1.
pub fn supported_samples(adapter: &wgpu::Adapter, formats: &[wgpu::TextureFormat], wanted: u32) -> u32 {
    let offered = formats.iter().all(|f| adapter.get_texture_format_features(*f).flags.sample_count_supported(wanted));
    if offered { wanted } else { 1 }
}

impl egui_wgpu::CallbackTrait for CanvasCallback {
    fn prepare(
        &self, device: &wgpu::Device, queue: &wgpu::Queue, screen: &egui_wgpu::ScreenDescriptor, _encoder: &mut wgpu::CommandEncoder,
        resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let Some(res) = resources.get_mut::<Resources>() else { return Vec::new() };
        let linear_out = res.linear_out;
        let Some(res) = res.layers.get_mut(self.layer) else { return Vec::new() };
        if res.key != Some(self.key) {
            let pending = self.slot.lock().ok().and_then(|mut s| s.take());
            if let Some(mut m) = pending {
                if m.uploaded.is_none() {
                    m.upload_now(device);
                }
                if let Some(u) = m.uploaded {
                    (res.lines, res.tris, res.quads) = (u.lines, u.tris, u.quads);
                }
                res.breaks = m.breaks;
                res.key = Some(self.key);
            }
        }
        let ppp = screen.pixels_per_point;
        let [w, h] = screen.size_in_pixels;
        let a = [self.offset[0], self.offset[1], self.scale * ppp, if linear_out { 1.0 } else { 0.0 }];
        let b = [self.center[0] * ppp, self.center[1] * ppp, w.max(1) as f32, h.max(1) as f32];
        let c = [ppp, self.dash, 0.0, 0.0];
        let [ma, mb, mc, md, tx, ty] = self.xform;
        let d = [ma, mb, mc, md];
        let e = [tx, ty, 0.0, 0.0];
        let bytes: Vec<u8> = a.iter().chain(&b).chain(&c).chain(&d).chain(&e).flat_map(|v| v.to_le_bytes()).collect();
        queue.write_buffer(&res.uniform, 0, &bytes);
        Vec::new()
    }

    fn paint(&self, info: egui::PaintCallbackInfo, pass: &mut wgpu::RenderPass<'static>, resources: &egui_wgpu::CallbackResources) {
        let Some(shared) = resources.get::<Resources>() else { return };
        let Some(res) = shared.layers.get(self.layer) else { return };
        if res.key != Some(self.key) {
            return;
        }
        let [sw, sh] = info.screen_size_px;
        if sw == 0 || sh == 0 {
            return;
        }
        // Whole-screen device pixels; egui already set the scissor to the canvas clip rect.
        pass.set_viewport(0.0, 0.0, sw as f32, sh as f32, 0.0, 1.0);
        pass.set_bind_group(0, &res.bind_group, &[]);
        // Draw-order groups split at each mask; without one there is one group.
        let total = |bs: &[Batch]| bs.iter().map(|b| b.count as usize).sum::<usize>();
        let all = [total(&res.tris), total(&res.lines), total(&res.quads)];
        let mut from = [0usize; 3];
        for to in res.breaks.iter().copied().chain(std::iter::once(all)) {
            for (i, (pipeline, batches)) in
                [(&shared.tri_pipeline, &res.tris), (&shared.line_pipeline, &res.lines), (&shared.quad_pipeline, &res.quads)].into_iter().enumerate()
            {
                let parts = batch_ranges(batches.iter().map(|b| b.count), from[i]..to[i]);
                if parts.is_empty() {
                    continue;
                }
                pass.set_pipeline(pipeline);
                for (j, r) in parts {
                    let Some(b) = batches.get(j) else { continue };
                    pass.set_vertex_buffer(0, b.buffer.slice(..));
                    // Quads are instanced: six vertices per instance.
                    if i == 2 { pass.draw(0..6, r) } else { pass.draw(r, 0..1) }
                }
            }
            from = to;
        }
    }
}

/// For batches holding `counts` vertices (or instances) each: the batch indices and the ranges
/// within them that cover `range` of the batches laid end to end.
fn batch_ranges(counts: impl IntoIterator<Item = u32>, range: std::ops::Range<usize>) -> Vec<(usize, std::ops::Range<u32>)> {
    let mut out = Vec::new();
    let mut off = 0usize;
    for (j, n) in counts.into_iter().enumerate() {
        let n = n as usize;
        let (lo, hi) = (range.start.max(off), range.end.min(off + n));
        if lo < hi {
            out.push((j, (lo - off) as u32..(hi - off) as u32));
        }
        off += n;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::own::doc::Handle;
    use crate::own::render::Mark;

    fn list() -> DisplayList {
        let mut l = DisplayList {
            verts: vec![Vec2::new(1e6, 1e6), Vec2::new(1e6 + 1.0, 1e6), Vec2::new(1e6 + 1.0, 1e6 + 1.0), Vec2::new(5.0, 5.0)],
            tris: vec![Vec2::new(0.0, 0.0), Vec2::new(1.0, 0.0), Vec2::new(0.0, 1.0)],
            ..Default::default()
        };
        let p = |kind, start, len, lw| Mark {
            handle: Handle(1),
            color: Rgb(255, 255, 255),
            ground: crate::own::doc::color::Ground::Ink,
            lw,
            transparency: 0,
            kind,
            start,
            len,
            layer: None,
        };
        l.marks = vec![p(Kind::Polyline, 0, 3, 0.0), p(Kind::Tris, 0, 3, 0.0), p(Kind::Point, 3, 1, 0.0)];
        for v in l.verts.clone() {
            l.bounds.add(v);
        }
        l
    }

    #[test]
    fn highlight_dashes_run_on_along_each_polyline() {
        let l = list();
        // The 3-point polyline (two unit segments) and the point marker.
        let m = build_highlight_mesh(&l, &[0, 2], Vec2::new(1e6, 1e6), [1, 2, 3, 255], 1.5, true);
        assert_eq!(m.quad_instances(), 3);
        let start = |i: usize| {
            let o = i * INSTANCE_SIZE + 24;
            f32::from_le_bytes([m.quads[o], m.quads[o + 1], m.quads[o + 2], m.quads[o + 3]])
        };
        assert_eq!([start(0), start(1), start(2)], [0.0, 1.0, 0.0]);
        assert!(m.lines.is_empty() && m.tris.is_empty());
    }

    #[test]
    fn highlight_fills_areas_and_outlines_masks() {
        let mut l = list();
        // The filled triangle (0,0) (1,0) (0,1) is filled in the highlight colour...
        let m = build_highlight_mesh(&l, &[1], Vec2::ZERO, [1, 2, 3, 255], 1.5, false);
        assert_eq!((m.tri_vertices(), m.quad_instances()), (3, 0));
        assert_eq!(&m.tris[8..12], &[1, 1, 2, 128], "in the highlight colour, see-through (premultiplied)");
        // ...or, dashed, outlined by its three edges, the dash running on.
        let m = build_highlight_mesh(&l, &[1], Vec2::ZERO, [1, 2, 3, 255], 1.5, true);
        assert_eq!((m.tri_vertices(), m.quad_instances()), (0, 3));
        let start = |i: usize| {
            let o = i * INSTANCE_SIZE + 24;
            f32::from_le_bytes([m.quads[o], m.quads[o + 1], m.quads[o + 2], m.quads[o + 3]])
        };
        let mut runs = [start(0), start(1), start(2)];
        runs.sort_by(f32::total_cmp);
        assert!(runs[0] == 0.0 && runs[1] > 0.9 && runs[2] > runs[1] + 0.9, "{runs:?}");
        // A mask would hide the drawing if filled: outlined either way.
        if let Some(p) = l.marks.get_mut(1) {
            p.kind = Kind::Mask;
        }
        let m = build_highlight_mesh(&l, &[1], Vec2::ZERO, [1, 2, 3, 255], 1.5, false);
        assert_eq!((m.tri_vertices(), m.quad_instances()), (0, 3));
    }

    #[test]
    fn rebuilding_dashed_fill_highlights_keeps_the_same_gpu_dash_positions() {
        let l = list();
        let expected = build_highlight_mesh(&l, &[1], Vec2::ZERO, [1, 2, 3, 255], 1.5, true);
        assert_eq!(expected.quad_instances(), 3);
        for _ in 0..64 {
            let rebuilt = build_highlight_mesh(&l, &[1], Vec2::ZERO, [1, 2, 3, 255], 1.5, true);
            assert_eq!(rebuilt.quads, expected.quads, "the same filled triangle must keep its segment positions, directions and dash offsets");
        }
    }

    #[test]
    fn mesh_counts_and_precision() {
        let l = list();
        let origin = Vec2::new(1e6, 1e6);
        let m = build_mesh(&l, origin, Rgb(255, 255, 255), false);
        assert_eq!(m.line_vertices(), 4, "two segments");
        assert_eq!(m.tri_vertices(), 3);
        assert_eq!(m.quad_instances(), 1, "the point marker");
        // First vertex is stored relative to the origin, so it's exactly zero.
        assert_eq!(&m.lines[0..8], &[0u8; 8]);
        // Colour 7 on a white background inverts to black (display_rgb).
        assert_eq!(&m.lines[8..12], &[0, 0, 0, 255]);
        let x = f32::from_le_bytes([m.lines[12], m.lines[13], m.lines[14], m.lines[15]]);
        assert_eq!(x, 1.0);
    }

    #[test]
    fn transparent_objects_get_premultiplied_alpha() {
        let mut l = list();
        for p in &mut l.marks {
            p.transparency = 50;
        }
        // Colour 7 on a black background is white: half of it, premultiplied.
        let m = build_mesh(&l, Vec2::ZERO, Rgb(0, 0, 0), false);
        assert_eq!(&m.lines[8..12], &[128, 128, 128, 128]);
        assert_eq!(&m.tris[8..12], &[128, 128, 128, 128]);
        // A mask stays opaque.
        if let Some(p) = l.marks.get_mut(1) {
            p.kind = Kind::Mask;
        }
        let m = build_mesh(&l, Vec2::ZERO, Rgb(10, 20, 30), false);
        assert_eq!(&m.tris[8..12], &[10, 20, 30, 255]);
        assert_eq!(premultiplied(Rgb(255, 0, 0), 255), [255, 0, 0, 255], "opaque colours are unchanged");
    }

    #[test]
    fn lineweights_become_quads() {
        let mut l = list();
        if let Some(p) = l.marks.first_mut() {
            p.lw = 0.7;
        }
        let m = build_mesh(&l, Vec2::ZERO, Rgb(0, 0, 0), true);
        assert_eq!(m.line_vertices(), 0);
        assert_eq!(m.quad_instances(), 3);
        assert_eq!(wide_width(0.25, true), None, "thin lineweights stay hairlines");
        assert_eq!(wide_width(0.7, false), None);
    }

    #[test]
    fn vertex_data_is_allocated_once_at_its_final_size() {
        // A wide copy of the polyline and five more point markers: with
        // lineweights shown the wide one becomes quads, otherwise lines.
        let mut l = list();
        let mut marks = l.marks.clone();
        marks.extend(l.marks.iter().take(1).map(|p| Mark { lw: 0.7, ..*p }));
        marks.extend(l.marks.iter().filter(|p| p.kind == Kind::Point).cycle().take(5).copied());
        l.marks = marks;
        for lwdisplay in [false, true] {
            let m = build_mesh(&l, Vec2::ZERO, Rgb(0, 0, 0), lwdisplay);
            assert!(m.line_vertices() > 0 && m.tri_vertices() > 0 && m.quad_instances() >= 6, "{lwdisplay}");
            assert_eq!([m.lines.capacity(), m.tris.capacity(), m.quads.capacity()], [m.lines.len(), m.tris.len(), m.quads.len()], "{lwdisplay}");
        }
    }

    #[test]
    fn highlight_vertex_data_is_allocated_once_at_its_final_size() {
        // Every kind the highlight draws, with the polyline selected twice.
        let mut l = list();
        let more: Vec<Mark> = l.marks.iter().filter(|p| p.kind == Kind::Tris).map(|p| Mark { kind: Kind::Mask, ..*p }).collect();
        l.marks.extend(more);
        let mut sel: Vec<usize> = (0..l.marks.len()).collect();
        sel.push(0);
        for dashed in [false, true] {
            let m = build_highlight_mesh(&l, &sel, Vec2::ZERO, [1, 2, 3, 255], 1.5, dashed);
            // Two polylines of two segments, the point and the mask's three edges.
            assert!(m.quad_instances() >= 8 && (m.tri_vertices() > 0) != dashed, "{dashed}");
            assert_eq!([m.tris.capacity(), m.quads.capacity()], [m.tris.len(), m.quads.len()], "{dashed}");
        }
    }

    /// `marks` polylines of `points` points each (all over the same vertices).
    fn polylines(marks: usize, points: usize) -> DisplayList {
        let mut l = list();
        let start = u32::try_from(l.verts.len()).unwrap_or(u32::MAX);
        l.verts.extend((0..points).map(|i| Vec2::new(i as f64, (i % 2) as f64)));
        let template = l.marks.first().copied().map(|p| Mark { start, len: u32::try_from(points).unwrap_or(u32::MAX), ..p });
        l.marks = template.into_iter().cycle().take(marks).collect();
        l
    }

    #[test]
    fn mesh_builds_ask_whether_they_are_cancelled_as_they_go() {
        // Three batches of marks.
        let n = 3 * MARKS_PER_ASK;
        let l = polylines(n, 3);
        let mut asked = 0;
        let Some(m) = build_mesh_until(&l, Vec2::ZERO, Rgb(0, 0, 0), false, || {
            asked += 1;
            false
        }) else {
            panic!("never cancelled")
        };
        assert_eq!(m.line_vertices(), n * 2 * 2, "every polyline converted");
        // Asked more often than there are batches (while filling the arrays too, not only while
        // counting them), and at most once per batch in each.
        assert!(asked > n / MARKS_PER_ASK && asked <= 2 * (n / MARKS_PER_ASK + 1), "asked {asked} times");
    }

    #[test]
    fn a_cancelled_mesh_build_stops_at_its_next_check() {
        let l = polylines(3 * MARKS_PER_ASK, 3);
        let mut checks = 0;
        assert!(
            build_mesh_until(&l, Vec2::ZERO, Rgb(0, 0, 0), false, || {
                checks += 1;
                false
            })
            .is_some()
        );
        // Cancelled at any of its checks (while counting the arrays or while filling them):
        // nothing is made, and it is not asked again.
        for when in 1..=checks {
            let mut asked = 0;
            assert!(
                build_mesh_until(&l, Vec2::ZERO, Rgb(0, 0, 0), false, || {
                    asked += 1;
                    asked == when
                })
                .is_none(),
                "cancelled at check {when}"
            );
            assert_eq!(asked, when);
        }
    }

    #[test]
    fn origin_follows_deep_zoom() {
        let b = Bounds2::new(Vec2::new(0.0, 0.0), Vec2::new(1e6, 1e6));
        assert_eq!(choose_origin(&b, Vec2::new(10.0, 10.0), 1e5), b.center());
        let o = choose_origin(&b, Vec2::new(123_456.7, 654_321.2), 1.0);
        assert!((o.x - 123_456.7).abs() <= 32.0 && (o.y - 654_321.2).abs() <= 32.0);
        assert_eq!(choose_origin(&Bounds2::EMPTY, Vec2::new(1.0, 1.0), 1.0), Vec2::ZERO);
        assert_eq!(choose_origin(&b, Vec2::new(f64::NAN, 0.0), 1.0), b.center());
    }

    #[test]
    fn choose_origin_is_stable_across_small_zoom_steps() {
        let b = Bounds2::new(Vec2::new(0.0, 0.0), Vec2::new(1e6, 1e6));
        let center = Vec2::new(123_456.7, 654_321.2);
        let base = choose_origin(&b, center, 1.0);
        for h in [1.1, 1.25, 1.5, 1.9] {
            assert_eq!(choose_origin(&b, center, h), base, "view_height {h} changed origin within 2x band");
        }
        // Panning far away or zooming across much larger/smaller scales still tracks the camera.
        let panned = choose_origin(&b, Vec2::new(900_000.0, 900_000.0), 1.0);
        assert_ne!(panned, base);
        assert!((panned.x - 900_000.0).abs() <= 32.0);
        let zoomed_out = choose_origin(&b, center, 64.0);
        assert!((zoomed_out.x - center.x).abs() <= 2048.0);
        let zoomed_in = choose_origin(&b, Vec2::new(123_456.789, 654_321.123), 1e-3);
        assert!((zoomed_in.x - 123_456.789).abs() <= 0.1);
        // Degenerate view heights and extreme scales fall back cleanly without panicking or NaN.
        assert_eq!(choose_origin(&b, center, 0.0), b.center());
        assert_eq!(choose_origin(&b, center, -1.0), b.center());
        assert_eq!(choose_origin(&b, center, f64::NAN), b.center());
        assert!(choose_origin(&b, center, 1e-300).is_finite());
        assert_eq!(choose_origin(&b, center, 1e300), b.center());
    }

    #[test]
    fn origin_usable_keeps_origin_within_precision_budget() {
        let b = Bounds2::new(Vec2::new(0.0, 0.0), Vec2::new(1e6, 1e6));
        let center = Vec2::new(123_456.7, 654_321.2);
        let o = choose_origin(&b, center, 1.0);
        // Small pans and zooming out or moderately in keep the uploaded origin valid.
        assert!(origin_usable(o, &b, center + Vec2::new(100.0, -200.0), 1.0));
        assert!(origin_usable(o, &b, center, 10.0));
        assert!(origin_usable(o, &b, o + Vec2::new(256.0, -256.0), 0.5));
        // Exceeding 512 * view_height or non-finite origins force a recenter.
        assert!(!origin_usable(o, &b, o + Vec2::new(513.0, 0.0), 1.0));
        assert!(!origin_usable(o, &b, o + Vec2::new(60.0, 0.0), 0.1));
        assert!(!origin_usable(Vec2::new(f64::NAN, 0.0), &b, center, 1.0));
    }

    #[test]
    fn masks_start_a_draw_order_group() {
        let mut l = list();
        if let Some(p) = l.marks.get_mut(1) {
            p.kind = Kind::Mask;
        }
        let bg = Rgb(10, 20, 30);
        let m = build_mesh(&l, Vec2::ZERO, bg, false);
        // The polyline's two segments come before the mask; the point marker after it.
        assert_eq!(m.breaks, vec![[0, 4, 0]]);
        assert_eq!(m.tri_vertices(), 3);
        assert_eq!(&m.tris[8..12], &[10, 20, 30, 255], "the mask takes the background colour");
        assert_eq!(m.quad_instances(), 1);
    }

    #[test]
    fn batch_ranges_cover_a_range_across_batches() {
        assert_eq!(batch_ranges([4, 4, 4], 2..9), vec![(0, 2..4), (1, 0..4), (2, 0..1)]);
        assert_eq!(batch_ranges([4, 4], 4..8), vec![(1, 0..4)]);
        assert!(batch_ranges([4, 4], 3..3).is_empty());
        assert!(batch_ranges([], 0..5).is_empty());
    }
}
