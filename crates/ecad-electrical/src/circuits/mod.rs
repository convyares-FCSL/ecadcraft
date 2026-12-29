//! Wire and cable rating checks: is each panel wire and field cable big
//! enough for the device that protects it, **Ib ≤ In ≤ Iz**, and is its volt drop within its
//! limit. Calculations are checks, not tools: every result is a row in the Checks list.
//!
//! # Semantics
//! - A **rated subject** ([`RatedSubject`]) is a panel wire (a conductor that is not a cable core)
//!   or a field cable that has rating data: a wire whose wire type has a rated
//!   current, or with `rating.*`, `load` or `protected_by` of its own; a cable with a cable type,
//!   `rating.*`, `load` or `protected_by`, or a readable size when the project has chosen a rating
//!   table. Anything else makes no rows, so a project that does not rate wires is not nagged.
//! - Iz comes from one of three bases ([`Basis`]): the datasheet (wire type or cable type), the
//!   project's **rating table** (user-supplied, [`crate::devices::ratings::dataset`]; ECAD ships no values) or a typed value.
//!   Factors are rounded to 2 dp before multiplying; comparisons use the unrounded product.
//! - In comes from the protective device ([`trace`]), Ib from a [`load::LoadSource`]: a typed load, else the
//!   current through the subject's net from the load tree ([`load::NetLoads`]).
//! - A conductor on the way back to a supply is held against the circuits whose return it is ([`returns`]) in place of In.
//! - A volt drop assumes nothing, for a wire and a cable alike: the supply is what the potentials and the loads give
//!   ([`supply`]) or what is typed on the cable, and with a value missing there is no figure but the reason
//!   ([`circuit::NoDrop`]). [`circuit::RestsOn`] says what current a figure rests on.
//!
//! # Update map
//! [`kept::Kept`] holds every subject's result and three indexes: `protects` (device → subjects),
//! `path` (net → subjects, from the trace) and `users` (wire type / cable type → subjects).
//! [`kept::Kept::update`] re-evaluates only what an op reaches ([`kept::Touch`]):
//!
//! | Op | Re-checked |
//! | --- | --- |
//! | a conductor's or cable's own property | that subject (re-traced) |
//! | a device's `rating` / `rating.<n>` | `protects[device]` (result only) |
//! | a device's `tag` | subjects it protects or that name it (result only) |
//! | a location box's panel temperature or location (`ModifyAid`), a device's `location` | every wire's result |
//! | connectivity (conductors, ends, points, components, definitions, links, cable members) | subjects whose path holds a touched net, and those on a touched net (re-traced) |
//! | the loads or the rating of what feeds them, from Power's tree | the wires whose circuits, current or return changed (result only) |
//! | `SetStyle` of a wire type or cable type | its users (result only) |
//! | `SetStyle` of a rating table, `SetStandard`, a project or standard `rating.*` / `wire.*` key, the potentials | every result (no trace) |
//! | what Heat gives an enclosure | the wires in it now rated at another temperature (result only) |
//! | anything else | nothing |
//!
//! The calculations are split by side: [`circuit`] works out a subject's Iz,
//! factors and volt drop (`Circuit`), [`protection`] the device that protects it
//! (`Protects`); this module keeps the shared words, the update map and the Checks rows. The
//! project keeps [`kept::Kept`] in a view of its own ([`view::RatingView`]), which the Checks list reads.
//!
//! Power's load tree ([`load_tree`]) and its sums ([`budget`]) live here too: each source, what it
//! feeds, and its current drawn, inrush and capacity. The project keeps the tree in a view of its own
//! ([`power_view::PowerView`], with its update map), which the Checks list's Power and Heat rows read.
//!
//! This module reads the document; it changes nothing.

mod at_once;
mod attached;
pub mod budget;
pub mod circuit;
pub mod commands;
pub mod from_supply;
mod gathered;
mod graph;
pub mod heat_command;
pub mod incoming;
pub mod kept;
mod links;
pub mod load;
pub mod load_drop;
pub mod load_tree;
pub(crate) mod motor_figures;
pub(crate) mod paths;
pub mod power_checks;
pub mod power_command;
pub mod power_view;
pub mod powergroup_command;
pub(crate) mod protection;
mod returns;
pub mod rows;
pub mod supply;
pub mod trace;
pub mod upstream;
pub(crate) mod view;
mod ways;
pub(crate) mod wire_loads;
mod worst_line;

use circuit::{
    BoxTemp, Context, Rating, Temp, box_temp, box_temps, cable_is_rated, evaluate, fmt_amps, fmt_percent, is_panel_wire, location_tag,
    net_rates_wires, subjects, wire_is_rated,
};
use protection::{Device, device_of};
use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::styles::wire::{ConductorClass, Material};

use ecad_model::objects::wire::{CableInputs, WireInputs};
use ecad_model::{CableId, DeviceId, Document, NetKey, ObjectRef, Op, StyleRef, WireId, Word};

use crate::checks::{Fill, Sentence};
use crate::defaults;
use crate::devices::ratings::dataset::{Dataset, Insulation};
use crate::styles::{cable, ratingtable, wire};
use ecad_model::registry::Scope;
use load::{Load, LoadFrom, LoadSource, Loads, NetLoads, PowerLoads};
use trace::{Found, How};

/// The rating style fields: wire types take the five
/// rating fields, cable types all of them.
pub(crate) mod fields {
    // Each catalogue that lists one of these holds its own copy in its static `FIELDS`, whose
    // slot is filled once there; the constants themselves are never read directly.
    #![allow(clippy::declare_interior_mutable_const, reason = "copied into each catalogue's static field list")]

    use ecad_model::registry::Kind;
    use ecad_model::registry::data::Slot;
    use ecad_model::registry::styles::Field;

    fn is_current(s: &str) -> bool {
        crate::devices::ratings::parse::current(s).is_some()
    }

    pub(crate) const RATED_CURRENT: Field = Field {
        key: "rated_current",
        label: "Rated current (A)",
        kind: Kind::Parsed { max_chars: 32, parse: is_current },
        slot: Slot::new(&crate::defaults::data::DATA),
        over: None,
    };
    pub(crate) const RATED_AT: Field = Field {
        key: "rated_at",
        label: "Rated at (\u{b0}C)",
        kind: Kind::Number { min: -40.0, max: 90.0 },
        slot: Slot::new(&crate::defaults::data::DATA),
        over: None,
    };
    pub(crate) const MAX_TEMPERATURE: Field = Field {
        key: "max_temperature",
        label: "Max conductor temperature (\u{b0}C)",
        kind: Kind::Number { min: 50.0, max: 250.0 },
        slot: Slot::new(&crate::defaults::data::DATA),
        over: None,
    };
    pub(crate) const MATERIAL: Field = Field {
        key: "material",
        label: "Material",
        kind: Kind::Choice(<super::Material as ecad_model::Word>::WORDS),
        slot: Slot::new(&crate::defaults::data::DATA),
        over: None,
    };
    pub(crate) const CONDUCTOR_CLASS: Field = Field {
        key: "conductor_class",
        label: "Conductor class",
        kind: Kind::Choice(<super::ConductorClass as ecad_model::Word>::WORDS),
        slot: Slot::new(&crate::defaults::data::DATA),
        over: None,
    };
}

/// A refusal of a wire type or cable type record whose reference temperature is not below its
/// maximum; `None` for every other record.
pub(crate) fn check_style(catalogue: ecad_model::StyleCatalogue, r: &ecad_model::objects::styles::StyleRecord) -> Option<String> {
    if catalogue != wire::CATALOGUE.catalogue && catalogue != ecad_model::StyleCatalogue::Cable {
        return None;
    }
    let rating = match &r.body {
        ecad_model::objects::styles::StyleBody::Wire(w) => &w.rating,
        ecad_model::objects::styles::StyleBody::Cable(c) => &c.rating,
        _ => return None,
    };
    let (at, max) = (rating.rated_at.map_or(30.0, |c| c.0), rating.max_temperature.map_or(70.0, |c| c.0));
    (at >= max).then(|| {
        format!(
            "Rated at {} \u{b0}C is not below the conductor's {} \u{b0}C.",
            crate::devices::ratings::dataset::fmt_num(at),
            crate::devices::ratings::dataset::fmt_num(max)
        )
    })
}

/// A panel wire or a field cable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RatedSubject {
    Wire(WireId),
    Cable(CableId),
}

impl RatedSubject {
    pub fn object(self) -> ObjectRef {
        match self {
            RatedSubject::Wire(c) => ObjectRef::Wire(c),
            RatedSubject::Cable(k) => ObjectRef::Cable(k),
        }
    }

    /// The wire or cable itself, as a [`Circuit`].
    pub fn circuit(self, doc: &Document) -> Option<&dyn Circuit> {
        match self {
            RatedSubject::Wire(c) => doc.wires().get(&c).map(|x| x as &dyn Circuit),
            RatedSubject::Cable(k) => doc.cables().get(&k).map(|x| x as &dyn Circuit),
        }
    }

    /// Its words in a row: the wire number (or `wire`), the cable tag.
    pub fn words(self, doc: &Document) -> String {
        self.fill(doc).as_text().unwrap_or_default().to_string()
    }

    /// What a screen sentence puts for it: the wire number or cable tag as written, else the word `wire`, which the
    /// catalog translates.
    pub fn fill(self, doc: &Document) -> crate::checks::Fill {
        use crate::checks::Fill;
        match self {
            RatedSubject::Wire(c) => doc
                .wires()
                .get(&c)
                .and_then(|x| x.number_text())
                .map(str::to_string)
                .or_else(|| {
                    let conn = doc.connectivity();
                    conn.net_of_conductor(c).and_then(|n| conn.net(n)).and_then(|n| ecad_model::connectivity::wiring::net_number(doc, n))
                })
                .map_or(Fill::own(Fill::Word("wire")), Fill::own),
            RatedSubject::Cable(k) => Fill::own(crate::cables::cable_title(doc, k)),
        }
    }
}

/// The rating inputs of a wire or of a cable.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Inputs {
    Wire(WireInputs),
    Cable(CableInputs),
}

impl Inputs {
    /// The basis and the Iz typed by hand, which both have.
    fn basis(&self) -> (Option<ecad_model::objects::wire::Basis>, Option<f64>) {
        match self {
            Inputs::Wire(w) => (w.basis, w.manual.map(|a| a.0)),
            Inputs::Cable(c) => (c.basis, c.manual.map(|a| a.0)),
        }
    }
}

/// What the rating check reads from a panel wire or a field cable: its typed
/// rating inputs and load, and the few words still kept as properties.
///
/// # Semantics
/// [`evaluate`], the volt drop and the protection side read a subject only through this trait, so
/// a wire and a cable are rated by the same code.
pub trait Circuit {
    /// Its own rating inputs; each overrides the project's.
    fn inputs(&self) -> Inputs;
    /// Its typed design current Ib, in A.
    fn load(&self) -> Option<f64>;
    /// Its length in metres.
    fn length(&self) -> Option<f64>;
    /// The device it names as its protection, over the trace's.
    fn protected_by(&self) -> Option<ecad_model::objects::wire::ProtectedBy>;
}

impl Circuit for ecad_model::objects::wire::Wire {
    fn inputs(&self) -> Inputs {
        Inputs::Wire(self.rating)
    }
    fn load(&self) -> Option<f64> {
        self.current_drawn.map(|a| a.0)
    }
    fn length(&self) -> Option<f64> {
        self.length.map(|l| l.0 as f64 / 1000.0)
    }
    fn protected_by(&self) -> Option<ecad_model::objects::wire::ProtectedBy> {
        self.protected_by
    }
}

impl Circuit for ecad_model::Cable {
    fn inputs(&self) -> Inputs {
        Inputs::Cable(self.rating)
    }
    fn load(&self) -> Option<f64> {
        self.current_drawn.map(|a| a.0)
    }
    fn length(&self) -> Option<f64> {
        self.length.map(|l| l.0 as f64 / 1000.0)
    }
    fn protected_by(&self) -> Option<ecad_model::objects::wire::ProtectedBy> {
        self.protected_by
    }
}

use ecad_model::objects::wire::Basis;

/// Property keys.
pub(crate) const BASIS: &str = "rating.basis";
pub(crate) const MANUAL: &str = "rating.manual";
pub(crate) const BUNDLING: &str = "rating.bundling";
pub(crate) const CURRENT_DRAWN: &str = "current_drawn";
pub(crate) const PROTECTED_BY: &str = "protected_by";
pub(crate) const METHOD: &str = "rating.method";
pub const AMBIENT: &str = "rating.ambient";
pub const GROUPED: &str = "rating.grouped";
pub(crate) const VOLTAGE: &str = "rating.voltage";
pub(crate) const SYSTEM: &str = "rating.system";
pub const VD_LIMIT: &str = "rating.vd_limit";

/// A problem a result raises (one Checks row each; the count kinds are summed project-wide).
#[derive(Debug, Clone, PartialEq)]
pub enum Issue {
    /// Iz is below the current it is sized for.
    Under {
        larger: Option<ecad_model::objects::wire::WireSize>,
    },
    /// The panel or ambient is at or above θmax.
    TooHot {
        place: Fill,
        temp: f64,
        max: f64,
    },
    LoadOver,
    /// The load is not all known, and what is known is within the device's rating: not checked (one row per device).
    LoadUnchecked,
    VoltDropOver,
    BundlingUnset,
    /// `protected_by` names a device that is not there (read so from a file): its ID.
    DeviceMissing(String),
    /// No device found (`true`: the trace stopped at its bound).
    NoDevice(bool),
    TwoDevices((DeviceId, String), (DeviceId, String)),
    /// Several devices feed it at once: it is sized for all of them ([`protection::Device::together`]).
    AtOnce,
    /// A device whose rating does not read.
    DeviceUnread(DeviceId, String),
    NamedDevice(DeviceId, String),
    /// A subject with no rated current (counted project-wide; its row is the count's).
    NoData,
    /// A wire with no rated current though its type gives amps: what the type leaves unsaid, the type and the wire's size
    /// (counted project-wide, a row for each).
    Unsaid(circuit::Unsaid, StyleRef, String),
    /// The basis is a rating table and none is chosen.
    NoTableChosen,
    /// The rating table says why it cannot give a value; the sentence starts with `{who}`.
    NoTable(Sentence),
    /// The rating table has a value for two and for three loaded conductors, and how many are loaded is not known.
    LoadedUnknown(circuit::NoDrop),
    /// The rating table itself has a bad row, or is too big (its own row in the list).
    TableBad(Sentence),
    /// The rating table has an odd pair (its own row in the list).
    TableOdd(Sentence),
    /// The rating table has no resistance for a volt drop, or the size is above what one covers; the sentence starts
    /// with `{who}`.
    NoResistance(Sentence),
    Assumed,
    /// A cable with no load and no device.
    NoCurrent,
    /// A cable made for less than the voltage it is on.
    VoltageLow {
        rated: ecad_model::objects::styles::cable::CableVoltage,
        over: supply::Fed,
    },
    /// The cores' line potentials are on different supplies: `L1 (400/230 V 3~) and 24V (24 V DC)`.
    SupplyMixed(Vec<(String, ecad_model::connectivity::supply::Supply)>),
    /// One line of a three-phase supply with a neutral core, and the supply has no line-to-neutral
    /// voltage typed: `L1 of 400 V 3~`.
    SupplyNoVoltage(String, Option<String>),
}
