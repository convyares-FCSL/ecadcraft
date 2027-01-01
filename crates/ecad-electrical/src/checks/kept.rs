//! The kept Checks list (see [`super`]'s update map). The rules that measure text (a table over
//! the title block) take the text look, [`ecad_model::look::Look`]; `crate::views::ChecksView`
//! keeps the list, measuring with the look the engine supplies. The rating rows are worked out from
//! the rating results the project keeps in their own view ([`RatingView`]), the Power and Heat rows
//! from the load tree it keeps in another ([`PowerView`]).

use super::between_enclosures::{Enclosures, by_location, wires_moved};
use super::cables::{cable_checks_in, reference_checks};
use super::counted::Counted;
use super::devices::{component_checks_in, no_poles, supply_mismatch};
use super::grid::{Cell, Grid};
use super::marks::Marks;
use super::miswired::{connectors_on, dead_ends, device_shorts, on_twice, strip_links, strips_on};
use super::nets::{aid_checks, conductor_checks, connection_point_checks, net_checks, page_checks, route_checks};
use super::places::NetNames;
use super::reversed::reversed;
use super::shown::Place;
use super::signals::{self, Signal};
use std::collections::BTreeSet;

use ecad_model::naming::numbering::Places;
use ecad_model::{Document, EnclosureId, LocationId, NetKey, PageId};

use crate::checks::choice::{Choice, IgnoredRow, tally};
use crate::checks::*;
use crate::circuits::RatedSubject;
use crate::circuits::kept::Kept;
use crate::circuits::paths::Paths;
use crate::circuits::power_checks::Rows;
use crate::circuits::power_view::PowerView;
use crate::circuits::view::RatingView;
use ecad_model::look::Look;

/// Whether the rows of `key` stay on pages whose type has checks and references off: they are about the project's own records, not the
/// drawing.
fn stays_on_pages_off(key: Key) -> bool {
    matches!(
        key,
        Key::Images
            | Key::Stored(_)
            | Key::ReportPages
            | Key::Bought(_)
            | Key::Item(_)
            | Key::Enclosure(_)
            | Key::Cores(_)
            | Key::Strip(_)
            | Key::Boxes(_)
            | Key::Article(..)
            | Key::BoughtCounts
            | Key::Required
            | Key::Plc(_)
            | Key::PlcProject
    ) || PROJECT_SOURCES.iter().any(|s| s.key() == key && s.kept_on_pages_off())
}

/// The kept Checks list (see the module docs).
#[derive(Debug, Clone, Default)]
pub struct Checks {
    by_key: BTreeMap<Key, Vec<Check>>,
    grid: Grid,
    /// Nets with conductors and no number (for the one Unnumbered row).
    unnumbered: Counted,
    /// Provisional tags are on: the Unnumbered row is a warning, `… provisional`.
    provisional: bool,
    /// Bumped on every change, for views that copy the rows.
    pub revision: u64,
    /// Rows by severity (errors, warnings, notes), kept by [`Checks::set`] (the badge reads
    /// them; nothing recounts the rows).
    counts: [usize; 3],
    /// What the project turned off and ignored: [`Checks::rows`] and the counts leave those rows out.
    choice: Choice,
    /// Bumped only when some row actually changed (an update that re-checked subjects and found
    /// the same rows leaves it), for views that show the rows themselves (the Release dialog).
    pub changed: u64,
    /// How many times the rows of an object or a value were read again since the list was built.
    read_again: u64,
    /// How many wires had their own fields (type, size, colours) read for the required-field counts since the list was built.
    pub(super) wires_read: u64,
    /// How many loads had their volt drop from the supply read since the list was built.
    load_drops_read: u64,
    /// How many devices had their test pulses followed since the list was built.
    pulses_followed: u64,
    /// The nets each traced subject's rows were read from: one of them changed, the subject is traced again.
    traced: BTreeMap<Key, BTreeSet<NetKey>>,
    /// The subjects traced through each net.
    traced_by: BTreeMap<NetKey, BTreeSet<Key>>,
    /// The signals of each slot that has any between two supplies ([`signals`]), and the potentials their returns are
    /// joined to.
    signals: BTreeMap<DeviceId, Vec<Signal>>,
    returns: BTreeSet<ecad_model::PotentialId>,
    /// What the project buys, for the rows about more than one object.
    pub(super) bought: super::bought::State,
    /// The enclosure each location is in.
    enclosures: BTreeMap<LocationId, LocationId>,
    /// The pages whose type has checks and references off.
    off: BTreeSet<PageId>,
    /// The pages whose texts are still to be held against what they print over.
    texts_behind: BTreeSet<PageId>,
    /// How many pages' texts were, since the list was built.
    texts_read: u64,
    /// What changed since [`Checks::mark`], while the list is marked.
    marked: Option<Marked>,
    /// What changed since [`Checks::follow`], for the window's copy of the rows; none: it was never taken from this list.
    followed: Option<Marked>,
    /// The pictures that are lost, as the engine last said.
    lost: std::sync::Arc<super::images::LostImages>,
}

/// What a marked list held before each change since, so what a command did to the rows is known without going through
/// the rows it did not touch.
#[derive(Debug, Clone, Default)]
pub struct Marked {
    /// Every subject whose rows changed, with the rows it had.
    rows: BTreeMap<Key, Vec<Check>>,
    /// The project's choice, when it changed: a row of any subject may have opened or closed.
    choice: Option<Choice>,
    /// The list was built again: a subject not in `rows` had none.
    rebuilt: bool,
    /// Whose parts the changes may have changed.
    reached: Reached,
}

/// What the changes since a copy of the list was brought up to date reached.
#[derive(Debug, Clone, Default)]
pub struct Reached {
    /// The subjects with other rows.
    keys: BTreeSet<Key>,
    /// The objects whose points, lines, symbols or nets may be others.
    about: BTreeSet<About>,
    nets: BTreeSet<NetKey>,
    /// Something of a panel is other.
    panel: bool,
}

impl Reached {
    fn is_empty(&self) -> bool {
        self.keys.is_empty() && self.about.is_empty() && self.nets.is_empty() && !self.panel
    }

    fn places(&self) -> impl Iterator<Item = Place> {
        self.about.iter().copied().map(Place::About).chain(self.nets.iter().copied().map(Place::Net))
    }

    /// Add what `scope` names, with the nets worked out from it.
    fn note(&mut self, scope: &Scope, nets: &BTreeSet<NetKey>) {
        self.about.extend(scope.wires.iter().map(|w| About::Wire(*w)));
        self.about.extend(scope.routes.iter().map(|r| About::Route(*r)));
        self.about.extend(scope.connection_points.iter().map(|t| About::ConnectionPoint(*t)));
        self.about.extend(scope.devices.iter().map(|d| About::Device(*d)));
        self.about.extend(scope.aids.iter().map(|a| About::Aid(*a)));
        self.about.extend(scope.cables.iter().chain(&scope.cable_references).map(|k| About::Cable(*k)));
        self.nets.extend(scope.old_nets.iter().chain(nets));
        self.panel |= scope.panel;
    }
}

impl Marks {
    /// Hand it what changed in the kept list `checks` since the last call, as `reached` says, or the whole of it.
    pub fn follow(&mut self, doc: &Document, checks: &Checks, reached: Option<&Reached>) {
        let open = |key: Key| (key, checks.open_under(key));
        match reached {
            None => {
                *self = self.emptied(checks.off.clone());
                self.take_all(doc, checks.by_key.keys().copied().map(open));
            }
            Some(reached) if reached.is_empty() => {}
            Some(reached) => self.take_changed(doc, reached.keys.iter().copied().map(open), reached.places().collect(), reached.panel),
        }
    }
}

/// The open rows of the subjects a command changed: as they were, and as they are.
#[derive(Debug, Clone, Default)]
pub struct Moved {
    pub before: Vec<Check>,
    pub now: Vec<Check>,
}

/// A row as a list shows it: the check, and its reason when it is ignored (empty: none given).
pub type Shown = (Check, Option<String>);

/// The rows of the subjects that changed since a copy of the list was brought up to date: as they were, and as they are.
#[derive(Debug, Clone, Default)]
pub struct Followed {
    pub before: Vec<Shown>,
    pub now: Vec<Shown>,
    pub reached: Reached,
}

impl Checks {
    /// The whole list, computed from scratch (open, reload, first show), its rating rows from the
    /// kept rating results `rating`, its Power and Heat rows from the load tree `power`.
    pub fn build_with(
        doc: &Document, tol: f64, m: &dyn Look, registry: &ecad_model::registry::data::Registry, rating: &Kept, power: &PowerView,
        plc: &crate::plc::kept::Plc,
    ) -> Self {
        let mut ch = Checks { off: ecad_model::document::sheet::checks_off_pages(doc), choice: Choice::of(doc), ..Checks::default() };
        for r in doc.routes().keys() {
            ch.grid.insert(doc, *r);
        }
        let conn = doc.connectivity();
        for (id, net) in conn.nets() {
            ch.set_traced(Key::Net(id), net_checks(doc, id, net));
            if !net.wires.is_empty() && net.numbers.is_empty() {
                ch.unnumbered.insert(Place::Net(id));
            }
        }
        let draws = crate::styles::wire::WireDraws::new(doc);
        ch.enclosures = by_location(doc);
        let (enclosures, names) = (Enclosures::default(), NetNames::default());
        for c in doc.wires().keys() {
            let v = conductor_checks(doc, &draws, &enclosures, &names, *c);
            ch.set(Key::Wire(*c), v);
        }
        for r in doc.routes().keys() {
            let v = route_checks(doc, &names, *r, &ch.grid, tol);
            ch.set(Key::Route(*r), v);
        }
        for t in doc.connection_points().keys() {
            ch.set(Key::ConnectionPoint(*t), connection_point_checks(doc, *t));
        }
        // One drawing order for the pass: the book is built at most once.
        let mut places = Places::new(doc);
        let paths = Paths::new(doc);
        for c in doc.devices().keys() {
            ch.set(Key::Device(*c), component_checks_in(&mut places, *c, m));
            ch.set_shorts(doc, *c);
            ch.set_traced(Key::DeadEnd(*c), dead_ends(doc, *c));
            ch.set_traced(Key::Reversed(*c), reversed(doc, *c));
            ch.set(Key::Poles(*c), no_poles(doc, *c));
            ch.set_traced(Key::Supply(*c), supply_mismatch(&paths, *c));
            ch.set_signals(&paths, *c);
            ch.set_pulses(&paths, *c);
            ch.set_traced(Key::StripLinks(*c), strip_links(doc, *c));
        }
        ch.set_signal_returns(&paths);
        for a in doc.aids().keys() {
            ch.set(Key::Aid(*a), aid_checks(doc, *a));
        }
        let of = crate::wires::routes::LineWires::new(doc);
        for k in doc.cables().keys() {
            ch.set(Key::CableReferences(*k), reference_checks(doc, *k));
            ch.set(Key::Cable(*k), cable_checks_in(&mut places, &of, *k));
        }
        for page in doc.pages().keys() {
            ch.set(Key::Page(*page), page_checks(doc, *page, m));
        }
        ch.texts_behind = doc.pages().keys().copied().collect();
        ch.read_texts(doc, m, usize::MAX);
        for h in stored::holders(doc) {
            ch.set(Key::Stored(h), stored::rows(&mut places, h, registry));
        }
        for s in PROJECT_SOURCES {
            ch.set(s.key(), s.checks(doc, registry, m));
        }
        for e in doc.enclosures().keys() {
            ch.set(Key::OnPanel(*e), crate::panel::checks::rows(doc, *e, power.devices_in(*e)));
            ch.set(Key::InDepth(*e), crate::panel::checks::depth_rows(doc, *e));
            ch.set(Key::BusbarRails(*e), crate::panel::busbar_rails::rows(doc, *e));
        }
        for r in rating.results.values() {
            ch.set(Key::Rating(r.subject), crate::circuits::rows::rows(doc, r));
        }
        ch.set(Key::RatingSummary, crate::circuits::rows::summary_rows(doc, rating));
        ch.set_load_drops(crate::circuits::load_drop::all(doc, power.tree(), rating));
        ch.set_power(&mut places, power, true, &BTreeSet::new());
        ch.provisional = ecad_model::naming::numbering::provisional_on(doc);
        ch.set_unnumbered();
        ch.read_bought(doc, super::bought::Scope::build(), &BTreeSet::new(), plc, m);
        ch
    }

    /// Note every row that changes from now on, until [`Checks::moved`].
    pub fn mark(&mut self) {
        self.marked = Some(Marked::default());
    }

    /// The open rows of the subjects changed since [`Checks::mark`]; the list is no longer marked. A change to the
    /// project's choice, or a list built again, touches every subject.
    pub fn moved(&mut self) -> Moved {
        let Some(Marked { rows, choice, rebuilt, .. }) = self.marked.take() else { return Moved::default() };
        let whole = rebuilt || choice.is_some();
        let was = choice.as_ref().unwrap_or(&self.choice);
        // Built again, the list says nothing of what a subject not noted had: it had none. The list itself is gone through
        // only when the project's choice is another.
        let kept = (whole && !rebuilt).then(|| self.by_key.iter().filter(|(k, _)| !rows.contains_key(k)).map(|(_, v)| v)).into_iter().flatten();
        let before = rows.values().chain(kept).flatten().filter(|c| was.is_open(c)).cloned().collect();
        let now = if whole {
            self.rows().cloned().collect()
        } else {
            rows.keys().filter_map(|k| self.by_key.get(k)).flatten().filter(|c| self.choice.is_open(c)).cloned().collect()
        };
        Moved { before, now }
    }

    /// What changed since this was last asked, for a copy of the rows that takes in only that. `None`: take every row
    /// again ([`Checks::all_shown`]): it was never asked of this list, or the project's choice of checks changed.
    pub fn follow(&mut self) -> Option<Followed> {
        let Marked { rows, choice, mut reached, .. } = self.followed.replace(Marked::default())?;
        if choice.is_some() {
            return None;
        }
        reached.keys = rows.keys().copied().collect();
        let now = rows.keys().filter_map(|k| self.by_key.get(k)).flatten().filter_map(|c| self.shown(c)).collect();
        Some(Followed { before: rows.values().flatten().filter_map(|c| self.shown(c)).collect(), now, reached })
    }

    /// Every open and ignored row, in no particular order.
    pub fn all_shown(&self) -> impl Iterator<Item = Shown> {
        self.by_key.values().flatten().filter_map(|c| self.shown(c))
    }

    /// The open rows of `key`.
    fn open_under(&self, key: Key) -> impl Iterator<Item = &Check> {
        self.by_key.get(&key).into_iter().flatten().filter(|c| self.choice.is_open(c))
    }

    fn shown(&self, c: &Check) -> Option<Shown> {
        if self.choice.is_open(c) {
            return Some((c.clone(), None));
        }
        self.choice.as_ignored(c).map(|r| (r.check, Some(r.reason.unwrap_or_default())))
    }

    /// The mark, for the list that takes this one's place.
    pub(crate) fn take_mark(&mut self) -> Option<Marked> {
        let mut m = self.marked.take()?;
        for (k, v) in std::mem::take(&mut self.by_key) {
            // A list built again since the mark: what it held was not there then.
            if !m.rebuilt {
                m.rows.entry(k).or_insert(v);
            }
        }
        m.choice.get_or_insert_with(|| self.choice.clone());
        m.rebuilt = true;
        Some(m)
    }

    /// Carry on the mark of the list this one takes the place of.
    pub(crate) fn set_mark(&mut self, marked: Marked) {
        self.marked = Some(marked);
    }

    /// The rows about the generated pages, as they were just brought up to date. No command made them, so a mark does not
    /// note them.
    pub fn set_pages(&mut self, rows: Vec<Check>) {
        let marked = self.marked.take();
        self.set(Key::ReportPages, rows);
        self.marked = marked;
        self.revision += 1;
    }

    /// Which pictures are lost: their images' rows are worked out again when that changed.
    pub fn set_lost_images(&mut self, doc: &Document, lost: &std::sync::Arc<super::images::LostImages>) {
        if self.lost != *lost {
            self.lost = lost.clone();
            self.set(Key::Images, super::images::rows(doc, lost));
            self.set(Key::PartViews, crate::panel::from_3d::rows::lost_views(doc, lost));
            self.revision += 1;
        }
    }

    /// Set the rows of a subject read by tracing, with the nets it was traced through.
    fn set_traced(&mut self, key: Key, (rows, nets): (Vec<Check>, BTreeSet<NetKey>)) {
        self.set(key, rows);
        for n in self.traced.remove(&key).into_iter().flatten() {
            if let Some(keys) = self.traced_by.get_mut(&n) {
                keys.remove(&key);
                if keys.is_empty() {
                    self.traced_by.remove(&n);
                }
            }
        }
        for n in &nets {
            self.traced_by.entry(*n).or_default().insert(key);
        }
        if !nets.is_empty() {
            self.traced.insert(key, nets);
        }
    }

    /// The signals of slot `c` between two supplies; whether they are others than before.
    fn set_signals(&mut self, doc: &Paths<'_>, c: DeviceId) -> bool {
        let (now, nets) = signals::of_slot(doc, c);
        self.set_traced(Key::Signals(c), (Vec::new(), nets));
        let was = if now.is_empty() { self.signals.remove(&c) } else { self.signals.insert(c, now) };
        was.as_ref() != self.signals.get(&c)
    }

    /// The rows of the test pulses device `c` gives and expects; nothing is done for one that says nothing of any and said nothing.
    fn set_pulses(&mut self, doc: &Paths<'_>, c: DeviceId) {
        let key = Key::Pulses(c);
        let says = crate::wires::pulses::says_any(doc, c);
        if says || self.traced.contains_key(&key) || self.by_key.contains_key(&key) {
            self.pulses_followed += u64::from(says);
            self.set_traced(key, super::pulses::of_device(doc, c));
        }
    }

    /// How many devices had their test pulses followed, since the list was built.
    pub fn pulses_followed(&self) -> u64 {
        self.pulses_followed
    }

    /// The rows of the supplies the signals run between.
    fn set_signal_returns(&mut self, doc: &Paths<'_>) {
        let (rows, read) = signals::rows(doc, self.signals.values().flatten());
        self.set_traced(Key::SignalReturns, (rows, read.nets));
        self.returns = read.potentials;
    }

    /// The wiring rows of device `c`; one that has any is read again when a net at its points changes.
    fn set_shorts(&mut self, doc: &Document, c: ecad_model::DeviceId) {
        let rows = device_shorts(doc, c);
        let conn = doc.connectivity();
        let nets = if rows.is_empty() {
            BTreeSet::new()
        } else {
            doc.connection_points_of(c).filter_map(|(t, _)| conn.net_of_connection_point(t)).collect()
        };
        self.set_traced(Key::Miswired(c), (rows, nets));
    }

    /// Hold the texts of at most `most` of the pages behind against what they print over. Whether none is left.
    pub fn read_texts(&mut self, doc: &Document, m: &dyn Look, most: usize) -> bool {
        for _ in 0..most {
            let Some(page) = self.texts_behind.pop_first() else { break };
            let on = doc.pages().contains_key(&page) && !self.off.contains(&page);
            let rows = if on { super::text_over::on_page(doc, page, m) } else { Vec::new() };
            self.texts_read += u64::from(on);
            self.set(Key::Texts(page), rows);
            self.revision += 1;
        }
        self.texts_behind.is_empty()
    }

    /// Whether the texts of every page were held against what they print over.
    pub fn texts_are_read(&self) -> bool {
        self.texts_behind.is_empty()
    }

    /// How many pages had their texts read, since the list was built.
    pub fn texts_read(&self) -> u64 {
        self.texts_read
    }

    /// Set the rows of the loads whose volt drop from the supply was read.
    fn set_load_drops(&mut self, read: crate::circuits::load_drop::Reached) {
        self.load_drops_read += read.rows.len() as u64;
        for (d, row) in read.rows {
            let key = Key::LoadDrop(d);
            if row.is_some() || self.by_key.contains_key(&key) {
                self.set(key, row.into_iter().collect());
            }
        }
    }

    /// Set the Power and Heat rows that the last update of `power` reached, and those of `devices`; or every one.
    fn set_power(&mut self, places: &mut Places<'_>, power: &PowerView, all: bool, devices: &BTreeSet<DeviceId>) {
        let (doc, rows, reached) = (places.doc(), power.rows(), power.reached_rows());
        let all = all || reached.all;
        if !all && !reached.any() && devices.is_empty() {
            return;
        }
        let keys = if all {
            let had = self.keys_in(Key::PowerOf(DeviceId(0))..=Key::PowerOf(DeviceId(u128::MAX)));
            let had = had.chain(self.keys_in(Key::Heat(EnclosureId(0))..=Key::Heat(EnclosureId(u128::MAX))));
            had.chain(Rows::every_key(doc)).collect()
        } else {
            rows.keys(reached, devices)
        };
        for key in keys {
            let made = match key {
                Key::PowerOf(c) => rows.of_device(places, c),
                Key::Heat(e) => rows.of_enclosure(doc, e),
                _ => continue,
            };
            if !made.is_empty() || self.by_key.contains_key(&key) {
                self.set(key, made);
            }
        }
        self.set(Key::Power, rows.of_project(doc));
    }

    /// How many loads had their volt drop from the supply read, since the list was built.
    pub fn load_drops_read(&self) -> u64 {
        self.load_drops_read
    }

    /// The keys with rows in `range`.
    pub(super) fn keys_in(&self, range: std::ops::RangeInclusive<Key>) -> impl Iterator<Item = Key> + '_ {
        self.by_key.range(range).map(|(k, _)| *k)
    }

    pub(super) fn set(&mut self, key: Key, mut v: Vec<Check>) {
        self.read_again += 1;
        // No electrical row on a page with checks and references off.
        if !self.off.is_empty() && !stays_on_pages_off(key) {
            v.retain(|c| c.page.is_none_or(|p| !self.off.contains(&p)));
        }
        let same = match self.by_key.get(&key) {
            Some(old) => *old == v,
            None => v.is_empty(),
        };
        if same {
            return;
        }
        let add = tally(v.iter().filter(|c| self.choice.is_open(c)));
        let old = if v.is_empty() { self.by_key.remove(&key) } else { self.by_key.insert(key, v) };
        let gone = tally(old.iter().flatten().filter(|c| self.choice.is_open(c)));
        let old = old.unwrap_or_default();
        if let Some(m) = &mut self.followed {
            m.rows.entry(key).or_insert_with(|| old.clone());
        }
        if let Some(m) = self.marked.as_mut().filter(|m| !m.rebuilt) {
            m.rows.entry(key).or_insert(old);
        }
        for ((n, add), gone) in self.counts.iter_mut().zip(add).zip(gone) {
            *n = (*n + add).saturating_sub(gone);
        }
        self.changed += 1;
    }

    /// Take the project's choice again: what is off or ignored may differ. The rows stay as they are.
    fn set_choice(&mut self, doc: &Document) {
        let Some(choice) = self.choice.changed(doc) else { return };
        let was = std::mem::replace(&mut self.choice, choice);
        if let Some(m) = &mut self.marked {
            m.choice.get_or_insert(was.clone());
        }
        if let Some(m) = &mut self.followed {
            m.choice.get_or_insert(was);
        }
        self.counts = tally(self.rows());
        self.changed += 1;
    }

    /// How many wires had their own fields read for the required-field counts, since the list was built.
    pub fn wires_read(&self) -> u64 {
        self.wires_read
    }

    /// How many times the rows of an object or a value were read, since the list was built.
    pub fn read_again(&self) -> u64 {
        self.read_again
    }

    /// The open rows by severity: (errors, warnings, notes). O(1): kept by every change.
    pub fn counts(&self) -> (usize, usize, usize) {
        (self.counts[0], self.counts[1], self.counts[2])
    }

    fn set_unnumbered(&mut self) {
        let n = self.unnumbered.len();
        let row = (n > 0).then(|| {
            if self.provisional {
                Check {
                    kind: Kind::ProvisionalWires,
                    page: None,
                    at: None,
                    object: Object::None,
                    said: if n == 1 {
                        Sentence::new("1 wire number provisional")
                    } else {
                        Sentence::new("{n} wire numbers provisional").with("n", n)
                    }
                    .counting(self.unnumbered.clone()),
                    fix: Some(Fix::Finalise),
                }
            } else {
                Check {
                    kind: Kind::Unnumbered,
                    page: None,
                    at: None,
                    object: Object::None,
                    said: if n == 1 { Sentence::new("1 net has no number") } else { Sentence::new("{n} nets have no number").with("n", n) }
                        .counting(self.unnumbered.clone()),
                    fix: Some(Fix::NumberThem),
                }
            }
        });
        self.set(Key::Project, row.into_iter().collect());
    }

    /// Every open row, in no particular order: none of a check that is off, none that is ignored.
    pub fn rows(&self) -> impl Iterator<Item = &Check> {
        self.by_key.values().flatten().filter(|c| self.choice.is_open(c))
    }

    /// The ignored rows, with their reasons.
    pub fn ignored(&self) -> impl Iterator<Item = IgnoredRow> {
        self.by_key.values().flatten().filter_map(|c| self.choice.as_ignored(c))
    }

    /// How many open rows.
    pub fn len(&self) -> usize {
        self.counts.iter().sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The rows sorted in book order.
    pub fn sorted(&self, doc: &Document) -> Vec<Check> {
        sort(doc, self.rows().cloned().collect())
    }

    /// What is read through `nets`, the nets a change reached: whatever lies on one is named by it, and is open or not by
    /// what else lies on it, so its rows may change when nothing landed on it itself.
    /// - Added to `scope`: a line with a free end, a line or a wire with a row; also those of the nets of the wires in
    ///   `scope`, whose cable may name them.
    /// - Returned: a connection point with a row; with none, only on a net with no wire can it have come to stand open.
    fn read_through(&self, doc: &Document, nets: &BTreeSet<NetKey>, scope: &mut Scope) -> BTreeSet<ConnectionPointId> {
        let conn = doc.connectivity();
        let named: BTreeSet<NetKey> = nets.iter().copied().chain(scope.wires.iter().filter_map(|w| conn.net_of_conductor(*w))).collect();
        let has_row = |k: Key| self.by_key.contains_key(&k);
        for net in named.iter().filter_map(|id| conn.net(*id)) {
            let open = |r: &RouteId| doc.routes().get(r).is_some_and(|x| x.ends.contains(&RouteEnd::Free));
            scope.routes.extend(net.routes.iter().filter(|r| open(r) || has_row(Key::Route(**r))));
            scope.wires.extend(net.wires.iter().filter(|w| has_row(Key::Wire(**w))));
        }
        let open = |net: &&NetData, t: &ConnectionPointId| net.wires.is_empty() || has_row(Key::ConnectionPoint(*t));
        nets.iter().filter_map(|id| conn.net(*id)).flat_map(|net| net.connection_points.iter().copied().filter(move |t| open(&net, t))).collect()
    }

    /// Re-check the subjects in `scope` on `doc`, the state after the commit. `scope` holds what
    /// each of the commit's effects names on the state before and on the state after
    /// ([`Scope::note`]; `crate::views::ChecksView` notes them). The rating rows follow `rating`,
    /// already updated for the same commit: the subjects it re-checked ([`Kept::last`]). The Power
    /// and Heat rows follow the load tree `power`, also already updated.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self, doc: &Document, mut scope: Scope, tol: f64, m: &dyn Look, registry: &ecad_model::registry::data::Registry, rating: &RatingView,
        power: &PowerView, plc: &crate::plc::kept::Plc,
    ) {
        let kept = rating.kept();
        if scope.all {
            let lost = std::mem::take(&mut self.lost);
            let marked = self.take_mark();
            let pages = marked.as_ref().map_or_else(|| self.by_key.get(&Key::ReportPages), |m| m.rows.get(&Key::ReportPages)).cloned();
            let built = Checks::build_with(doc, tol, m, registry, kept, power, plc);
            *self = Checks {
                revision: self.revision + 1,
                changed: self.changed + 1,
                read_again: self.read_again + built.read_again,
                wires_read: self.wires_read + built.wires_read,
                load_drops_read: self.load_drops_read + built.load_drops_read,
                texts_read: self.texts_read + built.texts_read,
                pulses_followed: self.pulses_followed + built.pulses_followed,
                marked,
                ..built
            };
            self.set_lost_images(doc, &lost);
            self.set_pages(pages.unwrap_or_default());
            return;
        }
        self.set_choice(doc);
        // A location or a function reads otherwise: one pass over the rows finds those that name it.
        let mut naming: Vec<Key> = Vec::new();
        if !scope.renamed.is_empty() {
            naming.extend(self.by_key.iter().filter(|(_, rows)| rows.iter().any(|c| c.said.holds(&scope.renamed))).map(|(k, _)| *k));
            naming.iter().for_each(|k| scope.reread(*k));
        }
        let conn = doc.connectivity();
        // Nets: those named, before and after, and those sharing their numbers.
        let mut nets: BTreeSet<NetKey> = scope.nodes.iter().filter_map(|n| conn.net_of(n)).collect();
        nets.extend(scope.old_nets.iter().filter(|id| conn.net(**id).is_some()));
        let mut numbers = std::mem::take(&mut scope.numbers);
        for net in nets.iter().filter_map(|id| conn.net(*id)) {
            numbers.extend(net.numbers.keys().cloned());
        }
        // An unnumbered potential's shared number (`PE`) is never a shared-number error, so the
        // other nets carrying it have nothing to re-check (otherwise every PE edit would re-check
        // every PE net in the project).
        let exempt = |n: &str| doc.settings().wiring.potentials.iter().any(|p| !p.numbered && p.prefix.as_deref() == Some(n));
        for n in numbers.iter().filter(|n| !exempt(n)) {
            nets.extend(conn.nets_numbered(n).map(|(id, _)| id));
        }
        if scope.enclosures {
            let was = std::mem::replace(&mut self.enclosures, by_location(doc));
            scope.wires.extend(wires_moved(doc, &was, &self.enclosures));
        }
        let read_through = self.read_through(doc, &nets, &mut scope);
        if let Some(m) = &mut self.followed {
            m.reached.note(&scope, &nets);
        }
        // The neutral and earth bond marked at another place, or gone: every other place says so.
        if scope.bond {
            let of = |(k, rows): (&Key, &Vec<Check>)| match k {
                Key::Net(id) if rows.iter().any(|c| c.kind == Kind::NeutralEarth) => Some(*id),
                _ => None,
            };
            nets.extend(self.by_key.iter().filter_map(of).filter(|id| conn.net(*id).is_some()));
        }
        // Geometry first: the grid must hold the new routes before any route is re-checked.
        let mut routes = scope.routes.clone();
        for r in &scope.routes {
            let old = self.grid.cells(*r);
            self.grid.insert(doc, *r);
            let new = self.grid.cells(*r);
            let near: BTreeSet<Cell> = old.union(&new).copied().collect();
            routes.extend(self.grid.loose_near(&near));
        }
        // Nets that no longer exist lose their rows; those that do are checked again.
        for id in scope.old_nets.iter().chain(nets.iter()) {
            match conn.net(*id) {
                Some(net) => {
                    self.set_traced(Key::Net(*id), net_checks(doc, *id, net));
                    if !net.wires.is_empty() && net.numbers.is_empty() {
                        self.unnumbered.insert(Place::Net(*id));
                    } else {
                        self.unnumbered.remove(Place::Net(*id));
                    }
                }
                None => {
                    self.set_traced(Key::Net(*id), Default::default());
                    self.unnumbered.remove(Place::Net(*id));
                }
            }
        }
        let names = NetNames::default();
        if !scope.wires.is_empty() {
            let draws = crate::styles::wire::WireDraws::new(doc);
            let enclosures = Enclosures::default();
            for c in &scope.wires {
                let v = conductor_checks(doc, &draws, &enclosures, &names, *c);
                self.set(Key::Wire(*c), v);
            }
        }
        for r in &routes {
            let v = route_checks(doc, &names, *r, &self.grid, tol);
            self.set(Key::Route(*r), v);
        }
        // A terminal's sides are one point: when one is touched, every side is checked again (one carries its row).
        let mut points = scope.connection_points.clone();
        for t in &scope.connection_points {
            let Some(x) = doc.connection_points().get(t).filter(|x| x.key.as_ref().is_some_and(|k| k.edge().is_some())) else { continue };
            points.extend(
                doc.connection_points_of(x.owner)
                    .filter(|(_, y)| y.label == x.label && y.key.as_ref().is_some_and(|k| k.edge().is_some()))
                    .map(|(id, _)| id),
            );
        }
        // One side of a coil wired or not is a row of the other.
        let devices: BTreeSet<DeviceId> = points.iter().filter_map(|t| doc.connection_points().get(t)?.device()).collect();
        points.extend(devices.into_iter().flat_map(|c| super::miswired::coil_sides(doc, c)).flat_map(|(a, b)| [a, b]));
        points.extend(read_through);
        for t in &points {
            self.set(Key::ConnectionPoint(*t), connection_point_checks(doc, *t));
        }
        // Wiring across a device follows its points' nets: a device with two points on a net checked again, a connector
        // with one, a device touched itself or at a point, and one that had a row, traced below (the wire that made it may be gone).
        let mut miswired: BTreeSet<DeviceId> = scope.devices.clone();
        miswired.extend(scope.connection_points.iter().filter_map(|t| doc.connection_points().get(t)?.device()));
        miswired.extend(nets.iter().filter_map(|id| conn.net(*id)).flat_map(|n| connectors_on(doc, n)));
        miswired.extend(nets.iter().filter_map(|id| conn.net(*id)).flat_map(|n| on_twice(doc, n)));
        for c in &miswired {
            self.set_shorts(doc, *c);
        }
        // A device's half-wired poles, its + and - and its supply follow what lands on its own points; where that
        // goes, the nets traced.
        let changed: BTreeSet<NetKey> = scope.old_nets.union(&nets).copied().collect();
        let own_points = scope.connection_points.iter().filter_map(|t| doc.connection_points().get(t)?.device());
        let mut traced: BTreeSet<Key> = scope
            .devices
            .iter()
            .copied()
            .chain(own_points)
            .flat_map(|c| [Key::DeadEnd(c), Key::Reversed(c), Key::Poles(c), Key::Supply(c), Key::Signals(c), Key::Pulses(c)])
            .collect();
        traced.extend(changed.iter().filter_map(|n| self.traced_by.get(n)).flatten().copied());
        // What a PLC channel says of itself is read by the pulses that come to it.
        let slots = scope.devices.iter().filter(|c| crate::plc::edit::slot_of(doc, **c).is_some());
        let at_slots = slots.flat_map(|c| doc.connection_points_of(*c)).filter_map(|(t, _)| conn.net_of_connection_point(t));
        let pulses = at_slots.filter_map(|n| self.traced_by.get(&n)).flatten().filter(|k| matches!(k, Key::Pulses(_)));
        traced.extend(pulses.copied());
        traced.extend(nets.iter().filter_map(|id| conn.net(*id)).flat_map(|n| strips_on(doc, n)).map(Key::StripLinks));
        traced.extend(naming.iter().filter(|k| {
            matches!(k, Key::Miswired(_) | Key::DeadEnd(_) | Key::Reversed(_) | Key::Poles(_) | Key::Supply(_) | Key::StripLinks(_) | Key::Pulses(_))
        }));
        // The signals between supplies: what one ends at may be called or stand elsewhere, and the returns may be joined on a
        // net that was not one of theirs before.
        let ends_at = |s: &Signal| s.devices(doc).any(|c| scope.devices.contains(&c));
        let joins = |n: &NetKey| conn.net(*n).is_some_and(|n| n.potentials.keys().any(|p| self.returns.contains(p)));
        let mut returns = naming.contains(&Key::SignalReturns)
            || !self.signals.is_empty() && (self.signals.values().flatten().any(ends_at) || nets.iter().any(joins));
        let paths = Paths::new(doc);
        for key in traced {
            match key {
                Key::Net(id) => {
                    if let Some(net) = conn.net(id) {
                        self.set_traced(key, net_checks(doc, id, net));
                    }
                }
                Key::Miswired(c) => self.set_shorts(doc, c),
                Key::DeadEnd(c) => self.set_traced(key, dead_ends(doc, c)),
                Key::Reversed(c) => self.set_traced(key, reversed(doc, c)),
                Key::Poles(c) => self.set(key, no_poles(doc, c)),
                Key::Supply(c) => self.set_traced(key, supply_mismatch(&paths, c)),
                Key::StripLinks(c) => self.set_traced(key, strip_links(doc, c)),
                Key::Signals(c) => returns |= self.set_signals(&paths, c),
                Key::SignalReturns => returns = true,
                Key::Pulses(c) => self.set_pulses(&paths, c),
                _ => {}
            }
        }
        if returns {
            self.set_signal_returns(&paths);
        }
        let mut places = Places::new(doc);
        for c in &scope.devices {
            self.set(Key::Device(*c), component_checks_in(&mut places, *c, m));
        }
        // An arrow's tail and tip are two places for one wire: a wire landed or lifted at one re-checks the arrow.
        let landed: BTreeSet<ecad_model::AidId> = points.iter().filter_map(|t| doc.connection_points().get(t)?.owner.aid()).collect();
        for a in landed.iter().filter(|a| !scope.aids.contains(a)) {
            self.set(Key::Aid(*a), aid_checks(doc, *a));
        }
        for a in &scope.aids {
            self.set(Key::Aid(*a), aid_checks(doc, *a));
        }
        for k in &scope.cable_references {
            self.set(Key::CableReferences(*k), reference_checks(doc, *k));
        }
        let of = crate::wires::routes::LineWires::new(doc);
        for k in &scope.cables {
            self.set(Key::Cable(*k), cable_checks_in(&mut places, &of, *k));
        }
        // The own rows of the pages the re-checked wires are on, and of the pages
        // that had a row (a wire removed or recoloured there).
        let mut pages: BTreeSet<PageId> = BTreeSet::new();
        for c in &scope.wires {
            pages.extend(crate::wires::routes::wire_pages(doc, *c));
        }
        pages.extend(routes.iter().filter_map(|r| doc.routes().get(r)).map(|r| r.page));
        // Where a line went, another line of its net may show the number now.
        pages.extend(scope.slash_pages.iter().chain(&scope.symbol_pages));
        let renumbered: BTreeSet<NetKey> = scope.renumbered.iter().filter_map(|w| conn.net_of_conductor(*w)).collect();
        for w in renumbered.iter().filter_map(|n| conn.net(*n)).flat_map(|n| &n.wires) {
            pages.extend(crate::wires::routes::wire_pages(doc, *w));
        }
        // A label that moved or reads otherwise may print over something.
        self.texts_behind.extend(&pages);
        // A row says the wire of a net with no number by a point of the net.
        for w in changed.iter().filter_map(|n| conn.net(*n)).filter(|n| n.numbers.is_empty()).flat_map(|n| &n.wires) {
            let with_rows = crate::wires::routes::wire_pages(doc, *w).into_iter().filter(|p| self.by_key.contains_key(&Key::Texts(*p)));
            self.texts_behind.extend(with_rows.collect::<Vec<_>>());
        }
        pages.extend(
            self.keys_in(Key::Page(PageId(0))..=Key::Page(PageId(u128::MAX))).filter_map(|k| if let Key::Page(p) = k { Some(p) } else { None }),
        );
        if scope.labels {
            pages.extend(doc.pages().keys());
        }
        for page in pages {
            let rows = if doc.pages().contains_key(&page) { page_checks(doc, page, m) } else { Vec::new() };
            self.set(Key::Page(page), rows);
        }
        // The stored values the ops reached; a row says what is used instead, which any level may have changed.
        let mut stored = std::mem::take(&mut scope.stored.holders);
        stored.extend(
            self.by_key.range(Key::Stored(stored::Holder::Project)..).map_while(|(k, _)| if let Key::Stored(h) = k { Some(*h) } else { None }),
        );
        if scope.stored.all {
            stored.extend(stored::holders(doc));
        }
        for h in stored {
            self.set(Key::Stored(h), stored::rows(&mut places, h, registry));
        }
        // The rated subjects the ops reached, and the count rows.
        let rated = naming.iter().filter_map(|k| if let Key::Rating(s) = k { Some(*s) } else { None });
        // A cable's rows are at its first drawing, which another page's place in the book may change.
        let cables = scope.cables.iter().map(|k| RatedSubject::Cable(*k)).filter(|s| self.by_key.contains_key(&Key::Rating(*s)));
        let rated: BTreeSet<RatedSubject> = kept.last.iter().copied().chain(rated).chain(cables).collect();
        for s in &rated {
            let rows = kept.results.get(s).map(|r| crate::circuits::rows::rows(doc, r)).unwrap_or_default();
            self.set(Key::Rating(*s), rows);
        }
        if !kept.last.is_empty() || rating.reached() {
            self.set(Key::RatingSummary, crate::circuits::rows::summary_rows(doc, kept));
        }
        // The loads down the way from what changed.
        let mut reached = changed.clone();
        reached.extend(kept.last.iter().flat_map(|s| crate::circuits::supply::nets_of(doc, *s)));
        let points = scope.devices.iter().flat_map(|c| doc.connection_points_of(*c)).map(|(t, _)| t);
        reached.extend(points.filter_map(|t| conn.net_of_connection_point(t)));
        if !reached.is_empty() {
            let had = self.keys_in(Key::LoadDrop(DeviceId(0))..=Key::LoadDrop(DeviceId(u128::MAX)));
            let had = had.filter_map(|k| if let Key::LoadDrop(d) = k { Some(d) } else { None }).collect();
            self.set_load_drops(crate::circuits::load_drop::reached(doc, power, kept, &reached, &had));
        }
        // A cable's style rows are at its first drawing too.
        let drawn = |c: &Check| matches!(c.object, Object::Cable(k) if scope.cables.contains(&k));
        scope.styles |= self.by_key.get(&Key::Styles).is_some_and(|rows| rows.iter().any(drawn));
        for s in PROJECT_SOURCES {
            if s.touched(&scope) {
                self.set(s.key(), s.checks(doc, registry, m));
            }
        }
        // An enclosure taken away has no rows left. A row of a busbar on two rails may name a rail of another enclosure.
        let on_panels = std::mem::take(&mut scope.on_panels);
        let mut bars = on_panels.clone();
        if !bars.is_empty() {
            let had = self.keys_in(Key::BusbarRails(EnclosureId(0))..=Key::BusbarRails(EnclosureId(u128::MAX)));
            bars.extend(had.filter_map(|k| if let Key::BusbarRails(e) = k { Some(e) } else { None }));
        }
        // What is still to place is told by the devices in an enclosure, wherever they stand; a dimension that lost its end
        // by the number of its page, which another page may change.
        let mut panels = on_panels.clone();
        let housing = power.housing();
        panels.extend(&housing.of);
        if housing.all {
            panels.extend(doc.enclosures().keys());
        }
        if scope.relocate {
            let numbered = |rows: &[Check]| rows.iter().any(|c| c.kind == Kind::DimensionOrphan);
            let had = self.by_key.range(Key::OnPanel(EnclosureId(0))..=Key::OnPanel(EnclosureId(u128::MAX)));
            panels.extend(had.filter(|(_, rows)| numbered(rows)).filter_map(|(k, _)| if let Key::OnPanel(e) = k { Some(*e) } else { None }));
        }
        for e in panels {
            self.set(Key::OnPanel(e), crate::panel::checks::rows(doc, e, power.devices_in(e)));
        }
        for e in on_panels {
            self.set(Key::InDepth(e), crate::panel::checks::depth_rows(doc, e));
        }
        for e in bars {
            self.set(Key::BusbarRails(e), crate::panel::busbar_rails::rows(doc, e));
        }
        if scope.images {
            self.set(Key::Images, super::images::rows(doc, &self.lost));
        }
        if scope.panel {
            self.set(Key::PartViews, crate::panel::from_3d::rows::lost_views(doc, &self.lost));
        }
        self.set_power(&mut places, power, scope.power, &scope.devices);
        self.read_bought(doc, std::mem::take(&mut scope.bought), &changed, plc, m);
        self.texts_behind.extend(scope.pages_of_texts(doc));
        self.provisional = ecad_model::naming::numbering::provisional_on(doc);
        self.set_unnumbered();
        self.revision += 1;
    }
}
