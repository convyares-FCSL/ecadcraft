//! What an enclosure's inside temperature rests on, and which temperature its panel wires are rated at: Heat's result as the
//! enclosure's form and a wire's rating say it.
//!
//! The rule itself is [`crate::circuits::circuit::panel_temperature`]'s: the higher of the panel temperature a person typed
//! (the location box's own, else the project's) and the one Heat works out. The figures here are read with the same sums, so
//! that what is said is what the rating used.
//!
//! This module computes; it stores nothing and changes nothing.

use std::collections::BTreeMap;

use ecad_model::objects::power::HeatTransfer;
use ecad_model::{DeviceId, Document, EnclosureId, WireId};

use super::heat::{EnclosureBudget, enclosure_budget};
use crate::circuits::budget::{self, Options};
use crate::circuits::circuit;
use crate::circuits::load_tree::LoadTree;

/// The panel temperature a person typed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Typed {
    pub celsius: f64,
    /// On a location box of the enclosure's location; else it is the project's.
    pub on_box: bool,
}

/// An enclosure's heat, as its form shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct HeatFacts {
    /// The tag of its location (`+CAB1`).
    pub tag: String,
    pub budget: EnclosureBudget,
    /// Its heat transfer as it is typed: an entry's name, or `11.9 W/K`; empty with none.
    pub transfer: String,
    /// The names of the project's heat-transfer table, in its order.
    pub entries: Vec<String>,
    pub typed: Typed,
    /// The tags of the devices in it that cool or heat.
    tags: BTreeMap<DeviceId, String>,
}

impl HeatFacts {
    /// The tag of `device`, one of those that cool or heat it.
    pub fn tag_of(&self, device: DeviceId) -> &str {
        self.tags.get(&device).map_or("", String::as_str)
    }

    /// The temperature inside worked out, to 0.1 °C as the ratings take it.
    pub fn inside(&self) -> Option<f64> {
        self.budget.inside().map(super::heat::shown)
    }

    /// Whether its panel wires are rated at the worked-out temperature: it is above the typed one.
    pub fn rated_at_worked_out(&self) -> bool {
        self.inside().is_some_and(|t| t > self.typed.celsius)
    }
}

/// The heat of enclosure `e`, with the loads of the kept `tree`.
pub fn of(doc: &Document, tree: &LoadTree, e: EnclosureId) -> Option<HeatFacts> {
    from(doc, e, enclosure_budget(doc, e, &sums(doc, tree))?)
}

/// The heat of every enclosure, with the loads of the kept `tree`.
pub fn all(doc: &Document, tree: &LoadTree) -> Vec<EnclosureBudget> {
    super::heat::budgets_with(doc, &sums(doc, tree))
}

/// The heat of the warmest enclosure wire `w` has an end in: the one its rating reads.
pub fn of_wire(doc: &Document, tree: &LoadTree, w: WireId) -> Option<HeatFacts> {
    let ends = doc.wires().get(&w)?.ends.iter().filter_map(|t| doc.connection_points().get(t)?.device());
    let b = sums(doc, tree);
    let found = ends.filter_map(|d| super::enclosure_of(doc, d)).filter_map(|e| Some((e, enclosure_budget(doc, e, &b)?)));
    let warmest = found.filter(|(_, b)| b.inside().is_some()).reduce(|x, y| if y.1.inside() > x.1.inside() { y } else { x });
    warmest.and_then(|(e, b)| from(doc, e, b))
}

/// The sums the temperature inside an enclosure is worked out from: before derating.
fn sums(doc: &Document, tree: &LoadTree) -> budget::Budget {
    budget::budget(doc, tree, Options::default(), &|_| None)
}

fn from(doc: &Document, e: EnclosureId, budget: EnclosureBudget) -> Option<HeatFacts> {
    let enc = doc.enclosures().get(&e)?;
    let transfer = match enc.heat.as_ref().and_then(|h| h.transfer.as_ref()) {
        Some(HeatTransfer::Typed(w)) => format!("{} W/K", ecad_model::geometry::units::number_text(*w, "")),
        Some(HeatTransfer::Entry(id)) => crate::styles::heattransfer::shown(doc, id).0,
        None => String::new(),
    };
    let at = enc.location.hex();
    let boxes = circuit::box_temps(doc).into_values().filter(|b| b.location == at);
    let hottest = boxes.filter_map(|b| if let circuit::Temp::Read(t) = b.temp { Some(t) } else { None }).reduce(f64::max);
    let project = || ecad_model::registry::resolve(doc, &crate::defaults::rating::PANEL_TEMPERATURE, ecad_model::registry::Scope::project()).number();
    let typed = Typed { celsius: hottest.unwrap_or_else(project), on_box: hottest.is_some() };
    let entries = crate::styles::heattransfer::names(doc);
    let tags = budget.climate.iter().map(|c| (c.device, crate::devices::tags::tag_words(doc, c.device))).collect();
    Some(HeatFacts { tag: crate::circuits::heat_command::enclosure_tag(doc, e), budget, transfer, entries, typed, tags })
}
