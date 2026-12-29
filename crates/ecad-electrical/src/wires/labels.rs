//! Wire labels and continuation texts.

use super::label_grid::Bbox;
pub use super::label_places::Drawn;
use super::label_places::{Near, Placed, ROW_FROM, Size, Spot, Wanted};
use super::*;

/// One conductor label on a page.
#[derive(Debug, Clone, PartialEq)]
pub struct WireLabel {
    pub conductor: WireId,
    /// The representation of the route it labels.
    pub rep: RepresentationId,
    /// The centre of its baseline.
    pub at: Pt,
    /// Radians, within (−90°, 90°], so the text is never upside down.
    pub rotation: f64,
    /// Text height (the project's wiring setting).
    pub height: f64,
    pub text: String,
    /// Drawn in `ecad.orphan`: the net is in a number error.
    pub error: bool,
    /// Drawn in `ecad.provisional`: no number yet, provisional tags on.
    pub provisional: bool,
    /// Its text width as the project's font draws it (the look's
    /// `Look::width`), which placement keeps clear.
    pub width: f64,
    /// The conductor's own wire label style (its `text.wire_label.style`), else the
    /// project's.
    pub own: Option<ecad_model::look::OwnStyle>,
    /// How it is drawn: one run (`at` is its baseline centre), or inline (`at` is the centre of the number's box, on
    /// the wire).
    pub shape: LabelShape,
    /// Which of its line's labels it is.
    pub which: Which,
    /// Whether it is a copy of a number shown elsewhere on the page: a line's second place and on, or the place a person
    /// gave a line whose net shows its number on another.
    pub copy: bool,
}

/// Which label of a line one is, where a line may show several.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Which {
    /// The line's one label.
    #[default]
    Only,
    /// The core line on this leg (0 is the first) of a cable drawn as text.
    Leg(usize),
    /// The number shown at several places: the number itself is 0, its copies follow in the order they were made
    /// ([`ecad_model::Route::label_places`]).
    Place(usize),
    /// A label of a line that goes on past a joint, where several wires each have a stretch of it to themselves.
    Stretch(OnStretch),
    /// Where the wire goes, at the first (0) or the last (1) point of its line.
    End(usize),
}

/// One label of a line whose stretches belong to different wires.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OnStretch {
    /// Its place among the line's labels.
    pub n: usize,
    /// The part of the line it may stand on, in millimetres along it.
    pub from: f64,
    pub to: f64,
    /// Where a person placed it ([`ecad_model::Route::label_places`]).
    pub stored: Option<f64>,
    /// Whether its stretch shows the number before it as well.
    pub copy: bool,
}

/// The number an end's label has among its line's ([`Which::number`]), past every leg and place.
const END_NUMBERS: usize = 58;

impl Which {
    /// Its leg or place number; none for the line's one label.
    pub fn number(self) -> Option<usize> {
        match self {
            Which::Only => None,
            Which::Leg(n) | Which::Place(n) => Some(n),
            Which::Stretch(x) => Some(x.n),
            Which::End(n) => Some(END_NUMBERS + n),
        }
    }
}

/// What the labels of a wire's line read, before the label rule chooses among a net's lines.
enum Shows {
    /// A busbar's tag, once a page.
    Busbar(ecad_model::DeviceId),
    /// The core line of a cable drawn as text.
    CableText(String),
    /// The wire's own label, with the rule and form its type or the project gives.
    Number { label: ecad_model::connectivity::wiring::Label, rule: String, form: ecad_model::connectivity::wiring::LabelForm },
}

/// The cable drawn as text that wire `c` is a core of.
fn text_cable(doc: &Document, c: WireId) -> Option<ecad_model::CableId> {
    doc.cables_of(c).into_iter().find(|k| crate::defaults::wires::cable_form(doc, *k) == ecad_model::CableForm::Text)
}

/// The lines of `page` that show their wire's number, each with its wire and whether the number is above it or inline: not
/// a busbar's tag, nor the text of a cable drawn as text.
pub fn numbers_shown(doc: &Document, page: PageId, m: &dyn Look) -> Vec<(ecad_model::RouteId, WireId, ecad_model::connectivity::wiring::LabelForm)> {
    let on = chosen_on(doc, &LineWires::new(doc), page, &std::collections::BTreeSet::new(), m, &crate::styles::wire::WireDraws::new(doc));
    let one = |(i, _, form, which): &(usize, _, _, Which)| {
        let (rep, w, _) = on.routes.get(*i)?;
        let Subject::Route(r) = doc.representations().get(rep)?.subject else { return None };
        let number = matches!(which, Which::Only | Which::Place(_) | Which::Stretch(_))
            && doc.wires().get(w)?.busbar.is_none()
            && text_cable(doc, *w).is_none();
        number.then_some((r, *w, *form))
    };
    let mut out: Vec<_> = on.chosen.iter().filter_map(one).collect();
    out.dedup_by_key(|x| x.0);
    out
}

/// What wire `c`'s label reads on `page`, or why it shows none, in words.
fn shows(
    doc: &Document, lines: &LineWires<'_>, page: PageId, c: WireId, m: &dyn Look, draws: &crate::styles::wire::WireDraws,
) -> Result<Shows, &'static str> {
    if let Some(bar) = doc.wires().get(&c).and_then(|w| w.busbar) {
        return Ok(Shows::Busbar(bar));
    }
    let target = ecad_model::look::TextTarget::conductor(c, Some(page));
    let hidden = m.shown(doc, target, ecad_model::look::TextKind::WireLabel) == ecad_model::look::Shown::Off;
    const HIDDEN: &str = "The label of that wire is hidden here; show wire labels first";
    // A core of a cable drawn as text reads its core line, on every core, whatever its number and the label rule.
    if let Some(line) = text_cable(doc, c).and_then(|k| crate::cables::core_line(doc, k, c)) {
        return if hidden { Err(HIDDEN) } else { Ok(Shows::CableText(line)) };
    }
    let draw = draws.draw(doc, c);
    if draw.label_rule == "none" {
        return Err("The wire type of that wire shows no label");
    }
    let on = draws.label_shows;
    let size = draw.cross_section.filter(|_| on.size).map(|x| x.0);
    let colour = draw.colour.filter(|_| on.colour).map(|x| x.0.to_string());
    let label = ecad_model::connectivity::wiring::label_numbered(doc, c, lines.number(c), size, colour, on.potential)
        .ok_or("That wire has no number to show")?;
    if hidden {
        return Err(HIDDEN);
    }
    Ok(Shows::Number { label, rule: draw.label_rule, form: draw.label_form })
}

/// Why the label of route `r` cannot be shown at the place `s` along it, in words; none when it can.
pub fn not_shown_at(doc: &Document, r: ecad_model::RouteId, s: f64, m: &dyn Look) -> Option<&'static str> {
    let route = doc.routes().get(&r)?;
    let lines = LineWires::new(doc);
    let on = lines.stretches(r).into_iter().find(|x| s <= x.to).map(|x| x.wire);
    let Some(c) = on.or_else(|| lines.wire(r)) else { return Some("That line has no wire yet, so it has no number to show") };
    match shows(doc, &lines, route.page, c, m, &crate::styles::wire::WireDraws::new(doc)) {
        Err(why) => Some(why),
        Ok(Shows::Busbar(_)) => Some("A busbar shows its tag once a page, above its first run"),
        Ok(Shows::CableText(_)) => {
            let long = long_legs(&route.legs(), cable_text_leg_min(doc));
            let here = route.leg_of(s).is_some_and(|k| long.contains(&k));
            (!long.is_empty() && !here).then_some("That run of the line is too short for the cable's text, which is on the longer runs")
        }
        Ok(Shows::Number { .. }) => None,
    }
}

/// Whether route `r` is a core of a cable drawn as text, whose core line is on each long leg by itself.
pub(crate) fn shows_cable_text(doc: &Document, r: ecad_model::RouteId, m: &dyn Look) -> bool {
    let lines = LineWires::new(doc);
    let (Some(route), Some(c)) = (doc.routes().get(&r), lines.wire(r)) else { return false };
    matches!(shows(doc, &lines, route.page, c, m, &crate::styles::wire::WireDraws::new(doc)), Ok(Shows::CableText(_)))
}

/// The legs at least `min` long, by place.
fn long_legs(legs: &[(Pt, Pt, f64)], min: f64) -> Vec<usize> {
    legs.iter().enumerate().filter(|(_, (p, q, _))| p.dist(*q) >= min).map(|(k, _)| k).collect()
}

impl WireLabel {
    /// The line it is on.
    pub fn route<'a>(&self, doc: &'a Document) -> Option<&'a ecad_model::Route> {
        match doc.representations().get(&self.rep)?.subject {
            Subject::Route(r) => doc.routes().get(&r),
            _ => None,
        }
    }

    /// Where on its line this label goes for page point `to`: how far along the line, and how far the label moves. It
    /// stays on its own straight, its whole text short of the corners where there is room. `None` when it is not on `route`.
    pub fn slid(&self, route: &ecad_model::Route, to: Pt) -> Option<(f64, Pt)> {
        let legs = route.legs();
        // The straights a text read this way can be on; it is on the nearest.
        let on = |(a, b, _): &(Pt, Pt, f64)| (reading_angle(*a, *b) - self.rotation).abs() < 1e-6;
        let off = |(a, b, _): &(Pt, Pt, f64), p: Pt| {
            let len = a.dist(*b);
            let t = ((p.x - a.x) * (b.x - a.x) + (p.y - a.y) * (b.y - a.y)) / len;
            let s = t.clamp(0.0, len);
            (t, Pt::new(a.x + (b.x - a.x) * s / len, a.y + (b.y - a.y) * s / len).dist(p))
        };
        let near = |x: &(usize, &(Pt, Pt, f64)), y: &(usize, &(Pt, Pt, f64))| off(x.1, self.at).1.total_cmp(&off(y.1, self.at).1);
        let mine = legs.iter().enumerate().filter(|(_, l)| on(l)).min_by(near)?.0;
        // Points drawn along a straight do not end it; a cable's text is on its one leg.
        let (mut first, mut last) = (mine, mine);
        if !matches!(self.which, Which::Leg(_)) {
            while first > 0 && legs.get(first - 1).is_some_and(on) {
                first -= 1;
            }
            while legs.get(last + 1).is_some_and(on) {
                last += 1;
            }
        }
        let (a, _, start) = *legs.get(first)?;
        let (_, b, _) = *legs.get(last)?;
        let len = a.dist(b);
        let room = (self.width / 2.0).min(len / 2.0);
        let (was, _) = off(&(a, b, start), self.at);
        let (s, _) = off(&(a, b, start), to);
        let s = s.clamp(room, len - room);
        // One of several wires' labels on a line stays on its own wire's stretch.
        let s = match self.which {
            Which::Stretch(x) => {
                let (low, high) = ((x.from - start).max(0.0), (x.to - start).min(len));
                let room = room.min((high - low).max(0.0) / 2.0);
                s.clamp(low + room, (high - room).max(low + room))
            }
            _ => s,
        };
        let by = (s - was) / len;
        Some((start + s, Pt::new((b.x - a.x) * by, (b.y - a.y) * by)))
    }

    /// How many entities it is drawn as: one run, or an inline label's box, number, size and colour (the size and
    /// colour only when it has them).
    pub fn parts(&self) -> u8 {
        match &self.shape {
            LabelShape::Above => 1,
            LabelShape::Inline(_) => 4,
        }
    }
}

/// How a conductor label is drawn ([`ecad_model::connectivity::wiring::LabelForm`]).
#[derive(Debug, Clone, PartialEq)]
pub enum LabelShape {
    /// `text` in one run above (or beside) the wire.
    Above,
    /// The number on the wire, in a gap of it or a box, the size and colour beside it.
    Inline(Inline),
}

impl LabelShape {
    /// How much of the wire a label of text width `w` takes, mm.
    pub(super) fn along(&self, w: f64) -> f64 {
        match self {
            LabelShape::Above => w,
            LabelShape::Inline(i) => i.length,
        }
    }
}

/// An inline label's parts and sizes, millimetres.
#[derive(Debug, Clone, PartialEq)]
pub struct Inline {
    /// The number (with its potential when shown), on the wire.
    pub number: String,
    /// The cross-section, below the number towards its start.
    pub size: Option<String>,
    /// The colour, below the number towards its end.
    pub colour: Option<String>,
    /// Whether a box is drawn round the number (the project's `wiring.label_box`).
    pub boxed: bool,
    /// The gap in the wire, or the box, along it.
    pub length: f64,
    /// The gap, or the box, across the wire.
    pub across: f64,
    /// From the size's start to the colour's end, along the wire.
    pub beside: f64,
    /// The size and colour's text height.
    pub side_height: f64,
}

/// An inline box's length along the wire at least, millimetres: the reference pack's box.
pub const INLINE_LENGTH: f64 = 10.0;
/// Room between an inline number and its box's long sides, millimetres (the pack's box is about 2.2 mm across a
/// 1.5 mm number).
pub const INLINE_PAD: f64 = 0.35;
/// How far, in millimetres, a wire stops short of the number in its gap, at each end.
pub const INLINE_GAP: f64 = 0.75;
/// Room between the size and the colour beside an inline number, as a share of their height.
const INLINE_BESIDE_ROOM: f64 = 0.6;
/// The size and colour's text height as a share of the number's: the pack prints them at 1.72 mm beside a 2.08 mm
/// number.
pub const INLINE_SIDE_SCALE: f64 = 0.83;
/// The gap between an inline number, or its box, and the size and colour beside it, millimetres.
pub const INLINE_SIDE_GAP: f64 = 0.4;

impl Inline {
    /// The box round the number, its gap or box, and its side texts, as placement keeps clear: centre `at` on the wire, angle `theta`.
    pub(super) fn footprint(&self, at: Pt, theta: f64) -> Bbox {
        let n = Pt::new(-theta.sin(), theta.cos());
        // The side texts lie below the box (right of an upward-reading wire), as the reference pack has them.
        let below = self.across / 2.0 + INLINE_SIDE_GAP + self.side_height;
        let base = Pt::new(at.x - n.x * below, at.y - n.y * below);
        text_box(base, theta, self.length.max(self.beside), self.across + INLINE_SIDE_GAP + self.side_height)
    }
}

/// The vertices of a route path.
pub fn path_vertices(p: &Primitive) -> Option<Vec<Pt>> {
    match p {
        Primitive::Line { a, b } => Some(vec![*a, *b]),
        Primitive::Polyline { vertices, closed: false, .. } => Some(vertices.clone()),
        _ => None,
    }
}

/// The longest segment of a path (the first when equal), as its two ends.
pub(crate) fn longest_segment(v: &[Pt]) -> Option<(Pt, Pt)> {
    let mut best: Option<(Pt, Pt, f64)> = None;
    for w in v.windows(2) {
        let (a, b) = (*w.first()?, *w.get(1)?);
        let len = a.dist(b);
        if !len.is_finite() {
            continue;
        }
        if best.is_none_or(|(_, _, l)| len > l) {
            best = Some((a, b, len));
        }
    }
    best.filter(|(_, _, l)| *l > 0.0).map(|(a, b, _)| (a, b))
}

/// The reading angle of segment `a`-`b`, within (−90°, 90°] so the text is never upside down.
pub(crate) fn reading_angle(a: Pt, b: Pt) -> f64 {
    let mut theta = (b.y - a.y).atan2(b.x - a.x);
    let half = std::f64::consts::FRAC_PI_2;
    let eps = 1e-9;
    if theta > half + eps {
        theta -= std::f64::consts::PI;
    } else if theta <= -half + eps {
        theta += std::f64::consts::PI;
    }
    theta
}

/// The box round a label's text: baseline centre `at`, angle `theta`, width `w`, height `h`.
pub(super) fn text_box(at: Pt, theta: f64, w: f64, h: f64) -> Bbox {
    let (d, n) = (Pt::new(theta.cos(), theta.sin()), Pt::new(-theta.sin(), theta.cos()));
    let corners =
        [(-w / 2.0, 0.0), (w / 2.0, 0.0), (w / 2.0, h), (-w / 2.0, h)].map(|(u, v)| Pt::new(at.x + d.x * u + n.x * v, at.y + d.y * u + n.y * v));
    let (mut lo, mut hi) = (corners[0], corners[0]);
    for c in corners {
        lo = Pt::new(lo.x.min(c.x), lo.y.min(c.y));
        hi = Pt::new(hi.x.max(c.x), hi.y.max(c.y));
    }
    (lo, hi)
}

/// The box round label `l`'s text, as placement sees it (tests check that labels never touch).
pub fn label_box(l: &WireLabel) -> (Pt, Pt) {
    if let LabelShape::Inline(i) = &l.shape {
        return i.footprint(l.at, l.rotation);
    }
    let w = if l.width.is_finite() && l.width > 0.0 { l.width } else { l.text.chars().count() as f64 * l.height * 0.8 };
    text_box(l.at, l.rotation, w, l.height)
}

/// The segment at end `e` of a line (0 its first point, 1 its last), from that end inwards.
fn end_segment(v: &[Pt], e: usize) -> Option<(Pt, Pt)> {
    let mut points: Vec<Pt> = v.to_vec();
    if e == 1 {
        points.reverse();
    }
    let a = *points.first()?;
    points.into_iter().find(|p| p.dist(a) > 0.0).map(|b| (a, b))
}

/// Whether the destinations of widths `widths` and height `h` fit on line `v`, clear of the point labels at its ends (one
/// and a half heights each) and a height apart. The two of one straight line that is too short run
/// together and read as one, and its ends are beside each other on the page anyway: it shows neither.
fn room_for_both(v: &[Pt], h: f64, widths: impl ExactSizeIterator<Item = f64>) -> bool {
    let (Some((a, b)), Some((c, d))) = (end_segment(v, 0), end_segment(v, 1)) else { return true };
    let one_line = a == d && b == c;
    !one_line || widths.len() < 2 || widths.sum::<f64>() + 4.0 * h <= a.dist(b)
}

/// What each end of line `r` (of wire `c`) shows of where its wires go: `-X1:3` at the end on `-K1:A1`, both where two
/// wires share the line there. An end at a T, an open end and a busbar show none, nor does a wire whose label is hidden.
fn destinations(
    doc: &Document, page: PageId, r: ecad_model::RouteId, c: WireId, m: &dyn Look, draws: &crate::styles::wire::WireDraws,
) -> Vec<(usize, String)> {
    let Some(route) = doc.routes().get(&r) else { return Vec::new() };
    let target = ecad_model::look::TextTarget::conductor(c, Some(page));
    if m.shown(doc, target, ecad_model::look::TextKind::WireLabel) == ecad_model::look::Shown::Off || draws.draw(doc, c).label_rule == "none" {
        return Vec::new();
    }
    // The one wire a line from point to point draws; else, at each end, those that end there and have no such line.
    let own = match route.ends.map(ecad_model::RouteEnd::point) {
        [Some(a), Some(b)] => wire_between(doc, a, b),
        _ => None,
    };
    let mut out = Vec::new();
    for (e, end) in route.ends.iter().enumerate() {
        let Some(t) = end.point() else { continue };
        let straight: std::collections::BTreeSet<_> = doc
            .routes_at(t)
            .filter(|o| *o != r)
            .filter_map(|o| match doc.routes().get(&o)?.ends.map(ecad_model::RouteEnd::point) {
                [Some(a), Some(b)] => Some(if a == t { b } else { a }),
                _ => None,
            })
            .collect();
        let wires: Vec<WireId> = match own {
            Some(w) => vec![w],
            None => doc.ends_at(t).into_iter().map(|(w, _)| w).collect(),
        };
        let far = |w: &WireId| {
            let x = doc.wires().get(w).filter(|x| x.busbar.is_none())?;
            let far = if x.ends[0] == t { x.ends[1] } else { x.ends[0] };
            (far != t && (own.is_some() || !straight.contains(&far)) && doc.connection_points().contains_key(&far))
                .then(|| super::words::point_words(doc, far))
        };
        let to: std::collections::BTreeSet<String> = wires.iter().filter_map(far).collect();
        if !to.is_empty() {
            out.push((e, to.into_iter().collect::<Vec<_>>().join(", ")));
        }
    }
    out
}

/// The rule word of a label placed whatever the label rule: a busbar's tag, a text cable's core line.
const ALWAYS_RULE: &str = "always";

/// Per busbar, the index in `routes` of its first run on the page: the one starting furthest left, then highest.
fn busbar_first_runs(doc: &Document, routes: &[(RepresentationId, WireId, Vec<Pt>)]) -> std::collections::BTreeMap<ecad_model::DeviceId, usize> {
    let mut out: std::collections::BTreeMap<ecad_model::DeviceId, (usize, Pt)> = std::collections::BTreeMap::new();
    for (i, (_, c, v)) in routes.iter().enumerate() {
        let Some(bar) = doc.wires().get(c).and_then(|w| w.busbar) else { continue };
        let Some(start) = v.iter().copied().min_by(|p, q| p.x.total_cmp(&q.x).then(q.y.total_cmp(&p.y))) else { continue };
        let before = |p: Pt| start.x < p.x || (start.x == p.x && start.y > p.y);
        if out.get(&bar).is_none_or(|(_, p)| before(*p)) {
            out.insert(bar, (i, start));
        }
    }
    out.into_iter().map(|(k, (i, _))| (k, i)).collect()
}

/// Every conductor label on `page` (one per route, of the wire it stands for ([`wire_of_route`]),
/// on its longest segment, or one at each place a person gave) but
/// those of the routes whose items are `hidden` (a cable drawn as a fan: its members' routes and
/// their labels are not shown). `m` measures the labels; `lines`: the wires of the page's lines, read once for the page.
///
/// # Semantics
/// - A line that goes on past a joint, with a stretch that is one cable's core and another that is another wire's, has a
///   label for each stretch.
///
/// Labels are placed in route order, texts beside their wires before inline numbers. Where each may stand is told in
/// [`super::label_places`].
pub fn labels_measured(
    doc: &Document, lines: &LineWires<'_>, page: PageId, hidden: &std::collections::BTreeSet<ItemId>, m: &dyn Look,
    draws: &crate::styles::wire::WireDraws,
) -> Vec<WireLabel> {
    labels_clear_of(doc, lines, page, hidden, Drawn::default(), m, draws)
}

/// A page's lines and which labels they get, before any is placed.
struct OnPage {
    /// The representation, the wire and the points of each line.
    routes: Vec<(RepresentationId, WireId, Vec<Pt>)>,
    /// Where a person placed each line's label.
    anchors: Vec<Vec<f64>>,
    legs_of: Vec<Vec<(Pt, Pt, f64)>>,
    /// The leg each line stands on a PLC slot with, from the slot out; none while the project keeps no row.
    landings: Vec<Option<(Pt, Pt)>>,
    /// The lines whose number the label rule shows on another line of the net, and shows here because a person placed it.
    copies: std::collections::BTreeSet<usize>,
    /// The labels: the line each is on, what it reads and how.
    chosen: Vec<(usize, ecad_model::connectivity::wiring::Label, ecad_model::connectivity::wiring::LabelForm, Which)>,
}

/// The leg `route` stands on a point of a PLC slot with, from that point out: an upright one that leaves the slot at the
/// point's own edge.
fn landing_leg(doc: &Document, page: PageId, route: &ecad_model::Route) -> Option<(Pt, Pt)> {
    route.ends.iter().enumerate().find_map(|(e, end)| {
        let t = end.point()?;
        let slot = doc.connection_points().get(&t)?.device()?;
        crate::plc::slot_kind_of(doc, slot)?;
        let (a, b) = end_segment(&route.points, e)?;
        if (a.x - b.x).abs() > UPRIGHT {
            return None;
        }
        let (_, rep) = doc.representations_showing(t).find(|(_, r)| r.page == page)?;
        let (_, pl) = crate::devices::tags::rep_definition(doc, rep)?;
        ((a.y - pl.origin.y) * (b.y - a.y) > 0.0).then_some((a, b))
    })
}

/// How far aside the ends of an upright leg may be, mm.
const UPRIGHT: f64 = 1e-6;

/// How large a page's labels are: the project's own wire label style, read once.
struct Sizes {
    style: ecad_model::look::TextStyle,
    /// Whether an inline number has a box round it.
    boxed: bool,
}

impl Sizes {
    fn new(doc: &Document, m: &dyn Look) -> Self {
        Sizes { style: m.text_style(doc, ecad_model::look::TextKind::WireLabel), boxed: crate::defaults::wires::label_box(doc) }
    }

    /// Wire `c`'s own label style, and the height, the width and the shape of its `label`.
    fn of(
        &self, doc: &Document, m: &dyn Look, c: WireId, form: ecad_model::connectivity::wiring::LabelForm,
        label: &ecad_model::connectivity::wiring::Label,
    ) -> (Option<ecad_model::look::OwnStyle>, f64, f64, LabelShape) {
        // A busbar's tag is a device tag, in the tag style.
        let is_bar = doc.wires().get(&c).is_some_and(|x| x.busbar.is_some());
        let own = if is_bar {
            let tag = m.style_ref(doc, ecad_model::look::TextKind::Tag, ecad_model::registry::Scope::project());
            Some(m.own_style_of(doc, &tag))
        } else {
            doc.wires().get(&c).and_then(|x| {
                let at = ecad_model::registry::Scope { conductor: Some(c), ..ecad_model::registry::Scope::project() };
                m.own_style(doc, ecad_model::look::TextKind::WireLabel, at, &x.display)
            })
        };
        let h = own.as_ref().map_or(self.style.height, |o| o.style.height);
        let w = match &own {
            Some(o) => m.family_width(doc, o.family.as_deref(), o.style, &label.text),
            None => m.family_width(doc, None, self.style, &label.text),
        };
        let w = if w.is_finite() && w > 0.0 { w } else { label.text.chars().count() as f64 * h * 0.8 };
        // Inline: the wire's gap is as long as the number needs; a box, as the reference box or the number needs.
        let shape = match form {
            // With no number shown there is nothing for a box to hold: the size and colour run above the wire.
            _ if label.number.is_empty() => LabelShape::Above,
            ecad_model::connectivity::wiring::LabelForm::Above => LabelShape::Above,
            ecad_model::connectivity::wiring::LabelForm::Inline => {
                let wide = |text: &str| {
                    let w = match &own {
                        Some(o) => m.family_width(doc, o.family.as_deref(), o.style, text),
                        None => m.family_width(doc, None, self.style, text),
                    };
                    if w.is_finite() && w > 0.0 { w } else { text.chars().count() as f64 * h * 0.8 }
                };
                let number = wide(&label.number);
                let side_height = h * INLINE_SIDE_SCALE;
                let (length, across) =
                    if self.boxed { (INLINE_LENGTH.max(number + 2.0 * h), h + 2.0 * INLINE_PAD) } else { (number + 2.0 * INLINE_GAP, h) };
                let sides: Vec<f64> = [&label.size, &label.colour].into_iter().flatten().map(|t| wide(t) * INLINE_SIDE_SCALE).collect();
                let room = if sides.len() > 1 { side_height * INLINE_BESIDE_ROOM } else { 0.0 };
                LabelShape::Inline(Inline {
                    number: label.number.clone(),
                    size: label.size.clone(),
                    colour: label.colour.clone(),
                    boxed: self.boxed,
                    length,
                    across,
                    beside: length.max(sides.iter().sum::<f64>() + room),
                    side_height,
                })
            }
        };
        (own, h, w, shape)
    }
}

/// The labels the lines of `page` get, by each wire's rule ([`labels_clear_of`]).
fn chosen_on(
    doc: &Document, lines: &LineWires<'_>, page: PageId, hidden: &std::collections::BTreeSet<ItemId>, m: &dyn Look,
    draws: &crate::styles::wire::WireDraws,
) -> OnPage {
    // The wire label height, weight and width through the text styles.
    let sizes = Sizes::new(doc, m);
    let (style, h) = (sizes.style, sizes.style.height);
    // Every route on the page (through the page index): (representation, wire, points).
    let mut routes: Vec<(RepresentationId, WireId, Vec<Pt>)> = Vec::new();
    // Where a person placed each route's label: the segment and the point on it, while that point is still on the route.
    let mut anchors: Vec<Vec<f64>> = Vec::new();
    let mut legs_of: Vec<Vec<(Pt, Pt, f64)>> = Vec::new();
    // The stretch each is of a line that several wires have a stretch of; none for a whole line.
    let mut stretches: Vec<Option<Stretch>> = Vec::new();
    let mut drawn: Vec<ecad_model::RouteId> = Vec::new();
    let mut landings: Vec<Option<(Pt, Pt)>> = Vec::new();
    for r in doc.routes_on(page) {
        let (Some(route), Some((rid, item, _))) = (doc.routes().get(&r), route_item(doc, r)) else { continue };
        if hidden.contains(&item) {
            continue;
        }
        // A line that goes on past a joint has a label for the wire of each stretch.
        let own = lines.stretches(r);
        if own.iter().any(|x| own.first().is_some_and(|y| y.wire != x.wire)) {
            for x in own {
                let legs = clipped(&route.legs(), x.from, x.to);
                routes.push((rid, x.wire, legs.first().map(|l| l.0).into_iter().chain(legs.iter().map(|l| l.1)).collect()));
                anchors.push(route.label_places().into_iter().filter(|s| x.from <= *s && (*s < x.to || x.to >= length(route))).collect());
                legs_of.push(legs);
                stretches.push(Some(x));
                landings.push(None);
                drawn.push(r);
            }
            continue;
        }
        if let Some(c) = lines.wire(r) {
            stretches.push(None);
            routes.push((rid, c, route.points.clone()));
            anchors.push(route.label_places());
            legs_of.push(route.legs());
            landings.push(if draws.label_shows.row { landing_leg(doc, page, route) } else { None });
            drawn.push(r);
        }
    }
    // Which routes get a label (the project's rule; a wire whose label the text style's
    // getter hides is left out, so its net's next route takes the label).
    let conn = doc.connectivity();
    let mut routes_in: Vec<LabelCandidate> = Vec::new();
    let mut texts: Vec<(usize, ecad_model::connectivity::wiring::Label, Which)> = Vec::new();
    // Each wire's type gives its label's cross-section and
    // colour and its label rule.
    let mut rules: Vec<String> = Vec::new();
    let mut forms: Vec<ecad_model::connectivity::wiring::LabelForm> = Vec::new();
    // A busbar shows its tag once a page, above the start of its first run (left, then top), whatever the label rule.
    let busbar_tags = busbar_first_runs(doc, &routes);
    let mut always_chosen: Vec<usize> = Vec::new();
    let mut copies: std::collections::BTreeSet<usize> = std::collections::BTreeSet::new();
    let plain = |text: &str| ecad_model::connectivity::wiring::Label {
        text: text.to_string(),
        number: text.to_string(),
        size: None,
        colour: None,
        error: false,
        provisional: false,
    };
    for (i, (rid, c, v)) in routes.iter().enumerate() {
        let Some((a, b)) = longest_segment(v) else { continue };
        match shows(doc, lines, page, *c, m, draws) {
            Err(_) => {}
            Ok(Shows::Busbar(bar)) => {
                if busbar_tags.get(&bar) == Some(&i) {
                    let tag = crate::devices::tags::tag_words(doc, bar);
                    always_chosen.push(routes_in.len());
                    routes_in.push(LabelCandidate { rep: *rid, conductor: *c, net: None, text: tag.clone(), longest: a.dist(b), in_row: false });
                    texts.push((i, plain(&tag), Which::Only));
                    rules.push(ALWAYS_RULE.to_string());
                    forms.push(ecad_model::connectivity::wiring::LabelForm::Above);
                }
            }
            Ok(Shows::CableText(line)) => {
                // On each leg at least `wire.cable_text.leg_min` long; a wire with none that long prints it once, on its longest.
                let long = legs_of.get(i).map(|l| long_legs(l, cable_text_leg_min(doc))).unwrap_or_default();
                let per_leg: Vec<Which> = if long.is_empty() { vec![Which::Only] } else { long.into_iter().map(Which::Leg).collect() };
                for which in per_leg {
                    always_chosen.push(routes_in.len());
                    routes_in.push(LabelCandidate { rep: *rid, conductor: *c, net: None, text: line.clone(), longest: a.dist(b), in_row: false });
                    texts.push((i, plain(&line), which));
                    rules.push(ALWAYS_RULE.to_string());
                    forms.push(ecad_model::connectivity::wiring::LabelForm::Above);
                }
            }
            Ok(Shows::Number { label, rule, form }) => {
                let own = drawn.get(i).and_then(|r| doc.routes().get(r)).and_then(|r| r.label_form);
                let form = own.unwrap_or(form);
                // Where a person placed it, it is shown, whichever of the net's lines the rule chooses.
                if anchors.get(i).is_some_and(|v| !v.is_empty()) {
                    always_chosen.push(routes_in.len());
                    copies.insert(i);
                }
                let net = conn.net_of_conductor(*c);
                let in_row = landings.get(i).copied().flatten().is_some_and(|(end, inner)| {
                    let (_, _, w, shape) = sizes.of(doc, m, *c, form, &label);
                    ROW_FROM + shape.along(w) <= end.dist(inner)
                });
                routes_in.push(LabelCandidate { rep: *rid, conductor: *c, net, text: label.text.clone(), longest: a.dist(b), in_row });
                texts.push((i, label, Which::Only));
                rules.push(rule);
                forms.push(form);
            }
        }
    }
    // One pass per rule over the candidates that follow it (the project's rule for most).
    let mut chosen_ix: Vec<usize> = Vec::new();
    let project_rule = label_rule(doc);
    chosen_ix.extend(always_chosen.iter().copied());
    for rule in rules.iter().filter(|r| r.as_str() != ALWAYS_RULE).collect::<std::collections::BTreeSet<_>>() {
        let keep: Vec<usize> = (0..routes_in.len()).filter(|k| rules.get(*k) == Some(rule)).collect();
        let subset: Vec<LabelCandidate> = keep.iter().filter_map(|k| routes_in.get(*k).cloned()).collect();
        let r = match <ecad_model::connectivity::wiring::LabelRule as ecad_model::Word>::parse(rule) {
            Some(ecad_model::connectivity::wiring::LabelRule::Each) => LabelRule::Each(label_min_length(doc)),
            Some(ecad_model::connectivity::wiring::LabelRule::Net) => LabelRule::Net,
            None => project_rule,
        };
        let by_rule: Vec<usize> = labelled(&subset, r).into_iter().filter_map(|j| keep.get(j).copied()).collect();
        // Only one a net leaves a line out for another; the lengths rule leaves it out for being short.
        let own = if matches!(r, LabelRule::Net) { &by_rule } else { &keep };
        for (i, _, _) in own.iter().filter_map(|k| texts.get(*k)) {
            copies.remove(i);
        }
        chosen_ix.extend(by_rule);
    }
    chosen_ix.sort_unstable();
    chosen_ix.dedup();
    let mut chosen: Vec<(usize, ecad_model::connectivity::wiring::Label, ecad_model::connectivity::wiring::LabelForm, Which)> = Vec::new();
    for k in chosen_ix {
        let (Some((i, label, which)), Some(form)) = (texts.get(k), forms.get(k)) else { continue };
        // A number a person placed more than once on its line is shown at each place.
        match anchors.get(*i).map_or(0, Vec::len) {
            n if n > 1 && rules.get(k).is_some_and(|r| r != ALWAYS_RULE) => {
                chosen.extend((0..n).map(|p| (*i, label.clone(), *form, Which::Place(p))));
            }
            _ => chosen.push((*i, label.clone(), *form, *which)),
        }
    }
    on_their_stretches(&mut chosen, &stretches, &anchors, &legs_of, &drawn);
    // Where each wire goes, at its ends: placed after the numbers, which they move aside for.
    if draws.label_shows.ends {
        for (i, (_, c, v)) in routes.iter().enumerate() {
            let line = drawn.get(i).copied();
            let to = line.map(|r| destinations(doc, page, r, *c, m, draws)).unwrap_or_default();
            if !room_for_both(v, h, to.iter().map(|(_, text)| m.family_width(doc, None, style, text))) {
                continue;
            }
            // Of a line's stretches, the first has its first end and the last its last.
            let whole = |at: usize| drawn.get(at) != line.as_ref();
            for (e, text) in to {
                if stretches.get(i).copied().flatten().is_some() && !if e == 0 { i == 0 || whole(i - 1) } else { whole(i + 1) } {
                    continue;
                }
                chosen.push((i, plain(&text), ecad_model::connectivity::wiring::LabelForm::Above, Which::End(e)));
            }
        }
    }
    OnPage { routes, anchors, legs_of, landings, copies, chosen }
}

/// How long line `route` is.
fn length(route: &ecad_model::Route) -> f64 {
    route.legs().last().map_or(0.0, |(a, b, start)| start + a.dist(*b))
}

/// The parts of `legs` between `from` and `to` along the line, each still with where it starts on the whole line.
fn clipped(legs: &[(Pt, Pt, f64)], from: f64, to: f64) -> Vec<(Pt, Pt, f64)> {
    let part = |(a, b, start): &(Pt, Pt, f64)| {
        let len = a.dist(*b);
        let (s, e) = ((from - start).max(0.0), (to - start).min(len));
        let at = |t: f64| Pt::new(a.x + (b.x - a.x) * t / len, a.y + (b.y - a.y) * t / len);
        (e - s > 1e-6).then(|| (if s > 0.0 { at(s) } else { *a }, if e < len { at(e) } else { *b }, start + s))
    };
    legs.iter().filter_map(part).collect()
}

/// Names each of the `chosen` labels on a stretch by its number on the whole line, with the part of it it may stand on.
fn on_their_stretches(
    chosen: &mut [(usize, ecad_model::connectivity::wiring::Label, ecad_model::connectivity::wiring::LabelForm, Which)],
    stretches: &[Option<Stretch>], anchors: &[Vec<f64>], legs_of: &[Vec<(Pt, Pt, f64)>], drawn: &[ecad_model::RouteId],
) {
    let mut numbers: BTreeMap<ecad_model::RouteId, usize> = BTreeMap::new();
    for (i, _, _, which) in chosen {
        let (Some(on), Some(r)) = (stretches.get(*i).copied().flatten(), drawn.get(*i)) else { continue };
        let places = anchors.get(*i).map(Vec::as_slice).unwrap_or_default();
        let leg = if let Which::Leg(k) = which { legs_of.get(*i).and_then(|l| l.get(*k)) } else { None };
        let (from, to) = leg.map_or((on.from, on.to), |(a, b, start)| (*start, start + a.dist(*b)));
        let (stored, copy) = match which {
            Which::Place(p) => (places.get(*p).copied(), *p > 0),
            _ => (places.iter().copied().find(|s| from <= *s && *s <= to), false),
        };
        let n = numbers.entry(*r).or_default();
        *which = Which::Stretch(OnStretch { n: *n, from, to, stored, copy });
        *n += 1;
    }
}

/// The labels line `r` shows, each as the label of one stretch of it; none for a line that is one wire's.
pub(crate) fn on_stretches(doc: &Document, r: ecad_model::RouteId, m: &dyn Look) -> Vec<OnStretch> {
    let lines = LineWires::new(doc);
    let Some(route) = doc.routes().get(&r).filter(|_| lines.stretches(r).len() > 1) else { return Vec::new() };
    let on = chosen_on(doc, &lines, route.page, &std::collections::BTreeSet::new(), m, &crate::styles::wire::WireDraws::new(doc));
    let of = |i: &usize| on.routes.get(*i).and_then(|(rep, _, _)| doc.representations().get(rep)).is_some_and(|x| x.subject == Subject::Route(r));
    on.chosen.iter().filter(|(i, ..)| of(i)).filter_map(|(_, _, _, w)| if let Which::Stretch(x) = w { Some(*x) } else { None }).collect()
}

/// [`labels_measured`] by a caller that has some of the page's other texts, `drawn`, which the labels keep clear of: they are not
/// worked out a second time.
pub fn labels_clear_of(
    doc: &Document, lines: &LineWires<'_>, page: PageId, hidden: &std::collections::BTreeSet<ItemId>, drawn: Drawn<'_>, m: &dyn Look,
    draws: &crate::styles::wire::WireDraws,
) -> Vec<WireLabel> {
    let sizes = Sizes::new(doc, m);
    let OnPage { routes, anchors, legs_of, landings, copies, chosen } = chosen_on(doc, lines, page, hidden, m, draws);
    if chosen.is_empty() {
        return Vec::new();
    }
    let near = Near::new(doc, lines, page, &routes, drawn, m);
    let mut placed = Placed::default();
    let mut out: Vec<(usize, WireLabel)> = Vec::new();
    // An inline number takes more room than a line of text and has fewer places, so it goes where the texts leave it one; where a
    // wire goes is written last.
    let mut chosen: Vec<_> = chosen.into_iter().enumerate().collect();
    chosen.sort_by_key(|(_, (_, _, form, which))| match which {
        Which::End(_) => 2,
        _ if *form == ecad_model::connectivity::wiring::LabelForm::Inline => 1,
        _ => 0,
    });
    for (order, (i, label, form, which)) in chosen {
        let (Some((rid, c, v)), Some(legs)) = (routes.get(i), legs_of.get(i)) else { continue };
        let is_bar = doc.wires().get(c).is_some_and(|x| x.busbar.is_some());
        let (own, h, w, shape) = sizes.of(doc, m, *c, form, &label);
        let size = Size { w, h, shape };
        let line = match which {
            Which::End(e) => end_segment(v, e),
            Which::Leg(k) => legs.get(k).map(|(p, q, _)| (*p, *q)).or_else(|| longest_segment(v)),
            Which::Only | Which::Place(_) => longest_segment(v),
            Which::Stretch(x) => {
                let on: Vec<Pt> = clipped(legs, x.from, x.to).iter().flat_map(|(p, q, _)| [*p, *q]).collect();
                longest_segment(&on)
            }
        };
        let Some(line) = line.filter(|(a, b)| reading_angle(*a, *b).is_finite()) else { continue };
        // A place the person gave (the label moved along its wire) is used as it is, read along the segment it lies on.
        // A text cable on a leg takes the place stored for that leg; a line's one label, the first stored.
        let stored = anchors.get(i).and_then(|v| match which {
            Which::Leg(k) => v.iter().copied().find(|s| leg_at(legs, *s) == Some(k)),
            Which::Place(n) => v.get(n).copied(),
            Which::Only => v.first().copied(),
            Which::Stretch(x) => x.stored,
            Which::End(_) => None,
        });
        let given = stored.and_then(|s| point_on(legs, s)).filter(|(sa, sb, p)| p.is_finite() && sa.dist(*sb) > 0.0);
        // In the row of its slot, while the label and the leg have room for it: tried before the other places.
        let row = landings.get(i).copied().flatten().filter(|_| which == Which::Only && given.is_none() && !is_bar);
        let row = row.filter(|on| size.fits_row(*on));
        let in_row = row.map(|on| size.in_row(on)).unwrap_or_default();
        let on = row.unwrap_or(line);
        let (first, straights) = match (given, which) {
            (Some((a, b, p)), _) => (vec![size.given((a, b), p)], Vec::new()),
            (None, Which::End(_)) => (size.at_end(on), Vec::new()),
            (None, _) if is_bar => (size.busbar(on), vec![on]),
            (None, Which::Leg(_)) => (size.usual(on), vec![on]),
            (None, Which::Only | Which::Place(_) | Which::Stretch(_)) => {
                let mut others: Vec<(Pt, Pt)> = if let Which::Stretch(x) = which { clipped(legs, x.from, x.to) } else { legs.clone() }
                    .iter()
                    .map(|(a, b, _)| (*a, *b))
                    .filter(|s| *s != on && s.0.dist(s.1) > 0.0)
                    .collect();
                others.sort_by(|x, y| y.0.dist(y.1).total_cmp(&x.0.dist(x.1)));
                (in_row.iter().copied().chain(size.usual(on)).collect(), std::iter::once(on).chain(others).collect())
            }
        };
        let first = first.into_iter().filter(|s| s.at.is_finite()).collect();
        let wanted = Wanted { rep: *rid, size, first, straights, off_symbols: !matches!(which, Which::End(_)) };
        let may_move =
            |s: &Spot| given.is_none() && !is_bar && matches!(which, Which::Only | Which::Stretch(_)) && !in_row.iter().any(|r| r.at == s.at);
        let Some((spot, moved)) = placed.place(&wanted, may_move, &near) else { continue };
        for (k, at) in moved {
            if let Some((_, l)) = out.get_mut(k) {
                l.at = at;
            }
        }
        // An inline number with no room on its wire is written beside it.
        let shape = if spot.is_on_wire() { wanted.size.shape } else { LabelShape::Above };
        out.push((
            order,
            WireLabel {
                conductor: *c,
                rep: *rid,
                at: spot.at,
                rotation: spot.rotation(),
                height: h,
                text: label.text,
                error: label.error,
                provisional: label.provisional,
                width: shape.along(w),
                own,
                shape,
                which,
                copy: match which {
                    Which::Place(n) => n > 0 || copies.contains(&i),
                    Which::Only => copies.contains(&i),
                    Which::Stretch(x) => x.copy || copies.contains(&i),
                    Which::Leg(_) | Which::End(_) => false,
                },
            },
        ));
    }
    out.sort_by_key(|(order, _)| *order);
    out.into_iter().map(|(_, l)| l).collect()
}

/// The wires on a PLC slot of `page` whose number has no room in its row, the leg on the slot being too short: each with
/// its line's representation and the place it lands at. None while the project keeps no row.
pub(crate) fn no_room_in_row(doc: &Document, page: PageId, m: &dyn Look, draws: &crate::styles::wire::WireDraws) -> Vec<(WireId, Pt)> {
    let lands = |r| doc.routes().get(&r).is_some_and(|x| landing_leg(doc, page, x).is_some());
    if !draws.label_shows.row || !doc.routes_on(page).any(lands) {
        return Vec::new();
    }
    let sizes = Sizes::new(doc, m);
    let lines = LineWires::new(doc);
    let on = chosen_on(doc, &lines, page, &std::collections::BTreeSet::new(), m, draws);
    let mut out = Vec::new();
    for (i, label, form, which) in &on.chosen {
        let (Some((_, c, _)), Some((end, inner))) = (on.routes.get(*i), on.landings.get(*i).copied().flatten()) else { continue };
        let placed = on.anchors.get(*i).is_some_and(|v| !v.is_empty());
        if *which != Which::Only || placed || doc.wires().get(c).is_none_or(|w| w.busbar.is_some()) {
            continue;
        }
        let (_, _, w, shape) = sizes.of(doc, m, *c, *form, label);
        if ROW_FROM + shape.along(w) > end.dist(inner) {
            out.push((*c, end));
        }
    }
    out
}

/// The leg (index into `legs`) a place `s` along the route lies on.
fn leg_at(legs: &[(Pt, Pt, f64)], s: f64) -> Option<usize> {
    legs.iter().position(|(a, b, start)| s >= *start && s <= start + a.dist(*b))
}

/// The point `s` along the route, with the leg it lies on.
fn point_on(legs: &[(Pt, Pt, f64)], s: f64) -> Option<(Pt, Pt, Pt)> {
    let (a, b, start) = *legs.get(leg_at(legs, s)?)?;
    let t = (s - start) / a.dist(b);
    Some((a, b, Pt::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)))
}

/// The shortest leg of a text cable that gets its own text, millimetres (`wire.cable_text.leg_min`).
fn cable_text_leg_min(doc: &Document) -> f64 {
    let v = ecad_model::registry::resolve(doc, &crate::defaults::wires::CABLE_TEXT_LEG_MIN, ecad_model::registry::Scope::project()).length(doc);
    if v.is_finite() && v > 0.0 { v } else { 60.0 }
}

// ---------------------------------------------------------------- continuation texts

/// The text beside a continuation symbol: its name; `None` when `a` is not a
/// continuation. Its other ends' places are reference parts
/// ([`crate::continuations`]).
pub(crate) fn continuation_texts(
    doc: &Document, a: AidId, rep: RepresentationId, pl: &Placement, m: &dyn ecad_model::look::Look,
) -> Option<Vec<DerivedText>> {
    let (name, _) = crate::continuations::continuation(doc, a)?;
    let name = name.unwrap_or_default().to_string();
    let mut out = Vec::new();
    let at = pl.apply(Pt::new(2.5, -4.0));
    if !at.is_finite() {
        return Some(out);
    }
    out.push(DerivedText {
        rep,
        of: TextOf::Name,
        value: name,
        at,
        height: m.text_style(doc, crate::devices::texts::kind_of(TextOf::Name)).height,
        halign: ecad_model::TextHAlign::Left,
        valign: ecad_model::TextVAlign::Bottom,
        aci: None,
        own: None,
        kind: crate::devices::texts::kind_of(TextOf::Name),
        rotation: ecad_model::TextTurn::Upright,
    });
    Some(out)
}
