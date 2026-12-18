//! Wire labels and continuation texts.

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
    /// The leg of its line it sits on, when the line carries one text on each long leg (a text cable); `None` for the one label.
    pub leg: Option<usize>,
}

impl WireLabel {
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
    /// The number in a box across the wire, the size and colour beside the box.
    Inline(Inline),
}

/// An inline label's parts and sizes, millimetres.
#[derive(Debug, Clone, PartialEq)]
pub struct Inline {
    /// The number (with its potential when shown), in the box.
    pub number: String,
    /// The cross-section, below the box towards its start.
    pub size: Option<String>,
    /// The colour, below the box towards its end.
    pub colour: Option<String>,
    /// The box along the wire.
    pub length: f64,
    /// The box across the wire.
    pub across: f64,
    /// The size and colour's text height.
    pub side_height: f64,
}

/// An inline box's length along the wire at least, millimetres: the reference pack's box.
pub const INLINE_LENGTH: f64 = 10.0;
/// Room between an inline number and its box's long sides, millimetres (the pack's box is about 2.2 mm across a
/// 1.5 mm number).
pub const INLINE_PAD: f64 = 0.35;
/// The size and colour's text height as a share of the number's: the pack prints them at 1.72 mm beside a 2.08 mm
/// number.
pub const INLINE_SIDE_SCALE: f64 = 0.83;
/// The gap between an inline box and the size and colour beside it, millimetres.
pub const INLINE_SIDE_GAP: f64 = 0.4;

impl Inline {
    /// The box round the box and its side texts, as placement keeps clear: centre `at` on the wire, angle `theta`.
    fn footprint(&self, at: Pt, theta: f64) -> Bbox {
        let n = Pt::new(-theta.sin(), theta.cos());
        // The side texts lie below the box (right of an upward-reading wire), as the reference pack has them.
        let below = self.across / 2.0 + INLINE_SIDE_GAP + self.side_height;
        let base = Pt::new(at.x - n.x * below, at.y - n.y * below);
        text_box(base, theta, self.length, self.across + INLINE_SIDE_GAP + self.side_height)
    }
}

/// The area two boxes share.
fn overlap_area(a: &Bbox, b: &Bbox) -> f64 {
    let w = a.1.x.min(b.1.x) - a.0.x.max(b.0.x);
    let h = a.1.y.min(b.1.y) - a.0.y.max(b.0.y);
    if w > 0.0 && h > 0.0 { w * h } else { 0.0 }
}

/// How far, in millimetres, a wire label keeps from a symbol's tag or label (a measured text box is a little
/// narrower than its printed letters).
const TEXT_ROOM: f64 = 0.5;

/// How far, in millimetres, a wire label keeps from a cable slash: room for the core numbers drawn beside it.
const SLASH_ROOM: f64 = 2.5;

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

use crate::wires::label_grid::{Bbox, Grid, grown};

/// The box round a label's text: baseline centre `at`, angle `theta`, width `w`, height `h`.
fn text_box(at: Pt, theta: f64, w: f64, h: f64) -> Bbox {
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

/// The places tried for an inline label on segment `a`-`b`: on the wire at its middle, then moved along it.
fn inline_candidates(a: Pt, b: Pt) -> Vec<Pt> {
    let theta = reading_angle(a, b);
    let d = Pt::new(theta.cos(), theta.sin());
    let mid = Pt::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    let len = a.dist(b);
    [0.0, 0.25 * len, -0.25 * len, 0.4 * len, -0.4 * len].into_iter().map(|s| Pt::new(mid.x + d.x * s, mid.y + d.y * s)).collect()
}

fn boxes_meet(a: &Bbox, b: &Bbox, clearance: f64) -> bool {
    a.0.x < b.1.x + clearance && b.0.x < a.1.x + clearance && a.0.y < b.1.y + clearance && b.0.y < a.1.y + clearance
}

/// Whether segment `p`-`q` comes within `clearance` of box `b` (its own box test, then the
/// segment sampled: labels are short, so a few samples are enough).
fn segment_meets(b: &Bbox, p: Pt, q: Pt, clearance: f64) -> bool {
    let grown = (Pt::new(b.0.x - clearance, b.0.y - clearance), Pt::new(b.1.x + clearance, b.1.y + clearance));
    let seg = (Pt::new(p.x.min(q.x), p.y.min(q.y)), Pt::new(p.x.max(q.x), p.y.max(q.y)));
    if !boxes_meet(&grown, &seg, 0.0) {
        return false;
    }
    let len = p.dist(q);
    let steps = ((len / 0.5).ceil() as usize).clamp(1, 2_000);
    (0..=steps).any(|i| {
        let t = i as f64 / steps as f64;
        let x = Pt::new(p.x + (q.x - p.x) * t, p.y + (q.y - p.y) * t);
        x.x >= grown.0.x && x.x <= grown.1.x && x.y >= grown.0.y && x.y <= grown.1.y
    })
}

/// The places tried for a label of width `w` on segment `a`-`b`, nearest first (labels must
/// not touch): above the line at its middle, then below it, then moved
/// along the segment, then just past either end of it (a label longer than a short segment), then
/// one text height further from the line.
fn candidates(a: Pt, b: Pt, w: f64, h: f64) -> Vec<Pt> {
    let theta = reading_angle(a, b);
    let (d, n) = (Pt::new(theta.cos(), theta.sin()), Pt::new(-theta.sin(), theta.cos()));
    let mid = Pt::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    let len = a.dist(b);
    let g = gap(h);
    let past = len / 2.0 + w / 2.0 + LABEL_CLEARANCE;
    let shifts = [0.0, 0.25 * len, -0.25 * len, 0.4 * len, -0.4 * len, past, -past];
    let mut out = Vec::new();
    for ring in [0.0, h + LABEL_CLEARANCE] {
        for shift in shifts {
            for above in [true, false] {
                // Below the line the baseline is a text height and a clearance under it.
                let off = if above { g + ring } else { -(g + h + ring) };
                out.push(Pt::new(mid.x + d.x * shift + n.x * off, mid.y + d.y * shift + n.y * off));
            }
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

/// How far, in millimetres, a busbar's tag keeps from its run and from the line at its start (a feed wire).
const BUSBAR_TAG_ROOM: f64 = 1.0;

/// The places tried for a busbar's tag of width `w` on segment `a`-`b`: above the start of the segment first,
/// then a wire label's places.
fn busbar_candidates(a: Pt, b: Pt, w: f64, h: f64) -> Vec<Pt> {
    let theta = reading_angle(a, b);
    let (d, n) = (Pt::new(theta.cos(), theta.sin()), Pt::new(-theta.sin(), theta.cos()));
    let start = if (b.x - a.x) * d.x + (b.y - a.y) * d.y >= 0.0 { a } else { b };
    let along = w / 2.0 + BUSBAR_TAG_ROOM;
    let off = gap(h) + BUSBAR_TAG_ROOM;
    let mut out = vec![Pt::new(start.x + d.x * along + n.x * off, start.y + d.y * along + n.y * off)];
    out.extend(candidates(a, b, w, h));
    out
}

/// Every conductor label on `page` (one per route, of the wire it stands for ([`wire_of_route`]),
/// on its longest segment) but
/// those of the routes whose items are `hidden` (a cable drawn as a fan: its members' routes and
/// their labels are not shown). `m` measures the labels.
///
/// # Semantics
/// Labels are placed in route order. Each takes the first place (`candidates`) where its box
/// keeps [`LABEL_CLEARANCE`] from the labels already placed and from every other wire on the
/// page; failing that, the first place clear of labels; failing that, the first place.
pub fn labels_measured(
    doc: &Document, page: PageId, hidden: &std::collections::BTreeSet<ItemId>, m: &dyn Look, draws: &crate::styles::wire::WireDraws,
) -> Vec<WireLabel> {
    // The wire label height, weight and width through the text styles.
    let style = m.text_style(doc, ecad_model::look::TextKind::WireLabel);
    let h = style.height;
    // Every route on the page (through the page index): (representation, wire, points).
    let mut routes: Vec<(RepresentationId, WireId, Vec<Pt>)> = Vec::new();
    // Where a person placed each route's label: the segment and the point on it, while that point is still on the route.
    let mut anchors: Vec<Vec<f64>> = Vec::new();
    let mut legs_of: Vec<Vec<(Pt, Pt, f64)>> = Vec::new();
    for r in doc.routes_on(page) {
        let (Some(route), Some((rid, item, _))) = (doc.routes().get(&r), route_item(doc, r)) else { continue };
        if hidden.contains(&item) {
            continue;
        }
        if let Some(c) = wire_of_route(doc, r) {
            routes.push((rid, c, route.points.clone()));
            anchors.push(route.label_at.clone());
            legs_of.push(route.legs());
        }
    }
    // Which routes get a label (the project's rule; a wire whose label the text style's
    // getter hides is left out, so its net's next route takes the label).
    let conn = doc.connectivity();
    let mut routes_in: Vec<LabelCandidate> = Vec::new();
    let mut texts: Vec<(usize, ecad_model::connectivity::wiring::Label, Option<usize>)> = Vec::new();
    // Each wire's category gives its label's cross-section and
    // colour and its label rule.
    let mut rules: Vec<String> = Vec::new();
    let mut forms: Vec<ecad_model::connectivity::wiring::LabelForm> = Vec::new();
    // A busbar shows its tag once a page, above the start of its first run (left, then top), whatever the label rule.
    let busbar_tags = busbar_first_runs(doc, &routes);
    let mut always_chosen: Vec<usize> = Vec::new();
    for (i, (rid, c, v)) in routes.iter().enumerate() {
        let Some((a, b)) = longest_segment(v) else { continue };
        if let Some(c_bar) = doc.wires().get(c).and_then(|w| w.busbar) {
            if busbar_tags.get(&c_bar) == Some(&i) {
                let tag = crate::devices::tags::tag_words(doc, c_bar);
                always_chosen.push(routes_in.len());
                routes_in.push(LabelCandidate { rep: *rid, conductor: *c, net: None, text: tag.clone(), longest: a.dist(b) });
                let label = ecad_model::connectivity::wiring::Label {
                    text: tag.clone(),
                    number: tag,
                    size: None,
                    colour: None,
                    error: false,
                    provisional: false,
                };
                texts.push((i, label, None));
                rules.push(ALWAYS_RULE.to_string());
                forms.push(ecad_model::connectivity::wiring::LabelForm::Above);
            }
            continue;
        }
        // A core of a cable drawn as text reads its core line, on every core, whatever its number and the label rule.
        if let Some(line) = doc
            .cables_of(*c)
            .into_iter()
            .find(|k| crate::defaults::wires::cable_form(doc, *k) == ecad_model::CableForm::Text)
            .and_then(|k| crate::cables::core_line(doc, k, *c))
        {
            let target = ecad_model::look::TextTarget::conductor(*c, Some(page));
            if m.shown(doc, target, ecad_model::look::TextKind::WireLabel) == ecad_model::look::Shown::Off {
                continue;
            }
            // On each leg at least `wire.cable_text.leg_min` long; a wire with none that long prints it once, on its longest.
            let min = cable_text_leg_min(doc);
            let long: Vec<usize> =
                legs_of.get(i).map(|l| l.iter().enumerate().filter(|(_, (p, q, _))| p.dist(*q) >= min).map(|(k, _)| k).collect()).unwrap_or_default();
            let per_leg: Vec<Option<usize>> = if long.is_empty() { vec![None] } else { long.into_iter().map(Some).collect() };
            for leg in per_leg {
                always_chosen.push(routes_in.len());
                routes_in.push(LabelCandidate { rep: *rid, conductor: *c, net: None, text: line.clone(), longest: a.dist(b) });
                let label = ecad_model::connectivity::wiring::Label {
                    text: line.clone(),
                    number: line.clone(),
                    size: None,
                    colour: None,
                    error: false,
                    provisional: false,
                };
                texts.push((i, label, leg));
                rules.push(ALWAYS_RULE.to_string());
                forms.push(ecad_model::connectivity::wiring::LabelForm::Above);
            }
            continue;
        }
        let draw = draws.draw(doc, *c);
        if draw.label_rule == "none" {
            continue;
        }
        let Some(label) =
            ecad_model::connectivity::wiring::label_with(doc, *c, draw.cross_section.map(|x| x.0), draw.colour.map(|x| x.0.to_string()))
        else {
            continue;
        };
        let target = ecad_model::look::TextTarget::conductor(*c, Some(page));
        if m.shown(doc, target, ecad_model::look::TextKind::WireLabel) == ecad_model::look::Shown::Off {
            continue;
        }
        routes_in.push(LabelCandidate { rep: *rid, conductor: *c, net: conn.net_of_conductor(*c), text: label.text.clone(), longest: a.dist(b) });
        texts.push((i, label, None));
        rules.push(draw.label_rule);
        forms.push(draw.label_form);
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
        chosen_ix.extend(labelled(&subset, r).into_iter().filter_map(|j| keep.get(j).copied()));
    }
    chosen_ix.sort_unstable();
    let chosen: Vec<(usize, ecad_model::connectivity::wiring::Label, ecad_model::connectivity::wiring::LabelForm, Option<usize>)> =
        chosen_ix.into_iter().filter_map(|k| Some((texts.get(k)?.0, texts.get(k)?.1.clone(), *forms.get(k)?, texts.get(k)?.2))).collect();
    // The page's line segments and the labels placed so far, by cell: a place tried for a label
    // is checked against what lies near it only.
    let mut segments: Grid<(usize, Pt, Pt)> = Grid::default();
    for (k, (_, _, v)) in routes.iter().enumerate() {
        for s in v.windows(2) {
            if let (Some(p), Some(q)) = (s.first(), s.get(1)) {
                segments.insert((Pt::new(p.x.min(q.x), p.y.min(q.y)), Pt::new(p.x.max(q.x), p.y.max(q.y))), (k, *p, *q));
            }
        }
    }
    // The symbols' own shown texts (tags, point labels, references): a wire label keeps clear of them. They are placed
    // without looking at wire labels, so this never goes round in a circle.
    let mut device_texts: Grid<Bbox> = Grid::default();
    if !chosen.is_empty() {
        for t in crate::devices::texts::all_texts_measured(doc, page, None, m).into_iter().filter(|t| t.shown) {
            let d = &t.text;
            let tw = m.width(doc, d.kind, ecad_model::look::TextStyle { height: d.height, ..m.text_style(doc, d.kind) }, &d.value);
            let bx = crate::devices::text_place::turned_box(tw, d.height, d.at, d.halign, d.valign, d.rotation);
            if bx.0.is_finite() && bx.1.is_finite() {
                device_texts.insert(bx, bx);
            }
        }
    }
    // Cable slashes on the page, with their core numbers beside them: a wire label keeps clear of both.
    let slashes: Vec<(Pt, Pt)> = doc
        .representations_on(page)
        .filter(|(_, r)| matches!(r.subject, ecad_model::Subject::Cable(_)))
        .flat_map(|(_, r)| r.items.iter())
        .filter_map(|i| match doc.items().get(i).map(|x| &x.kind) {
            Some(ItemKind::Primitive(Primitive::Line { a, b })) => Some((*a, *b)),
            _ => None,
        })
        .collect();
    let mut placed: Grid<Bbox> = Grid::default();
    let mut out = Vec::new();
    for (i, label, form, leg) in chosen {
        let Some((rid, c, v)) = routes.get(i) else { continue };
        let is_bar = doc.wires().get(c).is_some_and(|x| x.busbar.is_some());
        // A conductor's own wire label style (height, weight, colour, font); a busbar's tag is a device tag, in the tag style.
        let own = if is_bar {
            let tag = m.style_ref(doc, ecad_model::look::TextKind::Tag, ecad_model::registry::Scope::project());
            Some(m.own_style_of(doc, &tag))
        } else {
            doc.wires().get(c).and_then(|x| {
                let at = ecad_model::registry::Scope { conductor: Some(*c), ..ecad_model::registry::Scope::project() };
                m.own_style(doc, ecad_model::look::TextKind::WireLabel, at, &x.display)
            })
        };
        let h = own.as_ref().map_or(h, |o| o.style.height);
        let Some((a, b)) = leg.and_then(|k| legs_of.get(i).and_then(|l| l.get(k)).map(|(p, q, _)| (*p, *q))).or_else(|| longest_segment(v)) else {
            continue;
        };
        let theta = reading_angle(a, b);
        if !theta.is_finite() {
            continue;
        }
        let w = match &own {
            Some(o) => m.family_width(doc, o.family.as_deref(), o.style, &label.text),
            None => m.family_width(doc, None, style, &label.text),
        };
        let w = if w.is_finite() && w > 0.0 { w } else { label.text.chars().count() as f64 * h * 0.8 };
        // Inline: the number's box straddles the wire, as long as the reference box or the number needs.
        let shape = match form {
            // With no number shown there is nothing for a box to hold: the size and colour run above the wire.
            _ if label.number.is_empty() => LabelShape::Above,
            ecad_model::connectivity::wiring::LabelForm::Above => LabelShape::Above,
            ecad_model::connectivity::wiring::LabelForm::Inline => {
                let wn = match &own {
                    Some(o) => m.family_width(doc, o.family.as_deref(), o.style, &label.number),
                    None => m.family_width(doc, None, style, &label.number),
                };
                let wn = if wn.is_finite() && wn > 0.0 { wn } else { label.number.chars().count() as f64 * h * 0.8 };
                LabelShape::Inline(Inline {
                    number: label.number.clone(),
                    size: label.size.clone(),
                    colour: label.colour.clone(),
                    length: INLINE_LENGTH.max(wn + 2.0 * h),
                    across: h + 2.0 * INLINE_PAD,
                    side_height: h * INLINE_SIDE_SCALE,
                })
            }
        };
        // A place the person gave (the label moved along its wire) is used as it is, read along the segment it lies on.
        // A text cable on a leg takes the place stored for that leg; a line's one label, the first stored.
        let stored = anchors.get(i).and_then(|v| match leg {
            Some(k) => v.iter().copied().find(|s| legs_of.get(i).is_some_and(|l| leg_at(l, *s) == Some(k))),
            None => v.first().copied(),
        });
        let given = stored.and_then(|s| point_on(legs_of.get(i)?, s)).filter(|(sa, sb, p)| p.is_finite() && sa.dist(*sb) > 0.0);
        let theta = given.map_or(theta, |(sa, sb, _)| reading_angle(sa, sb));
        let tried: Vec<(Pt, Bbox)> = match (given, &shape) {
            (Some((_, _, p)), LabelShape::Above) => {
                let n = Pt::new(-theta.sin(), theta.cos());
                let off = gap(h);
                let at = Pt::new(p.x + n.x * off, p.y + n.y * off);
                vec![(at, text_box(at, theta, w, h))]
            }
            (Some((_, _, p)), LabelShape::Inline(i)) => vec![(p, i.footprint(p, theta))],
            (None, LabelShape::Above) => if is_bar { busbar_candidates(a, b, w, h) } else { candidates(a, b, w, h) }
                .into_iter()
                .filter(|p| p.is_finite())
                .map(|p| (p, text_box(p, theta, w, h)))
                .collect(),
            (None, LabelShape::Inline(i)) => {
                inline_candidates(a, b).into_iter().filter(|p| p.is_finite()).map(|p| (p, i.footprint(p, theta))).collect()
            }
        };
        // Both tests need the boxes to meet within the clearance, so looking only at what is filed
        // near the box grown by it finds every label and line that could touch.
        let clear_of_labels = |bx: &Bbox| {
            placed.near(&grown(bx, LABEL_CLEARANCE)).into_iter().all(|q| !boxes_meet(bx, q, LABEL_CLEARANCE))
                && device_texts.near(&grown(bx, TEXT_ROOM)).into_iter().all(|q| !boxes_meet(bx, q, TEXT_ROOM))
        };
        let clear_of_wires = |bx: &Bbox| {
            segments
                .near(&grown(bx, LABEL_CLEARANCE / 2.0))
                .into_iter()
                .filter(|(k, _, _)| routes.get(*k).is_some_and(|(r, _, _)| r != rid))
                .all(|(_, p, q)| !segment_meets(bx, *p, *q, LABEL_CLEARANCE / 2.0))
        };
        let clear_of_slashes = |bx: &Bbox| slashes.iter().all(|(p, q)| !segment_meets(bx, *p, *q, SLASH_ROOM));
        let pick = tried
            .iter()
            .find(|(_, bx)| clear_of_labels(bx) && clear_of_wires(bx) && clear_of_slashes(bx))
            .or_else(|| tried.iter().find(|(_, bx)| clear_of_labels(bx) && clear_of_slashes(bx)))
            .or_else(|| tried.iter().find(|(_, bx)| clear_of_labels(bx)))
            // Nowhere clear: the place that covers the least of the other texts.
            .or_else(|| {
                let covered = |bx: &Bbox| -> f64 { placed.near(bx).into_iter().chain(device_texts.near(bx)).map(|q| overlap_area(bx, q)).sum() };
                tried.iter().min_by(|x, y| covered(&x.1).total_cmp(&covered(&y.1)))
            });
        let Some((at, bx)) = pick else { continue };
        placed.insert(*bx, *bx);
        out.push(WireLabel {
            conductor: *c,
            rep: *rid,
            at: *at,
            rotation: theta,
            height: h,
            text: label.text,
            error: label.error,
            provisional: label.provisional,
            width: match &shape {
                LabelShape::Above => w,
                LabelShape::Inline(i) => i.length,
            },
            own,
            shape,
            leg,
        });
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
