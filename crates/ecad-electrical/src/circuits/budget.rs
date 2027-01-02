//! Power ▸ Current: what each source of the [`super::load_tree`] gives and what its loads draw.
//!
//! # Semantics
//! - A load's **current drawn**, the first that gives a number: the current typed on its group
//!   (a load's, motor's or indicator's rated current, a sensor's no-load current); its power over the
//!   supply of the potential it was reached on (`I = P / U` for DC and single phase, `U` the voltage between two
//!   lines for a load connected to two; `P / (√3 × U_LL)` for a three-phase load; power factor 1; never a motor's,
//!   whose power is mechanical: its current is worked out by [`super::motor_figures`]); a coil's or SSR input's control power over its voltage; a PLC slot's power over its supply; a slot's backplane
//!   current (on its node's backplane, and nothing else there); the current drawn typed among its datasheet values; else 0 A, counted as no data.
//! - A **power supply's input**, as a load of the source feeding it: its typed input current scaled by
//!   how loaded its output is; with none, its output power over its efficiency and input voltage.
//! - **Diversity**, per group with members directly under a source: a count `k` takes the `k` largest
//!   members; a factor multiplies their sum. A branch brings its current drawn up as one number, never
//!   diversified again. With diversity off every group counts all on.
//! - **Inrush**: the current drawn plus the largest step (`inrush − current drawn`) of one load or branch; with the project's
//!   starts at `all`, the sum of every inrush. A load's inrush is the one typed among its datasheet values, else its current drawn.
//! - A **protective device** is checked by its poles: it runs what its most loaded line does (each load and branch on the
//!   poles that feed it, [`super::load::Flows::most_loaded`]), and its inrush is that of the line with the largest. A three-phase
//!   load counts its current once in each line. A three-phase transformer is checked by its lines too; a power supply and any
//!   other transformer count all their loads together.
//! - A load that two sources feed side by side (two fuses in parallel) counts once in each source above both.
//! - Sources that feed each other in a loop leave one draw out ([`Budget::loops`]), so each of them, and each source above, runs
//!   at least what is given.
//! - **Capacity**: the rated current (a protective device's or fuse position's, a power supply's output
//!   current, a transformer's rated secondary current as typed or worked out for its phases, a node's backplane capacity),
//!   derated by its datasheet derating where the inside temperature at its location is above the start;
//!   the factor rounded to 2 dp. The inside temperature ([`crate::panel::heat::Temperatures::around`]) is the location box's
//!   typed panel temperature, else the computed inside temperature of the location's enclosure (from the
//!   sums before derating), else none (no derating).
//!
//! This module computes; it stores nothing and changes nothing.

use std::collections::{BTreeMap, BTreeSet};

use super::paths::Paths;
use ecad_model::connectivity::supply::Supply;
use ecad_model::objects::devices::{Operator, PowerSupply};
use ecad_model::objects::power::OnAtOnce;
use ecad_model::{DeviceId, DeviceType, Document, NetKey};

use super::circuit::RestsOn;
use super::load::{Flows, LoadFrom};
use super::load_tree::{LoadTree, SourceKey, SourceType};

/// How the sums are taken: the Power tab's toggles and the project's starts rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// Apply diversity groups.
    pub diversity: bool,
    /// Every load starts at once (`power.starts = all`).
    pub all_start: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options { diversity: true, all_start: false }
    }
}

impl Options {
    /// Those `doc` is summed up with: diversity, and its own starts.
    pub fn of(doc: &Document) -> Options {
        Options { all_start: crate::defaults::power::all_start(doc), ..Options::default() }
    }
}

/// Where a load's current came from.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CurrentFrom {
    /// Typed on its group's current field.
    Typed,
    /// Its power at the supply's voltage.
    Power { watts: f64, volts: f64 },
    /// A coil's or SSR input's control power at its voltage.
    Coil { watts: f64, volts: f64 },
    /// A slot's backplane current.
    Backplane,
    /// A power supply's input current scaled by how loaded it is (`share`, 0 to 1).
    SupplyInput { share: f64 },
    /// The current drawn typed among its datasheet values.
    Datasheet,
    /// A downstream source's draw: the sum of its own loads.
    Branch,
    /// A motor's, worked out from the power at its shaft (`watts`), its voltage, power factor and efficiency.
    Motor { watts: f64, volts: f64 },
    /// A motor with power, no rated current, and not all it is worked out from.
    MotorNoCurrent,
    /// No current, no power.
    NoData,
}

impl CurrentFrom {
    /// As the Feeds list says it, after the current.
    pub fn words(&self) -> String {
        match self {
            CurrentFrom::Typed => "typed".into(),
            CurrentFrom::Power { watts, volts } => format!("from {} W at {} V", trim(*watts), trim(*volts)),
            CurrentFrom::Coil { watts, volts } => format!("coil {} W at {} V", trim(*watts), trim(*volts)),
            CurrentFrom::Backplane => "backplane".into(),
            CurrentFrom::SupplyInput { share } => format!("input at {} % load", (share * 100.0).round()),
            CurrentFrom::Datasheet => "from the datasheet".into(),
            CurrentFrom::Branch => "its loads".into(),
            CurrentFrom::Motor { watts, volts } => format!("from {} W at the shaft and {} V", trim(*watts), trim(*volts)),
            CurrentFrom::MotorNoCurrent => "no rated current".into(),
            CurrentFrom::NoData => "no data".into(),
        }
    }

    /// Whether it is worked out from other values, not typed as a current.
    pub fn is_worked_out(&self) -> bool {
        matches!(
            self,
            CurrentFrom::Power { .. } | CurrentFrom::Motor { .. } | CurrentFrom::Coil { .. } | CurrentFrom::SupplyInput { .. } | CurrentFrom::Branch
        )
    }

    /// Whether it gave no number.
    pub fn is_missing(&self) -> bool {
        matches!(self, CurrentFrom::MotorNoCurrent | CurrentFrom::NoData)
    }
}

fn trim(v: f64) -> String {
    ecad_model::geometry::units::number_text(v, "")
}

/// One load under a source.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadCurrent {
    pub device: DeviceId,
    pub amps: f64,
    pub inrush: f64,
    pub from: CurrentFrom,
    pub group: Option<String>,
    /// Reached through this potential, not by a wire from the source.
    pub through: Option<String>,
}

/// One diversity group's share of a source.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupUse {
    pub name: String,
    pub on: Option<OnAtOnce>,
    pub members: usize,
    /// What it counts after diversity.
    pub current_drawn: f64,
    /// What it would count all on.
    pub all_on: f64,
}

/// One branch as a load of its parent: what it draws in, and its inrush.
#[derive(Debug, Clone, PartialEq)]
pub struct BranchDraw {
    pub key: SourceKey,
    pub amps: f64,
    pub inrush: f64,
    pub from: CurrentFrom,
}

/// One source's sums.
#[derive(Debug, Clone, PartialEq)]
pub struct SourceBudget {
    pub ty: SourceType,
    /// Its rated current.
    pub rated: Option<f64>,
    /// The derating factor and the temperature it was taken at.
    pub derate: Option<(f64, f64)>,
    /// What it may deliver: rated × derate.
    pub capacity: Option<f64>,
    /// It may deliver less than `capacity`: it is derated by an inside temperature that rests on the loads whose current is
    /// known only, so it is at least that warm.
    pub at_most: bool,
    /// A motor circuit breaker that feeds motors and nothing else.
    pub for_motors: bool,
    pub boost: Option<f64>,
    /// What it runs: of a protective device, the most loaded of its lines; of any other source, all its loads together.
    pub current_drawn: f64,
    pub inrush: f64,
    /// The line `current_drawn` is of, when another carries less and it can be told.
    pub line: Option<String>,
    pub loads: Vec<LoadCurrent>,
    pub branches: Vec<BranchDraw>,
    pub groups: Vec<GroupUse>,
    /// Its loads, and its power supply branches, with no data.
    pub no_data: usize,
    /// A load it feeds, straight or past a source under it, has no known current or is left out: its current drawn and
    /// its inrush are at least what is given here ([`SourceBudget::rests_on`]).
    pub partial: bool,
    /// The line potentials of its output nets, in the potentials table's order (names not in the
    /// table after them, by name); a return or earth potential is never one.
    pub potentials: Vec<String>,
}

impl SourceBudget {
    /// The potential it gives: the first of [`Self::potentials`].
    pub fn potential(&self) -> Option<&str> {
        self.potentials.first().map(String::as_str)
    }

    /// What its current drawn and its inrush are worked out from.
    pub fn rests_on(&self) -> RestsOn {
        RestsOn::of_loads(LoadFrom::Power, !self.partial)
    }

    /// The share of its capacity above which its load is warned of, `warn` in the project: all of it for what protects motors and nothing
    /// else, as that is set to the current they draw.
    pub fn warn_at(&self, warn: f64) -> f64 {
        if self.for_motors { 1.0 } else { warn }
    }

    /// Its load: the current drawn over the capacity, as a share.
    pub fn load(&self) -> Option<f64> {
        share(self.current_drawn, self.capacity)
    }
}

/// The line potentials on the output nets of source `key`, in the potentials table's order, then by name.
fn output_potentials(doc: &Paths<'_>, key: &SourceKey, ty: SourceType) -> Vec<String> {
    let conn = doc.connectivity();
    let table = &doc.settings().wiring.potentials;
    let mut found: BTreeSet<(usize, String)> = BTreeSet::new();
    for n in super::load_tree::outputs(doc, key, ty).into_iter().filter_map(|p| conn.net_of(&ecad_model::Node::ConnectionPoint(p))) {
        let Some(name) = supply_on(doc, Some(n)).0 else { continue };
        let row = table.iter().enumerate().find(|(_, p)| p.name.as_str().eq_ignore_ascii_case(name.trim()));
        match row {
            Some((_, p)) if !p.may_feed() => {}
            Some((i, p)) => {
                found.insert((i, p.name.to_string()));
            }
            None => {
                found.insert((usize::MAX, name));
            }
        }
    }
    found.into_iter().map(|(_, n)| n).collect()
}

/// The supply of the potential on net `n`.
fn supply_on(doc: &Document, n: Option<NetKey>) -> (Option<String>, Option<Supply>) {
    let conn = doc.connectivity();
    let Some(net) = n.and_then(|n| conn.net(n)) else { return (None, None) };
    let name = ecad_model::connectivity::wiring::net_potential(doc, net).name;
    let supply = name.as_deref().and_then(|p| doc.settings().wiring.potential(p)).and_then(|p| p.supply);
    (name, supply)
}

/// The voltage single-phase or DC load `c` sees on `supply`: DC nominal, line to line when it is connected to two lines,
/// else line to neutral; none when that one is not typed.
fn volts_of(doc: &Paths<'_>, c: DeviceId, supply: &Supply) -> Option<f64> {
    if !matches!(supply, Supply::Dc { .. })
        && let Some(between) = super::supply::between_lines(doc, c)
    {
        return between.ok();
    }
    match *supply {
        Supply::Dc { nominal } => Some(nominal.0.abs()),
        Supply::Ac1 { line_to_neutral, .. } => Some(line_to_neutral.0),
        Supply::Ac3 { line_to_neutral, .. } => line_to_neutral.map(|v| v.0),
    }
}

/// `I` of load `c` from `watts` on `supply`; `three` for a three-phase load.
fn amps_from_power(doc: &Paths<'_>, c: DeviceId, watts: f64, supply: &Supply, three: bool) -> Option<(f64, f64)> {
    let (volts, k) = match *supply {
        Supply::Ac3 { line_to_line, .. } if three => (line_to_line.0, 3f64.sqrt()),
        _ => (volts_of(doc, c, supply)?, 1.0),
    };
    (volts > 0.0).then(|| (watts / (k * volts), volts))
}

/// The net among `nets`, those a load is on, its current drawn is read at: the first whose potential has a supply.
fn supplied_net<'a>(doc: &Document, nets: impl IntoIterator<Item = &'a NetKey>) -> Option<NetKey> {
    let mut first = None;
    for n in nets {
        if supply_on(doc, Some(*n)).1.is_some() {
            return Some(*n);
        }
        first.get_or_insert(*n);
    }
    first
}

/// Whether device `d`'s current is worked out from the voltage of the potential it is on: a power is typed, with no current
/// and no voltage of its own.
fn by_its_supply(d: &ecad_model::Device) -> bool {
    match &d.device_type {
        DeviceType::Load(l) => l.rated_current.is_none() && l.rated_power.is_some(),
        DeviceType::Indicator(i) => i.rated_current.is_none() && i.power.is_some(),
        DeviceType::Switching(s) => s.control().is_some_and(|k| k.power.is_some() && k.voltage.is_none()),
        DeviceType::PlcSlot(m) => m.power.is_some() && m.supply.is_none(),
        DeviceType::PowerSupply(PowerSupply::Psu(p)) => p.input_current.is_none() && p.input.is_none(),
        DeviceType::PowerSupply(PowerSupply::Transformer(_))
        | DeviceType::Motor(_)
        | DeviceType::Sensor(_)
        | DeviceType::PlcNode(_)
        | DeviceType::Protection(_)
        | DeviceType::TerminalStrip(_)
        | DeviceType::Connector(_)
        | DeviceType::Busbar(_)
        | DeviceType::General => false,
    }
}

/// What device `c` draws when no source reaches it, by the rules it has under one: read on the nets of its own points
/// (a supply's input points, a PLC slot its node's backplane). `out` is what its own loads draw, for a supply that feeds.
pub fn current_alone(doc: &Paths<'_>, c: DeviceId, out: Option<f64>) -> (f64, CurrentFrom) {
    if matches!(doc.devices().get(&c).map(|d| &d.device_type), Some(DeviceType::PlcSlot(m)) if !m.feeds_backplane()) {
        return current_on(doc, c, None);
    }
    // Asked of every device after every edit: its nets are read only where they say something.
    if !doc.devices().get(&c).is_some_and(by_its_supply) {
        return out.map_or_else(|| current_on(doc, c, None), |out| supply_input(doc, c, out, None));
    }
    let conn = doc.connectivity();
    let points = doc.connection_points_of(c).filter(|(_, p)| p.role != Some(ecad_model::PointRole::Output));
    let nets: Vec<NetKey> = points.filter_map(|(t, _)| conn.net_of(&ecad_model::Node::ConnectionPoint(t))).collect();
    let net = supplied_net(doc, &nets);
    out.map_or_else(|| current_on(doc, c, net), |out| supply_input(doc, c, out, net))
}

/// Why nothing says what a device draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotKnown {
    /// A motor with its power, no rated current, and not all it is worked out from.
    MotorCurrent,
    /// Its power is typed, and neither it nor the potential it is on gives a voltage.
    Voltage,
    /// A power supply or transformer with no input current, nor what gives one: its output, input voltage and efficiency.
    Input,
    /// Neither a current nor a power is typed.
    Nothing,
}

/// Why `from`, what device `c` draws, is no number; `None` when it is one.
fn not_known(doc: &Document, c: DeviceId, from: &CurrentFrom) -> Option<NotKnown> {
    let power = || match doc.devices().get(&c).map(|d| &d.device_type) {
        Some(DeviceType::Load(l)) => l.rated_power.is_some(),
        Some(DeviceType::Indicator(i)) => i.power.is_some(),
        Some(DeviceType::Switching(s)) => s.control().is_some_and(|k| k.power.is_some()),
        Some(DeviceType::PlcSlot(m)) => m.power.is_some(),
        _ => false,
    };
    match from {
        CurrentFrom::MotorNoCurrent => Some(NotKnown::MotorCurrent),
        CurrentFrom::NoData if power() => Some(NotKnown::Voltage),
        CurrentFrom::NoData if matches!(doc.devices().get(&c).map(|d| &d.device_type), Some(DeviceType::PowerSupply(_))) => Some(NotKnown::Input),
        CurrentFrom::NoData => Some(NotKnown::Nothing),
        _ => None,
    }
}

/// What a device draws, for a list.
#[derive(Debug, Clone, PartialEq)]
pub enum Drawn {
    /// It feeds, switches or joins others and draws nothing of its own.
    NoLoad,
    Current {
        amps: f64,
        from: CurrentFrom,
    },
    NotKnown(NotKnown),
}

/// Whether device `c` takes a current of its own: a load, a PLC slot, or a supply at its input.
pub(crate) fn draws(doc: &Document, c: DeviceId) -> bool {
    super::load_tree::is_load(doc, c)
        || matches!(doc.devices().get(&c).map(|d| &d.device_type), Some(DeviceType::PlcSlot(_) | DeviceType::PowerSupply(_)))
}

/// Device `c`'s current drawn `(amps, from)` as a list says it.
pub(crate) fn drawn(doc: &Document, c: DeviceId, (amps, from): (f64, CurrentFrom)) -> Drawn {
    not_known(doc, c, &from).map_or(Drawn::Current { amps, from }, Drawn::NotKnown)
}

/// What device `c` draws on its own nets, for a list shown before the load tree is kept.
pub fn drawn_alone(doc: &Document, c: DeviceId) -> Drawn {
    if draws(doc, c) { drawn(doc, c, current_alone(&Paths::new(doc), c, None)) } else { Drawn::NoLoad }
}

/// The current device `c` draws as a load, in A, and where the figure comes from. A power typed on it is taken at the voltage of
/// the potential on `net`, the net that feeds it. What a power supply takes in is not told here: [`current_alone`] has that.
pub fn current_on(doc: &Paths<'_>, c: DeviceId, net: Option<NetKey>) -> (f64, CurrentFrom) {
    #[cfg(feature = "test-counts")]
    crate::dev::count_worked_out();
    let Some(d) = doc.devices().get(&c) else { return (0.0, CurrentFrom::NoData) };
    let supply = if by_its_supply(d) { supply_on(doc, net).1 } else { None };
    let power = |w: f64, three: bool| -> Option<(f64, CurrentFrom)> {
        let (a, volts) = amps_from_power(doc, c, w, supply.as_ref()?, three)?;
        Some((a, CurrentFrom::Power { watts: w, volts }))
    };
    let found = match &d.device_type {
        DeviceType::Load(l) => {
            let three = l.phases == Some(ecad_model::objects::devices::Phases::Three);
            l.rated_current.map(|a| (a.0, CurrentFrom::Typed)).or_else(|| l.rated_power.and_then(|w| power(w.0, three)))
        }
        DeviceType::Motor(m) => {
            let worked = || {
                let f = super::motor_figures::of(doc, c)?.motor;
                Some((f.rated_current?.0, CurrentFrom::Motor { watts: f.rated_power?.0, volts: f.rated_voltage?.0 }))
            };
            let missing = || m.rated_power.map(|_| (0.0, CurrentFrom::MotorNoCurrent));
            m.rated_current.map(|a| (a.0, CurrentFrom::Typed)).or_else(worked).or_else(missing)
        }
        DeviceType::Indicator(i) => i.rated_current.map(|ma| (ma.0 / 1000.0, CurrentFrom::Typed)).or_else(|| i.power.and_then(|w| power(w.0, false))),
        DeviceType::Sensor(s) => s.no_load_current.map(|ma| (ma.0 / 1000.0, CurrentFrom::Typed)),
        DeviceType::Switching(s) => match &s.operator {
            Operator::Coil(k) | Operator::SolidState(k) => k.power.and_then(|w| {
                let volts = k.voltage.map(|v| v.volts.0).or_else(|| supply.as_ref().and_then(|s| volts_of(doc, c, s)))?;
                (volts > 0.0).then(|| (w.0 / volts, CurrentFrom::Coil { watts: w.0, volts }))
            }),
            Operator::Manual => None,
        },
        // On its node's backplane, only what it draws there counts: its other current is another supply's.
        DeviceType::PlcSlot(m) if net.is_none() && !m.feeds_backplane() => {
            return m.backplane_current_drawn.map_or((0.0, CurrentFrom::NoData), |ma| (ma.0 / 1000.0, CurrentFrom::Backplane));
        }
        DeviceType::PlcSlot(m) => m.power.and_then(|w| {
            let volts = m.supply.map(|v| v.volts.0).or_else(|| supply.as_ref().and_then(|s| volts_of(doc, c, s)))?;
            (volts > 0.0).then(|| (w.0 / volts, CurrentFrom::Power { watts: w.0, volts }))
        }),
        DeviceType::PlcNode(_)
        | DeviceType::PowerSupply(_)
        | DeviceType::Protection(_)
        | DeviceType::TerminalStrip(_)
        | DeviceType::Connector(_)
        | DeviceType::Busbar(_)
        | DeviceType::General => None,
    };
    found.or_else(|| d.datasheet.power.usable().current_drawn.map(|a| (a.0, CurrentFrom::Datasheet))).unwrap_or((0.0, CurrentFrom::NoData))
}

/// [`current_on`], of the document alone.
pub fn current_of(doc: &Document, c: DeviceId, net: Option<NetKey>) -> (f64, CurrentFrom) {
    current_on(&Paths::new(doc), c, net)
}

/// A power supply's input current when its output runs `out` amperes.
fn supply_input(doc: &Paths<'_>, c: DeviceId, out: f64, net: Option<NetKey>) -> (f64, CurrentFrom) {
    let Some(DeviceType::PowerSupply(PowerSupply::Psu(p))) = doc.devices().get(&c).map(|d| &d.device_type) else {
        return current_on(doc, c, net);
    };
    let share = p.output_current.filter(|a| a.0 > 0.0).map_or(1.0, |a| (out / a.0).min(1.0));
    if let Some(i) = p.input_current {
        return (i.0 * share, CurrentFrom::SupplyInput { share });
    }
    let input_volts = p.input.map(|v| v.volts.0).or_else(|| supply_on(doc, net).1.as_ref().and_then(|s| volts_of(doc, c, s)));
    match (p.output, p.efficiency, input_volts) {
        (Some(o), Some(e), Some(u)) if e.0 > 0.0 && u > 0.0 => {
            let watts = out * o.volts.0 / (e.0 / 100.0);
            (watts / u, CurrentFrom::Power { watts, volts: u })
        }
        _ => current_on(doc, c, net),
    }
}

/// A source's rated current.
pub fn rated_of(doc: &Document, key: &SourceKey, ty: SourceType) -> Option<f64> {
    let d = doc.devices().get(&key.device)?;
    match (ty, &d.device_type) {
        (SourceType::PlcBackplane, DeviceType::PlcNode(_)) => crate::plc::overview::backplane_supplied(doc, key.device).map(|ma| ma / 1000.0),
        _ => super::trace::amps_of(doc, key.device, key.output.as_deref()),
    }
}

/// Whether what source `key` runs is held against its rating line by line: a device current passes through, or a transformer
/// typed as three-phase, whose rated current is that of each line.
fn by_line(doc: &Document, key: &SourceKey, ty: SourceType) -> bool {
    use ecad_model::objects::devices::Phases;
    let three =
        |d: &ecad_model::Device| matches!(&d.device_type, DeviceType::PowerSupply(PowerSupply::Transformer(t)) if t.phases == Some(Phases::Three));
    ty.passes_through() || (ty == SourceType::Transformer && doc.devices().get(&key.device).is_some_and(three))
}

/// The derating factor of source device `c` at temperature `t`, rounded to 2 dp.
pub fn derate_at(doc: &Document, c: DeviceId, t: f64) -> Option<f64> {
    let d = doc.devices().get(&c)?.datasheet.power.usable().derating?;
    (t > d.from.0).then(|| ((1.0 - d.slope.0 / 100.0 * (t - d.from.0)).max(0.0) * 100.0).round() / 100.0)
}

/// The temperature inside at a source's location.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Inside {
    pub celsius: f64,
    /// It is worked out from the loads whose current is known, others are not: it is at least this warm.
    pub at_least: bool,
}

/// `drawn` over `capacity`, as a share.
fn share(drawn: f64, capacity: Option<f64>) -> Option<f64> {
    capacity.filter(|c| *c > 0.0).map(|c| drawn / c)
}

/// What a source may deliver at the temperature around it.
pub(crate) struct Capacity {
    /// Its derating factor and the temperature it was taken at.
    pub(crate) derate: Option<(f64, f64)>,
    pub(crate) amps: Option<f64>,
    /// See [`SourceBudget::at_most`].
    pub(crate) at_most: bool,
}

impl Capacity {
    /// That of source device `c`, of `rated` current, with `inside` around it.
    pub(crate) fn of(doc: &Document, c: DeviceId, rated: Option<f64>, inside: Option<Inside>) -> Capacity {
        let derate = inside.and_then(|t| derate_at(doc, c, t.celsius).map(|f| (f, t.celsius)));
        let amps = rated.map(|r| r * derate.map_or(1.0, |(f, _)| f));
        // Also below the start of its derating: it may be warmer than that.
        Capacity { derate, amps, at_most: amps.is_some_and(|c| c > 0.0) && inside.is_some_and(|t| t.at_least) }
    }

    /// `drawn` over it, as a share.
    pub(crate) fn load(&self, drawn: f64) -> Option<f64> {
        share(drawn, self.amps)
    }
}

/// Every source's sums derated at the temperature inside at its location, and the enclosures' heat budgets worked
/// out from the sums before derating (which Heat shows).
pub fn derated(doc: &Document, tree: &LoadTree, opts: Options) -> (Budget, Vec<crate::panel::heat::EnclosureBudget>) {
    derated_from(doc, budget(doc, tree, opts, &|_| None))
}

/// [`derated`], from `sums`, those before derating.
pub(crate) fn derated_from(doc: &Document, mut sums: Budget) -> (Budget, Vec<crate::panel::heat::EnclosureBudget>) {
    let heat = crate::panel::heat::budgets_with(doc, &sums);
    let inside = crate::panel::heat::Temperatures::of(doc, &sums);
    // What a source may deliver changes nothing of what its loads draw.
    for (k, s) in &mut sums.sources {
        let c = Capacity::of(doc, k.device, s.rated, inside.around(doc, k.device));
        (s.derate, s.capacity, s.at_most) = (c.derate, c.amps, c.at_most);
    }
    (sums, heat)
}

/// The budget of every source.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Budget {
    pub sources: BTreeMap<SourceKey, SourceBudget>,
    /// Each source whose branch feeds it back (a loop), with that branch: the branch's draw is
    /// left out of the source's sums. The sums go in source order, so the same draw is left out
    /// every time.
    pub loops: BTreeSet<(SourceKey, SourceKey)>,
    /// Every source on the way round one of those loops.
    looped: BTreeSet<SourceKey>,
}

impl Budget {
    /// The sums of each source device `c` is.
    pub(crate) fn of_device(&self, c: DeviceId) -> impl Iterator<Item = &SourceBudget> {
        self.sources_of(c).map(|(_, s)| s)
    }

    /// The sources device `c` is, with their sums.
    pub(crate) fn sources_of(&self, c: DeviceId) -> impl Iterator<Item = (&SourceKey, &SourceBudget)> {
        self.sources.range(SourceKey { device: c, output: None }..).take_while(move |(k, _)| k.device == c)
    }

    /// Whether source `key` feeds itself past others: what comes round to its loads is not all counted.
    pub(super) fn in_a_loop(&self, key: &SourceKey) -> bool {
        self.looped.contains(key)
    }

    /// The sources on a way round, once every loop is found.
    fn find_looped(&mut self, tree: &LoadTree) {
        let mut parents: BTreeMap<&SourceKey, Vec<&SourceKey>> = BTreeMap::new();
        if !self.loops.is_empty() {
            for (key, (_, walk)) in &tree.sources {
                walk.branches.iter().for_each(|k| parents.entry(k).or_default().push(key));
            }
        }
        let all = |from: &SourceKey, next: &dyn Fn(&SourceKey) -> Vec<SourceKey>| {
            let mut seen: BTreeSet<SourceKey> = BTreeSet::new();
            let mut left = vec![from.clone()];
            while let Some(k) = left.pop() {
                if seen.insert(k.clone()) {
                    left.extend(next(&k));
                }
            }
            seen
        };
        for (key, back) in &self.loops {
            let below = all(back, &|k| tree.sources.get(k).map(|(_, w)| w.branches.iter().cloned().collect()).unwrap_or_default());
            let above = all(key, &|k| parents.get(k).into_iter().flatten().map(|p| (*p).clone()).collect());
            self.looped.extend(below.intersection(&above).cloned());
        }
    }
}

/// Work out every source's sums from `tree`. `temperature` gives the inside temperature at a device's
/// location, if known.
pub fn budget(doc: &Document, tree: &LoadTree, opts: Options, temperature: &dyn Fn(DeviceId) -> Option<f64>) -> Budget {
    let doc = &Paths::new(doc);
    let side_by_side = super::load::above_a_shared_load(tree);
    budget_with(doc, tree, opts, temperature, &mut Flows::new(doc, tree, opts, &side_by_side))
}

/// [`budget`], with the currents of `flows`, of the same tree and options and not read before.
pub(super) fn budget_with<'a>(
    doc: &'a Paths<'a>, tree: &'a LoadTree, opts: Options, temperature: &dyn Fn(DeviceId) -> Option<f64>, flows: &mut Flows<'a>,
) -> Budget {
    let mut b = Budget::default();
    sum_up(doc, tree, opts, temperature, &mut b, None, flows);
    b.find_looped(tree);
    b
}

/// What is worked out again of sums that are kept.
struct Again<'r> {
    sources: &'r BTreeSet<SourceKey>,
    /// The devices that may draw another current: every other load, and every source not among those, draws what it did.
    devices: &'r BTreeSet<DeviceId>,
    /// The sums of those sources as they were.
    was: BTreeMap<SourceKey, SourceBudget>,
}

impl SourceBudget {
    /// What load `c` draws of it.
    pub(super) fn load_of(&self, c: DeviceId) -> Option<&LoadCurrent> {
        self.loads.binary_search_by(|l| l.device.cmp(&c)).ok().and_then(|i| self.loads.get(i))
    }

    /// What each source of device `c` under it draws of it.
    pub(super) fn branches_of(&self, c: DeviceId) -> impl Iterator<Item = &BranchDraw> {
        let from = self.branches.partition_point(|d| d.key.device < c);
        self.branches.get(from..).unwrap_or_default().iter().take_while(move |d| d.key.device == c)
    }

    /// What source `k` under it draws of it.
    fn branch_of(&self, k: &SourceKey) -> Option<&BranchDraw> {
        self.branches.binary_search_by(|d| d.key.cmp(k)).ok().and_then(|i| self.branches.get(i))
    }
}

/// Work out the sums of `sources` again in `b`, which holds those of `tree`: they, and all that feeds them, are the only ones
/// that the change of `devices` reaches. No source of `tree` feeds itself past others.
pub(super) fn sum_again<'a>(
    doc: &'a Paths<'a>, tree: &'a LoadTree, opts: Options, b: &mut Budget, sources: &BTreeSet<SourceKey>, devices: &BTreeSet<DeviceId>,
    flows: &mut Flows<'a>,
) {
    let was = sources.iter().filter_map(|k| b.sources.remove_entry(k)).collect();
    sum_up(doc, tree, opts, &|_| None, b, Some(&Again { sources, devices, was }), flows);
}

/// Work out the sums of every source of `tree` in `b`, or of those of `again`.
fn sum_up<'a>(
    doc: &'a Paths<'a>, tree: &'a LoadTree, opts: Options, temperature: &dyn Fn(DeviceId) -> Option<f64>, b: &mut Budget, again: Option<&Again<'_>>,
    flows: &mut Flows<'a>,
) {
    let to_do = |k: &SourceKey| again.is_none_or(|a| a.sources.contains(k));
    // Each source after those it feeds. Those that wait are a list, each fed by the one before it, so any number can be in series.
    let mut begun: BTreeSet<&SourceKey> = BTreeSet::new();
    let firsts: Vec<&SourceKey> = match again {
        None => tree.sources.keys().collect(),
        Some(a) => a.sources.iter().filter_map(|k| Some(tree.sources.get_key_value(k)?.0)).collect(),
    };
    for first in firsts {
        let mut waiting: Vec<(&SourceKey, std::collections::btree_set::Iter<'_, SourceKey>)> = Vec::new();
        let mut next = Some(first);
        loop {
            if let Some(k) = next.take()
                && to_do(k)
                && let Some((_, walk)) = tree.sources.get(k)
                && begun.insert(k)
            {
                waiting.push((k, walk.branches.iter()));
            }
            let Some((key, left)) = waiting.last_mut() else { break };
            next = left.next();
            if next.is_none() {
                sum(doc, tree, key, opts, temperature, b, again, flows);
                waiting.pop();
            }
        }
    }
}

/// What each load of `walk` draws, in the order of the walk; `known` gives what one is known to draw of it.
pub(super) fn loads_on<'b>(doc: &Paths<'_>, walk: &super::load_tree::Walk, known: &dyn Fn(DeviceId) -> Option<&'b LoadCurrent>) -> Vec<LoadCurrent> {
    let load = |(c, nets): (&DeviceId, &BTreeSet<NetKey>)| {
        if let Some(l) = known(*c) {
            return l.clone();
        }
        let (amps, from) = current_on(doc, *c, supplied_net(doc, nets));
        let usable = doc.devices().get(c).map(|d| d.datasheet.power.usable()).unwrap_or_default();
        let inrush = usable.inrush.map_or(amps, |a| a.0.max(amps));
        let group = usable.diversity_group.as_ref().map(|g| g.to_string());
        LoadCurrent { device: *c, amps, inrush, from, group, through: walk.through.get(c).cloned() }
    };
    walk.loads.iter().map(load).collect()
}

/// What source `k` under `walk`, of sums `sb`, draws of it.
pub(super) fn draw_of(doc: &Paths<'_>, walk: &super::load_tree::Walk, k: &SourceKey, sb: &SourceBudget) -> BranchDraw {
    if sb.ty.passes_through() {
        return BranchDraw { key: k.clone(), amps: sb.current_drawn, inrush: sb.inrush, from: CurrentFrom::Branch };
    }
    let net = walk.branch_nets.get(k).and_then(|nets| nets.first().copied());
    let (amps, from) = supply_input(doc, k.device, sb.current_drawn, net);
    let scale = if sb.current_drawn > 0.0 { amps / sb.current_drawn } else { 0.0 };
    BranchDraw { key: k.clone(), amps, inrush: (sb.inrush * scale).max(amps), from }
}

/// The sums of source `key`, from those of the sources it feeds. One of these that has none yet feeds `key` itself: a loop.
#[allow(clippy::too_many_arguments)]
fn sum<'a>(
    doc: &'a Paths<'a>, tree: &'a LoadTree, key: &'a SourceKey, opts: Options, temp: &dyn Fn(DeviceId) -> Option<f64>, b: &mut Budget,
    again: Option<&Again<'_>>, flows: &mut Flows<'a>,
) {
    let Some((ty, walk)) = tree.sources.get(key) else { return };
    #[cfg(feature = "test-counts")]
    crate::dev::count_worked_out();
    let was = again.and_then(|a| Some((a, a.was.get(key)?)));
    let loads = loads_on(doc, walk, &|c| was.filter(|(a, _)| !a.devices.contains(&c)).and_then(|(_, s)| s.load_of(c)));
    let mut branches = Vec::new();
    let mut left_out = false;
    for k in &walk.branches {
        if let Some(sb) = b.sources.get(k) {
            let known = was.filter(|(a, _)| !a.sources.contains(k)).and_then(|(_, s)| s.branch_of(k));
            branches.push(known.cloned().unwrap_or_else(|| draw_of(doc, walk, k, sb)));
        } else if tree.sources.contains_key(k) {
            b.loops.insert((key.clone(), k.clone()));
            left_out = true;
        }
    }
    let (_, groups) = diversified(doc, loads.iter().map(|l| (l.amps, l.group.as_deref())), opts);
    let rated = rated_of(doc, key, *ty);
    let derate = temp(key.device).and_then(|t| derate_at(doc, key.device, t).map(|f| (f, t)));
    let capacity = rated.map(|r| r * derate.map_or(1.0, |(f, _)| f));
    let boost = doc.devices().get(&key.device).and_then(|d| d.datasheet.power.usable().boost).map(|a| a.0);
    let no_data = loads.iter().filter(|l| l.from.is_missing()).count() + branches.iter().filter(|d| d.from.is_missing()).count();
    let partial = left_out || !walk.left_out.is_empty() || no_data > 0 || branches.iter().any(|d| b.sources.get(&d.key).is_some_and(|s| s.partial));
    let potentials = output_potentials(doc, key, *ty);
    let is_motor = |l: &LoadCurrent| matches!(doc.devices().get(&l.device).map(|d| &d.device_type), Some(DeviceType::Motor(_)));
    let for_motors = *ty == SourceType::MotorBreaker && branches.is_empty() && !loads.is_empty() && loads.iter().all(is_motor);
    b.sources.insert(
        key.clone(),
        SourceBudget {
            ty: *ty,
            rated,
            derate,
            capacity,
            at_most: false,
            for_motors,
            boost,
            current_drawn: 0.0,
            inrush: 0.0,
            line: None,
            loads,
            branches,
            groups,
            no_data,
            partial,
            potentials,
        },
    );
    // From its own loads and the sums under it: by its lines, or all together.
    if let Some(most) = if by_line(doc, key, *ty) { flows.most_loaded(b, key) } else { flows.together(b, key) }
        && let Some(s) = b.sources.get_mut(key)
    {
        (s.current_drawn, s.inrush, s.line) = (most.current_drawn, most.inrush, most.line);
    }
}

/// The current drawn of `loads` (each its current drawn and diversity group): the loads in no
/// group summed, and each group's members counted by its rule (with `opts.diversity`), else all on.
pub(crate) fn diversified<'a>(doc: &Document, loads: impl Iterator<Item = (f64, Option<&'a str>)>, opts: Options) -> (f64, Vec<GroupUse>) {
    let groups_of = &doc.settings().power;
    // One bucket per group whatever the case it was typed in: the project's group by its own
    // name, a group the project does not have by its first spelling.
    let mut by_group: BTreeMap<String, (String, Vec<f64>)> = BTreeMap::new();
    let mut current_drawn = 0.0;
    for (amps, group) in loads {
        match (group, opts.diversity) {
            (Some(g), true) => {
                let name = groups_of.group(g).map_or_else(|| g.trim().to_string(), |x| x.name.to_string());
                by_group.entry(name.to_lowercase()).or_insert_with(|| (name, Vec::new())).1.push(amps);
            }
            _ => current_drawn += amps,
        }
    }
    let mut groups = Vec::new();
    for (_, (name, mut members)) in by_group {
        let on = groups_of.group(&name).map(|g| g.on);
        let all_on: f64 = members.iter().sum();
        let counted = match on {
            Some(OnAtOnce::Count(k)) => {
                members.sort_by(|a, b| b.total_cmp(a));
                members.iter().take(k as usize).sum()
            }
            Some(OnAtOnce::Factor(f)) => all_on * f.0 / 100.0,
            None => all_on,
        };
        current_drawn += counted;
        groups.push(GroupUse { name: name.to_string(), on, members: members.len(), current_drawn: counted, all_on });
    }
    (current_drawn, groups)
}
