//! Derived texts.

use super::*;

/// What a derived text belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TextOf {
    Tag,
    ConnectionPoint(ConnectionPointId),
    /// A continuation's name.
    Name,
    /// A continuation's other places.
    Places,
    /// The place under a contact that says where its coil is.
    Reference,
    /// A device's description under its tag (hidden by default).
    Description,
    /// A device's part number under its tag (hidden by default).
    ManufacturerPartNo,
    /// Another device text a project symbol's text slot places: its
    /// index in the definition's `texts`.
    Slot(u8),
    /// A PLC slot body's caption, its node and slot number.
    Caption,
    /// A motor's or indicator's rating line beside a symbol without text slots.
    Rating,
    /// A channel cell's channel number, address and description.
    ChannelNo,
    Address,
    ChannelText,
}

/// One derived text on a page: a device's tag beside one of its symbols, or a terminal label.
#[derive(Debug, Clone, PartialEq)]
pub struct DerivedText {
    pub rep: RepresentationId,
    pub of: TextOf,
    pub value: String,
    pub at: Pt,
    pub height: f64,
    pub halign: HAlign,
    pub valign: VAlign,
    /// A colour of its own (ACI), else ByLayer.
    pub aci: Option<u8>,
    /// The object's own text style (its `text.<kind>.style`), drawn instead of the
    /// kind's project style; `None` for the kind's.
    pub own: Option<ecad_model::look::OwnStyle>,
    /// The kind of text it is, whose style draws it: a terminal block's label is terminal text, a device's point
    /// label a connection point label.
    pub kind: ecad_model::look::TextKind,
    /// How it is turned on the page: upright, or reading upwards.
    pub rotation: ecad_model::TextTurn,
}

/// The box on the page of definition `def` placed as `pl`: its lower left and its upper right corner. `None` when it has no
/// finite size.
pub fn placed_box(def: &Definition, pl: &Placement) -> Option<(Pt, Pt)> {
    let (lo, hi) = symbols::graphics::bounds(def);
    let corners = [lo, Pt::new(hi.x, lo.y), hi, Pt::new(lo.x, hi.y)].map(|q| pl.apply(q));
    let (mut a, mut b) = (corners[0], corners[0]);
    for q in corners {
        a = Pt::new(a.x.min(q.x), a.y.min(q.y));
        b = Pt::new(b.x.max(q.x), b.y.max(q.y));
    }
    (a.is_finite() && b.is_finite()).then_some((a, b))
}

/// Whether a placement's terminal axis is vertical (rotation near 0° or 180°).
pub(crate) fn vertical(pl: &Placement) -> bool {
    let q = pl.rotation.0.rem_euclid(std::f64::consts::PI);
    q < std::f64::consts::FRAC_PI_4 || q > 3.0 * std::f64::consts::FRAC_PI_4
}

/// The sizes of a symbol's tag and connection point labels in a project:
/// heights from the style table, the gap between the box and the tag as `text.tag.gap` × the
/// tag height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TagSizes {
    pub tag: f64,
    pub label: f64,
    pub gap: f64,
}

impl TagSizes {
    /// The sizes of `doc`.
    pub fn of(doc: &Document, m: &dyn Look) -> TagSizes {
        use ecad_model::look::TextKind;
        let tag = m.text_style(doc, TextKind::Tag).height;
        let factor = ecad_model::registry::resolve(doc, &crate::defaults::text::TAG_GAP, ecad_model::registry::Scope::project()).number();
        TagSizes { tag, label: m.text_style(doc, TextKind::PointLabel).height, gap: factor * tag }
    }
}

/// The kind of text a derived text is.
pub fn kind_of(of: TextOf) -> ecad_model::look::TextKind {
    use ecad_model::look::TextKind;
    match of {
        TextOf::Tag => TextKind::Tag,
        TextOf::ConnectionPoint(_) => TextKind::PointLabel,
        TextOf::Name => TextKind::ContinuationName,
        TextOf::Places | TextOf::Reference => TextKind::Reference,
        TextOf::Description => TextKind::Description,
        // The slot's caption is a name-block line; channel functions
        // and addresses have text styles of their own.
        TextOf::Caption => TextKind::ManufacturerPartNo,
        TextOf::ChannelText => TextKind::ChannelText,
        TextOf::Address => TextKind::Address,
        TextOf::ChannelNo => TextKind::ChannelNumber,
        TextOf::ManufacturerPartNo => TextKind::ManufacturerPartNo,
        TextOf::Slot(_) | TextOf::Rating => TextKind::Description,
    }
}

/// What a label keeps between itself and a line, millimetres: about a line's own width on paper.
const CLEAR: f64 = 0.25;

/// Whether the line `a`-`b` runs through the box `r` of a label, or closer to it than [`CLEAR`].
fn too_close(r: (Pt, Pt), a: Pt, b: Pt) -> bool {
    crate::devices::text_place::runs_through(crate::wires::label_grid::grown(&r, CLEAR), a, b)
}

/// The texts of one symbol representation at `pl` (also used by the placing preview): its
/// device's tag and the labels `labels` at their page positions, at `sizes`; `width` measures a label.
///
/// # Semantics
/// A label goes along its lead, toward the symbol's middle, to the right of the lead (above it on a turned symbol). A pin
/// on the edge of a closed body goes the other way, outside. Where the label would cross the symbol's own drawing it takes
/// the first clear place: along its lead toward the point and past it, then the same on the lead's other side. One with no
/// clear place stays where it was. `on_wire` says whether a box has a wire of the page through it, which a label keeps off
/// as it does the symbol's own drawing.
pub fn texts_for(
    def: &Definition, pl: &Placement, tag: Option<&str>, labels: &[(TextOf, String, Pt)], sizes: TagSizes, width: &dyn Fn(&str) -> f64,
    on_wire: &dyn Fn((Pt, Pt)) -> bool,
) -> Vec<(TextOf, String, Pt, f64, HAlign, VAlign)> {
    /// How far along its lead from its point a label sits, and how far beside the lead.
    const ALONG: f64 = 2.5;
    const BESIDE: f64 = 1.0;
    let Some((lo, hi)) = placed_box(def, pl) else { return Vec::new() };
    let centre = Pt::new((lo.x + hi.x) / 2.0, (lo.y + hi.y) / 2.0);
    let vert = vertical(pl);
    let mut out = Vec::new();
    if let Some(t) = tag {
        let (at, h, v) = if vert {
            (Pt::new(lo.x - sizes.gap, centre.y), HAlign::Right, VAlign::Middle)
        } else {
            (Pt::new(centre.x, hi.y + sizes.gap), HAlign::Center, VAlign::Bottom)
        };
        out.push((TextOf::Tag, t.to_string(), at, sizes.tag, h, v));
    }
    let drawn = if labels.is_empty() { Vec::new() } else { drawn_lines(&def.graphics, |p| pl.apply(p)) };
    for (of, label, at) in labels {
        if !at.is_finite() {
            continue;
        }
        let w = width(label);
        // The place `along` its lead toward the symbol's middle, right of the lead (above it when it runs across) or on
        // its other side.
        let place = |along: f64, other: bool| {
            if vert {
                let y = at.y + if at.y > centre.y { -along } else { along };
                if other {
                    (Pt::new(at.x - BESIDE, y), HAlign::Right, VAlign::Middle)
                } else {
                    (Pt::new(at.x + BESIDE, y), HAlign::Left, VAlign::Middle)
                }
            } else {
                let x = at.x + if at.x > centre.x { -along } else { along };
                if other {
                    (Pt::new(x, at.y - BESIDE), HAlign::Center, VAlign::Top)
                } else {
                    (Pt::new(x, at.y + BESIDE), HAlign::Center, VAlign::Bottom)
                }
            }
        };
        let clear = |(p, h, v): (Pt, HAlign, VAlign)| {
            let r = crate::devices::text_place::text_box(w, sizes.label, p, h, v);
            !drawn.iter().any(|(a, b)| too_close(r, *a, *b)) && !on_wire(r)
        };
        let inside = place(ALONG, false);
        let first = if inside_body(def, pl, inside.0) { place(-ALONG, false) } else { inside };
        let (p, h, v) = if clear(first) {
            first
        } else {
            // Half a millimetre a step, from its usual distance to as far past the point.
            let steps = || (0..=10).map(|n| ALONG - 0.5 * f64::from(n));
            let spots = steps().map(|d| place(d, false)).chain(steps().map(|d| place(d, true)));
            spots.into_iter().find(|s| !inside_body(def, pl, s.0) && clear(*s)).unwrap_or(first)
        };
        out.push((*of, label.clone(), p, sizes.label, h, v));
    }
    out
}

/// The lines `graphics` draw, each point taken `to` its place, a circle or an arc as short ones; texts and points left out.
pub(crate) fn drawn_lines<'a>(graphics: impl IntoIterator<Item = &'a ecad_model::Primitive>, to: impl Fn(Pt) -> Pt) -> Vec<(Pt, Pt)> {
    use ecad_model::Primitive as P;
    const CHORDS: u8 = 32;
    let round = |c: Pt, r: f64, from: f64, sweep: f64| -> Vec<Pt> {
        (0..=CHORDS)
            .map(|k| {
                let (s, co) = (from + sweep * f64::from(k) / f64::from(CHORDS)).sin_cos();
                Pt::new(c.x + r * co, c.y + r * s)
            })
            .collect()
    };
    let mut out = Vec::new();
    for g in graphics {
        let v = match g {
            P::Line { a, b } => vec![*a, *b],
            P::Polyline { vertices, closed, .. } => vertices.iter().chain(vertices.first().filter(|_| *closed)).copied().collect(),
            P::Circle { center, radius } => round(*center, *radius, 0.0, std::f64::consts::TAU),
            P::Arc { center, radius, start, end } => round(*center, *radius, *start, (end - start).rem_euclid(std::f64::consts::TAU)),
            P::Text { .. } | P::Point { .. } => continue,
        };
        out.extend(v.iter().zip(v.iter().skip(1)).map(|(a, b)| (to(*a), to(*b))));
    }
    out
}

/// Whether page point `p` of a symbol at `pl` lies inside one of its closed polylines (a box body).
fn inside_body(def: &Definition, pl: &Placement, p: Pt) -> bool {
    let Some(q) = crate::devices::text_place::to_local(pl, p) else { return false };
    def.graphics.iter().any(|g| match g {
        ecad_model::Primitive::Polyline { vertices, closed: true, .. } if vertices.len() >= 3 => {
            let mut inside = false;
            let mut j = vertices.len() - 1;
            for (i, a) in vertices.iter().enumerate() {
                let b = vertices[j];
                if (a.y > q.y) != (b.y > q.y) && q.x < (b.x - a.x) * (q.y - a.y) / (b.y - a.y) + a.x {
                    inside = !inside;
                }
                j = i;
            }
            inside
        }
        _ => false,
    })
}

/// Every derived text shown on `page` (what the page draws and prints): `all_texts_on_page`'s
/// shown ones.
///
/// `m` measures the texts (the C wrapper `texts_on_page` passes the canvas's fonts).
pub fn texts_on_page_measured(doc: &Document, page: PageId, m: &dyn Look) -> Vec<DerivedText> {
    all_texts_measured(doc, page, None, m).into_iter().filter(|t| t.shown).map(|t| t.text).collect()
}

/// A derived text and whether it is shown: hidden texts are still data, listed by
/// `pagetexts` and drawn dimmed by Show Hidden Text.
#[derive(Debug, Clone, PartialEq)]
pub struct PageText {
    pub text: DerivedText,
    pub shown: bool,
    /// Its place is stored on its symbol (`textplace`).
    pub moved: bool,
    /// Its tag block found no free candidate.
    pub overlaps: bool,
}

/// The run rule of a symbol, from its starter kind.
pub(crate) fn run_rule(doc: &Document, r: &Representation) -> ecad_model::look::RunRule {
    use ecad_model::look::RunRule;
    // A connector's pins show their half's tag once per run.
    if crate::symbols::reps::rep_type(doc, r) == ecad_model::PartRole::Pin {
        return RunRule::Strip;
    }
    match rep_starter(doc, r).map(|s| s.kind) {
        Some(Kind::TerminalBlock) => RunRule::Strip,
        Some(Kind::Channel(_) | Kind::SlotTerminal) => RunRule::Plc,
        _ => RunRule::None,
    }
}

/// Every derived text on `page`, shown or hidden: for each symbol representation of a component,
/// its device's tag block (the tag, then its description and part number when they have values)
/// and its terminals' labels; a continuation's name and other places. Visibility follows design
/// (symbol, device, page, project, built-in) and a tag set to once per run is shown on
/// the first symbol of its run only. Hostile values (non-finite placements) give nothing
/// for that representation. PLC addresses are read from the kept model `plc` when there is one,
/// and `m` measures the texts.
pub fn all_texts_measured(doc: &Document, page: PageId, plc: Option<&crate::plc::kept::Plc>, m: &dyn Look) -> Vec<PageText> {
    let references = crate::references::devices::table::parts_on_page_measured(doc, page, m);
    texts_beside(doc, page, plc, &references, m)
}

/// [`all_texts_measured`] by a caller that has the page's references and contact tables, `references`
/// ([`crate::references::devices::table::parts_on_page_measured`]), which the tag blocks keep clear of.
pub fn texts_beside(
    doc: &Document, page: PageId, plc: Option<&crate::plc::kept::Plc>, references: &[crate::references::devices::table::Part], m: &dyn Look,
) -> Vec<PageText> {
    #[cfg(feature = "test-counts")]
    crate::dev::count_text_pass(page);
    use crate::devices::text_place::Block;
    use ecad_model::look::TextKind;
    use ecad_model::look::{Shown, TextTarget};
    let mut by_rep: BTreeMap<RepresentationId, Vec<(TextOf, String, Pt)>> = BTreeMap::new();
    for (t, rid, at) in connection_point_positions(doc, page) {
        // A pin pair shows its pin name once, beside the socket point.
        if doc.representations().get(&rid).is_some_and(|r| crate::connectors::hides_label(doc, r, t)) {
            continue;
        }
        // A connector pin's label on the page is its pin name (`3`), beside its half's
        // tag; elsewhere it is named `-X10.S:3`.
        if crate::connectors::side_of(doc, t).is_some() {
            if let Some(label) = doc.connection_points().get(&t).and_then(|x| x.label.as_ref().map(ToString::to_string)) {
                by_rep.entry(rid).or_default().push((TextOf::ConnectionPoint(t), label, at));
            }
            continue;
        }
        // A strip level shows its shown label (`1.L`), not its position.
        if let Some(label) = crate::terminal_strips::terminal_blocks::shown_label(doc, t) {
            by_rep.entry(rid).or_default().push((TextOf::ConnectionPoint(t), label, at));
        }
    }
    // A terminal's sides share one label: its first side's.
    for labels in by_rep.values_mut() {
        let side = |of: &TextOf| match of {
            TextOf::ConnectionPoint(t) if is_edge(doc, *t) => Some(*t),
            _ => None,
        };
        let first = labels.iter().filter_map(|(of, _, _)| side(of)).min_by_key(|t| point_key(doc, *t));
        labels.retain(|(of, _, _)| side(of).is_none_or(|t| Some(t) == first));
    }
    // A strip level's clamps share one number, its last clamp's: printed once, beside the lower point.
    for labels in by_rep.values_mut() {
        let level = |of: &TextOf| match of {
            TextOf::ConnectionPoint(t) => point_key(doc, *t).and_then(|k| k.level()),
            _ => None,
        };
        let mut last: BTreeMap<u8, u8> = BTreeMap::new();
        for (l, c) in labels.iter().filter_map(|(of, _, _)| level(of)) {
            let e = last.entry(l).or_insert(c);
            *e = (*e).max(c);
        }
        labels.retain(|(of, _, _)| level(of).is_none_or(|(l, c)| last.get(&l) == Some(&c)));
    }
    let mut out = Vec::new();
    let sizes = TagSizes::of(doc, m);
    let pitch = ecad_model::registry::resolve(doc, &crate::defaults::text::LINE_PITCH, ecad_model::registry::Scope::project()).number();
    let firsts = crate::devices::text_place::run_firsts(doc, page);
    // The page's strip lines across a row: a terminal on one puts its label below right, clear of the line.
    let bars = crate::terminal_strips::jumper_bars::parts_on_page(doc, page);
    let jumper_lines: Vec<(Pt, Pt)> = bars.iter().map(|p| (p.a, p.b)).collect();
    let rows: Vec<(Pt, Pt)> = jumper_lines.iter().copied().filter(|(a, b)| (a.y - b.y).abs() < 1e-6).collect();
    // Location prefixes read this page's boxes once.
    let mut boxes = crate::locations::BoxCache::default();
    // The nodes' address blocks, worked out once per draw.
    let mut plc_blocks = std::collections::BTreeMap::new();
    let plc_shifts = crate::plc::draw::marks::shifts(doc, page);
    // Tag blocks wait for placement, after every fixed text is known.
    struct Pending {
        block: Block,
        lines: Vec<(TextOf, String, f64, bool, Option<u8>)>,
    }
    let mut pending: Vec<Pending> = Vec::new();
    let mut ground = crate::devices::text_place::Ground::of(doc, page);
    // The page's wires and jumper bars, which a label keeps off.
    let mut lines: crate::wires::label_grid::Grid<(Pt, Pt)> = Default::default();
    for (a, b) in crate::devices::text_place::wire_segments(doc, page).into_iter().chain(jumper_lines.iter().copied()) {
        lines.insert(crate::devices::text_place::around_line(a, b, 0.0), (a, b));
    }
    let on_wire = |b: (Pt, Pt)| lines.near(&crate::wires::label_grid::grown(&b, CLEAR)).into_iter().any(|(p, q)| too_close(b, *p, *q));
    // A device's own text style for a kind (its
    // `text.<kind>.style`), else `None` (the kind's project style).
    let own = |c: DeviceId, kind: TextKind| -> Option<ecad_model::look::OwnStyle> {
        let props = &doc.devices().get(&c)?.properties;
        m.own_style(doc, kind, ecad_model::registry::Scope::component(c), props)
    };
    let height_of = |c: DeviceId, kind: TextKind, project: f64| own(c, kind).map_or(project, |s| s.style.height);
    for (rid, r) in doc.representations_on(page) {
        if r.form != Form::Symbol {
            continue;
        }
        let Some((def, pl)) = rep_definition(doc, r) else { continue };
        if !pl.is_valid() {
            continue;
        }
        // A reference arrow (a drawing aid) shows its name instead, placed as a tag is.
        if let Subject::Aid(a) = r.subject {
            let target =
                TextTarget { page: Some(page), component: None, representation: Some(rid), conductor: None, cable: None, run: run_rule(doc, r) };
            let name = crate::continuations::continuation(doc, a).and_then(|(name, _)| name).filter(|n| !n.trim().is_empty());
            let (Some(name), Some((lo, hi))) = (name, placed_box(def, &pl)) else { continue };
            let kind = kind_of(TextOf::Name);
            let style = m.text_style(doc, kind);
            let shown = match m.shown(doc, target, kind) {
                Shown::On => true,
                Shown::Off => false,
                Shown::First => firsts.contains(&rid),
            };
            pending.push(Pending {
                block: Block {
                    rep: rid,
                    component: None,
                    lo,
                    hi,
                    vertical: vertical(&pl),
                    placement: pl,
                    w: m.width(doc, kind, style, name),
                    h: style.height,
                    place: None,
                    stored: false,
                    turn: ecad_model::TextTurn::Upright,
                    turn_kept: false,
                    places: references.iter().find(|p| p.rep == rid).and_then(|p| crate::wires::label_places::part_box(doc, p, m)),
                },
                lines: vec![(TextOf::Name, name.to_string(), style.height, shown, None)],
            });
            continue;
        }
        let Subject::Device(c) = r.subject else { continue };
        let labels = by_rep.remove(&rid).unwrap_or_default();
        let target =
            TextTarget { page: Some(page), component: Some(c), representation: Some(rid), conductor: None, cable: None, run: run_rule(doc, r) };
        // A symbol linked behind its device's leading symbol shows no tag: the leader's names them all.
        let follows = crate::devices::commands::symbol_links::follows(doc, c, rid);
        let shown = |kind: TextKind| match m.shown(doc, target, kind) {
            _ if follows && kind == TextKind::Tag => false,
            Shown::On => true,
            Shown::Off => false,
            Shown::First => firsts.contains(&rid),
        };
        // Connection point labels keep their fixed rule (or a stored place) and are obstacles. A terminal block's labels
        // are in the terminal text style, shown with the connection point labels.
        let labels_shown = shown(TextKind::PointLabel);
        let terminal = matches!(rep_starter(doc, r).map(|s| s.kind), Some(Kind::TerminalBlock));
        let label_kind = if terminal { TextKind::TerminalText } else { TextKind::PointLabel };
        let label_style = m.text_style(doc, label_kind);
        let symbol_box = placed_box(def, &pl);
        let point_at: BTreeMap<TextOf, Pt> = labels.iter().map(|(of, _, at)| (*of, *at)).collect();
        let label_width = |v: &str| m.width(doc, label_kind, ecad_model::look::TextStyle { height: sizes.label, ..label_style }, v);
        for (of, value, at, height, halign, valign) in texts_for(def, &pl, None, &labels, sizes, &label_width, &on_wire) {
            let (kind, height) = match of {
                TextOf::ConnectionPoint(_) => (label_kind, label_style.height),
                _ => (kind_of(of), height),
            };
            let height = height_of(c, kind, height);
            let (mut at, mut halign, mut valign, mut moved, mut on) = (at, halign, valign, false, labels_shown);
            let mut rotation = ecad_model::TextTurn::Upright;
            let described = match of {
                TextOf::ConnectionPoint(t) => crate::connectors::described_label(doc, t),
                _ => None,
            };
            let value = described.map_or(value.clone(), |text| format!("{value}  {text}"));
            let w = m.width(doc, label_kind, ecad_model::look::TextStyle { height, ..label_style }, &value);
            // A label's own place: stored on the symbol, else its starter's default anchor beside its point.
            if let TextOf::ConnectionPoint(t) = of {
                let mine = label_place(doc, r, t);
                on = on && mine.shown;
                rotation = mine.rotation;
                if let Some(place) = mine.place
                    && let Some(point) = point_at.get(&of)
                {
                    let (lo, hi) = label_anchor_box(doc, r, t, *point, symbol_box);
                    if let Some((p, h, v)) = crate::devices::text_place::placed(place, &pl, lo, hi, label_gap(doc, height)) {
                        (at, halign, valign, moved) = (p, h, v, mine.stored);
                    }
                }
                // A pin's name with its description runs along its wire, away from the symbol, clear of the next pin.
                if described.is_some()
                    && !mine.stored
                    && let Some(point) = point_at.get(&of)
                {
                    if vertical(&pl) {
                        rotation = ecad_model::TextTurn::Quarter;
                        (at.y, valign) =
                            if point.y > pl.origin.y { (at.y - height / 2.0, VAlign::Bottom) } else { (at.y + height / 2.0, VAlign::Top) };
                    } else {
                        (at.x, halign) =
                            if point.x > pl.origin.x { (at.x - height / 2.0, HAlign::Left) } else { (at.x + height / 2.0, HAlign::Right) };
                    }
                }
                // On a strip line across a row, a terminal's label not placed by hand sits below right of its circle, and
                // below (or right of) every strip line it would lie on.
                if terminal
                    && !mine.stored
                    && let Some(point) = point_at.get(&of)
                {
                    let gap = label_gap(doc, height);
                    let line_on = |at: Pt, h: HAlign, v: VAlign| {
                        let (lo, hi) = crate::devices::text_place::turned_box(w, height, at, h, v, rotation);
                        jumper_lines.iter().copied().find(|(a, b)| {
                            // A line across that ends at the terminal, short of the label, would lead into it.
                            let left = if a.x == b.x { lo.x } else { lo.x.min(point.x - 1e-6) };
                            a.x.min(b.x) < hi.x && a.x.max(b.x) > left && a.y.min(b.y) < hi.y && a.y.max(b.y) > lo.y
                        })
                    };
                    // A bar raised off its row has a dot over the terminal.
                    let dotted = |b: (Pt, Pt)| bars.iter().any(|p| p.dot.is_some() && p.strip == c && (p.a.x - (b.0.x + b.1.x) / 2.0).abs() < 1e-6);
                    if symbol_box.is_some_and(|b| on_row(&rows, b) || dotted(b)) || line_on(at, halign, valign).is_some() {
                        let (lo, hi) = label_anchor_box(doc, r, t, *point, symbol_box);
                        (at, halign, valign) = crate::devices::text_place::beside(lo, hi, ecad_model::Compass8::Se, gap);
                    }
                    // Each step clears one line for good, so there are no more steps than lines.
                    for _ in &jumper_lines {
                        let Some((a, b)) = line_on(at, halign, valign) else { break };
                        let (lo, hi) = crate::devices::text_place::turned_box(w, height, at, halign, valign, rotation);
                        if (a.y - b.y).abs() < 1e-6 { at.y -= hi.y - a.y + gap } else { at.x += a.x.max(b.x) - lo.x + gap }
                    }
                }
                // A turned label keeps its box where the upright one would be justified.
                let turned = |(at, h, v): (Pt, HAlign, VAlign)| {
                    if rotation.is_upright() { (at, h, v) } else { crate::devices::text_place::turned_at(w, height, at, h, v) }
                };
                let box_at = |(at, h, v): (Pt, HAlign, VAlign)| crate::devices::text_place::turned_box(w, height, at, h, v, rotation);
                (at, halign, valign) = turned((at, halign, valign));
                // One not placed by hand that a wire runs through goes to a corner of its point or circle, below the wire first:
                // the corner that covers the least.
                if !mine.stored
                    && on_wire(box_at((at, halign, valign)))
                    && let Some(point) = point_at.get(&of)
                {
                    use ecad_model::Compass8 as C;
                    let (lo, hi) = label_anchor_box(doc, r, t, *point, symbol_box);
                    let own = drawn_lines(&def.graphics, |p| pl.apply(p));
                    let corners = [C::Se, C::Ne, C::Sw, C::Nw].map(|c| turned(crate::devices::text_place::beside(lo, hi, c, label_gap(doc, height))));
                    let clear =
                        corners.into_iter().map(|x| (x, box_at(x))).filter(|(_, b)| !on_wire(*b) && !own.iter().any(|(p, q)| too_close(*b, *p, *q)));
                    if let Some((x, _)) = clear.min_by(|(_, a), (_, b)| ground.covered(a).total_cmp(&ground.covered(b))) {
                        (at, halign, valign) = x;
                    }
                }
            }
            if on {
                ground.add_texts(&[crate::devices::text_place::turned_box(w, height, at, halign, valign, rotation)]);
            }
            out.push(PageText {
                text: DerivedText { rep: rid, of, value, at, height, halign, valign, aci: None, own: own(c, kind), kind, rotation },
                shown: on,
                moved,
                overlaps: false,
            });
        }
        // A fuse terminal's rating, beside it: an obstacle for the page's tag blocks.
        if let Some(t) = fuse_rating_text(doc, c, rid, r, def, &pl, sizes, m, own(c, TextKind::Description)) {
            if t.shown {
                let style = ecad_model::look::TextStyle { height: t.text.height, ..m.text_style(doc, TextKind::Description) };
                let w = m.width(doc, TextKind::Description, style, &t.text.value);
                ground.add_texts(&[crate::devices::text_place::text_box(w, t.text.height, t.text.at, t.text.halign, t.text.valign)]);
            }
            out.push(t);
        }
        // A framed PLC cell or body has its tag and caption in its
        // frame's name block, not beside it.
        let framed = crate::plc::draw::framed(doc, c, rid, r);
        // A slot body's caption at its anchor, under the body.
        if !framed && let Some(text) = crate::plc::caption_text(doc, c, rid, r, &pl, m) {
            out.push(text);
        }
        // A channel cell's number (shown as its own kind, at this symbol), address and description.
        let number = shown(TextKind::ChannelNumber);
        let shift = plc_shifts.get(&rid).copied().unwrap_or_default();
        out.extend(crate::plc::channel_texts(doc, c, rid, r, &pl, plc, &mut plc_blocks, m, shift).into_iter().map(|mut t| {
            if t.text.of == TextOf::ChannelNo {
                t.shown = number;
            }
            t
        }));
        if framed {
            continue;
        }
        // A motor or indicator drawn without text slots shows its rating line beside the symbol; the tag
        // block keeps clear of it.
        if def.texts.is_empty()
            && let Some(t) = rating_text(doc, c, rid, r, def, &pl, sizes, m, own(c, TextKind::Description))
        {
            if t.shown {
                let style = ecad_model::look::TextStyle { height: t.text.height, ..m.text_style(doc, TextKind::Description) };
                let w = m.width(doc, TextKind::Description, style, &t.text.value);
                ground.add_texts(&[crate::devices::text_place::text_box(w, t.text.height, t.text.at, t.text.halign, t.text.valign)]);
            }
            out.push(t);
        }
        // A symbol with text slots places each device text at its
        // slot instead of in a tag block.
        if !def.texts.is_empty() {
            out.extend(slot_texts(doc, c, rid, r, def, &pl, sizes, &shown, &mut boxes, m, &mut ground));
        }
        if def.places_own_texts() {
            continue;
        }
        // The tag block: the tag, then the description and part number.
        let Some((lo, hi)) = placed_box(def, &pl) else { continue };
        // Its place, stored on the symbol or its starter's default, and whether the symbol hides the tag.
        let tag_own = tag_place(doc, r);
        // A provisional tag is drawn in `ecad.provisional`.
        let prov = doc.devices().get(&c).is_some_and(ecad_model::Device::is_provisional);
        let mut lines: Vec<(TextOf, String, f64, bool, Option<u8>)> = Vec::new();
        // A connector symbol shows its half's tag and fields.
        let half = crate::connectors::rep_side(doc, r);
        let tag_text = match half {
            Some(side) => Some(crate::connectors::half_tag(doc, c, side)),
            None => crate::devices::tags::tag_printed_of(doc, c),
        };
        if let Some(t) = tag_text.map(|t| crate::locations::shown_tag(doc, c, r, &t, &mut boxes)) {
            lines.push((
                TextOf::Tag,
                t,
                height_of(c, TextKind::Tag, sizes.tag),
                shown(TextKind::Tag) && tag_own.shown,
                prov.then_some(PROVISIONAL_ACI),
            ));
        }
        for (of, key, kind) in [
            (TextOf::Description, "description", TextKind::Description),
            (TextOf::ManufacturerPartNo, "manufacturer_part_no", TextKind::ManufacturerPartNo),
        ] {
            let value = match half {
                Some(side @ (crate::symbols::Side::Socket | crate::symbols::Side::Plug)) => crate::connectors::half_prop(doc, c, side, key),
                Some(crate::symbols::Side::Both) => None,
                None => doc.devices().get(&c).and_then(|d| d.get(key)).map(|v| v.trim().to_string()).filter(|v| !v.is_empty()),
            };
            if let Some(v) = value {
                lines.push((of, v, height_of(c, kind, m.text_style(doc, kind).height), shown(kind), None));
            }
        }
        if lines.is_empty() {
            continue;
        }
        // Shown lines first; the size is theirs (all of them when none is shown, for Show Hidden
        // Text).
        lines.sort_by_key(|l| !l.3);
        let any = lines.iter().any(|l| l.3);
        let sized: Vec<&(TextOf, String, f64, bool, Option<u8>)> = lines.iter().filter(|l| l.3 || !any).collect();
        let w = sized
            .iter()
            .map(|l| m.width(doc, kind_of(l.0), ecad_model::look::TextStyle { height: l.2, ..m.text_style(doc, kind_of(l.0)) }, &l.1))
            .fold(0.0, f64::max);
        // Line tops are `text.line_pitch` × each line's height apart.
        let h = sized.iter().map(|l| pitch * l.2).sum::<f64>() - sized.last().map_or(0.0, |l| (pitch - 1.0) * l.2);
        // A turned block's box on the page: its lines side by side, as tall as its longest line.
        let turn = tag_own.rotation;
        let (w, h) = if turn.is_upright() { (w, h) } else { (h, w) };
        pending.push(Pending {
            block: Block {
                rep: rid,
                component: Some(c),
                lo,
                hi,
                vertical: vertical(&pl),
                placement: pl,
                w,
                h,
                place: tag_own.place,
                stored: tag_own.stored,
                turn,
                turn_kept: tag_own.any,
                places: None,
            },
            lines,
        });
    }
    let blocks: Vec<Block> = pending.iter().filter(|p| p.lines.iter().any(|l| l.3)).map(|p| p.block.clone()).collect();
    let placed = if blocks.is_empty() {
        BTreeMap::new()
    } else {
        add_marks(&mut ground, doc, page, &jumper_lines, references, &out, m);
        crate::devices::text_place::place_blocks(doc, page, &blocks, ground, m)
    };
    for p in pending {
        let place = placed.get(&p.block.rep).copied().unwrap_or_else(|| {
            // Nothing shown: its place, else the first candidate, for Show Hidden Text only.
            let gap = sizes.gap;
            let b = &p.block;
            let at = b.place.and_then(|place| crate::devices::text_place::placed(place, &b.placement, b.lo, b.hi, gap));
            let (rect, halign) = match at {
                Some((at, h, v)) => (crate::devices::text_place::block_rect(at, b.w, b.h, h, v), h),
                None => crate::devices::text_place::candidates(b.lo, b.hi, b.vertical, b.w, b.h, gap)[0],
            };
            crate::devices::text_place::BlockPlace { rect, halign, turn: b.turn, moved: b.stored && at.is_some(), overlaps: false }
        });
        let turn = place.turn;
        // A turned block below its symbol ends its lines at the top of its box, next to the symbol; any other starts
        // them at the bottom.
        let (start, halign) = match (turn.is_upright(), place.rect.1.y <= p.block.lo.y + 1e-9) {
            (true, _) => (0.0, place.halign),
            (false, true) => (place.rect.1.y, HAlign::Right),
            (false, false) => (place.rect.0.y, HAlign::Left),
        };
        let (mut top, mut left) = (place.rect.1.y, place.rect.0.x);
        for (of, value, height, shown, aci) in p.lines {
            let at = if turn.is_upright() { place.line_at(top) } else { Pt::new(left, start) };
            out.push(PageText {
                text: DerivedText {
                    rep: p.block.rep,
                    of,
                    value,
                    at,
                    height,
                    halign,
                    valign: VAlign::Top,
                    aci,
                    own: p.block.component.and_then(|c| own(c, kind_of(of))),
                    kind: kind_of(of),
                    rotation: turn,
                },
                shown,
                moved: place.moved,
                overlaps: place.overlaps && shown,
            });
            top -= pitch * height;
            left += pitch * height;
        }
    }
    out
}

/// Adds to `ground` what the tags of `page` keep clear of besides wires, symbols and point labels: jumper bar lines, cable
/// slashes, location box outlines and labels, drafted texts, the page's `references` and the texts placed so far (`texts`).
fn add_marks(
    ground: &mut crate::devices::text_place::Ground, doc: &Document, page: PageId, jumper_lines: &[(Pt, Pt)],
    references: &[crate::references::devices::table::Part], texts: &[PageText], m: &dyn Look,
) {
    use crate::devices::text_place::{around_line, drawn_box};
    let clear = ecad_model::registry::resolve(doc, &crate::defaults::text::WIRE_CLEARANCE, ecad_model::registry::Scope::project()).length(doc);
    let line = |a: Pt, b: Pt| around_line(a, b, clear);
    let mut lines: Vec<(Pt, Pt)> = jumper_lines.iter().map(|(a, b)| line(*a, *b)).collect();
    for (_, r) in doc.representations_on(page).filter(|(_, r)| matches!(r.subject, Subject::Cable(_))) {
        lines.extend(r.items.iter().filter_map(|i| match doc.items().get(i).map(|x| &x.kind) {
            Some(ecad_model::ItemKind::Primitive(ecad_model::Primitive::Line { a, b })) => Some(line(*a, *b)),
            _ => None,
        }));
    }
    for b in crate::locations::boxes_on(doc, page) {
        lines.extend(b.vertices.iter().zip(b.vertices.iter().cycle().skip(1)).map(|(p, q)| line(*p, *q)));
    }
    ground.add_lines(&lines);
    ground.add_texts(&crate::pages::printed_texts::written_on(doc, page, m).into_iter().map(|t| t.bx).collect::<Vec<_>>());
    ground.add_texts(&references.iter().filter_map(|part| crate::wires::label_places::part_box(doc, part, m)).collect::<Vec<_>>());
    ground.add_texts(&texts.iter().filter(|t| t.shown).map(|t| drawn_box(doc, &t.text, m)).collect::<Vec<_>>());
}

/// The rating line of representation `rid` of device `c`, a motor or an indicator drawn by a symbol
/// without text slots: the fields the project's template for its group shows
/// ([`crate::devices::ratings::line`]), to the right of the symbol on the page (the anchor rule of
/// the symbol catalogue's rating text), however the symbol is turned or mirrored; or where it was placed on the symbol.
#[allow(clippy::too_many_arguments)]
fn rating_text(
    doc: &Document, c: DeviceId, rid: RepresentationId, r: &Representation, def: &Definition, pl: &Placement, sizes: TagSizes, m: &dyn Look,
    own: Option<ecad_model::look::OwnStyle>,
) -> Option<PageText> {
    let d = doc.devices().get(&c)?;
    if !d.device_type.group().draws_rating_text() {
        return None;
    }
    let value = crate::devices::ratings::line(doc, d).map(|v| v.trim().to_string()).filter(|v| !v.is_empty())?;
    let (lo, hi) = placed_box(def, pl)?;
    let mine = rating_place(doc, r);
    let (at, halign, valign) = match mine.place.filter(|_| mine.stored) {
        Some(p) => crate::devices::text_place::placed(p, pl, lo, hi, sizes.gap)?,
        None => (Pt::new(hi.x + crate::symbols::anchors::ANCHOR_GAP, (lo.y + hi.y) / 2.0), HAlign::Left, VAlign::Middle),
    };
    let height = own.as_ref().map_or_else(|| m.text_style(doc, ecad_model::look::TextKind::Description).height, |o| o.style.height);
    Some(PageText {
        text: DerivedText {
            rep: rid,
            of: TextOf::Rating,
            value,
            at,
            height,
            halign,
            valign,
            aci: None,
            own,
            kind: kind_of(TextOf::Rating),
            rotation: ecad_model::TextTurn::Upright,
        },
        shown: mine.shown,
        moved: mine.stored,
        overlaps: false,
    })
}

/// The rating of the strip position fuse terminal symbol `rid` shows, in the drawing's short form (`6.3A T`) from the
/// strip's typed rating: at the symbol's stored rating place, else its starter's default (left of the symbol, at
/// mid-height), hidden where the symbol hides it. `None` for any other symbol and for a position with no rating.
#[allow(clippy::too_many_arguments)]
fn fuse_rating_text(
    doc: &Document, c: DeviceId, rid: RepresentationId, r: &Representation, def: &Definition, pl: &Placement, sizes: TagSizes, m: &dyn Look,
    own: Option<ecad_model::look::OwnStyle>,
) -> Option<PageText> {
    let mine = rating_place(doc, r);
    let place = mine.place?;
    let ecad_model::DeviceType::TerminalStrip(strip) = &doc.devices().get(&c)?.device_type else { return None };
    let position = r.connection_points.keys().find_map(|t| doc.connection_points().get(t)?.label.as_ref().map(ToString::to_string))?;
    let value = strip.fuse(&position)?.drawing_label()?;
    let (lo, hi) = placed_box(def, pl)?;
    let (at, halign, valign) = crate::devices::text_place::placed(place, pl, lo, hi, sizes.gap)?;
    let height = own.as_ref().map_or_else(|| m.text_style(doc, ecad_model::look::TextKind::Description).height, |o| o.style.height);
    Some(PageText {
        text: DerivedText {
            rep: rid,
            of: TextOf::Rating,
            value,
            at,
            height,
            halign,
            valign,
            aci: None,
            own,
            kind: kind_of(TextOf::Rating),
            rotation: ecad_model::TextTurn::Upright,
        },
        shown: mine.shown,
        moved: mine.stored,
        overlaps: false,
    })
}

/// The texts a project symbol's slots place for representation `rid` of device `c`: the tag where its show rule says,
/// every other slot's text whenever the device has a value for it. Each is an obstacle for the page's tag blocks.
#[allow(clippy::too_many_arguments)]
fn slot_texts(
    doc: &Document, c: DeviceId, rid: RepresentationId, r: &Representation, def: &Definition, pl: &Placement, sizes: TagSizes,
    shown: &dyn Fn(ecad_model::look::TextKind) -> bool, boxes: &mut crate::locations::BoxCache, m: &dyn Look,
    ground: &mut crate::devices::text_place::Ground,
) -> Vec<PageText> {
    use ecad_model::SlotText;
    use ecad_model::look::TextKind;
    let device = doc.devices().get(&c);
    let prop = |k: &str| device.and_then(|d| d.value(k)).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    let (h, v) = (|a: HAlign| a, |a: VAlign| a);
    let mut out = Vec::new();
    let symbol_box = placed_box(def, pl);
    for (i, slot) in def.texts.iter().enumerate().take(usize::from(u8::MAX)) {
        let (of, kind, value, aci) = match &slot.text {
            SlotText::Tag => {
                let t = crate::devices::tags::tag_printed_of(doc, c).map(|t| crate::locations::shown_tag(doc, c, r, &t, boxes));
                let prov = doc.devices().get(&c).is_some_and(ecad_model::Device::is_provisional);
                (TextOf::Tag, TextKind::Tag, t, prov.then_some(PROVISIONAL_ACI))
            }
            SlotText::Description => (TextOf::Description, TextKind::Description, prop("description"), None),
            SlotText::ManufacturerPartNo => (TextOf::ManufacturerPartNo, TextKind::ManufacturerPartNo, prop("manufacturer_part_no"), None),
            SlotText::Rating => (
                TextOf::Slot(u8::try_from(i).unwrap_or(u8::MAX)),
                TextKind::Description,
                device.and_then(|d| crate::devices::ratings::line(doc, d)).map(|v| v.trim().to_string()).filter(|v| !v.is_empty()),
                None,
            ),
            SlotText::PointRating(key) => {
                // A part drawn apart takes its number when it is placed.
                let at = def.connection_points.iter().find(|td| td.key.as_def() == Some(key.as_str())).map(|td| td.at);
                let point = at.and_then(|at| r.connection_points.iter().find(|(_, p)| p.near(at, 1e-9)));
                let label = point.and_then(|(t, _)| doc.connection_points().get(t)?.label.as_ref()).map_or(key.as_str(), |l| l.as_str());
                let word = SlotText::PointRating(label.to_string()).word().into_owned();
                (TextOf::Slot(u8::try_from(i).unwrap_or(u8::MAX)), TextKind::Description, prop(&word), None)
            }
            other @ (SlotText::Manufacturer | SlotText::SupplierPartNo | SlotText::Function | SlotText::Location) => {
                (TextOf::Slot(u8::try_from(i).unwrap_or(u8::MAX)), TextKind::Description, prop(&other.word()), None)
            }
            // A contact table row's texts: only the table fills them.
            SlotText::ContactLabel(_) | SlotText::ContactPlace => continue,
        };
        let Some(value) = value else { continue };
        let style = m.text_style(doc, kind);
        // The device's own text style of this kind, font included.
        let own = doc.devices().get(&c).and_then(|x| m.own_style(doc, kind, ecad_model::registry::Scope::component(c), &x.properties));
        let height = match &own {
            Some(o) => o.style.height,
            None if of == TextOf::Tag => sizes.tag,
            None => style.height,
        };
        // The tag keeps its slot unless the symbol places it, and the symbol may hide it.
        let tag_own = (of == TextOf::Tag).then(|| tag_place(doc, r));
        let on = match tag_own {
            Some(t) => shown(kind) && t.shown,
            None => true,
        };
        let own_place = tag_own
            .and_then(|t| Some((t.place?, t.stored)))
            .and_then(|(place, stored)| crate::devices::text_place::placed(place, pl, symbol_box?.0, symbol_box?.1, sizes.gap).map(|p| (p, stored)));
        let anchored = own_place.is_some();
        let ((mut at, mut ha, mut va), moved) = own_place.unwrap_or(((pl.apply(slot.at), h(slot.h), v(slot.v)), false));
        if !at.is_finite() {
            continue;
        }
        let w = m.width(doc, kind, ecad_model::look::TextStyle { height, ..style }, &value);
        // The turn the symbol stores for its tag, else the slot's on the page (never upside down).
        let rotation = match tag_own.filter(|t| t.any) {
            Some(t) => t.rotation,
            None => ecad_model::TextTurn::nearest(slot.rotation.0 + if pl.mirror { -pl.rotation.0 } else { pl.rotation.0 }),
        };
        // A turned tag at its own place keeps its box where the upright one would be justified.
        if anchored && !rotation.is_upright() {
            (at, ha, va) = crate::devices::text_place::turned_at(w, height, at, ha, va);
        }
        if on {
            ground.add_texts(&[crate::devices::text_place::turned_box(w, height, at, ha, va, rotation)]);
        }
        out.push(PageText {
            text: DerivedText { rep: rid, of, value, at, height, halign: ha, valign: va, aci, own, kind: kind_of(of), rotation },
            shown: on,
            moved,
            overlaps: false,
        });
    }
    out
}

/// One of a symbol's own texts as placed: its place (stored on the symbol, else its starter's default anchor, else
/// `None` for the automatic placement), whether that place is stored, and whether the symbol hides it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct OwnPlace {
    pub place: Option<ecad_model::Place>,
    pub stored: bool,
    pub shown: bool,
    /// Its stored turn (upright when nothing is stored).
    pub rotation: ecad_model::TextTurn,
    /// Whether anything of it is stored on the symbol (a place, hidden or a turn).
    pub any: bool,
}

impl OwnPlace {
    fn of(stored: Option<&ecad_model::TextPlace>, default: Option<ecad_model::Compass8>) -> OwnPlace {
        let at = stored.and_then(|t| t.place);
        OwnPlace {
            place: at.or(default.map(ecad_model::Place::Anchor)),
            stored: at.is_some(),
            shown: stored.is_none_or(|t| t.shown),
            rotation: stored.map(|t| t.rotation).unwrap_or_default(),
            any: stored.is_some(),
        }
    }
}

/// Where symbol `r`'s tag goes and whether it hides it.
pub(crate) fn tag_place(doc: &Document, r: &Representation) -> OwnPlace {
    let default = rep_starter(doc, r).and_then(|s| crate::symbols::anchors::default_places(s).tag);
    OwnPlace::of(r.texts.tag.as_ref(), default)
}

/// Whether symbol `r` shows a rating of its own, which `textplace` places (a fuse terminal, a motor, an indicator).
pub fn shows_own_rating(doc: &Document, r: &Representation) -> bool {
    rating_place(doc, r).place.is_some()
}

/// Where symbol `r`'s rating goes and whether it hides it: `place: None` for a symbol that shows no rating (its starter
/// has no default rating place, and its device draws no rating line beside it).
pub(crate) fn rating_place(doc: &Document, r: &Representation) -> OwnPlace {
    let line = || match r.subject {
        ecad_model::Subject::Device(c) => {
            doc.devices().get(&c).is_some_and(|d| d.device_type.group().draws_rating_text())
                && crate::devices::tags::rep_definition(doc, r).is_some_and(|(def, _)| def.texts.is_empty())
        }
        _ => false,
    };
    let default =
        rep_starter(doc, r).and_then(|s| crate::symbols::anchors::default_places(s).rating).or_else(|| line().then_some(ecad_model::Compass8::E));
    let mine = OwnPlace::of(r.texts.rating.as_ref(), default);
    OwnPlace { place: default.and(mine.place), ..mine }
}

/// Where the label of connection point `t` of symbol `r` goes and whether it hides it (a point without a key takes
/// its default).
pub(crate) fn label_place(doc: &Document, r: &Representation, t: ConnectionPointId) -> OwnPlace {
    let default = rep_starter(doc, r).and_then(|s| crate::symbols::anchors::default_places(s).label);
    let stored = point_key(doc, t).and_then(|k| r.texts.label(&k));
    OwnPlace::of(stored, default)
}

/// The key of connection point `t` in its symbol's definition: what its label's place is stored under.
pub fn point_key(doc: &Document, t: ConnectionPointId) -> Option<PointKey> {
    doc.connection_points().get(&t).and_then(|x| x.key.clone())
}

/// Whether connection point `t` is one side of a terminal's circle, whose four sides share one label placed around
/// the symbol.
pub(crate) fn is_edge(doc: &Document, t: ConnectionPointId) -> bool {
    doc.connection_points().get(&t).and_then(|x| x.key.as_ref()).is_some_and(|k| k.edge().is_some())
}

/// The box the anchor of the label of point `t` of symbol `r` is beside: the point itself, or the symbol's box for a
/// terminal drawn as one circle (its sides or its level's two clamps share the label).
pub(crate) fn label_anchor_box(doc: &Document, r: &Representation, t: ConnectionPointId, at: Pt, symbol: Option<(Pt, Pt)>) -> (Pt, Pt) {
    let one_circle = || {
        rep_starter(doc, r)
            .and_then(|s| crate::terminal_strips::terminal_blocks::of_starter(s.key))
            .is_some_and(|(ty, level)| level.is_some() && !ty.breaks)
    };
    match symbol {
        Some(b) if is_edge(doc, t) || one_circle() => b,
        _ => (at, at),
    }
}

/// The gap between a label and its point: `text.tag.gap` × the label height.
pub(crate) fn label_gap(doc: &Document, label_height: f64) -> f64 {
    ecad_model::registry::resolve(doc, &crate::defaults::text::TAG_GAP, ecad_model::registry::Scope::project()).number() * label_height
}

/// Whether the centre of the symbol box `b` lies on one of the horizontal strip lines `rows`.
fn on_row(rows: &[(Pt, Pt)], b: (Pt, Pt)) -> bool {
    let c = Pt::new((b.0.x + b.1.x) / 2.0, (b.0.y + b.1.y) / 2.0);
    rows.iter().any(|(a, z)| (c.y - a.y).abs() < 1e-6 && c.x >= a.x.min(z.x) - 1e-6 && c.x <= a.x.max(z.x) + 1e-6)
}
