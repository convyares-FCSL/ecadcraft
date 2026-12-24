//! The kept Checks list (see [`super`]'s update map). The rules that measure text (a table over
//! the title block) take the text look, [`ecad_model::look::Look`]; `crate::views::ChecksView`
//! keeps the list, measuring with the look the engine supplies. The rating rows are worked out from
//! the rating results the project keeps in their own view ([`RatingView`]), the Power and Heat rows
//! from the load tree it keeps in another ([`PowerView`]).

use super::cables::{cable_checks_in, reference_checks};
use super::devices::component_checks_in;
use super::grid::{Cell, Grid};
use super::miswired::{connectors_on, dead_ends, device_shorts, on_twice, strip_links, strips_on};
use super::nets::{aid_checks, conductor_checks, connection_point_checks, net_checks, page_checks, route_checks};
use super::reversed::reversed;
use std::collections::BTreeSet;

use ecad_model::naming::numbering::Places;
use ecad_model::{Document, NetKey, PageId};

use crate::checks::choice::{Choice, IgnoredRow, tally};
use crate::checks::*;
use crate::circuits::kept::Kept;
use crate::circuits::load_tree::LoadTree;
use crate::circuits::power_view::PowerView;
use crate::circuits::view::RatingView;
use ecad_model::look::Look;

/// The kept Checks list (see the module docs).
#[derive(Debug, Clone, Default)]
pub struct Checks {
    by_key: BTreeMap<Key, Vec<Check>>,
    grid: Grid,
    /// Nets with conductors and no number (for the one Unnumbered row).
    unnumbered: BTreeSet<NetKey>,
    /// Provisional tags are on: the Unnumbered row is a warning, `… provisional`.
    provisional: bool,
    /// Bumped on every change, for views that copy the rows.
    pub revision: u64,
    /// Rows by severity (errors, warnings, info), kept by [`Checks::set`] (the badge reads
    /// them; nothing recounts the rows).
    counts: [usize; 3],
    /// What the project turned off and ignored: [`Checks::rows`] and the counts leave those rows out.
    choice: Choice,
    /// Bumped only when some row actually changed (an update that re-checked subjects and found
    /// the same rows leaves it), for views that show the rows themselves (the Release dialog).
    pub changed: u64,
    /// The nets each traced subject's rows were read from: one of them changed, the subject is traced again.
    traced: BTreeMap<Key, BTreeSet<NetKey>>,
    /// The pages whose type has checks and references off.
    off: BTreeSet<PageId>,
    /// What changed since [`Checks::mark`], while the list is marked.
    marked: Option<Marked>,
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
}

/// The open rows of the subjects a command changed: as they were, and as they are.
#[derive(Debug, Clone, Default)]
pub struct Moved {
    pub before: Vec<Check>,
    pub now: Vec<Check>,
}

impl Checks {
    /// The whole list, computed from scratch (open, reload, first show), its rating rows from the
    /// kept rating results `rating`, its Power and Heat rows from the load tree `power`.
    pub fn build_with(
        doc: &Document, tol: f64, m: &dyn Look, registry: &ecad_model::registry::data::Registry, rating: &Kept, power: &LoadTree,
    ) -> Self {
        let mut ch = Checks { off: ecad_model::document::sheet::checks_off_pages(doc), choice: Choice::of(doc), ..Checks::default() };
        for r in doc.routes().keys() {
            ch.grid.insert(doc, *r);
        }
        let conn = doc.connectivity();
        for (id, net) in conn.nets() {
            ch.set_traced(Key::Net(id), net_checks(doc, id, net));
            if !net.wires.is_empty() && net.numbers.is_empty() {
                ch.unnumbered.insert(id);
            }
        }
        let draws = crate::styles::wire::WireDraws::new(doc);
        for c in doc.wires().keys() {
            let v = conductor_checks(doc, &draws, *c);
            ch.set(Key::Wire(*c), v);
        }
        for r in doc.routes().keys() {
            let v = route_checks(doc, *r, &ch.grid, tol);
            ch.set(Key::Route(*r), v);
        }
        for t in doc.connection_points().keys() {
            ch.set(Key::ConnectionPoint(*t), connection_point_checks(doc, *t));
        }
        // One drawing order for the pass: the book is built at most once.
        let mut places = Places::new(doc);
        for c in doc.devices().keys() {
            ch.set(Key::Device(*c), component_checks_in(&mut places, *c, m));
            ch.set(Key::Miswired(*c), device_shorts(doc, *c));
            ch.set_traced(Key::DeadEnd(*c), dead_ends(doc, *c));
            ch.set_traced(Key::Reversed(*c), reversed(doc, *c));
            ch.set_traced(Key::StripLinks(*c), strip_links(doc, *c));
        }
        for a in doc.aids().keys() {
            ch.set(Key::Aid(*a), aid_checks(doc, *a));
        }
        for k in doc.cables().keys() {
            ch.set(Key::CableReferences(*k), reference_checks(doc, *k));
            ch.set(Key::Cable(*k), cable_checks_in(&mut places, *k));
        }
        for page in doc.pages().keys() {
            ch.set(Key::Page(*page), page_checks(doc, *page));
        }
        for h in stored::holders(doc) {
            ch.set(Key::Stored(h), stored::rows(&mut places, h, registry));
        }
        for s in PROJECT_SOURCES {
            ch.set(s.key(), s.checks(doc, registry, m));
        }
        for r in rating.results.values() {
            ch.set(Key::Rating(r.subject), crate::circuits::rows::rows(doc, r));
        }
        ch.set(Key::RatingSummary, crate::circuits::rows::summary_rows(doc, rating));
        ch.set(Key::Power, crate::circuits::power_checks::checks_with(doc, power));
        ch.provisional = ecad_model::naming::numbering::provisional_on(doc);
        ch.set_unnumbered();
        ch
    }

    /// Note every row that changes from now on, until [`Checks::moved`].
    pub fn mark(&mut self) {
        self.marked = Some(Marked::default());
    }

    /// The open rows of the subjects changed since [`Checks::mark`]; the list is no longer marked. A change to the
    /// project's choice, or a list built again, touches every subject.
    pub fn moved(&mut self) -> Moved {
        let Some(Marked { rows, choice, rebuilt }) = self.marked.take() else { return Moved::default() };
        let whole = rebuilt || choice.is_some();
        let was = choice.as_ref().unwrap_or(&self.choice);
        // Built again, the list says nothing of what a subject not noted had: it had none.
        let kept = self.by_key.iter().filter(|(k, _)| whole && !rebuilt && !rows.contains_key(k)).map(|(_, v)| v);
        let before = rows.values().chain(kept).flatten().filter(|c| was.is_open(c)).cloned().collect();
        let now = if whole {
            self.rows().cloned().collect()
        } else {
            rows.keys().filter_map(|k| self.by_key.get(k)).flatten().filter(|c| self.choice.is_open(c)).cloned().collect()
        };
        Moved { before, now }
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

    /// Work out the cover's rows again (after a change the cover's map names).
    pub fn set_cover(&mut self, doc: &Document, m: &dyn Look) {
        self.set(Key::Cover, crate::pages::front::check_rows(doc, m));
        self.revision += 1;
    }

    /// Which pictures are lost: their images' rows are worked out again when that changed.
    pub fn set_lost_images(&mut self, doc: &Document, lost: &std::sync::Arc<super::images::LostImages>) {
        if self.lost != *lost {
            self.lost = lost.clone();
            self.set(Key::Images, super::images::rows(doc, lost));
            self.revision += 1;
        }
    }

    /// Set the rows of a subject read by tracing, with the nets it was traced through.
    fn set_traced(&mut self, key: Key, (rows, nets): (Vec<Check>, BTreeSet<NetKey>)) {
        self.set(key, rows);
        if nets.is_empty() {
            self.traced.remove(&key);
        } else {
            self.traced.insert(key, nets);
        }
    }

    fn set(&mut self, key: Key, mut v: Vec<Check>) {
        // No electrical row on a page with checks and references off.
        let about_records = matches!(key, Key::Images | Key::Stored(_)) || PROJECT_SOURCES.iter().any(|s| s.key() == key && s.kept_on_pages_off());
        if !self.off.is_empty() && !about_records {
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
        if let Some(m) = self.marked.as_mut().filter(|m| !m.rebuilt) {
            m.rows.entry(key).or_insert(old.unwrap_or_default());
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
            m.choice.get_or_insert(was);
        }
        self.counts = tally(self.rows());
        self.changed += 1;
    }

    /// The open rows by severity: (errors, warnings, info). O(1): kept by every change.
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
                    },
                    fix: Some(Fix::Finalise),
                }
            } else {
                Check {
                    kind: Kind::Unnumbered,
                    page: None,
                    at: None,
                    object: Object::None,
                    said: if n == 1 { Sentence::new("1 net has no number") } else { Sentence::new("{n} nets have no number").with("n", n) },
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

    /// Re-check the subjects in `scope` on `doc`, the state after the commit. `scope` holds what
    /// each of the commit's effects names on the state before and on the state after
    /// ([`Scope::note`]; `crate::views::ChecksView` notes them). The rating rows follow `rating`,
    /// already updated for the same commit: the subjects it re-checked ([`Kept::last`]). The Power
    /// and Heat rows follow the load tree `power`, also already updated.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self, doc: &Document, mut scope: Scope, tol: f64, m: &dyn Look, registry: &ecad_model::registry::data::Registry, rating: &RatingView,
        power: &PowerView,
    ) {
        let kept = rating.kept();
        if scope.all {
            let lost = std::mem::take(&mut self.lost);
            let marked = self.take_mark();
            *self = Checks {
                revision: self.revision + 1,
                changed: self.changed + 1,
                marked,
                ..Checks::build_with(doc, tol, m, registry, kept, power.tree())
            };
            self.set_lost_images(doc, &lost);
            return;
        }
        self.set_choice(doc);
        // Geometry first: the grid must hold the new routes before any route is re-checked.
        let mut routes = scope.routes.clone();
        for r in &scope.routes {
            let old = self.grid.cells(*r);
            self.grid.insert(doc, *r);
            let new = self.grid.cells(*r);
            let near: BTreeSet<Cell> = old.union(&new).copied().collect();
            routes.extend(self.grid.loose_near(&near));
        }
        let conn = doc.connectivity();
        // Nets: those named, and those sharing their numbers.
        let mut nets: BTreeSet<NetKey> = BTreeSet::new();
        let mut numbers = std::mem::take(&mut scope.numbers);
        for n in &scope.nodes {
            if let Some(id) = conn.net_of(n) {
                nets.insert(id);
            }
        }
        for id in &nets {
            if let Some(net) = conn.net(*id) {
                numbers.extend(net.numbers.keys().cloned());
            }
        }
        // An unnumbered potential's shared number (`PE`) is never a shared-number error, so the
        // other nets carrying it have nothing to re-check (otherwise every PE edit would re-check
        // every PE net in the project).
        let exempt = |n: &str| doc.settings().wiring.potentials.iter().any(|p| !p.numbered && p.prefix.as_deref() == Some(n));
        for n in numbers.iter().filter(|n| !exempt(n)) {
            nets.extend(conn.nets_numbered(n).map(|(id, _)| id));
        }
        // Nets that no longer exist lose their rows; those that do are checked again.
        for id in scope.old_nets.iter().chain(nets.iter()) {
            match conn.net(*id) {
                Some(net) => {
                    self.set_traced(Key::Net(*id), net_checks(doc, *id, net));
                    if !net.wires.is_empty() && net.numbers.is_empty() {
                        self.unnumbered.insert(*id);
                    } else {
                        self.unnumbered.remove(id);
                    }
                }
                None => {
                    self.set_traced(Key::Net(*id), Default::default());
                    self.unnumbered.remove(id);
                }
            }
        }
        if !scope.wires.is_empty() {
            let draws = crate::styles::wire::WireDraws::new(doc);
            for c in &scope.wires {
                let v = conductor_checks(doc, &draws, *c);
                self.set(Key::Wire(*c), v);
            }
        }
        for r in &routes {
            let v = route_checks(doc, *r, &self.grid, tol);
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
        for t in &points {
            self.set(Key::ConnectionPoint(*t), connection_point_checks(doc, *t));
        }
        // A motor's supply follows the potentials of its nets: the motors on the nets checked again.
        let mut devices = scope.devices.clone();
        for id in &nets {
            for t in conn.net(*id).into_iter().flat_map(|n| n.connection_points.iter()) {
                if let Some(c) = doc.connection_points().get(t).and_then(|x| x.device())
                    && crate::devices::supply::motor_of(doc, c).is_some()
                {
                    devices.insert(c);
                }
            }
        }
        // Wiring across a device follows its points' nets: a device with two points on a net checked again, a connector
        // with one, a device touched itself or at a point, and one that had a row (the wire that made it may be gone).
        let mut miswired: BTreeSet<DeviceId> = scope.devices.clone();
        miswired.extend(scope.connection_points.iter().filter_map(|t| doc.connection_points().get(t)?.device()));
        miswired.extend(nets.iter().filter_map(|id| conn.net(*id)).flat_map(|n| connectors_on(doc, n)));
        miswired.extend(nets.iter().filter_map(|id| conn.net(*id)).flat_map(|n| on_twice(doc, n)));
        miswired.extend(self.by_key.keys().filter_map(|k| if let Key::Miswired(c) = k { Some(*c) } else { None }));
        for c in &miswired {
            self.set(Key::Miswired(*c), device_shorts(doc, *c));
        }
        // A device's half-wired poles and its + and - follow what lands on its own points; where that goes, the nets traced.
        let changed: BTreeSet<NetKey> = scope.old_nets.union(&nets).copied().collect();
        let own_points = scope.connection_points.iter().filter_map(|t| doc.connection_points().get(t)?.device());
        let mut traced: BTreeSet<Key> = scope.devices.iter().copied().chain(own_points).flat_map(|c| [Key::DeadEnd(c), Key::Reversed(c)]).collect();
        traced.extend(self.traced.iter().filter(|(_, n)| !n.is_disjoint(&changed)).map(|(k, _)| *k));
        traced.extend(nets.iter().filter_map(|id| conn.net(*id)).flat_map(|n| strips_on(doc, n)).map(Key::StripLinks));
        for key in traced {
            match key {
                Key::Net(id) => {
                    if let Some(net) = conn.net(id) {
                        self.set_traced(key, net_checks(doc, id, net));
                    }
                }
                Key::DeadEnd(c) => self.set_traced(key, dead_ends(doc, c)),
                Key::Reversed(c) => self.set_traced(key, reversed(doc, c)),
                Key::StripLinks(c) => self.set_traced(key, strip_links(doc, c)),
                _ => {}
            }
        }
        let mut places = Places::new(doc);
        for c in &devices {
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
        for k in &scope.cables {
            self.set(Key::Cable(*k), cable_checks_in(&mut places, *k));
        }
        // The dash budget of the pages the re-checked wires are on, and of the pages
        // that had a row (a wire removed or recoloured there).
        let mut pages: BTreeSet<PageId> = self.by_key.keys().filter_map(|k| if let Key::Page(p) = k { Some(*p) } else { None }).collect();
        for c in &scope.wires {
            pages.extend(crate::wires::routes::wire_pages(doc, *c));
        }
        pages.extend(routes.iter().filter_map(|r| doc.routes().get(r)).map(|r| r.page));
        for page in pages {
            let rows = if doc.pages().contains_key(&page) { page_checks(doc, page) } else { Vec::new() };
            self.set(Key::Page(page), rows);
        }
        // The stored values the ops reached; a row says what is used instead, which any level may have changed.
        let mut stored = std::mem::take(&mut scope.stored.holders);
        stored.extend(self.by_key.keys().filter_map(|k| if let Key::Stored(h) = k { Some(*h) } else { None }));
        if scope.stored.all {
            stored.extend(stored::holders(doc));
        }
        for h in stored {
            self.set(Key::Stored(h), stored::rows(&mut places, h, registry));
        }
        // The rated subjects the ops reached, and the count rows.
        if !kept.last.is_empty() || rating.reached() {
            for s in &kept.last {
                let rows = kept.results.get(s).map(|r| crate::circuits::rows::rows(doc, r)).unwrap_or_default();
                self.set(Key::Rating(*s), rows);
            }
            self.set(Key::RatingSummary, crate::circuits::rows::summary_rows(doc, kept));
        }
        for s in PROJECT_SOURCES {
            if s.touched(&scope) {
                self.set(s.key(), s.checks(doc, registry, m));
            }
        }
        if scope.images {
            self.set(Key::Images, super::images::rows(doc, &self.lost));
        }
        if scope.power {
            self.set(Key::Power, crate::circuits::power_checks::checks_with(doc, power.tree()));
        }
        self.provisional = ecad_model::naming::numbering::provisional_on(doc);
        self.set_unnumbered();
        self.revision += 1;
    }
}
