//! The Power and Heat rows of the Checks list: a source over its capacity, above the warn level or past
//! its boost, or not checked against them as a load's current is not known; a load fed by two sources, or reached by none; a
//! source with loads and no rated current; loads with no current data; a motor with power and no rated current; a potential with no supply typed or no source
//! reaching it; a `fed_by` naming a device that is gone; a power supply or transformer with no supply side;
//! a trace stopped at its bound; and each enclosure with heat conditions whose heat loss is over or near its
//! capacity, or not checked against it as a load's current is not known, whose heater is short, whose limit is not above its ambient, with no heat transfer chosen, or
//! with devices that have no heat loss typed.
//!
//! A project with no source that has a capacity and no enclosure with heat conditions has no rows, but
//! for a power supply with no supply side and a `fed_by` that is gone.
//!
//! # Update map
//! Kept by what they are about: a device, with the sources it is and what it is as a load; an enclosure; and the project.
//! After a commit the rows are made again of what the update of the power says it reached
//! ([`Reached`]), of the devices the commit names, and of the loads that name one of these
//! as their source. All of them are, after an effect on what every row is worded or placed by ([`touches`]).
//! The few that count over the project ([`Rows::of_project`]) are made from kept counts ([`Tallies`]).

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::document::effect::Effect;
use ecad_model::naming::numbering::Places;
use ecad_model::{DeviceId, Document, EnclosureId, ObjectRef};

use crate::checks::counted::Counted;
use crate::checks::shown::Place;
use crate::checks::{About, Check, Fill, Fix, KNOWN_LOADS_ONLY, Key, Kind, Object, Sentence};
use crate::circuits::budget::{self, Budget, CurrentFrom, SourceBudget};
use crate::circuits::links::Links;
use crate::circuits::load_tree::{self, LoadTree, SourceKey, SourceType, Unreached};
use crate::circuits::paths::Paths;
use crate::panel::heat::{EnclosureBudget, Temperatures};

/// Whether `effect` may change every Power and Heat row (the slot's update map): what they are worded, placed or limited by.
pub(crate) fn touches(effect: &Effect<'_>) -> bool {
    match effect {
        // No source and no load is worked out from what wire a potential takes.
        Effect::Settings { before, after } if before.rewired(after).is_some() => false,
        Effect::Page { .. }
        | Effect::Settings { .. }
        | Effect::Standard { .. }
        | Effect::Style { .. }
        | Effect::Designation { .. }
        | Effect::Project { .. }
        | Effect::Enclosure { .. } => true,
        Effect::Definition { before, after, .. } => before.is_some() && after.is_some(),
        Effect::Prop { object, .. } => matches!(object, ObjectRef::Project | ObjectRef::Standard),
        Effect::Rep { .. }
        | Effect::Device { .. }
        | Effect::DeviceDefinition { .. }
        | Effect::Aid { .. }
        | Effect::FieldRule { .. }
        | Effect::CheckChoice
        | Effect::BomOrder
        | Effect::OutputSet
        | Effect::Report
        | Effect::Layer { .. }
        | Effect::Item { .. }
        | Effect::ConnectionPoint { .. }
        | Effect::Wire { .. }
        | Effect::Route { .. }
        | Effect::Cable { .. }
        | Effect::Version { .. }
        | Effect::Folder { .. }
        | Effect::LoosePart { .. }
        | Effect::PanelItem { .. }
        | Effect::Underlay { .. }
        | Effect::Image { .. }
        | Effect::Attachment { .. }
        | Effect::PlacedImage { .. }
        | Effect::DeviceLink { .. } => false,
    }
}

/// What an update of the power reaches of the rows.
#[derive(Debug, Default)]
pub(crate) struct Reached {
    /// Every row.
    pub(crate) all: bool,
    pub(crate) devices: BTreeSet<DeviceId>,
    pub(crate) enclosures: BTreeSet<EnclosureId>,
}

impl Reached {
    pub(crate) fn any(&self) -> bool {
        self.all || !self.devices.is_empty() || !self.enclosures.is_empty()
    }
}

/// What the rows that go by every source are made from, kept so that no source is read again for them.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Tallies {
    /// The sources with a rated current. With none, only what is wrong with the data has rows.
    rated: BTreeSet<SourceKey>,
    /// The loads under a source with no current and no power.
    no_data: Counted,
    /// The potentials each source gives, and how many sources give each.
    gives: BTreeMap<SourceKey, Vec<String>>,
    given: BTreeMap<String, usize>,
}

impl Tallies {
    pub(super) fn of(sums: &Budget, links: &Links) -> Tallies {
        let mut out = Tallies::default();
        out.follow(sums, links, sums.sources.keys(), links.fed());
        out
    }

    pub(super) fn has_rated(&self) -> bool {
        !self.rated.is_empty()
    }

    /// Read `sources` and `loads` again, which may be gone.
    pub(super) fn follow<'k>(
        &mut self, sums: &Budget, links: &Links, sources: impl IntoIterator<Item = &'k SourceKey>, loads: impl IntoIterator<Item = DeviceId>,
    ) {
        for k in sources {
            let now = sums.sources.get(k);
            if now.is_some_and(|b| b.rated.is_some()) {
                self.rated.insert(k.clone());
            } else {
                self.rated.remove(k);
            }
            for p in self.gives.remove(k).into_iter().flatten() {
                if let Some(n) = self.given.get_mut(&p) {
                    *n -= 1;
                    if *n == 0 {
                        self.given.remove(&p);
                    }
                }
            }
            if let Some(b) = now.filter(|b| !b.potentials.is_empty()) {
                b.potentials.iter().for_each(|p| *self.given.entry(p.clone()).or_default() += 1);
                self.gives.insert(k.clone(), b.potentials.clone());
            }
        }
        for d in loads {
            let missing =
                |b: &SourceBudget| b.load_of(d).is_some_and(|l| l.from == CurrentFrom::NoData) || b.branches_of(d).any(|x| x.from.is_missing());
            if links.feeding(d).filter_map(|k| sums.sources.get(k)).any(missing) {
                self.no_data.insert(Place::About(About::Device(d)));
            } else {
                self.no_data.remove(Place::About(About::Device(d)));
            }
        }
    }
}

fn n(v: f64) -> String {
    ecad_model::geometry::units::number_text((v * 100.0).round() / 100.0, "")
}

/// `v` and `limit` with enough decimals (two at least) that a `v` over `limit` never reads equal.
fn apart(v: f64, limit: f64) -> (String, String) {
    use ecad_model::geometry::units::{decimal_text, digits_apart};
    let d = digits_apart(v, &[limit], 2);
    (decimal_text(v, d), decimal_text(limit, d))
}

/// Share `u` (1 = 100 %) as a percent, with enough decimals that it never reads as `warn` or 100 %.
fn percent(u: f64, warn: f64) -> String {
    use ecad_model::geometry::units::{decimal_text, digits_apart};
    let p = u * 100.0;
    decimal_text(p, digits_apart(p, &[warn * 100.0, 100.0], 0))
}

/// Every Power and Heat row of the project, its load tree traced from scratch.
pub fn checks(doc: &Document) -> Vec<Check> {
    checks_with(doc, &load_tree::tree(doc))
}

/// Every Power and Heat row of the project, with its load tree `tree`.
pub fn checks_with(doc: &Document, tree: &LoadTree) -> Vec<Check> {
    let links = &Links::of(tree);
    let sums = &budget::budget(doc, tree, budget::Options::of(doc), &|_| None);
    let (heat, tallies) = (&Temperatures::of(doc, sums), &Tallies::of(sums, links));
    let rows = Rows { tree, links, sums, heat, tallies };
    let places = &mut Places::new(doc);
    let mut out: Vec<Check> = doc.devices().keys().flat_map(|c| rows.of_device(places, *c)).collect();
    out.extend(doc.enclosures().keys().flat_map(|e| rows.of_enclosure(doc, *e)));
    out.extend(rows.of_project(doc));
    out
}

/// What the rows are made from: the load tree with its index, the sums before derating, the temperatures inside the enclosures
/// and the counts over the project.
#[derive(Clone, Copy)]
pub(crate) struct Rows<'a> {
    pub(super) tree: &'a LoadTree,
    pub(super) links: &'a Links,
    pub(super) sums: &'a Budget,
    pub(super) heat: &'a Temperatures,
    pub(super) tallies: &'a Tallies,
}

impl Rows<'_> {
    /// Every key there is a device or an enclosure for.
    pub(crate) fn every_key(doc: &Document) -> BTreeSet<Key> {
        doc.devices().keys().map(|c| Key::PowerOf(*c)).chain(doc.enclosures().keys().map(|e| Key::Heat(*e))).collect()
    }

    /// The keys of what is `reached`, of the devices `named`, which may be called something else, and of the loads whose rows
    /// name one of these as their source.
    pub(crate) fn keys(&self, reached: &Reached, named: &BTreeSet<DeviceId>) -> BTreeSet<Key> {
        let fed = |c: &DeviceId| self.sums.sources_of(*c).filter_map(|(k, _)| self.tree.sources.get(k)).flat_map(|(_, w)| w.loads.keys());
        let naming = named.iter().flat_map(fed).filter(|d| self.links.feeding(**d).nth(1).is_some());
        let devices = reached.devices.iter().chain(named).chain(naming).map(|c| Key::PowerOf(*c));
        devices.chain(reached.enclosures.iter().map(|e| Key::Heat(*e))).collect()
    }

    /// The rows of device `c`: of its own data, of each source it is, and of it as a load.
    pub(crate) fn of_device(&self, places: &mut Places<'_>, c: DeviceId) -> Vec<Check> {
        #[cfg(feature = "test-counts")]
        crate::dev::count(crate::dev::Counted::PowerRows);
        let doc = places.doc();
        let mut out = Vec::new();
        let Some(d) = doc.devices().get(&c) else { return out };
        if load_tree::lacks_supply_side(doc, c) {
            let said = Sentence::new("{tag} has no supply side: set the side of its points in Symbol properties, under Connection points");
            out.push(device_row(places, Kind::PowerNoSupplySide, c, said.with("tag", Fill::own(crate::devices::tags::tag_words(doc, c)))));
        }
        let ignored = if d.datasheet.power.is_empty() { Vec::new() } else { d.datasheet.power.ignored() };
        if !ignored.is_empty() {
            out.push(device_row(places, Kind::PowerValueIgnored, c, out_of_range(crate::devices::tags::tag_words(doc, c), ignored)));
        }
        if self.tallies.has_rated() {
            for (k, b) in self.sums.sources_of(c) {
                self.source_rows(places, k, b, &mut out);
            }
            self.load_rows(places, c, &mut out);
        }
        out
    }

    /// The rows of enclosure `e`.
    pub(crate) fn of_enclosure(&self, doc: &Document, e: EnclosureId) -> Vec<Check> {
        #[cfg(feature = "test-counts")]
        crate::dev::count(crate::dev::Counted::PowerRows);
        let mut out = Vec::new();
        let ignored = doc.enclosures().get(&e).and_then(|x| x.heat.as_ref()).map(|h| h.ignored()).unwrap_or_default();
        if !ignored.is_empty() {
            let said = out_of_range(crate::circuits::heat_command::enclosure_tag(doc, e), ignored);
            let page = crate::panel::page_of(doc, e);
            out.push(Check { kind: Kind::PowerValueIgnored, page, at: None, object: Object::Enclosure(e), said, fix: None });
        }
        if let Some(b) = self.heat.budget(doc, self.sums, e) {
            heat_rows(doc, &b, &mut out);
        }
        out
    }

    /// Source `key` in a sentence.
    fn words(&self, doc: &Document, key: &SourceKey) -> Fill {
        let tag = crate::circuits::trace::device_words(doc, key.device, key.output.as_deref());
        match self.tree.sources.get(key) {
            // The node's name alone does not say that its backplane is meant.
            Some((SourceType::PlcBackplane, _)) => Sentence::new("{node}'s backplane").with("node", tag).into(),
            _ => tag.into(),
        }
    }

    /// The rows of source `k`, of sums `b`.
    fn source_rows(&self, places: &mut Places<'_>, k: &SourceKey, b: &SourceBudget, out: &mut Vec<Check>) {
        let doc = places.doc();
        let warn = crate::defaults::power::warn_level(doc);
        let src = self.words(doc, k);
        let gives = budget::Capacity::of(doc, k.device, b.rated, self.heat.around(doc, k.device));
        // Said of a source whose load is not all known: its current drawn is at least this.
        let known = b.rests_on() == crate::circuits::circuit::RestsOn::KnownLoads;
        let rests_on = if known { KNOWN_LOADS_ONLY } else { "" };
        // Said of a source derated by a temperature that rests on such loads: its capacity is at most this.
        let gives_most = if gives.at_most { AT_MOST } else { "" };
        let over_boost = b.boost.is_some_and(|boost| b.inrush > boost);
        match (gives.amps, gives.load(b.current_drawn)) {
            (Some(cap), u) if u.is_some_and(|u| u > 1.0) || (cap <= 0.0 && b.current_drawn > 0.0) => {
                let (drawn, capacity) = apart(b.current_drawn, cap);
                out.push(device_row(
                    places,
                    Kind::PowerOver,
                    k.device,
                    match (known, gives.at_most) {
                        (true, true) => Sentence::new("{source}'s loads draw at least {drawn} A, by those whose current is known; its capacity is at most {capacity} A"),
                        (true, false) => Sentence::new("{source}'s loads draw at least {drawn} A, by those whose current is known; its capacity is {capacity} A"),
                        (false, true) => Sentence::new("{source}'s loads draw {drawn} A; its capacity is at most {capacity} A"),
                        (false, false) => Sentence::new("{source}'s loads draw {drawn} A; its capacity is {capacity} A"),
                    }
                    .with("source", Fill::own(src.clone()))
                    .also(k.output.clone().unwrap_or_default())
                    .also(rests_on)
                    .also(gives_most)
                    .with("drawn", drawn)
                    .with("capacity", capacity),
                ));
            }
            (Some(cap), Some(u)) if u > b.warn_at(warn) => out.push(device_row(
                places,
                Kind::PowerAboveWarn,
                k.device,
                match (known, gives.at_most) {
                    (true, true) => Sentence::new(
                        "{source}'s loads draw at least {drawn} A, by those whose current is known: {percent} % or more of its capacity of at most {capacity} A (warn at {warn} %)",
                    ),
                    (true, false) => {
                        Sentence::new("{source}'s loads draw at least {drawn} A, by those whose current is known: {percent} % of its capacity of {capacity} A (warn at {warn} %)")
                    }
                    (false, true) => {
                        Sentence::new("{source}'s loads draw {drawn} A, {percent} % or more of its capacity of at most {capacity} A (warn at {warn} %)")
                    }
                    (false, false) => Sentence::new("{source}'s loads draw {drawn} A, {percent} % of its capacity of {capacity} A (warn at {warn} %)"),
                }
                .with("source", Fill::own(src.clone()))
                .also(k.output.clone().unwrap_or_default())
                .also(rests_on)
                .also(gives_most)
                .with("drawn", n(b.current_drawn))
                .with("percent", percent(u, warn))
                .with("capacity", n(cap))
                .with("warn", percent(warn, warn)),
            )),
            (None, _) if !b.loads.is_empty() => {
                out.push(device_row(
                    places,
                    Kind::PowerNoCapacity,
                    k.device,
                    Sentence::new("{source} has loads but no rated current")
                        .with("source", Fill::own(src.clone()))
                        .also(k.output.clone().unwrap_or_default()),
                ));
            }
            // Its own load is all known, but not the heat around it.
            (Some(cap), _) if gives.at_most && !known && !over_boost => out.push(device_row(
                places,
                Kind::PowerLoadMissing,
                k.device,
                Sentence::new(
                    "{source}'s loads draw {drawn} A; not checked against its capacity of at most {capacity} A: the temperature inside is worked out from the loads whose current is known",
                )
                .with("source", Fill::own(src.clone()))
                .also(k.output.clone().unwrap_or_default())
                .also(gives_most)
                .with("drawn", n(b.current_drawn))
                .with("capacity", n(cap)),
            )),
            (Some(cap), _) if known && !over_boost => out.push(device_row(
                places,
                Kind::PowerLoadMissing,
                k.device,
                match (b.current_drawn > 0.0, gives.at_most) {
                    (true, true) => Sentence::new(
                        "{source}'s loads draw at least {drawn} A, by those whose current is known; not checked against its capacity of at most {capacity} A",
                    )
                    .with("drawn", n(b.current_drawn)),
                    (true, false) => {
                        Sentence::new("{source}'s loads draw at least {drawn} A, by those whose current is known; not checked against its capacity of {capacity} A")
                            .with("drawn", n(b.current_drawn))
                    }
                    (false, true) => {
                        Sentence::new("{source} has no load whose current is known; not checked against its capacity of at most {capacity} A")
                    }
                    (false, false) => Sentence::new("{source} has no load whose current is known; not checked against its capacity of {capacity} A"),
                }
                .with("source", Fill::own(src.clone()))
                .also(k.output.clone().unwrap_or_default())
                .also(gives_most)
                .with("capacity", n(cap)),
            )),
            _ => {}
        }
        if let Some(boost) = b.boost.filter(|_| over_boost) {
            let (inrush, boost) = apart(b.inrush, boost);
            out.push(device_row(
                places,
                Kind::PowerPeakOver,
                k.device,
                if known {
                    Sentence::new("{source}'s inrush is at least {inrush} A, by the loads whose current is known; its boost is {boost} A")
                } else {
                    Sentence::new("{source}'s inrush is {inrush} A; its boost is {boost} A")
                }
                .with("source", Fill::own(src.clone()))
                .also(k.output.clone().unwrap_or_default())
                .also(rests_on)
                .with("inrush", inrush)
                .with("boost", boost),
            ));
        }
        if let Some((_, walk)) = self.tree.sources.get(k).filter(|(_, w)| w.bounded) {
            out.push(device_row(
                places,
                Kind::PowerTraceBounded,
                k.device,
                Sentence::new("{source}'s trace stopped after {nets} nets")
                    .with("source", Fill::own(src.clone()))
                    .also(k.output.clone().unwrap_or_default())
                    .with("nets", walk.nets.len()),
            ));
        }
        let first = (k.clone(), SourceKey { device: DeviceId(0), output: None });
        for (_, back) in self.sums.loops.range(first..).take_while(|(from, _)| from == k) {
            let (src, other) = (self.words(doc, k), self.words(doc, back));
            out.push(device_row(
                places,
                Kind::PowerLoop,
                k.device,
                Sentence::new("{source} and {other} feed each other; the current {other} draws from {source} is left out")
                    .with("source", Fill::own(src))
                    .with("other", Fill::name(About::Device(back.device), other))
                    .also(k.output.clone().unwrap_or_default())
                    .also(back.output.clone().unwrap_or_default()),
            ));
        }
    }

    /// The rows of device `c` as a load.
    fn load_rows(&self, places: &mut Places<'_>, c: DeviceId, out: &mut Vec<Check>) {
        let doc = places.doc();
        let own = || Fill::own(crate::devices::tags::tag_words(doc, c));
        let unknown = |k: &SourceKey| self.sums.sources.get(k)?.load_of(c).map(|l| l.from == CurrentFrom::MotorNoCurrent);
        if self.links.feeding(c).filter_map(unknown).any(|unknown| unknown) {
            let said = Sentence::new("{tag} has power but no rated current; type the plate current");
            out.push(device_row(places, Kind::PowerMotorNoCurrent, c, said.with("tag", own())));
        }
        if self.tree.not_followed.contains(&c) {
            let said = Sentence::new("{tag} leads on to loads that no source counts: more current is drawn from what feeds it than is given");
            out.push(device_row(places, Kind::PowerLoadMissing, c, said.with("tag", own())));
        }
        // One past a device that is not followed, or on a potential no supply gives, has its row already.
        if self.tree.unreached.get(&c) == Some(&Unreached::NothingLeads) {
            let said = Sentence::new("{tag} is reached by no source: its current counts in no supply or breaker");
            out.push(device_row(places, Kind::PowerLoadUnreached, c, said.with("tag", own())));
        }
        // A slot's backplane is no second supply beside the one it is wired to.
        let supplies = |k: &&SourceKey| self.tree.sources.get(*k).is_some_and(|(ty, w)| *ty != SourceType::PlcBackplane && w.loads.contains_key(&c));
        let supplies: Vec<&SourceKey> = self.links.feeding(c).filter(supplies).collect();
        let mut feeding: Vec<String> = supplies.iter().map(|k| crate::circuits::trace::device_words(doc, k.device, k.output.as_deref())).collect();
        feeding.dedup();
        if let [first @ .., last] = feeding.as_slice()
            && !first.is_empty()
        {
            let sources: Vec<About> = supplies.iter().map(|k| About::Device(k.device)).collect();
            let said = Sentence::new("{tag} is fed by {first} and {last}")
                .with("tag", own())
                .with("first", Fill::names(sources, first.join(", ")))
                .with("last", Fill::own(last.clone()));
            out.push(device_row(places, Kind::PowerTwoSources, c, said));
        }
    }

    /// The rows that count over the project, and those of its potentials.
    pub(crate) fn of_project(&self, doc: &Document) -> Vec<Check> {
        let mut out = Vec::new();
        potential_rows(doc, &mut out);
        if !self.tallies.has_rated() {
            return out;
        }
        let count = self.tallies.no_data.len();
        if count > 0 {
            let said = if count == 1 {
                Sentence::new("1 load under a source has no current and no power")
            } else {
                Sentence::new("{n} loads under sources have no current and no power").with("n", count)
            };
            out.push(Check {
                kind: Kind::PowerNoLoadData,
                page: None,
                at: None,
                object: Object::None,
                said: said.counting(self.tallies.no_data.clone()),
                fix: None,
            });
        }
        let checked = |name: &str| doc.settings().wiring.potential(name).is_none_or(|p| p.checked);
        let mut unfed = self.tree.unfed.clone();
        // The nets with a load are counted there; these have only breakers and supplies.
        let conn = doc.connectivity();
        let paths = Paths::new(doc);
        let with_load = |n: ecad_model::NetKey| conn.net(n).is_some_and(|net| net.connection_points.iter().any(|t| load_tree::draws_at(&paths, *t)));
        for ((_, start), why) in &self.tree.not_given {
            if let Unreached::Potential(name) = why
                && !with_load(*start)
            {
                *unfed.entry(name.clone()).or_default() += 1;
            }
        }
        for (name, nets) in unfed.iter().filter(|(name, _)| checked(name)) {
            // Fed by a device that is there but feeds nothing: name it rather than ask for one.
            let not_source = doc
                .settings()
                .wiring
                .potential(name)
                .and_then(|p| p.fed_by)
                .filter(|d| doc.devices().contains_key(d) && self.sums.sources_of(*d).next().is_none());
            let said = match (not_source, *nets == 1) {
                (Some(d), true) => Sentence::new("{name}: 1 net reaches no supply; Fed by {source}, which is not a source")
                    .with("source", Fill::name(About::Device(d), crate::devices::tags::tag_words(doc, d))),
                (Some(d), false) => Sentence::new("{name}: {nets} nets reach no supply; Fed by {source}, which is not a source")
                    .with("source", Fill::name(About::Device(d), crate::devices::tags::tag_words(doc, d))),
                (None, true) => Sentence::new("{name}: 1 net reaches no supply; set Fed by"),
                (None, false) => Sentence::new("{name}: {nets} nets reach no supply; set Fed by"),
            }
            .with("name", Fill::names(doc.settings().wiring.potential(name).map(|p| About::Potential(p.id)), name.clone()))
            .with("nets", *nets);
            out.push(Check { kind: Kind::PowerPotentialUnfed, page: None, at: None, object: Object::None, said, fix: Some(Fix::OpenPotentials) });
        }
        for p in doc
            .settings()
            .wiring
            .potentials
            .iter()
            .filter(|p| p.checked && p.supply.is_none() && p.may_feed() && self.tallies.given.contains_key(p.name.as_str()))
        {
            out.push(Check {
                kind: Kind::PowerNoSupply,
                page: None,
                at: None,
                object: Object::None,
                said: Sentence::new("{potential} has no supply typed; power on its nets gives no current")
                    .with("potential", Fill::name(About::Potential(p.id), p.name.to_string())),
                fix: Some(Fix::OpenPotentials),
            });
        }
        out
    }
}

/// A potential's `fed_by` naming a device that is gone.
fn potential_rows(doc: &Document, out: &mut Vec<Check>) {
    for p in &doc.settings().wiring.potentials {
        if p.checked && p.fed_by.is_some_and(|c| !doc.devices().contains_key(&c)) {
            out.push(Check {
                kind: Kind::PowerFedByMissing,
                page: None,
                at: None,
                object: Object::None,
                said: Sentence::new("{potential} is fed by a device that is no longer in the project")
                    .with("potential", Fill::name(About::Potential(p.id), p.name.to_string())),
                fix: Some(Fix::OpenPotentials),
            });
        }
    }
}

/// A row on device `c`, at its first symbol.
fn device_row(places: &mut Places<'_>, kind: Kind, c: DeviceId, said: Sentence) -> Check {
    let (page, at) = crate::symbols::reps::goto_place_in(places, c).map_or((None, None), |(p, a)| (Some(p), a));
    let fix = match kind {
        Kind::PowerOver
        | Kind::PowerAboveWarn
        | Kind::PowerPeakOver
        | Kind::PowerLoadMissing
        | Kind::PowerTwoSources
        | Kind::PowerNoCapacity
        | Kind::PowerLoop => Some(Fix::ShowPower(c)),
        _ => None,
    };
    Check { kind, page, at, object: Object::Device(c), said, fix }
}

/// A value out of range in a file made elsewhere: not used, and said so.
fn out_of_range(who: String, fields: Vec<&'static str>) -> Sentence {
    let said = if fields.len() == 1 {
        Sentence::new("{who}'s {fields} is out of range and is not used")
    } else {
        Sentence::new("{who}'s {fields} are out of range and are not used")
    };
    said.with("who", Fill::own(who)).with("fields", Fill::Words(fields))
}

/// The fact of a row whose source may give less than it says: the temperature it is derated by rests on such loads.
const AT_MOST: &str = "gives at most";

fn heat_rows(doc: &Document, b: &EnclosureBudget, out: &mut Vec<Check>) {
    let code = crate::circuits::heat_command::enclosure_tag(doc, b.enclosure);
    let page = crate::panel::page_of(doc, b.enclosure);
    let e = b.enclosure;
    let no_entries = ecad_model::registry::styles::ids(doc, &crate::styles::heattransfer::CATALOGUE).is_empty();
    let mut row = |kind: Kind, said: Sentence| {
        let fix = match kind {
            Kind::HeatNoTransfer if no_entries => Fix::OpenPowerStandards,
            Kind::HeatNoTransfer => Fix::ChooseHeatTransfer(e),
            _ => Fix::ShowHeat(e),
        };
        out.push(Check { kind, page, at: None, object: Object::Enclosure(e), said, fix: Some(fix) })
    };
    let warn = crate::defaults::power::warn_level(doc);
    if b.limit_out_of_reach() {
        row(
            Kind::HeatLimitBelowAmbient,
            Sentence::new("{code}'s limit {limit} °C is not above its {ambient} °C ambient")
                .with("code", Fill::own(code.clone()))
                .with("limit", n(b.limit))
                .with("ambient", n(b.ambient)),
        );
    } else if b.ua.is_none() {
        row(Kind::HeatNoTransfer, Sentence::new("{code} has no heat transfer chosen").with("code", Fill::own(code.clone())));
    } else if let (Some(u), Some(capacity)) = (b.load(), b.capacity()) {
        // Said of heat that is not all known: its heat loss is at least this.
        let known = b.at_least();
        let rests_on = if known { KNOWN_LOADS_ONLY } else { "" };
        if u > 1.0 {
            let (loss, capacity) = apart(b.heat_loss, capacity);
            row(
                Kind::HeatOver,
                if known {
                    Sentence::new(
                        "{code}'s heat loss is at least {loss} W, by the loads whose current is known; its capacity is {capacity} W at {limit} °C",
                    )
                } else {
                    Sentence::new("{code}'s heat loss is {loss} W; its capacity is {capacity} W at {limit} °C")
                }
                .with("code", Fill::own(code.clone()))
                .also(rests_on)
                .with("loss", loss)
                .with("capacity", capacity)
                .with("limit", n(b.limit)),
            );
        } else if u > warn {
            row(
                Kind::HeatAboveWarn,
                if known {
                    Sentence::new("{code}'s heat loss is {percent} % or more of its capacity, by the loads whose current is known")
                } else {
                    Sentence::new("{code}'s heat loss is {percent} % of its capacity")
                }
                .with("code", Fill::own(code.clone()))
                .also(rests_on)
                .with("percent", percent(u, warn)),
            );
        } else if known {
            row(
                Kind::HeatLoadMissing,
                Sentence::new(
                    "{code}'s heat loss is at least {loss} W, by the loads whose current is known; not checked against its capacity of {capacity} W at {limit} °C",
                )
                .with("code", Fill::own(code.clone()))
                .with("loss", n(b.heat_loss))
                .with("capacity", n(capacity))
                .with("limit", n(b.limit)),
            );
        }
    }
    if let Some(need) = b.heater_needed().filter(|need| b.heating() < *need) {
        let tags = |counted: bool| -> Vec<String> {
            let of = b.climate.iter().filter(|c| !c.cools() && c.heating.is_some() == counted);
            of.map(|c| crate::devices::tags::tag_words(doc, c.device)).collect()
        };
        let (heaters, blank) = (tags(true), tags(false));
        let said = if heaters.is_empty() && !blank.is_empty() {
            Sentence::new("{code} needs {need} W of heating; {heaters} has no heater power typed").with("heaters", blank.join(", "))
        } else if heaters.is_empty() {
            Sentence::new("{code} needs {need} W of heating; no heater is located there")
        } else {
            Sentence::new("{code} needs {need} W of heating; {heaters} gives {heat} W")
                .with("heaters", heaters.join(", "))
                .with("heat", n(b.heating()))
        };
        row(Kind::HeatHeaterShort, said.with("code", Fill::own(code.clone())).with("need", n(need)));
    }
    let none = b.no_heat_loss();
    if none > 0 {
        let said = if none == 1 {
            Sentence::new("{code}: 1 device has no heat loss typed")
        } else {
            Sentence::new("{code}: {n} devices have no heat loss typed").with("n", none)
        };
        row(Kind::HeatNoLoss, said.with("code", Fill::own(code.clone())));
    }
}
