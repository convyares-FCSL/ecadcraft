//! Single-line diagrams: one line for a whole circuit, drawn by hand on the devices, the cables and the locations the project has.
//!
//! # Semantics
//! - What is drawn is an aid ([`ecad_model::SingleLine`]): a device's symbol, the incoming supply, a way that leaves the page, a line, a
//!   busbar. The supply is the project's ([`crate::wires::incoming`]), and a way is no device. A device and a cable are the
//!   project's own, so a tag changed in the schematic is changed here. Nothing is counted twice: an aid is no symbol of its
//!   device, and no list, check or numbering pass reads it as one.
//! - **It is never a wire.** A single-line symbol makes no connection point, and a line ends on the symbol's drawn points, by
//!   key. So no net, no wire, no check of wires and no run of the simulation can reach it.
//! - A line goes where its ends go: its path is stored as it was drawn, and read with its ends where they are now ([`followed`]).
//! - Which symbols are for a single-line page is said in one place, [`is_for_single_line`].
//! - Update map ([`pages_touched`]): a device or a cable changed redraws the pages it stands on; a cable
//!   type's record redraws every page, as it does for a cable's slash.
//!
//! Excludes: how the parts become drawing entities, which is the engine's.

use std::collections::BTreeSet;

use ecad_model::document::effect::Effect;
use ecad_model::objects::single_line::Conductors;
use ecad_model::objects::wire::Colours;
use ecad_model::{
    AidId, CableId, Definition, DefinitionId, DeviceId, Document, ItemId, ItemKind, ObjectRef, PageId, Placement, PointKey, Primitive, Pt,
    Representation, RepresentationId, SingleLine, SingleLineBusbar, SingleLineEnd, SingleLineLine, Subject,
};

pub mod commands;
pub mod draw;
pub(crate) mod edit;

/// Two places on one line, in drawing units.
const LEVEL: f64 = 1e-6;

/// Whether symbol `d` is drawn for a single-line page, as the symbol itself says. The one place that reads it.
pub fn is_for_single_line(d: &Definition) -> bool {
    d.drawn_for == ecad_model::DrawnFor::SingleLine
}

/// Whether `page` is a single-line page.
pub fn is_page(doc: &Document, page: PageId) -> bool {
    doc.pages().contains_key(&page) && crate::devices::symbol_page::SymbolPage::of(doc, page) == crate::devices::symbol_page::SymbolPage::SingleLine
}

/// The project's single-line symbols, by name: the newest version of each.
pub fn symbols(doc: &Document) -> Vec<crate::symbols::project::Version<'_>> {
    crate::symbols::project::project_symbols(doc).into_iter().filter(|v| is_for_single_line(v.def)).collect()
}

/// The keys of the library symbols that the incoming supply and a way are drawn with, where no other is named.
pub const SUPPLY_SYMBOL: &str = "slsupply";
/// See [`SUPPLY_SYMBOL`].
pub const WAY_SYMBOL: &str = "slload";

/// The project's incoming supply in words, when it has one.
pub fn incoming_words(doc: &Document) -> Option<String> {
    crate::wires::incoming::chosen(doc).0.map(|s| s.to_string())
}

/// A symbol on a single-line page: a device's, the incoming supply's or a way's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawnSymbol {
    pub aid: AidId,
    pub rep: RepresentationId,
    pub page: PageId,
    pub item: ItemId,
    /// The device it stands for; `None`: the incoming supply or a way.
    pub device: Option<DeviceId>,
    pub definition: DefinitionId,
    pub placement: Placement,
}

/// A line on a single-line page, where it is now.
#[derive(Debug, Clone, PartialEq)]
pub struct DrawnLine<'a> {
    pub aid: AidId,
    pub rep: RepresentationId,
    pub item: ItemId,
    pub line: &'a SingleLineLine,
    pub path: Vec<Pt>,
}

/// A busbar on a single-line page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawnBusbar<'a> {
    pub aid: AidId,
    pub rep: RepresentationId,
    pub item: ItemId,
    pub busbar: &'a SingleLineBusbar,
    pub from: Pt,
    pub to: Pt,
}

/// What aid `a` is on a single-line page, when it is drawn on one.
pub fn of_aid(doc: &Document, a: AidId) -> Option<&SingleLine> {
    doc.aids().get(&a)?.as_single_line()
}

/// What `rep` draws of a single-line page.
pub fn of_rep(doc: &Document, rep: RepresentationId) -> Option<(AidId, &SingleLine)> {
    let Subject::Aid(a) = doc.representations().get(&rep)?.subject else { return None };
    Some((a, of_aid(doc, a)?))
}

/// What hovering it shows: its device's lens, its cable's, or what it is.
pub fn hover_lines(doc: &Document, page: PageId, a: AidId) -> Option<Vec<crate::hover::HoverLine>> {
    use crate::cables::hover as cable_hover;
    let is = of_aid(doc, a)?;
    if let Some(d) = is.device() {
        return crate::devices::hover::device_lines(doc, d).into();
    }
    match is.as_line().and_then(|l| l.cable).filter(|k| doc.cables().contains_key(k)) {
        Some(k) => cable_hover::with_drawings(doc, k, cable_hover::cable_lines(doc, page, k, None)).into(),
        None => Some(vec![called(doc, is).into()]),
    }
}

/// `to` level with `from` or upright over it, whichever is nearer.
pub fn squared(from: Pt, to: Pt) -> Pt {
    if (to.x - from.x).abs() >= (to.y - from.y).abs() { Pt::new(to.x, from.y) } else { Pt::new(from.x, to.y) }
}

fn named(what: &str, name: Option<&ecad_model::objects::single_line::SingleLineName>) -> String {
    name.map_or_else(|| what.to_string(), |n| format!("{what} {n}"))
}

/// What `s` is called in a message and beside the pointer: `single-line symbol of -Q1`.
pub fn called(doc: &Document, s: &SingleLine) -> String {
    match s {
        SingleLine::Symbol(s) => format!("single-line symbol of {}", crate::locations::outlines::device_words(doc, s.device)),
        SingleLine::Supply(s) => named("single-line supply", s.name.as_ref()),
        SingleLine::Way(w) => named("single-line way", w.name.as_ref()),
        SingleLine::Line(l) => match l.cable {
            Some(k) => format!("single-line feed of {}", crate::cables::cable_title(doc, k)),
            None => "single-line feed with no cable".to_string(),
        },
        SingleLine::Busbar(b) => named("single-line busbar", b.name.as_ref()),
    }
}

/// The device whose single-line symbol `rep` is.
pub fn device_of(doc: &Document, rep: RepresentationId) -> Option<DeviceId> {
    of_rep(doc, rep)?.1.device()
}

/// The cable line `rep` stands for.
pub fn cable_of(doc: &Document, rep: RepresentationId) -> Option<CableId> {
    of_rep(doc, rep)?.1.as_line()?.cable
}

/// The device or the cable that `rep`, on a single-line page, stands for.
pub(crate) fn stands_for(doc: &Document, rep: RepresentationId) -> Option<Subject> {
    match of_rep(doc, rep)?.1 {
        SingleLine::Symbol(s) => Some(Subject::Device(s.device)),
        SingleLine::Line(l) => l.cable.map(Subject::Cable),
        SingleLine::Supply(_) | SingleLine::Way(_) | SingleLine::Busbar(_) => None,
    }
}

/// The drawing of aid `a`.
fn rep_of(doc: &Document, a: AidId) -> Option<(RepresentationId, &Representation)> {
    doc.representations_of(Subject::Aid(a)).next()
}

/// The drawn path of a busbar's or a line's item.
fn stored_path(doc: &Document, item: ItemId) -> Option<Vec<Pt>> {
    match &doc.items().get(&item)?.kind {
        ItemKind::Primitive(Primitive::Line { a, b }) => Some(vec![*a, *b]),
        ItemKind::Primitive(Primitive::Polyline { vertices, .. }) => (vertices.len() > 1).then(|| vertices.clone()),
        _ => None,
    }
}

fn symbol_of(doc: &Document, a: AidId, rep: RepresentationId, r: &Representation) -> Option<DrawnSymbol> {
    let is = of_aid(doc, a).filter(|s| s.is_symbol())?;
    let item = *r.items.first()?;
    let ItemKind::Symbol(s) = &doc.items().get(&item)?.kind else { return None };
    Some(DrawnSymbol { aid: a, rep, page: r.page, item, device: is.device(), definition: s.definition, placement: s.placement })
}

fn busbar_of<'a>(doc: &'a Document, a: AidId, rep: RepresentationId, r: &Representation) -> Option<DrawnBusbar<'a>> {
    let busbar = of_aid(doc, a)?.as_busbar()?;
    let item = *r.items.first()?;
    let path = stored_path(doc, item)?;
    Some(DrawnBusbar { aid: a, rep, item, busbar, from: *path.first()?, to: *path.last()? })
}

/// The symbols on `page`.
pub fn symbols_on(doc: &Document, page: PageId) -> impl Iterator<Item = DrawnSymbol> + '_ {
    doc.representations_on(page).filter_map(|(rid, r)| if let Subject::Aid(a) = r.subject { symbol_of(doc, a, rid, r) } else { None })
}

/// The busbars on `page`.
pub fn busbars_on(doc: &Document, page: PageId) -> impl Iterator<Item = DrawnBusbar<'_>> + '_ {
    doc.representations_on(page).filter_map(|(rid, r)| if let Subject::Aid(a) = r.subject { busbar_of(doc, a, rid, r) } else { None })
}

/// The lines on `page`, each where it is now.
pub fn lines_on(doc: &Document, page: PageId) -> impl Iterator<Item = DrawnLine<'_>> + '_ {
    doc.representations_on(page).filter_map(move |(rep, r)| {
        let Subject::Aid(aid) = r.subject else { return None };
        let line = of_aid(doc, aid)?.as_line()?;
        let item = *r.items.first()?;
        let stored = stored_path(doc, item)?;
        let ends = [end_at(doc, page, &line.ends[0]), end_at(doc, page, &line.ends[1])];
        Some(DrawnLine { aid, rep, item, line, path: followed(&stored, ends) })
    })
}

/// The points of a single-line symbol's definition, each where it is on the page.
pub fn points_of<'a>(doc: &'a Document, s: &DrawnSymbol) -> impl Iterator<Item = (&'a PointKey, Pt)> + use<'a> {
    let placement = s.placement;
    doc.definitions().get(&s.definition).into_iter().flat_map(|d| &d.connection_points).map(move |p| (&p.key, placement.apply(p.at)))
}

/// Where `end` is on `page`; `None` when what it names is not there.
pub fn end_at(doc: &Document, page: PageId, end: &SingleLineEnd) -> Option<Pt> {
    let (rid, r) = rep_of(doc, end.on()).filter(|(_, r)| r.page == page)?;
    match end {
        SingleLineEnd::Symbol { symbol, point } => {
            let s = symbol_of(doc, *symbol, rid, r)?;
            points_of(doc, &s).find(|(k, _)| *k == point).map(|(_, at)| at)
        }
        SingleLineEnd::Busbar { busbar, along } => {
            let b = busbar_of(doc, *busbar, rid, r)?;
            let (dx, dy) = (b.to.x - b.from.x, b.to.y - b.from.y);
            let length = dx.hypot(dy);
            // One made shorter keeps its lines, at its end.
            let t =
                if length > LEVEL { (along * ecad_model::document::sheet::unit_scale(doc.settings().length_unit) / length).min(1.0) } else { 0.0 };
            Some(Pt::new(b.from.x + t * dx, b.from.y + t * dy))
        }
    }
    .filter(|p| p.is_finite())
}

/// What a line can end on at `at` on `page`, within `near`: the nearest point of a symbol, else a busbar. With where that is.
pub fn end_near(doc: &Document, page: PageId, at: Pt, near: f64) -> Option<(SingleLineEnd, Pt)> {
    let far = |p: Pt| (p.x - at.x).hypot(p.y - at.y);
    let points = symbols_on(doc, page)
        .flat_map(|s| points_of(doc, &s).map(move |(k, p)| (SingleLineEnd::Symbol { symbol: s.aid, point: k.clone() }, p)).collect::<Vec<_>>());
    let nearest = |a: &(SingleLineEnd, Pt), b: &(SingleLineEnd, Pt)| far(a.1).total_cmp(&far(b.1));
    if let Some(p) = points.filter(|(_, p)| far(*p) <= near).min_by(nearest) {
        return Some(p);
    }
    let scale = ecad_model::document::sheet::unit_scale(doc.settings().length_unit);
    let on_bar = busbars_on(doc, page).map(|b| {
        let p = ecad_model::geometry::geom::nearest_on_segment(at, b.from, b.to);
        (SingleLineEnd::Busbar { busbar: b.aid, along: (p.x - b.from.x).hypot(p.y - b.from.y) / scale }, p)
    });
    on_bar.filter(|(_, p)| far(*p) <= near).min_by(nearest)
}

fn is_level(a: Pt, b: Pt) -> bool {
    (a.y - b.y).abs() <= LEVEL
}

fn is_upright(a: Pt, b: Pt) -> bool {
    (a.x - b.x).abs() <= LEVEL
}

/// `path` with its ends where they are now. A piece that ran level or upright still does: the bend beside an end moves with it,
/// and a straight line whose ends no longer face each other gets two bends half way.
pub fn followed(path: &[Pt], ends: [Option<Pt>; 2]) -> Vec<Pt> {
    let mut out = path.to_vec();
    let n = out.len();
    let (Some(first), Some(last)) = (path.first().copied(), path.last().copied()) else { return out };
    let (a, b) = (ends[0].unwrap_or(first), ends[1].unwrap_or(last));
    if n == 2 {
        return straight_or_bent(a, b, is_level(first, last));
    }
    if let (Some(was), Some(bend)) = (path.get(1), out.get_mut(1)) {
        if is_level(first, *was) {
            bend.y = a.y;
        } else if is_upright(first, *was) {
            bend.x = a.x;
        }
    }
    if let (Some(was), Some(bend)) = (path.get(n - 2), out.get_mut(n - 2)) {
        if is_level(last, *was) {
            bend.y = b.y;
        } else if is_upright(last, *was) {
            bend.x = b.x;
        }
    }
    if let Some(p) = out.first_mut() {
        *p = a;
    }
    if let Some(p) = out.last_mut() {
        *p = b;
    }
    out
}

/// From `a` to `b` in level and upright pieces: straight where they face each other, else with two bends half way, leaving
/// `a` level or upright.
fn straight_or_bent(a: Pt, b: Pt, level: bool) -> Vec<Pt> {
    if is_level(a, b) || is_upright(a, b) {
        return vec![a, b];
    }
    if level {
        let x = (a.x + b.x) / 2.0;
        vec![a, Pt::new(x, a.y), Pt::new(x, b.y), b]
    } else {
        let y = (a.y + b.y) / 2.0;
        vec![a, Pt::new(a.x, y), Pt::new(b.x, y), b]
    }
}

/// The path through the places `clicked`, in level and upright pieces: with no bend clicked it leaves its first place upright,
/// as a feeder leaves a busbar; each bend clicked turns it.
pub fn path_through(clicked: &[Pt]) -> Vec<Pt> {
    if let [a, b] = clicked {
        return straight_or_bent(*a, *b, false);
    }
    let mut out: Vec<Pt> = Vec::new();
    for p in clicked {
        let Some(last) = out.last().copied() else {
            out.push(*p);
            continue;
        };
        if !is_level(last, *p) && !is_upright(last, *p) {
            // On from an upright piece it runs level first.
            let upright = out.len().checked_sub(2).and_then(|i| out.get(i)).is_some_and(|before| is_upright(*before, last));
            out.push(if upright { Pt::new(p.x, last.y) } else { Pt::new(last.x, p.y) });
        }
        if !(is_level(last, *p) && is_upright(last, *p)) {
            out.push(*p);
        }
    }
    out
}

/// The conductors cable `k` has by its type: each core read by its label (`L1`, `N`, `PE`) or by its own colour (green-yellow is
/// the protective earth, blue the neutral; brown, black and grey are lines). `None` where the cores do not say which is which,
/// as cores that are all black: then a person picks.
pub fn cable_conductors(doc: &Document, k: CableId) -> Option<Conductors> {
    let (labels, ..) = crate::styles::cable::offer(doc, k)?;
    conductors_of(&labels, &crate::styles::cable::core_colours(doc, k))
}

/// The conductors a cable type offers, as [`cable_conductors`] reads them: for a cable still to be made.
pub fn type_conductors(doc: &Document, cable_type: &str) -> Option<Conductors> {
    let offered = crate::cables::asked::offered(doc, Some(cable_type));
    let labels: Vec<String> = offered.iter().map(|o| o.label.clone()).collect();
    let colours: Vec<String> = offered.into_iter().map(|o| o.colour.unwrap_or_default()).collect();
    conductors_of(&labels, &colours)
}

/// What one core is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum CoreIs {
    /// A line, by the name or colour that says so.
    Line(&'static str),
    Neutral,
    Earth,
}

fn core_is(label: &str, i: usize, colours: &[String]) -> Option<CoreIs> {
    use ecad_model::geometry::colour::ConductorColour as C;
    match label.trim().to_ascii_uppercase().as_str() {
        "L" => return Some(CoreIs::Line("L")),
        "L1" => return Some(CoreIs::Line("L1")),
        "L2" => return Some(CoreIs::Line("L2")),
        "L3" => return Some(CoreIs::Line("L3")),
        "N" => return Some(CoreIs::Neutral),
        "PE" => return Some(CoreIs::Earth),
        _ => {}
    }
    match Colours::parse(&crate::cables::cores::core_colour(label, i, colours)?)?.list() {
        [C::Green, C::Yellow] | [C::Yellow, C::Green] => Some(CoreIs::Earth),
        [C::Blue] => Some(CoreIs::Neutral),
        [C::Brown] => Some(CoreIs::Line("brown")),
        [C::Black] => Some(CoreIs::Line("black")),
        [C::Grey] => Some(CoreIs::Line("grey")),
        _ => None,
    }
}

fn conductors_of(labels: &[String], colours: &[String]) -> Option<Conductors> {
    let mut seen: BTreeSet<CoreIs> = BTreeSet::new();
    for (i, label) in labels.iter().enumerate() {
        // Two cores that say the same do not say which is which.
        if !seen.insert(core_is(label, i, colours)?) {
            return None;
        }
    }
    let lines = seen.iter().filter(|c| matches!(c, CoreIs::Line(_))).count();
    let lines = u8::try_from(lines).ok().filter(|n| (1..=3).contains(n))?;
    Some(Conductors { lines, neutral: seen.contains(&CoreIs::Neutral), earth: seen.contains(&CoreIs::Earth) })
}

/// The conductors line `l` shows: its cable's where the type says them, else those picked.
pub fn conductors(doc: &Document, l: &SingleLineLine) -> Option<Conductors> {
    l.cable.and_then(|k| cable_conductors(doc, k)).or(l.conductors)
}

/// The conductors a person picks from, each with its word.
pub const CONDUCTORS: [(&str, Conductors); 7] = [
    ("3+PE", Conductors { lines: 3, neutral: false, earth: true }),
    ("3+N+PE", Conductors { lines: 3, neutral: true, earth: true }),
    ("3+N", Conductors { lines: 3, neutral: true, earth: false }),
    ("3", Conductors { lines: 3, neutral: false, earth: false }),
    ("1+N+PE", Conductors { lines: 1, neutral: true, earth: true }),
    ("1+N", Conductors { lines: 1, neutral: true, earth: false }),
    ("2+PE", Conductors { lines: 2, neutral: false, earth: true }),
];

/// Conductors in words: `3+N+PE`.
pub fn conductor_words(c: Conductors) -> String {
    format!("{}{}{}", c.lines, if c.neutral { "+N" } else { "" }, if c.earth { "+PE" } else { "" })
}

/// Conductors as typed: `3`, `3+PE`, `1+N+PE`.
///
/// # Errors
/// Anything else, with what can be typed.
pub fn read_conductors(text: &str) -> Result<Conductors, crate::CmdError> {
    let wrong =
        || crate::CmdError::refused(format!("{} is no set of conductors. Type 1 to 3, then +N and +PE where there are: 3+N+PE.", text.trim()));
    let mut parts = text.split('+').map(str::trim);
    let lines = parts.next().and_then(|n| n.parse::<u8>().ok()).filter(|n| (1..=3).contains(n)).ok_or_else(wrong)?;
    let mut c = Conductors { lines, neutral: false, earth: false };
    for p in parts {
        let on = match p.to_ascii_uppercase().as_str() {
            "N" => &mut c.neutral,
            "PE" => &mut c.earth,
            _ => return Err(wrong()),
        };
        if std::mem::replace(on, true) {
            return Err(wrong());
        }
    }
    Ok(c)
}

/// The single-line symbols of device `c`, in book order.
pub fn drawn_symbols(doc: &Document, c: DeviceId) -> Vec<DrawnSymbol> {
    let mut all: Vec<DrawnSymbol> =
        doc.single_line_symbols_of(c).into_iter().filter_map(|a| rep_of(doc, a).and_then(|(rid, r)| symbol_of(doc, a, rid, r))).collect();
    if all.len() > 1 {
        let place = |p: PageId| doc.page_order().iter().position(|o| *o == p);
        all.sort_by_key(|s| (place(s.page), s.rep));
    }
    all
}

/// The other picture of what `rep` draws: from a single-line page the device's main symbol or the cable's drawing in the
/// schematic, from the schematic the single-line symbol or line. `None` while there is no other.
pub fn other_picture(doc: &Document, rep: RepresentationId) -> Option<RepresentationId> {
    match doc.representations().get(&rep)?.subject {
        Subject::Aid(a) => match of_aid(doc, a)? {
            SingleLine::Symbol(s) => in_schematic(doc, s.device),
            SingleLine::Line(l) => doc.representations_of(Subject::Cable(l.cable?)).next().map(|(id, _)| id),
            SingleLine::Supply(_) | SingleLine::Way(_) | SingleLine::Busbar(_) => None,
        },
        Subject::Device(c) => drawn_symbols(doc, c).first().map(|s| s.rep),
        Subject::Cable(k) => line_of(doc, k),
        Subject::Wire(_) | Subject::Route(_) => None,
    }
}

/// The first line on a single-line page that stands for cable `k`.
pub fn line_of(doc: &Document, k: CableId) -> Option<RepresentationId> {
    doc.single_lines_of(k).into_iter().find_map(|a| rep_of(doc, a)).map(|(id, _)| id)
}

/// Where a go-to shows `rep`: where its symbol stands, or the middle of its line.
pub(crate) fn place_of(doc: &Document, rep: RepresentationId) -> Option<Pt> {
    let item = *doc.representations().get(&rep)?.items.first()?;
    if let ItemKind::Symbol(s) = &doc.items().get(&item)?.kind {
        return Some(s.placement.origin);
    }
    let path = stored_path(doc, item)?;
    path.get(path.len() / 2).copied()
}

/// Device `c`'s symbol in the schematic that a picture elsewhere goes to.
pub fn in_schematic(doc: &Document, c: DeviceId) -> Option<RepresentationId> {
    crate::symbols::reps::goto(doc, c, None).filter(|r| doc.representations().get(r).is_some_and(|r| r.role.part().is_some()))
}

/// The pages whose single-line drawing `effect` changes, read in `doc`.
pub(crate) fn pages_touched(doc: &Document, effect: &Effect<'_>) -> Vec<PageId> {
    let pages = |aids: Vec<AidId>| aids.into_iter().filter_map(|a| rep_of(doc, a).map(|(_, r)| r.page)).collect::<Vec<_>>();
    match effect {
        Effect::Device { id, .. } | Effect::DeviceDefinition { id, .. } | Effect::Prop { object: ObjectRef::Device(id), .. } => {
            pages(doc.single_line_symbols_of(*id))
        }
        Effect::Cable { id, .. } | Effect::Prop { object: ObjectRef::Cable(id), .. } => pages(doc.single_lines_of(*id)),
        // A symbol or a busbar moved takes its lines along, which are on its own page; what redraws every page redraws these.
        Effect::Aid { .. }
        | Effect::Prop { .. }
        | Effect::Item { .. }
        | Effect::Rep { .. }
        | Effect::ConnectionPoint { .. }
        | Effect::Wire { .. }
        | Effect::Page { .. }
        | Effect::Layer { .. }
        | Effect::Route { .. }
        | Effect::Definition { .. }
        | Effect::Settings { .. }
        | Effect::Version { .. }
        | Effect::Folder { .. }
        | Effect::Style { .. }
        | Effect::Standard { .. }
        | Effect::FieldRule { .. }
        | Effect::CheckChoice
        | Effect::BomOrder
        | Effect::OutputSet
        | Effect::Report
        | Effect::Designation { .. }
        | Effect::Project { .. }
        | Effect::LoosePart { .. }
        | Effect::Enclosure { .. }
        | Effect::PanelItem { .. }
        | Effect::Underlay { .. }
        | Effect::Image { .. }
        | Effect::Attachment { .. }
        | Effect::PlacedImage { .. }
        | Effect::DeviceLink { .. } => Vec::new(),
    }
}

/// The lines that end on one of `aids`.
pub(crate) fn lines_ending_on(doc: &Document, aids: &BTreeSet<AidId>) -> BTreeSet<AidId> {
    aids.iter().flat_map(|a| doc.single_lines_on(*a)).collect()
}
