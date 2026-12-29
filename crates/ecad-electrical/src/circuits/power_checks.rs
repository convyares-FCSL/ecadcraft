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
//! The rows are worked out again, from the load tree the project keeps
//! ([`crate::circuits::power_view::PowerView`], updated in the stage before), after a commit that may
//! reach them ([`touches`]): a page, representation, device, continuation, symbol, property, setting, standard, style,
//! the project's lists or an enclosure; a connection point, wire or route through the tree.
//! Every other effect (a layer, a drawn item, a cable's own fields, a version, a folder, a loose part, a
//! panel item, a background drawing, a device link) does nothing. The sums are those kept with the tree; the rows of every
//! source and every enclosure are made from them each time.

use std::collections::BTreeSet;

use ecad_model::connectivity::wiring::PotentialKind;
use ecad_model::document::effect::Effect;
use ecad_model::{DeviceId, Document, Subject};

use crate::checks::{About, Check, Fill, Fix, KNOWN_LOADS_ONLY, Kind, Object, Sentence};
use crate::circuits::budget::{self, Budget, CurrentFrom, Options};
use crate::circuits::load_tree::{self, LoadTree, SourceKey, SourceType, Unreached};
use crate::panel::heat::EnclosureBudget;

/// Whether `effect` may change the Power or Heat rows (the slot's update map). A wire, its route and the points it lands on
/// change them through the load tree alone, which says when it is another ([`crate::circuits::power_view::PowerView`]).
pub(crate) fn touches(doc: &Document, effect: &Effect<'_>) -> bool {
    // With no devices and no enclosures there is nothing to sum until one is added.
    if doc.devices().is_empty() && doc.enclosures().is_empty() && !matches!(effect, Effect::Device { .. } | Effect::Enclosure { .. }) {
        return false;
    }
    match effect {
        Effect::Rep { before, after, .. } => before.iter().chain(after.iter()).any(|r| !matches!(r.subject, Subject::Wire(_) | Subject::Route(_))),
        Effect::Page { .. }
        | Effect::Device { .. }
        | Effect::DeviceDefinition { .. }
        | Effect::Aid { .. }
        | Effect::Definition { .. }
        | Effect::Prop { .. }
        | Effect::Settings { .. }
        | Effect::Standard { .. }
        | Effect::FieldRule { .. }
        | Effect::CheckChoice
        | Effect::BomOrder
        | Effect::OutputSet
        | Effect::Report
        | Effect::Style { .. }
        | Effect::Designation { .. }
        | Effect::Project { .. }
        | Effect::Enclosure { .. } => true,
        Effect::Layer { .. }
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
        | Effect::PlacedImage { .. }
        | Effect::DeviceLink { .. } => false,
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
    checks_of(doc, tree, None)
}

/// [`checks_with`], from `sums`, those of `tree` before derating by the project's own starts, when they are kept.
pub(crate) fn checks_of(doc: &Document, tree: &LoadTree, sums: Option<&Budget>) -> Vec<Check> {
    let mut out = Vec::new();
    power_lacks_supply_side(doc, &mut out);
    ignored_rows(doc, &mut out);
    let has_heat = !doc.enclosures().is_empty();
    if tree.sources.is_empty() && !has_heat {
        potential_rows(doc, &mut out);
        return out;
    }
    let opts = Options { all_start: crate::defaults::power::all_start(doc), ..Options::default() };
    let sums = sums.cloned().unwrap_or_else(|| budget::budget(doc, tree, opts, &|_| None));
    let (budget, heat) = budget::derated_from(doc, tree, sums);
    if !tree.sources.is_empty() {
        power_rows(doc, tree, &budget, &mut out);
    }
    potential_rows(doc, &mut out);
    for b in heat.iter().filter(|b| b.has_heat_data) {
        heat_rows(doc, b, &mut out);
    }
    out
}

/// A value out of range in a file made elsewhere: not used, and said so.
fn ignored_rows(doc: &Document, out: &mut Vec<Check>) {
    let words = |who: String, fields: Vec<&'static str>| {
        let n = fields.len();
        if n == 1 {
            Sentence::new("{who}'s {fields} is out of range and is not used").with("who", Fill::own(who)).with("fields", Fill::Words(fields))
        } else {
            Sentence::new("{who}'s {fields} are out of range and are not used").with("who", Fill::own(who)).with("fields", Fill::Words(fields))
        }
    };
    for (c, d) in doc.devices().iter().filter(|(_, d)| !d.datasheet.power.is_empty()) {
        let fields = d.datasheet.power.ignored();
        if !fields.is_empty() {
            let tag = crate::devices::tags::tag_words(doc, *c);
            out.push(device_row(doc, Kind::PowerValueIgnored, *c, words(tag, fields)));
        }
    }
    for (e, x) in doc.enclosures() {
        let fields = x.heat.as_ref().map(|h| h.ignored()).unwrap_or_default();
        if !fields.is_empty() {
            let code = crate::circuits::heat_command::enclosure_tag(doc, *e);
            let page = crate::panel::page_of(doc, *e);
            let said = words(code, fields);
            out.push(Check { kind: Kind::PowerValueIgnored, page, at: None, object: Object::Enclosure(*e), said, fix: None });
        }
    }
}

/// A row on device `c`, at its first symbol.
fn device_row(doc: &Document, kind: Kind, c: DeviceId, said: Sentence) -> Check {
    let (page, at) = crate::symbols::reps::goto_place(doc, c).map_or((None, None), |(p, a)| (Some(p), a));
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

fn power_lacks_supply_side(doc: &Document, out: &mut Vec<Check>) {
    for c in doc.devices().keys().copied().filter(|c| load_tree::lacks_supply_side(doc, *c)) {
        let tag = crate::devices::tags::tag_words(doc, c);
        out.push(device_row(
            doc,
            Kind::PowerNoSupplySide,
            c,
            Sentence::new("{tag} has no supply side: set the side of its points in Properties, Symbol, Connection points")
                .with("tag", Fill::own(tag)),
        ));
    }
}

/// The fact of a row whose source may give less than it says: the temperature it is derated by rests on such loads.
const AT_MOST: &str = "gives at most";

fn power_rows(doc: &Document, tree: &LoadTree, budget: &Budget, out: &mut Vec<Check>) {
    if budget.sources.values().all(|b| b.capacity.is_none()) {
        return;
    }
    let warn = crate::defaults::power::warn_level(doc);
    let source_words = |k: &SourceKey| crate::circuits::trace::device_words(doc, k.device, k.output.as_deref());
    let words = |k: &SourceKey| -> Fill {
        let tag = source_words(k);
        match tree.sources.get(k) {
            // The node's name alone does not say that its backplane is meant.
            Some((SourceType::PlcBackplane, _)) => Sentence::new("{node}'s backplane").with("node", tag).into(),
            _ => tag.into(),
        }
    };
    let mut motors = BTreeSet::new();
    let mut no_data = BTreeSet::new();
    for (k, b) in &budget.sources {
        let src = words(k);
        // Said of a source whose load is not all known: its current drawn is at least this.
        let known = b.rests_on() == crate::circuits::circuit::RestsOn::KnownLoads;
        let rests_on = if known { KNOWN_LOADS_ONLY } else { "" };
        // Said of a source derated by a temperature that rests on such loads: its capacity is at most this.
        let gives_most = if b.at_most { AT_MOST } else { "" };
        let over_boost = b.boost.is_some_and(|boost| b.inrush > boost);
        match (b.capacity, b.load()) {
            (Some(cap), u) if u.is_some_and(|u| u > 1.0) || (cap <= 0.0 && b.current_drawn > 0.0) => {
                let (drawn, capacity) = apart(b.current_drawn, cap);
                out.push(device_row(
                    doc,
                    Kind::PowerOver,
                    k.device,
                    match (known, b.at_most) {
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
            (Some(cap), Some(u)) if u > warn => out.push(device_row(
                doc,
                Kind::PowerAboveWarn,
                k.device,
                match (known, b.at_most) {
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
                    doc,
                    Kind::PowerNoCapacity,
                    k.device,
                    Sentence::new("{source} has loads but no rated current")
                        .with("source", Fill::own(src.clone()))
                        .also(k.output.clone().unwrap_or_default()),
                ));
            }
            // Its own load is all known, but not the heat around it.
            (Some(cap), _) if b.at_most && !known && !over_boost => out.push(device_row(
                doc,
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
                doc,
                Kind::PowerLoadMissing,
                k.device,
                match (b.current_drawn > 0.0, b.at_most) {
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
                doc,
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
        for d in b.branches.iter().filter(|d| d.from.is_missing()) {
            no_data.insert(d.key.device);
        }
        for l in &b.loads {
            match l.from {
                CurrentFrom::MotorNoCurrent => {
                    motors.insert(l.device);
                }
                CurrentFrom::NoData => {
                    no_data.insert(l.device);
                }
                _ => {}
            }
        }
        if let Some((_, walk)) = tree.sources.get(k).filter(|(_, w)| w.bounded) {
            out.push(device_row(
                doc,
                Kind::PowerTraceBounded,
                k.device,
                Sentence::new("{source}'s trace stopped after {nets} nets")
                    .with("source", Fill::own(src.clone()))
                    .also(k.output.clone().unwrap_or_default())
                    .with("nets", walk.nets.len()),
            ));
        }
    }
    for (k, back) in &budget.loops {
        let (src, other) = (words(k), words(back));
        out.push(device_row(
            doc,
            Kind::PowerLoop,
            k.device,
            Sentence::new("{source} and {other} feed each other; the current {other} draws from {source} is left out")
                .with("source", Fill::own(src))
                .with("other", Fill::name(About::Device(back.device), other))
                .also(k.output.clone().unwrap_or_default())
                .also(back.output.clone().unwrap_or_default()),
        ));
    }
    for m in motors {
        let tag = crate::devices::tags::tag_words(doc, m);
        out.push(device_row(
            doc,
            Kind::PowerMotorNoCurrent,
            m,
            Sentence::new("{tag} has power but no rated current; type the plate current").with("tag", Fill::own(tag)),
        ));
    }
    if !no_data.is_empty() {
        let count = no_data.len();
        let said = if count == 1 {
            Sentence::new("1 load under a source has no current and no power")
        } else {
            Sentence::new("{n} loads under sources have no current and no power").with("n", count)
        };
        out.push(Check { kind: Kind::PowerNoLoadData, page: None, at: None, object: Object::None, said, fix: None });
    }
    for d in &tree.not_followed {
        out.push(device_row(
            doc,
            Kind::PowerLoadMissing,
            *d,
            Sentence::new("{tag} leads on to loads that no source counts: more current is drawn from what feeds it than is given")
                .with("tag", Fill::own(crate::devices::tags::tag_words(doc, *d))),
        ));
    }
    // One past a device that is not followed, or on a potential no supply gives, has its row already.
    for d in tree.unreached.iter().filter(|(_, why)| **why == Unreached::NothingLeads).map(|(d, _)| *d) {
        out.push(device_row(
            doc,
            Kind::PowerLoadUnreached,
            d,
            Sentence::new("{tag} is reached by no source: its current counts in no supply or breaker")
                .with("tag", Fill::own(crate::devices::tags::tag_words(doc, d))),
        ));
    }
    for (d, sources) in tree.sources_of_each() {
        // A slot's backplane is no second supply beside the one it is wired to.
        let supplies: Vec<&SourceKey> = sources.into_iter().filter(|k| !matches!(tree.sources.get(k), Some((SourceType::PlcBackplane, _)))).collect();
        let mut feeding: Vec<String> = supplies.iter().map(|k| source_words(k)).collect();
        feeding.dedup();
        let sources: Vec<About> = supplies.iter().map(|k| About::Device(k.device)).collect();
        if let [first @ .., last] = feeding.as_slice()
            && !first.is_empty()
        {
            let tag = crate::devices::tags::tag_words(doc, d);
            out.push(device_row(
                doc,
                Kind::PowerTwoSources,
                d,
                Sentence::new("{tag} is fed by {first} and {last}")
                    .with("tag", Fill::own(tag))
                    .with("first", Fill::names(sources, first.join(", ")))
                    .with("last", Fill::own(last.clone())),
            ));
        }
    }
    let checked = |name: &str| doc.settings().wiring.potential(name).is_none_or(|p| p.checked);
    for (name, nets) in tree.unfed.iter().filter(|(name, _)| checked(name)) {
        // Fed by a device that is there but feeds nothing: name it rather than ask for one.
        let not_source = doc
            .settings()
            .wiring
            .potential(name)
            .and_then(|p| p.fed_by)
            .filter(|d| doc.devices().contains_key(d) && !tree.sources.keys().any(|k| k.device == *d));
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
    let fed: BTreeSet<String> = budget.sources.values().flat_map(|b| b.potentials.iter().cloned()).collect();
    for p in doc.settings().wiring.potentials.iter().filter(|p| {
        p.checked
            && p.supply.is_none()
            && !matches!(p.kind, Some(PotentialKind::Neutral | PotentialKind::Return | PotentialKind::Earth))
            && fed.contains(p.name.as_str())
    }) {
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
