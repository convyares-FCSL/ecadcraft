//! The kept results and their update map: what an op reaches ([`Touch`]), and the results and indexes [`Kept`]
//! re-evaluates.

use super::load::Changed;
use super::paths::Paths;
use super::power_view::PowerView;
use super::*;
use crate::checks::About;
use crate::checks::counted::Counted;
use crate::checks::shown::Place;

/// What the count rows count, kept by [`Kept`] without a rescan.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tally {
    pub bundling_unset: Counted,
    pub no_device: Counted,
    /// Rated wires and cables that lack a value, and the wires of [`Kept::unrated`].
    pub no_data: Counted,
    /// Wires with no rated current though their type gives amps, by what the type leaves unsaid.
    pub unsaid: BTreeMap<(circuit::Unsaid, StyleRef, String), Counted>,
    pub assumed: Counted,
    pub no_current: Counted,
    /// Panel wires with no volt drop, by each thing missing.
    pub no_drop: BTreeMap<circuit::NoDrop, Counted>,
    /// Cables with no volt drop, by each thing missing that has no row of the cable's own.
    pub cables_no_drop: BTreeMap<circuit::NoDrop, Counted>,
    /// Wires and cables whose load is not checked against their device's rating, by the device and its tag.
    pub load_unchecked: BTreeMap<(DeviceId, String), usize>,
}

/// `s` as a check knows it.
fn place(s: RatedSubject) -> Place {
    Place::About(match s {
        RatedSubject::Wire(w) => About::Wire(w),
        RatedSubject::Cable(k) => About::Cable(k),
    })
}

impl Tally {
    fn no_drop_of(&mut self, s: RatedSubject) -> &mut BTreeMap<circuit::NoDrop, Counted> {
        match s {
            RatedSubject::Wire(_) => &mut self.no_drop,
            RatedSubject::Cable(_) => &mut self.cables_no_drop,
        }
    }
}

/// What an op reaches (collected on the state before and after, as `checks::Scope` does).
#[derive(Debug, Clone, Default)]
pub struct Touch {
    pub subjects: BTreeSet<RatedSubject>,
    /// Re-trace these too.
    pub retrace: BTreeSet<RatedSubject>,
    pub nets: BTreeSet<NetKey>,
    pub devices: BTreeSet<DeviceId>,
    pub styles: BTreeSet<(ecad_model::StyleCatalogue, StyleRef)>,
    /// Locations whose temperature changed: `at[location]`.
    pub locations: BTreeSet<String>,
    /// Location boxes to read again.
    pub boxes: BTreeSet<ecad_model::AidId>,
    /// Devices whose location may have changed: their wires' results.
    pub moved: BTreeSet<DeviceId>,
    /// Pages a location box moved on: the wires of the devices drawn there.
    pub pages: BTreeSet<ecad_model::PageId>,
    /// Every result again (no re-trace).
    pub all_results: bool,
    /// What a trace reads beside the drawing changed (the potentials table): every one is made again.
    pub all_traces: bool,
    /// The rating table's own rows (bad rows, odd pairs) again.
    pub table: bool,
    /// Potentials of which only the wire changed: its type, colour, size or look.
    pub potentials: BTreeSet<ecad_model::PotentialId>,
    /// Wires that take their type or size from another potential, or from one of those (`wires::given`).
    pub rewired: BTreeSet<WireId>,
}

impl Touch {
    /// Add what `other`, a later change, reaches.
    pub fn extend(&mut self, other: Touch) {
        self.subjects.extend(other.subjects);
        self.retrace.extend(other.retrace);
        self.nets.extend(other.nets);
        self.devices.extend(other.devices);
        self.styles.extend(other.styles);
        self.locations.extend(other.locations);
        self.boxes.extend(other.boxes);
        self.moved.extend(other.moved);
        self.pages.extend(other.pages);
        self.all_results |= other.all_results;
        self.all_traces |= other.all_traces;
        self.table |= other.table;
        self.potentials.extend(other.potentials);
        self.rewired.extend(other.rewired);
    }

    /// Add what `ops` reach in `doc`: [`Touch::note`] for each of their effects.
    pub fn collect(&mut self, doc: &Document, ops: &[Op]) {
        for effect in &ecad_model::document::effect::Effects::of(ops) {
            self.note(doc, effect);
        }
    }

    /// Add what one effect reaches, looked up in `doc` (call once on the state before, once after).
    pub fn note(&mut self, doc: &Document, effect: &ecad_model::document::effect::Effect<'_>) {
        use ecad_model::document::effect::Effect;
        let conn = doc.connectivity();
        let net_of_connection_point = |t: ecad_model::ConnectionPointId, s: &mut Touch| {
            if let Some(n) = conn.net_of(&ecad_model::Node::ConnectionPoint(t)) {
                s.nets.insert(n);
            }
        };
        if let Some(c) = crate::devices::poles::told_anew(doc, effect) {
            for (t, _) in doc.connection_points_of(c) {
                net_of_connection_point(t, self);
            }
        }
        match effect {
            Effect::Prop { object: ObjectRef::Wire(c), .. } => {
                self.retrace.insert(RatedSubject::Wire(*c));
                for k in doc.cables_of(*c) {
                    self.retrace.insert(RatedSubject::Cable(k));
                }
            }
            Effect::Wire { id: c, before: Some(before), after: Some(after) } => {
                self.retrace.insert(RatedSubject::Wire(*c));
                if (before.potential != after.potential || before.number != after.number)
                    && let Some(n) = conn.net_of_conductor(*c)
                {
                    self.nets.insert(n);
                }
                for k in doc.cables_of(*c) {
                    self.retrace.insert(RatedSubject::Cable(k));
                }
            }
            // Made or deleted.
            Effect::Wire { id, before, after } => {
                self.retrace.insert(RatedSubject::Wire(*id));
                if let Some(n) = conn.net_of_conductor(*id) {
                    self.nets.insert(n);
                }
                for t in before.iter().chain(after.iter()).flat_map(|w| w.ends.iter()) {
                    net_of_connection_point(*t, self);
                }
            }
            Effect::Prop { object: ObjectRef::Device(c), key, .. } => {
                let key = key.raw;
                if crate::symbols::rules::is_rating_key(key) || key == ecad_model::naming::tag::TAG_KEY {
                    self.devices.insert(*c);
                }
            }
            Effect::Prop { object: ObjectRef::Project | ObjectRef::Standard, key, .. } => {
                if matches!(key.area, ecad_model::naming::keys::Area::Rating | ecad_model::naming::keys::Area::Wire) {
                    self.all_results = true;
                    self.table |= key.raw == defaults::rating::TABLE.key;
                }
                // An earth alone goes by it.
                self.all_results |= key.raw == defaults::wires::INCOMING_SUPPLY.key;
                // Every wire up to the first protective device goes by it.
                let protected_at = key.raw == defaults::wires::INCOMING_PROTECTED_AT.key;
                self.all_results |= protected_at;
                self.all_traces |= protected_at;
            }
            // A page's properties are read by no rating row; a cable is written whole.
            Effect::Prop { object: ObjectRef::Page(_) | ObjectRef::Cable(_), .. } => {}
            // A location reads otherwise (or came or went): the rows naming it, or one under it, are worded again.
            Effect::Designation { .. } => {
                let changed = crate::locations::designations::changed_entries(doc, effect, crate::locations::designations::Aspect::Location);
                self.locations.extend(changed);
            }
            Effect::Project { .. } => {}
            Effect::Style { catalogue, id, .. } => {
                if *catalogue == ecad_model::StyleCatalogue::RatingTable {
                    self.all_results = true;
                    self.table = true;
                } else if *catalogue == wire::CATALOGUE.catalogue || *catalogue == ecad_model::StyleCatalogue::Cable {
                    self.styles.insert((*catalogue, (*id).clone()));
                    // A wire type reaches every wire of the potentials that name it.
                    if *catalogue == wire::CATALOGUE.catalogue {
                        self.all_results = true;
                    }
                }
            }
            Effect::FieldRule { .. } | Effect::CheckChoice | Effect::BomOrder | Effect::OutputSet | Effect::Report => {}
            Effect::Standard { .. } => {
                self.all_results = true;
                self.all_traces = true;
                self.table = true;
            }
            Effect::Settings { before, after } => {
                if let Some(rewired) = before.rewired(after) {
                    self.potentials.extend(rewired);
                } else if before.wiring.potentials != after.wiring.potentials {
                    self.all_results = true;
                    self.all_traces = true;
                }
            }
            Effect::ConnectionPoint { id, before, after } => {
                net_of_connection_point(*id, self);
                // Its role and its label also tell how the other points of its device are crossed.
                if let (Some(before), Some(after)) = (before, after)
                    && (before.role, &before.label) != (after.role, &after.label)
                    && let Some(c) = after
                        .device()
                        .filter(|c| !matches!(doc.devices().get(c).map(|d| &d.device_type), Some(ecad_model::DeviceType::TerminalStrip(_))))
                {
                    for (t, _) in doc.connection_points_of(c) {
                        net_of_connection_point(t, self);
                    }
                }
            }
            // A location box made or deleted.
            Effect::Aid { id, before: None, after: Some(aid) } | Effect::Aid { id, before: Some(aid), after: None } => {
                if let Some(b) = aid.as_box() {
                    self.boxes.insert(*id);
                    self.locations.extend(crate::locations::designations::box_key(b, crate::locations::designations::Aspect::Location));
                    self.box_pages(doc, *id);
                }
            }
            // A box's temperature reaches the wires at its location; its new
            // location the wires at both locations and those of the devices on its pages.
            Effect::Aid { id, before, after } => {
                let loc = |a: &ecad_model::Aid| {
                    a.as_box().and_then(|b| crate::locations::designations::box_key(b, crate::locations::designations::Aspect::Location))
                };
                if before.iter().chain(after.iter()).any(|a| a.as_box().is_some()) {
                    self.boxes.insert(*id);
                    let (b, a) = (before.and_then(loc), after.and_then(loc));
                    if b != a {
                        self.box_pages(doc, *id);
                    }
                    self.locations.extend([b, a].into_iter().flatten());
                }
            }
            // A device's description, part or type text is read by no rating row.
            Effect::Device { before: Some(before), after: Some(after), .. } if before.only_text_differs(after) => {}
            // A device's rating reaches only the subjects it protects.
            Effect::Device { id, before: Some(before), after: Some(after) } if before.only_rating_differs(after) => {
                self.devices.insert(*id);
            }
            // A box's new location reaches the wires at both locations; a
            // device's own location its wires only.
            Effect::Device { id, before: Some(before), after: Some(after) } if before.only_place_differs(after) => {
                if before.location != after.location {
                    self.moved.insert(*id);
                }
            }
            Effect::Device { id, .. } | Effect::DeviceDefinition { id, .. } => {
                self.devices.insert(*id);
                for (t, _) in doc.connection_points_of(*id) {
                    net_of_connection_point(t, self);
                }
            }
            Effect::Definition { id, .. } => {
                for c in doc.components_using(*id) {
                    for (t, _) in doc.connection_points_of(c) {
                        net_of_connection_point(t, self);
                    }
                }
            }
            Effect::Cable { id, before, after } => {
                self.retrace.insert(RatedSubject::Cable(*id));
                let cores = before.iter().chain(after.iter()).flat_map(|c| c.cores.iter());
                self.retrace.extend(cores.filter_map(|m| m.wire()).map(RatedSubject::Wire));
            }
            // A device moved may enter another location box: its wires; a box moved: the wires at
            // its location and those of the devices on its page. The representation as it is
            // after (as it was, when unlinked).
            Effect::Rep { before, after, .. } => {
                if let Some(rep) = after.or(*before) {
                    match rep.subject {
                        ecad_model::Subject::Aid(a) if crate::locations::box_values(doc, a).is_some() => {
                            self.boxes.insert(a);
                            self.box_locations(doc, a);
                            self.pages.insert(rep.page);
                        }
                        ecad_model::Subject::Device(c) => {
                            self.moved.insert(c);
                        }
                        _ => {}
                    }
                }
            }
            Effect::Page { .. }
            | Effect::Layer { .. }
            | Effect::Item { .. }
            | Effect::Route { .. }
            | Effect::Version { .. }
            | Effect::Folder { .. }
            | Effect::LoosePart { .. }
            | Effect::Enclosure { .. }
            | Effect::PanelItem { .. }
            | Effect::Underlay { .. }
            | Effect::Image { .. }
            | Effect::Attachment { .. }
            | Effect::PlacedImage { .. }
            | Effect::DeviceLink { .. } => {}
        }
    }
}

/// The kept results and indexes.
#[derive(Debug, Clone, Default)]
pub struct Kept {
    pub results: BTreeMap<RatedSubject, Rating>,
    traces: BTreeMap<RatedSubject, Found>,
    /// device → subjects it protects (by the trace or by name).
    protects: BTreeMap<DeviceId, BTreeSet<RatedSubject>>,
    /// net → subjects whose trace crossed it.
    path: BTreeMap<NetKey, BTreeSet<RatedSubject>>,
    tally: Tally,
    /// Devices whose rating does not read → how many results name them.
    unread: BTreeMap<DeviceId, (usize, String)>,
    /// The rating table's own rows.
    table_rows: Vec<Issue>,
    /// How many subjects the last build or update evaluated, and how many nets it traced from for them (the update
    /// map's counters).
    pub evaluated: usize,
    pub retraced: usize,
    /// Bumped by every build and update; with [`Kept::last`], a view that copied the results
    /// at epoch `n` patches only `last` at `n + 1` (tables patch the re-checked
    /// rows only).
    pub epoch: u64,
    /// The subjects the last update re-checked.
    pub last: BTreeSet<RatedSubject>,
    /// The methods the chosen rating table has capacity rows for (the Method drop-down).
    pub methods: Vec<&'static str>,
    /// The chosen rating table as last parsed; read again only when an op reaches it.
    table: Option<std::sync::Arc<ratingtable::Table>>,
    /// Location boxes that set a temperature (read again only when an op reaches one).
    boxes: BTreeMap<ecad_model::AidId, BoxTemp>,
    /// location → the wires whose ends are there (`at`).
    at: BTreeMap<String, BTreeSet<RatedSubject>>,
    /// Panel wires with no rating data that something upstream gives a current to be sized for (`rating-no-data`),
    /// kept while the project rates anything.
    unrated: BTreeSet<WireId>,
    /// The current through each net from the load tree (a subject's load when none is typed).
    power: std::sync::Arc<NetLoads>,
    /// What each DC power supply with a sized wire on it feeds.
    walks: super::upstream::Walks,
}

impl Kept {
    /// The volt drop from the supply to the far end of `s`, on the load tree `tree` these results are of.
    pub fn from_supply(&self, doc: &Document, tree: &super::load_tree::LoadTree, s: RatedSubject) -> Option<super::from_supply::Dropped> {
        use super::from_supply::{FromSupply, Own};
        self.results.get(&s).filter(|r| r.has_drop())?;
        let to = super::supply::nets_of(doc, s).into_iter().collect();
        FromSupply::new(doc, tree, &to, &mut |s| Own::of(self.results.get(&s))).of(doc, s)
    }

    /// Every subject, from scratch, the load tree traced now.
    pub fn build(doc: &Document) -> Self {
        Kept::build_with(doc, std::sync::Arc::new(NetLoads::of(doc, &super::load_tree::tree(doc))))
    }

    /// Every subject, from scratch (open, reload, first show), with the current from Power in `power`
    /// (the kept load tree's).
    pub fn build_with(doc: &Document, power: std::sync::Arc<NetLoads>) -> Self {
        let doc = &Paths::new(doc);
        let mut k = Kept { boxes: box_temps(doc), power, ..Kept::default() };
        let mut ctx = Context::with_boxes(doc, &k.boxes);
        ctx.set_power(k.power.clone());
        ctx.table = ratingtable::chosen_table(doc).map(std::sync::Arc::new);
        k.table = ctx.table.clone();
        for s in subjects(doc, &ctx) {
            k.put(doc, &mut ctx, s, true);
        }
        k.unrated_pass(doc, &mut ctx);
        k.retraced = ctx.traces.walked();
        k.walks = std::mem::take(&mut ctx.walks);
        k.table_rows = table_issues(&ctx);
        k.methods = ctx.table.as_ref().map(|t| t.data.methods()).unwrap_or_default();
        k.epoch = 1;
        k
    }

    pub(super) fn untally(&mut self, r: &Rating) {
        let (t, s) = (&mut self.tally, place(r.subject));
        for w in r.uncounted_drop() {
            if let Some(of) = t.no_drop_of(r.subject).get_mut(&w) {
                of.remove(s);
            }
        }
        for i in &r.issues {
            match i {
                Issue::BundlingUnset => t.bundling_unset.remove(s),
                Issue::NoDevice(false) => t.no_device.remove(s),
                Issue::NoData => t.no_data.remove(s),
                Issue::Unsaid(what, id, size) => {
                    if let Some(of) = t.unsaid.get_mut(&(*what, id.clone(), size.clone())) {
                        of.remove(s);
                    }
                }
                Issue::Assumed => t.assumed.remove(s),
                Issue::NoCurrent => t.no_current.remove(s),
                Issue::LoadUnchecked => {
                    if let Some(n) = r.device.as_ref().and_then(|d| t.load_unchecked.get_mut(&(d.of.device()?, d.tag.clone()))) {
                        *n = n.saturating_sub(1);
                    }
                }
                Issue::DeviceUnread(c, _) => {
                    if let Some(e) = self.unread.get_mut(c) {
                        e.0 = e.0.saturating_sub(1);
                        if e.0 == 0 {
                            self.unread.remove(c);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    pub(super) fn tally(&mut self, r: &Rating) {
        let (t, s) = (&mut self.tally, place(r.subject));
        for w in r.uncounted_drop() {
            t.no_drop_of(r.subject).entry(w).or_default().insert(s);
        }
        for i in &r.issues {
            match i {
                Issue::BundlingUnset => t.bundling_unset.insert(s),
                Issue::NoDevice(false) => t.no_device.insert(s),
                Issue::NoData => t.no_data.insert(s),
                Issue::Unsaid(what, id, size) => t.unsaid.entry((*what, id.clone(), size.clone())).or_default().insert(s),
                Issue::Assumed => t.assumed.insert(s),
                Issue::NoCurrent => t.no_current.insert(s),
                Issue::LoadUnchecked => {
                    if let Some((c, d)) = r.device.as_ref().and_then(|d| Some((d.of.device()?, d))) {
                        *t.load_unchecked.entry((c, d.tag.clone())).or_default() += 1;
                    }
                }
                Issue::DeviceUnread(c, text) => self.unread.entry(*c).or_insert((0, text.clone())).0 += 1,
                _ => {}
            }
        }
    }

    pub(super) fn forget(&mut self, s: RatedSubject) {
        if let RatedSubject::Wire(c) = s
            && self.unrated.remove(&c)
        {
            self.tally.no_data.remove(place(s));
        }
        if let Some(old) = self.results.remove(&s) {
            self.untally(&old);
            for l in &old.locations {
                if let Some(set) = self.at.get_mut(l) {
                    set.remove(&s);
                    if set.is_empty() {
                        self.at.remove(l);
                    }
                }
            }
            for c in old.device.as_ref().and_then(|d| d.of.device()).iter().chain(&old.fed_by) {
                if let Some(set) = self.protects.get_mut(c) {
                    set.remove(&s);
                }
            }
        }
        if let Some(f) = self.traces.remove(&s) {
            for n in &f.path {
                if let Some(set) = self.path.get_mut(n) {
                    set.remove(&s);
                    if set.is_empty() {
                        self.path.remove(n);
                    }
                }
            }
            for (c, _) in &f.devices {
                if let Some(set) = self.protects.get_mut(c) {
                    set.remove(&s);
                }
            }
        }
    }

    /// Evaluate `s` again (re-tracing it when `retrace`), or drop it when it is no longer rated.
    pub(super) fn put(&mut self, doc: &Paths<'_>, ctx: &mut Context, s: RatedSubject, retrace: bool) {
        let rated = match s {
            RatedSubject::Wire(c) => wire_is_rated(doc, ctx, c),
            RatedSubject::Cable(k) => cable_is_rated(doc, ctx, k),
        };
        let found = if retrace || !self.traces.contains_key(&s) { None } else { self.traces.get(&s).cloned() };
        self.forget(s);
        if !rated {
            // A panel wire with no rating data that comes from a device or a supply, counted while the project rates
            // anything.
            if let RatedSubject::Wire(c) = s
                && !self.results.is_empty()
                && is_panel_wire(doc, c)
                && doc.wires().contains_key(&c)
                && crate::styles::custom::On::Wire(c).values(doc).is_none()
            {
                let f = found.unwrap_or_else(|| ctx.traces.of(doc, s));
                if !f.devices.is_empty() || f.supply.is_some() {
                    self.unrated.insert(c);
                    self.tally.no_data.insert(place(s));
                    // On the path index (a connectivity change re-traces it), not on `protects`: a
                    // device's rating does not change whether it has rating data.
                    for n in &f.path {
                        self.path.entry(*n).or_default().insert(s);
                    }
                    self.traces.insert(s, f);
                }
            }
            return;
        }
        self.evaluated += 1;
        let found = found.unwrap_or_else(|| ctx.traces.of(doc, s));
        let r = evaluate(doc, ctx, s, &found);
        for n in &found.path {
            self.path.entry(*n).or_default().insert(s);
        }
        for (c, _) in &found.devices {
            self.protects.entry(*c).or_default().insert(s);
        }
        for c in r.device.as_ref().and_then(|d| d.of.device()).iter().chain(&r.fed_by) {
            self.protects.entry(*c).or_default().insert(s);
        }
        self.tally(&r);
        for l in &r.locations {
            self.at.entry(l.clone()).or_default().insert(s);
        }
        self.traces.insert(s, found);
        self.results.insert(s, r);
    }

    /// The panel wires of [`Self::unrated`], from scratch: while the project rates
    /// anything, one pass over the panel wires (open, and the rare ops that change what is rated);
    /// none otherwise.
    pub(super) fn unrated_pass(&mut self, doc: &Paths<'_>, ctx: &mut Context) {
        if self.results.is_empty() {
            for c in self.unrated.clone() {
                self.forget(RatedSubject::Wire(c));
            }
            return;
        }
        let wires: Vec<WireId> = doc.wires().keys().copied().filter(|c| !self.results.contains_key(&RatedSubject::Wire(*c))).collect();
        for c in wires {
            self.put(doc, ctx, RatedSubject::Wire(c), false);
        }
    }

    /// How many panel wires from a device or a supply have no rating data.
    pub fn unrated(&self) -> usize {
        self.unrated.len()
    }

    /// Let go of the currents from Power, for them to be updated in place: [`Kept::update`] takes them again.
    pub(super) fn let_go_of_currents(&mut self) {
        self.power = std::sync::Arc::default();
    }

    /// Re-check what `touch` reaches on `doc` (the state after the ops), and with `power` the wires, with their cables, of
    /// every net whose current its last update changed. Returns the subjects whose rows may have changed.
    pub fn update(&mut self, doc: &Document, touch: &Touch, power: Option<&PowerView>) -> BTreeSet<RatedSubject> {
        let doc = &Paths::new(doc);
        self.evaluated = 0;
        // The rating table is parsed again only when an op reaches it.
        let fresh = touch.table || touch.all_results;
        // Location boxes reached are read again; the rest are kept.
        for c in &touch.boxes {
            match box_temp(doc, *c) {
                Some(b) => self.boxes.insert(*c, b),
                None => self.boxes.remove(c),
            };
        }
        let mut loaded: BTreeSet<RatedSubject> = BTreeSet::new();
        let same = Changed::default();
        let changed = power.map_or(&same, PowerView::changed);
        if let Some(power) = power {
            self.power = power.loads().clone();
        }
        let on_nets = changed.nets.iter().filter_map(|n| doc.connectivity().net(*n)).flat_map(|net| &net.wires);
        for w in changed.back.iter().chain(on_nets) {
            loaded.insert(RatedSubject::Wire(*w));
            loaded.extend(doc.cables_of(*w).into_iter().map(RatedSubject::Cable));
        }
        let mut ctx = Context::with_boxes(doc, &self.boxes);
        ctx.set_power(self.power.clone());
        ctx.table = if fresh { ratingtable::chosen_table(doc).map(std::sync::Arc::new) } else { self.table.clone() };
        if fresh {
            self.table = ctx.table.clone();
        }
        // The wires on a power supply go by all it feeds, however far away the change is.
        let supplies = self.walks.drop_reached(doc, touch);
        ctx.walks = std::mem::take(&mut self.walks);
        let mut retrace: BTreeSet<RatedSubject> = touch.retrace.clone();
        if touch.all_traces {
            retrace.extend(self.traces.keys().copied());
        }
        for n in &touch.nets {
            if let Some(set) = self.path.get(n) {
                retrace.extend(set.iter().copied());
            }
        }
        // New subjects on touched nets: the conductors there and their cables. While nothing is rated, a wire that did
        // not change itself becomes rated only by the type its net gives it, and a cable by nothing of its nets.
        let conn = doc.connectivity();
        let rated = !self.results.is_empty();
        for n in &touch.nets {
            if let Some(net) = conn.net(*n).filter(|_| rated || net_rates_wires(doc, &ctx, *n)) {
                for c in &net.wires {
                    retrace.insert(RatedSubject::Wire(*c));
                    for k in doc.cables_of(*c) {
                        retrace.insert(RatedSubject::Cable(k));
                    }
                }
            }
        }
        // A load never makes a subject rated: only results already kept are evaluated again.
        let mut results: BTreeSet<RatedSubject> = loaded.into_iter().filter(|s| self.results.contains_key(s)).collect();
        for c in touch.devices.iter().chain(&supplies) {
            if let Some(set) = self.protects.get(c) {
                results.extend(set.iter().copied());
            }
        }
        // Heat gives an enclosure another temperature.
        if changed.inside {
            for (s, r) in self.results.range(RatedSubject::Wire(WireId(0))..=RatedSubject::Wire(WireId(u128::MAX))) {
                if let RatedSubject::Wire(w) = s
                    && !r.locations.is_empty()
                    && super::circuit::panel_temperature(doc, &mut ctx, *w).0 != r.around
                {
                    results.insert(*s);
                }
            }
        }
        // Subjects that name a device by hand.
        if !touch.devices.is_empty() {
            results.extend(self.results.iter().filter(|(_, r)| r.device.as_ref().is_some_and(|d| d.how == How::Named)).map(|(s, _)| *s));
        }
        for (cat, id) in &touch.styles {
            if *cat == ecad_model::StyleCatalogue::Cable {
                results.extend(cable::users(doc, id).into_iter().map(RatedSubject::Cable));
            }
        }
        // A location's temperature reaches the wires at it; a device moved, its wires; a box
        // moved, the wires of the devices on its page.
        for l in &touch.locations {
            if let Some(set) = self.at.get(l) {
                results.extend(set.iter().copied());
            }
        }
        let mut moved: BTreeSet<DeviceId> = touch.moved.clone();
        for page in &touch.pages {
            moved.extend(doc.representations_on(*page).filter_map(|(_, r)| match r.subject {
                ecad_model::Subject::Device(c) => Some(c),
                _ => None,
            }));
        }
        for c in &moved {
            for (t, _) in doc.connection_points_of(*c) {
                results.extend(doc.ends_at(t).into_iter().map(|(w, _)| RatedSubject::Wire(w)));
            }
        }
        if touch.all_results || touch.table {
            results.extend(self.results.keys().copied());
            // Subjects that become rated by the change (a wire type gaining a rated current, a
            // table chosen): one pass over the wires and cables, on these rare ops only.
            results.extend(subjects(doc, &ctx));
        }
        // Conductors in parallel share by the size and length of every one of them.
        let of_type = touch.styles.iter().filter(|(cat, _)| *cat == ecad_model::StyleCatalogue::Cable);
        let of_type = of_type.flat_map(|(_, id)| cable::users(doc, id)).map(RatedSubject::Cable);
        let rewired: Vec<RatedSubject> = touch.rewired.iter().copied().map(RatedSubject::Wire).collect();
        results.extend(rewired.iter().copied());
        for s in touch.retrace.iter().copied().chain(of_type).chain(rewired) {
            let wires = match s {
                RatedSubject::Wire(w) => vec![w],
                RatedSubject::Cable(k) => doc.cables().get(&k).into_iter().flat_map(|c| c.cores.iter().filter_map(|m| m.wire())).collect(),
            };
            for w in wires {
                for w in ctx.parallel.beside(doc, w) {
                    results.insert(RatedSubject::Wire(w));
                    results.extend(doc.cables_of(w).into_iter().map(RatedSubject::Cable));
                }
            }
        }
        let mut changed = BTreeSet::new();
        for s in &retrace {
            self.put(doc, &mut ctx, *s, true);
            changed.insert(*s);
        }
        for s in results.difference(&retrace) {
            self.put(doc, &mut ctx, *s, false);
            changed.insert(*s);
        }
        // The project's first rated wire, or its last one gone: the others count as unrated from here on, or no more.
        if touch.all_results || touch.table || rated == self.results.is_empty() {
            self.unrated_pass(doc, &mut ctx);
        }
        self.retraced = ctx.traces.walked();
        self.walks = std::mem::take(&mut ctx.walks);
        if touch.table || touch.all_results {
            self.table_rows = table_issues(&ctx);
            self.methods = ctx.table.as_ref().map(|t| t.data.methods()).unwrap_or_default();
        }
        self.epoch += 1;
        self.last = changed.clone();
        changed
    }

    /// The currents from Power these results are of.
    pub(super) fn power(&self) -> &NetLoads {
        &self.power
    }

    /// The wires the last update rated again, and the cores of its cables.
    pub(super) fn wires_rated_again(&self, doc: &Document) -> BTreeSet<WireId> {
        let cores = |k: &CableId| doc.cables().get(k).into_iter().flat_map(|c| c.cores.iter().filter_map(|m| m.wire())).collect::<Vec<_>>();
        let of = |s: &RatedSubject| match s {
            RatedSubject::Wire(w) => vec![*w],
            RatedSubject::Cable(k) => cores(k),
        };
        self.last.iter().flat_map(of).collect()
    }

    pub fn tally_now(&self) -> &Tally {
        &self.tally
    }

    /// Location boxes whose temperature does not read: (box, location, text).
    pub fn bad_boxes(&self) -> impl Iterator<Item = (ecad_model::AidId, &str, &str)> {
        self.boxes.iter().filter_map(|(c, b)| match &b.temp {
            Temp::Unread(v) => Some((*c, b.location.as_str(), v.as_str())),
            Temp::Read(_) => None,
        })
    }

    /// The power supplies some wires of which are sized for the protective devices they feed ([`super::upstream`]): the In
    /// added up of those devices, and the supply's output current.
    pub fn sized_for_breakers(&self) -> Vec<(DeviceId, f64, f64)> {
        let of = |c: DeviceId| {
            let results = self.protects.get(&c)?.iter().filter_map(|s| self.results.get(s));
            let mut output = None;
            let sized: Vec<_> = results
                .filter_map(|r| {
                    let b = r.limit.as_ref()?.breakers.as_ref()?;
                    output = r.device.as_ref()?.amps;
                    Some(b)
                })
                .collect();
            let together = self.walks.get(c)?.together(sized.into_iter());
            Some((c, together, output?))
        };
        self.walks.supplies().filter_map(of).collect()
    }

    /// Devices whose rating does not read, with their rating text.
    pub fn unread(&self) -> impl Iterator<Item = (DeviceId, &str)> {
        self.unread.iter().map(|(c, (_, t))| (*c, t.as_str()))
    }

    /// Each device whose rating some wires' and cables' load is not checked against, with its tag and how many; none
    /// that Power's own row says it of.
    pub fn load_unchecked(&self, doc: &Document) -> Vec<(DeviceId, &str, usize)> {
        let said: BTreeSet<String> = self.power.partial_sources().map(|k| trace::device_words(doc, k.device, k.output.as_deref())).collect();
        let all = self.tally.load_unchecked.iter().filter(|((_, tag), n)| **n > 0 && !said.contains(tag));
        all.map(|((c, tag), n)| (*c, tag.as_str(), *n)).collect()
    }

    pub fn table_rows(&self) -> &[Issue] {
        &self.table_rows
    }

    /// The subjects a device protects.
    pub fn protected_by(&self, c: DeviceId) -> usize {
        self.protects.get(&c).map_or(0, BTreeSet::len)
    }
}

/// The rating table's own rows: bad rows, odd pairs.
pub(super) fn table_issues(ctx: &Context) -> Vec<Issue> {
    let Some(t) = &ctx.table else { return Vec::new() };
    let mut v = Vec::new();
    if let Some(why) = &t.data.too_big {
        v.push(Issue::TableBad(Sentence::new("Rating table '{table}': {why}").with("table", t.name.to_string()).with("why", why.clone())));
    }
    if t.data.bad_count > 0 {
        let first = t.data.bad.first().map(|(n, why)| format!("line {n}, {why}")).unwrap_or_default();
        let said = if t.data.bad_count == 1 {
            Sentence::new("Rating table '{table}': 1 row not read (first: {first})")
        } else {
            Sentence::new("Rating table '{table}': {n} rows not read (first: {first})").with("n", t.data.bad_count)
        };
        v.push(Issue::TableBad(said.with("table", t.name.to_string()).with("first", first)));
    }
    if let Some(odd) = t.data.odd() {
        v.push(Issue::TableOdd(Sentence::new("Rating table '{table}': {odd}").with("table", t.name.to_string()).with("odd", odd)));
    }
    v
}

impl Touch {
    pub(super) fn box_locations(&mut self, doc: &Document, a: ecad_model::AidId) {
        self.locations.extend(
            crate::locations::box_values(doc, a)
                .and_then(|x| crate::locations::designations::box_key(x, crate::locations::designations::Aspect::Location)),
        );
    }

    pub(super) fn box_pages(&mut self, doc: &Document, a: ecad_model::AidId) {
        self.pages.extend(doc.representations_of(ecad_model::Subject::Aid(a)).map(|(_, r)| r.page));
    }

    /// Whether the ops reach anything here.
    pub fn any(&self) -> bool {
        !(self.subjects.is_empty()
            && self.retrace.is_empty()
            && self.nets.is_empty()
            && self.devices.is_empty()
            && self.styles.is_empty()
            && self.locations.is_empty()
            && self.boxes.is_empty()
            && self.moved.is_empty()
            && self.pages.is_empty())
            || self.all_results
            || self.table
    }
}
