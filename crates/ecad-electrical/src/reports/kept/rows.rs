//! The BOM, wire and cable rows the models hold, read by group and by device.

use super::*;
use crate::checks::{Fill, Sentence};
use ecad_model::objects::fields::FieldId;

impl ReportModels {
    /// How many devices, panel objects and glands have nothing bought ([`ReportModels::unbought`]).
    pub fn unbought_count(&self) -> usize {
        self.no_part.len() + self.panel_no_part.len() + self.gland_no_part.len()
    }

    /// What has nothing bought, so has no BOM row, as its tag and what it is: the devices by tag, then the enclosures and
    /// runs of the panel layouts, then the glands by their cable's tag. The same objects as the Checks rows **No part chosen**.
    pub fn unbought(&self, doc: &Document) -> Vec<(String, Sentence)> {
        let mut devices: Vec<(String, Sentence)> = self
            .no_part
            .iter()
            .map(|c| {
                let d = self.devices.get(c);
                let own = d.and_then(|d| d.description.clone()).map(Sentence::subject);
                let what = own.or_else(|| crate::devices::tags::symbol_words(doc, *c));
                (d.map_or_else(|| "?".to_string(), |d| d.tag.clone()), what.unwrap_or_else(Sentence::none))
            })
            .collect();
        devices.sort_by_cached_key(|(tag, _)| tag_key(tag));
        let mut panel: Vec<(String, Sentence)> = self.panel_no_part.values().map(|said| (String::new(), said.clone())).collect();
        panel.sort_by_cached_key(|(_, what)| locations::natural_key(&what.english()));
        let mut glands: Vec<(String, Sentence)> = self
            .gland_no_part
            .iter()
            .map(|((k, side), size)| {
                let tag = self.cables.get(k).and_then(|r| r.tag.clone()).unwrap_or_else(|| "?".into());
                (tag, Sentence::new("Cable gland {size}, {side}").with("size", size.as_str()).with("side", Fill::Word(side.words())))
            })
            .collect();
        glands.sort_by_cached_key(|(tag, _)| tag_key(tag));
        devices.into_iter().chain(panel).chain(glands).collect()
    }

    /// One device's row.
    pub fn device(&self, c: DeviceId) -> Option<&DeviceRow> {
        self.devices.get(&c)
    }

    /// How many devices.
    pub fn device_count(&self) -> usize {
        self.devices.len()
    }

    /// A strip's BOM rows: one row per terminal type, Qty in positions (a three-level terminal is one part) times what each
    /// takes, in catalogue order; then one per part some terminals have of their own.
    pub(super) fn strip_bom(&self, s: &crate::terminal_strips::strip_model::StripData, location: Option<String>) -> Vec<BomRow> {
        let mut out = Vec::new();
        let tags = if s.tagged { vec![s.tag.clone()] } else { Vec::new() };
        for t in s.bought() {
            let Some(section) = t.on_bom().then(|| section_of(t.on_bom.unwrap_or(OnBom::Listed))).flatten() else { continue };
            out.push(BomRow {
                location: location.clone(),
                section,
                pack_size: t.pack_size.clone(),
                qty: times(t.each, t.bought()),
                tags: tags.clone(),
                devices: vec![s.component],
                roles: BTreeSet::from([Role::Main]),
                description: Some(t.description.clone()),
                worked: t.worked.clone(),
                described: t.described,
                manufacturer: t.manufacturer.clone(),
                manufacturer_part_no: t.manufacturer_part_no.clone(),
                article: t.supplier_part_no.clone().map(Agreed::All),
                supplier: t.supplier.clone().map(Agreed::All),
                datasheet: t.line.datasheet().map(|a| Agreed::All(a.into())),
                link: t.line.link().map(|a| Agreed::All(a.into())),
                ..BomRow::default()
            });
        }
        // One row per accessory part, only for what is placed.
        for a in &s.acc.bom {
            let Some(section) = section_of(a.on_bom.unwrap_or(OnBom::Listed)) else { continue };
            out.push(BomRow {
                location: location.clone(),
                section,
                pack_size: a.pack_size.clone(),
                qty: times(a.each, a.qty),
                tags: tags.clone(),
                devices: vec![s.component],
                roles: BTreeSet::from([Role::Accessory(None)]),
                description: Some(a.description.clone()),
                worked: a.worked.clone(),
                described: a.described,
                manufacturer: a.manufacturer.clone(),
                manufacturer_part_no: a.manufacturer_part_no.clone(),
                article: a.supplier_part_no.clone(),
                supplier: a.supplier.clone(),
                datasheet: a.datasheet.clone(),
                link: a.link.clone(),
                accessory: Some(a.accessory.clone()),
                ..BomRow::default()
            });
        }
        out
    }

    /// The row a set of entries makes.
    pub(super) fn entry_row(&self, set: &BTreeSet<EntrySort>, location: Option<String>) -> BomRow {
        let es: Vec<&Entry> = set.iter().filter_map(|(_, _, c, n)| self.entries.get(&(*c, *n))).collect();
        let Some(first) = es.first() else { return BomRow { location, ..BomRow::default() } };
        let Amount { qty, overflow, stock } = self.amount(&es);
        let mut tags: Vec<String> = es.iter().flat_map(|e| e.tags()).collect();
        if es.iter().any(|e| e.per_sub()) {
            tags.sort_by(|a, b| locations::natural_key(a).cmp(&locations::natural_key(b)).then(a.cmp(b)));
        }
        tags.dedup();
        let mut devices: Vec<DeviceId> = Vec::new();
        for c in es.iter().filter_map(|e| e.owner.device()) {
            if !devices.contains(&c) {
                devices.push(c);
            }
        }
        let article = agreed(&es, |e| e.supplier_part_no.as_deref(), FieldId::PartOrderCode.label());
        let supplier = agreed(&es, |e| e.supplier.as_deref(), FieldId::PartSupplier.label());
        // An entry without an address says nothing against another's.
        let given = |of: fn(&Entry) -> Option<&str>, name| {
            let with: Vec<&Entry> = es.iter().copied().filter(|e| of(e).is_some()).collect();
            agreed(&with, of, name)
        };
        let datasheet = given(|e| e.datasheet.as_deref(), DATASHEET);
        let link = given(|e| e.link.as_deref(), LINK);
        let ratings = rating_cells(&es);
        let mut row = BomRow {
            location,
            qty,
            metres: first.metres && stock.is_none(),
            section: first.section,
            stock,
            overflow,
            tags,
            description: first.description.clone(),
            worked: first.worked.clone(),
            described: first.described,
            manufacturer: first.manufacturer.clone(),
            manufacturer_part_no: first.manufacturer_part_no.clone(),
            article,
            supplier,
            datasheet,
            link,
            pack_size: es.iter().fold(PackSizes::default(), |mut all, e| {
                all.add(&e.pack_size);
                all
            }),
            ratings,
            entries: es.iter().map(|e| (e.owner, e.line)).collect(),
            roles: es.iter().filter_map(|e| e.role.clone()).collect(),
            item: es.iter().all(|e| e.is_item()),
            devices,
            ..BomRow::default()
        };
        if es.len() > 1 {
            let words = |e: &&Entry| Words {
                manufacturer: e.manufacturer.clone(),
                manufacturer_part_no: e.manufacturer_part_no.clone(),
                description: e.description.clone(),
                worked: e.worked.clone(),
                described: e.described,
            };
            row.worded(es.iter().map(words).collect());
        }
        row
    }

    /// What the entries `es` of one part add up to: their quantities, or the pieces of its stock length their cuts take.
    fn amount(&self, es: &[&Entry]) -> Amount {
        if let Some(length) = es.first().and_then(|e| e.stock) {
            let stock = cuts::Stock::new(length, self.saw_cut, es.iter().flat_map(|e| e.cuts()).collect());
            return Amount { qty: Qty::count(stock.pieces()), overflow: false, stock: Some(stock) };
        }
        let (mut qty, mut overflow) = (Qty(0), false);
        for e in es {
            match e.total().and_then(|t| qty.checked_add(t)) {
                Some(q) => qty = q,
                None => overflow = true,
            }
        }
        Amount { qty, overflow, stock: None }
    }

    /// Nested layout: the rows of `c`'s part lines, unmerged, in line order; its consumables are not among them.
    /// The part lines of connector `c` under its half tagged `tag` (nested layout).
    pub(super) fn line_rows_of_half(&self, c: DeviceId, tag: &str, location: &Option<String>) -> Vec<BomRow> {
        let o = Owner::Device(c);
        let mine: BTreeSet<u8> = self.entries.range((o, 1)..=(o, u8::MAX)).filter(|(_, e)| e.tag == tag).map(|(k, _)| k.1).collect();
        self.line_rows(c, location).into_iter().filter(|r| r.line.is_some_and(|n| mine.contains(&n))).collect()
    }

    pub(super) fn line_rows(&self, c: DeviceId, location: &Option<String>) -> Vec<BomRow> {
        self.entries
            .range((Owner::Device(c), 1)..=(Owner::Device(c), u8::MAX))
            .filter(|(_, e)| !e.consumable())
            .map(|(_, e)| {
                let Amount { qty, overflow, stock } = self.amount(&[e]);
                BomRow {
                    location: location.clone(),
                    qty: if overflow { e.qty } else { qty },
                    metres: e.metres && stock.is_none(),
                    stock,
                    overflow,
                    tags: if e.per_sub() { e.tags() } else { Vec::new() },
                    devices: vec![c],
                    description: e.description.clone(),
                    worked: e.worked.clone(),
                    described: e.described,
                    manufacturer: e.manufacturer.clone(),
                    manufacturer_part_no: e.manufacturer_part_no.clone(),
                    article: e.supplier_part_no.clone().map(Agreed::All),
                    supplier: e.supplier.clone().map(Agreed::All),
                    datasheet: e.datasheet.clone().map(Agreed::All),
                    link: e.link.clone().map(Agreed::All),
                    pack_size: e.pack_size.clone(),
                    entries: vec![(Owner::Device(c), e.line)],
                    roles: e.role.iter().cloned().collect(),
                    line: Some(e.line),
                    kit: e.kit.clone(),
                    ..BomRow::default()
                }
            })
            .collect()
    }

    /// The BOM rows: devices, and each strip per terminal type;
    /// Part lines and items, in the project's layout (`bom.lines`).
    pub fn bom(&self, group: Group) -> Vec<BomRow> {
        self.bom_with(group, self.view.nested)
    }

    /// The BOM rows in the flat or nested layout (nested is By location only): what the devices and items buy, the wires and
    /// cables, then the Consumables; each with its Order qty, but in the nested layout, where a part has several rows.
    pub fn bom_with(&self, group: Group, nested: bool) -> Vec<BomRow> {
        let rows = self.all_rows(group, nested);
        match group {
            Group::Location if nested => rows,
            Group::Location => self.with_orders(rows, |r| self.at_location(r.location.as_deref())),
            Group::Part => self.with_orders(rows, |_| Some(BomGroup::Project)),
        }
    }

    /// The BOM's rows in its sections' order, with no order put on them.
    fn all_rows(&self, group: Group, nested: bool) -> Vec<BomRow> {
        let mut rows = self.bom_rows_with(group, nested);
        let used_up = rows.split_off(rows.iter().position(BomRow::consumable).unwrap_or(rows.len()));
        rows.extend(self.wires_and_cables());
        rows.extend(used_up);
        rows
    }

    /// The BOM's rows but the wires and cables, the Consumables last.
    pub(super) fn bom_rows_with(&self, group: Group, nested: bool) -> Vec<BomRow> {
        match group {
            Group::Location if nested => self.nested_rows(),
            Group::Location => {
                let sets = self.gathered(&self.by_location);
                let mut v: Vec<(LocKey, EntrySort, BomRow)> = sets
                    .iter()
                    .filter_map(|((lk, _), set)| {
                        let first = set.iter().next()?.clone();
                        Some((lk.clone(), first, self.entry_row(set, lk.location())))
                    })
                    .collect();
                v.extend(self.other_rows().map(|(sort, r)| {
                    let r = self.gathered_row(r);
                    (r.loc_key(), sort, r)
                }));
                v.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
                let pieces = v.into_iter().map(|(group, _, row)| Piece { group, at: BTreeMap::new(), row });
                one_row_per_part(pieces).into_iter().map(|p| p.row).collect()
            }
            Group::Part => {
                let mut v: Vec<(EntrySort, Piece<()>)> = self
                    .by_part
                    .values()
                    .filter_map(|set| Some((set.iter().next()?.clone(), self.entry_piece((), set))))
                    .chain(self.other_rows().map(|(sort, r)| (sort, other_piece((), r))))
                    .collect();
                v.sort_by(|a, b| (a.1.row.section, &a.0).cmp(&(b.1.row.section, &b.0)));
                one_row_per_part(v.into_iter().map(|(_, p)| p)).into_iter().map(Piece::with_locations).collect()
            }
        }
    }

    /// The row of `set`, listed in `group`, with how many of its entries each location has.
    fn entry_piece<K>(&self, group: K, set: &BTreeSet<EntrySort>) -> Piece<K> {
        let mut at: BTreeMap<LocKey, usize> = BTreeMap::new();
        // The ferrules on the wires are at no location, and none is missing.
        let placed = set.iter().filter(|e| !matches!(e.2, Owner::Ferrules(_)));
        for e in placed.filter_map(|(_, _, c, n)| self.entries.get(&(*c, *n))) {
            *at.entry(e.loc_key()).or_default() += 1;
        }
        Piece { group, at, row: self.entry_row(set, None) }
    }

    /// Every row that is no entry's, with its place among them: each strip's terminal types and accessories, and each
    /// connector half.
    fn other_rows(&self) -> impl Iterator<Item = (EntrySort, BomRow)> + '_ {
        self.half_groupings.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let strips = self.strips.strips.values().flat_map(|s| {
            let sort = (false, tag_key(&s.tag), Owner::Device(s.component), 0);
            self.strip_bom(s, s.location.clone()).into_iter().map(move |r| (sort.clone(), r))
        });
        strips.chain(self.connectors.iter().flat_map(|(c, rows)| {
            rows.iter().map(|r| ((false, tag_key(r.tags.first().map_or("", String::as_str)), Owner::Device(*c), 0), r.clone()))
        }))
    }

    /// The nested layout by location: each device with part lines on a row of its own, its lines under it.
    fn nested_rows(&self) -> Vec<BomRow> {
        let sets = self.gathered(&self.nested);
        let mut v: Vec<(LocKey, EntrySort, Vec<BomRow>)> = sets
            .iter()
            .filter_map(|((lk, pk), set)| {
                let first = set.iter().next()?.clone();
                let loc = lk.location();
                let mut rows = vec![self.entry_row(set, loc.clone())];
                // A device row of its own is followed by its lines; one among the Consumables is not.
                if let (Some((Owner::Device(c), 0)), false) = (pk.3, lk.section == Section::Consumables) {
                    let halves = self.headed_halves(c);
                    // A connector's line whose half is somewhere else is listed there.
                    let elsewhere = |e: &Entry| halves.contains(&e.tag.as_str()) || self.listed_at(e.location.as_deref()) != loc.as_deref();
                    let not_here = |r: &BomRow| r.line.and_then(|n| self.entry(Owner::Device(c), n)).is_some_and(elsewhere);
                    rows.extend(self.line_rows(c, &loc).into_iter().filter(|r| !not_here(r)));
                }
                Some((lk.clone(), first, rows))
            })
            .collect();
        for s in self.strips.strips.values() {
            let sort = (false, tag_key(&s.tag), Owner::Device(s.component), 0);
            let at = self.listed_at(s.location.as_deref()).map(str::to_string);
            let (used_up, mut rows): (Vec<BomRow>, Vec<BomRow>) = self.strip_bom(s, at.clone()).into_iter().partition(BomRow::consumable);
            rows.extend(self.line_rows(s.component, &at));
            v.push((loc_key(at.as_deref()), sort.clone(), rows));
            v.extend(used_up.into_iter().map(|r| (r.loc_key(), sort.clone(), vec![r])));
        }
        // One row per drawn half, grouped like devices, each followed by its part lines (`part.<n>.half`).
        self.half_groupings.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        for (r, halves) in group_halves(self.connectors.values().flatten().map(|r| self.gathered_row(r.clone()))) {
            let first = r.tags.first().map_or_else(|| tag_key(""), |t| tag_key(t));
            let sort = (false, first, Owner::Device(r.devices.first().copied().unwrap_or(DeviceId(0))), 0);
            let mut rows = vec![r.clone()];
            for (c, tag) in &halves {
                rows.extend(self.line_rows_of_half(*c, tag, &r.location));
            }
            v.push((r.loc_key(), sort, rows));
        }
        // The part lines of a device (or connector half) with nothing bought of its own, which has no row to follow:
        // each under its own tag.
        v.extend(self.unheaded_lines());
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        v.into_iter().flat_map(|(_, _, r)| r).collect()
    }

    /// The tags of connector `c`'s halves that have a row of their own: their part lines follow that row.
    fn headed_halves(&self, c: DeviceId) -> Vec<&str> {
        self.connectors.get(&c).into_iter().flatten().flat_map(|r| r.tags.iter().map(String::as_str)).collect()
    }

    /// Nested layout: the part lines with no row to follow (their device, or their connector half, buys nothing of its
    /// own, so it has no row, or the connector's row is at another location), each tagged with its device's or half's
    /// tag and sorted as that row would be.
    fn unheaded_lines(&self) -> Vec<(LocKey, EntrySort, Vec<BomRow>)> {
        let mut out = Vec::new();
        // A strip's lines follow its terminals; a main part among the Consumables is no row to follow.
        let with_lines = self.entries.keys().filter(|(_, n)| *n > 0).filter_map(|(o, _)| o.device());
        for c in with_lines.filter(|c| !self.strips.strips.contains_key(c)).collect::<BTreeSet<_>>() {
            let o = Owner::Device(c);
            let headed = self.headed_halves(c);
            let main = self.entry(o, 0).filter(|m| !m.consumable()).map(|m| self.listed_at(m.location.as_deref()));
            for (k, e) in self.entries.range((o, 1)..=(o, u8::MAX)) {
                let at = self.listed_at(e.location.as_deref());
                if headed.contains(&e.tag.as_str()) || main == Some(at) {
                    continue;
                }
                let Some(mut r) = self.line_rows(c, &at.map(str::to_string)).into_iter().find(|r| r.line == Some(k.1)) else { continue };
                r.tags = if e.tag.is_empty() { Vec::new() } else { vec![e.tag.clone()] };
                out.push((self.gathered_key(&e.loc_key()), (false, tag_key(&e.tag), o, k.1), vec![r]));
            }
        }
        out
    }

    /// One BOM entry.
    pub fn entry(&self, c: Owner, line: u8) -> Option<&Entry> {
        self.entries.get(&(c, line))
    }

    /// The entries of device `c` (main part first, then its part lines).
    pub fn entries_of(&self, c: DeviceId) -> impl Iterator<Item = &Entry> {
        let o = Owner::Device(c);
        self.entries.range((o, 0)..=(o, u8::MAX)).map(|(_, e)| e)
    }

    /// The supplier part numbers of part key of entry `(c, line)`, most common first.
    pub fn article_values(&self, c: Owner, line: u8) -> Vec<(String, usize)> {
        let Some(pk) = self.entries.get(&(c, line)).map(Entry::part_key) else { return Vec::new() };
        let mut v: Vec<(String, usize)> = self.articles.get(&pk).map(|m| m.iter().map(|(a, n)| (a.clone(), *n)).collect()).unwrap_or_default();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        v
    }

    /// The wire rows, sorted by wire number naturally, then conductor ID.
    pub fn wires(&self) -> Vec<&WireRow> {
        let mut v: Vec<&WireRow> = self.wires.values().collect();
        v.sort_by(|a, b| name_key(a.wire_number.as_deref()).cmp(&name_key(b.wire_number.as_deref())).then(a.conductor.cmp(&b.conductor)));
        v
    }

    /// The wire rows in no order, for a count (no sort).
    pub fn wires_unordered(&self) -> impl Iterator<Item = &WireRow> {
        self.wires.values()
    }

    /// The cable rows in no order, for a count (no sort).
    pub fn cables_unordered(&self) -> impl Iterator<Item = &CableRow> {
        self.cables.values()
    }

    /// The cable rows, sorted by tag naturally.
    pub fn cables(&self) -> Vec<&CableRow> {
        self.sorts.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let mut v: Vec<&CableRow> = self.cables.values().collect();
        v.sort_by(|a, b| name_key(a.tag.as_deref()).cmp(&name_key(b.tag.as_deref())).then(a.cable.cmp(&b.cable)));
        v
    }

    /// One wire's row.
    pub fn wire(&self, w: WireId) -> Option<&WireRow> {
        self.wires.get(&w)
    }

    /// The rows whose places from 1 are the Item numbers a BOM ref points to: in a person's own order when there is one, else
    /// the parts list's as its ready-made report has them.
    fn numbered(&self, doc: &Document, own: bool) -> Vec<BomRow> {
        if own {
            return self.own_rows().to_vec();
        }
        match self.listed(doc, ecad_model::objects::report::PARTS_LIST).map(|l| l.of.clone()) {
            Some(RowsOf::Parts(_, rows)) => rows,
            _ => Vec::new(),
        }
    }

    /// The Item numbers of the rows that list each thing on the ready-made parts list: a device's main
    /// part's row, or for a terminal strip the rows of its terminals; the row of what a panel layout draws. An accessory's
    /// row is not its device's own; what has no row is not in it.
    pub fn item_numbers(&self, doc: &Document) -> BTreeMap<Owner, Vec<usize>> {
        let mut out: BTreeMap<Owner, Vec<usize>> = BTreeMap::new();
        for (item, r) in (1..).zip(self.numbered(doc, self.has_own_order())) {
            for d in &r.devices {
                let own = |(o, _): &&(Owner, u8)| *o == Owner::Device(*d);
                let main = match r.entries.iter().filter(own).map(|(_, line)| *line).min() {
                    Some(line) => line == 0,
                    None => r.accessory.is_none(),
                };
                if main {
                    out.entry(Owner::Device(*d)).or_default().push(item);
                }
            }
            for (o, _) in r.entries.iter().filter(|(o, _)| matches!(o, Owner::Enclosure(_) | Owner::PanelItem(_))) {
                out.entry(*o).or_default().push(item);
            }
        }
        out
    }

    /// Gives each of `rows`, grouped however they are, the Item numbers of the parts list's rows for the same things: the
    /// same part lines, or the same part or accessory of the same device. `own`: the numbers of a person's own order.
    pub(crate) fn number<'r>(&self, doc: &Document, own: bool, rows: impl IntoIterator<Item = &'r mut BomRow>) {
        let page = self.numbered(doc, own);
        if own {
            // One number for a part, wherever its rows are.
            let of = |r: &BomRow| r.row_id(ecad_model::objects::bom::BomGroup::Project).map(|id| id.part);
            let by_part: BTreeMap<_, usize> = (1..).zip(&page).filter_map(|(item, r)| Some((of(r)?, item))).collect();
            for r in rows {
                r.items = of(r).and_then(|p| by_part.get(&p).copied()).into_iter().collect();
            }
            return;
        }
        let mut by_entry: BTreeMap<(Owner, u8), usize> = BTreeMap::new();
        let mut by_part: BTreeMap<String, Vec<(usize, &BomRow)>> = BTreeMap::new();
        for (item, r) in (1..).zip(&page) {
            by_entry.extend(r.entries.iter().map(|e| (*e, item)));
            by_part.entry(same_text(r.manufacturer_part_no.as_deref())).or_default().push((item, r));
        }
        for r in rows {
            let same = |o: &BomRow| {
                let shared = if r.devices.is_empty() { o.devices.is_empty() } else { r.devices.iter().any(|d| o.devices.contains(d)) };
                same_text(o.manufacturer.as_deref()) == same_text(r.manufacturer.as_deref())
                    && o.accessory == r.accessory
                    && o.line == r.line
                    && shared
            };
            let alike = by_part.get(&same_text(r.manufacturer_part_no.as_deref())).into_iter().flatten().filter(|(_, o)| same(o)).map(|(i, _)| *i);
            let items: BTreeSet<usize> = r.entries.iter().filter_map(|e| by_entry.get(e).copied()).chain(alike).collect();
            r.items = items.into_iter().collect();
        }
    }

    /// The BOM ref of each thing on the BOM: its Item numbers ([`ReportModels::item_numbers`]) in words (`7`, `7, 9`,
    /// `7–10`).
    pub fn bom_refs(&self, doc: &Document) -> BTreeMap<Owner, String> {
        self.item_numbers(doc).into_iter().map(|(d, n)| (d, runs(&n))).collect()
    }

    /// The parts of the whole project as `by` splits them, each row with what it is listed under (`None`: what has none) and
    /// its Order qty.
    pub fn parts_by(&self, doc: &Document, by: Split) -> Vec<(Option<String>, BomRow)> {
        match by {
            Split::Location => self.bom_with(Group::Location, false).into_iter().map(|r| (r.location.clone(), r)).collect(),
            Split::None => self.bom_with(Group::Part, false).into_iter().map(|r| (None, r)).collect(),
            Split::Function | Split::DeviceType | Split::Supplier => {
                let rows = self.split_rows(doc, by, self.view.setup.roll_up, None);
                rows.into_iter()
                    .map(|(key, r)| {
                        let at = self.split_group(by, r.section, key.as_deref());
                        (key, self.with_order(r, at))
                    })
                    .collect()
            }
        }
    }

    /// The group an order typed on a row that `by` lists under `key` is kept by.
    fn split_group(&self, by: Split, section: Section, key: Option<&str>) -> Option<BomGroup> {
        match (by, key) {
            (Split::Supplier, None) => Some(BomGroup::Supplier(None)),
            // A text past the bounds names no group.
            (Split::Supplier, Some(k)) => ecad_model::objects::bom::RowText::new(&k.trim().to_lowercase()).ok().map(|t| BomGroup::Supplier(Some(t))),
            (Split::None, _) => Some(BomGroup::Project),
            (Split::Location, k) => self.at_location(k),
            _ if section != Section::Parts => Some(BomGroup::Project),
            (Split::Function, Some(k)) => self.function_ids.get(k).map(|id| BomGroup::Function(Some(*id))),
            (Split::Function, None) => Some(BomGroup::Function(None)),
            (Split::DeviceType, k) => Some(BomGroup::DeviceType(k.and_then(group_labelled))),
        }
    }

    /// Every part with a row for each value `by` takes of what has it, and what the row is listed under; its locations are
    /// rolled up to `level`. `within`: only what is at a location it holds, and then no wires and cables, which are the whole
    /// project's. The Consumables are split by location and by supplier alone. The parts first, then the wires and cables,
    /// then the Consumables.
    pub(crate) fn split_rows(
        &self, doc: &Document, by: Split, level: crate::defaults::bom::RollUp, within: Option<&dyn Fn(&str) -> bool>,
    ) -> Vec<(Option<String>, BomRow)> {
        let of_device = |c: DeviceId| -> Option<String> {
            match by {
                Split::Function => crate::locations::resolve_function(doc, c).value,
                Split::DeviceType => doc.devices().get(&c).map(|d| d.device_type.group().label().to_string()),
                Split::None | Split::Location | Split::Supplier => None,
            }
        };
        let at = |location: Option<&str>| location.map(|l| crate::defaults::bom::place(level, l).to_string());
        let holds = |location: Option<&str>| within.is_none_or(|f| location.is_some_and(f));
        let splits = |section: Section| section == Section::Parts || matches!(by, Split::Location | Split::Supplier);
        let mut out: Vec<(EntrySort, Piece<Option<String>>)> = Vec::new();
        for (part, set) in &self.by_part {
            let mut split: BTreeMap<Option<String>, BTreeSet<EntrySort>> = BTreeMap::new();
            for e in set {
                let Some(entry) = self.entries.get(&(e.2, e.3)).filter(|x| holds(x.location.as_deref())) else { continue };
                let key = match (by, e.2) {
                    _ if !splits(part.5) => None,
                    (Split::Location, _) => at(entry.location.as_deref()),
                    (Split::Supplier, _) => entry.supplier.clone(),
                    (_, Owner::Device(c)) => of_device(c),
                    (Split::Function, Owner::Loose(id)) => self.item_functions.get(&id).cloned(),
                    _ => None,
                };
                split.entry(key).or_default().insert(e.clone());
            }
            for (key, subset) in split {
                let Some(first) = subset.iter().next().cloned() else { continue };
                out.push((first, self.entry_piece(key, &subset)));
            }
        }
        for (sort, r) in self.other_rows().filter(|(_, r)| holds(r.location.as_deref())) {
            let key = match by {
                _ if !splits(r.section) => None,
                Split::Location => at(r.location.as_deref()),
                Split::Supplier => r.supplier.as_ref().map(|s| s.text().to_string()),
                _ => r.devices.first().and_then(|c| of_device(*c)),
            };
            out.push((sort, other_piece(key, r)));
        }
        if within.is_none() {
            for (i, r) in (0u8..=u8::MAX).cycle().zip(self.wires_and_cables()) {
                let key = if by == Split::Supplier { r.supplier.as_ref().map(|s| s.text().to_string()) } else { None };
                let sort = (true, tag_key(""), Owner::Device(DeviceId(0)), i);
                out.push((sort, Piece { group: key, at: BTreeMap::new(), row: r }));
            }
        }
        // Keyed groups first in key order, then what has no key; a stable sort, so the wires and cables keep their order.
        out.sort_by(|(sa, a), (sb, b)| {
            let rank = |p: &Piece<Option<String>>| (p.row.section, p.group.is_none(), p.group.clone());
            rank(a).cmp(&rank(b)).then_with(|| if a.row.section == Section::WiresAndCables { std::cmp::Ordering::Equal } else { sa.cmp(sb) })
        });
        let rows = one_row_per_part(out.into_iter().map(|(_, p)| p)).into_iter();
        rows.map(|p| {
            let key = p.group.clone();
            let row = match by {
                Split::Location => BomRow { location: key.clone(), ..p.row },
                _ if p.row.section == Section::WiresAndCables => p.row,
                _ => p.with_locations(),
            };
            (key, row)
        })
        .collect()
    }
}

/// What a part has a row of its own for in each value of: with [`Split::None`], one row with the total.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Split {
    None,
    Location,
    Function,
    DeviceType,
    /// As typed for the part where it is used.
    Supplier,
}

/// The device type shown as `label`.
pub(crate) fn group_labelled(label: &str) -> Option<ecad_model::objects::devices::DeviceGroup> {
    use ecad_model::Word;
    ecad_model::objects::devices::DeviceGroup::ALL.iter().copied().find(|g| g.label() == label)
}

/// What a row's entries add up to.
struct Amount {
    qty: Qty,
    /// The sum overflowed: `qty` is its last good value.
    overflow: bool,
    stock: Option<cuts::Stock>,
}

/// Row `r` of a strip or a connector half, listed in `group`, counted once at its location.
fn other_piece<K>(group: K, r: BomRow) -> Piece<K> {
    Piece { group, at: BTreeMap::from([(loc_key(r.location.as_deref()), 1)]), row: r }
}

/// Per rating field word any of the entries `es` has: the value all of them share, or which differ.
fn rating_cells<'e>(es: &[&'e Entry]) -> Vec<(&'static str, Agreed)> {
    let mut words: Vec<&'static str> = Vec::new();
    for (w, _) in es.iter().flat_map(|e| e.ratings.iter()) {
        if !words.contains(w) {
            words.push(w);
        }
    }
    words
        .into_iter()
        .filter_map(|w| {
            let label = crate::reports::bom::rating_column_label(w);
            let value = |e: &'e Entry| e.ratings.iter().find(|(x, _)| *x == w).map(|(_, v)| v.as_str());
            Some((w, agreed(es, value, label)?))
        })
        .collect()
}

/// The value `of` gives every entry of `es`, or, when two differ (an entry with none counts),
/// `what` and each value with the entries that have it, in first-seen order. `None` when no
/// entry has a value.
fn agreed<'e>(es: &[&'e Entry], of: impl Fn(&'e Entry) -> Option<&'e str>, label: &str) -> Option<Agreed> {
    let who = |e: &Entry| match (e.is_item(), e.owner) {
        (false, _) => e.device_words(),
        (true, Owner::Loose(_)) if !e.spans.is_empty() => e.spans.join(", "),
        (true, _) => e.description.clone().unwrap_or_else(|| "an item".into()),
    };
    Agreed::of(es.iter().map(|e| (of(e), who(e))), label)
}

/// `7, 9`, and three or more in a row as `7–10`.
pub(crate) fn runs(n: &[usize]) -> String {
    let mut out: Vec<(usize, usize)> = Vec::new();
    for i in n {
        match out.last_mut() {
            Some((_, to)) if *to + 1 == *i => *to = *i,
            _ => out.push((*i, *i)),
        }
    }
    let words = |(a, b): (usize, usize)| match b - a {
        0 => a.to_string(),
        1 => format!("{a}, {b}"),
        _ => format!("{a}\u{2013}{b}"),
    };
    out.into_iter().map(words).collect::<Vec<_>>().join(", ")
}

/// `n` things that take `each` of a part (at most 9 999 each, of at most a strip's positions: never near an overflow).
fn times(each: Qty, n: usize) -> Qty {
    each.checked_mul(n).unwrap_or(each)
}
