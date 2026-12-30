//! The circuit side of the rating checks: a subject's Iz, its
//! factors and volt drop, worked out from the wire or cable, its table and its load. The
//! protective device it is checked against is [`crate::circuits::protection`]'s.

use super::paths::Paths;
use super::supply::{Cores, SupplyFrom};
use crate::circuits::*;
use ecad_model::objects::wire::WireSize;
/// Round half up to `dp` decimals.
pub fn half_up(x: f64, dp: i32) -> f64 {
    let m = 10f64.powi(dp);
    ((x * m) + 0.5 + 1e-9).floor() / m
}

/// A factor rounded to 2 dp.
pub(crate) fn round2(x: f64) -> f64 {
    half_up(x, 2)
}

/// The temperature factor of the IEC derivation, `round2(√((θmax − θ)/(θmax − θref)))`, or `None`
/// when θ ≥ θmax (too hot) or the reference is not below θmax. `cap` limits it to 1.00.
pub fn k_temp(theta_max: f64, theta_ref: f64, theta: f64, cap: bool) -> Option<f64> {
    if theta >= theta_max || theta_ref >= theta_max {
        return None;
    }
    let k = round2(((theta_max - theta) / (theta_max - theta_ref)).sqrt());
    k.is_finite().then_some(if cap { k.min(1.0) } else { k })
}

/// Volt drop of a copper conductor: `(volts, percent)`.
pub fn volt_drop(r20: f64, theta_max: f64, three_phase: bool, amps: f64, metres: f64, volts: f64) -> Option<(f64, f64)> {
    drop_through(r20, theta_max, if three_phase { 3f64.sqrt() } else { 2.0 } * amps, metres, volts)
}

/// The resistance of copper at `theta`, by its `r20` at 20 °C.
fn warm(r20: f64, theta: f64) -> f64 {
    r20 * (1.0 + 0.00393 * (theta - 20.0))
}

/// [`volt_drop`] of `through` amperes, the currents out and back together ([`super::worst_line::Way`]).
fn drop_through(r20: f64, theta_max: f64, through: f64, metres: f64, volts: f64) -> Option<(f64, f64)> {
    let r = warm(r20, theta_max);
    let du = r * through * metres / 1000.0;
    let pc = 100.0 * du / volts;
    (du.is_finite() && pc.is_finite()).then_some((du, pc))
}

/// A current as shown: 0.1 A, half up, trailing `.0` dropped (`18.8`, `27`); with the extra digit
/// when within 0.05 A of `against`.
pub fn fmt_amps(x: f64, against: Option<f64>) -> String {
    let near = against.is_some_and(|a| (x - a).abs() < 0.05 && (x - a).abs() > 1e-9);
    if near {
        // A pass never reads the same as a fail (`21.60 A` against `21.6 A`).
        return format!("{:.2}", half_up(x, 2));
    }
    crate::devices::ratings::dataset::fmt_num(half_up(x, 1))
}

/// A volt drop as shown: 0.1 %, half up; 0.01 % below 0.1 %.
pub fn fmt_percent(x: f64) -> String {
    if x < 0.1 { format!("{:.2}", half_up(x, 2)) } else { format!("{:.1}", half_up(x, 1)) }
}

/// A factor as shown: `0.87`.
pub fn fmt_factor(x: f64) -> String {
    format!("{x:.2}")
}

/// One factor of a result, with its input and where it came from.
#[derive(Debug, Clone, PartialEq)]
pub struct Factor {
    /// `panel`, `bundling`, `ambient`, `grouping`.
    pub name: &'static str,
    pub factor: f64,
    /// `40 °C`, `3 on tray`, `0.80`.
    pub input: String,
    pub from: FactorSource,
}

impl Factor {
    /// Whether the input is a plain factor (`0.80`), not a count (`3 bunched`).
    pub fn is_plain_number(&self) -> bool {
        self.input.trim().parse::<f64>().is_ok()
    }
}

/// Where a factor's input came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FactorSource {
    /// Set on the wire or cable itself.
    SetHere,
    /// The standard's value.
    Standard,
    /// The project's own value.
    Project,
    /// The project default, whichever level gave it.
    ProjectDefault,
    /// A location box (its tag).
    Location(String),
    /// The temperature Heat gives the enclosure of a location (its tag).
    Heat(String),
    /// A rating table.
    Table,
    /// Computed from the input, which came from the source inside when it is not set here.
    Computed(Option<Box<FactorSource>>),
    /// Not set: the factor is assumed to be 1.
    NotSet,
}

impl FactorSource {
    /// The words the rating's tooltips and notes show: `location +CAB1`, `project default`,
    /// `set here`, `computed`, `table`.
    pub fn words(&self) -> String {
        match self {
            FactorSource::SetHere => "set here".into(),
            FactorSource::Standard => "standard".into(),
            FactorSource::Project => "project".into(),
            FactorSource::ProjectDefault => "project default".into(),
            FactorSource::Location(l) => format!("location {l}"),
            FactorSource::Heat(l) => format!("Heat, {l}"),
            FactorSource::Table => "table".into(),
            FactorSource::Computed(None) => "computed".into(),
            FactorSource::Computed(Some(b)) => format!("{}, computed", b.words()),
            FactorSource::NotSet => "not set: \u{d7} 1.00 assumed".into(),
        }
    }

    /// Whether the factor was computed rather than read from a table.
    pub fn is_computed(&self) -> bool {
        matches!(self, FactorSource::Computed(_))
    }
}

ecad_model::word_enum! {
    /// Why a wire or cable has no volt drop: what is not known, or whose figure it is counted in.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    pub enum NoDrop {
        /// No length.
        Length,
        /// No current: none typed, and Power gives none or not every load's (nor, for a cable, a protective device's).
        Current,
        /// No cross-section.
        Size,
        /// No rating table chosen, so no resistance for a cable.
        Table,
        /// The rating table has no resistance for the size and class; for a wire, its type gives its size none.
        Resistance,
        /// The wire type does not say the highest temperature of its conductor.
        Temperature,
        /// Above 16 mm², where the reactance counts too.
        Reactance,
        /// No potential on the wire, or on any core.
        Potential,
        /// The potential has no supply typed.
        Supply,
        /// The three-phase supply has no line-to-neutral voltage typed.
        #[strum(serialize = "neutral_voltage")]
        NeutralVoltage,
        /// A load is between two lines of a single-phase supply, whose voltage between lines is not typed.
        LineVoltage,
        /// Its loads do not say whether they are single- or three-phase, or are of both; or a cable's voltage is typed
        /// without its system.
        Phases,
        /// A cable's system is typed without its voltage.
        Voltage,
        /// A cable's cores are on different supplies.
        Mixed,
        /// A return: counted in its line's figure.
        Return,
        /// An earth: it carries no load current.
        Earth,
    }
}

impl NoDrop {
    /// Whether something is missing (a return or an earth has no figure of its own, and nothing is missing).
    pub fn is_missing(self) -> bool {
        !matches!(self, NoDrop::Return | NoDrop::Earth)
    }
}

/// The current a volt drop, or a check of a load against a rating, rests on.
#[derive(Debug, Clone, PartialEq)]
pub enum RestsOn {
    /// The load, typed or from Power, all of it.
    Load(LoadFrom),
    /// Only the loads whose current is known: the current, and the drop, is at least this. It proves only what is over
    /// already ([`RestsOn::finds`]).
    KnownLoads,
    /// A cable's load is not all known: the rating of the device that protects it (its tag), more than the load draws.
    Device(String),
}

impl RestsOn {
    /// What a current of some loads rests on: `whole` when the current of every one of them is known.
    pub fn of_loads(from: LoadFrom, whole: bool) -> RestsOn {
        if whole { RestsOn::Load(from) } else { RestsOn::KnownLoads }
    }

    /// What a check against a limit finds, `over` being its answer at this current: none when the check cannot be made,
    /// as the loads whose current is not known may take it over.
    pub fn finds(&self, over: bool) -> Option<bool> {
        (over || *self != RestsOn::KnownLoads).then_some(over)
    }

    /// A value worked out from this current as shown: `2 A`, `at least 2 A`.
    pub fn shown(&self, value: String) -> String {
        if *self == RestsOn::KnownLoads { format!("at least {value}") } else { value }
    }

    /// `typed`, `from Power`, `known loads only`, `-Q01 rating`.
    pub fn words(&self) -> String {
        match self {
            RestsOn::Load(LoadFrom::Typed) => "typed".to_string(),
            RestsOn::Load(LoadFrom::Power) => "from Power".to_string(),
            RestsOn::KnownLoads => "known loads only".to_string(),
            RestsOn::Device(tag) => format!("{tag} rating"),
        }
    }
}

/// The largest cross-section (mm²) a volt drop is worked out for: above it the reactance counts too.
const WORKED_OUT_TO: f64 = 16.0;

/// What a larger core would do for a volt drop over its limit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Larger {
    /// The next size of the class that would be within the limit (mm²), and what it would drop (%).
    Within { size: f64, percent: f64 },
    /// No size a volt drop is worked out for would be; the rating table has larger ones, whose drop is not known.
    NotWorkedOut,
}

/// A wire's or cable's volt drop.
#[derive(Debug, Clone, PartialEq)]
pub struct VoltDrop {
    /// The length it is worked out for (m), one way.
    pub metres: f64,
    pub volts: f64,
    pub percent: f64,
    pub amps: f64,
    /// What this current is.
    pub rests_on: RestsOn,
    pub limit: f64,
    pub limit_from: &'static str,
    /// What a larger core would do, when it is over the limit; none for the known loads only, or when the rating table has
    /// no larger size.
    pub larger: Option<Larger>,
    /// The line it is the drop of, the worst of a three-phase cable's (`L2`; `L1–L2` for a load between two); none for
    /// any other, and when it is not known which.
    pub line: Option<String>,
    /// The current counted in a three-phase cable's neutral (A), when there is some.
    pub neutral: Option<f64>,
    /// It counts the way back over the same length (any but three-phase).
    pub there_and_back: bool,
    /// The supply it is worked out on: `400 V 3~`, `24 V DC`; `400/230 V 3~` where one line's drop is against the second.
    pub supply: String,
    /// Where the supply's voltage came from.
    pub supply_from: SupplyFrom,
}

impl VoltDrop {
    /// As shown: `2.1 %`, `at least 8.0 %`.
    pub fn shown(&self) -> String {
        self.rests_on.shown(format!("{} %", fmt_percent(self.percent)))
    }
}

/// What a subject's rating is.
#[derive(Debug, Clone, PartialEq)]
pub struct Rating {
    pub subject: RatedSubject,
    pub basis: Basis,
    /// The basis is the subject's own (else the project default).
    pub basis_own: bool,
    /// Datasheet: the rated current and its reference temperature.
    pub rated: Option<(f64, f64)>,
    /// Table: the capacity, the size, the method.
    pub table_value: Option<(f64, f64, &'static str)>,
    /// The rating table used: name and source.
    pub table: Option<(String, String)>,
    pub factors: Vec<Factor>,
    /// Iz, unrounded.
    pub iz: Option<f64>,
    /// What is upstream of it.
    pub device: Option<Device>,
    /// Every device that feeds a part of it at once with others, counted or not: a new rating of one is read again.
    pub fed_by: std::collections::BTreeSet<DeviceId>,
    /// The current it is sized for by that: all of its rating, but where [`super::upstream`] says less.
    pub limit: Option<super::upstream::Limit>,
    pub load: Option<Load>,
    /// The net all of whose current the load counts, as which way the wire is fed is not known ([`Load::all_of`]): `L1-03`, or
    /// nothing for a net with no name.
    pub all_of: Option<String>,
    /// The most it can carry with the contacts beside it closed too ([`NetLoads::beside`](super::load::NetLoads::beside)); none
    /// when a load is typed.
    pub beside: Option<super::load::Beside>,
    /// Its length (m).
    pub metres: Option<f64>,
    /// A cable's voltage (V) and system typed on it; either alone counts only with potentials that agree.
    pub typed_supply: (Option<f64>, Option<ecad_model::objects::wire::SupplySystem>),
    /// The volt drop of this wire or cable alone, or everything that is missing for it.
    pub voltdrop: Result<VoltDrop, Vec<NoDrop>>,
    /// Whether Checks speaks of its volt drop: not when a line it is on is left out of the checks.
    pub drop_checked: bool,
    /// Its type is values typed for it alone (**Custom**): Checks says nothing of the ones left blank.
    pub custom: bool,
    /// The cross-section used.
    pub size: Option<f64>,
    /// The resistance of one conductor over its length, at its maximum temperature (Ω).
    pub ohms: Option<f64>,
    /// A wire's ends' locations as entry keys (the `at` index); the first is the one whose
    /// temperature was used, when one was.
    pub locations: Vec<String>,
    /// The temperature around it (°C).
    pub around: f64,
    pub issues: Vec<Issue>,
}

impl Rating {
    /// The folded summary: `18.8 A ≥ 4 A`, `3.5 A < 4 A`, `no data`; a cable adds its
    /// volt drop.
    pub fn summary(&self) -> String {
        let mut s = match (self.iz, self.sized_for()) {
            (Some(iz), Some(i)) => {
                format!("{} A {} {} A", fmt_amps(iz, Some(i)), if iz >= i { "\u{2265}" } else { "<" }, crate::devices::ratings::dataset::fmt_num(i))
            }
            (Some(iz), None) => format!("{} A", fmt_amps(iz, None)),
            (None, _) => "no data".into(),
        };
        if let Ok(v) = &self.voltdrop {
            s.push_str(&format!(" \u{b7} {}", v.shown()));
            if let RestsOn::Device(_) = v.rests_on {
                s.push_str(&format!(" at {}", v.rests_on.words()));
            }
        }
        s
    }

    /// The current it is sized for (A).
    pub fn sized_for(&self) -> Option<f64> {
        self.limit.as_ref().map(|l| l.amps)
    }

    /// What is missing for a volt drop and has no Checks row of this subject's own.
    pub fn uncounted_drop(&self) -> impl Iterator<Item = NoDrop> + '_ {
        let has = |f: fn(&Issue) -> bool| self.issues.iter().any(f);
        self.voltdrop.as_ref().err().filter(|_| self.drop_checked).into_iter().flatten().copied().filter(move |why| match why {
            NoDrop::Return | NoDrop::Earth => false,
            NoDrop::Current => !has(|i| matches!(i, Issue::NoCurrent)),
            NoDrop::Table => !has(|i| matches!(i, Issue::NoTableChosen)),
            NoDrop::Resistance | NoDrop::Reactance => !has(|i| matches!(i, Issue::NoResistance(_))),
            NoDrop::NeutralVoltage => !has(|i| matches!(i, Issue::SupplyNoVoltage(..))),
            NoDrop::Mixed => !has(|i| matches!(i, Issue::SupplyMixed(_))),
            NoDrop::Size | NoDrop::Temperature => !self.custom,
            NoDrop::Length | NoDrop::Potential | NoDrop::Supply | NoDrop::LineVoltage | NoDrop::Phases | NoDrop::Voltage => true,
        })
    }

    /// Whether a volt drop is its own to have: not a return's or an earth's.
    pub fn has_drop(&self) -> bool {
        !matches!(&self.voltdrop, Err(why) if why.iter().any(|w| !w.is_missing()))
    }

    /// Whether Iz is below the current it is sized for.
    pub fn fails(&self) -> bool {
        self.issues.iter().any(|i| matches!(i, Issue::Under { .. } | Issue::TooHot { .. }))
    }

    /// The Status words of the wires table: `underrated`, `load > -Q01`, else `None`.
    pub fn status(&self) -> Option<String> {
        if self.fails() {
            return Some("underrated".into());
        }
        if self.issues.contains(&Issue::LoadOver) {
            return Some(format!("load > {}", self.device.as_ref().map(|d| d.tag.as_str()).unwrap_or("device")));
        }
        if self.issues.contains(&Issue::VoltDropOver) {
            return Some("volt drop".into());
        }
        None
    }
}

/// What every evaluation shares, read once per build or update.
pub struct Context {
    pub draws: wire::WireDraws,
    /// Location entry key → its panel temperature (location boxes with a panel temperature;
    /// A stored location is an entry key, shown as its tag).
    temps: BTreeMap<String, f64>,
    boxes: crate::locations::BoxCache,
    /// The chosen rating table, parsed once and shared (the rows are user data
    /// of up to 256 KiB, parsed lazily and kept off per-frame paths).
    pub table: Option<std::sync::Arc<ratingtable::Table>>,
    /// A subject's typed load, else the current through its net from the load tree.
    loads: Loads,
    /// Which devices protect the wires of each net asked for.
    pub(crate) traces: trace::Traces,
    /// What the power supplies asked for feed.
    pub(super) walks: super::upstream::Walks,
    pub(super) parallel: super::upstream::Parallel,
}

impl Context {
    /// A context reusing an already parsed rating table (`None`: read it now).
    pub fn with_table(doc: &Document, table: Option<Option<std::sync::Arc<ratingtable::Table>>>) -> Self {
        let mut c = Context::new_without_table(doc);
        c.table = table.unwrap_or_else(|| ratingtable::chosen_table(doc).map(std::sync::Arc::new));
        c
    }

    pub(super) fn new_without_table(doc: &Document) -> Self {
        let mut c = Context::new_inner(doc);
        c.table = None;
        c
    }

    pub fn new(doc: &Document) -> Self {
        let mut c = Context::new_inner(doc);
        c.table = ratingtable::chosen_table(doc).map(std::sync::Arc::new);
        c
    }

    /// As [`Context::new`], with no current from Power until [`Context::set_power`].
    pub(super) fn new_without_power(doc: &Document) -> Self {
        let mut c = Context::with_boxes(doc, &box_temps(doc));
        c.table = ratingtable::chosen_table(doc).map(std::sync::Arc::new);
        c
    }

    /// The boxes read now and the current from Power worked out now (the load tree traced).
    pub(super) fn new_inner(doc: &Document) -> Self {
        let mut c = Context::with_boxes(doc, &box_temps(doc));
        c.set_power(std::sync::Arc::new(NetLoads::of(doc, &super::load_tree::tree(doc))));
        c
    }

    /// The current from Power.
    pub(super) fn power(&self) -> std::sync::Arc<NetLoads> {
        self.loads.power.0.clone()
    }

    /// Read the current from Power in `nets`.
    pub(super) fn set_power(&mut self, nets: std::sync::Arc<NetLoads>) {
        self.loads.power = PowerLoads(nets);
    }

    /// A context from kept location boxes (no scan of the components), with no current from Power
    /// until [`Context::set_power`].
    pub(super) fn with_boxes(doc: &Document, boxes: &BTreeMap<ecad_model::AidId, BoxTemp>) -> Self {
        let mut temps: BTreeMap<String, f64> = BTreeMap::new();
        for b in boxes.values() {
            if let Temp::Read(t) = b.temp {
                let e = temps.entry(b.location.clone()).or_insert(t);
                if t > *e {
                    *e = t;
                }
            }
        }
        Context {
            draws: wire::WireDraws::new(doc),
            temps,
            boxes: crate::locations::BoxCache::default(),
            table: None,
            loads: Loads::default(),
            traces: trace::Traces::default(),
            walks: Default::default(),
            parallel: Default::default(),
        }
    }
}

/// A location box's panel temperature: its location, and the value or the text that did not
/// read (`rating-bad-value`).
#[derive(Debug, Clone, PartialEq)]
pub struct BoxTemp {
    /// The box's stored location: an entry key of the project's list.
    pub location: String,
    pub temp: Temp,
}

/// A box's stored panel temperature: the value in degrees Celsius, or the text that did not read.
#[derive(Debug, Clone, PartialEq)]
pub enum Temp {
    /// The temperature read, in degrees Celsius.
    Read(f64),
    /// The stored text (at most 32 characters of it) that is not a temperature.
    Unread(String),
}

/// The temperature of location box `a`, if it is one and sets one. A value outside −40 to 90 °C
/// (a file made elsewhere) does not read.
pub fn box_temp(doc: &Document, a: ecad_model::AidId) -> Option<BoxTemp> {
    let x = crate::locations::box_values(doc, a)?;
    let t = x.panel_temperature?.0;
    let location = crate::locations::designations::box_key(x, crate::locations::designations::Aspect::Location).unwrap_or_default();
    let temp = if t.is_finite() && (-40.0..=90.0).contains(&t) { Temp::Read(t) } else { Temp::Unread(format!("{t}").chars().take(32).collect()) };
    Some(BoxTemp { location, temp })
}

/// The tag of location entry `key`, or the key itself when the list has no entry.
pub fn location_tag(doc: &Document, key: &str) -> String {
    crate::locations::designations::designation_of(doc, crate::locations::designations::Aspect::Location, key).unwrap_or_else(|| key.to_string())
}

/// Every location box that sets a temperature (open, reload, first show).
pub(crate) fn box_temps(doc: &Document) -> BTreeMap<ecad_model::AidId, BoxTemp> {
    doc.aids().keys().filter_map(|a| box_temp(doc, *a).map(|b| (*a, b))).collect()
}

pub(super) fn project_number(doc: &Document, e: &ecad_model::registry::Entry) -> f64 {
    ecad_model::registry::resolve(doc, e, Scope::project()).number()
}

pub(super) fn project_word(doc: &Document, e: &ecad_model::registry::Entry) -> &'static str {
    ecad_model::registry::resolve(doc, e, Scope::project()).word()
}

/// A project default's source.
pub(super) fn default_source(doc: &Document, e: &ecad_model::registry::Entry) -> FactorSource {
    match ecad_model::registry::resolve(doc, e, Scope::project()).from {
        ecad_model::registry::Source::Standard => FactorSource::Standard,
        ecad_model::registry::Source::Project => FactorSource::Project,
        _ => FactorSource::ProjectDefault,
    }
}

/// A project default's source in words.
pub(super) fn default_from(doc: &Document, e: &ecad_model::registry::Entry) -> &'static str {
    match ecad_model::registry::resolve(doc, e, Scope::project()).from {
        ecad_model::registry::Source::Standard => "standard",
        ecad_model::registry::Source::Project => "project",
        _ => "project default",
    }
}

/// Whether conductor `c` is a panel wire (not a cable core).
pub(crate) fn is_panel_wire(doc: &Document, c: WireId) -> bool {
    doc.cables_of(c).is_empty()
}

/// The datasheet values of a cable type, or of a wire's size in its wire type.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sheet {
    /// The current it carries at `rated_at`.
    pub rated: Option<f64>,
    pub rated_at: Option<f64>,
    /// The highest temperature of its conductor.
    pub max: Option<f64>,
    /// A cable's conductor class, which its resistance is looked up by.
    pub class: u8,
    /// A wire's resistance at 20 °C (Ω/km).
    pub resistance: Option<f64>,
}

/// The values of cable type `id`; Cu, 70 °C, class 5 and a rating at 30 °C are assumed where it says none.
pub(super) fn cable_sheet(doc: &Document, id: Option<&StyleRef>) -> Sheet {
    let f = |k: &str| id.and_then(|id| ecad_model::registry::styles::field_of(doc, &crate::styles::cable::CATALOGUE, id, k, None));
    Sheet {
        rated: f("rated_current").and_then(|r| crate::devices::ratings::parse::current(&r.text())),
        rated_at: Some(f("rated_at").map_or(30.0, |r| r.number())),
        max: Some(f("max_temperature").map_or(70.0, |r| r.number())),
        class: f("conductor_class").and_then(|r| r.word().parse().ok()).unwrap_or(5),
        resistance: None,
    }
}

/// What a wire type leaves unsaid, for which its wires have no rated current though it gives amps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Unsaid {
    /// It has no amps for the size.
    Amps,
    /// Its amps are peak amps.
    Continuous,
    /// Whether its amps are continuous.
    AmpsAre,
    /// The temperature its amps are for.
    RatedAt,
    /// The highest temperature of its conductor.
    MaxTemperature,
}

/// The values of a wire drawn as `draw`, as its type gives them for its size, and what the type leaves unsaid of a type that
/// gives amps. Nothing is assumed.
pub(super) fn wire_sheet(doc: &Document, draw: &wire::WireDraw) -> (Sheet, Option<Unsaid>) {
    use ecad_model::objects::styles::wire::AmpsAre;
    let f = |k: &str| draw.wire_type.as_ref().and_then(|id| ecad_model::registry::styles::field_of(doc, &wire::CATALOGUE, id, k, None));
    let number = |k: &str| f(k).filter(|r| !r.text().is_empty()).map(|r| r.number());
    let line = draw.line(doc);
    let amps = line.as_ref().and_then(|l| l.amps).map(|a| a.0);
    let amps_are = f("amps_are").and_then(|r| AmpsAre::parse(&r.text()));
    let (rated_at, max) = (number("rated_at"), number("max_temperature"));
    let unsaid = match (amps, amps_are) {
        (None, _) => Some(Unsaid::Amps),
        (_, Some(AmpsAre::Peak)) => Some(Unsaid::Continuous),
        (_, None) => Some(Unsaid::AmpsAre),
        _ if rated_at.is_none() => Some(Unsaid::RatedAt),
        _ if max.is_none() => Some(Unsaid::MaxTemperature),
        _ => None,
    };
    let unsaid = unsaid.filter(|_| draw.cross_section.is_some() && draw.wire_type.as_ref().is_some_and(|id| wire::gives_amps(doc, id)));
    let sheet = Sheet {
        rated: amps.filter(|_| amps_are == Some(AmpsAre::Continuous)),
        rated_at,
        max,
        class: 0,
        resistance: line.and_then(|l| l.resistance).map(|r| r.0),
    };
    (sheet, unsaid)
}

/// Whether conductor `c` is a rated subject.
pub(crate) fn wire_is_rated(doc: &Document, ctx: &Context, c: WireId) -> bool {
    if !is_panel_wire(doc, c) {
        return false;
    }
    let Some(x) = doc.wires().get(&c) else { return false };
    // A length is typed for the volt drop alone.
    if x.length.is_some() {
        return true;
    }
    wire_has_rating(doc, ctx, c)
}

/// Whether panel wire `c` has rating data: a type that gives amps, or a rating, load or protection of its own.
fn wire_has_rating(doc: &Document, ctx: &Context, c: WireId) -> bool {
    let Some(x) = doc.wires().get(&c) else { return false };
    if !x.rating.is_empty() || x.current_drawn.is_some() || x.protected_by().is_some() {
        return true;
    }
    ctx.draws.wire_type(doc, c).0.is_some_and(|id| wire::gives_amps(doc, &id))
}

/// Whether the type the wires of net `n` take when they have none of their own gives amps.
pub(super) fn net_rates_wires(doc: &Document, ctx: &Context, n: ecad_model::NetKey) -> bool {
    ctx.draws.wire_type_on(doc, Some(n)).0.is_some_and(|id| wire::gives_amps(doc, &id))
}

/// Whether cable `k` is a rated subject.
pub(crate) fn cable_is_rated(doc: &Document, ctx: &Context, k: CableId) -> bool {
    let Some(x) = doc.cables().get(&k) else { return false };
    if !x.rating.is_empty() || x.current_drawn.is_some() || x.protected_by().is_some() {
        return true;
    }
    let cat = &crate::styles::cable::CATALOGUE;
    if let Some(id) = cable::of(doc, k) {
        // Values of its own rate it once there is something to rate by.
        return !ecad_model::registry::styles::is_custom(doc, cat, &id)
            || cable_sheet(doc, Some(&id)).rated.is_some()
            || cable::type_text(doc, &id, "size").is_some()
            || cable::type_text(doc, &id, cable::TYPE_RATED_VOLTAGE).is_some()
            || cable::notation_size(doc, x).is_some();
    }
    ctx.table.is_some() && cable::notation_size(doc, x).is_some()
}

/// The panel temperature of a wire: the hottest of its ends' locations, else the project's, or what Heat gives the enclosure
/// of either end where that is higher; with where it came from.
pub fn panel_temperature(doc: &Document, ctx: &mut Context, c: WireId) -> (f64, FactorSource) {
    let (t, from, _) = panel_temperature_at(doc, ctx, c);
    (t, from)
}

/// [`panel_temperature`], and the locations of the wire's ends (the one used first).
pub(super) fn panel_temperature_at(doc: &Document, ctx: &mut Context, c: WireId) -> (f64, FactorSource, Vec<String>) {
    let mut best: Option<(f64, FactorSource)> = None;
    let mut locations: Vec<String> = Vec::new();
    let mut heat: Option<(f64, String)> = None;
    let power = ctx.power();
    if let Some(x) = doc.wires().get(&c) {
        for t in &x.ends {
            let Some(comp) = doc.connection_points().get(t).and_then(|t| t.device()) else { continue };
            // The device's stored location is an entry key; boxes match by key, and the
            // row shows the entry's tag.
            let Some(loc) = crate::locations::resolve_with(doc, comp, &mut ctx.boxes).key.map(|l| l.trim().to_string()) else { continue };
            if let Some(t) = crate::panel::inside_at(doc, power.inside(), comp)
                && heat.as_ref().is_none_or(|(h, _)| t > *h)
            {
                heat = Some((t, loc.clone()));
            }
            if let Some(temp) = ctx.temps.get(&loc).copied()
                && best.as_ref().is_none_or(|(b, _)| temp > *b)
            {
                best = Some((temp, FactorSource::Location(location_tag(doc, &loc))));
                locations.retain(|l| *l != loc);
                locations.insert(0, loc.clone());
            }
            if !locations.contains(&loc) {
                locations.push(loc);
            }
        }
    }
    let (typed, from) = best
        .unwrap_or_else(|| (project_number(doc, &defaults::rating::PANEL_TEMPERATURE), default_source(doc, &defaults::rating::PANEL_TEMPERATURE)));
    match heat.filter(|(t, _)| *t > typed) {
        Some((t, loc)) => {
            locations.retain(|l| *l != loc);
            locations.insert(0, loc.clone());
            (t, FactorSource::Heat(location_tag(doc, &loc)), locations)
        }
        None => (typed, from, locations),
    }
}

/// The size in mm² cable `k` is rated by, where the cable gives its cores `given`: that of its thinnest core that comes from
/// `device`; with none, of those that carry the most; with no current known, of all of them.
fn rated_core(doc: &Paths<'_>, ctx: &mut Context, k: CableId, device: Option<&super::protection::Device>, given: Option<f64>) -> Option<f64> {
    let Some(cab) = doc.cables().get(&k).filter(|cab| cable::has_own_sizes(doc, cab)) else { return given };
    let size_of = |m: &ecad_model::Core, w: WireId| match doc.wires().get(&w).and_then(|w| w.size).or(m.size) {
        Some(own) => wire::area(own),
        None => given,
    };
    let cores: Vec<(WireId, Option<f64>)> = cab.cores.iter().filter(|m| !m.is_drain()).filter_map(|m| m.wire().map(|w| (w, size_of(m, w)))).collect();
    let from_device = |(w, _): &&(WireId, Option<f64>)| {
        let net = doc.connectivity().net_of_conductor(*w);
        device.zip(net).is_some_and(|(d, n)| ctx.traces.comes_from(doc, n, d))
    };
    let mut rated: Vec<Option<f64>> = cores.iter().filter(from_device).map(|(_, size)| *size).collect();
    if rated.is_empty() {
        let amps = |w: WireId| ctx.loads.power.0.wire(doc, w).map_or(0.0, |l| l.amps);
        let most = cores.iter().map(|(w, _)| amps(*w)).fold(0.0, f64::max);
        rated = cores.iter().filter(|(w, _)| amps(*w) >= most).map(|(_, size)| *size).collect();
    }
    // A size that is not known leaves the thinnest unknown.
    let known: Option<Vec<f64>> = rated.into_iter().collect();
    known?.into_iter().reduce(f64::min).or(given)
}

/// Evaluate subject `s` with its trace result `found`.
pub(crate) fn evaluate(doc: &Paths<'_>, ctx: &mut Context, s: RatedSubject, found: &Found) -> Rating {
    let circuit = s.circuit(doc);
    let mut issues = Vec::new();
    let mut factors = Vec::new();
    let is_cable = matches!(s, RatedSubject::Cable(_));
    // Basis.
    let inputs = circuit.map(|c| c.inputs());
    let (own_basis, by_hand) = inputs.map(|i| i.basis()).unwrap_or_default();
    let own_bundling = if let Some(Inputs::Wire(w)) = inputs { w.bundling } else { None };
    // What only a cable has: nothing set for a wire.
    let inp = if let Some(Inputs::Cable(c)) = inputs { c } else { CableInputs::default() };
    let default_basis = Basis::parse(project_word(doc, if is_cable { &defaults::rating::CABLE_BASIS } else { &defaults::rating::WIRE_BASIS }))
        .unwrap_or(if is_cable { Basis::Table } else { Basis::Datasheet });
    let basis = own_basis.unwrap_or(default_basis);
    // Datasheet values, size.
    let mut unsaid = None;
    let mut wire_type = None;
    let mut wire_size = None;
    let (sh, size, assumed) = match s {
        RatedSubject::Wire(c) => {
            let draw = ctx.draws.draw(doc, c);
            let (sh, not_said) = wire_sheet(doc, &draw);
            unsaid = not_said;
            wire_size = draw.cross_section.map(|(s, _)| s);
            wire_type = draw.wire_type;
            (sh, wire_size.and_then(wire::area), false)
        }
        RatedSubject::Cable(k) => {
            let ty = cable::of(doc, k);
            let sh = cable_sheet(doc, ty.as_ref());
            let from_type = ty
                .as_ref()
                .and_then(|id| ecad_model::registry::styles::field_of(doc, &crate::styles::cable::CATALOGUE, id, "size", None))
                .and_then(|r| crate::devices::ratings::parse::cross_section(&r.text()));
            let size = from_type.or_else(|| cable::notation_size(doc, doc.cables().get(&k)?));
            (sh, size, ty.is_none())
        }
    };
    if assumed {
        issues.push(Issue::Assumed);
    }
    let custom = match s {
        RatedSubject::Wire(w) => crate::styles::custom::On::Wire(w),
        RatedSubject::Cable(k) => crate::styles::custom::On::Cable(k),
    }
    .values(doc)
    .is_some();
    // Device and In.
    let device = device_of(doc, s, found, &ctx.loads.power.0, &mut issues);
    let size = match s {
        RatedSubject::Wire(_) => size,
        RatedSubject::Cable(k) => rated_core(doc, ctx, k, device.as_ref(), size),
    };
    let mut limit = device.as_ref().and_then(|d| super::upstream::limit(doc, ctx, s, d));
    // A return is sized for the circuits that come back by it; a cable for the most in any of its cores.
    if device.as_ref().is_none_or(|d| d.how != How::Named)
        && let Some(back) = super::upstream::limit_back(doc, ctx, s)
        && (!is_cable || limit.as_ref().is_none_or(|l| back.amps > l.amps))
    {
        limit = Some(back);
        issues.retain(|i| is_cable || !matches!(i, Issue::NoDevice(false)));
    }
    // What limits the current; a transformer does not.
    let guard = device.as_ref().filter(|d| d.of.protects());
    // Load.
    let load = ctx.loads.load(doc, s);
    // The temperature the conductor sits in.
    let mut locations = Vec::new();
    let (theta, theta_from, place) = match s {
        RatedSubject::Wire(c) => {
            let (t, from, at) = panel_temperature_at(doc, ctx, c);
            locations = at;
            let place = match &from {
                FactorSource::Location(l) | FactorSource::Heat(l) => Fill::Text(l.clone()),
                _ => Fill::Word("The panel"),
            };
            (t, from, place)
        }
        RatedSubject::Cable(_) => match inp.ambient.map(|c| c.0) {
            Some(t) => (t, FactorSource::SetHere, s.fill(doc)),
            None => (project_number(doc, &defaults::rating::AMBIENT), default_source(doc, &defaults::rating::AMBIENT), s.fill(doc)),
        },
    };
    let temp_name = if is_cable { "ambient" } else { "panel" };
    let mut table_used = None;
    let mut table_value = None;
    let mut rated = None;
    // Grouping input: a wire's bundling, a cable's grouped count.
    let bundling = if is_cable {
        inp.grouped.map(|n| (ecad_model::objects::wire::Bundling::Circuits(n), FactorSource::SetHere))
    } else {
        match own_bundling {
            Some(b) => Some((b, FactorSource::SetHere)),
            None => {
                let r = ecad_model::registry::resolve(doc, &defaults::rating::BUNDLING, Scope::project());
                crate::devices::ratings::parse::bundling(&r.text()).map(|b| (b, default_source(doc, &defaults::rating::BUNDLING)))
            }
        }
    };
    let method: &'static str =
        if is_cable { inp.method.map(|m| m.word()).unwrap_or_else(|| project_word(doc, &defaults::rating::METHOD)) } else { "B1" };
    if let RatedSubject::Cable(k) = s
        && let Some(rated) = crate::cables::rated_voltage(doc, k)
        && let Some(over) = super::supply::above(doc, k, rated, inp.voltage)
    {
        issues.push(Issue::VoltageLow { rated, over });
    }
    let cores = super::supply::of_nets(doc, super::supply::nets_of(doc, s));
    if is_cable && !cores.mixed.is_empty() {
        // The potentials left out of the checks are not told apart from the rest.
        let checked = |name: &str| doc.settings().wiring.potential(name).is_none_or(|p| p.checked);
        let mixed: Vec<_> = cores.mixed.iter().filter(|(name, _)| checked(name)).cloned().collect();
        if mixed.iter().any(|(_, s)| Some(s) != mixed.first().map(|f| &f.1)) {
            issues.push(Issue::SupplyMixed(mixed));
        }
    }
    let loaded = super::supply::loaded(doc, s, &inp, &cores, &ctx.loads.power.0);
    let grouping_factor = |data: Option<&Dataset>, issues: &mut Vec<Issue>, factors: &mut Vec<Factor>| -> Option<f64> {
        match &bundling {
            Some((ecad_model::objects::wire::Bundling::Factor(f), from)) => {
                let k = round2(*f);
                factors.push(Factor { name: if is_cable { "grouping" } else { "bundling" }, factor: k, input: fmt_factor(k), from: from.clone() });
                Some(k)
            }
            Some((ecad_model::objects::wire::Bundling::Circuits(n), from)) => {
                let Some(d) = data else {
                    issues.push(Issue::NoTable(
                        Sentence::new("{who}: {n} circuits need a rating table's grouping factor; no rating table chosen").with("n", u32::from(*n)),
                    ));
                    return None;
                };
                match d.grouping(method, u32::from(*n)) {
                    Some((f, _)) => {
                        let k = round2(f);
                        let input =
                            if is_cable { format!("{n} {}", if method == "E" { "on tray" } else { "grouped" }) } else { format!("{n} bunched") };
                        factors.push(Factor { name: if is_cable { "grouping" } else { "bundling" }, factor: k, input, from: from.clone() });
                        Some(k)
                    }
                    None => {
                        issues.push(Issue::NoTable(
                            Sentence::new("{who}: no grouping factor for {n} circuits, {method}").with("n", u32::from(*n)).with("method", method),
                        ));
                        None
                    }
                }
            }
            None if !is_cable => {
                issues.push(Issue::BundlingUnset);
                factors.push(Factor { name: "bundling", factor: 1.0, input: "1.00".into(), from: FactorSource::NotSet });
                Some(1.0)
            }
            None => Some(1.0),
        }
    };
    let iz = match basis {
        Basis::Manual => match by_hand {
            Some(x) => Some(x),
            None => {
                issues.push(Issue::NoData);
                None
            }
        },
        Basis::Datasheet => match (sh.rated, sh.rated_at, sh.max) {
            (Some(r), Some(rated_at), Some(max)) => {
                rated = Some((r, rated_at));
                match k_temp(max, rated_at, theta, true) {
                    None => {
                        issues.push(Issue::TooHot { place: place.clone(), temp: theta, max });
                        factors.push(Factor {
                            name: temp_name,
                            factor: 0.0,
                            input: format!("{} \u{b0}C", crate::devices::ratings::dataset::fmt_num(theta)),
                            from: theta_from.clone(),
                        });
                        Some(0.0)
                    }
                    Some(k) => {
                        factors.push(Factor {
                            name: temp_name,
                            factor: k,
                            input: format!("{} \u{b0}C", crate::devices::ratings::dataset::fmt_num(theta)),
                            from: theta_from.clone(),
                        });
                        let data = ctx.table.as_ref().map(|t| &t.data);
                        grouping_factor(data, &mut issues, &mut factors).map(|g| r * k * g)
                    }
                }
            }
            _ => {
                issues.push(match (unsaid, &wire_type, wire_size) {
                    (Some(what), Some(id), Some(size)) => Issue::Unsaid(what, id.clone(), size.to_string()),
                    _ => Issue::NoData,
                });
                None
            }
        },
        Basis::Table => match ctx.table.as_ref() {
            None => {
                issues.push(Issue::NoTableChosen);
                None
            }
            Some(t) => {
                table_used = Some((t.name.clone(), t.source.clone()));
                match (size, sh.max, sh.max.and_then(Insulation::of_max)) {
                    (None, ..) | (_, None, _) if custom => None,
                    (None, ..) => {
                        issues.push(Issue::NoTable(
                            Sentence::new("{who}: Rating table '{table}': no size to look up").with("table", t.name.to_string()),
                        ));
                        None
                    }
                    (Some(_), None, _) => {
                        issues.push(Issue::NoTable(Sentence::new("{who}: its wire type has no highest conductor temperature to look up")));
                        None
                    }
                    (Some(_), Some(max), None) => {
                        issues.push(Issue::NoTable(
                            Sentence::new("{who}: No rating table column for a {max} \u{b0}C conductor")
                                .with("max", crate::devices::ratings::dataset::fmt_num(max)),
                        ));
                        None
                    }
                    (Some(sz), Some(max), Some(ins)) => match loaded.map(|loaded| (loaded, t.data.capacity(method, ins, loaded, sz))) {
                        Err(why) => {
                            issues.push(Issue::LoadedUnknown(why));
                            None
                        }
                        Ok((loaded, None)) => {
                            issues.push(Issue::NoTable(
                                Sentence::new(
                                    "{who}: Rating table '{table}' has no capacity for {size} mm\u{b2}, {method}, {insulation}, {loaded} loaded",
                                )
                                .with("table", t.name.to_string())
                                .with("size", crate::devices::ratings::dataset::fmt_num(sz))
                                .with("method", method)
                                .with("insulation", ins.word())
                                .with("loaded", u32::from(loaded)),
                            ));
                            None
                        }
                        Ok((_, Some(cap))) => {
                            table_value = Some((cap, sz, method));
                            let k_amb = if t.data.has_ambient(ins) {
                                match t.data.ambient(ins, theta) {
                                    Some((f, _)) => Some((round2(f), false)),
                                    None => {
                                        issues.push(Issue::NoTable(
                                            Sentence::new("{who}: Rating table '{table}' has no ambient factor at {theta} \u{b0}C, {insulation}")
                                                .with("table", t.name.to_string())
                                                .with("theta", crate::devices::ratings::dataset::fmt_num(theta))
                                                .with("insulation", ins.word()),
                                        ));
                                        None
                                    }
                                }
                            } else {
                                match k_temp(max, 30.0, theta, false) {
                                    Some(k) => Some((k, true)),
                                    None => {
                                        issues.push(Issue::TooHot { place: place.clone(), temp: theta, max });
                                        Some((0.0, true))
                                    }
                                }
                            };
                            match k_amb {
                                None => None,
                                Some((k, computed)) => {
                                    let from = match (computed, &theta_from) {
                                        (true, FactorSource::SetHere) => FactorSource::Computed(None),
                                        (true, base) => FactorSource::Computed(Some(Box::new(base.clone()))),
                                        (false, base) => base.clone(),
                                    };
                                    factors.push(Factor {
                                        name: temp_name,
                                        factor: k,
                                        input: format!("{} \u{b0}C", crate::devices::ratings::dataset::fmt_num(theta)),
                                        from,
                                    });
                                    grouping_factor(Some(&t.data), &mut issues, &mut factors).map(|g| cap * k * g)
                                }
                            }
                        }
                    },
                }
            }
        },
    };
    let iz = iz.filter(|x| x.is_finite());
    if custom && basis != Basis::Manual {
        issues.retain(|i| !matches!(i, Issue::NoData | Issue::Unsaid(..)));
    }
    // The overload checks, on unrounded values.
    if let (Some(iz), Some(limit)) = (iz, &limit)
        && iz < limit.amps
        && !issues.iter().any(|x| matches!(x, Issue::TooHot { .. }))
    {
        // A larger one of several in parallel takes more of the current too.
        let by_size = limit.share.is_some_and(|s| !s.taken_as_equal);
        let larger = match (basis, &wire_type) {
            _ if by_size => None,
            (Basis::Table, _) => loaded.ok().zip(sh.max).and_then(|(n, max)| larger_size(ctx, size, method, max, n, &factors, limit.amps)),
            (Basis::Datasheet, Some(id)) => wire_size.and_then(|s| larger_of_type(doc, id, s, &factors, limit.amps)),
            _ => None,
        };
        issues.push(Issue::Under { larger });
    }
    let supply = super::supply::for_drop(doc, s, &inp, &cores, &ctx.loads.power.0);
    // A return's or an earth's own current says nothing of the load.
    let carries_load = !matches!(supply, Err(NoDrop::Return | NoDrop::Earth));
    if let Some(i) = guard.and_then(|d| d.amps) {
        match load.and_then(|l| RestsOn::of_loads(l.from, l.whole).finds(l.amps > i)) {
            Some(true) => issues.push(Issue::LoadOver),
            Some(false) => {}
            None if carries_load => issues.push(Issue::LoadUnchecked),
            None => {}
        }
    }
    // A wire rated only for its volt drop is not nagged about the rest; a protected one still counts as having no data.
    if let RatedSubject::Wire(c) = s
        && !wire_has_rating(doc, ctx, c)
    {
        let protected = guard.is_some();
        issues.retain(|i| protected && matches!(i, Issue::NoData));
    }
    let ohms = size.filter(|x| *x <= WORKED_OUT_TO).and_then(|size| {
        let r20 = if is_cable { ctx.table.as_ref()?.data.resistance(sh.class, size) } else { sh.resistance };
        Some(warm(r20?, sh.max?) * circuit?.length()? / 1000.0)
    });
    let said = issues.len();
    let voltdrop = volt_drop_of(doc, ctx, s, &inp, (&cores, supply), (&sh, wire_type.as_ref()), size, (load, guard), &mut issues);
    let drop_checked = super::supply::is_checked(doc, s);
    if !drop_checked {
        issues.truncate(said);
    }
    Rating {
        subject: s,
        basis,
        basis_own: own_basis.is_some(),
        rated,
        table_value,
        table: table_used,
        factors,
        iz,
        device,
        fed_by: super::protection::fed_by(doc, s, &ctx.loads.power.0)
            .into_iter()
            .chain(limit.iter().filter_map(|l| l.back.as_ref()).flat_map(|b| b.first.iter().map(|(c, _)| *c)))
            .collect(),
        limit,
        load,
        all_of: load.and_then(|l| l.all_of).and_then(|n| net_words(doc, n)),
        beside: ctx.loads.power.0.beside(doc, s).filter(|_| load.is_none_or(|l| l.from == LoadFrom::Power)),
        metres: circuit.and_then(|c| c.length()),
        typed_supply: (inp.voltage.map(|v| v.0), inp.system),
        voltdrop,
        drop_checked,
        custom,
        size,
        ohms,
        locations,
        around: theta,
        issues,
    }
}

/// The smallest larger size whose capacity × the same factors reaches `i_n` (the **Use 2.5 mm²**
/// fix).
pub(super) fn larger_size(ctx: &Context, size: Option<f64>, method: &str, max: f64, loaded: u8, factors: &[Factor], i_n: f64) -> Option<WireSize> {
    let t = ctx.table.as_ref()?;
    let size = size?;
    let ins = Insulation::of_max(max)?;
    let k: f64 = factors.iter().map(|f| f.factor).product();
    t.data
        .capacity_sizes(method, ins, loaded)
        .into_iter()
        .find(|(s, cap)| *s > size + 1e-9 && cap * k >= i_n)
        .map(|(s, _)| WireSize::Mm2(ecad_model::geometry::units::Mm2(s)))
}

/// The smallest larger size of wire type `id` whose amps × the same factors reach `i_n`.
fn larger_of_type(doc: &Document, id: &StyleRef, size: WireSize, factors: &[Factor], i_n: f64) -> Option<WireSize> {
    let k: f64 = factors.iter().map(|f| f.factor).product();
    let larger = wire::size_lines(doc, id).into_iter().filter(|l| size.thinner_than(&l.size) == Some(true));
    larger.into_iter().find(|l| l.amps.is_some_and(|a| a.0 * k >= i_n)).map(|l| l.size)
}

/// The currents a volt drop may rest on, the first that gives a figure: the load when all of it is known; else the
/// loads whose current is known (a figure only when over the limit), then a cable's protective device, whose rating is
/// more than its loads draw. A wire's current is what flows in it, never its device's rating.
fn currents(s: RatedSubject, load: Option<Load>, device: Option<&Device>, issues: &[Issue]) -> Vec<(f64, RestsOn)> {
    let known = load.map(|l| l.amps);
    let mut out: Vec<(f64, RestsOn)> = load.map(|l| (l.amps, RestsOn::of_loads(l.from, l.whole))).into_iter().collect();
    if load.is_some_and(|l| l.whole) {
        return out;
    }
    // Not a limit on the load: a device that is no protection, one of two with no rating, or one the known loads pass.
    let limits = !issues.iter().any(|i| matches!(i, Issue::NamedDevice(..) | Issue::DeviceUnread(..)));
    if let (RatedSubject::Cable(_), Some(d)) = (s, device)
        && let Some(a) = d.amps.filter(|a| limits && known.is_none_or(|k| k <= *a))
    {
        out.push((a, RestsOn::Device(d.tag.clone())));
    }
    out
}

/// The volt drop of a wire or a cable, or everything missing for one. A cable's first missing value may also be an
/// issue of its own; the rest are counted ([`super::kept::Kept`]'s tally).
#[allow(clippy::too_many_arguments)]
fn volt_drop_of(
    doc: &Paths<'_>, ctx: &Context, s: RatedSubject, inp: &CableInputs, (cores, supply): (&Cores, Result<(f64, &'static str, SupplyFrom), NoDrop>),
    (sh, wire_type): (&Sheet, Option<&StyleRef>), size: Option<f64>, (load, device): (Option<Load>, Option<&Device>), issues: &mut Vec<Issue>,
) -> Result<VoltDrop, Vec<NoDrop>> {
    let power = &ctx.loads.power.0;
    if let Err(why @ (NoDrop::Return | NoDrop::Earth)) = supply {
        return Err(vec![why]);
    }
    let currents = currents(s, load, device, issues);
    // Each current with its way out and back. A cable on several lines goes by its worst one, but for a voltage and system
    // typed on it, which say how it is fed; a panel wire that runs with the other lines by its own.
    let nets = super::supply::nets_of(doc, s);
    let lines = match &supply {
        Ok((_, system, SupplyFrom::Potentials(_))) if matches!(s, RatedSubject::Cable(_)) || power.together(s).is_some() => {
            super::supply::one_supply_of(doc, &nets)
                .filter(|on| {
                    use ecad_model::connectivity::supply::Supply;
                    matches!((on, *system), (Supply::Ac3 { .. }, "ac3") | (Supply::Ac1 { .. }, "ac1"))
                })
                .and_then(|on| super::worst_line::Lines::of(doc, s, power, on))
        }
        _ => None,
    };
    let ways = supply.and_then(|(volts, system, from)| {
        let way = |amps: f64, on: &RestsOn| match &lines {
            Some(l) => l.worst(amps, on),
            None => {
                let through = if system == "ac3" { 3f64.sqrt() } else { 2.0 } * amps;
                Ok(super::worst_line::Way { line: None, amps, neutral: None, through, volts })
            }
        };
        let ways = currents.iter().map(|(amps, on)| Ok((way(*amps, on)?, on.clone()))).collect::<Result<Vec<_>, NoDrop>>()?;
        let words = match &lines {
            Some(l) if ways.iter().any(|(w, _)| w.neutral.is_some()) => l.supply_words(),
            _ => super::supply::supply_words(volts, system),
        };
        Ok((ways, words, from, lines.is_none() && system != "ac3"))
    });
    let is_cable = matches!(s, RatedSubject::Cable(_));
    let mut no: Vec<NoDrop> = Vec::new();
    let mut lacks = |why: NoDrop, issue: Option<Issue>| {
        if is_cable && no.is_empty() {
            issues.extend(issue);
        }
        no.push(why);
    };
    let metres = s.circuit(doc).and_then(|c| c.length());
    if metres.is_none() {
        lacks(NoDrop::Length, None);
    }
    if currents.iter().all(|(_, on)| *on == RestsOn::KnownLoads) {
        lacks(NoDrop::Current, (load.is_none() && device.is_none()).then_some(Issue::NoCurrent));
    }
    if size.is_none() {
        lacks(NoDrop::Size, None);
    }
    let table = ctx.table.as_ref().filter(|_| is_cable);
    if is_cable && table.is_none() {
        lacks(NoDrop::Table, None);
    }
    let r20 = match (size, table) {
        (Some(size), _) if size > WORKED_OUT_TO && (table.is_some() || !is_cable) => {
            let said = Sentence::new("{who}: volt drop needs reactance above 16 mm\u{b2}; not computed");
            lacks(NoDrop::Reactance, Some(Issue::NoResistance(said)));
            None
        }
        (Some(_), _) if !is_cable => {
            if sh.resistance.is_none() {
                lacks(NoDrop::Resistance, None);
            } else if sh.max.is_none() {
                lacks(NoDrop::Temperature, None);
            }
            sh.resistance
        }
        (Some(size), Some(t)) => {
            let r = t.data.resistance(sh.class, size);
            if r.is_none() {
                let said = Sentence::new("{who}: Rating table '{table}' has no resistance for {size} mm\u{b2}, class {class}")
                    .with("table", t.name.to_string())
                    .with("size", crate::devices::ratings::dataset::fmt_num(size))
                    .with("class", sh.class.to_string());
                lacks(NoDrop::Resistance, Some(Issue::NoResistance(said)));
            }
            r
        }
        _ => None,
    };
    if let Err(why) = &ways {
        // Its own row names the potential to complete.
        let own = (*why == NoDrop::NeutralVoltage).then_some(cores.given.as_ref()).flatten();
        lacks(*why, own.map(|g| Issue::SupplyNoVoltage(g.names.clone(), cores.supply.map(|s| s.to_string()))));
    }
    let (Some(metres), Some(size), Some(max), Some(r20), Ok((ways, supply, supply_from, there_and_back))) = (metres, size, sh.max, r20, ways) else {
        return Err(no);
    };
    let (limit, limit_from) = match inp.vd_limit.map(|p| p.0) {
        Some(v) => (v, "set here"),
        None => (project_number(doc, &defaults::rating::VD_LIMIT), default_from(doc, &defaults::rating::VD_LIMIT)),
    };
    let drop_at = |r: f64, way: &super::worst_line::Way| drop_through(r, max, way.through, metres, way.volts);
    let found = ways.into_iter().find_map(|(way, on)| {
        let (du, pc) = drop_at(r20, &way)?;
        on.finds(pc > limit)?;
        Some((way, on, du, pc))
    });
    let Some((way, rests_on, du, percent)) = found else { return Err(no) };
    let over = percent > limit;
    if over {
        issues.push(Issue::VoltDropOver);
    }
    let larger = (over && rests_on != RestsOn::KnownLoads)
        .then(|| {
            // The larger sizes, each with its resistance: of the rating table for a cable, of its type for a wire.
            let all: Vec<(f64, f64)> = match (table, wire_type) {
                (Some(t), _) => t.data.resistance_sizes(sh.class).into_iter().filter_map(|x| Some((x, t.data.resistance(sh.class, x)?))).collect(),
                (None, Some(id)) => wire::size_lines(doc, id).into_iter().filter_map(|l| Some((l.size.mm2()?, l.resistance?.0))).collect(),
                (None, None) => Vec::new(),
            };
            let (known, beyond): (Vec<_>, Vec<_>) = all.into_iter().filter(|(x, _)| *x > size + 1e-9).partition(|(x, _)| *x <= WORKED_OUT_TO);
            let within = known
                .into_iter()
                .filter_map(|(x, r)| Some(Larger::Within { size: x, percent: drop_at(r, &way)?.1 }))
                .find(|l| matches!(l, Larger::Within { percent, .. } if *percent <= limit));
            within.or_else(|| (!beyond.is_empty()).then_some(Larger::NotWorkedOut))
        })
        .flatten();
    Ok(VoltDrop {
        metres,
        volts: du,
        percent,
        amps: way.amps,
        rests_on,
        limit,
        limit_from,
        larger,
        line: way.line,
        neutral: way.neutral,
        there_and_back,
        supply,
        supply_from,
    })
}

/// Net `n` as it is named: its number, else its potential, else what its arrows are called.
fn net_words(doc: &Document, n: ecad_model::NetKey) -> Option<String> {
    use ecad_model::connectivity::wiring;
    let net = doc.connectivity().net(n)?;
    Some(wiring::number_seen(doc, net).or_else(|| wiring::net_potential(doc, net).name).or_else(|| net.names.first().cloned()).unwrap_or_default())
}

/// Every rated subject of `doc`.
pub fn subjects(doc: &Document, ctx: &Context) -> Vec<RatedSubject> {
    let mut v: Vec<RatedSubject> = doc.wires().keys().filter(|c| wire_is_rated(doc, ctx, **c)).map(|c| RatedSubject::Wire(*c)).collect();
    v.extend(doc.cables().keys().filter(|k| cable_is_rated(doc, ctx, **k)).map(|k| RatedSubject::Cable(*k)));
    v
}

/// One subject's rating, traced now (the `ratings` command, the panels).
pub fn rating_of(doc: &Document, s: RatedSubject) -> Rating {
    let doc = &Paths::new(doc);
    let mut ctx = Context::new(doc);
    let found = ctx.traces.of(doc, s);
    evaluate(doc, &mut ctx, s, &found)
}
