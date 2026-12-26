//! Gathering the whole project into the report models: every device, part, wire and cable once, in one build.

use super::*;

impl ReportModels {
    pub(super) fn add_device(&mut self, doc: &Document, c: DeviceId, cache: &mut BoxCache) {
        let Some(d) = read::device(doc, c, cache) else { return };
        if d.unbought {
            self.no_part.insert(c);
        }
        if let Some(rows) = d.halves {
            self.connectors.insert(c, rows);
        }
        self.devices.insert(c, d.row);
        // Lines first, so a main part knows (nested layout) that its device has some.
        for e in d.entries {
            self.add_entry(e);
        }
    }

    pub(super) fn add_loose(&mut self, doc: &Document, id: LoosePartId) {
        use crate::locations::designations::{Aspect, code_of};
        if let Some(f) = doc.loose_parts().get(&id).and_then(|p| p.function).and_then(|f| code_of(doc, Aspect::Function, &f.hex())) {
            self.item_functions.insert(id, f);
        }
        if let Some(p) = doc.loose_parts().get(&id).filter(|p| !p.user.is_empty()) {
            self.item_user.insert(id, p.user.clone());
        }
        for e in read::loose(doc, id) {
            self.add_entry(e);
        }
    }

    /// Enclosure `e` and what is on it.
    pub(super) fn add_panel(&mut self, doc: &Document, e: ecad_model::EnclosureId, items: &[ecad_model::PanelItemId]) {
        for entry in read::enclosure(doc, e).entry.into_iter().chain(items.iter().filter_map(|i| read::panel_item(doc, *i).entry)) {
            self.add_entry(entry);
        }
        if let Some(x) = doc.enclosures().get(&e).filter(|x| !x.user.is_empty()) {
            self.enclosure_user.insert(e, x.user.clone());
        }
        self.panel_no_part.extend(read::panel_unbought(doc, e, items));
    }

    /// The nested layout's row key of main part, item or consumable `e`: a device with part lines is a row of
    /// its own (its lines follow it). The Consumables are one row per part, never under a device.
    fn nested_key(&self, e: &Entry, pk: &PartKey) -> PartKey {
        let has_lines = !e.consumable() && self.entries.range((e.owner, 1)..=(e.owner, u8::MAX)).any(|(_, l)| !l.consumable());
        if has_lines { pk.alone((e.owner, 0)) } else { pk.clone() }
    }

    /// Put entry `e` into the rows and counts.
    fn add_entry(&mut self, e: Entry) {
        let (sort, pk, lk) = (e.sort(), e.part_key(), e.loc_key());
        let group = self.by_location.entry((lk.clone(), pk.clone())).or_default();
        if group.is_empty() {
            *self.loc_rows.entry(lk.clone()).or_default() += 1;
        }
        group.insert(sort.clone());
        self.by_part.entry(pk.clone()).or_default().insert(sort.clone());
        if e.line == 0 || e.consumable() {
            let nk = (lk.clone(), self.nested_key(&e, &pk));
            let group = self.nested.entry(nk).or_default();
            if group.is_empty() {
                *self.loc_nested_rows.entry(lk).or_default() += 1;
            }
            group.insert(sort);
        } else {
            *self.loc_lines.entry(lk).or_default() += 1;
        }
        if let Some(a) = &e.supplier_part_no
            && e.manufacturer_part_no.is_some()
        {
            *self.articles.entry(pk).or_default().entry(a.clone()).or_default() += 1;
        }
        self.entries.insert((e.owner, e.line), e);
    }

    fn end_cell(&self, doc: &Document, t: Option<ConnectionPointId>, at: Option<(PageId, Pt)>, cx: &PageCx) -> EndCell {
        let order = at.map_or((usize::MAX, 0, 0), |(p, a)| {
            let pos = cx.pos(p);
            let place = cx.place(doc, p, a);
            (pos, place.as_ref().map_or(0, |x| x.column), place.as_ref().map_or(0, |x| x.row))
        });
        let Some(t) = t else { return EndCell { order, ..EndCell::default() } };
        let Some(term) = doc.connection_points().get(&t) else { return EndCell { order, ..EndCell::default() } };
        if let Some(a) = term.owner.aid() {
            let name = crate::continuations::display_name(doc, a);
            return EndCell { name: Some(format!("{name} >")), order, continuation: true, ..EndCell::default() };
        }
        let Some(c) = term.device() else { return EndCell { order, ..EndCell::default() } };
        {
            {
                let label = crate::terminal_strips::terminal_blocks::connection_point_name(doc, t);
                let device = self.devices.get(&c);
                let tag = device.map(|d| d.tag.clone()).or_else(|| crate::devices::tags::tag_shown_of(doc, c)).unwrap_or_else(|| "?".into());
                // A connector pin's end is named by its half (`-X10.S:3`).
                let name = crate::connectors::pin_name(doc, t).unwrap_or_else(|| format!("{tag}:{label}"));
                let location = match device {
                    Some(d) => d.location.value.clone(),
                    None => locations::resolve(doc, c).value,
                };
                EndCell { name: Some(name), location, device: Some(c), order, continuation: false }
            }
        }
    }

    /// The cell of conductor end `t` drawn at `at` (a connection point's far end).
    pub(crate) fn end_cell_of(&self, doc: &Document, t: Option<ConnectionPointId>, at: Option<(PageId, Pt)>, cx: &PageCx) -> EndCell {
        self.end_cell(doc, t, at, cx)
    }

    /// `numbers`: the wire numbers of the project ([`ecad_model::connectivity::wiring::shown_numbers`]).
    pub(super) fn add_wire(&mut self, doc: &Document, w: WireId, cx: &PageCx, numbers: &mut BTreeMap<WireId, String>) {
        let Some(cond) = doc.wires().get(&w) else { return };
        // Where its ends are drawn (book order), and the middle of the first segment of the first
        // route landing on its first point.
        let [a_at, b_at] = crate::reports::end_points(doc, w, cx);
        let mid = read::wire_go(doc, w, cx);
        let mut ends = [self.end_cell(doc, Some(cond.end(End::A)), a_at, cx), self.end_cell(doc, Some(cond.end(End::B)), b_at, cx)];
        let ends_swapped = ends[1].order < ends[0].order;
        if ends_swapped {
            ends.swap(0, 1);
        }
        let [from, to] = ends;
        let conn = doc.connectivity();
        let net = conn.net_of_conductor(w).and_then(|id| conn.net(id));
        let pot = net.map(|n| ecad_model::connectivity::wiring::net_potential(doc, n));
        // The wire's type gives what the wire has none of its own.
        let draw = cx.draws.draw(doc, w);
        let cross_section = draw.cross_section.as_ref().map(|v| v.0.clone());
        let colour = draw.colour.as_ref().map(|v| v.0.to_string());
        let colour_own = draw.colour.as_ref().is_some_and(|v| v.1 == ecad_model::registry::Source::Object);
        let cross_section_own = draw.cross_section.as_ref().is_some_and(|v| v.1 == ecad_model::registry::Source::Object);
        let wire_type = draw.wire_type.clone().map(|id| {
            let n = ecad_model::registry::styles::name(doc, &crate::styles::wire::CATALOGUE, &id);
            (id, n)
        });
        let cut = crate::reports::wire_types::is_cut(doc, w);
        let part = if cut { crate::reports::supply::WirePart::of_wire(doc, &cx.draws, &draw) } else { None };
        let bought_as = if cut { cx.draws.bought_as(doc, &draw) } else { None };
        let cores = crate::reports::cores_of_wire(doc, w);
        let cable = cores.iter().map(|(_, tag, core)| format!("{tag} core {core}")).collect::<Vec<_>>().join(", ");
        // A wire between two terminals of one strip is a bridge.
        let cable = match crate::terminal_strips::bridge_of(doc, w) {
            Some(strip) if cable.is_empty() => format!("Bridge {}", crate::devices::tags::tag_shown_of(doc, strip).unwrap_or_else(|| "?".into())),
            _ => cable,
        };
        // A busbar run is part of its busbar: listed by it, with no wire to cut.
        let busbar = doc.wires().get(&w).and_then(|x| x.busbar);
        let cable = match busbar {
            Some(b) => format!("Busbar {}", crate::devices::tags::tag_shown_of(doc, b).unwrap_or_else(|| "?".into())),
            None => cable,
        };
        let page = mid.and_then(|(p, a)| cx.place(doc, p, a));
        let potential = pot.and_then(|p| p.name);
        self.wires.insert(
            w,
            WireRow {
                ends_swapped,
                conductor: w,
                wire_number: numbers.remove(&w),
                takes_number: ecad_model::connectivity::wiring::Numbering::of(doc).cores || !ecad_model::connectivity::wiring::is_core(doc, w),
                from,
                to,
                cross_section,
                colour,
                potential,
                wire_type,
                colour_own,
                cross_section_own,
                part,
                bought_as,
                length: cond.length.map(|l| Qty(l.0)),
                ferrule: None,
                cable,
                busbar,
                page,
                go: mid,
            },
        );
    }

    /// The ferrules on the wires, once every wire is added: of each wire type that names one, one for each end of the wires
    /// bought by it that lands on a point of a device. A cable's core and a busbar's run have none.
    pub(super) fn add_ferrules(&mut self, doc: &Document) {
        struct Ferrules {
            part: ecad_model::objects::parts::PartLine,
            shown: Option<String>,
            first: WireId,
            ends: usize,
        }
        let mut types: BTreeMap<ecad_model::StyleRef, Option<Ferrules>> = BTreeMap::new();
        for (w, row) in &mut self.wires {
            let Some(id) = &row.bought_as else { continue };
            let of_type = types.entry(id.clone()).or_insert_with(|| {
                let part = Some(crate::styles::wire::ferrule(doc, id)).filter(ecad_model::objects::parts::PartLine::is_bought)?;
                let words = part.description.as_ref().map(|t| t.as_str());
                let shown =
                    part.manufacturer_part_no().or(part.supplier_part_no()).or(words).or(part.manufacturer()).or(part.supplier()).map(str::to_string);
                Some(Ferrules { shown, part, first: *w, ends: 0 })
            });
            let Some(f) = of_type else { continue };
            f.ends += [&row.from, &row.to].into_iter().filter(|e| e.device.is_some()).count();
            row.ferrule = f.shown.clone();
        }
        for f in types.into_values().flatten().filter(|f| f.ends > 0) {
            let entry = read::panel_entry(Owner::Ferrules(f.first), None, Sentence::new("Ferrule"), &f.part, Qty::count(f.ends), false);
            if let Some(e) = entry {
                self.add_entry(e);
            }
        }
    }

    pub(super) fn add_cable(&mut self, doc: &Document, k: CableId) {
        let Some(cab) = doc.cables().get(&k) else { return };
        let p = |key: &str| clean(cab.get(key));
        // A part line field as shown: the cable's own, else its cable type's.
        let part = |f: crate::cables::CableField| clean(crate::cables::part_value(doc, k, f).map(|(v, _)| v).as_deref());
        let (heads, count) = read::cable_cores(doc, k, cab);
        let o = crate::cables::ends(doc, k);
        let mut missing = false;
        // The devices at the cores' ends, per location, at each end.
        let mut at_end: [BTreeMap<(LocKey, String), BTreeSet<((String, u64, String), DeviceId)>>; 2] = [BTreeMap::new(), BTreeMap::new()];
        for (c, side) in &o.side {
            let (loc, tag) = match self.devices.get(c) {
                Some(d) => (d.location.value.clone(), d.tag.clone()),
                None => (locations::resolve(doc, *c).value, crate::devices::tags::tag_shown_of(doc, *c).unwrap_or_else(|| "?".into())),
            };
            match loc {
                Some(l) => {
                    at_end[side.slot()].entry((loc_key(Some(&l)), l)).or_default().insert((tag_key(&tag), *c));
                }
                None => missing = true,
            }
        }
        let places = |i: usize| -> Option<String> {
            let v: Vec<&str> = at_end[i].keys().map(|(_, l)| l.as_str()).collect();
            (!v.is_empty()).then(|| v.join(", "))
        };
        let tags_at = |i: usize| -> Vec<String> { at_end[i].values().flatten().map(|((_, _, t), _)| t.clone()).collect() };
        let (from, to, reason) = match (missing, o.side.is_empty()) {
            (true, _) => (None, None, Some("A device at one of its cores' ends has no location.".to_string())),
            (false, true) => (None, None, Some("No core ends at a device.".to_string())),
            (false, false) => (places(0), places(1), None),
        };
        let (from_devices, to_devices) = (tags_at(0), tags_at(1));
        let reversed: Vec<bool> = heads.iter().map(|m| m.wire().is_some_and(|w| o.reversed.contains(&w))).collect();
        let row = CableRow {
            cable: k,
            tag: p("tag"),
            kind: read::cable_kind(doc, k, cab),
            custom: crate::styles::custom::On::Cable(k).values(doc).is_some(),
            cores: heads.len(),
            from_location: from,
            to_location: to,
            location_reason: reason,
            manufacturer: part(crate::cables::CableField::Manufacturer),
            description: clean(cab.description()).or_else(|| part(crate::cables::CableField::Description)),
            manufacturer_part_no: part(crate::cables::CableField::ManufacturerPartNo),
            type_description: part(crate::cables::CableField::Description),
            buys: crate::reports::supply::CableBuys::of(doc, k),
            length: cab.length.map(|l| l.to_string()),
            go: read::cable_go(doc, k),
            count,
            members: heads.iter().filter_map(|m| m.wire()).collect(),
            member_cores: heads.iter().map(|m| m.label_str().map(str::to_string)).collect(),
            tails: heads.iter().filter_map(|m| m.wire()).collect(),
            reversed,
            from_devices,
            to_devices,
            drawn: crate::cables::is_drawn(doc, k),
            planned: crate::cables::Side::BOTH.map(|side| crate::cables::plan_words(doc, k, side)),
            glands: crate::cables::Side::BOTH.map(|side| crate::cables::glands::size_at(doc, k, side)),
            user: cab.user.clone(),
            shield: crate::cables::shield(doc, k)
                .map(|(w, _)| w)
                .filter(|w| *w != ecad_model::objects::styles::cable::Shield::None)
                .map(|w| ecad_model::naming::words::Word::word(w).to_string()),
        };
        for gland in read::glands(doc, k) {
            if let Some(size) = &gland.unbought {
                self.gland_no_part.insert((k, gland.side), size.clone());
            }
            let drawn = match gland.side {
                crate::cables::Side::From => &row.from_location,
                crate::cables::Side::To => &row.to_location,
            };
            if let Some(e) = gland.entry(doc, k, row.tag.as_deref(), drawn.as_ref()) {
                self.add_entry(e);
            }
        }
        self.cables.insert(k, row);
    }
}
