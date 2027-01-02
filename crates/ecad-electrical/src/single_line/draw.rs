//! The texts and marks of a single-line page, worked out each time it is drawn: a symbol's tag, description and rating, a
//! line's tag and type with its conductors, a busbar's name and supply.
//!
//! # Semantics
//! - The places are fixed: where a symbol has its place for the tag; right of a line that runs upright and above one that runs level, at the middle of its
//!   longest piece, beside the mark for its conductors; above the start of a busbar. They never move to make room.
//! - The mark is one stroke across the line for each line conductor, one ending in a dot for the neutral and one ending in a bar
//!   for the protective earth. A line that nobody and no cable type says the conductors of has none.

use ecad_model::look::{Look, TextKind};
use ecad_model::objects::single_line::Conductors;
use ecad_model::registry::Scope;
use ecad_model::{DeviceId, Document, PageId, Pt, RepresentationId, SlotText};

use super::{busbars_on, conductors, lines_on, symbols_on};
use crate::references::devices::drawn::{HAlign, Part, Shape, VAlign};

/// A busbar's line weight, hundredths of a millimetre: twice a wire's.
pub const BUSBAR_WEIGHT: u16 = 100;
/// The refusal of an edit of one of these texts alone.
pub const DERIVED: &str = "This is worked out from the device or the cable: change it there, or its place by moving what it is beside.";
/// From a symbol, a line or a mark to its texts, mm.
const GAP: f64 = 2.0;
/// The pitch of the lines of a text, in text heights.
const PITCH: f64 = 1.5;
/// The mark: between two strokes, and what more there is before the neutral and before the earth; a stroke's half length along and
/// across the line, the dot and the bar, mm.
const STROKES: f64 = 1.25;
const APART: f64 = 0.75;
const HALF: (f64, f64) = (0.75, 1.5);
const DOT: f64 = 0.45;
const BAR: f64 = 0.75;
/// The sides the dot is drawn with.
const SIDES: u32 = 8;

/// The texts of device `c` beside its single-line symbol, each in its style.
fn device_words(doc: &Document, c: DeviceId) -> Vec<(TextKind, String)> {
    let Some(d) = doc.devices().get(&c) else { return vec![(TextKind::Tag, crate::locations::UNSAID.to_string())] };
    let tag = crate::devices::tags::tag_printed_of(doc, c).unwrap_or_else(|| crate::locations::UNSAID.to_string());
    let description = d.description.as_ref().map(ToString::to_string).unwrap_or_default();
    let rating = crate::circuits::trace::rating_text(doc, c, None);
    let lines = [(TextKind::Tag, tag), (TextKind::Description, description), (TextKind::Description, rating)];
    lines.into_iter().filter(|(_, v)| !v.trim().is_empty()).collect()
}

/// What line `l` says: its cable's tag, and what it is.
fn line_words(doc: &Document, l: &ecad_model::SingleLineLine) -> Vec<(TextKind, String)> {
    let Some(k) = l.cable else { return Vec::new() };
    if !doc.cables().contains_key(&k) {
        return vec![(TextKind::CableText, crate::locations::UNSAID.to_string())];
    }
    let kind = crate::cables::kind_words(doc, k);
    std::iter::once(crate::cables::cable_title(doc, k)).chain(kind).map(|v| (TextKind::CableText, v)).collect()
}

/// The parts of one drawing, in the order they are drawn.
struct Parts<'a> {
    doc: &'a Document,
    look: &'a dyn Look,
    rep: RepresentationId,
    /// Drawing units to a millimetre.
    unit: f64,
    out: Vec<Part>,
}

impl Parts<'_> {
    fn push(&mut self, shape: Shape) {
        let index = u32::try_from(self.out.len()).unwrap_or(u32::MAX);
        self.out.push(Part { rep: self.rep, index, shape, aci: None, row: None, bar: false, place: false });
    }

    fn line(&mut self, a: Pt, b: Pt) {
        self.push(Shape::Line(a, b));
    }

    fn height(&self, kind: TextKind) -> f64 {
        self.look.style(self.doc, kind, Scope::project()).height
    }

    /// `words` under each other with their middle at `at`, or standing on it (`above`).
    fn texts(&mut self, words: Vec<(TextKind, String)>, at: Pt, halign: HAlign, above: bool) {
        let heights: Vec<f64> = words.iter().map(|(k, _)| self.height(*k)).collect();
        let tall = heights.iter().map(|h| h * PITCH).sum::<f64>() - heights.last().map_or(0.0, |h| h * (PITCH - 1.0));
        let mut y = if above { at.y + tall } else { at.y + tall / 2.0 };
        for ((kind, value), height) in words.into_iter().zip(heights) {
            y -= height;
            self.push(Shape::Text { kind, at: Pt::new(at.x, y), value, height, halign, valign: VAlign::Baseline, rotation: 0.0 });
            y -= height * (PITCH - 1.0);
        }
    }

    /// The mark of `c` across a line at `at` that runs along `u`. How far it reaches along the line from `at`.
    fn mark(&mut self, c: Conductors, at: Pt, u: Pt) {
        let k = self.unit;
        let v = Pt::new(-u.y, u.x);
        let p = |along: f64, across: f64| Pt::new(at.x + k * (along * u.x + across * v.x), at.y + k * (along * u.y + across * v.y));
        let n = i32::from(c.lines) + i32::from(c.neutral) + i32::from(c.earth);
        let along = |i: i32| f64::from(i) * STROKES + f64::from((i + 1 - i32::from(c.lines)).max(0)) * APART;
        for i in 0..n {
            let x = along(i) - along(n - 1) / 2.0;
            let (foot, head) = ((x - HALF.0, -HALF.1), (x + HALF.0, HALF.1));
            self.line(p(foot.0, foot.1), p(head.0, head.1));
            let neutral = c.neutral && i == i32::from(c.lines);
            if neutral {
                let corner = |s: u32| {
                    let t = f64::from(s) * std::f64::consts::TAU / f64::from(SIDES);
                    p(head.0 + DOT * t.cos(), head.1 + DOT * t.sin())
                };
                (0..SIDES).for_each(|s| self.line(corner(s), corner(s + 1)));
                // Its diameters fill it, a line's weight each.
                (0..SIDES / 2).for_each(|s| self.line(corner(s), corner(s + SIDES / 2)));
            } else if i >= i32::from(c.lines) {
                self.line(p(head.0 - BAR, head.1), p(head.0 + BAR, head.1));
            }
        }
    }
}

/// The longest piece of `path`, the first of those as long.
fn longest(path: &[Pt]) -> Option<(Pt, Pt)> {
    let length = |(a, b): &(Pt, Pt)| (b.x - a.x).hypot(b.y - a.y);
    let pieces = path.iter().copied().zip(path.iter().copied().skip(1));
    pieces.fold(None, |best: Option<(Pt, Pt)>, s| if best.is_none_or(|b| length(&s) > length(&b) + 1e-6) { Some(s) } else { best })
}

/// Where a symbol between `lo` and `hi` has its texts: where its own place for the tag is, level texts that run away from the symbol;
/// `gap` right of its middle where it has no such place.
fn beside((lo, hi): (Pt, Pt), slot: Option<Pt>, gap: f64) -> (Pt, HAlign) {
    match slot {
        None => (Pt::new(hi.x + gap, (lo.y + hi.y) / 2.0), HAlign::Left),
        Some(at) if at.x >= hi.x => (at, HAlign::Left),
        Some(at) if at.x <= lo.x => (at, HAlign::Right),
        Some(at) => (at, HAlign::Center),
    }
}

/// Every text and mark of the single-line drawing on `page`.
pub fn parts_on_page(doc: &Document, page: PageId, look: &dyn Look) -> Vec<Part> {
    let unit = ecad_model::document::sheet::unit_scale(doc.settings().length_unit);
    let of = |rep| Parts { doc, look, rep, unit, out: Vec::new() };
    let mut out = Vec::new();
    for s in symbols_on(doc, page) {
        let Some(def) = doc.definitions().get(&s.definition) else { continue };
        let Some(sides) = crate::symbols::graphics::placed_box(def, &s.placement) else { continue };
        let slot = def.texts.iter().find(|t| t.text == SlotText::Tag).map(|t| s.placement.apply(t.at));
        let (at, halign) = beside(sides, slot, GAP * unit);
        let mut p = of(s.rep);
        p.texts(device_words(doc, s.device), at, halign, halign == HAlign::Center);
        out.append(&mut p.out);
    }
    for b in busbars_on(doc, page) {
        let words: Vec<String> = b.busbar.name.as_ref().map(ToString::to_string).into_iter().chain(b.busbar.supply.map(|s| s.to_string())).collect();
        if words.is_empty() {
            continue;
        }
        let (left, top) = (b.from.x.min(b.to.x), if (b.from.x - b.to.x).abs() > (b.from.y - b.to.y).abs() { b.from.y } else { b.from.y.max(b.to.y) });
        let mut p = of(b.rep);
        p.texts(vec![(TextKind::Description, words.join("  "))], Pt::new(left, top + GAP * unit), HAlign::Left, true);
        out.append(&mut p.out);
    }
    for l in lines_on(doc, page) {
        let Some((a, b)) = longest(&l.path) else { continue };
        let length = (b.x - a.x).hypot(b.y - a.y);
        if length <= f64::EPSILON {
            continue;
        }
        let middle = Pt::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
        // The mark leans the same way whichever end the line was drawn from.
        let upright = (b.y - a.y).abs() > (b.x - a.x).abs();
        let turned = if upright { b.y < a.y } else { b.x < a.x };
        let way = if turned { -1.0 } else { 1.0 };
        let u = Pt::new(way * (b.x - a.x) / length, way * (b.y - a.y) / length);
        let mut p = of(l.rep);
        let mut beside = GAP;
        if let Some(c) = conductors(doc, l.line) {
            p.mark(c, middle, u);
            beside += HALF.1 + if c.neutral { DOT } else { 0.0 };
        }
        let words = line_words(doc, l.line);
        if upright {
            p.texts(words, Pt::new(middle.x + beside * unit, middle.y), HAlign::Left, false);
        } else {
            p.texts(words, Pt::new(middle.x, middle.y + beside * unit), HAlign::Center, true);
        }
        out.append(&mut p.out);
    }
    out
}
