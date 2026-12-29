//! Where a symbol's texts go: text boxes, a symbol's own registry keys
//! (`text.<rep>.*`), the anchors a tag or label is placed at, the placement of tag blocks beside their symbols,
//! the anchors a text could move to without touching a wire or another text, and the runs whose first symbol
//! alone shows its tag. The texts' styles and sizes come from the look
//! ([`ecad_model::look::Look`]).
//!
//! This module draws nothing and stores nothing.

use ecad_model::look::{Look, RunRule, TextKind};
use ecad_model::registry::Scope;
use ecad_model::{Compass8, DeviceId, Document, PageId, Place, RepresentationId, TextHAlign, TextVAlign};

use crate::defaults::text as d;

// ---------------------------------------------------------------- Boxes

/// The box of a one-line text of `width` and `height` at `at` with this justification.
pub(crate) fn text_box(width: f64, height: f64, at: ecad_model::Pt, h: TextHAlign, v: TextVAlign) -> (ecad_model::Pt, ecad_model::Pt) {
    let x0 = match h {
        TextHAlign::Center => at.x - width / 2.0,
        TextHAlign::Right => at.x - width,
        _ => at.x,
    };
    let y0 = match v {
        TextVAlign::Top => at.y - height,
        TextVAlign::Middle => at.y - height / 2.0,
        TextVAlign::Bottom | TextVAlign::Baseline => at.y,
    };
    (ecad_model::Pt::new(x0, y0), ecad_model::Pt::new(x0 + width, y0 + height))
}

/// Where a text `width` long and `height` high goes when it is turned a quarter, so that its box on the page
/// (`height` wide, `width` tall) sits at `at` with the page justification `h`, `v`: its alignment point and its own
/// justification (left top: it reads upwards from the box's bottom, its top along the box's left edge).
pub(crate) fn turned_at(width: f64, height: f64, at: ecad_model::Pt, h: TextHAlign, v: TextVAlign) -> (ecad_model::Pt, TextHAlign, TextVAlign) {
    let (lo, _) = text_box(height, width, at, h, v);
    (lo, TextHAlign::Left, TextVAlign::Top)
}

/// The box on the page of a text `width` long and `height` high at `at` with justification `h`, `v`, turned
/// `turn` about its alignment point.
pub(crate) fn turned_box(
    width: f64, height: f64, at: ecad_model::Pt, h: TextHAlign, v: TextVAlign, turn: ecad_model::TextTurn,
) -> (ecad_model::Pt, ecad_model::Pt) {
    let (lo, hi) = text_box(width, height, at, h, v);
    if turn.is_upright() {
        return (lo, hi);
    }
    // A quarter turn counter-clockwise about `at`: (dx, dy) → (−dy, dx).
    let (x0, x1) = (at.x - (hi.y - at.y), at.x - (lo.y - at.y));
    let (y0, y1) = (at.y + (lo.x - at.x), at.y + (hi.x - at.x));
    (ecad_model::Pt::new(x0, y0), ecad_model::Pt::new(x1, y1))
}

/// The box on the page of text `d` as it is drawn.
pub(crate) fn drawn_box(doc: &Document, d: &crate::devices::texts::DerivedText, m: &dyn Look) -> (ecad_model::Pt, ecad_model::Pt) {
    let w = m.width(doc, d.kind, ecad_model::look::TextStyle { height: d.height, ..m.text_style(doc, d.kind) }, &d.value);
    turned_box(w, d.height, d.at, d.halign, d.valign, d.rotation)
}

/// Whether the line `a`–`b` runs through the inside of box `r` (one along its edge does not).
pub(crate) fn runs_through(r: (ecad_model::Pt, ecad_model::Pt), a: ecad_model::Pt, b: ecad_model::Pt) -> bool {
    const TOUCH: f64 = 1e-6;
    let (mut from, mut to) = (0.0_f64, 1.0_f64);
    for (start, step, lo, hi) in [(a.x, b.x - a.x, r.0.x, r.1.x), (a.y, b.y - a.y, r.0.y, r.1.y)] {
        if step.abs() < TOUCH {
            if start <= lo + TOUCH || start >= hi - TOUCH {
                return false;
            }
            continue;
        }
        let (p, q) = ((lo - start) / step, (hi - start) / step);
        (from, to) = (from.max(p.min(q)), to.min(p.max(q)));
    }
    to - from > TOUCH
}

// ---------------------------------------------------------------- Symbol keys

/// The prefix of a symbol's own text keys on its component: `text.<rep>.`.
pub(crate) fn symbol_prefix(rep: RepresentationId) -> String {
    format!("text.{}.", rep.hex())
}

/// A symbol's own text keys and values on its component (`text.<rep>.*`).
pub(crate) fn symbol_text_keys(props: &ecad_model::Properties, rep: RepresentationId) -> Vec<(String, String)> {
    let prefix = symbol_prefix(rep);
    props.range(prefix.clone()..).take_while(|(k, _)| k.starts_with(&prefix)).map(|(k, v)| (k.clone(), v.clone())).collect()
}

/// Whether `key` is a symbol's own text key (`text.<32 hex digits>.…`).
pub(crate) fn is_symbol_key(key: &str) -> bool {
    key.strip_prefix("text.").and_then(|r| r.split_once('.')).is_some_and(|(id, _)| id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// The properties of a copy of a device with its symbols, each `(old, new)`: every symbol key of the
/// source device is dropped, and each `old`'s own keys come back under its `new`.
pub fn copy_symbol_keys(props: &mut ecad_model::Properties, symbols: &[(RepresentationId, RepresentationId)]) {
    let mut mine = Vec::new();
    for (old, new) in symbols {
        mine.extend(symbol_text_keys(props, *old).into_iter().map(|(k, v)| (rename_symbol_key(&k, *old, *new), v)));
    }
    props.retain(|k, _| !is_symbol_key(k));
    props.extend(mine);
}

/// `key` of symbol `old` as the same key of symbol `new`.
pub(crate) fn rename_symbol_key(key: &str, old: RepresentationId, new: RepresentationId) -> String {
    match key.strip_prefix(&symbol_prefix(old)) {
        Some(rest) => format!("{}{rest}", symbol_prefix(new)),
        None => key.to_string(),
    }
}

// ---------------------------------------------------------------- Placement

/// Most tag blocks on a page that search for a free place; beyond it a block takes its first
/// candidate (a guard on hostile pages).
const MAX_PLACED_BLOCKS: usize = 5_000;
/// Most obstacles on a page that are looked at; beyond it blocks take their first candidate.
const MAX_OBSTACLES: usize = 50_000;
/// The side of a cell of the obstacle grid, millimetres (a performance guard, not a preference).
const CELL: f64 = 20.0;
/// Most cells one box is filed under (a guard: a huge box is filed under none and never collides).
const MAX_CELLS_PER_BOX: i64 = 400;

/// An axis-aligned box `(lo, hi)`.
pub(crate) type TextBox = (ecad_model::Pt, ecad_model::Pt);

fn finite_box(b: &TextBox) -> bool {
    b.0.is_finite() && b.1.is_finite()
}

pub(crate) fn overlap_area(a: &TextBox, b: &TextBox) -> f64 {
    #[cfg(feature = "test-counts")]
    crate::dev::count_box();
    let w = a.1.x.min(b.1.x) - a.0.x.max(b.0.x);
    let h = a.1.y.min(b.1.y) - a.0.y.max(b.0.y);
    if w > 0.0 && h > 0.0 { w * h } else { 0.0 }
}

/// Obstacles filed in a uniform grid of [`CELL`] cells.
#[derive(Default)]
struct Obstacles {
    boxes: Vec<TextBox>,
    cells: std::collections::HashMap<(i64, i64), Vec<usize>>,
}

impl Obstacles {
    fn cell_range(b: &TextBox) -> Option<(i64, i64, i64, i64)> {
        let c = |v: f64| (v / CELL).floor();
        let (x0, y0, x1, y1) = (c(b.0.x), c(b.0.y), c(b.1.x), c(b.1.y));
        if ![x0, y0, x1, y1].iter().all(|v| v.is_finite() && v.abs() < 1e12) {
            return None;
        }
        let (x0, y0, x1, y1) = (x0 as i64, y0 as i64, x1 as i64, y1 as i64);
        ((x1 - x0 + 1).saturating_mul(y1 - y0 + 1) <= MAX_CELLS_PER_BOX).then_some((x0, y0, x1, y1))
    }

    fn add(&mut self, b: TextBox) {
        if !finite_box(&b) || self.boxes.len() >= MAX_OBSTACLES {
            return;
        }
        let i = self.boxes.len();
        self.boxes.push(b);
        if let Some((x0, y0, x1, y1)) = Self::cell_range(&b) {
            for x in x0..=x1 {
                for y in y0..=y1 {
                    self.cells.entry((x, y)).or_default().push(i);
                }
            }
        }
    }

    /// The area of `b` that obstacles cover (overlaps counted per obstacle).
    fn overlap(&self, b: &TextBox) -> f64 {
        let Some((x0, y0, x1, y1)) = Self::cell_range(b) else { return 0.0 };
        let mut seen = std::collections::BTreeSet::new();
        let mut area = 0.0;
        for x in x0..=x1 {
            for y in y0..=y1 {
                for i in self.cells.get(&(x, y)).into_iter().flatten() {
                    if seen.insert(*i)
                        && let Some(o) = self.boxes.get(*i)
                    {
                        area += overlap_area(b, o);
                    }
                }
            }
        }
        area
    }
}

/// Where a symbol's tag block goes: its box and its horizontal justification (the lines are
/// stacked down from the box's top).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BlockPlace {
    pub rect: TextBox,
    pub halign: TextHAlign,
    /// How its lines are turned on the page.
    pub turn: ecad_model::TextTurn,
    /// Its place is stored on the symbol (`textplace`).
    pub moved: bool,
    /// No candidate was free: the block overlaps something.
    pub overlaps: bool,
}

impl BlockPlace {
    /// The alignment point of a line whose top is at `top`: left, centre or right of the box.
    pub(crate) fn line_at(&self, top: f64) -> ecad_model::Pt {
        let x = match self.halign {
            TextHAlign::Right => self.rect.1.x,
            TextHAlign::Center => (self.rect.0.x + self.rect.1.x) / 2.0,
            _ => self.rect.0.x,
        };
        ecad_model::Pt::new(x, top)
    }
}

/// The box of a block `w` × `h` anchored at `at` with a two-letter justification.
pub(crate) fn block_rect(at: ecad_model::Pt, w: f64, h: f64, halign: TextHAlign, v: TextVAlign) -> TextBox {
    let x0 = match halign {
        TextHAlign::Right => at.x - w,
        TextHAlign::Center => at.x - w / 2.0,
        _ => at.x,
    };
    let y1 = match v {
        TextVAlign::Top => at.y,
        TextVAlign::Middle => at.y + h / 2.0,
        TextVAlign::Bottom | TextVAlign::Baseline => at.y + h,
    };
    (ecad_model::Pt::new(x0, y1 - h), ecad_model::Pt::new(x0 + w, y1))
}

/// The candidates for a block `w` × `h` beside a symbol box `(lo, hi)`, in
/// order: (box, halign).
pub fn candidates(lo: ecad_model::Pt, hi: ecad_model::Pt, vertical: bool, w: f64, h: f64, gap: f64) -> [(TextBox, TextHAlign); 5] {
    use ecad_model::Pt;
    let cx = (lo.x + hi.x) / 2.0;
    let cy = (lo.y + hi.y) / 2.0;
    let r = |x0: f64, y0: f64| (Pt::new(x0, y0), Pt::new(x0 + w, y0 + h));
    let left_top = (r(lo.x - gap - w, hi.y - h), TextHAlign::Right);
    let left_mid = (r(lo.x - gap - w, cy - h / 2.0), TextHAlign::Right);
    let right_top = (r(hi.x + gap, hi.y - h), TextHAlign::Left);
    let right_mid = (r(hi.x + gap, cy - h / 2.0), TextHAlign::Left);
    let above = (r(cx - w / 2.0, hi.y + gap), TextHAlign::Center);
    let above_left = (r(lo.x, hi.y + gap), TextHAlign::Left);
    let below = (r(cx - w / 2.0, lo.y - gap - h), TextHAlign::Center);
    if vertical { [left_top, left_mid, right_top, above, below] } else { [above, above_left, below, left_mid, right_mid] }
}

/// The places of a reference arrow's name, in order: in line with the places its other ends are at, past them, so that the
/// names of arrows side by side stand in a row; those of a tag, beside the arrow; then along its wire, where the arrow
/// starts. An upright arrow's name reads upwards in line with its places and along its wire.
fn arrow_candidates(b: &Block, gap: f64) -> Vec<(TextBox, TextHAlign, ecad_model::TextTurn)> {
    use ecad_model::{Pt, TextTurn};
    let o = b.placement.origin;
    // Along the arrow, and across it.
    let split = |p: Pt| if b.vertical { (p.y, p.x) } else { (p.x, p.y) };
    let join = |along: f64, across: f64| if b.vertical { Pt::new(across, along) } else { Pt::new(along, across) };
    let ((start, wire), (middle, _)) = (split(o), split(Pt::new((b.lo.x + b.hi.x) / 2.0, (b.lo.y + b.hi.y) / 2.0)));
    let forward = middle >= start;
    let turn = if b.vertical { TextTurn::Quarter } else { b.turn };
    let at = |along: f64, across: f64| ((join(along, across), join(along + b.w, across + b.h)), TextHAlign::Left, turn);
    let past = b.places.and_then(|(lo, hi)| {
        let ((from, low), (to, high)) = (split(lo), split(hi));
        // Not where the places stand beside the arrow.
        let in_line = low <= wire && wire <= high && if forward { from >= middle } else { to <= middle };
        in_line.then(|| at(if forward { to + b.h } else { from - b.h - b.w }, (low + high - b.h) / 2.0))
    });
    let behind = if forward { start - b.w } else { start };
    let beside = candidates(b.lo, b.hi, b.vertical, b.w, b.h, gap).into_iter().map(|(r, h)| (r, h, b.turn));
    // Over a level wire and left of an upright one first, as its number stands.
    let sides = if b.vertical { [wire - gap - b.h, wire + gap] } else { [wire + gap, wire - gap - b.h] };
    past.into_iter().chain(beside).chain(sides.map(|across| at(behind, across))).collect()
}

/// The places of a strip's tag block beside the box `(lo, hi)` of the first terminal of its run, in order: the starter's
/// default side `first`, then left at mid-height, left above and left below, all on the page however the terminal is
/// turned; then the same three with the block reading upwards, which fits between the page's edge or a neighbouring
/// circuit and the terminal. A block whose turn is stored (`turn_kept`) keeps it.
fn strip_candidates(b: &Block, first: Compass8, gap: f64) -> Vec<(TextBox, TextHAlign, ecad_model::TextTurn)> {
    use ecad_model::TextTurn;
    let left = [Compass8::W, Compass8::Nw, Compass8::Sw];
    let beside = |c: Compass8, w: f64, h: f64, turn: TextTurn| {
        let (at, ha, va) = beside(b.lo, b.hi, c, gap);
        (block_rect(at, w, h, ha, va), ha, turn)
    };
    let mut out: Vec<_> = std::iter::once(first).chain(left.into_iter().filter(|c| *c != first)).map(|c| beside(c, b.w, b.h, b.turn)).collect();
    if !b.turn_kept {
        out.extend(left.into_iter().map(|c| beside(c, b.h, b.w, TextTurn::Quarter)));
    }
    out
}

// ---------------------------------------------------------------- Anchors

/// The side of the page anchor `c` of a symbol at `pl` is on: the anchor turned and mirrored with the symbol (to the
/// nearest of the eight sides; `c` itself for a placement that maps no direction).
pub(crate) fn page_anchor(c: Compass8, pl: &ecad_model::Placement) -> Compass8 {
    let (dx, dy) = c.step();
    let o = pl.apply(ecad_model::Pt::new(0.0, 0.0));
    let q = pl.apply(ecad_model::Pt::new(f64::from(dx), f64::from(dy)));
    Compass8::nearest(q.x - o.x, q.y - o.y).unwrap_or(c)
}

/// The alignment point and justification of a text beside the box `(lo, hi)` on page side `c`, `gap` away from it:
/// on that side's edge or corner, justified away from the box. A point's label takes a box of no size at the point.
pub(crate) fn beside(lo: ecad_model::Pt, hi: ecad_model::Pt, c: Compass8, gap: f64) -> (ecad_model::Pt, TextHAlign, TextVAlign) {
    let (dx, dy) = c.step();
    let x = match dx {
        1 => hi.x + gap,
        -1 => lo.x - gap,
        _ => (lo.x + hi.x) / 2.0,
    };
    let y = match dy {
        1 => hi.y + gap,
        -1 => lo.y - gap,
        _ => (lo.y + hi.y) / 2.0,
    };
    let (h, v) = c.justify().align();
    (ecad_model::Pt::new(x, y), h, v)
}

/// Where a text with place `place` of a symbol at `pl` goes on the page: its alignment point and justification.
/// An anchor is beside the box `(lo, hi)` (the symbol's, or a point's), `gap` away; a point is in the symbol's frame.
/// `None` when the point is not finite on the page.
pub(crate) fn placed(
    place: Place, pl: &ecad_model::Placement, lo: ecad_model::Pt, hi: ecad_model::Pt, gap: f64,
) -> Option<(ecad_model::Pt, TextHAlign, TextVAlign)> {
    let (at, h, v) = match place {
        Place::Anchor(c) => beside(lo, hi, page_anchor(c, pl), gap),
        Place::At { at, justify } => {
            let (h, v) = justify.align();
            (pl.apply(at), h, v)
        }
    };
    at.is_finite().then_some((at, h, v))
}

/// A page point in a placement's local frame (the inverse of `Placement::apply`).
pub(crate) fn to_local(pl: &ecad_model::Placement, p: ecad_model::Pt) -> Option<ecad_model::Pt> {
    if !pl.is_valid() || !p.is_finite() {
        return None;
    }
    let (dx, dy) = (p.x - pl.origin.x, p.y - pl.origin.y);
    let (s, c) = pl.rotation.sin_cos();
    let (x, y) = ((c * dx + s * dy) / pl.scale, (-s * dx + c * dy) / pl.scale);
    let x = if pl.mirror { -x } else { x };
    let q = ecad_model::Pt::new(x, y);
    q.is_finite().then_some(q)
}

/// One tag block, or one reference arrow's name, to place: its symbol, the symbol's box, orientation and placement, and
/// the block's size.
#[derive(Debug, Clone)]
pub struct Block {
    pub rep: RepresentationId,
    /// The device it names; none for an arrow's name.
    pub component: Option<DeviceId>,
    pub lo: ecad_model::Pt,
    pub hi: ecad_model::Pt,
    pub vertical: bool,
    pub placement: ecad_model::Placement,
    pub w: f64,
    pub h: f64,
    /// Its place: stored on the symbol, else its starter's default anchor; `None` for the automatic placement.
    pub place: Option<Place>,
    /// Whether the place is stored on the symbol.
    pub stored: bool,
    /// How its lines are turned: a turned block's `w` and `h` are its box on the page (its lines stacked left to
    /// right, each reading upwards).
    pub turn: ecad_model::TextTurn,
    /// Whether the turn is stored on the symbol.
    pub turn_kept: bool,
    /// Where an arrow says its other ends are.
    pub places: Option<TextBox>,
}

/// What lies on a page before its tag blocks are placed.
pub(crate) struct Ground {
    texts: Obstacles,
    symbols: Obstacles,
    /// Lines, each a little grown.
    lines: Obstacles,
}

/// How much worse a square millimetre of a text or of a symbol is to cover than one of a line.
const TEXT_WORSE: f64 = 4.0;
const SYMBOL_WORSE: f64 = 4.0;

impl Ground {
    /// The symbols and wires of `page`, the wires grown by `text.wire_clearance`. The frame's inside edge is checked separately ([`place_blocks`]).
    pub(crate) fn of(doc: &Document, page: PageId) -> Ground {
        let mut g = Ground { texts: Obstacles::default(), symbols: Obstacles::default(), lines: Obstacles::default() };
        let clear = ecad_model::registry::resolve(doc, &d::WIRE_CLEARANCE, Scope::project()).length(doc);
        for (_, r) in doc.representations_on(page).filter(|(_, r)| r.form == ecad_model::Form::Symbol) {
            if let Some(b) = crate::wires::placing::drawn_box(doc, r) {
                g.symbols.add(b);
            }
        }
        for (a, b) in wire_segments(doc, page) {
            g.lines.add(around_line(a, b, clear));
        }
        g
    }

    pub(crate) fn add_texts(&mut self, boxes: &[TextBox]) {
        boxes.iter().for_each(|b| self.texts.add(*b));
    }

    pub(crate) fn add_lines(&mut self, boxes: &[TextBox]) {
        boxes.iter().for_each(|b| self.lines.add(*b));
    }

    /// How bad it is to stand at `b`: 0 where it covers nothing.
    pub(crate) fn covered(&self, b: &TextBox) -> f64 {
        TEXT_WORSE * self.texts.overlap(b) + SYMBOL_WORSE * self.symbols.overlap(b) + self.lines.overlap(b)
    }

    fn is_full(&self) -> bool {
        [&self.texts, &self.symbols, &self.lines].iter().any(|o| o.boxes.len() >= MAX_OBSTACLES)
    }
}

/// The box round the line `a`-`b`, grown by `clear`.
pub(crate) fn around_line(a: ecad_model::Pt, b: ecad_model::Pt, clear: f64) -> TextBox {
    (ecad_model::Pt::new(a.x.min(b.x) - clear, a.y.min(b.y) - clear), ecad_model::Pt::new(a.x.max(b.x) + clear, a.y.max(b.y) + clear))
}

/// From one place tried along a side of a symbol to the next, mm, and the most tried along one side.
const SLIDE_MM: f64 = 1.25;
const MOST_SLIDES: u32 = 80;

/// The places along all four sides of the symbol, for a block with none of its usual places clear: the least slid from the
/// middle of a side first. `k`: a millimetre in drawing units.
fn along_the_sides(b: &Block, gap: f64, k: f64, turns: &[(f64, f64, ecad_model::TextTurn)]) -> Vec<(TextBox, TextHAlign, ecad_model::TextTurn)> {
    use ecad_model::Pt;
    let mut out: Vec<(f64, u8, (TextBox, TextHAlign, ecad_model::TextTurn))> = Vec::new();
    for (w, h, turn) in turns {
        // The places from just past one end of a side to just past the other, by how far each is from the middle.
        let slides = |lo: f64, hi: f64, size: f64| {
            let most = (hi - lo + size) / 2.0;
            let n = ((most / (SLIDE_MM * k)).floor() as u32).min(MOST_SLIDES);
            let mid = (lo + hi - size) / 2.0;
            (0..=n).flat_map(|i| [1.0, -1.0].map(|way| way * f64::from(i) * SLIDE_MM * k)).map(move |by| (by.abs(), mid + by))
        };
        let at = |x: f64, y: f64| (Pt::new(x, y), Pt::new(x + w, y + h));
        // Level symbols are named above first, upright ones beside.
        let (beside, over) = if b.vertical { (0, 2) } else { (2, 0) };
        for (far, y) in slides(b.lo.y, b.hi.y, *h) {
            out.push((far, beside, (at(b.lo.x - gap - w, y), TextHAlign::Right, *turn)));
            out.push((far, beside + 1, (at(b.hi.x + gap, y), TextHAlign::Left, *turn)));
        }
        for (far, x) in slides(b.lo.x, b.hi.x, *w) {
            out.push((far, over, (at(x, b.hi.y + gap), TextHAlign::Center, *turn)));
            out.push((far, over + 1, (at(x, b.lo.y - gap - h), TextHAlign::Center, *turn)));
        }
    }
    out.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
    out.into_iter().map(|(_, _, place)| place).collect()
}

/// Place every tag block of `page`: blocks with a stored place there, then the strips' tags (a default anchor of their
/// starter) left of the first terminal of their run, then the other tags, then the arrows' names, each in reading order at
/// the first of its usual places that is clear of `ground`, else at the first clear one along the sides of its symbol, else where it covers the
/// least, a text and a symbol counting for more than a line. It never crosses the frame's inside edge when a place inside it
/// exists. Each placed block becomes an obstacle. Deterministic: the result does not depend on op order.
pub(crate) fn place_blocks(
    doc: &Document, page: PageId, blocks: &[Block], mut ground: Ground, look: &dyn Look,
) -> std::collections::BTreeMap<RepresentationId, BlockPlace> {
    let mut out = std::collections::BTreeMap::new();
    let grid = ecad_model::document::sheet::Grid::of(doc, page);
    let frame =
        (ecad_model::Pt::new(grid.frame_left(), grid.frame_bottom()), ecad_model::Pt::new(grid.frame_left() + grid.area_width(), grid.frame_top()));
    let inside = |b: &TextBox| !finite_box(&frame) || (b.0.x >= frame.0.x && b.0.y >= frame.0.y && b.1.x <= frame.1.x && b.1.y <= frame.1.y);
    let gap = ecad_model::registry::resolve(doc, &d::TAG_GAP, Scope::project()).number() * look.text_style(doc, TextKind::Tag).height;
    let mut free: Vec<(&Block, Option<Compass8>)> = Vec::new();
    for b in blocks {
        let stored = b
            .place
            .filter(|_| b.stored)
            .and_then(|place| placed(place, &b.placement, b.lo, b.hi, gap))
            .map(|(at, h, v)| (block_rect(at, b.w, b.h, h, v), h))
            .filter(|(r, _)| finite_box(r));
        match (stored, b.place) {
            (Some((rect, halign)), _) => {
                ground.add_texts(&[rect]);
                out.insert(b.rep, BlockPlace { rect, halign, turn: b.turn, moved: true, overlaps: false });
            }
            (None, Some(Place::Anchor(c))) if !b.stored => free.push((b, Some(c))),
            _ => free.push((b, None)),
        }
    }
    // The strips' tags, then the other tags, then the arrows' names; each in reading order: box top (highest first), then
    // box left, then representation ID.
    free.sort_by(|(a, i), (b, j)| {
        (j.is_some().cmp(&i.is_some()))
            .then(a.component.is_none().cmp(&b.component.is_none()))
            .then(b.hi.y.total_cmp(&a.hi.y))
            .then(a.lo.x.total_cmp(&b.lo.x))
            .then(a.rep.cmp(&b.rep))
    });
    for (i, (b, strip)) in free.into_iter().enumerate() {
        let usual = match strip {
            Some(first) => strip_candidates(b, first, gap),
            None if b.component.is_none() => arrow_candidates(b, gap),
            None => candidates(b.lo, b.hi, b.vertical, b.w, b.h, gap).into_iter().map(|(r, h)| (r, h, b.turn)).collect(),
        };
        let mut best = usual.first().copied().filter(|x| finite_box(&x.0));
        let mut covers = false;
        if i < MAX_PLACED_BLOCKS && !ground.is_full() {
            let mut least: Option<f64> = None;
            // The first clear place of `places`, keeping the one that covers the least so far.
            let mut look_at = |places: Vec<(TextBox, TextHAlign, ecad_model::TextTurn)>| {
                // An arrow's name, at the end of a run, keeps a little off the frame's line too.
                let room = if b.component.is_none() { gap } else { 0.0 };
                for x in places.into_iter().filter(|x| finite_box(&x.0) && inside(&crate::wires::label_grid::grown(&x.0, room))) {
                    let c = ground.covered(&x.0);
                    if least.is_none_or(|l| c < l) {
                        (least, best) = (Some(c), Some(x));
                    }
                    if c == 0.0 {
                        return true;
                    }
                }
                false
            };
            covers = !look_at(usual) && {
                let turned = (strip.is_some() && !b.turn_kept).then_some((b.h, b.w, ecad_model::TextTurn::Quarter));
                let turns: Vec<_> = std::iter::once((b.w, b.h, b.turn)).chain(turned).collect();
                !look_at(along_the_sides(b, gap, grid.k, &turns))
            };
        }
        let Some((rect, halign, turn)) = best else { continue };
        ground.add_texts(&[rect]);
        out.insert(b.rep, BlockPlace { rect, halign, turn, moved: false, overlaps: covers });
    }
    out
}

// ---------------------------------------------------------------- Free anchors

/// Whether the segment `a`–`b` passes through the inside of the box `(lo, hi)` (touching its edge does not count).
fn segment_crosses(a: ecad_model::Pt, b: ecad_model::Pt, lo: ecad_model::Pt, hi: ecad_model::Pt) -> bool {
    // Clip the segment's parameter range to the box's open slab on each axis.
    let (mut t0, mut t1) = (0.0_f64, 1.0_f64);
    for (p, d, min, max) in [(a.x, b.x - a.x, lo.x, hi.x), (a.y, b.y - a.y, lo.y, hi.y)] {
        if d == 0.0 {
            if p <= min || p >= max {
                return false;
            }
            continue;
        }
        let (u, v) = ((min - p) / d, (max - p) / d);
        let (u, v) = if u < v { (u, v) } else { (v, u) };
        t0 = t0.max(u);
        t1 = t1.min(v);
        if t0 >= t1 {
            return false;
        }
    }
    t0 < t1
}

/// The wire segments drawn on `page`.
pub(crate) fn wire_segments(doc: &Document, page: PageId) -> Vec<(ecad_model::Pt, ecad_model::Pt)> {
    let mut out = Vec::new();
    for (_, r) in doc.representations_on(page) {
        if !matches!(r.subject, ecad_model::Subject::Route(_)) {
            continue;
        }
        for item in r.items.iter().filter_map(|i| doc.items().get(i)) {
            let pts: &[ecad_model::Pt] = match &item.kind {
                ecad_model::ItemKind::Primitive(ecad_model::Primitive::Line { a, b }) => {
                    out.push((*a, *b));
                    continue;
                }
                ecad_model::ItemKind::Primitive(ecad_model::Primitive::Polyline { vertices, .. }) => vertices,
                _ => continue,
            };
            out.extend(pts.windows(2).filter_map(|w| Some((*w.first()?, *w.get(1)?))));
        }
    }
    out
}

/// A symbol's text as it moves: the box each anchor gives it, the box it has now, and what it must not cover.
struct Moving {
    anchors: Vec<(Compass8, TextBox)>,
    now: TextBox,
    others: Vec<TextBox>,
    wires: Vec<(ecad_model::Pt, ecad_model::Pt)>,
}

/// Text `kind` of symbol `rep` (its tag block, or the label of its point keyed `key`) as it moves; `None` when the
/// symbol, or that text of it, is not on a page.
fn moving_text(doc: &Document, rep: RepresentationId, kind: TextKind, key: Option<&ecad_model::PointKey>, m: &dyn Look) -> Option<Moving> {
    use crate::devices::texts::{PageText, TextOf};
    use ecad_model::Word;
    let r = doc.representations().get(&rep)?;
    let (def, pl) = crate::devices::tags::rep_definition(doc, r)?;
    let (lo, hi) = crate::devices::texts::placed_box(def, &pl)?;
    let all = crate::devices::texts::all_texts_measured(doc, r.page, None, m);
    let measure = |t: &PageText| drawn_box(doc, &t.text, m);
    // The texts that move together: a tag block's lines, or the one label.
    let point = |t: &ecad_model::ConnectionPointId| crate::devices::texts::point_key(doc, *t);
    let moving = |t: &PageText| {
        t.text.rep == rep
            && match (kind, t.text.of) {
                (TextKind::Tag, TextOf::Tag) => true,
                (TextKind::Tag, TextOf::Description | TextOf::ManufacturerPartNo) => !def.places_own_texts(),
                (TextKind::Description, TextOf::Rating) => true,
                (TextKind::PointLabel, TextOf::ConnectionPoint(p)) => point(&p).as_ref() == key,
                _ => false,
            }
    };
    let mine: Vec<&PageText> = all.iter().filter(|t| moving(t)).collect();
    let first = mine.first()?;
    let shown: Vec<TextBox> = mine.iter().filter(|t| t.shown).map(|t| measure(t)).collect();
    let boxes = if shown.is_empty() { vec![measure(first)] } else { shown };
    let now = boxes.iter().skip(1).fold(*boxes.first()?, |a, b| {
        (ecad_model::Pt::new(a.0.x.min(b.0.x), a.0.y.min(b.0.y)), ecad_model::Pt::new(a.1.x.max(b.1.x), a.1.y.max(b.1.y)))
    });
    let (w, h) = boxes.iter().fold((0.0_f64, 0.0_f64), |(w, h), b| (w.max(b.1.x - b.0.x), h + (b.1.y - b.0.y)));
    // What it is placed beside, and how far away.
    let (around, gap) = match first.text.of {
        TextOf::ConnectionPoint(t) => {
            let at = ecad_model::connectivity::derive::connection_point_positions(doc, r.page)
                .into_iter()
                .find(|(x, rid, _)| *x == t && *rid == rep)
                .map_or(first.text.at, |(_, _, p)| p);
            (crate::devices::texts::label_anchor_box(doc, r, t, at, Some((lo, hi))), crate::devices::texts::label_gap(doc, first.text.height))
        }
        _ => ((lo, hi), crate::devices::texts::TagSizes::of(doc, m).gap),
    };
    let mut others: Vec<TextBox> = all.iter().filter(|t| t.shown && !moving(t)).map(measure).collect();
    let draws = crate::styles::wire::WireDraws::new(doc);
    others.extend(
        crate::wires::labels::labels_clear_of(
            doc,
            &crate::wires::routes::LineWires::new(doc),
            r.page,
            &std::collections::BTreeSet::new(),
            crate::wires::labels::Drawn { texts: Some(&all), ..Default::default() },
            m,
            &draws,
        )
        .iter()
        .map(crate::wires::labels::label_box),
    );
    let wires = wire_segments(doc, r.page);
    let anchors = Compass8::ALL
        .iter()
        .copied()
        .filter_map(|c| {
            let (at, ha, va) = placed(Place::Anchor(c), &pl, around.0, around.1, gap)?;
            let b = block_rect(at, w, h, ha, va);
            finite_box(&b).then_some((c, b))
        })
        .collect();
    Some(Moving { anchors, now, others, wires })
}

/// The box on the page of text `kind` of symbol `rep` as it is drawn now; `None` as [`moving_text`].
pub(crate) fn box_now(doc: &Document, rep: RepresentationId, kind: TextKind, key: Option<&ecad_model::PointKey>, m: &dyn Look) -> Option<TextBox> {
    moving_text(doc, rep, kind, key, m).map(|mv| mv.now)
}

/// The anchors where text `kind` of symbol `rep` (its tag block, or the label of its point keyed `key`) could go
/// without its box overlapping a wire segment or another shown text on its page (a tag, a label, a wire label): the
/// anchors `textplace` stores (in the symbol's own frame), in compass order. Empty when the symbol, or that text of
/// it, is not on a page.
///
/// # Example
/// The overlap check offers "move tag to `ne`" from the first of them.
pub fn free_anchors(doc: &Document, rep: RepresentationId, kind: TextKind, key: Option<&ecad_model::PointKey>, m: &dyn Look) -> Vec<Compass8> {
    let Some(mv) = moving_text(doc, rep, kind, key, m) else { return Vec::new() };
    mv.anchors
        .iter()
        .filter(|(_, b)| !mv.others.iter().any(|o| overlap_area(b, o) > 0.0) && !mv.wires.iter().any(|(p, q)| segment_crosses(*p, *q, b.0, b.1)))
        .map(|(c, _)| *c)
        .collect()
}

/// Every shown text on `page` with its box: the symbols' own texts (tags, labels, references), then the wire labels.
/// What the overlap test reads.
pub fn shown_text_boxes(doc: &Document, page: ecad_model::PageId, m: &dyn Look) -> Vec<(String, (ecad_model::Pt, ecad_model::Pt))> {
    let texts = crate::devices::texts::all_texts_measured(doc, page, None, m);
    let mut out: Vec<(String, (ecad_model::Pt, ecad_model::Pt))> =
        texts.iter().filter(|t| t.shown).map(|t| (t.text.value.clone(), drawn_box(doc, &t.text, m))).collect();
    let draws = crate::styles::wire::WireDraws::new(doc);
    out.extend(
        crate::wires::labels::labels_clear_of(
            doc,
            &crate::wires::routes::LineWires::new(doc),
            page,
            &std::collections::BTreeSet::new(),
            crate::wires::labels::Drawn { texts: Some(&texts), ..Default::default() },
            m,
            &draws,
        )
        .iter()
        .map(|l| (l.text.clone(), crate::wires::labels::label_box(l))),
    );
    out
}

/// How close, in millimetres, a dragged text's centre must come to an anchor's place to snap to it.
pub const SNAP_MM: f64 = 3.0;

/// The anchor a text dragged by `by` snaps to: the one whose place is nearest the text's new centre, when that is
/// within [`SNAP_MM`]; `None` leaves it where it was dropped.
pub fn snap_anchor(
    doc: &Document, rep: RepresentationId, kind: TextKind, key: Option<&ecad_model::PointKey>, by: ecad_model::Pt, m: &dyn Look,
) -> Option<Compass8> {
    let mv = moving_text(doc, rep, kind, key, m)?;
    let centre = |b: &TextBox| ecad_model::Pt::new((b.0.x + b.1.x) / 2.0, (b.0.y + b.1.y) / 2.0);
    let c = centre(&mv.now);
    let to = ecad_model::Pt::new(c.x + by.x, c.y + by.y);
    mv.anchors
        .iter()
        .map(|(a, b)| {
            let q = centre(b);
            (*a, (q.x - to.x).hypot(q.y - to.y))
        })
        .filter(|(_, d)| d.is_finite() && *d <= SNAP_MM)
        .min_by(|x, y| x.1.total_cmp(&y.1))
        .map(|(a, _)| a)
}

// ---------------------------------------------------------------- Runs

/// Most symbols on a page for which runs are worked out; beyond it every symbol counts as the
/// first of its own run (a guard on hostile pages: the grouping is quadratic in a line's symbols).
const MAX_RUN_SYMBOLS: usize = 20_000;

/// One symbol on a page, as the run grouping sees it.
#[derive(Debug, Clone, Copy)]
struct Placed {
    rep: RepresentationId,
    component: DeviceId,
    /// The run class: the same starter kind (strip terminals, PLC channels, or the starter itself).
    class: u64,
    /// A terminal strip's terminal: its run spans any space, ending only at another device's symbol.
    strip: bool,
    centre: (f64, f64),
    lo: (f64, f64),
    hi: (f64, f64),
}

/// The symbols of `page` that are the first of their run: leftmost of a row,
/// topmost of a column, or a run of one. A run is a maximal set of symbols of one device, of one
/// starter kind, whose centres are within `text.run.align` across the line, whose neighbouring
/// boxes are at most `text.run.gap` apart along it (a terminal strip's terminals: any distance, unless a wire runs along
/// the line from one to the other, which is one circuit passing the strip in two places), with no symbol of another
/// device between them. Rows are tried before columns.
pub(crate) fn run_firsts(doc: &Document, page: PageId) -> std::collections::BTreeSet<RepresentationId> {
    use std::collections::BTreeSet;
    let align = ecad_model::registry::resolve(doc, &d::RUN_ALIGN, Scope::project()).length(doc);
    let gap = ecad_model::registry::resolve(doc, &d::RUN_GAP, Scope::project()).length(doc);
    let mut all: Vec<Placed> = Vec::new();
    for (rid, r) in doc.representations_on(page) {
        let ecad_model::Subject::Device(c) = r.subject else { continue };
        if r.form != ecad_model::Form::Symbol {
            continue;
        }
        let Some((def, pl)) = crate::devices::tags::rep_definition(doc, r) else { continue };
        let Some((lo, hi)) = crate::devices::texts::placed_box(def, &pl) else { continue };
        let strip = crate::devices::texts::run_rule(doc, r) == RunRule::Strip && crate::connectors::run_class(doc, r).is_none();
        let class = match crate::devices::texts::run_rule(doc, r) {
            // A connector's pins run per half, so each half tag shows once per run.
            RunRule::Strip => crate::connectors::run_class(doc, r).unwrap_or(1),
            RunRule::Plc => 2,
            RunRule::None => {
                // Other symbols: their starter (a definition ID otherwise), so only like with like.
                let key = crate::devices::tags::rep_starter(doc, r)
                    .map_or(0, |s| ecad_model::Word::word(s.key).bytes().fold(7u64, |h, b| h.wrapping_mul(31).wrapping_add(u64::from(b))));
                3 + key
            }
        };
        all.push(Placed {
            rep: rid,
            component: c,
            class,
            strip,
            centre: ((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0),
            lo: (lo.x, lo.y),
            hi: (hi.x, hi.y),
        });
    }
    if all.len() > MAX_RUN_SYMBOLS {
        return all.iter().map(|p| p.rep).collect();
    }
    let wires = if all.iter().any(|p| p.strip) { wire_segments(doc, page) } else { Vec::new() };
    let mut placed_in_row: BTreeSet<RepresentationId> = BTreeSet::new();
    let mut firsts: BTreeSet<RepresentationId> = BTreeSet::new();
    // Groups: one device, one class.
    let mut groups: std::collections::BTreeMap<(DeviceId, u64), Vec<Placed>> = std::collections::BTreeMap::new();
    for p in &all {
        groups.entry((p.component, p.class)).or_default().push(*p);
    }
    for axis in [Axis::Row, Axis::Column] {
        for members in groups.values() {
            let free: Vec<Placed> = members.iter().copied().filter(|p| !placed_in_row.contains(&p.rep)).collect();
            for run in runs_along(&free, &all, &wires, axis, align, gap) {
                if run.len() < 2 {
                    continue;
                }
                if let Some(first) = run.first() {
                    firsts.insert(first.rep);
                }
                placed_in_row.extend(run.iter().map(|p| p.rep));
            }
        }
    }
    // Runs of one.
    for p in &all {
        if !placed_in_row.contains(&p.rep) {
            firsts.insert(p.rep);
        }
    }
    firsts
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Axis {
    /// A horizontal row: same y; first is the leftmost.
    Row,
    /// A vertical column: same x; first is the topmost.
    Column,
}

/// The runs of `members` (one device, one class) along `axis`, each in order from its first.
fn runs_along(members: &[Placed], all: &[Placed], wires: &[(ecad_model::Pt, ecad_model::Pt)], axis: Axis, align: f64, gap: f64) -> Vec<Vec<Placed>> {
    // (across, along) coordinates; along grows from the first of a run.
    let key = |p: &Placed| match axis {
        Axis::Row => (p.centre.1, p.centre.0),
        Axis::Column => (p.centre.0, -p.centre.1),
    };
    // The box's extent along the line, in the same direction.
    let span = |p: &Placed| match axis {
        Axis::Row => (p.lo.0, p.hi.0),
        Axis::Column => (-p.hi.1, -p.lo.1),
    };
    let mut sorted: Vec<Placed> = members.to_vec();
    sorted.sort_by(|a, b| key(a).0.total_cmp(&key(b).0).then(key(a).1.total_cmp(&key(b).1)));
    // Lines: consecutive (by across) members within `align` of the line's first.
    let mut lines: Vec<Vec<Placed>> = Vec::new();
    for p in sorted {
        match lines.last_mut() {
            Some(line) if line.first().is_some_and(|f| (key(&p).0 - key(f).0).abs() <= align) => line.push(p),
            _ => lines.push(vec![p]),
        }
    }
    let mut out = Vec::new();
    for mut line in lines {
        line.sort_by(|a, b| key(a).1.total_cmp(&key(b).1));
        let across = line.first().map_or(0.0, |f| key(f).0);
        let Some(component) = line.first().map(|f| f.component) else { continue };
        // Other devices' symbols on this line, by their position along it.
        let mut others: Vec<f64> = all.iter().filter(|o| o.component != component && (key(o).0 - across).abs() <= align).map(|o| key(o).1).collect();
        others.sort_by(f64::total_cmp);
        // The wires running along this line, as their extents along it.
        let along: Vec<(f64, f64)> = wires
            .iter()
            .map(|(a, b)| match axis {
                Axis::Row => ((a.y, a.x), (b.y, b.x)),
                Axis::Column => ((a.x, -a.y), (b.x, -b.y)),
            })
            .filter(|(a, b)| (a.0 - across).abs() <= align && (b.0 - across).abs() <= align)
            .map(|(a, b)| (a.1.min(b.1), a.1.max(b.1)))
            .collect();
        let mut run: Vec<Placed> = Vec::new();
        for p in line {
            let joins = run.last().is_some_and(|prev| {
                let open = span(&p).0 - span(prev).1;
                let (a, b) = (key(prev).1, key(&p).1);
                let between = others.partition_point(|x| *x <= a) < others.partition_point(|x| *x < b);
                // A strip's terminals drawn across its circuits are one run however far apart.
                let wired = || along.iter().any(|(u, v)| *u < span(&p).0 && *v > span(prev).1);
                !between && (open <= gap || (p.strip && !wired()))
            });
            if !joins && !run.is_empty() {
                out.push(std::mem::take(&mut run));
            }
            run.push(p);
        }
        if !run.is_empty() {
            out.push(run);
        }
    }
    out
}
