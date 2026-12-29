//! The contact mirror table: rows, their states, the parts drawn, the table box and its placement.

use ecad_model::look::Look;
use ecad_model::objects::devices::{PoleKind, TableRows};
use ecad_model::{DeviceId, Document, Form, LengthUnit, PageId, Pt, RepresentationId, Subject};
use std::collections::{BTreeMap, BTreeSet};

use super::classify::{Device, DrawnPole, anchor, bounds, connection_point_points, device};
use super::parse::{OfferedPole, Placement, offer_of, placement_of, rows_listed};
use super::places::Places;

/// The text style of a contact's or a connector member's reference.
const REF: ecad_model::look::TextKind = ecad_model::look::TextKind::Reference;

/// The height of reference text in drawing units: the `Reference` text style's.
fn ref_height(doc: &Document, look: &dyn Look) -> f64 {
    look.text_style(doc, REF).height
}

/// `ecad.references`: ACI 7 (ByLayer on `ECAD-TAGS`). Its text is reference text: the `Reference` text
/// style, never a size of its own.
/// `ecad.xref-spare`: ACI 8.
pub(crate) const SPARE_ACI: u8 = 8;
/// `ecad.orphan`: ACI 1, for rows drawn beyond the offer.
pub(crate) const OVER_ACI: u8 = crate::references::cables::ORPHAN_ACI;
/// `ecad.mirror-row`: the table's row pitch, millimetres.
pub(crate) const ROW_PITCH_MM: f64 = 4.0;
/// The gap before the first auxiliary row after power rows, millimetres.
pub(crate) const GROUP_GAP_MM: f64 = 2.0;
/// What a spare row shows for its place.
pub const SPARE_PLACE: &str = "—";

// ---------------------------------------------------------------- rows

/// Whether a row's pole is drawn, offered and not drawn, or drawn beyond the offer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Drawn and offered.
    Drawn,
    /// Offered, not drawn.
    Spare,
    /// Drawn beyond the offer.
    Over,
}

/// One row of a contact table.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// Two labels, or three for a change-over (common, NC side, NO side), drawn whole or by one side.
    pub labels: Vec<String>,
    pub kind: PoleKind,
    pub power: bool,
    pub state: State,
    /// The contact that draws it.
    pub rep: Option<RepresentationId>,
    pub page: Option<PageId>,
    pub at: Option<Pt>,
    /// Its place, or [`SPARE_PLACE`].
    pub place: String,
    /// Its contact symbol's description, printed once beside that symbol's rows.
    pub description: Option<String>,
}

impl Row {
    /// `13/14`.
    pub(crate) fn label_pair(&self) -> String {
        self.labels.join("/")
    }

    /// `power` or `aux`.
    pub(crate) fn group_word(&self) -> &'static str {
        if self.power { "power" } else { "aux" }
    }
}

/// Natural order of labels: `2` before `13`, `A2` before `A10`.
pub fn natural_key(s: &str) -> Vec<(u8, u128, String)> {
    // One ordering for labels: the model's.
    ecad_model::connectivity::jumper_bars::natural_key(s)
}

/// Whether drawn contact `p` is one side of the change-over contact `o` a device offers: a plain NC with its common
/// and break numbers, or a plain NO with its common and make numbers, either way round.
fn is_side(p: &DrawnPole, o: &OfferedPole) -> bool {
    let ([common, breaks, makes], PoleKind::Co) = (o.labels.as_slice(), o.kind) else { return false };
    let other = match p.kind {
        PoleKind::Nc => breaks,
        PoleKind::No => makes,
        PoleKind::Co => return false,
    };
    p.power == o.power && matches!(p.labels.as_slice(), [a, b] if (a == common && b == other) || (a == other && b == common))
}

/// The pole of `offer` that each drawn pole of `dev` is: first the one with its labels, then the change-over contact it
/// is a side of ([`is_side`]), then the next of its kind in order. `None`: drawn beyond the offer. O(drawn poles ×
/// offered poles), the offer at most [`ecad_model::objects::devices::contacts::MAX_POLES`].
fn matched(dev: &Device, offer: &[OfferedPole]) -> Vec<Option<usize>> {
    let mut of: Vec<Option<usize>> = vec![None; dev.poles.len()];
    let mut free = vec![true; offer.len()];
    let same = |p: &DrawnPole, o: &OfferedPole| o.kind == p.kind && o.power == p.power;
    let rules: [&dyn Fn(&DrawnPole, &OfferedPole) -> bool; 3] = [&|p, o| same(p, o) && p.labels == o.labels, &is_side, &same];
    for rule in rules {
        for (i, o) in offer.iter().enumerate() {
            if let Some(free) = free.get_mut(i).filter(|f| **f)
                && let Some((_, slot)) = dev.poles.iter().zip(of.iter_mut()).find(|(p, slot)| slot.is_none() && !p.channel && rule(p, o))
            {
                *slot = Some(i);
                *free = false;
            }
        }
    }
    of
}

/// The rows of device `dev`, every contact it has: the drawn poles, each as the offered pole it is ([`matched`]; one
/// side of a change-over contact takes that contact's row, with its three labels), the offered poles nobody drew
/// (spare) and the poles drawn beyond the offer (over). With no offer every drawn pole is a plain row. Power rows
/// first, each group in natural label order. What a table prints of them is [`listed_rows`].
pub fn rows(places: &mut Places<'_>, dev: &Device, offer: Option<&[OfferedPole]>) -> Vec<Row> {
    let drawn_row = |places: &mut Places<'_>, p: &DrawnPole, state: State| Row {
        labels: p.labels.clone(),
        kind: p.kind,
        power: p.power,
        state,
        rep: Some(p.rep),
        page: Some(p.page),
        at: p.at,
        place: places.text(p.page, p.at),
        description: p.description.clone(),
    };
    let mut out: Vec<Row> = Vec::new();
    match offer {
        None => out.extend(dev.poles.iter().map(|p| drawn_row(places, p, State::Drawn))),
        Some(offer) => {
            let of = matched(dev, offer);
            for (p, o) in dev.poles.iter().zip(&of) {
                let mut row = drawn_row(places, p, if o.is_some() || p.channel { State::Drawn } else { State::Over });
                if let Some(o) = o.and_then(|i| offer.get(i)).filter(|o| o.kind != p.kind) {
                    (row.kind, row.labels) = (o.kind, o.labels.clone());
                }
                out.push(row);
            }
            let drawn: BTreeSet<usize> = of.into_iter().flatten().collect();
            for (_, o) in offer.iter().enumerate().filter(|(i, _)| !drawn.contains(i)) {
                out.push(Row {
                    labels: o.labels.clone(),
                    kind: o.kind,
                    power: o.power,
                    state: State::Spare,
                    rep: None,
                    page: None,
                    at: None,
                    place: SPARE_PLACE.into(),
                    description: None,
                });
            }
        }
    }
    out.sort_by(|a, b| {
        (!a.power, natural_key(&a.labels[0]), natural_key(&a.labels[1]), a.state, a.rep).cmp(&(
            !b.power,
            natural_key(&b.labels[0]),
            natural_key(&b.labels[1]),
            b.state,
            b.rep,
        ))
    });
    out
}

/// The rows device `dev`'s contact table prints: every contact ([`rows`]), or the drawn ones only
/// ([`rows_listed`]), with their descriptions unless the table hides them.
pub fn listed_rows(doc: &Document, places: &mut Places<'_>, dev: &Device) -> Vec<Row> {
    let offer = offer_of(doc, dev.component);
    let mut rows = rows(places, dev, offer.as_ref().map(|(_, o)| o.as_slice()));
    if rows_listed(doc, dev.component).0 == TableRows::Used {
        rows.retain(|r| r.state != State::Spare);
    }
    // Hidden descriptions take no room either.
    if !crate::references::devices::parse::descriptions_shown(doc, dev.component) {
        rows.iter_mut().for_each(|r| r.description = None);
    }
    rows
}

/// Per kind (power NO, power NC, auxiliary NO, auxiliary NC, change-over): drawn and offered. One side of a change-over
/// contact counts as that contact ([`matched`]).
pub fn counts(dev: &Device, offer: &[OfferedPole]) -> BTreeMap<(bool, PoleKind), (usize, usize)> {
    let mut m: BTreeMap<(bool, PoleKind), (usize, usize)> = BTreeMap::new();
    for (p, o) in dev.poles.iter().zip(matched(dev, offer)).filter(|(p, _)| !p.channel) {
        let kind = o.and_then(|i| offer.get(i)).map_or(p.kind, |o| o.kind);
        m.entry((p.power, kind)).or_default().0 += 1;
    }
    for o in offer {
        m.entry((o.power, o.kind)).or_default().1 += 1;
    }
    m
}

/// `auxiliary NO`, `power NC`…
pub fn kind_words(power: bool, kind: PoleKind) -> String {
    format!("{} {}", if power { "power" } else { "auxiliary" }, kind.upper())
}

/// The labels the next contact of kind `make` joining `c` takes from its offer: the first offered auxiliary pole of
/// that kind still free, its numbers as offered. Poles offered with the same numbers are blocks marked alike (an
/// emergency stop's `1/2 NC, 1/2 NC`): the k-th of them is free while fewer than k points of `c` carry each of its
/// labels. `used` adds labels given in the same transaction. `None` when `c` has no readable offer or no such pole
/// is free.
pub fn offer_labels(doc: &Document, c: DeviceId, make: bool, used: &BTreeSet<String>) -> Option<Vec<String>> {
    let (_, offer) = offer_of(doc, c)?;
    let kind = if make { PoleKind::No } else { PoleKind::Nc };
    let drawn = |l: &str| {
        let n = doc.connection_points_of(c).filter(|(_, t)| t.label.as_ref().is_some_and(|x| x == l)).count();
        if n == 0 && used.contains(l) { 1 } else { n }
    };
    let mut alike: BTreeMap<&[String], usize> = BTreeMap::new();
    offer
        .iter()
        .filter(|o| !o.power && o.kind == kind)
        .find(|o| {
            let k = alike.entry(o.labels.as_slice()).or_default();
            *k += 1;
            o.labels.iter().all(|l| drawn(l) < *k)
        })
        .map(|o| o.labels.to_vec())
}

/// The labels a pole set (an SSR output, a starter declaring its poles) joining `c` takes from its offer: for each of
/// its `poles` in order, the first offered pole of the same kind and power not yet drawn on `c` nor taken by an earlier
/// one, its labels as offered (`L/T P` names an SSR output's points L and T). `used` adds labels given in the same
/// transaction. `None` when `c` has no readable offer or one of the poles finds none.
pub fn offer_pole_labels(doc: &Document, c: DeviceId, poles: &[(PoleKind, bool)], used: &BTreeSet<String>) -> Option<Vec<String>> {
    let (_, offer) = offer_of(doc, c)?;
    let drawn: BTreeSet<String> = doc.connection_points_of(c).filter_map(|(_, t)| t.label.as_ref().map(ToString::to_string)).collect();
    pick_poles(&offer, poles, |l| drawn.contains(l) || used.contains(l))
}

/// For each of `poles` in order, the first pole of `offer` of that kind and power whose labels are all free (`taken`
/// false, and not picked for an earlier pole): their labels, in order. `None` when one finds none.
pub fn pick_poles(offer: &[OfferedPole], poles: &[(PoleKind, bool)], taken: impl Fn(&str) -> bool) -> Option<Vec<String>> {
    let mut picked: Vec<String> = Vec::new();
    for &(kind, power) in poles {
        let pole = offer.iter().find(|o| o.kind == kind && o.power == power && o.labels.iter().all(|l| !taken(l) && !picked.contains(l)))?;
        picked.extend(pole.labels.iter().cloned());
    }
    (!picked.is_empty()).then_some(picked)
}

/// Whether device `c`'s offer has an auxiliary contact (NO or NC) a contact joining it could take.
pub fn offers_auxiliary(doc: &Document, c: DeviceId) -> bool {
    offer_of(doc, c).is_some_and(|(_, o)| o.iter().any(|p| !p.power && matches!(p.kind, PoleKind::No | PoleKind::Nc)))
}

/// The echo after a join that went beyond the offer, if it did.
pub fn over_line(doc: &Document, c: DeviceId, labels: &[String], make: bool) -> Option<String> {
    let (text, offer) = offer_of(doc, c)?;
    let dev = device(doc, c);
    let kind = if make { PoleKind::No } else { PoleKind::Nc };
    let (drawn, offered) = counts(&dev, &offer).get(&(false, kind)).copied().unwrap_or_default();
    (drawn > offered).then(|| {
        format!(
            "Added {} contact {} to {}; its part offers {offered} {} ({text}), now {drawn} drawn (see Checks).",
            kind.upper(),
            labels.join("/"),
            crate::devices::tags::tag_words(doc, c),
            kind_words(false, kind),
        )
    })
}

// ---------------------------------------------------------------- drawing

/// Where a reference text sits across its point (the drawing maps it to the canvas's alignment,
/// `draw::reference`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HAlign {
    #[default]
    Left,
    Center,
    Right,
}

/// Where a reference text sits up and down its point (as [`HAlign`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VAlign {
    #[default]
    Baseline,
    Bottom,
    Middle,
    Top,
}

/// A drawn part of a reference: a line or a text, in drawing units.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    Line(Pt, Pt),
    /// `rotation` in radians: 0 for every text but a continuation's reference.
    /// `kind` is the text style it is drawn in: its height is that style's, and the
    /// engine applies the style's font, weight and colour.
    Text {
        kind: ecad_model::look::TextKind,
        at: Pt,
        value: String,
        height: f64,
        halign: HAlign,
        valign: VAlign,
        rotation: f64,
    },
}

/// One part of a contact's text or a head's table.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// The contact (its text) or the head (its table).
    pub rep: RepresentationId,
    /// Its index among that representation's parts (handles are kept by it).
    pub index: u32,
    pub shape: Shape,
    /// A colour of its own (spare, over), else ByLayer.
    pub aci: Option<u8>,
    /// The table row it belongs to.
    pub row: Option<usize>,
    /// The table's top bar (drawn at the wire lineweight).
    pub bar: bool,
    /// It says where a coil or a contact is: drawn in `sheet.place`, unless its text style has a colour of its own.
    pub place: bool,
}

pub(super) fn unit(doc: &Document) -> f64 {
    match doc.settings().length_unit {
        LengthUnit::Millimetre => 1.0,
        LengthUnit::Inch => 1.0 / 25.4,
    }
}

/// The place text of contact `rep` of device `dev`: its head's place (a hand switch's block on another page: its
/// lead's, [`Device::shown_by`]), where it is drawn, and how it is aligned. It stands under the contact's description,
/// or at the other side of the symbol where the project says so. `None` when it shows no place or the contact cannot be
/// drawn, or its text is hidden. A place stored on the contact's symbol (`textplace`) wins.
pub fn contact_text(doc: &Document, places: &mut Places<'_>, dev: &Device, rep: RepresentationId, look: &dyn Look) -> Option<Part> {
    let head = dev.shown_by(doc, rep)?;
    let h = doc.representations().get(&head)?;
    let value = places.text(h.page, anchor(doc, h));
    let r = doc.representations().get(&rep)?;
    let target = crate::devices::beside::target(doc, dev.component, rep, r, &mut places.beside);
    if look.shown(doc, target, REF) == ecad_model::look::Shown::Off {
        return None;
    }
    let part = |at: Pt, value, halign, valign, turn: ecad_model::TextTurn| Part {
        rep,
        index: 0,
        shape: Shape::Text { kind: REF, at, value, height: ref_height(doc, look), halign, valign, rotation: turn.radians() },
        aci: None,
        row: None,
        bar: false,
        place: true,
    };
    if r.form == Form::Symbol && r.texts.reference.is_none_or(|t| t.shown) && crate::devices::beside::place_in_block(doc, r, look) {
        let own = crate::devices::tags::rep_definition(doc, r).is_some_and(|(def, _)| def.places_own_texts());
        if !own && let Some((at, halign, turn)) = crate::devices::beside::place_line(doc, target, r, &value, &mut places.beside, look) {
            return at.is_finite().then(|| part(at, value, halign_of(halign), VAlign::Top, turn));
        }
    }
    let k = unit(doc);
    let pts = connection_point_points(doc, dev.component, r);
    let vertical = match crate::devices::tags::rep_definition(doc, r) {
        Some((def, pl)) if r.form == Form::Symbol => !crate::devices::texts::lies_level(doc, dev.component, r, def, &pl),
        _ => {
            let xs: Vec<f64> = pts.iter().map(|(_, p)| p.x).collect();
            xs.windows(2).all(|w| (w[0] - w[1]).abs() < 1e-6)
        }
    };
    let (at, halign) = if vertical {
        let x = pts.iter().map(|(_, p)| p.x).fold(f64::NEG_INFINITY, f64::max);
        let y = pts.iter().map(|(_, p)| p.y).fold(f64::INFINITY, f64::min);
        // A symbol with its one point at the top (a reset input) ends under its box.
        let low = crate::devices::tags::rep_definition(doc, r).filter(|_| r.form == Form::Symbol && pts.len() == 1);
        let y = low.and_then(|(def, pl)| crate::devices::texts::placed_box(def, &pl)).map_or(y, |(lo, _)| y.min(lo.y));
        // Beside and below the last connection point, clear of its ring and the wire leaving it.
        (Pt::new(x + 1.5 * k, y - 1.5 * k), HAlign::Left)
    } else {
        let (lo, hi) = match (&r.form, crate::devices::tags::rep_definition(doc, r)) {
            (Form::Symbol, Some((def, pl))) => crate::devices::texts::placed_box(def, &pl)?,
            _ => bounds(&pts.iter().map(|(_, p)| *p).collect::<Vec<_>>())?,
        };
        (Pt::new((lo.x + hi.x) / 2.0, lo.y - 1.5 * k), HAlign::Center)
    };
    let (mut at, mut halign, mut valign) = (at, halign, VAlign::Top);
    if let Some(mine) = r.texts.reference.filter(|_| r.form == Form::Symbol) {
        if !mine.shown {
            return None;
        }
        let (def, pl) = crate::devices::tags::rep_definition(doc, r)?;
        let (lo, hi) = crate::devices::texts::placed_box(def, &pl)?;
        if let Some((p, h, v)) = mine.place.and_then(|p| crate::devices::text_place::placed(p, &pl, lo, hi, 1.5 * k)) {
            (at, halign, valign) = (p, halign_of(h), valign_of(v));
        }
    }
    at.is_finite().then(|| part(at, value, halign, valign, ecad_model::TextTurn::Upright))
}

/// A head's table: where it is, its rows and its parts.
#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    pub head: RepresentationId,
    pub page: PageId,
    /// The top centre of its bar.
    pub top: Pt,
    pub placement: Placement,
    pub rows: Vec<Row>,
    pub parts: Vec<Part>,
    /// The y of its box's bottom (drawing units).
    pub bottom: f64,
}

impl Table {
    /// The contact of the row part `index` belongs to; `None` for the header, and for a contact not drawn.
    pub fn contact_of_part(&self, index: u32) -> Option<RepresentationId> {
        self.rows.get(self.parts.get(usize::try_from(index).ok()?)?.row?)?.rep
    }
}

/// The title of head `head`'s table: its header symbol's `tag` slot (offset from the bar's centre, mm, and alignment)
/// and its device's tag, or `None` when the header has no such slot, the device has no tag or the table hides its
/// title (`text.table_header.show`).
fn title(doc: &Document, head: RepresentationId, m: &dyn Look) -> Option<(Pt, HAlign, String)> {
    use ecad_model::SlotText;
    let r = doc.representations().get(&head)?;
    let Subject::Device(c) = r.subject else { return None };
    let target = ecad_model::look::TextTarget { page: Some(r.page), component: Some(c), representation: Some(head), ..Default::default() };
    if m.shown(doc, target, ecad_model::look::TextKind::TableHeader) == ecad_model::look::Shown::Off {
        return None;
    }
    let def = crate::symbols::table_rows::table_symbol(doc, crate::symbols::table_rows::TablePart::Header)?;
    let slot = def.texts.iter().find(|s| s.text == SlotText::Tag)?;
    let tag = crate::devices::tags::tag_shown_of(doc, c)?;
    Some((slot.at, halign_of(slot.h), tag))
}

/// The box of head `head`'s table at `top` with `rows`: from −10 mm to 12 mm plus the widest
/// place text across, 3 mm plus the rows and the power/auxiliary gap down, and up to the top of its title when it
/// shows one. (lo, hi), drawing units.
pub fn table_box(doc: &Document, head: RepresentationId, top: Pt, rows: &[Row], m: &dyn Look) -> (Pt, Pt) {
    Extent::of(doc, head, rows, m).at(top)
}

/// How far a table reaches from its top (drawing units), wherever that is put.
#[derive(Debug, Clone, Copy)]
struct Extent {
    left: f64,
    down: f64,
    /// The furthest place column, and the widest text from it on.
    place: f64,
    widest: f64,
    /// The title above the bar.
    up: f64,
}

impl Extent {
    /// That of head `head`'s table with `rows` ([`table_box`]).
    fn of(doc: &Document, head: RepresentationId, rows: &[Row], m: &dyn Look) -> Extent {
        let k = unit(doc);
        // The widest place text in the font and size it is drawn with (drawing units).
        let mut widest = widest_place(doc, rows, m);
        // With descriptions: their column too.
        let described =
            rows.iter().filter_map(|r| r.description.as_deref()).map(|d| m.text_width(doc, ecad_model::look::TextKind::Table, d)).fold(0.0, f64::max);
        if described > 0.0 {
            widest += DESCRIPTION_GAP_MM * k + described;
        }
        let gap = rows.windows(2).any(|w| w.first().is_some_and(|a| a.power) && w.get(1).is_some_and(|b| !b.power));
        let text_mm = m.text_style(doc, ecad_model::look::TextKind::Table).height / k;
        let symbols = RowSymbols::of(doc, rows, text_mm);
        let height = 3.0 + rows.iter().map(|r| symbols.pitch(r.kind)).sum::<f64>() + if gap { GROUP_GAP_MM } else { 0.0 };
        // A title above the bar raises the box's top to the title's top.
        let rise = title(doc, head, m).map_or(0.0, |(at, _, _)| at.y * k + m.text_style(doc, ecad_model::look::TextKind::TableHeader).height / 2.0);
        Extent { left: 10.0 * k, down: height * k, place: symbols.place_x() * k, widest, up: rise.max(0.0) }
    }

    /// Its box at `top`: (lo, hi).
    fn at(&self, top: Pt) -> (Pt, Pt) {
        (Pt::new(top.x - self.left, top.y - self.down), Pt::new(top.x + self.place + self.widest, top.y + self.up))
    }
}

/// Whether the box `b` enters the title block of `page` (the check of a table over it).
pub(crate) fn enters_title_block(doc: &Document, page: PageId, b: (Pt, Pt)) -> bool {
    let g = ecad_model::document::sheet::Grid::of(doc, page);
    let line = g.frame_bottom() + ecad_model::document::sheet::keep_out(doc, page) * unit(doc);
    let (left, right) = (g.frame_left(), g.frame_left() + g.area_width());
    b.0.y < line && b.1.y > g.frame_bottom() && b.1.x > left && b.0.x < right
}

/// Where the top centre of the table of head `head` of device `c` goes, for `placement`; `None` for `off` or a head that
/// cannot be drawn. Nothing else on the page moves it. `up`: how far its title reaches above that point.
fn table_top(doc: &Document, c: DeviceId, head: RepresentationId, placement: Placement, up: f64) -> Option<Pt> {
    let r = doc.representations().get(&head)?;
    let k = unit(doc);
    let origin = anchor(doc, r)?;
    let pts: Vec<Pt> = connection_point_points(doc, c, r).into_iter().map(|(_, p)| p).collect();
    let body = || match crate::devices::tags::rep_definition(doc, r) {
        Some((def, pl)) if r.form == Form::Symbol => crate::devices::texts::placed_box(def, &pl),
        _ => bounds(&pts),
    };
    let top = match placement {
        Placement::Off => return None,
        Placement::At(d) => Pt::new(origin.x + d.x * k, origin.y + d.y * k),
        Placement::Below => {
            let gap = ecad_model::registry::resolve(doc, &crate::defaults::print::CONTACT_TABLE_GAP, ecad_model::registry::Scope::project());
            let lowest = pts.iter().map(|p| p.y).reduce(f64::min).or_else(|| body().map(|(lo, _)| lo.y)).unwrap_or(origin.y);
            Pt::new(origin.x, lowest - gap.length(doc) - up)
        }
        Placement::Right => {
            let (_, hi) = body()?;
            Pt::new(hi.x + 14.0 * k, hi.y)
        }
    };
    top.is_finite().then_some(top)
}

/// The table under device `dev`'s head, or `None`: no head, `off`, or no contact to list ([`listed_rows`]).
pub fn table_measured(doc: &Document, places: &mut Places<'_>, dev: &Device, m: &dyn Look) -> Option<Table> {
    let head = dev.head?;
    let rows = listed_rows(doc, places, dev);
    if rows.is_empty() {
        return None;
    }
    let (placement, _) = placement_of(doc, dev.component);
    let page = doc.representations().get(&head)?.page;
    let extent = Extent::of(doc, head, &rows, m);
    let top = table_top(doc, dev.component, head, placement, extent.up)?;
    let parts = table_parts(doc, head, top, &rows, m);
    let bottom = extent.at(top).0.y;
    Some(Table { head, page, top, placement, rows, parts, bottom })
}

/// The lines and texts of a table at `top`.
pub fn table_parts(doc: &Document, head: RepresentationId, top: Pt, rows: &[Row], look: &dyn Look) -> Vec<Part> {
    use crate::symbols::table_rows::{TablePart, table_symbol};
    use ecad_model::SlotText;
    /// How a part is drawn: as the rest, as the top bar, or as a place.
    #[derive(PartialEq, Eq)]
    enum Drawn {
        Plain,
        Bar,
        Place,
    }
    let k = unit(doc);
    let at = |x: f64, y: f64| Pt::new(top.x + x * k, top.y + y * k);
    let mut parts = Vec::new();
    let mut push = |shape: Shape, aci: Option<u8>, row: Option<usize>, drawn: Drawn| {
        let index = u32::try_from(parts.len()).unwrap_or(u32::MAX);
        parts.push(Part { rep: head, index, shape, aci, row, bar: drawn == Drawn::Bar, place: drawn == Drawn::Place });
    };
    // The header symbol, then one row symbol per row: the library's base symbols.
    if let Some(def) = table_symbol(doc, TablePart::Header) {
        for (a, b) in segments(&def.graphics) {
            push(Shape::Line(at(a.x, a.y), at(b.x, b.y)), None, None, Drawn::Bar);
        }
    }
    // The title, the device's tag as a table's header, where the header puts it.
    if let Some((slot, halign, tag)) = title(doc, head, look) {
        let kind = ecad_model::look::TextKind::TableHeader;
        let height = look.text_style(doc, kind).height;
        push(
            Shape::Text { kind, at: at(slot.x, slot.y), value: tag, height, halign, valign: VAlign::Middle, rotation: 0.0 },
            None,
            None,
            Drawn::Plain,
        );
    }
    // Contact-table rows are table text.
    let h = look.text_style(doc, ecad_model::look::TextKind::Table).height;
    let text = |p: Pt, value: &str, halign: HAlign| Shape::Text {
        kind: ecad_model::look::TextKind::Table,
        at: p,
        value: value.to_string(),
        height: h,
        halign,
        valign: VAlign::Middle,
        rotation: 0.0,
    };
    let widest = widest_place(doc, rows, look) / k;
    // Each row as tall as its symbol needs (a change-over's stacked labels take more), at least the pitch.
    let symbols = RowSymbols::of(doc, rows, h / k);
    let pitches: Vec<f64> = rows.iter().map(|r| symbols.pitch(r.kind)).collect();
    let mut y = -3.0 - (pitches.first().copied().unwrap_or(ROW_PITCH_MM) - ROW_PITCH_MM) / 2.0;
    let mut ys = Vec::with_capacity(rows.len());
    let mut descriptions: Vec<(usize, Option<RepresentationId>, Pt, HAlign)> = Vec::new();
    let mut last_power = rows.first().map(|r| r.power);
    for (i, r) in rows.iter().enumerate() {
        if last_power == Some(true) && !r.power {
            y -= GROUP_GAP_MM;
        }
        last_power = Some(r.power);
        ys.push(y);
        let aci = match r.state {
            State::Drawn => None,
            State::Spare => Some(SPARE_ACI),
            State::Over => Some(OVER_ACI),
        };
        if let Some(def) = symbols.def(r.kind) {
            for (a, b) in segments(&def.graphics) {
                push(Shape::Line(at(a.x, y + a.y), at(b.x, y + b.y)), aci, Some(i), Drawn::Plain);
            }
            let place_x = def.texts.iter().find(|s| s.text == SlotText::ContactPlace).map_or(12.0, |s| s.at.x);
            for s in &def.texts {
                let value = match &s.text {
                    SlotText::ContactLabel(n) => r.labels.get(usize::from(*n).saturating_sub(1)).cloned(),
                    SlotText::ContactPlace => Some(r.place.clone()),
                    SlotText::Description => {
                        // Placed once per contact, after the rows: right of the widest place.
                        let x = s.at.x.max(place_x + widest + DESCRIPTION_GAP_MM);
                        descriptions.push((i, r.rep, Pt::new(x, s.at.y), halign_of(s.h)));
                        None
                    }
                    _ => None,
                };
                if let Some(v) = value {
                    let place = s.text == SlotText::ContactPlace && r.state == State::Drawn;
                    push(text(at(s.at.x, y + s.at.y), &v, halign_of(s.h)), aci, Some(i), if place { Drawn::Place } else { Drawn::Plain });
                }
            }
        }
        y -= (pitches.get(i).copied().unwrap_or(ROW_PITCH_MM) + pitches.get(i + 1).copied().unwrap_or(ROW_PITCH_MM)) / 2.0;
    }
    // Each contact's description once, level with the middle of that contact's rows, unless the table (or the
    // project) hides them.
    let shown = match doc.representations().get(&head).map(|r| r.subject) {
        Some(Subject::Device(c)) => crate::references::devices::parse::descriptions_shown(doc, c),
        _ => true,
    };
    let mut done: BTreeSet<RepresentationId> = BTreeSet::new();
    for (i, rep, offset, halign) in descriptions {
        let (true, Some(rep), Some(value)) = (shown, rep, rows.get(i).and_then(|r| r.description.as_ref())) else { continue };
        if !done.insert(rep) {
            continue;
        }
        let mine: Vec<usize> = rows.iter().enumerate().filter(|(_, x)| x.rep == Some(rep)).map(|(j, _)| j).collect();
        let middle = mine.get(mine.len() / 2).copied().unwrap_or(i);
        let Some(y) = ys.get(middle).copied() else { continue };
        push(text(at(offset.x, y + offset.y), value, halign), None, Some(middle), Drawn::Plain);
    }
    parts
}

/// The table's alignment of a symbol's text slot.
fn halign_of(h: ecad_model::TextHAlign) -> HAlign {
    match h {
        ecad_model::TextHAlign::Left => HAlign::Left,
        ecad_model::TextHAlign::Center => HAlign::Center,
        ecad_model::TextHAlign::Right => HAlign::Right,
    }
}

fn valign_of(v: ecad_model::TextVAlign) -> VAlign {
    match v {
        ecad_model::TextVAlign::Top => VAlign::Top,
        ecad_model::TextVAlign::Middle => VAlign::Middle,
        ecad_model::TextVAlign::Bottom => VAlign::Bottom,
        ecad_model::TextVAlign::Baseline => VAlign::Baseline,
    }
}

/// The reference text of `rep` that has a place of its own, as it is drawn: the one under a contact, or a continuation
/// arrow's. `None` for any other symbol, and while it is not shown.
pub fn own_reference(doc: &Document, rep: RepresentationId, look: &dyn Look) -> Option<Part> {
    let r = doc.representations().get(&rep)?;
    let mut places = Places::new(doc);
    match r.subject {
        Subject::Device(c) if !crate::connectors::connector_of(doc, c).is_some_and(|x| x.mating) => {
            contact_text(doc, &mut places, &device(doc, c), rep, look)
        }
        Subject::Aid(_) => crate::continuations::parts_on_page_measured(doc, &mut places, r.page, look)
            .into_iter()
            .find(|p| p.rep == rep && p.index == crate::continuations::REF_INDEX),
        _ => None,
    }
}

/// How `part` is justified and turned, when it is a text.
pub(crate) fn justified(part: &Part) -> Option<(Pt, ecad_model::Justify, ecad_model::TextTurn)> {
    let Shape::Text { at, halign, valign, rotation, .. } = &part.shape else { return None };
    let h = match halign {
        HAlign::Left => ecad_model::TextHAlign::Left,
        HAlign::Center => ecad_model::TextHAlign::Center,
        HAlign::Right => ecad_model::TextHAlign::Right,
    };
    let v = match valign {
        VAlign::Top => ecad_model::TextVAlign::Top,
        VAlign::Middle => ecad_model::TextVAlign::Middle,
        VAlign::Bottom => ecad_model::TextVAlign::Bottom,
        VAlign::Baseline => ecad_model::TextVAlign::Baseline,
    };
    let turn = if rotation.abs() < 1e-9 { ecad_model::TextTurn::Upright } else { ecad_model::TextTurn::Quarter };
    Some((*at, ecad_model::Justify::of(h, v), turn))
}

/// Most straight pieces an arc or a circle of a table symbol is drawn with.
const ARC_PIECES: usize = 24;

/// The straight segments a base symbol's graphics draw: lines and polylines as they are, arcs and circles in short
/// pieces; texts and points draw nothing in a table.
fn segments(graphics: &[ecad_model::Primitive]) -> Vec<(Pt, Pt)> {
    use ecad_model::Primitive as P;
    let arc = |c: Pt, r: f64, a0: f64, a1: f64, out: &mut Vec<(Pt, Pt)>| {
        let sweep = if a1 > a0 { a1 - a0 } else { a1 - a0 + std::f64::consts::TAU };
        let p = |t: f64| Pt::new(c.x + r * t.cos(), c.y + r * t.sin());
        for i in 0..ARC_PIECES {
            let (t0, t1) = (a0 + sweep * i as f64 / ARC_PIECES as f64, a0 + sweep * (i + 1) as f64 / ARC_PIECES as f64);
            out.push((p(t0), p(t1)));
        }
    };
    let mut out = Vec::new();
    for g in graphics {
        match g {
            P::Line { a, b } => out.push((*a, *b)),
            P::Polyline { vertices, closed, .. } => {
                out.extend(vertices.windows(2).filter_map(|w| Some((*w.first()?, *w.get(1)?))));
                if *closed && let (Some(f), Some(l)) = (vertices.first(), vertices.last()) {
                    out.push((*l, *f));
                }
            }
            P::Arc { center, radius, start, end } => arc(*center, *radius, *start, *end, &mut out),
            P::Circle { center, radius } => arc(*center, *radius, 0.0, std::f64::consts::TAU, &mut out),
            P::Text { .. } | P::Point { .. } => {}
        }
    }
    out.retain(|(a, b)| a.is_finite() && b.is_finite());
    out
}

/// Most places one connector reference lists before `+n` (hover lists all).
pub(crate) const MAX_CONNECTOR_PLACES: usize = 3;

/// How near two symbols' boxes, or a point and its box's edge, are taken as touching (drawing units).
const TOUCH: f64 = 0.01;

/// The reference texts of connector `c`: at each member with targets, their places (`/102.C4`), at most
/// [`MAX_CONNECTOR_PLACES`] then `+n`: under it, or right of it where its pins leave it downwards, whose numbers and wires
/// are below. A half drawn against its mate shows none: the mate is seen beside it. O(the connector's symbols).
pub(crate) fn connector_parts(doc: &Document, places: &mut Places<'_>, c: DeviceId, look: &dyn Look) -> Vec<(PageId, Part)> {
    let targets = crate::connectors::mates(doc, c);
    let k = unit(doc);
    let box_of = |r: &ecad_model::Representation| match (&r.form, crate::devices::tags::rep_definition(doc, r)) {
        (Form::Symbol, Some((def, pl))) => crate::devices::texts::placed_box(def, &pl),
        _ => None,
    };
    let mut out = Vec::new();
    for (rid, ts) in targets {
        let Some(r) = doc.representations().get(&rid) else { continue };
        let Some((lo, hi)) = box_of(r) else { continue };
        let against = |t: &RepresentationId| {
            let mate = doc.representations().get(t).filter(|m| m.page == r.page);
            mate.and_then(box_of).is_some_and(|(a, b)| a.x < hi.x + TOUCH && b.x > lo.x - TOUCH && a.y < hi.y + TOUCH && b.y > lo.y - TOUCH)
        };
        if ts.iter().any(against) {
            continue;
        }
        let mut texts: Vec<String> = ts.iter().filter_map(|t| doc.representations().get(t)).map(|t| places.text(t.page, anchor(doc, t))).collect();
        texts.sort();
        texts.dedup();
        let more = texts.len().saturating_sub(MAX_CONNECTOR_PLACES);
        texts.truncate(MAX_CONNECTOR_PLACES);
        if more > 0 {
            texts.push(format!("+{more}"));
        }
        let value = texts.join(", ");
        let downwards = connection_point_points(doc, c, r).iter().any(|(_, p)| p.y < lo.y + TOUCH);
        let (at, halign, valign) = if downwards {
            (Pt::new(hi.x + 1.5 * k, (lo.y + hi.y) / 2.0), HAlign::Left, VAlign::Middle)
        } else {
            (Pt::new((lo.x + hi.x) / 2.0, lo.y - 1.5 * k), HAlign::Center, VAlign::Top)
        };
        if !at.is_finite() {
            continue;
        }
        out.push((
            r.page,
            Part {
                rep: rid,
                index: 0,
                shape: Shape::Text { kind: REF, at, value, height: ref_height(doc, look), halign, valign, rotation: 0.0 },
                aci: None,
                row: None,
                bar: false,
                place: false,
            },
        ));
    }
    out
}

/// Every reference part drawn on `page`: the texts under its contacts and the tables under its
/// heads. O(the page's component representations and their groups).
pub fn parts_on_page_measured(doc: &Document, page: PageId, m: &dyn Look) -> Vec<Part> {
    let mut by_component: BTreeMap<DeviceId, Vec<RepresentationId>> = BTreeMap::new();
    for (rid, r) in doc.representations_on(page) {
        if let Subject::Device(c) = r.subject {
            by_component.entry(c).or_default().push(rid);
        }
    }
    let mut places = Places::new(doc);
    let mut out = Vec::new();
    for (c, here) in by_component {
        // A connector's half and pin references.
        if crate::connectors::connector_of(doc, c).is_some_and(|x| x.mating) {
            out.extend(connector_parts(doc, &mut places, c, m).into_iter().filter(|(_, p)| here.contains(&p.rep)).map(|(_, p)| p));
            continue;
        }
        let dev = device(doc, c);
        if dev.head.is_none() && dev.lead.is_none() {
            continue;
        }
        for rid in &here {
            if let Some(p) = contact_text(doc, &mut places, &dev, *rid, m) {
                out.push(p);
            }
        }
        if dev.head.is_some_and(|h| here.contains(&h))
            && let Some(t) = table_measured(doc, &mut places, &dev, m)
        {
            out.extend(t.parts);
        }
    }
    // Continuation arrows' other ends, brackets and captions.
    out.extend(crate::continuations::parts_on_page_measured(doc, &mut places, page, m));
    out
}

/// What device `c` shows on each page (its contacts' texts and its table), for comparing before
/// and after a commit: page → parts.
pub(super) fn shown(doc: &Document, places: &mut Places<'_>, c: DeviceId, m: &dyn Look) -> BTreeMap<PageId, Vec<Part>> {
    let mut out: BTreeMap<PageId, Vec<Part>> = BTreeMap::new();
    // A connector's references.
    if crate::connectors::connector_of(doc, c).is_some_and(|x| x.mating) {
        for (page, p) in connector_parts(doc, places, c, m) {
            out.entry(page).or_default().push(p);
        }
        return out;
    }
    let dev = device(doc, c);
    if dev.head.is_none() && dev.lead.is_none() {
        return out;
    }
    for rid in &dev.children {
        if let (Some(p), Some(r)) = (contact_text(doc, places, &dev, *rid, m), doc.representations().get(rid)) {
            out.entry(r.page).or_default().push(p);
        }
    }
    if let Some(t) = table_measured(doc, places, &dev, m) {
        out.entry(t.page).or_default().extend(t.parts);
    }
    out
}

/// Millimetres between the place column and the descriptions.
pub const DESCRIPTION_GAP_MM: f64 = 3.0;

/// The widest place text of `rows`, in the font and size it is drawn with (drawing units).
fn widest_place(doc: &Document, rows: &[Row], m: &dyn Look) -> f64 {
    rows.iter().map(|r| m.text_width(doc, ecad_model::look::TextKind::Table, &r.place)).fold(0.0, f64::max)
}

/// The row symbols a table's rows use, each looked up once, with the height its rows take.
struct RowSymbols<'a>(BTreeMap<PoleKind, (Option<std::borrow::Cow<'a, ecad_model::Definition>>, f64)>);

impl<'a> RowSymbols<'a> {
    /// Those of `rows`, their texts `text_mm` high.
    fn of(doc: &'a Document, rows: &[Row], text_mm: f64) -> Self {
        use crate::symbols::table_rows::{TablePart, table_symbol};
        let kinds: BTreeSet<PoleKind> = rows.iter().map(|r| r.kind).collect();
        let read = |kind| {
            let def = table_symbol(doc, TablePart::Row(kind));
            let pitch = row_pitch(def.as_deref(), text_mm);
            (kind, (def, pitch))
        };
        RowSymbols(kinds.into_iter().map(read).collect())
    }

    fn def(&self, kind: PoleKind) -> Option<&ecad_model::Definition> {
        self.0.get(&kind)?.0.as_deref()
    }

    fn pitch(&self, kind: PoleKind) -> f64 {
        self.0.get(&kind).map_or(ROW_PITCH_MM, |(_, pitch)| *pitch)
    }

    /// The furthest place column (millimetres from the table's top centre).
    fn place_x(&self) -> f64 {
        let defs = self.0.values().filter_map(|(d, _)| d.as_deref());
        defs.filter_map(|d| d.texts.iter().find(|s| s.text == ecad_model::SlotText::ContactPlace).map(|s| s.at.x)).fold(0.0, f64::max)
    }
}

/// The height a row drawn with `def` takes (millimetres): its row symbol's own reach above and below its centre line,
/// a text slot reaching half the table text's height `text_mm`, with a millimetre to spare; at least [`ROW_PITCH_MM`].
fn row_pitch(def: Option<&ecad_model::Definition>, text_mm: f64) -> f64 {
    let Some(def) = def else { return ROW_PITCH_MM };
    let lines = segments(&def.graphics).into_iter().flat_map(|(a, b)| [a.y.abs(), b.y.abs()]);
    let texts = def.texts.iter().map(|s| s.at.y.abs() + text_mm / 2.0);
    let reach = lines.chain(texts).filter(|v| v.is_finite()).fold(0.0, f64::max);
    (2.0 * reach + 1.0).clamp(ROW_PITCH_MM, 4.0 * ROW_PITCH_MM)
}
