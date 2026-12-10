//! The supply a cable's volt drop uses: each of the cable's own `rating.voltage` and `rating.system`
//! when typed, else what its cores' potentials give, else the project's defaults.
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
//!
//! Excludes: the volt drop itself ([`super::circuit`]) and the potentials' own checks
//! ([`super::power_checks`]).

use ecad_model::connectivity::supply::Supply;
use ecad_model::connectivity::wiring::{PotentialKind, net_potential};
use ecad_model::{CableId, Document};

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

/// What a cable's cores' potentials say about its supply.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Cores {
    /// The supply they give: its voltage (none: one line of a three-phase supply whose
    /// line-to-neutral voltage is not typed), its system word, and the potentials' names (`L1–L3`).
    pub(crate) given: Option<(Option<f64>, &'static str, String)>,
    /// The line potentials and their supplies when they differ, in the table's order.
    pub(crate) mixed: Vec<(String, Supply)>,
    /// The supply as typed, for the words of a missing line-to-neutral voltage.
    pub(crate) supply: Option<Supply>,
}

impl Cores {
    /// What the cores give, unless the cable has its own system or voltage: then both come from the
    /// cable or the project, never one from the cable and the other from the cores.
    pub(crate) fn given_here(&self, inp: &ecad_model::objects::wire::CircuitInputs) -> Option<&(Option<f64>, &'static str, String)> {
        if inp.system.is_some() || inp.voltage.is_some() { None } else { self.given.as_ref() }
    }
}

/// What the potentials of cable `k`'s cores give.
pub(crate) fn of_cores(doc: &Document, k: CableId) -> Cores {
    let Some(cable) = doc.cables().get(&k) else { return Cores::default() };
    let conn = doc.connectivity();
    let mut names: Vec<String> = Vec::new();
    for c in cable.cores.iter().filter_map(|m| m.wire()) {
        let Some(net) = conn.net_of_conductor(c).and_then(|n| conn.net(n)) else { continue };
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

/// The mixed potentials in words: `L1 (400/230 V 3~) and 24V (24 V DC)`.
pub(crate) fn mixed_words(mixed: &[(String, Supply)]) -> String {
    let parts: Vec<String> = mixed.iter().map(|(n, s)| format!("{n} ({s})")).collect();
    match parts.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        Some((last, _)) => last.clone(),
        None => String::new(),
    }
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
