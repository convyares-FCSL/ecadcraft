//! The supply a volt drop uses. A cable's: each of its own `rating.voltage` and `rating.system`
//! when typed, else what its cores' potentials give, else the project's defaults. A single wire's: what its
//! potential gives, and on a three-phase supply what its loads are connected to; never a default.
//!
//! # Semantics
//! - The cores' potentials are the potentials of their nets, read in the potentials table. A line
//!   potential is one whose kind is line, or one with no kind and a supply typed. Line potentials
//!   with no supply typed give nothing.
//! - When every line potential among the cores has the same supply: three or more of a three-phase
//!   supply give `ac3` at its line-to-line voltage; one of a three-phase supply with a return core
//!   (a neutral) gives `ac1` at its line-to-neutral voltage, and none when that voltage is not
//!   typed (no volt drop then); a single-phase supply gives `ac1` at its voltage, a DC supply `dc`
//!   at its voltage. Two lines of a three-phase supply, or one with no neutral core, give nothing.
//! - Line potentials on different supplies give nothing and are reported (`rating-supply-mixed`).
//! - A wire on one line of a three-phase supply does not say whether three lines or a line and the
//!   neutral feed its loads. The loads past it do ([`super::load::NetLoads::supplies`]): the same rules, read
//!   from the potentials each load is connected to. Loads that differ, or that do not say, give nothing.
//!
//! Excludes: the volt drop itself ([`super::circuit`]) and the potentials' own checks
//! ([`super::power_checks`]).

use ecad_model::connectivity::supply::Supply;
use ecad_model::connectivity::wiring::{PotentialKind, net_potential};
use ecad_model::{CableId, Document, NetKey, WireId};

use super::circuit::NoDrop;
use super::load::NetLoads;

/// Where a cable's supply voltage came from.
#[derive(Debug, Clone, PartialEq)]
pub enum SupplyFrom {
    /// The cable's own `rating.voltage`.
    SetHere,
    /// Its cores' potentials: `L1–L3`, `24V`.
    Potentials(String),
    /// The project's default (`project default`, `project`, `standard`).
    Default(&'static str),
}

impl SupplyFrom {
    /// `set here`, `from L1–L3`, `project default`.
    pub fn words(&self) -> String {
        match self {
            SupplyFrom::SetHere => "set here".into(),
            SupplyFrom::Potentials(n) => format!("from {n}"),
            SupplyFrom::Default(w) => (*w).to_string(),
        }
    }
}

/// A supply as potentials give it: its voltage (none: one line of a three-phase supply whose line-to-neutral
/// voltage is not typed), its system word, and the potentials' names (`L1–L3`).
pub(crate) type Given = (Option<f64>, &'static str, String);

/// What a cable's cores' potentials say about its supply.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Cores {
    /// The supply they give.
    pub(crate) given: Option<Given>,
    /// The line potentials and their supplies when they differ, in the table's order.
    pub(crate) mixed: Vec<(String, Supply)>,
    /// The supply as typed, for the words of a missing line-to-neutral voltage.
    pub(crate) supply: Option<Supply>,
}

impl Cores {
    /// What the cores give, unless the cable has its own system or voltage: then both come from the
    /// cable or the project, never one from the cable and the other from the cores.
    pub(crate) fn given_here(&self, inp: &ecad_model::objects::wire::CircuitInputs) -> Option<&Given> {
        if inp.system.is_some() || inp.voltage.is_some() { None } else { self.given.as_ref() }
    }
}

/// What the potentials of cable `k`'s cores give.
pub(crate) fn of_cores(doc: &Document, k: CableId) -> Cores {
    let Some(cable) = doc.cables().get(&k) else { return Cores::default() };
    let conn = doc.connectivity();
    of_nets(doc, cable.cores.iter().filter_map(|m| m.wire()).filter_map(|c| conn.net_of_conductor(c)))
}

/// The supply wire `c`'s volt drop uses, or why there is none; `loads` gives what the loads past its net are
/// connected to.
pub(crate) fn of_wire(doc: &Document, c: WireId, loads: &NetLoads) -> Result<Given, NoDrop> {
    let conn = doc.connectivity();
    let n = conn.net_of_conductor(c).ok_or(NoDrop::Potential)?;
    let name = conn.net(n).and_then(|net| net_potential(doc, net).name).ok_or(NoDrop::Potential)?;
    let row = doc.settings().wiring.potential(&name);
    match row.and_then(|p| p.kind) {
        Some(PotentialKind::Return) => return Err(NoDrop::Return),
        Some(PotentialKind::Earth) => return Err(NoDrop::Earth),
        Some(PotentialKind::Line) | None => {}
    }
    let given = match row.and_then(|p| p.supply).ok_or(NoDrop::Supply)? {
        Supply::Ac3 { .. } => match loads.supplies(n) {
            [Some(one)] => one.clone(),
            _ => return Err(NoDrop::Phases),
        },
        Supply::Ac1 { .. } | Supply::Dc { .. } => of_nets(doc, [n]).given.ok_or(NoDrop::Supply)?,
    };
    if given.0.is_none() { Err(NoDrop::NeutralVoltage) } else { Ok(given) }
}

/// Whether net `n` is on a return potential (`N`, `0V`).
pub(crate) fn is_return(doc: &Document, n: NetKey) -> bool {
    let name = doc.connectivity().net(n).and_then(|net| net_potential(doc, net).name);
    name.as_deref().and_then(|p| doc.settings().wiring.potential(p)).and_then(|p| p.kind) == Some(PotentialKind::Return)
}

/// What the potentials of `nets` give together.
pub(crate) fn of_nets(doc: &Document, nets: impl IntoIterator<Item = NetKey>) -> Cores {
    let conn = doc.connectivity();
    let mut names: Vec<String> = Vec::new();
    for n in nets {
        let Some(net) = conn.net(n) else { continue };
        if let Some(n) = net_potential(doc, net).name
            && !names.iter().any(|x| x.eq_ignore_ascii_case(&n))
        {
            names.push(n);
        }
    }
    let table = &doc.settings().wiring.potentials;
    let rows: Vec<_> = table.iter().filter(|p| names.iter().any(|n| n.eq_ignore_ascii_case(p.name.as_str()))).collect();
    let neutral = rows.iter().any(|p| p.kind == Some(PotentialKind::Return));
    let lines: Vec<(String, Supply)> = rows
        .iter()
        .filter(|p| match p.kind {
            Some(PotentialKind::Line) => true,
            None => p.supply.is_some(),
            Some(PotentialKind::Return | PotentialKind::Earth) => false,
        })
        .filter_map(|p| p.supply.map(|s| (p.name.to_string(), s)))
        .collect();
    let mut supplies: Vec<Supply> = Vec::new();
    for (_, s) in &lines {
        if !supplies.contains(s) {
            supplies.push(*s);
        }
    }
    if supplies.len() > 1 {
        return Cores { given: None, mixed: lines, supply: None };
    }
    let (Some(s), Some((first, _)), Some((last, _))) = (supplies.first().copied(), lines.first(), lines.last()) else { return Cores::default() };
    let words = if lines.len() == 1 { first.clone() } else { format!("{first}\u{2013}{last}") };
    let n = lines.len();
    let given = match s {
        Supply::Ac3 { line_to_line, .. } if n >= 3 => Some((Some(line_to_line.0), "ac3", words)),
        Supply::Ac3 { line_to_neutral, .. } if n == 1 && neutral => Some((line_to_neutral.map(|v| v.0), "ac1", words)),
        Supply::Ac3 { .. } => None,
        Supply::Ac1 { line_to_neutral, .. } => Some((Some(line_to_neutral.0), "ac1", words)),
        Supply::Dc { nominal } => Some((Some(nominal.0), "dc", words)),
    };
    Cores { given, mixed: Vec::new(), supply: Some(s) }
}

/// The mixed potentials in words: `L1 (400/230 V 3~), 24V (24 V DC)`.
pub(crate) fn mixed_words(mixed: &[(String, Supply)]) -> String {
    mixed.iter().map(|(n, s)| format!("{n} ({s})")).collect::<Vec<String>>().join(", ")
}

/// A supply in words from its voltage and system word: `400 V 3~`, `230 V 1~`, `24 V DC`.
pub fn supply_words(volts: f64, system: &str) -> String {
    let v = crate::devices::ratings::dataset::fmt_num(volts);
    match system {
        "ac3" => format!("{v} V 3~"),
        "dc" => format!("{v} V DC"),
        _ => format!("{v} V 1~"),
    }
}
