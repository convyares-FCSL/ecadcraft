// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.

//! How much room shapes take: for extents, zoom and finding what a click may hit.
//!
//! A text's width is estimated here (nine tenths of its height for each character); the fonts measure it exactly.

use std::collections::HashMap;

use super::{Block, Drawing, Entity, EntityKind, HAlign, LwPolyline, Prim, Text, VAlign};
use crate::own::geom::{Arc, Bounds2, EPS, Polyline, Vec2, bulge_to_arc};

/// Blocks placed inside each other deeper than this are not followed, so one that places itself ends.
pub const MAX_BLOCK_DEPTH: usize = 16;

/// The boxes of the blocks measured so far, in their own coordinates, kept while one unchanged drawing is measured, so
/// each block is measured once and not once for every place it stands.
#[derive(Default)]
pub struct BlockBoundsCache<'a> {
    /// By block name and depth, without what lies on layers turned off.
    drawn: Measured<'a>,
    /// The same with it.
    extents: Measured<'a>,
}

/// The depth is part of the key: [`MAX_BLOCK_DEPTH`] cuts a deep visit short, and its box must not stand for a
/// shallower one.
type Measured<'a> = HashMap<(&'a str, usize), Bounds2>;

/// The box of what `e` draws, `depth` blocks deep.
pub fn entity_bounds(d: &Drawing, e: &Entity, depth: usize) -> Bounds2 {
    entity_bounds_cached(d, e, depth, &mut BlockBoundsCache::default())
}

/// The box `e` takes in the drawing's extents: as [`entity_bounds`], and a block's shapes on a layer turned off count.
pub fn extent_bounds(d: &Drawing, e: &Entity) -> Bounds2 {
    extent_bounds_cached(d, e, &mut BlockBoundsCache::default())
}

/// [`entity_bounds`] with the blocks already measured.
pub fn entity_bounds_cached<'a>(d: &'a Drawing, e: &Entity, depth: usize, cache: &mut BlockBoundsCache<'a>) -> Bounds2 {
    bounds_in(d, e, depth, &mut cache.drawn, false)
}

/// [`extent_bounds`] with the blocks already measured.
pub fn extent_bounds_cached<'a>(d: &'a Drawing, e: &Entity, cache: &mut BlockBoundsCache<'a>) -> Bounds2 {
    bounds_in(d, e, 0, &mut cache.extents, true)
}

fn bounds_in<'a>(d: &'a Drawing, e: &Entity, depth: usize, blocks: &mut Measured<'a>, off_counts: bool) -> Bounds2 {
    match &e.kind {
        EntityKind::Paragraph(p) => {
            let guess = |s: &str| p.text.height * 0.9 * p.text.width_factor.abs().max(0.01) * drawn_text(s).chars as f64;
            bounds_in(d, &Entity { kind: EntityKind::Text(p.broken(guess)), ..e.clone() }, depth, blocks, off_counts)
        }
        EntityKind::Text(t) if blank(&t.value) => Bounds2::EMPTY,
        EntityKind::Text(t) if t.value.contains('\n') => {
            let lines = t.lines().into_iter().filter(|line| !blank(&line.value));
            lines.map(|line| text_box(&line, drawn_text(&line.value))).fold(Bounds2::EMPTY, |all, b| all.union(&b))
        }
        EntityKind::Text(t) => text_box(t, drawn_text(&t.value)),
        EntityKind::Insert(ins) => {
            let Some(block) = d.block(&ins.block).filter(|_| depth < MAX_BLOCK_DEPTH) else { return Bounds2::EMPTY };
            let inner = block_bounds(d, block, depth, blocks, off_counts);
            if inner.is_empty() {
                return Bounds2::EMPTY;
            }
            let m = ins.transform(block.base.xy());
            Bounds2::from_points(inner.corners().map(|c| m.apply(c)))
        }
        EntityKind::LwPolyline(p) => lwpolyline_bounds(p),
        kind => kind.prims().into_iter().fold(Bounds2::EMPTY, |b, p| {
            b.union(&match p {
                Prim::Seg(s) => s.bounds(),
                Prim::Circle(c) => c.bounds(),
                Prim::Point(p) => Bounds2::from_points([p]),
                Prim::Fill(points) => Bounds2::from_points(points),
            })
        }),
    }
}

/// The box of `block`'s own shapes, placed `depth` blocks deep.
fn block_bounds<'a>(d: &'a Drawing, block: &'a Block, depth: usize, blocks: &mut Measured<'a>, off_counts: bool) -> Bounds2 {
    let key = (block.name.as_str(), depth);
    if let Some(b) = blocks.get(&key) {
        return *b;
    }
    let mut b = Bounds2::EMPTY;
    for e in block.entities.iter().filter(|e| in_block_visible(d, e, off_counts)) {
        b = b.union(&bounds_in(d, e, depth + 1, blocks, off_counts));
    }
    blocks.insert(key, b);
    b
}

/// Whether a block's shape shows. Layer 0 in a block is the layer the block stands on, which the caller has checked.
fn in_block_visible(d: &Drawing, e: &Entity, off_counts: bool) -> bool {
    let layer = e.common.layer.as_str();
    e.common.visible && (layer == "0" || d.layer(layer).is_none_or(|l| !l.frozen && (l.on || off_counts)))
}

/// What a single-line text value draws, as the fonts read it.
#[derive(Clone, Copy, Default)]
struct Drawn {
    /// How many characters take room.
    chars: usize,
    /// Whether any of them is underlined, and whether any is overlined.
    underlined: bool,
    overlined: bool,
}

/// What a single-line text value draws, as the fonts read it: a `%%` code is the one character
/// it stands for (`%%d`, `%%p`, `%%c`, `%%%`, `%%nnn`) or none (`%%u` and `%%o`, which turn the
/// underline and the overline on and off for the characters after them), `\U+XXXX` is one
/// character, and invisible formatting characters (joiners, directional marks) take no room.
fn drawn_text(value: &str) -> Drawn {
    let invisible = |c: char| matches!(c, '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2069}' | '\u{FEFF}' | '\u{061C}');
    let chars: Vec<char> = value.chars().collect();
    let (mut i, mut drawn) = (0usize, 0usize);
    // The toggles as they stand, and what the characters drawn so far have had.
    let (mut under, mut over) = (false, false);
    let mut out = Drawn::default();
    while let Some(&c) = chars.get(i) {
        let before = drawn;
        let escaped = (c == '\\' && matches!(chars.get(i + 1), Some('U' | 'u')) && chars.get(i + 2) == Some(&'+'))
            .then(|| chars.get(i + 3..i + 7))
            .flatten()
            .filter(|hex| hex.iter().all(char::is_ascii_hexdigit))
            .and_then(|hex| u32::from_str_radix(&hex.iter().collect::<String>(), 16).ok())
            .and_then(char::from_u32);
        if let Some(u) = escaped {
            drawn += usize::from(!invisible(u));
            i += 7;
        } else if c == '%' && chars.get(i + 1) == Some(&'%') {
            match chars.get(i + 2).map_or(' ', char::to_ascii_lowercase) {
                'u' => (under, i) = (!under, i + 3),
                'o' => (over, i) = (!over, i + 3),
                'd' | 'p' | 'c' | '%' => (drawn, i) = (drawn + 1, i + 3),
                digit if digit.is_ascii_digit() => {
                    let digits = chars.iter().skip(i + 2).take(3).take_while(|d| d.is_ascii_digit()).count();
                    (drawn, i) = (drawn + 1, i + 2 + digits);
                }
                // Not a code: the percent sign is drawn, and the next one is read again.
                _ => (drawn, i) = (drawn + 1, i + 1),
            }
        } else {
            drawn += usize::from(!invisible(c));
            i += 1;
        }
        if drawn > before {
            (out.underlined, out.overlined) = (out.underlined || under, out.overlined || over);
        }
    }
    Drawn { chars: drawn, ..out }
}

/// Bounds of a text that draws `drawn`, following its
/// justification the same way the renderer places it (the stroke font is about 0.88 of the height
/// per character), its underline and overline included. Empty when nothing is drawn.
fn text_box(t: &Text, drawn: Drawn) -> Bounds2 {
    let len = drawn.chars;
    if len == 0 {
        return Bounds2::EMPTY;
    }
    let natural = t.height * 0.9 * t.width_factor.abs().max(0.01) * len as f64;
    // Justified text (TL, ML and BL too) hangs from its alignment point (DXF group 11).
    let origin = t.justify_point();
    // Aligned and Fit text span their two points (groups 10 and 11) whatever rotation is stored:
    // the line runs from the first to the second, Fit at its own height with its width stretched,
    // Aligned at the height that keeps its proportions. With no second point, or one on the
    // first, they are placed like left-justified text, as the renderer places them.
    let second = t.align_pt.map(|p| p.xy()).filter(|_| matches!(t.halign, HAlign::Aligned | HAlign::Fit));
    let span = second.map(|p| origin.dist(p)).filter(|d| d.is_finite() && *d > 1e-12);
    // The fonts shape with the width factor as it is, not floored like the fallback width above,
    // with 1 when it is unusable, and with a height of 1 when the height is.
    let usable = t.width_factor.is_finite() && t.width_factor.abs() > 1e-6;
    let wf = if usable { t.width_factor.abs() } else { 1.0 };
    let height = if t.height.is_finite() && t.height > 0.0 { t.height } else { 1.0 };
    let shaped = height * 0.9 * wf * len as f64;
    // Fit text is stretched by scaling its width factor by span / shaped width and shaping again.
    // When the scaled factor is one the fonts cannot use (the stored one is, or the span is a tiny
    // part of the text's width), the text is not stretched: it is drawn at a factor of 1.
    // The shaped width here is an estimate, and the fonts decide by their own: it is taken to be
    // within this factor of the estimate. Where the fonts decide by a cutoff, the box is the larger
    // of the two outcomes unless the estimate is clear of the cutoff by this factor.
    const MARGIN: f64 = 4.0;
    let fits = |d: f64| {
        let fitted = wf * d / shaped;
        usable && fitted.is_finite() && fitted > 1e-6 * MARGIN
    };
    let unstretched = height * 0.9 * len as f64;
    // The fonts leave a line of next to no width as it is, neither stretched nor scaled: the same
    // cutoff as theirs, with no margin, since a box scaled for text that is left alone is
    // enormous.
    let no_width = shaped <= 1e-12;
    // Aligned text is scaled by span / shaped width, so the narrower the line, the taller it is
    // drawn. The least width the stroke font gives a line: its narrowest characters are 1 unit
    // wide on a cap height of 6, with 1.6 units between characters. The height from that width
    // holds whatever the line is made of, also shrunk into a span shorter than its width.
    let narrowest = height * wf * (2.6 * len as f64 - 1.6) / 6.0;
    // The most width it gives one (its widest characters are 4 units wide), for the least height
    // the line can be drawn at.
    let widest = height * wf * (5.6 * len as f64 - 1.6) / 6.0;
    // Width, the most and the least height the line is drawn at, and its direction.
    let (w, h, low, rotation) = match (span, second) {
        (Some(_), Some(p)) if no_width => (shaped, height, height, origin.angle_to(p)),
        // Unstretched is the larger outcome: a span this near the cutoff is far shorter than the text.
        (Some(d), Some(p)) if t.halign == HAlign::Fit && !fits(d) => (unstretched, height, height, origin.angle_to(p)),
        (Some(d), Some(p)) if t.halign == HAlign::Fit => (d, height, height, origin.angle_to(p)),
        (Some(d), Some(p)) => (d, height * d / narrowest, height * d / widest, origin.angle_to(p)),
        _ => (natural, t.height, t.height, t.rotation),
    };
    let dx = match t.halign {
        HAlign::Left | HAlign::Aligned | HAlign::Fit => 0.0,
        HAlign::Center | HAlign::Middle => -w / 2.0,
        HAlign::Right => -w,
    };
    // Where the baseline of a line drawn `drawn_h` high lies. Bottom justification lifts the line
    // by a third of the height it is drawn at.
    let baseline = |drawn_h: f64| match (t.halign, t.valign) {
        (HAlign::Middle, _) | (_, VAlign::Middle) => -drawn_h / 2.0,
        (_, VAlign::Baseline) => 0.0,
        (_, VAlign::Bottom) => drawn_h / 3.0,
        (_, VAlign::Top) => -drawn_h,
    };
    // The fonts draw an underline a fifth of the drawn height below the baseline and an overline
    // a fifth of it above the line's top.
    let below = if drawn.underlined { 0.2 } else { 0.0 };
    let above = if drawn.overlined { 1.2 } else { 1.0 };
    // The box from its bottom to its top: it starts where the lowest of the shortest and the
    // tallest possible line would and ends where the highest of the two would.
    let [(b0, t0), (b1, t1)] = [low, h].map(|drawn_h| (baseline(drawn_h) - below * drawn_h, baseline(drawn_h) + above * drawn_h));
    let (y0, y1) = (b0.min(b1), t0.max(t1));
    let local = [Vec2::new(dx, y0), Vec2::new(dx + w, y0), Vec2::new(dx + w, y1), Vec2::new(dx, y1)];
    // Backwards and upside-down text is mirrored about the point it is placed by.
    let (mx, my) = (if t.backwards { -1.0 } else { 1.0 }, if t.upside_down { -1.0 } else { 1.0 });
    Bounds2::from_points(local.map(|p| origin + Vec2::new(p.x * mx, p.y * my).rotate(rotation)))
}

/// A text that draws no glyph (empty, or only blanks and non-breaking spaces) takes no room.
fn blank(s: &str) -> bool {
    s.chars().all(char::is_whitespace)
}

/// Approximate box of an MTEXT, from its attachment point, width and line count.
/// The polyline's drawn extent: its centre line, widened by the filled band of every segment,
/// with the constant width or each segment's own start/end widths tapering along it, as drawn.
fn lwpolyline_bounds(p: &LwPolyline) -> Bounds2 {
    let mut b = Polyline { vertices: p.vertices.clone(), closed: p.closed }.bounds();
    let n = p.vertices.len();
    let count = if p.closed { n } else { n.saturating_sub(1) };
    // The constant width wins, as when drawing; non-finite or negative widths count as zero.
    let half = |w: f64| if w.is_finite() && w > 0.0 { w / 2.0 } else { 0.0 };
    for i in 0..count {
        let (Some(v), Some(w)) = (p.vertices.get(i), p.vertices.get((i + 1) % n)) else { continue };
        let (h0, h1) = if p.const_width > 0.0 { (half(p.const_width), half(p.const_width)) } else { (half(v.start_width), half(v.end_width)) };
        if h0 == 0.0 && h1 == 0.0 {
            // A thin segment: the centre line already counts.
            continue;
        }
        match bulge_to_arc(v.p, w.p, v.bulge) {
            // A straight segment's band is a trapezoid: its four corners are exact.
            None if !v.p.near(w.p, EPS) => {
                let nrm = (w.p - v.p).normalized().perp();
                for q in [v.p + nrm * h0, v.p - nrm * h0, w.p + nrm * h1, w.p - nrm * h1] {
                    b.add(q);
                }
            }
            None => {}
            // An arc segment: both band edges, sampled finely along the arc with the width
            // interpolated along it, then widened by the sampling tolerance so the curve between
            // samples is inside.
            Some((arc, ccw)) => {
                let outer = arc.radius + h0.max(h1);
                let tol = outer * 1e-4;
                let mut pts = Vec::new();
                Arc { radius: outer, ..arc }.tessellate(tol, &mut pts);
                let last = pts.len().saturating_sub(1).max(1) as f64;
                let mut edges = Bounds2::EMPTY;
                for (k, q) in pts.iter().enumerate() {
                    // The fraction along the segment, which runs against the arc when not ccw.
                    let t = k as f64 / last;
                    let t = if ccw { t } else { 1.0 - t };
                    let h = h0 + (h1 - h0) * t;
                    let dir = (*q - arc.center).normalized();
                    edges.add(arc.center + dir * (arc.radius + h));
                    edges.add(arc.center + dir * (arc.radius - h));
                }
                if !edges.is_empty() {
                    b = b.union(&edges.expand(tol));
                }
            }
        }
    }
    b
}
