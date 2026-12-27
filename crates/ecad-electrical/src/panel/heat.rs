//! Power ▸ Heat: the heat loss of each enclosure's devices against the enclosure's capacity, worked
//! from first principles on values the user typed.
//!
//! # Semantics
//! - **Free surface** `A` (m²): every face of the outer size, less the back when on a wall, less the
//!   floor when free-standing, less each side against a neighbour or a wall. Faces count whole.
//! - **UA** (W/K): the typed W/K, else the chosen heat-transfer entry's W/m²K × `A`; none without either.
//! - A **fan** removes `1.2 kg/m³ × 1005 J/(kg·K) × airflow / 3600` W/K (about 0.335 W/K per m³/h):
//!   constants of air near 20 °C, not a standard's values. `G = UA + Σ fans`.
//! - **Heat loss** `P` of an enclosure is the sum over every device in the enclosure ([`super::devices_of`]), placed or not. A
//!   device's heat is its datasheet heat loss scaled by how loaded it is: **linear** for power
//!   supplies and transformers (`loss × load`), **square** for protective devices, switching devices and
//!   terminal strips (`loss × load²`), **fixed** for every other device. The load is a source's current
//!   drawn over its capacity from Power ▸ Current; where no load is known the rated heat loss counts. A
//!   power supply with no heat loss and an efficiency gives `P_out × (1/η − 1)`, its output power at
//!   its present load. A device with neither gives 0 W and is counted as having no heat loss typed. The load may be that of the
//!   loads whose current is known only: the heat is then at least that ([`HeatSource::at_least`]).
//!   What the person typed as **other loads** of the enclosure is added whole.
//! - **Inside** `T = T_ambient + P / G`; **capacity**, what it can lose, `G × (T_limit − T_ambient)`; a limit not above the
//!   ambient has no budget. **Heater needed** `UA × (T_min_inside − T_min_ambient)`, the worst case
//!   with devices and fans off. The temperatures are the enclosure's own, else the project's `power`
//!   defaults. The result is the mean air temperature, not the top of the cabinet.
//!
//! - The panel wires in it are rated at that temperature where it is above the one typed ([`crate::circuits::circuit`]).
//!
//! This module computes; it stores nothing and changes nothing.

use std::collections::BTreeMap;

use ecad_model::objects::panel::{Enclosure, Face};
use ecad_model::objects::power::{Climate, HeatTransfer, SideFit, Stand};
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

/// An enclosure's heat budget.
#[derive(Debug, Clone, PartialEq)]
pub struct EnclosureBudget {
    pub enclosure: EnclosureId,
    /// Its free surface, m², and the faces counted with their m².
    pub area: f64,
    pub faces: Vec<(&'static str, f64)>,
    /// What its surface loses per kelvin, W/K, and from where.
    pub ua: Option<(f64, UaFrom)>,
    /// Each fan's device, airflow (m³/h) and what it removes (W/K).
    pub fans: Vec<(DeviceId, f64, f64)>,
    /// Each heater's device and power, W.
    pub heaters: Vec<(DeviceId, f64)>,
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
    /// What it loses per kelvin with its fans, W/K; `None` without a UA.
    pub fn conductance(&self) -> Option<f64> {
        self.ua.as_ref().map(|(ua, _)| ua + self.fans.iter().map(|f| f.2).sum::<f64>())
    }

    /// Its inside temperature, °C; `None` without a UA.
    pub fn inside(&self) -> Option<f64> {
        self.conductance().filter(|g| *g > 0.0).map(|g| self.ambient + self.heat_loss / g)
    }

    /// Its capacity, W: what it can lose at its limit; `None` without a UA or with a limit not above its ambient.
    pub fn capacity(&self) -> Option<f64> {
        let rise = self.limit - self.ambient;
        self.conductance().filter(|_| rise > 0.0).map(|g| g * rise)
    }

    /// Its load: the heat loss over the capacity, as a share.
    pub fn load(&self) -> Option<f64> {
        self.capacity().filter(|c| *c > 0.0).map(|c| self.heat_loss / c)
    }

    /// The heating it needs, W; `None` when not heated or without a UA.
    pub fn heater_needed(&self) -> Option<f64> {
        let (min_ambient, min_inside) = self.heater_need?;
        self.ua.as_ref().map(|(ua, _)| (ua * (min_inside - min_ambient)).max(0.0))
    }

    /// The heaters' power together, W.
    pub fn heating(&self) -> f64 {
        self.heaters.iter().map(|h| h.1).sum()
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
    b.sources.iter().filter(|(k, _)| k.device == c).filter_map(|(_, s)| s.load()).reduce(f64::max)
}

/// A power supply's heat loss from its efficiency at its present load: its output power over η, less it.
fn efficiency_loss(doc: &Document, b: &Budget, c: DeviceId) -> Option<f64> {
    let DeviceType::PowerSupply(ecad_model::objects::devices::PowerSupply::Psu(p)) = &doc.devices().get(&c)?.device_type else { return None };
    let eta = p.efficiency.map(|e| e.0 / 100.0).filter(|e| *e > 0.0 && *e <= 1.0)?;
    let volts = p.output.map(|v| v.volts.0)?;
    let amps = b.sources.iter().filter(|(k, _)| k.device == c).map(|(_, s)| s.current_drawn).sum::<f64>();
    Some(amps * volts * (1.0 / eta - 1.0))
}

/// The heat budget of enclosure `e`, with the loads of `b`.
pub fn enclosure_budget(doc: &Document, e: EnclosureId, b: &Budget) -> Option<EnclosureBudget> {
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
        fans: Vec::new(),
        heaters: Vec::new(),
        sources: Vec::new(),
        heat_loss: other_loads.iter().map(|l| l.1).sum(),
        other_loads,
        ambient: heat.ambient.map_or(default_ambient, |c| c.0),
        limit: heat.inside_limit.map_or(default_limit, |c| c.0),
        has_heat_data: enc.heat.is_some(),
        heater_need: heat.heater.map(|h| (h.min_ambient.0, h.min_inside.0)),
    };
    let devices = super::devices_of(doc, e);
    for (c, d) in devices.iter().filter_map(|c| Some((c, doc.devices().get(c)?))) {
        match d.datasheet.power.usable().climate {
            Some(Climate::Fan { airflow }) => out.fans.push((*c, airflow, airflow * FAN_W_PER_K_PER_M3H)),
            Some(Climate::Heater { power }) => out.heaters.push((*c, power.0)),
            None => {}
        }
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
        let at_least = by_load && b.sources.iter().any(|(k, s)| k.device == *c && s.partial);
        let placed = super::footprint_of(doc, *c).map(|f| f.place.face);
        out.heat_loss += heat;
        out.sources.push(HeatSource { device: *c, placed, rated_heat_loss: loss, load, scaling, heat_loss: heat, from_efficiency, at_least });
    }
    Some(out)
}

/// The temperature inside each enclosure whose own is known, by its location, to 0.1 °C as it is shown: with the sums `b` of
/// Power ▸ Current before derating, by which it is at least that warm.
pub(crate) fn inside_by_location(doc: &Document, b: &Budget) -> BTreeMap<LocationId, f64> {
    let known = doc.enclosures().iter().filter(|(_, e)| e.heat.as_ref().is_some_and(|h| h.transfer.is_some()));
    known.filter_map(|(id, e)| Some((e.location, shown(enclosure_budget(doc, *id, b)?.inside()?)))).collect()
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
