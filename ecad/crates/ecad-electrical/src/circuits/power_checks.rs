//! The Power and Heat rows of the Checks list: a source over its capacity, above the warn level or past
//! its peak limit; a load fed by two sources; a source with loads and no rated current; loads with no
//! current data; a motor with power and no rated current; a potential with no supply typed or no source
//! reaching it; a `fed_by` naming a device that is gone; a power supply or transformer with no supply side;
//! a trace stopped at its bound; and each enclosure with heat conditions whose heat is over or near what it
//! can lose, whose heater is short, whose limit is not above its ambient, with no heat transfer chosen, or
//! with devices that have no dissipation typed.
//!
//! A project with no source that has a capacity and no enclosure with heat conditions has no rows, but
//! for a power supply with no supply side and a `fed_by` that is gone.
//!
//! # Update map
//! The rows are worked out again, from the load tree the project keeps
//! ([`crate::circuits::power_view::PowerView`], updated in the stage before), after a commit that may
//! reach them ([`touches`]): a page, representation, device, connection point, wire, route,
//! continuation, symbol, property, setting, standard, style, the project's lists or an enclosure.
//! Every other effect (a layer, a drawn item, a cable's own fields, a version, a folder, a loose part, a
//! panel item, a drawing from 3D, a device link) does nothing. The sums over the kept tree are cheap: only the tree is kept.

use std::collections::BTreeSet;

use ecad_model::connectivity::wiring::PotentialKind;
use ecad_model::document::effect::Effect;
use ecad_model::{DeviceId, Document};

use crate::checks::{Check, Fix, Kind, Object};
use crate::circuits::budget::{Budget, CurrentFrom, Options};
use crate::circuits::load_tree::{self, LoadTree, SourceKey};
use crate::panel::heat::EnclosureBudget;

/// Whether `effect` may change the Power or Heat rows (the module's update map).
pub(crate) fn touches(doc: &Document, effect: &Effect<'_>) -> bool {
    // With no devices and no enclosures there is nothing to sum until one is added.
    if doc.devices().is_empty() && doc.enclosures().is_empty() && !matches!(effect, Effect::Device { .. } | Effect::Enclosure { .. }) {
        return false;
    }
    match effect {
        Effect::Page { .. }
        | Effect::Rep { .. }
        | Effect::Device { .. }
        | Effect::DeviceDefinition { .. }
        | Effect::ConnectionPoint { .. }
        | Effect::Wire { .. }
        | Effect::Route { .. }
        | Effect::Aid { .. }
        | Effect::Definition { .. }
        | Effect::Prop { .. }
        | Effect::Settings { .. }
        | Effect::Standard { .. }
        | Effect::Style { .. }
        | Effect::Project { .. }
        | Effect::Enclosure { .. } => true,
        Effect::Layer { .. }
        | Effect::Item { .. }
        | Effect::Cable { .. }
        | Effect::Version { .. }
        | Effect::Folder { .. }
        | Effect::LoosePart { .. }
        | Effect::PanelItem { .. }
        | Effect::Underlay { .. }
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
    let mut out = Vec::new();
    power_lacks_supply_side(doc, &mut out);
    ignored_rows(doc, &mut out);
    let has_heat = !doc.enclosures().is_empty();
    if tree.sources.is_empty() && !has_heat {
        potential_rows(doc, &mut out);
        return out;
    }
    let opts = Options { all_start: crate::defaults::power::all_start(doc), ..Options::default() };
    let (budget, heat) = crate::circuits::budget::derated(doc, tree, opts);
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
    let words = |fields: Vec<&str>| {
        let n = fields.len();
        let list = fields.join(", ");
        if n == 1 { format!("{list} is out of range and is not used") } else { format!("{list} are out of range and are not used") }
    };
    for (c, d) in doc.devices().iter().filter(|(_, d)| !d.datasheet.power.is_empty()) {
        let fields = d.datasheet.power.ignored();
        if !fields.is_empty() {
            let tag = crate::devices::tags::tag_words(doc, *c);
            out.push(device_row(doc, Kind::PowerValueIgnored, *c, format!("{tag}'s {}", words(fields))));
        }
    }
    for (e, x) in doc.enclosures() {
        let fields = x.heat.as_ref().map(|h| h.ignored()).unwrap_or_default();
        if !fields.is_empty() {
            let code = crate::circuits::heat_command::enclosure_code(doc, *e);
            let page = crate::panel::page_of(doc, *e);
            let which = format!("{code}'s {}", words(fields));
            out.push(Check { kind: Kind::PowerValueIgnored, page, at: None, object: Object::Enclosure(*e), which, fix: None });
        }
    }
}

/// A row on device `c`, at its first symbol.
fn device_row(doc: &Document, kind: Kind, c: DeviceId, which: String) -> Check {
    let (page, at) = crate::symbols::reps::goto_place(doc, c).map_or((None, None), |(p, a)| (Some(p), a));
    let fix = match kind {
        Kind::PowerOver | Kind::PowerAboveWarn | Kind::PowerPeakOver | Kind::PowerTwoSources | Kind::PowerNoCapacity | Kind::PowerLoop => {
            Some(Fix::ShowPower(c))
        }
        _ => None,
    };
    Check { kind, page, at, object: Object::Device(c), which, fix }
}

fn power_lacks_supply_side(doc: &Document, out: &mut Vec<Check>) {
    for c in doc.devices().keys().copied().filter(|c| load_tree::lacks_supply_side(doc, *c)) {
        let tag = crate::devices::tags::tag_words(doc, c);
        out.push(device_row(doc, Kind::PowerNoSupplySide, c, format!("{tag} has no supply side: set its points' roles (pointrole)")));
    }
}

fn power_rows(doc: &Document, tree: &LoadTree, budget: &Budget, out: &mut Vec<Check>) {
    if budget.sources.values().all(|b| b.capacity.is_none()) {
        return;
    }
    let warn = crate::defaults::power::warn_level(doc);
    let words = |k: &SourceKey| crate::circuits::trace::device_words(doc, k.device, k.output.as_deref());
    let mut motors = BTreeSet::new();
    let mut no_data = BTreeSet::new();
    for (k, b) in &budget.sources {
        let src = words(k);
        match (b.capacity, b.used()) {
            (Some(cap), u) if u.is_some_and(|u| u > 1.0) || (cap <= 0.0 && b.running > 0.0) => {
                let (runs, gives) = apart(b.running, cap);
                out.push(device_row(doc, Kind::PowerOver, k.device, format!("{src} runs {runs} A; it gives {gives} A")));
            }
            (Some(cap), Some(u)) if u > warn => out.push(device_row(
                doc,
                Kind::PowerAboveWarn,
                k.device,
                format!("{src} runs {} A, {} % of {} A (warn at {} %)", n(b.running), percent(u, warn), n(cap), percent(warn, warn)),
            )),
            (None, _) if !b.loads.is_empty() => {
                out.push(device_row(doc, Kind::PowerNoCapacity, k.device, format!("{src} has loads but no rated current")));
            }
            _ => {}
        }
        if let Some(limit) = b.peak_limit.filter(|l| b.peak > *l) {
            let (peaks, limit) = apart(b.peak, limit);
            out.push(device_row(doc, Kind::PowerPeakOver, k.device, format!("{src} peaks at {peaks} A; its limit is {limit} A")));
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
            out.push(device_row(doc, Kind::PowerTraceBounded, k.device, format!("{src}'s trace stopped after {} nets", walk.nets.len())));
        }
    }
    for (k, back) in &budget.loops {
        let (src, other) = (words(k), words(back));
        out.push(device_row(doc, Kind::PowerLoop, k.device, format!("{src} and {other} feed each other; {other}'s draw on {src} is left out")));
    }
    for m in motors {
        let tag = crate::devices::tags::tag_words(doc, m);
        out.push(device_row(doc, Kind::PowerMotorNoCurrent, m, format!("{tag} has power but no rated current; type the plate current")));
    }
    if !no_data.is_empty() {
        let count = no_data.len();
        let s = if count == 1 { "load under a source has" } else { "loads under sources have" };
        out.push(Check {
            kind: Kind::PowerNoLoadData,
            page: None,
            at: None,
            object: Object::None,
            which: format!("{count} {s} no current, power or supply current"),
            fix: None,
        });
    }
    let loads: BTreeSet<DeviceId> = tree.sources.values().flat_map(|(_, w)| w.loads.keys().copied()).collect();
    for d in loads {
        let mut feeding: Vec<String> = tree.sources_of(d).into_iter().map(&words).collect();
        feeding.dedup();
        if let [first @ .., last] = feeding.as_slice()
            && !first.is_empty()
        {
            let tag = crate::devices::tags::tag_words(doc, d);
            out.push(device_row(doc, Kind::PowerTwoSources, d, format!("{tag} is fed by {} and {last}", first.join(", "))));
        }
    }
    for (name, nets) in &tree.unfed {
        let s = if *nets == 1 { "net reaches" } else { "nets reach" };
        // Fed by a device that is there but feeds nothing: name it rather than ask for one.
        let not_source = doc
            .settings()
            .wiring
            .potential(name)
            .and_then(|p| p.fed_by)
            .filter(|d| doc.devices().contains_key(d) && !tree.sources.keys().any(|k| k.device == *d));
        let which = match not_source {
            Some(d) => format!("{name}: {nets} {s} no supply; Fed by {}, which is not a source", crate::devices::tags::tag_words(doc, d)),
            None => format!("{name}: {nets} {s} no supply; set Fed by"),
        };
        out.push(Check { kind: Kind::PowerPotentialUnfed, page: None, at: None, object: Object::None, which, fix: Some(Fix::OpenPotentials) });
    }
    let fed: BTreeSet<String> = budget.sources.values().flat_map(|b| b.potentials.iter().cloned()).collect();
    for p in doc
        .settings()
        .wiring
        .potentials
        .iter()
        .filter(|p| p.supply.is_none() && !matches!(p.kind, Some(PotentialKind::Return | PotentialKind::Earth)) && fed.contains(p.name.as_str()))
    {
        out.push(Check {
            kind: Kind::PowerNoSupply,
            page: None,
            at: None,
            object: Object::None,
            which: format!("{} has no supply typed; power on its nets gives no current", p.name),
            fix: Some(Fix::OpenPotentials),
        });
    }
}

/// A potential's `fed_by` naming a device that is gone.
fn potential_rows(doc: &Document, out: &mut Vec<Check>) {
    for p in &doc.settings().wiring.potentials {
        if p.fed_by.is_some_and(|c| !doc.devices().contains_key(&c)) {
            out.push(Check {
                kind: Kind::PowerFedByMissing,
                page: None,
                at: None,
                object: Object::None,
                which: format!("{} is fed by a device that is no longer in the project", p.name),
                fix: Some(Fix::OpenPotentials),
            });
        }
    }
}

fn heat_rows(doc: &Document, b: &EnclosureBudget, out: &mut Vec<Check>) {
    let code = crate::circuits::heat_command::enclosure_code(doc, b.enclosure);
    let page = crate::panel::page_of(doc, b.enclosure);
    let e = b.enclosure;
    let no_entries = ecad_model::registry::styles::ids(doc, &crate::styles::heattransfer::CATALOGUE).is_empty();
    let mut row = |kind: Kind, which: String| {
        let fix = match kind {
            Kind::HeatNoTransfer if no_entries => Fix::OpenPowerStandards,
            Kind::HeatNoTransfer => Fix::ChooseHeatTransfer(e),
            _ => Fix::ShowHeat(e),
        };
        out.push(Check { kind, page, at: None, object: Object::Enclosure(e), which, fix: Some(fix) })
    };
    let warn = crate::defaults::power::warn_level(doc);
    if b.limit <= b.ambient {
        row(Kind::HeatLimitBelowAmbient, format!("{code}'s limit {} °C is not above its {} °C ambient", n(b.limit), n(b.ambient)));
    } else if b.ua.is_none() {
        row(Kind::HeatNoTransfer, format!("{code} has no heat transfer chosen"));
    } else if let (Some(u), Some(lose)) = (b.used(), b.can_lose()) {
        if u > 1.0 {
            let (makes, lose) = apart(b.heat_in, lose);
            row(Kind::HeatOver, format!("{code} makes {makes} W; it can lose {lose} W at {} °C", n(b.limit)));
        } else if u > warn {
            row(Kind::HeatAboveWarn, format!("{code} at {} % of what it can lose", percent(u, warn)));
        }
    }
    if let Some(need) = b.heater_needed().filter(|need| b.heating() < *need) {
        let heaters: Vec<String> = b.heaters.iter().map(|(c, _)| crate::devices::tags::tag_words(doc, *c)).collect();
        let gives =
            if heaters.is_empty() { "no heater is located there".to_string() } else { format!("{} gives {} W", heaters.join(", "), n(b.heating())) };
        row(Kind::HeatHeaterShort, format!("{code} needs {} W of heating; {gives}", n(need)));
    }
    let none = b.no_loss();
    if none > 0 {
        let s = if none == 1 { "device has" } else { "devices have" };
        row(Kind::HeatNoLoss, format!("{code}: {none} {s} no dissipation typed"));
    }
}
