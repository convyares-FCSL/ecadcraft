//! Every part typed anywhere in a project is on the BOM once with the right quantity, or a Checks row names it as left
//! out. Random projects with parts in every place one can be typed are edited at random; after every edit the BOM is
//! compared with a slow, plain count of the document and with one built from scratch.
//!
//! At length: `BOUGHT_ONCE_SEEDS=0..2000 cargo test -p ecad-engine bought_once -- --ignored`.

use std::collections::{BTreeMap, BTreeSet};

use ecad_electrical::checks::{Check, Kind, Object};
use ecad_electrical::defaults::bom::WiresOnBom;
use ecad_electrical::pages::laid_out::ReportPages;
use ecad_electrical::reports::kept::{ReportModels, Split};
use ecad_electrical::reports::supply::Supply;
use ecad_electrical::reports::{Agreed, BomRow, BomView, Group};
use ecad_electrical::symbols::Side;
use ecad_electrical::terminal_strips::strip_model::Strips;
use ecad_electrical::terminal_strips::{parts, terminal_blocks};
use ecad_electrical::{connectors, locations, panel};
use ecad_model::objects::bom::Section;
use ecad_model::objects::devices::{Protection, StripPart};
use ecad_model::objects::loose_part::ItemUnit;
use ecad_model::objects::parts::{Half, OnBom, PartLine};
use ecad_model::{CableId, DeviceId, DeviceType, Document, End, LoosePartId, PanelItemId, WireId};
use serde_json::{Value, json};

use crate::common::H;

// ------------------------------------------------------------------------------------------------ the plain count

/// What a quantity counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Counts {
    Each,
    Metres,
    /// Whole pieces of one length, in thousandths of a metre.
    Stock(u64),
}

/// One thing to buy, as the document says it: `least` to `most` thousandths (they differ only for jumper bars cut from
/// longer ones, where how the pieces share a bar is the terminals' own test).
#[derive(Debug, Clone)]
struct Need {
    whose: String,
    /// The tag its row shows, when it has one.
    tag: Option<String>,
    at: Option<String>,
    manufacturer: String,
    manufacturer_part_no: String,
    supplier: Option<String>,
    supplier_part_no: Option<String>,
    counts: Counts,
    section: Section,
    /// Of a stock length: the cuts made from it, in thousandths of a metre.
    cuts: Vec<u64>,
    least: u64,
    most: u64,
}

/// What the document says to buy, and what it names with nothing to buy: the object a Checks row must point at, or
/// `None` for a strip's parts, which Checks counts together.
#[derive(Default)]
struct Count {
    needs: Vec<Need>,
    left_out: Vec<(String, Option<Object>)>,
    /// The strips with more terminals of a type than they offer: those take another type's spares.
    over_offer: Vec<String>,
    /// The connectors with a part of their own beside a part of a half: Checks says they may be bought twice.
    whole_and_halves: Vec<DeviceId>,
}

fn low(v: Option<&str>) -> String {
    v.unwrap_or_default().trim().to_lowercase()
}

impl Count {
    fn buy(&mut self, whose: String, tag: Option<String>, at: Option<String>, line: &PartLine, qty: u64) {
        self.buy_times(whose, tag, at, line, qty, 1);
    }

    /// `each` of a part, `times` over: of a stock length, that many cuts. One ticked off the BOM is not bought.
    fn buy_times(&mut self, whose: String, tag: Option<String>, at: Option<String>, line: &PartLine, each: u64, times: usize) {
        let section = match line.on_bom {
            Some(OnBom::LeftOut) => return,
            Some(OnBom::Consumables) => Section::Consumables,
            Some(OnBom::Listed) | None => Section::Parts,
        };
        let counts = match (line.counted_in(), line.stock_length) {
            (ItemUnit::Metres, Some(l)) => Counts::Stock(l.0),
            (ItemUnit::Metres, None) => Counts::Metres,
            (ItemUnit::Each, _) => Counts::Each,
        };
        let (cuts, qty) = match counts {
            // How many pieces is said for all the cuts of a part together.
            Counts::Stock(_) => (vec![each; times], 0),
            _ => (Vec::new(), each * times as u64),
        };
        self.needs.push(Need {
            whose,
            tag,
            at,
            manufacturer: low(line.manufacturer()),
            manufacturer_part_no: low(line.manufacturer_part_no()),
            supplier: line.supplier().map(str::to_string),
            supplier_part_no: line.supplier_part_no().map(str::to_string),
            counts,
            section,
            cuts,
            least: qty,
            most: qty,
        });
    }
}

fn pieces(n: usize) -> u64 {
    n as u64 * 1000
}

/// The plain count of `doc`: every place a part can be typed, one after the other.
fn count(doc: &Document, plans: &Strips) -> Count {
    let mut out = Count::default();
    for c in doc.devices().keys() {
        device(doc, plans, *c, &mut out);
    }
    for (id, p) in doc.loose_parts() {
        let at = p.location.or(doc.project().location).and_then(|l| code(doc, &l));
        out.buy(format!("item {}", id.hex()), None, at, &p.part, p.part.count().0);
    }
    for (id, e) in doc.enclosures() {
        match e.part.is_bought() {
            true => out.buy(format!("enclosure {}", id.hex()), None, code(doc, &e.location), &e.part, 1000),
            false if e.part.on_bom == Some(OnBom::LeftOut) => {}
            false => out.left_out.push((format!("enclosure {}", id.hex()), Some(Object::Enclosure(*id)))),
        }
    }
    for (id, it) in doc.panel_items() {
        let Some(part) = panel::run_part(&it.kind) else { continue };
        let at = doc.enclosures().get(&it.enclosure).and_then(|e| code(doc, &e.location));
        match (part.is_bought(), panel::cut_length(&it.kind)) {
            (true, Some(mm)) => {
                // A run is a consumable by what it is; a cut is never shorter than it is drawn.
                let on_bom = Some(part.on_bom.unwrap_or(OnBom::Consumables));
                let metres = PartLine { unit: Some(ItemUnit::Metres), on_bom, ..part.clone() };
                let length = if part.stock_length.is_some() { mm.ceil() } else { mm.round() };
                out.buy(format!("run {}", id.hex()), None, at, &metres, length as u64);
            }
            // A fitted plate is one piece.
            (true, None) if it.is_fitted_plate() => out.buy(format!("fitted plate {}", id.hex()), None, at, part, 1000),
            (false, _) if part.on_bom == Some(OnBom::LeftOut) => {}
            _ => out.left_out.push((format!("run {}", id.hex()), Some(Object::PanelItem(*id)))),
        }
    }
    ferrules(doc, &mut out);
    out
}

/// The ferrule of each wire's size in its type, one at each end on a device, at no location; none for a core or a busbar's run. A size
/// that names none is asked for nothing.
fn ferrules(doc: &Document, out: &mut Count) {
    use ecad_model::{StyleCatalogue, StyleLayer};
    for (w, wire) in doc.wires() {
        if wire.busbar.is_some() || !doc.cables_of(*w).is_empty() {
            continue;
        }
        let record = |id| ecad_model::registry::styles::record(doc, StyleLayer::Project, StyleCatalogue::Wire, id);
        let of_size = |r: &ecad_model::StyleRecord| r.body.wire()?.sizes.line(wire.size?)?.ferrule.clone();
        let named = wire.wire_type.as_ref().and_then(record).and_then(of_size);
        let Some(part) = named.filter(PartLine::is_bought) else { continue };
        let ends = [End::A, End::B].into_iter().filter(|e| doc.connection_points()[&wire.end(*e)].device().is_some()).count();
        out.buy_times(format!("ferrules of wire {}", w.hex()), None, None, &PartLine { on_bom: Some(OnBom::Consumables), ..part }, 1000, ends);
    }
}

fn code(doc: &Document, l: &ecad_model::LocationId) -> Option<String> {
    doc.project().locations.iter().find(|x| x.id == *l).map(|x| x.tag.to_string())
}

fn device(doc: &Document, plans: &Strips, c: DeviceId, out: &mut Count) {
    // One with no tag (a sub-part taken off its device) buys what is typed on it, under no tag, and is asked for nothing.
    let (first_need, left_out, over_offer) = (out.needs.len(), out.left_out.len(), out.over_offer.len());
    parts_of(doc, plans, c, out);
    if !locations::is_device(doc, c) {
        out.needs[first_need..].iter_mut().for_each(|n| n.tag = None);
        out.left_out.truncate(left_out);
        out.over_offer.truncate(over_offer);
    }
}

fn parts_of(doc: &Document, plans: &Strips, c: DeviceId, out: &mut Count) {
    let d = &doc.devices()[&c];
    let tag = ecad_electrical::devices::tags::tag_words(doc, c);
    let at = locations::resolve(doc, c).value;
    let main = d.main.as_deref().filter(|m| m.is_bought());
    // Where the BOM lists it is ticked once, for a connector and both its halves. One ticked off buys nothing itself, nor
    // its halves, and is asked for nothing.
    let on_bom = d.main.as_deref().and_then(|m| m.on_bom);
    let off = on_bom == Some(OnBom::LeftOut);
    let mut halves: Vec<Side> = Vec::new();
    match &d.device_type {
        DeviceType::TerminalStrip(_) => strip(doc, plans, c, &tag, &at, out),
        DeviceType::Connector(x) if connectors::connector_of(doc, c).is_some_and(|x| x.mating) => {
            let drawn = |s: &Side| connectors::half_goto(doc, c, *s).is_some();
            let mut bare = false;
            for side in [Side::Socket, Side::Plug] {
                let half = x.half(side == Side::Plug);
                let part = PartLine { on_bom: half.on_bom.or(on_bom), ..half.clone() };
                let tag = connectors::half_tag(doc, c, side);
                // Of a connector drawn as one half, the other is what it plugs into: bought only when it has a part.
                if part.is_bought() {
                    halves.push(side);
                    // A half that says where it is listed is there, whatever its connector says.
                    if off && half.on_bom.is_none() {
                        continue;
                    }
                    out.buy(tag.clone(), Some(tag), locations::half_location(doc, c, side).value, &part, part.count().0);
                } else if drawn(&side) {
                    halves.push(side);
                    bare |= half.on_bom != Some(OnBom::LeftOut);
                }
            }
            // Left out, neither is bought.
            if !off && main.is_some() && [&x.socket, &x.plug].iter().any(|h| h.is_bought()) {
                out.whole_and_halves.push(c);
            }
            // A line that names no half goes with one that is drawn.
            halves.sort_by_key(|s| !drawn(s));
            match main {
                Some(m) => out.buy(tag.clone(), Some(tag.clone()), at.clone(), m, m.count().0),
                None if !off && (bare || halves.is_empty()) => out.left_out.push((tag.clone(), Some(Object::Device(c)))),
                None => {}
            }
        }
        _ => match main {
            // A busbar bought in metres is as long as the devices it lies across, and has no quantity while it lies across none.
            // It is a consumable by what it is.
            Some(m) if matches!(d.device_type, DeviceType::Busbar(_)) => {
                let m = &PartLine { on_bom: Some(m.on_bom.unwrap_or(OnBom::Consumables)), ..m.clone() };
                let laid = doc.panel_items().values().find(|it| it.busbar() == Some(c));
                let length = laid.and_then(|it| panel::busbar_span(doc, it)).map(|s| s.length);
                let mm = length.map_or(0.0, |mm| if m.stock_length.is_some() { mm.ceil() } else { mm.round() });
                let qty = if m.counted_in() == ItemUnit::Metres { mm as u64 } else { m.count().0 };
                let bought = out.needs.len();
                out.buy(tag.clone(), Some(tag.clone()), at.clone(), m, qty);
                // On no panel there is nothing to cut yet.
                if let (0, Some(n)) = (qty, out.needs.get_mut(bought)) {
                    n.cuts.clear();
                }
            }
            Some(m) => out.buy(tag.clone(), Some(tag.clone()), at.clone(), m, m.count().0),
            None if off => {}
            // A PLC node is only its slots: it is nothing to buy, and `judge` asks that no row says it is.
            None if d.device_type.is_collection() => {}
            None => out.left_out.push((tag.clone(), Some(Object::Device(c)))),
        },
    }
    // Its further lines, each for the whole device or for each sub-item it names that the device has.
    let subs: BTreeSet<String> = match &d.device_type {
        DeviceType::TerminalStrip(_) => terminal_blocks::positions(doc, c).into_iter().map(|p| p.label).collect(),
        DeviceType::Protection(Protection::FuseBank(b)) => (1..=b.ways).map(|n| n.to_string()).collect(),
        _ => BTreeSet::new(),
    };
    for (i, a) in d.accessories.iter().enumerate() {
        let whose = format!("{tag} line {}", i + 1);
        let named: BTreeSet<&str> = a.applies_to.iter().map(|s| s.as_str()).collect();
        let have = named.iter().filter(|n| subs.contains(**n)).count();
        // Left out on purpose, it is asked about no more.
        if have < named.len() && a.line.on_bom != Some(OnBom::LeftOut) {
            out.left_out.push((format!("{whose}, for {named:?}"), Some(Object::Device(c))));
        }
        let times = if named.is_empty() { 1 } else { have };
        let side = a.half.map(|h| if h == Half::Plug { Side::Plug } else { Side::Socket }).filter(|s| halves.contains(s)).or(halves.first().copied());
        let (tag, at) = match side {
            Some(s) => (connectors::half_tag(doc, c, s), locations::half_location(doc, c, s).value),
            None => (tag.clone(), at.clone()),
        };
        out.buy_times(whose, (named.is_empty()).then_some(tag), at, &a.line, a.line.count().0, times);
    }
}

/// A strip: its terminals by type, what is placed between them, its markers and its jumper bars.
fn strip(doc: &Document, plans: &Strips, c: DeviceId, tag: &str, at: &Option<String>, out: &mut Count) {
    use parts::Slot;
    let DeviceType::TerminalStrip(s) = &doc.devices()[&c].device_type else { return };
    let drawn = terminal_blocks::positions(doc, c);
    // The offer names what is bought, more where more are drawn.
    let offered = ecad_electrical::terminal_strips::offer_of(doc, c);
    let of = |t: &terminal_blocks::BlockType| (offered.as_ref().map_or(0, |o| o.of(t) as usize), drawn.iter().filter(|p| p.ty.key == t.key).count());
    // One type drawn beyond the offer takes another's spare positions, and Checks says so.
    let over = offered.is_some() && terminal_blocks::TYPES.iter().map(of).any(|(offered, drawn)| drawn > offered);
    if over {
        out.over_offer.push(tag.to_string());
    }
    let mut buy = |what: String, line: PartLine, least: usize, most: usize| {
        if most == 0 {
            return;
        }
        // Each terminal, accessory, slot or bar takes as many of the part as its line says.
        let each = line.count().0;
        let line = PartLine { qty: None, ..line };
        if line.is_bought() {
            let before = out.needs.len();
            out.buy(format!("{tag} {what}"), Some(tag.to_string()), at.clone(), &line, each * least as u64);
            if let Some(n) = out.needs.get_mut(before) {
                n.most = each * most as u64;
            }
        } else if line.on_bom != Some(OnBom::LeftOut) {
            out.left_out.push((format!("{tag} {what}"), None));
        }
    };
    for t in terminal_blocks::TYPES.iter() {
        let (offered, drawn) = of(t);
        let most = offered.max(drawn);
        buy(format!("{:?}", t.key), parts::resolved(doc, c, &Slot::Type(t)), if over { drawn } else { most }, most);
    }
    // Its positions in the plan's order, drawn and spare, with their levels; `true` for PE.
    let mut positions: Vec<(&str, BTreeSet<u32>, bool)> = Vec::new();
    for r in plans.strips.get(&c).into_iter().flat_map(|s| &s.rows) {
        match positions.last_mut() {
            Some(p) if p.0 == r.label => {
                p.1.insert(r.level);
                p.2 = r.pe;
            }
            _ => positions.push((&r.label, [r.level].into(), r.pe)),
        }
    }
    let place = |l: &str| positions.iter().position(|p| p.0 == l);
    let pe = |l: Option<&str>| l.and_then(place).is_some_and(|i| positions[i].2);
    let mut gaps: BTreeMap<StripPart, usize> = BTreeMap::new();
    // An accessory stands after the terminal block before it on the rail.
    let mut after = None;
    for item in &s.items {
        if let Some(b) = item.as_block() {
            after = Some(b.label.as_str());
        }
        if let Some(a) = item.as_accessory() {
            let own = StripPart::of_gap(&a.item, pe(after));
            // The PE end plate only where one is chosen by number.
            let one = if parts::resolved(doc, c, &Slot::Part(own.clone())).manufacturer_part_no().is_some() {
                own
            } else {
                StripPart::of_gap(&a.item, false)
            };
            *gaps.entry(one).or_default() += 1;
        }
    }
    for (p, n) in gaps {
        buy(format!("{p:?}"), parts::resolved(doc, c, &Slot::Part(p)), n, n);
    }
    let marked = s.blocks().filter(|(_, b)| b.marker).filter_map(|(_, b)| place(b.label.as_str())).map(|i| positions[i].1.len()).sum::<usize>();
    let slot = s.marker_card.or(doc.settings().strips.marker_card).map_or(1, |n| n.max(1) as usize);
    buy("markers".into(), parts::resolved(doc, c, &Slot::Part(StripPart::Marker)), marked.div_ceil(slot), marked.div_ceil(slot));
    // The bars, per part: at least their positions end to end, at most each cut from bars of its own.
    let bar = s.bar_length.or(doc.settings().strips.bar_length).unwrap_or(10) as usize;
    for (n, j) in &s.jumper_bars {
        // Checks names a bar whose terminals are gone.
        if !s.blocks().any(|(i, b)| j.ends.iter().any(|e| e.item == i) && place(b.label.as_str()).is_some()) {
            continue;
        }
        let line = parts::resolved(doc, c, &Slot::Jumper(*n));
        buy(format!("jumper bar {n}"), line, 0, positions.len().div_ceil(bar).max(1));
    }
}

// ------------------------------------------------------------------------------------------------ the comparison

/// Where it is listed (its location and section), its part and what its quantity counts.
type Key = (Option<Option<String>>, String, String, Counts, Section);

fn key(at: Option<Option<String>>, manufacturer: &str, pn: &str, counts: Counts, section: Section) -> Key {
    (at, manufacturer.to_string(), pn.to_string(), counts, section)
}

fn row_counts(r: &BomRow) -> Counts {
    match (&r.stock, r.metres) {
        (Some(s), _) => Counts::Stock(s.length.0),
        (None, true) => Counts::Metres,
        (None, false) => Counts::Each,
    }
}

/// The pieces bought for the cuts of row `r` give every one of them, the saw's loss between two included; a cut longer
/// than a piece has pieces of its own that cover it.
fn enough_pieces(r: &BomRow) -> Result<(), String> {
    let Some(s) = &r.stock else { return Ok(()) };
    let mut plan = s.plan();
    if r.qty.0 != pieces(plan.len()) {
        return Err(format!("{} pieces listed, {} planned: {r:?}", r.qty, plan.len()));
    }
    let length = s.length.0 * 1000;
    let mut planned: Vec<_> = plan.iter().flatten().copied().collect();
    planned.sort_by(|a, b| b.cmp(a));
    let too_long = plan.iter().flatten().filter(|c| c.0 * 1000 > length).map(|c| (c.0 * 1000).div_ceil(length) - 1).sum::<u64>();
    let empty = plan.iter().filter(|p| p.is_empty()).count() as u64;
    plan.retain(|p| p.iter().all(|c| c.0 * 1000 <= length));
    let fits = plan.iter().all(|p| p.iter().map(|c| c.0 * 1000).sum::<u64>() + u64::from(s.saw) * p.len().saturating_sub(1) as u64 <= length);
    if planned != s.cuts || !fits || empty != too_long {
        return Err(format!("the pieces do not give the cuts: {r:?}, planned {plan:?}"));
    }
    Ok(())
}

/// `rows` against what is needed: every part's quantity, at each location when `by_location`; every tag on a row of its
/// part; no supplier or supplier part number that is another entry's.
fn compare(what: &str, rows: &[BomRow], c: &Count, by_location: bool) -> Result<(), String> {
    let at = |a: &Option<String>| by_location.then(|| a.clone());
    let mut listed: BTreeMap<Key, u64> = BTreeMap::new();
    let mut cut: BTreeMap<Key, Vec<u64>> = BTreeMap::new();
    for r in rows {
        enough_pieces(r).map_err(|e| format!("{what}: {e}"))?;
        let k = key(at(&r.location), &low(r.manufacturer.as_deref()), &low(r.manufacturer_part_no.as_deref()), row_counts(r), r.section);
        if let Some(s) = &r.stock {
            cut.entry(k.clone()).or_default().extend(s.cuts.iter().map(|c| c.0));
        }
        *listed.entry(k).or_default() += r.qty.0;
    }
    let mut wanted: BTreeMap<Key, (u64, u64, Vec<&str>)> = BTreeMap::new();
    let mut to_cut: BTreeMap<Key, Vec<u64>> = BTreeMap::new();
    for n in &c.needs {
        let k = key(at(&n.at), &n.manufacturer, &n.manufacturer_part_no, n.counts, n.section);
        if let Counts::Stock(_) = n.counts {
            to_cut.entry(k.clone()).or_default().extend(&n.cuts);
        }
        let w = wanted.entry(k).or_default();
        w.0 += n.least;
        w.1 += n.most;
        w.2.push(&n.whose);
    }
    for v in cut.values_mut().chain(to_cut.values_mut()) {
        v.sort_unstable();
    }
    cut.retain(|_, v| !v.is_empty());
    to_cut.retain(|_, v| !v.is_empty());
    if cut != to_cut {
        return Err(format!("{what}: the cuts listed are {cut:?}, those needed {to_cut:?}"));
    }
    // At least the cuts end to end, at most each from pieces of its own.
    for (k, cuts) in &to_cut {
        if let (Counts::Stock(length), Some(w)) = (k.3, wanted.get_mut(k)) {
            w.0 = cuts.iter().sum::<u64>().div_ceil(length) * 1000;
            w.1 = cuts.iter().map(|c| c.div_ceil(length)).sum::<u64>() * 1000;
        }
    }
    let both: BTreeSet<&Key> = listed.keys().chain(wanted.keys()).collect();
    for k in both {
        let got = listed.get(k).copied();
        let (least, most, whose) = wanted.get(k).cloned().unwrap_or_default();
        if got.is_none() && most > 0 || got.is_some_and(|q| q < least || q > most) {
            let near: Vec<String> = rows
                .iter()
                .filter(|r| low(r.manufacturer.as_deref()) == k.1 && low(r.manufacturer_part_no.as_deref()) == k.2)
                .map(|r| format!("{} of {:?} {:?} {:?} at {:?}", r.qty, r.description, r.tags, r.supplier, r.location))
                .collect();
            let same: Vec<_> = wanted.iter().filter(|(w, _)| w.1 == k.1 && w.2 == k.2).collect();
            return Err(format!(
                "{what}: {k:?} is listed {got:?} thousandths, {least} to {most} wanted for {whose:?}; rows: {near:?}; wanted of that part: {same:?}"
            ));
        }
    }
    for n in &c.needs {
        let mine = |r: &&BomRow| {
            (!by_location || r.location == n.at)
                && low(r.manufacturer.as_deref()) == n.manufacturer
                && low(r.manufacturer_part_no.as_deref()) == n.manufacturer_part_no
                && row_counts(r) == n.counts
                && r.section == n.section
        };
        // A nested line shows no tag of its own: it is under its device's row.
        let tagged = |r: &&BomRow| n.tag.as_ref().is_none_or(|t| r.tags.contains(t) || r.line.is_some());
        let says = |shown: &Option<Agreed>, own: &Option<String>| match shown {
            None => own.is_none(),
            Some(Agreed::All(v)) => own.as_ref() == Some(v),
            Some(Agreed::Differ(_)) => true,
        };
        if (n.most > 0 && n.least > 0 || !n.cuts.is_empty())
            && !rows.iter().filter(mine).filter(tagged).any(|r| says(&r.supplier, &n.supplier) && says(&r.article, &n.supplier_part_no))
        {
            return Err(format!("{what}: no row of {} names its tag, supplier and supplier part number: {n:?}", n.whose));
        }
    }
    Ok(())
}

/// The BOM as printed and written: a Qty cell reads back as its row's quantity, and no row is dropped on the way.
fn written(doc: &Document, pages: &ReportPages) -> Result<(), String> {
    let o = &pages.rows;
    for g in [Group::Location, Group::Part] {
        let rows = o.bom_with(g, false);
        for csv in [false, true] {
            let t = o.bom_table_with(g, BomView { article: true, ratings: Vec::new(), nested: false, ..o.view.clone() }, csv);
            let at = t.headers.iter().position(|h| *h == "Qty").ok_or("no Qty column")?;
            let cells: Vec<String> = t.rows.iter().map(|r| r[at].text.clone()).collect();
            let own: Vec<String> = rows.iter().map(|r| if csv && !r.no_qty() { r.qty.to_string() } else { r.qty_text() }).collect();
            if cells != own {
                return Err(format!("{g:?} csv {csv}: {cells:?} is written for {own:?}"));
            }
        }
    }
    let Some(page) = doc.page_order().iter().find(|p| doc.pages()[*p].kind.report() == Some(ecad_model::objects::report::PARTS_LIST)) else {
        return Ok(());
    };
    let laid = ecad_electrical::pages::generated::Laid::of(doc, *page, ecad_model::GenKind::Report, Some(pages));
    let at = laid.cols.iter().position(|(n, _)| n == "Qty").ok_or("no Qty column on the page")?;
    let mut printed: Vec<String> =
        laid.rows.iter().filter(|r| !r.heading && !r.marks.header).filter_map(|r| r.cells.get(at)).filter(|t| !t.is_empty()).cloned().collect();
    let mut own: Vec<String> = o.bom(Group::Location).iter().map(BomRow::qty_text).filter(|t| !t.is_empty()).collect();
    printed.sort();
    own.sort();
    if printed != own { Err(format!("the page prints {printed:?} for {own:?}")) } else { Ok(()) }
}

/// The kept BOM and Checks rows equal ones built from scratch.
fn as_built(o: &ReportModels, built: &ReportModels) -> Result<(), String> {
    for g in [Group::Location, Group::Part] {
        for nested in [false, true] {
            let (a, b) = (o.bom_with(g, nested), built.bom_with(g, nested));
            if a != b {
                let odd = |x: &[BomRow], y: &[BomRow]| x.iter().filter(|r| !y.contains(r)).cloned().collect::<Vec<_>>();
                return Err(format!("{g:?} nested {nested}: kept {:#?}\nbuilt {:#?}", odd(&a, &b), odd(&b, &a)));
            }
        }
        if o.bom_count(g) != o.bom_with(g, o.view.nested).len() {
            return Err(format!("{g:?}: {} rows counted, {} listed", o.bom_count(g), o.bom_with(g, o.view.nested).len()));
        }
    }
    Ok(())
}

/// Everything the review asks of one state of the project.
fn judge(h: &mut H) -> Result<(), String> {
    let (doc, kept_pages, built, checks) = h.cfg(|p| {
        let kept = p.reports_with_pages().clone();
        let checks: Vec<Check> = p.checks().rows().cloned().collect();
        let doc = p.ledger.document().clone();
        let built = ReportModels::build(&doc);
        (doc, kept, built, checks)
    });
    let kept = &kept_pages.rows;
    as_built(kept, &built)?;
    h.checks_as_built("bought once");
    let c = count(&doc, &built.strips);
    let parts = |v: Vec<BomRow>| -> Vec<BomRow> { v.into_iter().filter(|r| r.section != Section::WiresAndCables).collect() };
    compare("by location", &parts(kept.bom_with(Group::Location, false)), &c, true)?;
    compare("by location, nested", &parts(kept.bom_with(Group::Location, true)), &c, true)?;
    compare("by part", &parts(kept.bom_with(Group::Part, false)), &c, false)?;
    for by in [Split::Function, Split::DeviceType, Split::Supplier] {
        compare("on the page", &parts(kept.parts_by(&doc, by).into_iter().map(|(_, r)| r).collect()), &c, false)?;
    }
    written(&doc, &kept_pages)?;
    wire_metres(&doc, kept)?;
    for strip in &c.over_offer {
        if !checks.iter().any(|x| x.kind == Kind::TooManyTerminalBlocks && x.said.english().contains(strip)) {
            return Err(format!("{strip} has more of a type than it offers and no Checks row says so"));
        }
    }
    let twice: Vec<Object> = checks.iter().filter(|x| x.kind == Kind::ConnectorPartTwice).map(|x| x.object).collect();
    if twice.len() != c.whole_and_halves.len() || !c.whole_and_halves.iter().all(|d| twice.contains(&Object::Device(*d))) {
        return Err(format!("Checks says {twice:?} may be bought twice, wanted {:?}", c.whole_and_halves));
    }
    for (n, _) in doc.devices().iter().filter(|(_, d)| d.device_type.is_collection()) {
        if checks.iter().any(|x| x.kind == Kind::NoPart && x.object == Object::Device(*n)) {
            return Err(format!("the PLC node {} is asked for a part", n.hex()));
        }
    }
    for (who, object) in &c.left_out {
        let named = match object {
            Some(o) => checks.iter().any(|x| x.object == *o && matches!(x.kind, Kind::NoPart | Kind::PartForMissing | Kind::BusbarOffRail)),
            None => checks.iter().any(|x| x.kind == Kind::RequiredBlank && x.said.english().contains("strip")),
        };
        if !named {
            return Err(format!("{who} is left out and no Checks row says so"));
        }
    }
    Ok(())
}

/// The wire by the metre, when the BOM lists it: per part number, colour and size, each wire that is no cable's core and no
/// busbar's run at its type's allowance (none has a length typed), up to the next half metre.
fn wire_metres(doc: &Document, o: &ReportModels) -> Result<(), String> {
    let mut want: BTreeMap<String, (f64, usize)> = BTreeMap::new();
    let wire = || o.wires_and_cables().into_iter().filter(|r| matches!(r.supply, Some(Supply::Wire { .. })));
    if o.view.setup.wires == WiresOnBom::Out {
        return if wire().next().is_some() { Err("wire is listed, and the setup leaves it out".into()) } else { Ok(()) };
    }
    for (w, wire) in doc.wires() {
        if wire.busbar.is_some() || !doc.cables_of(*w).is_empty() {
            continue;
        }
        let Some(ty) = &wire.wire_type else { continue };
        let Some(line) = wire.size.and_then(|s| ecad_electrical::styles::wire::size_line(doc, ty, s)) else { continue };
        let f = |k: &str| {
            ecad_model::registry::styles::field_of(doc, &ecad_electrical::styles::wire::CATALOGUE, ty, k, None)
                .map(|r| (r.text().to_string(), r.number()))
        };
        let of_colour = line.colours.iter().find(|c| Some(&c.colours) == wire.colours.as_ref()).and_then(|c| c.manufacturer_part_no.as_ref());
        let Some(pn) = of_colour.map(ToString::to_string) else { continue };
        let e = want.entry(pn).or_default();
        e.0 += f("allowance").map_or(0.0, |x| x.1);
        e.1 += 1;
    }
    for (pn, (metres, n)) in &want {
        let rows: Vec<BomRow> = wire().filter(|r| r.manufacturer_part_no.as_ref() == Some(pn)).collect();
        let got = rows.iter().map(|r| r.qty.0 as f64 / 1000.0).sum::<f64>();
        // Rounded up to 0.5 m per colour and size.
        if got < *metres - 1e-6 || got > metres + 0.5 * rows.len() as f64 {
            return Err(format!("{n} wires of {pn} need {metres} m, {got} m listed"));
        }
    }
    match wire().find(|r| !want.contains_key(r.manufacturer_part_no.as_deref().unwrap_or_default())) {
        Some(r) => Err(format!("no wire is of {r:?}")),
        None => Ok(()),
    }
}

// ------------------------------------------------------------------------------------------------ the random project

/// The sizes the wire types are made in.
const WIRE_SIZES: [&str; 2] = ["0.75", "1"];

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    fn one<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[self.below(v.len())]
    }
    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
}

impl Rng {
    /// `manufacturer`, `manufacturer_part_no`, `supplier`, `supplier_part_no` and `description` at random, as most commands take them.
    fn fields(&mut self) -> Value {
        let mut v = json!({});
        for (k, from) in [
            ("manufacturer", &MAKERS[..]),
            ("manufacturer_part_no", &NUMBERS[..]),
            ("supplier", &SUPPLIERS[..]),
            ("supplier_part_no", &CODES[..]),
            ("description", &WORDS[..]),
        ] {
            if self.chance(60) {
                v[k] = some(self, from);
            }
        }
        v
    }

    /// [`Rng::fields`] with a quantity, a unit and a pack.
    fn line(&mut self) -> Value {
        let mut v = self.fields();
        match self.below(5) {
            0 => v["qty"] = json!(1 + self.below(4)),
            1 => {
                v["unit"] = json!("m");
                v["qty"] = json!(self.one(&["1.25", "0.4", "2.6"]));
                if self.chance(60) {
                    v["stock_length"] = json!(self.one(&["1", "2"]));
                }
            }
            2 => {
                v["pack_size"] = json!(10);
                v["qty"] = json!(2);
            }
            3 => v["pack_size"] = json!(25),
            _ => {}
        }
        self.tick(&mut v);
        v
    }

    /// Where the BOM lists it: chosen, or left alone.
    fn tick(&mut self, v: &mut Value) {
        if self.chance(30) {
            v["on_bom"] = json!(self.one(&["listed", "consumables", "consumables", "left_out"]));
        }
    }

    /// A drawn run's tick and stock length.
    fn cut_from(&mut self, v: &mut Value) {
        self.tick(v);
        if self.chance(50) {
            v["stock_length"] = self.one(&[json!("0.2"), json!("1"), json!("2"), Value::Null]).clone();
        }
    }
}

const LOCATIONS: [&str; 4] = ["+CP1", "+CP2", "+FIELD", "+JB1"];
const MAKERS: [&str; 3] = ["Acme", "ACME", "Bolt"];
const NUMBERS: [&str; 5] = ["P-1", "p-1", "P-2", "P-3", "P-4"];
const SUPPLIERS: [&str; 2] = ["Shop", "Depot"];
const CODES: [&str; 3] = ["S-10", "S-20", "S-30"];
const WORDS: [&str; 3] = ["Relay", "End cap", "Lead"];

/// How many edits of each kind ran and were refused, so the test cannot pass by being refused everything.
type Tally = BTreeMap<&'static str, [usize; 2]>;

/// The commands run, in order (a refused one in brackets).
#[derive(Default)]
struct Log {
    said: Vec<String>,
    tally: Tally,
}

struct Hand {
    r: Rng,
    x: f64,
    log: Log,
}

impl Log {
    fn run(&mut self, h: &mut H, cmd: &'static str, params: Value) -> Option<Value> {
        let answer = h.run(cmd, params.clone());
        self.said.push(match &answer {
            Ok(_) => format!("{cmd} {params}"),
            Err(e) => format!("({cmd} {params}: {e})"),
        });
        self.tally.entry(cmd).or_default()[usize::from(answer.is_err())] += 1;
        answer.ok()
    }
}

/// A part field, blank now and then.
fn some(r: &mut Rng, v: &[&str]) -> Value {
    if r.chance(25) { Value::Null } else { json!(r.one(v)) }
}

impl Hand {
    fn at(&mut self) -> [f64; 2] {
        self.x += 1.0;
        let n = self.x as usize;
        [20.0 + 25.0 * (n % 14) as f64, 30.0 + 45.0 * ((n / 14) % 5) as f64]
    }

    fn device(&mut self, h: &mut H) -> DeviceId {
        let all: Vec<DeviceId> = h.p(|p| p.ledger.document().devices().keys().copied().collect());
        *self.r.one(&all)
    }

    fn of_type(&mut self, h: &mut H, is: impl Fn(&DeviceType) -> bool) -> Option<DeviceId> {
        let all: Vec<DeviceId> = h.p(|p| p.ledger.document().devices().iter().filter(|(_, d)| is(&d.device_type)).map(|(c, _)| *c).collect());
        (!all.is_empty()).then(|| *self.r.one(&all))
    }

    fn strip(&mut self, h: &mut H) -> Option<DeviceId> {
        self.of_type(h, |t| t.as_strip().is_some())
    }

    fn connector(&mut self, h: &mut H) -> Option<DeviceId> {
        self.of_type(h, |t| matches!(t, DeviceType::Connector(_)))
    }

    /// The project every run starts from: one of each place a part can be typed.
    fn start(&mut self, h: &mut H) {
        self.log.run(h, "projectprops", json!({"location": "+CP1"}));
        for l in LOCATIONS {
            self.log.run(h, "designationadd", json!({"aspect": "location", "tag": l}));
        }
        for symbol in ["coil", "coil", "motor3", "fusebank4", "fuse_terminal_block", "psu"] {
            let at = self.at();
            self.log.run(h, "place", json!({"symbol": symbol, "at": at}));
        }
        for symbol in ["terminal_block", "terminal_block", "terminal_block_pe", "terminal_block_fuse", "terminal_block"] {
            let at = self.at();
            self.log.run(h, "place", json!({"symbol": symbol, "at": at, "tag": "X01"}));
        }
        let at = self.at();
        self.log.run(h, "connector", json!({"halves": "both", "family": "plain", "pins": 2, "layout": "row", "at": at}));
        let at = self.at();
        self.log.run(h, "connector", json!({"halves": "plug", "family": "plain", "pins": 2, "layout": "row", "at": at}));
        self.log.run(h, "stripnew", json!({"offer": "6+2PE"}));
        let node = self.log.run(h, "plcadd", json!({"symbol": "plccpu"})).map(|v| v["node"].clone());
        self.log.run(h, "plcadd", json!({"symbol": "plcdi", "node": node}));
        self.log.run(h, "enclosure", json!({"location": "+CP1"}));
        self.log.run(h, "rail", json!({"location": "+CP1", "from": [20, 600], "length": 412.5}));
        self.log.run(h, "trunking", json!({"location": "+CP1", "from": [20, 500], "length": 300}));
        self.busbar(h);
        self.log.run(h, "bomitem", json!({"description": "Ferrules", "qty": 3, "pack_size": 100, "manufacturer_part_no": "P-1"}));
        self.log.run(h, "cablenew", json!({"cores": "3", "manufacturer_part_no": "CBL-1", "manufacturer": "Acme"}));
        if self.r.chance(50) {
            self.log.run(h, "newpage", json!({"generated": "bom_location"}));
            let first = h.first_page();
            h.activate(first);
        }
        for name in ["Red wire", "Blue wire"] {
            let fields = json!({"manufacturer": "Acme", "allowance": if name == "Red wire" { "1.2" } else { "3" }});
            self.log.run(h, "setstyle", json!({"catalogue": "wire", "new": true, "name": name, "fields": fields}));
            for size in WIRE_SIZES {
                let colours = json!([{"colour": "BU", "manufacturer_part_no": "WIRE-1"}]);
                self.log.run(h, "wiresize", json!({"wire_type": name, "size": size, "colours": colours}));
            }
        }
        self.ferrule(h);
        self.joined(h);
        let first = self.device(h);
        self.log.run(h, "partset", json!({"device": first.hex(), "manufacturer": "Acme", "manufacturer_part_no": "P-1"}));
    }

    /// Two coils side by side on a rail of +CP1, under one busbar.
    fn busbar(&mut self, h: &mut H) {
        let first = h.first_page();
        let page = self.log.run(h, "newpage", json!({"location": "+CP1"})).map(|v| v["page"].clone());
        let rail = self.log.run(h, "rail", json!({"location": "+CP1", "from": [20, 800], "length": 400})).map(|v| v["item"].clone());
        h.activate(first);
        let mut ends = Vec::new();
        for x in [100.0, 145.0] {
            let at = self.at();
            let Some(d) = self.log.run(h, "place", json!({"symbol": "coil", "at": at})).map(|v| v["device"].clone()) else { return };
            for (key, value) in [("location", "+CP1"), ("size", "45x90x75"), ("mounting", "rail")] {
                self.log.run(h, "setprop", json!({"device": d, "key": key, "value": value}));
            }
            self.log.run(h, "placefootprint", json!({"device": d, "page": page, "at": [x, 800], "rail": rail}));
            ends.push(d);
        }
        let laid = self.log.run(h, "panelbusbar", json!({"from": ends[0], "to": ends[1]})).and_then(|v| PanelItemId::parse(v["item"].as_str()?));
        let bar = laid.and_then(|i: PanelItemId| h.p(|p| p.ledger.document().panel_items().get(&i)?.busbar()));
        if let Some(bar) = bar {
            let part = json!({"device": bar.hex(), "manufacturer_part_no": "P-1", "manufacturer": "Acme", "unit": "m", "stock_length": "1"});
            self.log.run(h, "partset", part);
        }
    }

    /// One edit at random.
    fn edit(&mut self, h: &mut H) {
        match self.r.below(35) {
            0..=2 => {
                let d = self.device(h).hex();
                let (company, pn) = (some(&mut self.r, &MAKERS), some(&mut self.r, &NUMBERS));
                let mut p = json!({"device": d, "manufacturer": company, "manufacturer_part_no": pn});
                self.r.tick(&mut p);
                match self.r.below(6) {
                    0 => p["qty"] = json!("3"),
                    1 => p["pack_size"] = json!(10),
                    2 => {
                        p["supplier"] = some(&mut self.r, &SUPPLIERS);
                        p["supplier_part_no"] = some(&mut self.r, &CODES);
                    }
                    3 => p["description"] = some(&mut self.r, &WORDS),
                    4 => {
                        p["unit"] = json!("m");
                        p["qty"] = json!("0.251");
                        p["stock_length"] = json!("1");
                    }
                    _ => {}
                }
                self.log.run(h, "partset", p);
            }
            3 => {
                let d = self.device(h).hex();
                self.log.run(h, "partset", json!({"device": d, "remove": true}));
            }
            4 | 5 => {
                let d = self.device(h).hex();
                let (key, from): (_, &[&str]) = *self.r.one(&[
                    ("manufacturer", &MAKERS[..]),
                    ("manufacturer_part_no", &NUMBERS[..]),
                    ("supplier", &SUPPLIERS[..]),
                    ("supplier_part_no", &CODES[..]),
                    ("description", &WORDS[..]),
                ]);
                let value = some(&mut self.r, from);
                self.log.run(h, "setprop", json!({"device": d, "key": key, "value": value}));
            }
            6..=8 => {
                let d = self.device(h).hex();
                let mut add = self.r.line();
                if self.r.chance(30) {
                    add["for"] = json!(self.r.one(&["1", "1-2", "2, 4", "1-3"]));
                }
                self.log.run(h, "partline", json!({"device": d, "add": add}));
            }
            9 | 10 => {
                let d = self.device(h).hex();
                let line = 1 + self.r.below(2);
                let p = match self.r.below(4) {
                    0 => json!({"device": d, "line": line, "remove": true}),
                    1 => json!({"device": d, "line": 0, "repeats": "merge"}),
                    _ => json!({"device": d, "line": line, "set": self.r.line()}),
                };
                self.log.run(h, "partline", p);
            }
            11 => {
                let mut p = self.r.line();
                p["location"] = some(&mut self.r, &LOCATIONS);
                self.log.run(h, "bomitem", p);
            }
            12 => {
                let items: Vec<LoosePartId> = h.p(|p| p.ledger.document().loose_parts().keys().copied().collect());
                if items.is_empty() {
                    return;
                }
                let item = self.r.one(&items).hex();
                let p = if self.r.chance(25) { json!({"item": item, "delete": true}) } else { json!({"item": item, "set": self.r.line()}) };
                self.log.run(h, "bomitem", p);
            }
            13 => {
                let (pn, code) = (*self.r.one(&NUMBERS), some(&mut self.r, &CODES));
                self.log.run(h, "partfield", json!({"manufacturer_part_no": pn, "field": "supplier_part_no", "value": code}));
            }
            14..=16 => {
                let item = *self.r.one(&[
                    "feed-through",
                    "PE",
                    "FUSE",
                    "end_stop",
                    "end_plate",
                    "end_plate_pe",
                    "partition",
                    "marker",
                    "strip_label",
                    "jumper_bar",
                ]);
                let mut p = self.r.fields();
                if let Some(o) = p.as_object_mut()
                    && let Some(code) = o.remove("supplier_part_no")
                {
                    o.insert("supplier_part_no".into(), code);
                }
                p["item"] = json!(item);
                if self.r.chance(30) {
                    p["qty"] = self.r.one(&[json!(2), json!(3), Value::Null]).clone();
                }
                match self.strip(h).filter(|_| self.r.chance(65)) {
                    Some(s) => p["strip"] = json!(s.hex()),
                    None => p["project"] = json!(true),
                }
                self.log.run(h, "strippart", p);
            }
            17 => {
                let Some(s) = self.strip(h) else { return };
                let p = match self.r.below(3) {
                    0 => json!({"strip": s.hex(), "marker_card": self.r.one(&[json!(10), json!(3), Value::Null])}),
                    _ => json!({"strip": s.hex(), "offer": self.r.one(&[json!("6+2PE"), json!("8+1PE+1FUSE"), json!("5+2x3"), Value::Null])}),
                };
                self.log.run(h, "strip", p);
            }
            18 => {
                let Some(s) = self.strip(h) else { return };
                let at = *self.r.one(&["start", "end", "1", "2", "3"]);
                let p = match self.r.chance(30) {
                    true => json!({"strip": s.hex(), "at": ["1", "2", "3"], "on": self.r.chance(70), "items": ["marker"]}),
                    false => json!({"strip": s.hex(), "at": at, "items": [self.r.one(&["end_stop", "end_plate", "partition", "strip_label"])]}),
                };
                self.log.run(h, "accessory", p);
            }
            19 => {
                let Some(s) = self.strip(h) else { return };
                self.log.run(h, "jumperbar", json!({"strip": s.hex(), "positions": self.r.one(&["1-2", "1-3", "2-4"])}));
            }
            20 => {
                let mut p = self.r.fields();
                p["location"] = json!(self.r.one(&LOCATIONS[..2]));
                self.r.tick(&mut p);
                if self.r.chance(30) {
                    p["pack_size"] = json!(2);
                }
                self.log.run(h, "enclosure", nulls_as_blank(p));
            }
            21 | 22 => {
                use ecad_model::PanelItemKind as Run;
                let runs: Vec<(PanelItemId, &str)> = h.p(|p| {
                    let of = |k: &Run| match k {
                        Run::Rail { .. } => Some("rail"),
                        Run::Trunking { .. } => Some("trunking"),
                        Run::Busbar { .. } => Some("panelbusbar"),
                        Run::FittedPlate { .. } => Some("fittedplate"),
                        Run::CutOut { .. } | Run::Dimension { .. } => None,
                    };
                    p.ledger.document().panel_items().iter().filter_map(|(i, it)| Some((*i, of(&it.kind)?))).collect()
                });
                let mut p = self.r.fields();
                self.r.cut_from(&mut p);
                let y = 100 + 10 * self.r.below(40);
                p["length"] = json!(100.0 + self.r.below(3000) as f64 / 10.0);
                let (cmd, item) = match self.r.below(3) {
                    0 if !runs.is_empty() => {
                        let (i, _) = *self.r.one(&runs);
                        self.log.run(h, "deletepanelitem", json!({"item": i.hex()}));
                        return;
                    }
                    1 if !runs.is_empty() => {
                        let (i, cmd) = *self.r.one(&runs);
                        // A busbar's part is its device's, and it is as long as the devices it lies across.
                        if cmd == "panelbusbar" {
                            p = json!({"edge": self.r.one(&["top", "bottom"])});
                            if self.r.chance(50) {
                                (p["from"], p["to"]) = (Value::Null, Value::Null);
                            }
                        }
                        (cmd, Some(i))
                    }
                    _ => (*self.r.one(&["rail", "rail", "trunking", "trunking", "fittedplate"]), None),
                };
                // A fitted plate is one piece of its size.
                if let (true, Some(o)) = (cmd == "fittedplate", p.as_object_mut()) {
                    o.remove("length");
                    o.remove("stock_length");
                    o.insert("size".into(), json!(self.r.one(&["200x100", "120x80"])));
                }
                match item {
                    Some(i) => p["item"] = json!(i.hex()),
                    None if cmd == "fittedplate" => {
                        p["location"] = json!("+CP1");
                        p["face"] = json!("plate");
                        p["at"] = json!([200, y]);
                    }
                    None => {
                        p["location"] = json!("+CP1");
                        p["from"] = json!([20, y]);
                    }
                }
                self.log.run(h, cmd, nulls_as_blank(p));
            }
            23 | 24 => {
                let Some(x) = self.connector(h) else { return };
                let doc = h.doc();
                let side = *self.r.one(&[Side::Socket, Side::Plug]);
                let half = connectors::half_tag(&doc, x, side);
                match self.r.below(4) {
                    0 => self.log.run(h, "setlocation", json!({"device": half, "value": self.r.one(&LOCATIONS)})),
                    1 => {
                        let add = self.r.line();
                        self.log.run(h, "partline", json!({"device": half, "add": add}))
                    }
                    _ => {
                        let (company, pn) = (some(&mut self.r, &MAKERS), some(&mut self.r, &NUMBERS));
                        self.log.run(h, "partset", json!({"device": half, "manufacturer": company, "manufacturer_part_no": pn}))
                    }
                };
            }
            25 => {
                let d = self.device(h);
                // A sub-part drawn where its device is not keeps the old location in its printed name until its page is
                // drawn again, and every command here is checked for a drawing out of date.
                if h.p(|p| p.ledger.document().devices().values().any(|x| x.part_of.as_ref().is_some_and(|p| p.device == d))) {
                    return;
                }
                let value = some(&mut self.r, &LOCATIONS);
                self.log.run(h, "setlocation", json!({"device": d.hex(), "value": value}));
            }
            26 => {
                let codes: Vec<String> = h.p(|p| p.ledger.document().project().locations.iter().map(|l| l.tag.to_string()).collect());
                let from = self.r.one(&codes).clone();
                let to = if from.ends_with('9') { from.trim_end_matches('9').to_string() } else { format!("{from}9") };
                self.log.run(h, "designationedit", json!({"aspect": "location", "tag": from, "to": to}));
            }
            27 => {
                let (d, of) = (self.device(h), self.device(h));
                let name = format!("S{}", self.r.below(20));
                let p = if self.r.chance(75) { json!({"device": d.hex(), "of": of.hex(), "name": name}) } else { json!({"device": d.hex()}) };
                self.log.run(h, "subpart", p);
            }
            28 => {
                let (d, before) = (self.device(h), h.doc());
                if self.log.run(h, "ecadduplicate", json!({"device": d.hex()})).is_some() {
                    // Its slots, when it is a PLC node, and every sub-part of them all go with it.
                    let slots = before.devices().iter().filter(|(_, x)| matches!(&x.device_type, DeviceType::PlcSlot(m) if m.node == Some(d)));
                    let own = std::iter::once(d).chain(slots.map(|(c, _)| *c));
                    let copied = own.flat_map(|c| std::iter::once(c).chain(before.all_sub_parts_of(c))).collect();
                    same_parts(&before, copied, h);
                }
            }
            29 => {
                let d = self.device(h);
                let cmd = if self.r.chance(50) { "devicedelete" } else { "ecaddelete" };
                self.log.run(h, cmd, json!({"device": d.hex()}));
            }
            30 => self.symbol(h),
            31 | 34 => self.wire(h),
            32 => match self.r.below(6) {
                4 => {
                    let p = json!({
                        "cables": self.r.one(&["premade", "all", "none"]),
                        "wires": self.r.one(&["in", "out"]),
                    });
                    self.log.run(h, "bomsetup", p);
                }
                5 => {
                    let g = *self.r.one(&[Group::Location, Group::Part]);
                    let ids: Vec<_> = h.cfg(|p| p.reports().bom_with(g, false).into_iter().filter_map(|r| r.id).collect());
                    if !ids.is_empty() {
                        let order = self.r.one(&[json!("7"), json!("packs of 10"), json!("1 x 25 m reel"), Value::Null]).clone();
                        self.log.run(h, "bomorder", json!({"row": self.r.one(&ids), "order": order}));
                    }
                }
                3 => {
                    self.log.run(h, "setdefault", json!({"key": "bom.saw_cut", "value": self.r.one(&[0, 2, 3])}));
                }
                0 => {
                    let value = if self.r.chance(50) { "nested" } else { "flat" };
                    self.log.run(h, "setdefault", json!({"key": "bom.lines", "value": value}));
                }
                1 => {
                    let tag = format!("K{}", 50 + self.r.below(40));
                    let d = self.device(h).hex();
                    self.log.run(h, "setprop", json!({"device": d, "key": "tag", "value": tag}));
                }
                _ => {
                    let at = self.at();
                    let symbol = *self.r.one(&["coil", "terminal_block", "terminal_block_pe", "lamp", "fusebank4"]);
                    self.log.run(h, "place", json!({"symbol": symbol, "at": at}));
                }
            },
            _ => {
                let cmd = if self.r.chance(65) { "u" } else { "redo" };
                h.cmdline(cmd);
                self.log.said.push(cmd.into());
            }
        }
    }

    /// A drawn symbol: erased from its page, or copied and pasted (with its device).
    fn symbol(&mut self, h: &mut H) {
        let page = h.first_page();
        let d = self.device(h);
        let handles = h.rep_handles(page, d);
        if handles.is_empty() {
            return;
        }
        if self.r.chance(50) {
            self.log.run(h, "erase", json!({"handles": [self.r.one(&handles)]}));
        } else if self.log.run(h, "copyclip", json!({"handles": handles})).is_some() {
            let base = h.s.clipboard.as_ref().unwrap().base;
            let to = self.at();
            let before = h.doc();
            self.log.run(h, "pasteclip", json!({"at": [base.x + 200.0 + to[0], base.y + to[1]]}));
            same_parts(&before, vec![d], h);
        }
    }

    /// A ferrule typed on a size of a wire type, or taken off it field by field.
    fn ferrule(&mut self, h: &mut H) {
        let mut fields = json!({});
        for (key, v) in self.r.fields().as_object().into_iter().flatten() {
            fields[key] = v.clone();
        }
        if self.r.chance(40) {
            fields["pack_size"] = self.r.one(&[json!("100"), json!("10, 25"), Value::Null]).clone();
        }
        let name = *self.r.one(&["Red wire", "Blue wire"]);
        self.log.run(h, "wiresize", json!({"wire_type": name, "size": self.r.one(&WIRE_SIZES), "ferrule": fields}));
    }

    /// A wire of a type that is bought, from one connection point of a device drawn on the first page to another.
    fn joined(&mut self, h: &mut H) {
        let (doc, page) = (h.doc(), h.first_page());
        let at = |t: &ecad_model::ConnectionPointId| ecad_model::connectivity::derive::connection_point_position(&doc, page, *t);
        let points: Vec<_> = doc.connection_points().keys().filter_map(at).collect();
        if points.is_empty() {
            return;
        }
        let (a, b) = (*self.r.one(&points), *self.r.one(&points));
        let drawn = self.log.run(h, "wire", json!({"points": [[a.x, a.y], [b.x, a.y], [b.x, b.y]]}));
        if let Some(w) = drawn.map(|v| v["wire"].clone()).filter(|w| !w.is_null()) {
            self.log.run(h, "wiretype", json!({"wire": w, "value": self.r.one(&["Red wire", "Blue wire"])}));
            self.log.run(h, "setprop", json!({"wire": w, "key": "size", "value": self.r.one(&WIRE_SIZES)}));
            self.log.run(h, "setprop", json!({"wire": w, "key": "colours", "value": self.r.one(&["BU", "RD"])}));
        }
    }

    /// A wire drawn, given a type that is bought, or put in a cable.
    fn wire(&mut self, h: &mut H) {
        let (wires, cables): (Vec<WireId>, Vec<CableId>) =
            h.p(|p| (p.ledger.document().wires().keys().copied().collect(), p.ledger.document().cables().keys().copied().collect()));
        match self.r.below(8) {
            4 | 5 => self.ferrule(h),
            6 | 7 => self.joined(h),
            0 if !wires.is_empty() => {
                let (w, k) = (self.r.one(&wires).hex(), cables.first().map(|k| k.hex()));
                self.log.run(h, "cableadd", json!({"cable": k, "wires": [w]}));
            }
            1 | 2 if !wires.is_empty() => {
                let (w, value) = (self.r.one(&wires).hex(), *self.r.one(&["Red wire", "Blue wire"]));
                self.log.run(h, "wiretype", json!({"wire": w, "value": value}));
            }
            _ => {
                let y = 260.0 + 2.0 * wires.len() as f64;
                self.log.run(h, "wire", json!({"points": [[20.0, y], [80.0, y]]}));
            }
        }
    }
}

/// The devices made since `before` are made of what `sources` are; none made is no copy (a pasted symbol of one device).
fn same_parts(before: &Document, sources: Vec<DeviceId>, h: &mut H) {
    let after = h.doc();
    let parts = |doc: &Document, c: &DeviceId| {
        let d = &doc.devices()[c];
        let own = match &d.device_type {
            DeviceType::TerminalStrip(s) => format!("{:?} {:?}", s.parts, s.terminal_parts),
            DeviceType::Connector(x) => format!("{:?} {:?}", x.half(false), x.half(true)),
            _ => String::new(),
        };
        format!("{:?} {:?} {own}", d.main, d.accessories)
    };
    let mut made: Vec<String> = after.devices().keys().filter(|c| !before.devices().contains_key(c)).map(|c| parts(&after, c)).collect();
    let mut wanted: Vec<String> = sources.iter().map(|c| parts(before, c)).collect();
    made.sort();
    wanted.sort();
    assert!(made.is_empty() || made == wanted, "a copy is made of {made:#?}, its source of {wanted:#?}");
}

/// The panel commands clear a field with a blank.
fn nulls_as_blank(mut v: Value) -> Value {
    for x in v.as_object_mut().into_iter().flat_map(|o| o.values_mut()) {
        if x.is_null() {
            *x = json!("");
        }
    }
    v
}

fn project(seed: u64, steps: usize) -> (Tally, Result<(), String>) {
    let mut h = H::new(0xB0_0000 + seed);
    let mut hand = Hand { r: Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1), x: 0.0, log: Log::default() };
    hand.start(&mut h);
    let mut found = judge(&mut h);
    for _ in 0..steps {
        if found.is_err() {
            break;
        }
        hand.edit(&mut h);
        found = judge(&mut h);
    }
    let last: Vec<String> = hand.log.said.iter().rev().take(6).rev().cloned().collect();
    (hand.log.tally, found.map_err(|e| format!("seed {seed}, after {} edits: {e}\n  last: {}", hand.log.said.len(), last.join("\n        "))))
}

/// Every seed of `seeds`; the faults found, with their seeds.
fn projects(seeds: impl IntoIterator<Item = u64>, steps: usize) -> (Tally, Vec<String>) {
    let (mut tally, mut faults) = (Tally::new(), Vec::new());
    for seed in seeds {
        match std::panic::catch_unwind(|| project(seed, steps)) {
            Ok((t, r)) => {
                for (k, [ran, refused]) in t {
                    let e = tally.entry(k).or_default();
                    e[0] += ran;
                    e[1] += refused;
                }
                faults.extend(r.err());
            }
            Err(p) => faults.push(format!("seed {seed}: panic: {}", p.downcast_ref::<String>().cloned().unwrap_or_default())),
        }
    }
    (tally, faults)
}

#[test]
fn every_part_is_bought_once_or_named_as_left_out() {
    let (tally, faults) = projects(0..5, 30);
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
    for cmd in ["partset", "partline", "bomitem", "strippart", "accessory", "rail", "panelbusbar", "enclosure", "ecadduplicate", "setlocation"] {
        assert!(tally.get(cmd).is_some_and(|t| t[0] > 0), "{cmd} never ran: {tally:?}");
    }
}

/// `BOUGHT_ONCE_SEEDS=from..to` chooses the seeds.
#[test]
#[ignore = "slow: many projects, for a change to the BOM or to what a part is typed on"]
fn every_part_is_bought_once_at_length() {
    let given = std::env::var("BOUGHT_ONCE_SEEDS").ok().and_then(|s| s.split_once("..").and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))));
    let (from, to): (u64, u64) = given.unwrap_or((0, 300));
    let threads = 8u64;
    let (mut tally, mut faults) = (Tally::new(), Vec::new());
    std::thread::scope(|s| {
        let runs: Vec<_> = (0..threads).map(|t| s.spawn(move || projects((from..to).filter(|x| x % threads == t), 60))).collect();
        for r in runs {
            let (t, f) = r.join().unwrap();
            for (k, [ran, refused]) in t {
                let e = tally.entry(k).or_default();
                e[0] += ran;
                e[1] += refused;
            }
            faults.extend(f);
        }
    });
    println!("{tally:?}");
    assert!(faults.is_empty(), "{} faults:\n{}", faults.len(), faults.join("\n"));
}
