//! What the report models and the Checks list read of one object, straight from the document: what a device, a loose
//! part, an enclosure, a run or a gland buys, and the row of a wire and a cable. Nothing here is kept: the models
//! gather these for the whole project ([`ReportModels::build_with`]), and the Checks list reads them for the object a
//! change touched (`crate::checks::bought`).

use super::*;
use crate::reports::repeats::Repeat;

/// What device `c` is on the BOM.
pub(crate) struct DeviceRead {
    pub(crate) row: DeviceRow,
    /// Its part lines, then its main part (the nested layout asks whether a main part has lines).
    pub(crate) entries: Vec<Entry>,
    /// A connector's rows, one per half drawn that has a part.
    pub(crate) halves: Option<Vec<BomRow>>,
    /// Nothing is bought for it, and it is not left out on purpose.
    pub(crate) unbought: bool,
    /// A connector with a part for the whole and a part for a half.
    pub(crate) whole_and_halves: bool,
    /// The parts it lists on more than one line.
    pub(crate) twice: Vec<Repeat>,
    /// Its fuses with no insert, and its lines that are fuse inserts.
    pub(crate) fuse_gaps: usize,
    pub(crate) inserts: usize,
}

/// Read device `c`; `None` when it is none and holds no parts.
pub(crate) fn device(doc: &Document, c: DeviceId, cache: &mut BoxCache) -> Option<DeviceRead> {
    // One with no tag (a sub-part taken off its device) is there for the parts it holds only.
    let named = locations::is_device(doc, c);
    let comp = doc.devices().get(&c).filter(|d| named || bom::holds_parts(d))?;
    let location = locations::resolve_with(doc, c, cache);
    let goto =
        crate::symbols::reps::goto(doc, c, None).and_then(|rid| doc.representations().get(&rid).map(|r| (rid, r.page, locations::anchor(doc, r))));
    let row = DeviceRow {
        component: c,
        tag: crate::devices::tags::tag_shown_of(doc, c).unwrap_or_default(),
        description: clean(comp.description.as_ref().map(|t| t.as_str())),
        manufacturer: clean(comp.manufacturer()),
        manufacturer_part_no: clean(comp.manufacturer_part_no()),
        supplier_part_no: clean(comp.supplier_part_no()),
        location,
        function: locations::resolve_function(doc, c),
        user: comp.user.clone(),
        goto,
    };
    // A connector has one BOM row per half, kept apart; a part of its own (both halves under one number) and
    // its part lines, each under its half (`part.<n>.half`), are entries.
    let connector = crate::connectors::connector_of(doc, c).is_some_and(|x| x.mating);
    // A BOM lists what is bought: a half or a main part that names nothing to buy has no row, and the device is a
    // Checks row instead.
    let bought = comp.main.as_deref().is_some_and(ecad_model::objects::parts::PartLine::is_bought);
    let on = bom::main_on_bom(comp);
    let mut unbought = false;
    let mut whole_and_halves = false;
    let mut halves = None;
    if connector {
        let drawn = crate::connectors::bom_halves(doc, c, cache);
        // A connector bought as one part buys both halves; one with no half drawn and no part anywhere buys nothing. A half
        // left out buys nothing on purpose.
        let nothing = |h: &crate::connectors::HalfRow| !h.part.is_bought() && h.part.on_bom != Some(OnBom::LeftOut);
        unbought = (drawn.is_empty() || drawn.iter().any(nothing)) && !bought;
        let rows = connector_rows(drawn, c, named, on);
        whole_and_halves = bought && !rows.is_empty();
        halves = Some(rows);
    }
    let strip = crate::terminal_strips::strip_of(doc, c).is_some();
    if !strip && !connector && !bought {
        unbought = true;
    }
    // One left out buys nothing on purpose, and a collection (a PLC node) is only what is in it.
    let unbought = unbought && named && !comp.device_type.is_collection() && on != OnBom::LeftOut;
    // A strip has one BOM row per terminal type, from the strip model; its
    // part lines are entries like a device's.
    // The part's own words; with none, the device's description, else its symbol's name (worked out here,
    // never stored).
    let said = comp.main.as_deref().and_then(|p| clean(p.description.as_ref().map(|t| t.as_str()))).or_else(|| row.description.clone());
    let symbol = if said.is_none() { crate::devices::tags::symbol_words(doc, c) } else { None };
    let main = comp.main.as_deref().filter(|_| !strip && bought).zip(section_of(on)).map(|(part, section)| Entry {
        role: Some(Role::Main),
        owner: Owner::Device(c),
        line: 0,
        tag: row.tag.clone(),
        spans: Vec::new(),
        location: row.location.value.clone(),
        description: said.clone().or_else(|| symbol.as_ref().map(Sentence::english)),
        worked: symbol.clone(),
        described: part.description.is_some(),
        manufacturer: row.manufacturer.clone(),
        manufacturer_part_no: row.manufacturer_part_no.clone(),
        supplier_part_no: row.supplier_part_no.clone(),
        supplier: clean(comp.supplier()),
        datasheet: clean(part.datasheet()),
        link: clean(part.link()),
        pack_size: part.pack_size.clone(),
        ratings: comp.device_type.rating_parts(),
        qty: main_qty(doc, c, comp, part),
        metres: part.counted_in() == ecad_model::objects::loose_part::ItemUnit::Metres,
        section,
        stock: part.stock_length.filter(|_| part.counted_in() == ecad_model::objects::loose_part::ItemUnit::Metres).map(|q| Qty(q.0)),
        kit: None,
        subs: Vec::new(),
        missing: Vec::new(),
    });
    let Lines { entries, twice, fuse_gaps, inserts } = lines(doc, c, comp, &row, main);
    Some(DeviceRead { row, entries, halves, unbought, whole_and_halves, twice, fuse_gaps, inserts })
}

/// A device's entries, and what its lines say of its fuses and repeats.
struct Lines {
    entries: Vec<Entry>,
    twice: Vec<Repeat>,
    fuse_gaps: usize,
    inserts: usize,
}

/// The entries of device `c` (its main part and part lines), and its fuse coverage.
fn lines(doc: &Document, c: DeviceId, comp: &ecad_model::Device, row: &DeviceRow, main: Option<Entry>) -> Lines {
    let (lines, _) = bom::lines(&crate::reports::accessories::as_keys(&comp.accessories));
    let (tag, location) = (row.tag.clone(), row.location.value.clone());
    // A connector's lines go under a half (`part.<n>.half`, else
    // its first half), with that half's tag and location.
    let halves = crate::connectors::bom_halves(doc, c, &mut BoxCache::default());
    // Sub-items only where `for` can name some or fuses can be uncovered.
    let fuse_terminal_block = crate::terminal_strips::fuse_terminal_block_of(doc, c).is_some();
    let subs = if fuse_terminal_block { bom::Subs::None } else { bom::sub_items(doc, c) };
    let mut covered: BTreeSet<&str> = BTreeSet::new();
    let mut inserts = 0;
    let mut entries = Vec::new();
    for l in &lines {
        let Some(section) = section_of(l.on_bom.unwrap_or(OnBom::Listed)) else { continue };
        let (have, missing): (Vec<String>, Vec<String>) = l.subs.iter().cloned().partition(|s| subs_has(&subs, s));
        covered.extend(l.subs.iter().map(String::as_str));
        inserts += usize::from(l.for_text.is_some() || fuse_terminal_block);
        let half = halves.iter().find(|h| Some(h.side) == l.half).or(halves.first());
        entries.push(Entry {
            role: Some(Role::Accessory(l.part_type.as_ref().and_then(|t| crate::styles::parttype::shown(doc, t)))),
            owner: Owner::Device(c),
            line: l.n,
            tag: half.filter(|_| !tag.is_empty()).map_or_else(|| tag.clone(), |h| h.tag.clone()),
            spans: Vec::new(),
            location: half.map_or_else(|| location.clone(), |h| h.location.value.clone()),
            description: l.description.clone(),
            worked: None,
            described: l.description.is_some(),
            manufacturer: l.manufacturer.clone(),
            manufacturer_part_no: l.manufacturer_part_no.clone(),
            supplier_part_no: l.supplier_part_no.clone(),
            supplier: l.supplier.clone(),
            datasheet: l.datasheet.as_ref().map(ToString::to_string),
            link: l.link.as_ref().map(ToString::to_string),
            pack_size: l.pack_size.clone(),
            ratings: Vec::new(),
            qty: l.qty,
            metres: l.metres,
            section,
            stock: l.stock_length.filter(|_| l.metres),
            kit: l.kit.clone(),
            subs: have,
            missing,
        });
    }
    let gaps = if fuse_terminal_block {
        usize::from(!lines.iter().any(|l| l.for_text.is_none()))
    } else {
        subs.fuses().iter().filter(|f| !covered.contains(f.as_str())).count()
    };
    let sides: Vec<crate::symbols::Side> = halves.iter().map(|h| h.side).collect();
    let twice = crate::reports::repeats::repeats(comp, &sides, main.is_some());
    entries.extend(main);
    Lines { entries, twice, fuse_gaps: gaps, inserts }
}
/// An item's entry, function and location (its own, else the project's). An
/// item is a loose part, read through [`ecad_model::objects::loose_part::Bom`].
pub(crate) fn loose(doc: &Document, id: LoosePartId) -> Vec<Entry> {
    use crate::locations::designations::{Aspect, default_key, designation_of};
    use ecad_model::objects::loose_part::{Bom, ItemUnit};
    let Some(p) = doc.loose_parts().get(&id) else { return Vec::new() };
    // Stored values are entry keys of the project's list; shown by their tags.
    let key = p.location.map(|l| l.hex()).or_else(|| default_key(doc.project(), Aspect::Location));
    let location = key.and_then(|k| designation_of(doc, Aspect::Location, &k));
    let entry = |line: ecad_model::objects::loose_part::BomLine| {
        let section = section_of(line.on_bom.unwrap_or(OnBom::Listed))?;
        Some(Entry {
            role: None,
            owner: Owner::Loose(id),
            line: 0,
            tag: String::new(),
            spans: p.tag.iter().map(ToString::to_string).collect(),
            location: location.clone(),
            described: line.description.is_some(),
            description: clean(line.description),
            worked: None,
            manufacturer: clean(line.manufacturer),
            manufacturer_part_no: clean(line.manufacturer_part_no),
            supplier_part_no: clean(line.supplier_part_no),
            supplier: clean(line.supplier),
            datasheet: clean(p.part.datasheet()),
            link: clean(p.part.link()),
            pack_size: line.pack_size,
            ratings: Vec::new(),
            qty: Qty(line.qty.0),
            metres: line.unit == ItemUnit::Metres,
            section,
            stock: line.stock_length.filter(|_| line.unit == ItemUnit::Metres).map(|q| Qty(q.0)),
            kit: None,
            subs: Vec::new(),
            missing: Vec::new(),
        })
    };
    p.bom_lines().into_iter().filter_map(entry).collect()
}

/// What a panel object buys: its entry, or that nothing is bought for it and it is not left out on purpose.
#[derive(Default)]
pub(crate) struct PanelRead {
    pub(crate) entry: Option<Entry>,
    pub(crate) unbought: bool,
}

/// An enclosure's entry: its own part, one piece, at its location.
pub(crate) fn enclosure(doc: &Document, id: ecad_model::EnclosureId) -> PanelRead {
    use crate::locations::designations::{Aspect, designation_of};
    let Some(e) = doc.enclosures().get(&id) else { return PanelRead::default() };
    if !e.part.is_bought() {
        return PanelRead { entry: None, unbought: e.part.on_bom != Some(OnBom::LeftOut) };
    }
    let location = designation_of(doc, Aspect::Location, &e.location.hex());
    let entry = panel_entry(Owner::Enclosure(id), location, crate::panel::enclosure_description(e), &e.part, Qty::ONE, false);
    PanelRead { entry, unbought: false }
}

/// A rail's or trunking run's entry: its part, in metres of its cut length, at its enclosure's location; a fitted plate's is one
/// piece. Cut-outs and dimensions have none, nor has a busbar, which is on its device's row.
pub(crate) fn panel_item(doc: &Document, id: ecad_model::PanelItemId) -> PanelRead {
    use crate::locations::designations::{Aspect, designation_of};
    let Some(it) = doc.panel_items().get(&id) else { return PanelRead::default() };
    let (Some(description), Some(part)) = (crate::panel::bom_description(&it.kind), crate::panel::run_part(&it.kind)) else {
        return PanelRead::default();
    };
    let length = crate::panel::cut_length(&it.kind);
    // Nothing bought: no row, a Checks row instead.
    if !part.is_bought() {
        return PanelRead { entry: None, unbought: part.on_bom != Some(OnBom::LeftOut) };
    }
    let location = doc.enclosures().get(&it.enclosure).and_then(|e| designation_of(doc, Aspect::Location, &e.location.hex()));
    let qty = length.map_or(Qty::ONE, |mm| drawn_length(mm, part));
    PanelRead { entry: panel_entry(Owner::PanelItem(id), location, description, part, qty, length.is_some()), unbought: false }
}

/// `mm` drawn, in metres of `part`: a cut from a stock length is never written shorter than it is drawn.
fn drawn_length(mm: f64, part: &ecad_model::objects::parts::PartLine) -> Qty {
    if part.stock_length.is_some() { cuts::drawn_cut(mm) } else { Qty(mm.max(0.0).round().min(bom::MAX_QTY_MILLI as f64) as u64) }
}

/// How many or how much of its main part `part` device `c` takes: as typed, but a busbar bought in metres is as long as the devices it
/// lies across, and has no quantity while it lies across none.
fn main_qty(doc: &Document, c: DeviceId, comp: &ecad_model::Device, part: &ecad_model::objects::parts::PartLine) -> Qty {
    let metres = part.counted_in() == ecad_model::objects::loose_part::ItemUnit::Metres;
    if !(metres && matches!(comp.device_type, ecad_model::DeviceType::Busbar(_))) {
        return Qty(part.count().0);
    }
    let span = crate::panel::busbar_place(doc, c).and_then(|(_, it)| crate::panel::busbar_span(doc, it));
    span.map_or(Qty(0), |s| drawn_length(s.length, part))
}

/// The panel objects of enclosure `e` with nothing bought, the enclosure first: each as a Checks row names it
/// (`rail 2 on +CP1`). `items`: the runs on it.
pub(crate) fn panel_unbought(doc: &Document, e: ecad_model::EnclosureId, items: &[ecad_model::PanelItemId]) -> Vec<(Owner, Sentence)> {
    let own = enclosure(doc, e).unbought;
    let runs: Vec<_> = items.iter().filter(|i| panel_item(doc, **i).unbought).collect();
    if !own && runs.is_empty() {
        return Vec::new();
    }
    let tag = doc.enclosures().get(&e).map_or_else(String::new, |enc| crate::panel::checks::code(doc, enc));
    let mut out = Vec::new();
    if own {
        out.push((Owner::Enclosure(e), Sentence::new("{code}'s enclosure").with("code", crate::checks::Fill::own(tag.clone()))));
    }
    if !runs.is_empty() {
        let names: BTreeMap<_, _> = crate::panel::checks::run_names(doc, e).into_iter().collect();
        out.extend(runs.into_iter().filter_map(|id| {
            let run = names.get(id).map(|n| n.lower())?;
            Some((Owner::PanelItem(*id), Sentence::new("{run} on {code}").with("run", run).with("code", crate::checks::Fill::own(tag.clone()))))
        }));
    }
    out
}

/// Every enclosure's runs, in one pass.
pub(crate) fn runs_by_enclosure(doc: &Document) -> BTreeMap<ecad_model::EnclosureId, Vec<ecad_model::PanelItemId>> {
    let mut out: BTreeMap<_, Vec<_>> = doc.enclosures().keys().map(|e| (*e, Vec::new())).collect();
    for (id, it) in doc.panel_items() {
        out.entry(it.enclosure).or_default().push(*id);
    }
    out
}

/// What the gland at each end of cable `k` buys.
pub(crate) struct GlandRead {
    pub(crate) side: crate::cables::Side,
    /// Its size, when its type has no part and is not left out of the BOM (values typed for this one gland, Custom, are
    /// left blank as the person likes).
    pub(crate) unbought: Option<String>,
    part: Option<(ecad_model::StyleRef, ecad_model::objects::parts::PartLine)>,
}

pub(crate) fn glands(doc: &Document, k: CableId) -> impl Iterator<Item = GlandRead> {
    use crate::cables::{Side, glands};
    Side::BOTH.into_iter().filter_map(move |side| {
        let id = glands::at(doc, k, side).and_then(|at| at.gland().cloned())?;
        let part = glands::part(doc, &id);
        if part.is_bought() {
            return Some(GlandRead { side, unbought: None, part: Some((id, part)) });
        }
        let custom = ecad_model::registry::styles::is_custom(doc, &crate::styles::gland::CATALOGUE, &id);
        let asked = !custom && part.on_bom != Some(OnBom::LeftOut);
        asked.then(|| GlandRead { side, unbought: Some(glands::size(doc, &id)), part: None })
    })
}

impl GlandRead {
    /// Its BOM entry on cable `k`, tagged `tag`, at the end's planned location, else where it is `drawn`.
    pub(crate) fn entry(&self, doc: &Document, k: CableId, tag: Option<&str>, drawn: Option<&String>) -> Option<Entry> {
        let (id, part) = self.part.as_ref()?;
        // Its cores land in one place, or it has no location.
        let location = crate::cables::planned(doc, k, self.side, crate::locations::designations::Aspect::Location)
            .or_else(|| drawn.cloned().filter(|l| !l.contains(", ")));
        let spans = vec![tag.unwrap_or("?").to_string()];
        let owner = Owner::Gland(k, self.side);
        panel_entry(owner, location, crate::cables::glands::bom_words(doc, id), part, Qty::ONE, false).map(|e| Entry { spans, ..e })
    }
}

/// Where wire `w` is gone to: the middle of the first segment of its first route in book order.
pub(crate) fn wire_go(doc: &Document, w: WireId, cx: &PageCx) -> Option<(PageId, Pt)> {
    let routes = crate::wires::routes::routes_of_wire(doc, w);
    let r = routes.into_iter().filter_map(|r| doc.routes().get(&r)).min_by_key(|r| cx.pos(r.page))?;
    let (a, b) = (r.points.first()?, r.points.get(1).or(r.points.first())?);
    Some((r.page, Pt::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0)))
}

/// Where cable `k` is gone to: the first of its drawings.
pub(crate) fn cable_go(doc: &Document, k: CableId) -> Option<(PageId, Pt)> {
    doc.representations_of(Subject::Cable(k)).find_map(|(_, r)| {
        let at = r.items.first().and_then(|i| doc.items().get(i)).and_then(|i| match &i.kind {
            ecad_model::ItemKind::Primitive(ecad_model::Primitive::Line { a, .. }) => Some(*a),
            ecad_model::ItemKind::Primitive(ecad_model::Primitive::Polyline { vertices, .. }) => vertices.first().copied(),
            _ => None,
        })?;
        Some((r.page, at))
    })
}

/// The type of cable `k` as the reports name it: its cable type's name, else its own cores when they say the size too
/// (`7G1.5`).
pub(crate) fn cable_kind(doc: &Document, k: CableId, cab: &ecad_model::Cable) -> Option<String> {
    crate::styles::cable::of(doc, k)
        .map(|id| ecad_model::registry::styles::name(doc, &crate::styles::cable::CATALOGUE, &id))
        .or_else(|| cab.offer.as_ref().filter(|o| o.size().is_some()).map(ToString::to_string))
}

/// Cable `k`'s cores: those on wires, in member order, then the stored cores with no wire (spare or on a loose line),
/// and their count against its type.
pub(crate) fn cable_cores(doc: &Document, k: CableId, cab: &ecad_model::Cable) -> (Vec<ecad_model::Core>, crate::cables::cores::CoreCount) {
    let head = |m: &ecad_model::Core| Some(ecad_model::Core { purpose: m.purpose, ..ecad_model::Core::on_wire(m.wire()?, m.label.clone()) });
    let heads: Vec<ecad_model::Core> = cab.cores.iter().filter_map(head).collect();
    let all: Vec<ecad_model::Core> = heads.iter().chain(cab.cores.iter().filter(|m| m.wire().is_none())).cloned().collect();
    let count = crate::cables::cores::count_cores(crate::styles::cable::offer(doc, k), &all);
    (heads, count)
}

/// The entry of something a panel layout draws, of a gland or of a wire type's ferrules; `None` for one left out of the BOM.
pub(super) fn panel_entry(
    owner: Owner, location: Option<String>, words: Sentence, part: &ecad_model::objects::parts::PartLine, qty: Qty, metres: bool,
) -> Option<Entry> {
    // What somebody cuts or uses up; an enclosure, a gland and a fitted plate are neither.
    let place = if metres || matches!(owner, Owner::Ferrules(_)) { OnBom::Consumables } else { OnBom::Listed };
    let section = section_of(part.on_bom.unwrap_or(place))?;
    let own = clean(part.description.as_ref().map(|t| t.as_str()));
    Some(Entry {
        role: None,
        owner,
        line: 0,
        tag: String::new(),
        spans: Vec::new(),
        location,
        // Its part's own words win over the words worked out from its size or profile.
        description: own.clone().or_else(|| Some(words.english())),
        worked: own.is_none().then_some(words),
        described: part.description.is_some(),
        manufacturer: clean(part.manufacturer()),
        manufacturer_part_no: clean(part.manufacturer_part_no()),
        supplier_part_no: clean(part.supplier_part_no()),
        supplier: clean(part.supplier()),
        datasheet: clean(part.datasheet()),
        link: clean(part.link()),
        pack_size: part.pack_size.clone(),
        ratings: Vec::new(),
        qty,
        metres,
        section,
        stock: part.stock_length.filter(|_| metres).map(|q| Qty(q.0)),
        kit: None,
        subs: Vec::new(),
        missing: Vec::new(),
    })
}
