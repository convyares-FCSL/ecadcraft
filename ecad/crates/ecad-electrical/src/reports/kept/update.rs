//! Keeping the report models up to date: what an edit's effects change, row by row (the update map in [`super`]).

use super::*;
use crate::checks::{Fill, Sentence};

impl ReportModels {
    /// Recompute what `n` names on `doc` (the state after), with text measured in `m`.
    pub(crate) fn update(&mut self, doc: &Document, n: Noted, m: &dyn Look) {
        let Noted { rows, late, plc, strips, numbers, placed, positions } = n;
        self.numbers_moved = numbers;
        let rows_before = self.checks_changed;
        let before = self.generated_sheets(doc);
        self.update_rows(doc, Rows { scope: rows, late, plc, placed, positions }, m);
        // Right after the strips, also when no row was in scope.
        self.strip_pages.update(doc, strips, &self.strips);
        if numbers || self.generated_sheets(doc) != before {
            self.refresh_continuation(doc);
            self.revision += 1;
        }
        self.set_choice(doc, rows_before);
    }

    pub(super) fn update_rows(&mut self, doc: &Document, rows: Rows, m: &dyn Look) {
        let Rows { mut scope, late, plc, placed, positions } = rows;
        // What this update changes, for the generated pages that depend on it.
        self.last_cables_changed = false;
        self.strips.last_changed.clear();
        // The PLC model is built again after every commit (it keeps no update map).
        if self.plc.update_touched(doc, plc, m) {
            self.checks_changed += 1;
            self.revision += 1;
            self.blanks.set_plc(&self.plc);
        }
        for p in placed {
            if needs_reports(doc, p) {
                self.generated.insert(p);
            } else {
                self.generated.remove(&p);
            }
        }
        scope.close(doc);
        if scope.is_empty() {
            return;
        }
        let mut work = 0;
        self.style = doc.settings().reference_style();
        self.colour_style = doc.settings().wiring.colour_style();
        if scope.bom_view {
            self.view = BomView::of(doc);
            self.saw_cut = bom::saw_cut(doc);
        }
        if scope.orders || scope.lists || !scope.renamed.is_empty() {
            self.set_orders(doc);
        }
        for k in &scope.potentials {
            scope.wires.extend(self.by_potential.get(k).into_iter().flatten().copied());
        }
        if scope.all_wires {
            scope.wires.extend(self.wires.keys().copied());
        }
        if scope.sheet {
            let own = |p: &PageId| doc.pages().get(p).is_some_and(|x| x.sheet.is_some());
            scope.route_pages.extend(doc.page_order().iter().filter(|p| !own(p)).copied());
        }
        if scope.project_location {
            scope.loose.extend(self.from_project.iter().copied());
            scope.loose.extend(self.from_none.iter().copied());
        }
        scope.wires.extend(late.wires);
        // A connector naming or description default reaches the
        // connectors inheriting it (their half rows); a naming key also their pins' wire rows.
        for k in &scope.connector_keys {
            let naming = crate::defaults::connectors::is_naming_key(k);
            let own = |c: &DeviceId| naming && doc.devices().get(c).is_some_and(|x| x.properties.contains_key(k.as_str()));
            let inheriting: Vec<DeviceId> = self.connectors.keys().filter(|c| !own(c)).copied().collect();
            for c in inheriting {
                scope.devices.insert(c);
                if crate::defaults::connectors::is_naming_key(k) {
                    for (t, _) in doc.connection_points_of(c) {
                        scope.wires.extend(doc.ends_at(t).into_iter().map(|(w, _)| w));
                    }
                }
            }
        }
        for k in scope.strip_keys.iter().filter(|k| crate::defaults::terminal_blocks::is_label_key(k)) {
            for c in self.strips.inheriting(k) {
                for (t, _) in doc.connection_points_of(c) {
                    scope.wires.extend(doc.ends_at(t).into_iter().map(|(w, _)| w));
                }
            }
        }
        for id in &scope.loose {
            self.set_loose(doc, *id);
            work += 1;
        }
        for id in &scope.enclosures {
            self.set_enclosure(doc, *id);
            work += 1;
        }
        for id in &scope.panel_items {
            self.set_panel_item(doc, *id);
            work += 1;
        }
        let mut cache = BoxCache::default();
        for c in &scope.devices {
            let before = self.devices.get(c).map(|d| (d.tag.clone(), d.location.value.clone()));
            self.set_device(doc, *c, &mut cache);
            work += 1;
            let after = self.devices.get(c).map(|d| (d.tag.clone(), d.location.value.clone()));
            if before != after {
                for (t, _) in doc.connection_points_of(*c) {
                    scope.wires.extend(doc.ends_at(t).into_iter().map(|(w, _)| w));
                }
            }
        }
        for p in &scope.route_pages {
            if doc.pages().contains_key(p) {
                for r in doc.routes_on(*p).filter_map(|r| doc.routes().get(&r)) {
                    for t in r.points_landed() {
                        scope.wires.extend(doc.ends_at(t).into_iter().map(|(w, _)| w));
                    }
                }
            }
        }
        // Page positions and numbers only when a wire is in scope.
        let mut cx = if scope.wires.is_empty() { None } else { Some(PageCx::of(doc)) };
        for (w, cx) in scope.wires.iter().zip(std::iter::repeat_with(|| cx.as_ref()).flatten()) {
            self.set_wire(doc, *w, cx);
            work += 1;
            scope.cables.extend(doc.cables_of(*w));
        }
        for k in &scope.cables {
            self.set_cable(doc, *k);
            work += 1;
        }
        for p in &scope.pages {
            self.set_box_checks(doc, *p);
        }
        // The strips these rows touch.
        let mut pages = scope.route_pages.clone();
        pages.extend(positions.changed(doc));
        let mut strips = std::mem::take(&mut self.strips);
        let which = strips.touched(
            doc,
            &crate::terminal_strips::strip_model::StripScope {
                devices: &scope.devices,
                wires: &scope.wires,
                cables: &scope.cables,
                pages: &pages,
                project_keys: &scope.strip_keys,
            },
        );
        if strips.note_devices(doc, &scope.devices) {
            self.checks_changed += 1;
        }
        let acc_only = strips.touched_acc(doc, &scope.strip_keys, scope.strip_defaults.as_ref(), &which);
        if which.is_empty() {
            strips.last_work = 0;
            strips.last_changed.clear();
        } else {
            // The page positions worked out for the wires, if they were (O(pages) once). Counted
            // in the strips' own `last_work`, not in the rows'.
            let cx = cx.get_or_insert_with(|| PageCx::of(doc));
            strips.recompute(doc, &which, self, cx);
        }
        // A project default reaches only its inheriting strips' accessories.
        if !acc_only.is_empty() {
            strips.recompute_acc(doc, &acc_only);
        }
        // Strip Checks rows read from the strips just recomputed.
        if !strips.last_changed.is_empty() {
            self.checks_changed += 1;
        }
        self.strips = strips;
        // The required-blank counts of the types this commit touched.
        if scope.definitions {
            let n = crate::symbols::starter_update::stale(doc).len();
            if n != self.stale_starters {
                self.stale_starters = n;
                self.checks_changed += 1;
            }
        }
        let touched = crate::required_fields::blanks::Touched {
            devices: !scope.devices.is_empty(),
            items: !scope.loose.is_empty(),
            panel: !scope.enclosures.is_empty() || !scope.panel_items.is_empty(),
            cables: !scope.cables.is_empty() || scope.styles,
            pages: !scope.pages.is_empty(),
            designations: scope.lists,
            rules: scope.rules,
        };
        let wires_touched = !scope.wires.is_empty() || scope.all_wires;
        let wires = wires_touched.then(|| self.wires.values().map(super::wire_blanks));
        let mut blanks = std::mem::take(&mut self.blanks);
        if scope.rules {
            self.field_names = crate::required_fields::renamed(doc);
        }
        let mut changed = blanks.recount(doc, touched, &self.devices, wires);
        changed |= blanks.set_kept(self.cable_checks[2], &self.strips);
        self.blanks = blanks;
        if changed {
            self.checks_changed += 1;
        }
        self.last_work = work;
        self.revision += 1;
        self.refresh_order_checks(doc);
    }

    /// Verify mode: the kept strips against a rebuild on `doc`; a
    /// difference is put right and described (a bug, for the event log).
    pub fn verify_strips_with(&mut self, doc: &Document) -> Option<String> {
        let built = crate::terminal_strips::strip_model::Strips::build(doc, self, &PageCx::of(doc));
        // The graphic pages' kept data is built from the kept strips after every
        // commit (no update map), so it follows them.
        if self.strips.same_as(&built) {
            return None;
        }
        let work = self.strips.last_work;
        self.strips = built;
        self.strips.last_work = work;
        // The page layout follows the rebuilt strips.
        self.strip_pages.adopt(crate::terminal_strips::pages::StripPages::build(doc, &self.strips));
        Some("the terminal strip model was out of step; rebuilt".to_string())
    }

    pub(super) fn remove_device(&mut self, c: DeviceId) {
        self.remove_connector(c);
        self.devices.remove(&c);
    }

    /// Take every entry of `c` (a device, or an item) out of the rows and counts.
    pub(super) fn remove_entries(&mut self, c: Owner) {
        if let Owner::Loose(id) = c {
            self.from_project.remove(&id);
            self.from_none.remove(&id);
            self.item_functions.remove(&id);
        }
        let keys: Vec<(Owner, u8)> = self.entries.range((c, 0)..=(c, u8::MAX)).map(|(k, _)| *k).collect();
        for k in keys {
            let Some(e) = self.entries.remove(&k) else { continue };
            let (sort, pk, lk) = (e.sort(), e.part_key(), e.loc_key());
            self.cut_too_long.remove(&k);
            if remove_from(&mut self.by_location, &(lk.clone(), pk.clone()), &sort) {
                count_down(&mut self.loc_rows, &lk);
            }
            remove_from(&mut self.by_part, &pk, &sort);
            if e.line == 0 || e.consumable() {
                let nk = (lk.clone(), self.nested_key(&e, &pk));
                if remove_from(&mut self.nested, &nk, &sort) {
                    count_down(&mut self.loc_nested_rows, &lk);
                }
            } else {
                count_down(&mut self.loc_lines, &lk);
            }
            if e.is_item() || e.line > 0 {
                self.checks_changed += 1;
            }
            if let Some(a) = &e.article_number
                && e.part_number.is_some()
            {
                let set = self.articles.entry(pk.clone()).or_default();
                if let Some(n) = set.get_mut(a) {
                    *n -= 1;
                    if *n == 0 {
                        set.remove(a);
                    }
                }
                if set.is_empty() {
                    self.articles.remove(&pk);
                }
                if self.articles.get(&pk).is_none_or(|s| s.len() < 2) && self.article_conflicts.remove(&pk) {
                    self.checks_changed += 1;
                }
            }
            if k.0.device().is_some_and(|d| self.for_missing.remove(&(d, k.1)) | self.part_twice.remove(&(d, k.1)).is_some()) {
                self.checks_changed += 1;
            }
        }
        let Owner::Device(c) = c else { return };
        if self.fuse_gaps.remove(&c).is_some() | self.inserts.remove(&c).is_some() {
            self.checks_changed += 1;
        }
    }

    /// The nested layout's row key of main part, item or consumable `e`: a device with part lines is a row of
    /// its own (its lines follow it). The Consumables are one row per part, never under a device.
    pub(super) fn nested_key(&self, e: &Entry, pk: &PartKey) -> PartKey {
        let has_lines = !e.consumable() && self.entries.range((e.owner, 1)..=(e.owner, u8::MAX)).any(|(_, l)| !l.consumable());
        if has_lines { pk.alone((e.owner, 0)) } else { pk.clone() }
    }

    /// Put `e` into the rows and counts, when it is one.
    fn extend_entry(&mut self, e: Option<Entry>) {
        if let Some(e) = e {
            self.add_entry(e);
        }
    }

    /// Put entry `e` into the rows and counts.
    pub(super) fn add_entry(&mut self, e: Entry) {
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
        if e.is_item() || e.line > 0 {
            self.checks_changed += 1;
        }
        if e.stock.is_some_and(|s| cuts::too_long(e.qty, s)) {
            self.cut_too_long.insert((e.owner, e.line), None);
            self.checks_changed += 1;
        }
        if let Some(a) = &e.article_number
            && e.part_number.is_some()
        {
            let set = self.articles.entry(pk.clone()).or_default();
            *set.entry(a.clone()).or_default() += 1;
            if set.len() > 1 && self.article_conflicts.insert(pk) {
                self.checks_changed += 1;
            }
        }
        if let (false, Some(c)) = (e.missing.is_empty(), e.owner.device()) {
            self.for_missing.insert((c, e.line));
            self.checks_changed += 1;
        }
        self.entries.insert((e.owner, e.line), e);
    }

    /// The entries of device `c` (its main part and part lines), and its fuse coverage.
    pub(super) fn set_entries(&mut self, doc: &Document, c: DeviceId, main: Option<Entry>) {
        let Some(comp) = doc.devices().get(&c) else { return };
        let (lines, _) = bom::lines(&crate::reports::accessories::as_keys(&comp.accessories));
        let (tag, location) = match self.devices.get(&c) {
            Some(d) => (d.tag.clone(), d.location.value.clone()),
            None => (String::new(), None),
        };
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
                maker: l.maker.clone(),
                part_number: l.part_number.clone(),
                article_number: l.article_number.clone(),
                supplier: l.supplier.clone(),
                packs: l.packs.clone(),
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
        // Lines first, so a main part knows (nested layout) that its device has some.
        for e in entries {
            self.add_entry(e);
        }
        let has_main = main.is_some();
        if let Some(m) = main {
            self.add_entry(m);
        }
        let sides: Vec<crate::symbols::Side> = halves.iter().map(|h| h.side).collect();
        for r in crate::reports::repeats::repeats(comp, &sides, has_main) {
            if let Some(first) = r.lines.first() {
                self.part_twice.insert((c, *first), r);
                self.checks_changed += 1;
            }
        }
        if gaps > 0 {
            self.fuse_gaps.insert(c, gaps);
            self.checks_changed += 1;
        }
        if inserts > 0 {
            self.inserts.insert(c, inserts);
            self.checks_changed += 1;
        }
    }

    /// An item's entry, function and location (its own, else the project's). An
    /// item is a loose part, read through [`ecad_model::objects::loose_part::Bom`].
    pub(super) fn set_loose(&mut self, doc: &Document, id: LoosePartId) {
        use crate::locations::designations::{Aspect, code_of, default_key};
        use ecad_model::objects::loose_part::{Bom, ItemUnit};
        self.remove_entries(Owner::Loose(id));
        let Some(p) = doc.loose_parts().get(&id) else { return };
        // Stored values are entry keys of the project's list; shown by their codes.
        let location = match p.location {
            Some(l) => code_of(doc, Aspect::Location, &l.hex()),
            None => match default_key(doc.project(), Aspect::Location) {
                Some(k) => {
                    self.from_project.insert(id);
                    code_of(doc, Aspect::Location, &k)
                }
                None => {
                    self.from_none.insert(id);
                    None
                }
            },
        };
        if let Some(f) = p.function.and_then(|f| code_of(doc, Aspect::Function, &f.hex())) {
            self.item_functions.insert(id, f);
        }
        for line in p.bom_lines() {
            let Some(section) = section_of(line.on_bom.unwrap_or(OnBom::Listed)) else { continue };
            self.add_entry(Entry {
                role: None,
                owner: Owner::Loose(id),
                line: 0,
                tag: String::new(),
                spans: Vec::new(),
                location: location.clone(),
                described: line.description.is_some(),
                description: clean(line.description),
                worked: None,
                maker: clean(line.manufacturer),
                part_number: clean(line.part_number),
                article_number: clean(line.article_number),
                supplier: clean(line.supplier),
                packs: line.packs,
                ratings: Vec::new(),
                qty: Qty(line.qty.0),
                metres: line.unit == ItemUnit::Metres,
                section,
                stock: line.stock_length.filter(|_| line.unit == ItemUnit::Metres).map(|q| Qty(q.0)),
                kit: None,
                subs: Vec::new(),
                missing: Vec::new(),
            });
        }
    }

    /// An enclosure's entry: its own part, one piece, at its location.
    pub(super) fn set_enclosure(&mut self, doc: &Document, id: ecad_model::EnclosureId) {
        use crate::locations::designations::{Aspect, code_of};
        self.remove_entries(Owner::Enclosure(id));
        let Some(e) = doc.enclosures().get(&id) else {
            self.set_panel_no_part(doc, Owner::Enclosure(id), None, false);
            return;
        };
        if !e.part.is_bought() {
            self.set_panel_no_part(doc, Owner::Enclosure(id), Some(id), e.part.on_bom != Some(OnBom::LeftOut));
            return;
        }
        self.set_panel_no_part(doc, Owner::Enclosure(id), Some(id), false);
        let location = code_of(doc, Aspect::Location, &e.location.hex());
        self.extend_entry(panel_entry(Owner::Enclosure(id), location, crate::panel::enclosure_description(e), &e.part, Qty::ONE, false));
    }

    /// Notes whether `owner` (an enclosure or panel item, of enclosure `at`; `None`: gone) has nothing bought. The
    /// row words of every such object of its enclosure, before and now, are worked out again: run numbers move when
    /// any run is added, moved or removed, and the enclosure's code with its location.
    fn set_panel_no_part(&mut self, doc: &Document, owner: Owner, at: Option<ecad_model::EnclosureId>, unbought: bool) {
        let before = self.panel_no_part.remove(&owner).map(|n| n.enclosure);
        if let (Some(e), true) = (at, unbought) {
            self.panel_no_part.insert(owner, PanelNoPart { enclosure: e, page: None, said: crate::checks::Sentence::new("") });
        }
        let touched: BTreeSet<_> = before.into_iter().chain(at).filter(|e| self.panel_no_part.values().any(|n| n.enclosure == *e)).collect();
        if touched.is_empty() && before.is_none() {
            return;
        }
        for e in touched {
            let page = crate::panel::page_of(doc, e);
            let code = doc.enclosures().get(&e).map_or_else(String::new, |enc| crate::panel::checks::code(doc, enc));
            let names = crate::panel::checks::run_names(doc, e);
            for (o, n) in self.panel_no_part.iter_mut().filter(|(_, n)| n.enclosure == e) {
                n.page = page;
                n.said = match o {
                    Owner::PanelItem(id) => {
                        let run = names.iter().find(|(i, _)| i == id).map_or_else(|| crate::checks::Sentence::new("a busbar"), |(_, n)| n.lower());
                        crate::checks::Sentence::new("{run} on {code}").with("run", run).with("code", Fill::own(code.clone()))
                    }
                    _ => crate::checks::Sentence::new("{code}'s enclosure").with("code", Fill::own(code.clone())),
                };
            }
        }
        self.checks_changed += 1;
    }

    /// A rail's, trunking run's or busbar's entry: its part, in metres of its cut length (a busbar's span), at its
    /// enclosure's location, a busbar's tagged with the devices it spans. Cut-outs and dimensions have none.
    pub(super) fn set_panel_item(&mut self, doc: &Document, id: ecad_model::PanelItemId) {
        use crate::locations::designations::{Aspect, code_of};
        self.remove_entries(Owner::PanelItem(id));
        let Some(it) = doc.panel_items().get(&id) else {
            self.set_panel_no_part(doc, Owner::PanelItem(id), None, false);
            return;
        };
        let (Some(description), Some(length), Some(part)) =
            (crate::panel::bom_description(&it.kind), crate::panel::cut_length(doc, it), crate::panel::run_part(&it.kind))
        else {
            self.set_panel_no_part(doc, Owner::PanelItem(id), Some(it.enclosure), false);
            return;
        };
        // Nothing bought: no row, a Checks row instead.
        if !part.is_bought() {
            self.set_panel_no_part(doc, Owner::PanelItem(id), Some(it.enclosure), part.on_bom != Some(OnBom::LeftOut));
            return;
        }
        self.set_panel_no_part(doc, Owner::PanelItem(id), Some(it.enclosure), false);
        let location = doc.enclosures().get(&it.enclosure).and_then(|e| code_of(doc, Aspect::Location, &e.location.hex()));
        // A cut from a stock length is never written shorter than it is drawn.
        let qty = match part.stock_length {
            Some(_) => cuts::drawn_cut(length),
            None => Qty(length.max(0.0).round().min(bom::MAX_QTY_MILLI as f64) as u64),
        };
        let spans = crate::panel::busbar_devices(doc, it)
            .into_iter()
            .map(|d| crate::devices::tags::tag_shown_of(doc, d).unwrap_or_else(|| "?".into()))
            .collect();
        self.extend_entry(panel_entry(Owner::PanelItem(id), location, description, part, qty, true).map(|e| Entry { spans, ..e }));
        if let Some(page) = self.cut_too_long.get_mut(&(Owner::PanelItem(id), 0)) {
            *page = crate::panel::page_of(doc, it.enclosure);
        }
    }

    pub(super) fn set_device(&mut self, doc: &Document, c: DeviceId, cache: &mut BoxCache) {
        self.remove_device(c);
        self.remove_entries(Owner::Device(c));
        // One with no tag (a sub-part taken off its device) is there for the parts it holds only.
        let named = locations::is_device(doc, c);
        let Some(comp) = doc.devices().get(&c).filter(|d| named || bom::holds_parts(d)) else {
            if self.no_part.remove(&c) | self.whole_and_halves.remove(&c) {
                self.checks_changed += 1;
            }
            return;
        };
        let location = locations::resolve_with(doc, c, cache);
        let goto = crate::symbols::reps::goto(doc, c, None)
            .and_then(|rid| doc.representations().get(&rid).map(|r| (rid, r.page, locations::anchor(doc, r))));
        let row = DeviceRow {
            component: c,
            tag: crate::devices::tags::tag_shown_of(doc, c).unwrap_or_default(),
            description: clean(comp.description.as_ref().map(|t| t.as_str())),
            maker: clean(comp.manufacturer()),
            part_number: clean(comp.part_number()),
            article_number: clean(comp.article_number()),
            location,
            function: locations::resolve_function(doc, c),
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
        let mut twice = false;
        if connector {
            let (rows, none): (Vec<BomRow>, Vec<BomRow>) =
                connector_rows(doc, c, cache).into_iter().partition(|r| r.maker.is_some() || r.part_number.is_some());
            // A connector bought as one part buys both halves; one with no half drawn and no part anywhere buys nothing.
            unbought = (!none.is_empty() || rows.is_empty()) && !bought;
            twice = bought && !rows.is_empty();
            self.set_connector(c, rows);
        }
        let strip = crate::terminal_strips::strip_of(doc, c).is_some();
        if !strip && !connector && !bought {
            unbought = true;
        }
        // The row names the parts, so it is worked out again with any change to the device.
        if self.whole_and_halves.remove(&c) | twice {
            self.checks_changed += 1;
        }
        if twice {
            self.whole_and_halves.insert(c);
        }
        // One left out buys nothing on purpose.
        let unbought = unbought && named && on != OnBom::LeftOut;
        if unbought != self.no_part.contains(&c) {
            if unbought {
                self.no_part.insert(c);
            } else {
                self.no_part.remove(&c);
            }
            self.checks_changed += 1;
        }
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
            maker: row.maker.clone(),
            part_number: row.part_number.clone(),
            article_number: row.article_number.clone(),
            supplier: clean(comp.supplier()),
            packs: part.packs.clone(),
            ratings: comp.device_type.rating_parts(),
            qty: Qty(part.count().0),
            metres: part.counted_in() == ecad_model::objects::loose_part::ItemUnit::Metres,
            section,
            stock: part.stock_length.filter(|_| part.counted_in() == ecad_model::objects::loose_part::ItemUnit::Metres).map(|q| Qty(q.0)),
            kit: None,
            subs: Vec::new(),
            missing: Vec::new(),
        });
        self.devices.insert(c, row);
        self.set_entries(doc, c, main);
    }

    pub(super) fn end_cell(&self, doc: &Document, t: Option<ConnectionPointId>, at: Option<(PageId, Pt)>, cx: &PageCx) -> EndCell {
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

    pub(super) fn set_wire(&mut self, doc: &Document, w: WireId, cx: &PageCx) {
        if let Some(old) = self.wires.remove(&w) {
            let k = old.potential.as_deref().unwrap_or("").trim().to_lowercase();
            if let Some(set) = self.by_potential.get_mut(&k) {
                set.remove(&w);
                if set.is_empty() {
                    self.by_potential.remove(&k);
                }
            }
        }
        let Some(cond) = doc.wires().get(&w) else { return };
        // Where its ends are drawn (book order), and the middle of the first segment of the first
        // route landing on its first point.
        let [a_at, b_at] = crate::reports::end_points(doc, w, cx);
        let mid =
            crate::wires::routes::routes_of_wire(doc, w).into_iter().filter_map(|r| doc.routes().get(&r)).min_by_key(|r| cx.pos(r.page)).and_then(
                |r| {
                    let (Some(a), Some(b)) = (r.points.first(), r.points.get(1).or(r.points.first())) else { return None };
                    Some((r.page, Pt::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0)))
                },
            );
        let mut ends = [self.end_cell(doc, Some(cond.end(End::A)), a_at, cx), self.end_cell(doc, Some(cond.end(End::B)), b_at, cx)];
        let ends_swapped = ends[1].order < ends[0].order;
        if ends_swapped {
            ends.swap(0, 1);
        }
        let [from, to] = ends;
        let conn = doc.connectivity();
        let net = conn.net_of_conductor(w).and_then(|id| conn.net(id));
        let pot = net.map(|n| ecad_model::connectivity::wiring::net_potential(doc, n));
        // The wire's category gives what the wire has none of its own.
        let draw = cx.draws.draw(doc, w);
        let cross_section = draw.cross_section.as_ref().map(|v| v.0.clone());
        let colour = draw.colour.as_ref().map(|v| v.0.to_string());
        let colour_own = draw.colour.as_ref().is_some_and(|v| v.1 == ecad_model::registry::Source::Object);
        let cross_section_own = draw.cross_section.as_ref().is_some_and(|v| v.1 == ecad_model::registry::Source::Object);
        let category = draw.category.clone().map(|id| {
            let n = ecad_model::registry::styles::name(doc, &crate::styles::wire::CATALOGUE, &id);
            (id, n)
        });
        let part = draw.category.as_ref().and_then(|id| crate::reports::supply::WirePart::of(doc, id));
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
        let part = part.filter(|_| crate::reports::wire_types::is_cut(doc, w));
        let page = mid.and_then(|(p, a)| cx.place(doc, p, a));
        let potential = pot.and_then(|p| p.name);
        self.by_potential.entry(potential.as_deref().unwrap_or("").trim().to_lowercase()).or_default().insert(w);
        self.wires.insert(
            w,
            WireRow {
                ends_swapped,
                conductor: w,
                wire_number: ecad_model::connectivity::wiring::wire_number(doc, w),
                takes_number: ecad_model::connectivity::wiring::Numbering::of(doc).cores || !ecad_model::connectivity::wiring::is_core(doc, w),
                from,
                to,
                cross_section,
                colour,
                potential,
                category,
                colour_own,
                cross_section_own,
                part,
                length: cond.length.map(|l| Qty(l.0)),
                cable,
                busbar,
                page,
                go: mid,
            },
        );
    }

    pub(super) fn set_cable(&mut self, doc: &Document, k: CableId) {
        let before = self.cables.get(&k).cloned();
        self.set_cable_row(doc, k);
        self.set_glands(doc, k);
        if self.cables.get(&k) != before.as_ref() {
            self.last_cables_changed = true;
            let rows = |r: Option<&CableRow>| -> [usize; 3] {
                r.map_or([0, 0, 0], |r| {
                    let known = r.count.offer.is_some();
                    // A cable not drawn has no core-count row, nor one whose type is its own values.
                    [usize::from(known && !r.count.over.is_empty()), r.count.twice.len(), usize::from(!known && r.drawn && !r.custom)]
                })
            };
            let (old, new) = (rows(before.as_ref()), rows(self.cables.get(&k)));
            for ((n, o), a) in self.cable_checks.iter_mut().zip(old).zip(new) {
                *n = n.saturating_sub(o) + a;
            }
            if old != new {
                self.checks_changed += 1;
            }
        }
    }

    /// The glands of cable `k`: one BOM entry per end that has one with a part, tagged with the cable, at the end's
    /// planned location, else where it is drawn; one without a part is noted for Checks.
    fn set_glands(&mut self, doc: &Document, k: CableId) {
        use crate::cables::{Side, glands};
        use crate::locations::designations::Aspect;
        for side in Side::BOTH {
            let owner = Owner::Gland(k, side);
            self.remove_entries(owner);
            let id = glands::at(doc, k, side).and_then(|at| at.gland().cloned());
            let part = id.as_ref().map(|id| glands::part(doc, id));
            // Values typed for this one gland (Custom) are left blank as the person likes.
            let custom = |id: &ecad_model::StyleRef| ecad_model::registry::styles::is_custom(doc, &crate::styles::gland::CATALOGUE, id);
            let none = id.as_ref().zip(part.as_ref()).filter(|(id, p)| !p.is_bought() && !custom(id)).map(|(id, _)| glands::size(doc, id));
            let was = match none {
                Some(size) => self.gland_no_part.insert((k, side), size.clone()).as_ref() != Some(&size),
                None => self.gland_no_part.remove(&(k, side)).is_some(),
            };
            self.checks_changed += u64::from(was);
            let (Some(id), Some(part), Some(row)) = (id, part.filter(|p| p.is_bought()), self.cables.get(&k)) else { continue };
            let drawn = match side {
                Side::From => &row.from_location,
                Side::To => &row.to_location,
            };
            // Its cores land in one place, or it has no location.
            let location = crate::cables::planned(doc, k, side, Aspect::Location).or_else(|| drawn.clone().filter(|l| !l.contains(", ")));
            let spans = vec![row.tag.clone().unwrap_or_else(|| "?".into())];
            self.extend_entry(panel_entry(owner, location, glands::bom_words(doc, &id), &part, Qty::ONE, false).map(|e| Entry { spans, ..e }));
        }
    }

    pub(super) fn set_cable_row(&mut self, doc: &Document, k: CableId) {
        let Some(cab) = doc.cables().get(&k) else {
            self.cables.remove(&k);
            return;
        };
        let p = |key: &str| clean(cab.get(key));
        // A part line field as shown: the cable's own, else its cable type's.
        let part = |f: crate::cables::CableField| clean(crate::cables::part_value(doc, k, f).map(|(v, _)| v).as_deref());
        // Cores are counted by chain; each chain is shown by its first member,
        // with the first stored label along it.
        let (heads, tails) = chain_heads(doc, k, cab);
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
        let go = doc.representations_of(Subject::Cable(k)).find_map(|(_, r)| {
            let at = r.items.first().and_then(|i| doc.items().get(i)).and_then(|i| match &i.kind {
                ecad_model::ItemKind::Primitive(ecad_model::Primitive::Line { a, .. }) => Some(*a),
                ecad_model::ItemKind::Primitive(ecad_model::Primitive::Polyline { vertices, .. }) => vertices.first().copied(),
                _ => None,
            })?;
            Some((r.page, at))
        });
        self.cables.insert(
            k,
            CableRow {
                cable: k,
                tag: p("tag"),
                kind: crate::styles::cable::of(doc, k)
                    .map(|id| ecad_model::registry::styles::name(doc, &crate::styles::cable::CATALOGUE, &id))
                    .or_else(|| p("type")),
                custom: crate::styles::custom::On::Cable(k).values(doc).is_some(),
                cores: heads.len(),
                from_location: from,
                to_location: to,
                location_reason: reason,
                maker: part(crate::cables::CableField::Maker),
                description: clean(cab.description()).or_else(|| part(crate::cables::CableField::Description)),
                part_number: part(crate::cables::CableField::PartNumber),
                type_description: part(crate::cables::CableField::Description),
                buys: crate::reports::supply::CableBuys::of(doc, k),
                length: cab.length.map(|l| l.to_string()),
                go,
                // The chains' heads, then the stored cores with no wire (spare or on a loose line).
                count: crate::cables::cores::count_cores(
                    crate::styles::cable::offer(doc, k),
                    &heads.iter().cloned().chain(cab.cores.iter().filter(|m| m.wire().is_none()).cloned()).collect::<Vec<_>>(),
                ),
                members: heads.iter().filter_map(|m| m.wire()).collect(),
                member_cores: heads.iter().map(|m| m.label_str().map(str::to_string)).collect(),
                tails,
                reversed,
                from_devices,
                to_devices,
                drawn: crate::cables::is_drawn(doc, k),
                planned: crate::cables::Side::BOTH.map(|side| crate::cables::plan_words(doc, k, side)),
                glands: crate::cables::Side::BOTH.map(|side| crate::cables::glands::size_at(doc, k, side)),
                shield: crate::cables::shield(doc, k)
                    .map(|(w, _)| w)
                    .filter(|w| *w != ecad_model::objects::styles::cable::Shield::None)
                    .map(|w| ecad_model::naming::words::Word::word(w).to_string()),
            },
        );
    }
}

impl ReportModels {
    /// Keep connector `c`'s half rows. `set_device` has taken the old ones out.
    pub(super) fn set_connector(&mut self, c: DeviceId, rows: Vec<BomRow>) {
        self.connectors.insert(c, rows);
    }

    pub(super) fn remove_connector(&mut self, c: DeviceId) {
        self.connectors.remove(&c);
    }
}

/// The entry of something a panel layout draws, or of a gland; `None` for one left out of the BOM.
fn panel_entry(
    owner: Owner, location: Option<String>, words: Sentence, part: &ecad_model::objects::parts::PartLine, qty: Qty, metres: bool,
) -> Option<Entry> {
    // What a layout draws and somebody cuts; an enclosure and a gland are neither.
    let place = if matches!(owner, Owner::PanelItem(_)) { OnBom::Consumables } else { OnBom::Listed };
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
        maker: clean(part.maker()),
        part_number: clean(part.part_number()),
        article_number: clean(part.order_code()),
        supplier: clean(part.supplier()),
        packs: part.packs.clone(),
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
