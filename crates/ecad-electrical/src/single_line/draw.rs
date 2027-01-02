//! The texts and marks of a single-line page, worked out each time it is drawn: a symbol's tag, description and ratings, the
//! supply and the ways, a line's tag and type with its conductors, a busbar's name and supply.
//!
//! # Semantics
//! - The places are fixed: where a symbol has its place for the tag; right of a line that runs upright and above one that runs level, at the middle of its
//!   longest piece, beside the mark for its conductors; under a way's arrow; above the start of a busbar. They never move to make room.
//! - A device's ratings are its own fields, one to a line; the project says which. A blank one leaves no gap. The incoming supply is
//!   the project's, its fault level under it.
//! - Where a line joins a busbar there is a dot.
//! - The mark is one stroke across the line for each line conductor, one ending in a dot for the neutral and one ending in a bar
//!   for the protective earth. A line that nobody and no cable type says the conductors of has none.

use ecad_model::look::{Look, TextKind};
use ecad_model::objects::devices::fields::FieldValue;
use ecad_model::objects::single_line::Conductors;
use ecad_model::registry::Scope;
use ecad_model::{DeviceId, Document, PageId, Pt, RepresentationId, SingleLine, SingleLineEnd, SlotText};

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
/// The dot where a line joins a busbar, mm.
const JOINT: f64 = 0.9;
/// The sides the neutral's dot and a joint are drawn with.
const SIDES: u32 = 8;
const JOINT_SIDES: u32 = 24;

/// The texts of device `c` beside its single-line symbol, each in its style.
fn device_words(doc: &Document, c: DeviceId) -> Vec<(TextKind, String)> {
    let Some(d) = doc.devices().get(&c) else { return vec![(TextKind::Tag, crate::locations::UNSAID.to_string())] };
    let tag = crate::devices::tags::tag_printed_of(doc, c).unwrap_or_else(|| crate::locations::UNSAID.to_string());
    let description = d.description.as_ref().map(ToString::to_string).unwrap_or_default();
    let ratings = crate::devices::ratings::lines(doc, d);
    under(tag, std::iter::once(description).chain(ratings))
}

/// A name with the lines under it, those with nothing in them left out.
fn under(name: String, lines: impl IntoIterator<Item = String>) -> Vec<(TextKind, String)> {
    let lines = lines.into_iter().map(|v| (TextKind::Description, v));
    std::iter::once((TextKind::Tag, name)).chain(lines).filter(|(_, v)| !v.trim().is_empty()).collect()
}

/// The texts of `s`, a symbol.
fn symbol_words(doc: &Document, s: &SingleLine) -> Vec<(TextKind, String)> {
    let name = |n: &Option<ecad_model::objects::single_line::SingleLineName>| n.as_ref().map(ToString::to_string).unwrap_or_default();
    match s {
        SingleLine::Symbol(s) => device_words(doc, s.device),
        SingleLine::Supply(s) => under(name(&s.name), super::incoming_words(doc).into_iter().chain(s.fault_level.map(|l| l.to_string()))),
        SingleLine::Way(w) => {
            let spare = || ecad_model::registry::resolve(doc, &crate::defaults::plc::SPARE_TEXT, Scope::project()).text();
            let load = w.power.map(FieldValue::show).into_iter().chain(w.current.map(FieldValue::show));
            under(name(&w.name), w.spare.then(spare).into_iter().chain(load))
        }
        SingleLine::Line(_) | SingleLine::Busbar(_) => Vec::new(),
    }
}

/// What line `l` says: its cable's tag, and what it is. As large as a device's ratings: they are read together.
fn line_words(doc: &Document, l: &ecad_model::SingleLineLine) -> Vec<(TextKind, String)> {
    let Some(k) = l.cable else { return Vec::new() };
    if !doc.cables().contains_key(&k) {
        return vec![(TextKind::Description, crate::locations::UNSAID.to_string())];
    }
    let kind = crate::cables::kind_words(doc, k);
    std::iter::once(crate::cables::cable_title(doc, k)).chain(kind).map(|v| (TextKind::Description, v)).collect()
}

/// Where texts under each other stand from a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stand {
    Above,
    /// Their middle on it.
    Middle,
    Under,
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

    /// `words` under each other, where `stand` says from `at`.
    fn texts(&mut self, words: Vec<(TextKind, String)>, at: Pt, halign: HAlign, stand: Stand) {
        let heights: Vec<f64> = words.iter().map(|(k, _)| self.height(*k)).collect();
        let tall = heights.iter().map(|h| h * PITCH).sum::<f64>() - heights.last().map_or(0.0, |h| h * (PITCH - 1.0));
        let mut y = match stand {
            Stand::Above => at.y + tall,
            Stand::Middle => at.y + tall / 2.0,
            Stand::Under => at.y,
        };
        for ((kind, value), height) in words.into_iter().zip(heights) {
            y -= height;
            self.push(Shape::Text { kind, at: Pt::new(at.x, y), value, height, halign, valign: VAlign::Baseline, rotation: 0.0 });
            y -= height * (PITCH - 1.0);
        }
    }

    /// A filled dot at `at`, `radius` mm.
    fn dot(&mut self, at: Pt, radius: f64, sides: u32) {
        let r = radius * self.unit;
        let corner = |s: u32| {
            let t = f64::from(s) * std::f64::consts::TAU / f64::from(sides);
            Pt::new(at.x + r * t.cos(), at.y + r * t.sin())
        };
        (0..sides).for_each(|s| self.line(corner(s), corner(s + 1)));
        // Its diameters fill it, a line's weight each.
        (0..sides / 2).for_each(|s| self.line(corner(s), corner(s + sides / 2)));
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
                self.dot(p(head.0, head.1), DOT, SIDES);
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
        let Some(is) = super::of_aid(doc, s.aid) else { continue };
        let mut p = of(s.rep);
        if matches!(is, SingleLine::Way(_)) {
            let (lo, hi) = sides;
            p.texts(symbol_words(doc, is), Pt::new((lo.x + hi.x) / 2.0, lo.y - GAP * unit), HAlign::Center, Stand::Under);
        } else {
            p.texts(symbol_words(doc, is), at, halign, if halign == HAlign::Center { Stand::Above } else { Stand::Middle });
        }
        out.append(&mut p.out);
    }
    for b in busbars_on(doc, page) {
        let bar = b.busbar;
        let system: Vec<String> = bar.supply.map(|s| s.to_string()).into_iter().chain(bar.rated_current.map(FieldValue::show)).collect();
        let words = bar.name.as_ref().map(ToString::to_string).into_iter().chain((!system.is_empty()).then(|| system.join(", ")));
        // Both as large as a tag: they are what the whole page hangs on.
        let words: Vec<(TextKind, String)> = words.map(|v| (TextKind::Tag, v)).collect();
        let (left, top) = (b.from.x.min(b.to.x), if (b.from.x - b.to.x).abs() > (b.from.y - b.to.y).abs() { b.from.y } else { b.from.y.max(b.to.y) });
        let mut p = of(b.rep);
        p.texts(words, Pt::new(left, top + GAP * unit), HAlign::Left, Stand::Above);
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
        for (end, at) in l.line.ends.iter().zip([l.path.first(), l.path.last()]) {
            if let (SingleLineEnd::Busbar { .. }, Some(at)) = (end, at) {
                p.dot(*at, JOINT, JOINT_SIDES);
            }
        }
        let mut beside = GAP;
        if let Some(c) = conductors(doc, l.line) {
            p.mark(c, middle, u);
            beside += HALF.1 + if c.neutral { DOT } else { 0.0 };
        }
        let words = line_words(doc, l.line);
        if upright {
            p.texts(words, Pt::new(middle.x + beside * unit, middle.y), HAlign::Left, Stand::Middle);
        } else {
            p.texts(words, Pt::new(middle.x, middle.y + beside * unit), HAlign::Center, Stand::Above);
        }
        out.append(&mut p.out);
    }
    out
}
