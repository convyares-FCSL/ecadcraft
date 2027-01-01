//! Power ▸ Heat: the heat loss of each enclosure's devices against the enclosure's capacity, worked
//! from first principles on values the user typed.
//!
//! # Semantics
//! - **Free surface** `A` (m²): every face of the outer size, less the back when on a wall, less the
//!   floor when free-standing, less each side against a neighbour or a wall. Faces count whole.
//! - **UA** (W/K): the typed W/K, else the chosen heat-transfer entry's W/m²K × `A`; none without either.
//! - A **fan** or **filter fan** removes `1.2 kg/m³ × 1005 J/(kg·K) × airflow / 3600` W/K (about 0.335 W/K per m³/h):
//!   constants of air near 20 °C, not a standard's values. A **heat exchanger** removes the W/K typed.
//!   `G = UA + Σ fans + Σ exchangers`.
//! - An **air conditioner** takes out `Q`, the cooling power typed, whatever the inside: a heat balance with the machine running
//!   all the time, no thermostat. Its power is known only at the two temperatures its datasheet states, and is less in warmer
//!   surroundings and for a cooler inside. So it counts only where the ambient is not above the stated one, it counts in the
//!   capacity only where the limit is not below the stated inside, and the inside is never said to be cooler than the stated one
//!   ([`EnclosureBudget::or_below`]).
//! - A device whose figure is blank is not counted and says which ([`NotCounted`]); nothing is assumed in its place.
//! - **Heat loss** `P` of an enclosure is the sum over every device in the enclosure ([`super::devices_of`]), placed or not. A
//!   device's heat is its datasheet heat loss scaled by how loaded it is: **linear** for power
//!   supplies and transformers (`loss × load`), **square** for protective devices, switching devices and
//!   terminal strips (`loss × load²`), **fixed** for every other device. The load is a source's current
//!   drawn over its capacity from Power ▸ Current; where no load is known the rated heat loss counts. A
//!   power supply with no heat loss and an efficiency gives `P_out × (1/η − 1)`, its output power at
//!   its present load. A device with neither gives 0 W and is counted as having no heat loss typed. The load may be that of the
//!   loads whose current is known only: the heat is then at least that ([`HeatSource::at_least`]).
//!   What the person typed as **other loads** of the enclosure is added whole.
//! - **Inside** `T = T_ambient + (P − Q) / G`; **capacity**, what it can lose, `G × (T_limit − T_ambient) + Q`; a limit not above
//!   the ambient has a budget only by an air conditioner. **Heater needed** `UA × (T_min_inside − T_min_ambient)`, the worst case
//!   with devices and coolers off. The temperatures are the enclosure's own, else the project's `power`
//!   defaults. The result is the mean air temperature, not the top of the cabinet.
//!
//! - The panel wires in it are rated at that temperature where it is above the one typed ([`crate::circuits::circuit`]).
//!
//! This module computes; it stores nothing and changes nothing.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::panel::{Enclosure, Face};
use ecad_model::objects::power::{Climate, ClimateFigure, ClimateKind, HeatTransfer, SideFit, Stand};
use ecad_model::{DeviceId, DeviceType, Document, EnclosureId, LocationId};

use crate::circuits::budget::{self, Budget};
use crate::locations::designations::{self, Aspect};

/// Watts per kelvin one m³/h of fan airflow removes: air's density (1.2 kg/m³) times its heat capacity
/// (1005 J/(kg·K)), per hour.
pub const FAN_W_PER_K_PER_M3H: f64 = 1.2 * 1005.0 / 3600.0;

/// How a device's typed heat loss follows its load.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scaling {
    /// The typed heat loss whatever the load.
    Fixed,
    /// `loss × load`: a power supply's or transformer's.
    Linear,
    /// `loss × load²`: a loss in the conducting path.
    Square,
}

impl Scaling {
    /// How Heat shows it: `fixed`, `× load`, `× load²`.
    pub fn words(self) -> &'static str {
        match self {
            Scaling::Fixed => "fixed",
            Scaling::Linear => "\u{d7} load",
            Scaling::Square => "\u{d7} load\u{b2}",
        }
    }
}

/// One device's heat in an enclosure.
#[derive(Debug, Clone, PartialEq)]
pub struct HeatSource {
    pub device: DeviceId,
    /// The face it is placed on; `None` while it has no footprint.
    pub placed: Option<Face>,
    /// Its typed heat loss at its rated load, W.
    pub rated_heat_loss: Option<f64>,
    /// Its load: the current drawn over the capacity, as a share, when it is a source with both.
    pub load: Option<f64>,
    pub scaling: Scaling,
    /// Its heat loss at its present load, W.
    pub heat_loss: f64,
    /// Whether the heat came from its efficiency, no heat loss being typed.
    pub from_efficiency: bool,
    /// A load past it has no known current, so its load and its heat are at least these. A rated heat loss counted in full is not.
    pub at_least: bool,
}

impl HeatSource {
    /// Whether it gives off nothing for want of a typed heat loss.
    pub fn no_heat_loss(&self) -> bool {
        self.rated_heat_loss.is_none() && !self.from_efficiency
    }
}

/// Where an enclosure's UA came from.
#[derive(Debug, Clone, PartialEq)]
pub enum UaFrom {
    /// Typed for the whole enclosure.
    Typed,
    /// A heat-transfer entry: its name and W/m²K.
    Entry { name: String, k: f64 },
}

/// Why a device that cools or heats is not counted.
#[derive(Debug, Clone, PartialEq)]
pub enum NotCounted {
    /// These figures of it are not typed.
    NotTyped(Vec<ClimateFigure>),
    /// Its cooling power is stated at this ambient, °C, and the enclosure's is above it: it gives less there.
    WarmerAmbient(f64),
}

/// A device that cools or heats the enclosure, and what of it counts.
#[derive(Debug, Clone, PartialEq)]
pub struct ClimateDevice {
    pub device: DeviceId,
    /// What it is, with the figures typed.
    pub is: Climate,
    /// What it removes for each kelvin the inside is above the ambient, W/K: a fan's air, or as typed.
    pub per_kelvin: Option<f64>,
    /// Its cooling power, W, and the inside it is stated at, °C.
    pub cooling: Option<(f64, f64)>,
    /// Its heater power, W.
    pub heating: Option<f64>,
    /// Why it, or its cooling power, is not counted.
    pub not_counted: Option<NotCounted>,
}

impl ClimateDevice {
    /// What `is` does in an enclosure with `ambient` around it.
    fn of(device: DeviceId, is: Climate, ambient: f64) -> ClimateDevice {
        use ClimateFigure as F;
        let per_kelvin = is.figure(F::CoolingPerKelvin).or_else(|| is.figure(F::Airflow).map(|a| a * FAN_W_PER_K_PER_M3H));
        let heating = is.figure(F::HeaterPower);
        let mut missing: Vec<F> = is.figures().iter().copied().filter(|f| is.figure(*f).is_none()).collect();
        // Something of one's own is given by either figure: one left out altogether is no blank.
        if is.kind() == ClimateKind::Custom {
            let power = [F::CoolingPower, F::CoolingInside, F::CoolingAmbient];
            let some_power = power.iter().any(|f| is.figure(*f).is_some());
            missing.retain(|f| match f {
                F::CoolingPerKelvin => !some_power,
                F::CoolingPower => some_power || per_kelvin.is_none(),
                _ => some_power,
            });
        }
        let stated = is.figure(F::CoolingPower).zip(is.figure(F::CoolingInside)).zip(is.figure(F::CoolingAmbient));
        let warmer = stated.map(|(_, at)| at).filter(|at| ambient > *at);
        let cooling = stated.filter(|_| warmer.is_none()).map(|(c, _)| c);
        let not_counted = if missing.is_empty() { warmer.map(NotCounted::WarmerAmbient) } else { Some(NotCounted::NotTyped(missing)) };
        ClimateDevice { device, is, per_kelvin, cooling, heating, not_counted }
    }

    /// Whether it is there to cool, counted or not.
    pub fn cools(&self) -> bool {
        self.is.kind() != ClimateKind::Heater
    }

    /// Whether some cooling of it is counted.
    pub fn cooling_counts(&self) -> bool {
        self.per_kelvin.is_some() || self.cooling.is_some()
    }
}

/// How an inside temperature is meant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InsideReads {
    Exactly,
    /// Some of the heat rests on the loads whose current is known only.
    AtLeast,
    /// See [`EnclosureBudget::or_below`].
    OrBelow,
}

/// An enclosure's heat budget.
#[derive(Debug, Clone, PartialEq)]
pub struct EnclosureBudget {
    pub enclosure: EnclosureId,
    /// Its free surface, m², and the faces counted with their m².
    pub area: f64,
    pub faces: Vec<(&'static str, f64)>,
    /// What its surface loses per kelvin, W/K, and from where.
    pub ua: Option<(f64, UaFrom)>,
    /// Each device in it that cools or heats, counted or not.
    pub climate: Vec<ClimateDevice>,
    pub sources: Vec<HeatSource>,
    /// Each load typed for it that is no device: what it is (empty when not said) and its heat loss, W.
    pub other_loads: Vec<(String, f64)>,
    /// The heat loss of its devices and other loads together, W.
    pub heat_loss: f64,
    pub ambient: f64,
    pub limit: f64,
    /// Whether it has heat conditions of its own (otherwise every value is the project's).
    pub has_heat_data: bool,
    /// The heater conditions, when it is heated: the minimum ambient and minimum inside, °C.
    pub heater_need: Option<(f64, f64)>,
}

impl EnclosureBudget {
    /// What it loses per kelvin with its fans and exchangers, W/K; `None` without a UA.
    pub fn conductance(&self) -> Option<f64> {
        self.ua.as_ref().map(|(ua, _)| ua + self.climate.iter().filter_map(|c| c.per_kelvin).sum::<f64>())
    }

    /// The cooling power counted, W, and the warmest inside it is stated at; `None` with none.
    fn cooling(&self) -> Option<(f64, f64)> {
        self.climate.iter().filter_map(|c| c.cooling).reduce(|a, b| (a.0 + b.0, a.1.max(b.1)))
    }

    /// Its inside temperature with its coolers running, °C; `None` without a UA. Not below the inside its cooling power is
    /// stated at: see [`Self::or_below`].
    pub fn inside(&self) -> Option<f64> {
        self.balance().map(|(t, _)| t)
    }

    /// Whether it may be cooler inside than [`Self::inside`]: there its cooling power is more than the heat, and what it gives
    /// for a cooler inside is not stated.
    pub fn or_below(&self) -> bool {
        self.balance().is_some_and(|(_, below)| below)
    }

    /// How [`Self::inside`] is meant.
    pub fn inside_reads(&self) -> InsideReads {
        if self.or_below() {
            InsideReads::OrBelow
        } else if self.at_least() {
            InsideReads::AtLeast
        } else {
            InsideReads::Exactly
        }
    }

    fn balance(&self) -> Option<(f64, bool)> {
        let g = self.conductance().filter(|g| *g > 0.0)?;
        let warmest = self.ambient + self.heat_loss / g;
        let Some((power, stated)) = self.cooling() else { return Some((warmest, false)) };
        let cooled = warmest - power / g;
        let known = stated.min(warmest);
        Some(if cooled < known { (known, true) } else { (cooled, false) })
    }

    /// The coolers whose power is stated for a warmer inside than the limit, so that it is not in the capacity.
    pub fn stated_above_limit(&self) -> impl Iterator<Item = (&ClimateDevice, f64, f64)> {
        self.climate.iter().filter_map(|c| c.cooling.filter(|(_, stated)| *stated > self.limit).map(|(power, stated)| (c, power, stated)))
    }

    /// Its capacity, W: what it can lose at its limit; `None` without a UA, or where that is nothing.
    pub fn capacity(&self) -> Option<f64> {
        let power = self.climate.iter().filter_map(|c| c.cooling).filter(|(_, stated)| *stated <= self.limit).map(|c| c.0).sum::<f64>();
        self.conductance().map(|g| g * (self.limit - self.ambient) + power).filter(|c| *c > 0.0)
    }

    /// Whether its limit cannot be held: it is not above the ambient, and no cooling power makes up for that.
    pub fn limit_out_of_reach(&self) -> bool {
        self.limit <= self.ambient && self.capacity().is_none() && (self.ua.is_some() || self.cooling().is_none())
    }

    /// Its load: the heat loss over the capacity, as a share.
    pub fn load(&self) -> Option<f64> {
        self.capacity().map(|c| self.heat_loss / c)
    }

    /// The heating it needs, W; `None` when not heated or without a UA.
    pub fn heater_needed(&self) -> Option<f64> {
        let (min_ambient, min_inside) = self.heater_need?;
        self.ua.as_ref().map(|(ua, _)| (ua * (min_inside - min_ambient)).max(0.0))
    }

    /// The heaters' power together, W.
    pub fn heating(&self) -> f64 {
        self.climate.iter().filter_map(|c| c.heating).sum()
    }

    /// Whether some of its heat rests on the loads whose current is known only: the heat and the inside temperature are at
    /// least these.
    pub fn at_least(&self) -> bool {
        self.sources.iter().any(|s| s.at_least)
    }

    /// How many of its devices have no heat loss typed.
    pub fn no_heat_loss(&self) -> usize {
        self.sources.iter().filter(|s| s.no_heat_loss()).count()
    }

    /// How many of its devices are not placed yet.
    pub fn not_placed(&self) -> usize {
        self.sources.iter().filter(|s| s.placed.is_none()).count()
    }
}

/// The free faces of `e` and their areas, m².
pub fn free_faces(e: &Enclosure) -> Vec<(&'static str, f64)> {
    let m2 = |a: f64, b: f64| a * b / 1.0e6;
    let (w, h, d) = (e.size.width.0, e.size.height.0, e.size.depth.0);
    let inst = e.heat.as_ref().map(|x| x.installation).unwrap_or_default();
    let mut out = vec![("front", m2(w, h)), ("top", m2(w, d))];
    if inst.stand != Stand::Wall {
        out.push(("back", m2(w, h)));
    }
    if inst.stand != Stand::FreeStanding {
        out.push(("bottom", m2(w, d)));
    }
    if inst.left == SideFit::Free {
        out.push(("left", m2(h, d)));
    }
    if inst.right == SideFit::Free {
        out.push(("right", m2(h, d)));
    }
    out
}

/// How device type `ty`'s loss follows its load.
pub fn scaling_of(ty: &DeviceType) -> Scaling {
    match ty {
        DeviceType::PowerSupply(_) => Scaling::Linear,
        DeviceType::Protection(_) | DeviceType::Switching(_) | DeviceType::TerminalStrip(_) => Scaling::Square,
        DeviceType::Sensor(_)
        | DeviceType::Motor(_)
        | DeviceType::Load(_)
        | DeviceType::Indicator(_)
        | DeviceType::Connector(_)
        | DeviceType::PlcNode(_)
        | DeviceType::PlcSlot(_)
        | DeviceType::Busbar(_)
        | DeviceType::General => Scaling::Fixed,
    }
}

/// Device `c`'s load from `b`: the most loaded of the sources it is, current drawn over capacity.
fn load_of(b: &Budget, c: DeviceId) -> Option<f64> {
    b.of_device(c).filter_map(budget::SourceBudget::load).reduce(f64::max)
}

/// A power supply's heat loss from its efficiency at its present load: its output power over η, less it.
fn efficiency_loss(doc: &Document, b: &Budget, c: DeviceId) -> Option<f64> {
    let DeviceType::PowerSupply(ecad_model::objects::devices::PowerSupply::Psu(p)) = &doc.devices().get(&c)?.device_type else { return None };
    let eta = p.efficiency.map(|e| e.0 / 100.0).filter(|e| *e > 0.0 && *e <= 1.0)?;
    let volts = p.output.map(|v| v.volts.0)?;
    let amps = b.of_device(c).map(|s| s.current_drawn).sum::<f64>();
    Some(amps * volts * (1.0 / eta - 1.0))
}

/// The heat budget of enclosure `e`, with the loads of `b`.
pub fn enclosure_budget(doc: &Document, e: EnclosureId, b: &Budget) -> Option<EnclosureBudget> {
    enclosure_budget_of(doc, e, &super::devices_of(doc, e), b)
}

/// [`enclosure_budget`], `devices` being those in it, in their order.
fn enclosure_budget_of<'a>(doc: &Document, e: EnclosureId, devices: impl IntoIterator<Item = &'a DeviceId>, b: &Budget) -> Option<EnclosureBudget> {
    let enc = doc.enclosures().get(&e)?;
    let faces = free_faces(enc);
    let area = faces.iter().map(|f| f.1).sum::<f64>();
    let heat = enc.heat.as_ref().map(|h| h.usable()).unwrap_or_default();
    let ua = match &heat.transfer {
        Some(HeatTransfer::Typed(w)) => Some((*w, UaFrom::Typed)),
        Some(HeatTransfer::Entry(id)) => crate::styles::heattransfer::coefficient(doc, id)
            .map(|k| (k * area, UaFrom::Entry { name: crate::styles::heattransfer::shown(doc, id).0, k })),
        None => None,
    };
    let (default_ambient, default_limit) = crate::defaults::power::heat_defaults(doc);
    let other_loads: Vec<(String, f64)> =
        heat.other_loads.iter().map(|l| (l.what.as_ref().map(ToString::to_string).unwrap_or_default(), l.heat_loss.0)).collect();
    let mut out = EnclosureBudget {
        enclosure: e,
        area,
        faces,
        ua,
        climate: Vec::new(),
        sources: Vec::new(),
        heat_loss: other_loads.iter().map(|l| l.1).sum(),
        other_loads,
        ambient: heat.ambient.map_or(default_ambient, |c| c.0),
        limit: heat.inside_limit.map_or(default_limit, |c| c.0),
        has_heat_data: enc.heat.is_some(),
        heater_need: heat.heater.map(|h| (h.min_ambient.0, h.min_inside.0)),
    };
    for (c, d) in devices.into_iter().filter_map(|c| Some((c, doc.devices().get(c)?))) {
        out.climate.extend(d.datasheet.power.usable().climate.map(|is| ClimateDevice::of(*c, is, out.ambient)));
        let scaling = scaling_of(&d.device_type);
        let load = load_of(b, *c);
        let loss = d.datasheet.power.usable().heat_loss.map(|w| w.0);
        let (heat, from_efficiency) = match (loss, scaling) {
            (Some(l), Scaling::Fixed) => (l, false),
            (Some(l), Scaling::Linear) => (l * load.unwrap_or(1.0), false),
            (Some(l), Scaling::Square) => (l * load.map_or(1.0, |x| x * x), false),
            (None, _) => efficiency_loss(doc, b, *c).map_or((0.0, false), |w| (w, true)),
        };
        let by_load = from_efficiency || (loss.is_some() && scaling != Scaling::Fixed && load.is_some());
        let at_least = by_load && b.of_device(*c).any(|s| s.partial);
        let placed = super::footprint_of(doc, *c).map(|f| f.place.face);
        out.heat_loss += heat;
        out.sources.push(HeatSource { device: *c, placed, rated_heat_loss: loss, load, scaling, heat_loss: heat, from_efficiency, at_least });
    }
    // Named in the order of their tags.
    out.climate.sort_by_cached_key(|c| crate::devices::tags::tag_words(doc, c.device));
    Some(out)
}

/// The temperature inside each enclosure whose own is known, by its location, to 0.1 °C as it is shown: with the sums `b` of
/// Power ▸ Current before derating, by which it is at least that warm.
pub(crate) fn inside_by_location(doc: &Document, b: &Budget) -> BTreeMap<LocationId, f64> {
    Temperatures::of(doc, b).inside
}

/// The temperatures inside kept, with the devices of each enclosure, so that a change reads the enclosures it reaches.
///
/// The heat of an enclosure is added up again from its own devices: taken by the difference, what is left of one that went
/// would not be to the last digit what a sum from scratch gives.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Temperatures {
    /// The enclosures by their locations.
    at: BTreeMap<LocationId, BTreeSet<EnclosureId>>,
    /// The devices in each.
    devices: BTreeMap<EnclosureId, BTreeSet<DeviceId>>,
    enclosure_of: BTreeMap<DeviceId, EnclosureId>,
    /// The temperature typed for each location, the highest of its location boxes.
    typed: BTreeMap<String, f64>,
    /// The temperature worked out for each enclosure with a UA.
    worked_out: BTreeMap<EnclosureId, budget::Inside>,
    /// That of the enclosure at each location, to 0.1 °C.
    pub(crate) inside: BTreeMap<LocationId, f64>,
}

/// The enclosures a change reached.
#[derive(Debug, Default)]
pub(crate) struct Followed {
    /// Those with heat conditions whose heat was added up again.
    pub(crate) read: BTreeSet<EnclosureId>,
    /// Of these, those with another temperature inside.
    pub(crate) other: BTreeSet<EnclosureId>,
}

impl Temperatures {
    /// Those of `doc`, with the sums `b` before derating.
    pub(crate) fn of(doc: &Document, b: &Budget) -> Temperatures {
        let mut out = Temperatures::default();
        for x in crate::circuits::circuit::box_temps(doc).into_values() {
            if let crate::circuits::circuit::Temp::Read(t) = x.temp {
                out.typed.entry(x.location).and_modify(|most| *most = most.max(t)).or_insert(t);
            }
        }
        if doc.enclosures().is_empty() {
            return out;
        }
        for (id, e) in doc.enclosures() {
            out.at.entry(e.location).or_default().insert(*id);
        }
        for c in doc.devices().keys() {
            #[cfg(feature = "test-counts")]
            crate::dev::count(crate::dev::Counted::Device);
            out.place(doc, *c);
        }
        for l in out.at.keys().copied().collect::<Vec<_>>() {
            out.read(doc, b, l, &mut Followed::default());
        }
        out
    }

    /// Follow the devices `at`, which came, went or may be somewhere else, and `loaded`, which may have another load or other
    /// values.
    pub(crate) fn follow(&mut self, doc: &Document, b: &Budget, at: &BTreeSet<DeviceId>, loaded: &BTreeSet<DeviceId>) -> Followed {
        let mut out = Followed::default();
        if self.at.is_empty() {
            return out;
        }
        let mut again: BTreeSet<EnclosureId> = BTreeSet::new();
        for c in at {
            let was = self.enclosure_of.remove(c);
            if let Some(devices) = was.and_then(|e| self.devices.get_mut(&e)) {
                devices.remove(c);
                if devices.is_empty() {
                    was.iter().for_each(|e| drop(self.devices.remove(e)));
                }
            }
            self.place(doc, *c);
            again.extend(was);
        }
        again.extend(at.iter().chain(loaded).filter_map(|c| self.enclosure_of.get(c)));
        let locations: BTreeSet<LocationId> = again.iter().filter_map(|e| Some(doc.enclosures().get(e)?.location)).collect();
        locations.iter().for_each(|l| self.read(doc, b, *l, &mut out));
        out
    }

    /// The locations from `l` up to the one whose enclosure holds what is there, as [`super::way_to_enclosure`] has them.
    fn way(&self, doc: &Document, l: LocationId) -> Vec<LocationId> {
        super::way_up(doc, l, |x| self.at.contains_key(&x))
    }

    /// Put device `c` in the enclosure it is in: its location's, else the nearest one's above ([`super::enclosure_of`]).
    fn place(&mut self, doc: &Document, c: DeviceId) {
        if doc.devices().get(&c).is_none_or(|d| d.device_type.is_collection()) {
            return;
        }
        let way = crate::locations::location_id(doc, c).map(|l| self.way(doc, l)).unwrap_or_default();
        if let Some(e) = way.last().and_then(|l| self.at.get(l)?.first()).copied() {
            self.devices.entry(e).or_default().insert(c);
            self.enclosure_of.insert(c, e);
        }
    }

    /// The heat budget of enclosure `e`, with the loads of `b`; none when it has no heat conditions of its own.
    pub(crate) fn budget(&self, doc: &Document, b: &Budget, e: EnclosureId) -> Option<EnclosureBudget> {
        doc.enclosures().get(&e)?.heat.as_ref()?;
        let none = BTreeSet::new();
        let devices = self.devices.get(&e).unwrap_or(&none);
        #[cfg(feature = "test-counts")]
        devices.iter().for_each(|_| crate::dev::count(crate::dev::Counted::Enclosed));
        enclosure_budget_of(doc, e, devices, b)
    }

    /// The temperature inside the enclosure at `l` again.
    fn read(&mut self, doc: &Document, b: &Budget, l: LocationId, out: &mut Followed) {
        let mut inside = None;
        for e in self.at.get(&l).cloned().unwrap_or_default() {
            let Some(heat) = self.budget(doc, b, e) else { continue };
            out.read.insert(e);
            let now = heat.inside().map(|celsius| budget::Inside { celsius, at_least: heat.at_least() });
            inside = now.or(inside);
            let was = match now {
                Some(now) => self.worked_out.insert(e, now),
                None => self.worked_out.remove(&e),
            };
            if was != now {
                out.other.insert(e);
            }
        }
        match inside {
            Some(t) => drop(self.inside.insert(l, shown(t.celsius))),
            None => drop(self.inside.remove(&l)),
        }
    }

    /// The temperature around device `c`, when its datasheet has a derating to take at it: the one typed for its location,
    /// else for the nearest location above it in the same enclosure, else the one worked out for that enclosure.
    pub(crate) fn around(&self, doc: &Document, c: DeviceId) -> Option<budget::Inside> {
        has_derating(doc, c).then_some(())?;
        let l = crate::locations::location_id(doc, c)?;
        let way = self.way(doc, l);
        let typed = std::iter::once(&l).chain(&way).find_map(|l| self.typed.get(&l.hex()));
        let worked_out = || self.at.get(way.last()?)?.iter().rev().find_map(|e| self.worked_out.get(e)).copied();
        typed.map(|t| budget::Inside { celsius: *t, at_least: false }).or_else(worked_out)
    }

    /// The enclosure device `c` is in.
    pub(crate) fn enclosure_of(&self, c: DeviceId) -> Option<EnclosureId> {
        self.enclosure_of.get(&c).copied()
    }

    /// The devices in enclosure `e`, on its panel or not, as [`super::devices_of`] finds them; none for one with no device.
    pub(crate) fn devices_in(&self, e: EnclosureId) -> Option<&BTreeSet<DeviceId>> {
        self.devices.get(&e)
    }

    /// The devices in enclosure `e` whose datasheet has a derating.
    pub(crate) fn derated_in<'a>(&'a self, doc: &'a Document, e: EnclosureId) -> impl Iterator<Item = DeviceId> + 'a {
        self.devices.get(&e).into_iter().flatten().copied().filter(|c| has_derating(doc, *c))
    }
}

fn has_derating(doc: &Document, c: DeviceId) -> bool {
    doc.devices().get(&c).is_some_and(|d| d.datasheet.power.usable().derating.is_some())
}

/// A temperature to 0.1 °C, as it is shown.
pub(crate) fn shown(celsius: f64) -> f64 {
    (celsius * 10.0).round() / 10.0
}

/// Every enclosure's heat budget, in location order, with the loads of Power ▸ Current.
pub fn budgets(doc: &Document) -> Vec<EnclosureBudget> {
    if doc.enclosures().is_empty() {
        return Vec::new();
    }
    let tree = crate::circuits::load_tree::tree(doc);
    let opts = budget::Options { diversity: true, all_start: crate::defaults::power::all_start(doc) };
    budgets_with(doc, &budget::budget(doc, &tree, opts, &|_| None))
}

/// Every enclosure's heat budget, in location order, with the sums `b` of Power ▸ Current (diversity on,
/// the project's starts rule).
pub fn budgets_with(doc: &Document, b: &budget::Budget) -> Vec<EnclosureBudget> {
    if doc.enclosures().is_empty() {
        return Vec::new();
    }
    let mut out: Vec<EnclosureBudget> = super::enclosures(doc).filter_map(|(e, _)| enclosure_budget(doc, e, b)).collect();
    let locations = designations::entries(doc, Aspect::Location);
    let order = |x: &EnclosureBudget| {
        let loc = doc.enclosures().get(&x.enclosure).map(|e| e.location.hex());
        locations.iter().position(|l| Some(&l.key) == loc.as_ref()).unwrap_or(usize::MAX)
    };
    out.sort_by_key(order);
    out
}
