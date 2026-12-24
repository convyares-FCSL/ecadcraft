//! The project's incoming supply: what the mains potentials of the potentials table are fed with, picked from the
//! usual ones (`defaults/supplies.toml`) or typed.
//!
//! # Semantics
//! - It is the default `wiring.incoming_supply` ([`INCOMING_SUPPLY`]): the project's own, else its standard's, else none.
//!   ECAD ships none chosen.
//! - A row follows it when the row says so (`PotentialDef::follows_incoming`), never because the voltages are the same:
//!   a voltage typed in a row is the row's own.
//! - Whenever an edit changes it, the rows that follow it change in the same transaction ([`follow`]), and the mains
//!   potentials ([`MAINS`]) with no supply start following it. A row with a supply of its own keeps it. With none chosen
//!   any more, the rows that follow it have none, and follow the next one chosen.
//! - An earth ([`is_earth`]) is at 0 V: it is never given the supply and never follows it. What is typed on it is kept.
//!
//! Excludes: reading the typed text ([`crate::devices::supply::read`]), and what a supply means for a wire
//! ([`crate::circuits::supply`]).

use std::sync::OnceLock;

use ecad_model::connectivity::supply::Supply;
use ecad_model::connectivity::wiring::{PotentialKind, PotentialName};
use ecad_model::geometry::units::{Hertz, Volts};
use ecad_model::registry::{Scope, Source};
use ecad_model::{Document, Op};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::defaults::wires::INCOMING_SUPPLY;
use crate::error::CmdError;

/// The protective earth that is the neutral too (IEC 60445): on the supply as a neutral is.
const PEN: &str = "PEN";

/// The names the lines and neutral of an incoming supply have (IEC 60445).
const MAINS: &[&str] = &["L", "L1", "L2", "L3", "N", PEN];

/// The word no incoming supply is stored as.
pub const NONE: &str = "none";

const DATA: &str = include_str!("../../defaults/supplies.toml");

/// One supply of the data (see the file's own description).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Usual {
    line_to_line: Option<f64>,
    line_to_neutral: f64,
    phases: u8,
    frequency: f64,
    source: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    supply: Vec<Usual>,
}

impl Usual {
    /// The supply it describes; none for phases and voltages that do not go together.
    fn supply(&self) -> Option<Supply> {
        let (line_to_neutral, frequency) = (Volts(self.line_to_neutral), Some(Hertz(self.frequency)));
        match (self.phases, self.line_to_line) {
            (3, Some(v)) => Some(Supply::Ac3 { line_to_line: Volts(v), line_to_neutral: Some(line_to_neutral), frequency }),
            (1, v) => Some(Supply::Ac1 { line_to_neutral, line_to_line: v.map(Volts), frequency }),
            _ => None,
        }
    }
}

/// A usual supply, as it is offered.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct UsualSupply {
    /// As `setdefault` takes it: `400/230 V 3~ 50 Hz`.
    pub supply: String,
    /// Where its values are published.
    pub source: String,
}

/// The usual supplies, in the file's order.
fn usual() -> &'static [UsualSupply] {
    static READ: OnceLock<Vec<UsualSupply>> = OnceLock::new();
    // A damaged built-in file offers none; `usual_supplies_data_reads` keeps it from shipping.
    READ.get_or_init(|| {
        let file = toml::from_str::<File>(DATA).unwrap_or_default();
        file.supply.iter().filter_map(|u| Some(UsualSupply { supply: u.supply()?.to_string(), source: u.source.clone() })).collect()
    })
}

/// A typed incoming supply: `none` is no supply.
///
/// # Errors
/// What is missing or does not read, in words.
pub(crate) fn read(text: &str) -> Result<Option<Supply>, CmdError> {
    if text.trim().eq_ignore_ascii_case(NONE) { Ok(None) } else { crate::devices::supply::read(text).map(Some) }
}

/// The text a typed incoming supply is stored as.
///
/// # Errors
/// As [`read`].
pub(crate) fn stored(text: &str) -> Result<String, CmdError> {
    Ok(read(text)?.map_or_else(|| NONE.to_string(), |s| s.to_string()))
}

/// The project's incoming supply, and the level that says so.
pub(crate) fn chosen(doc: &Document) -> (Option<Supply>, Source) {
    let r = ecad_model::registry::resolve(doc, &INCOMING_SUPPLY, Scope::project());
    (read(&r.text()).ok().flatten(), r.from)
}

/// Whether the potential named `name` of `kind` is an earth that carries no load current: every one but the [`PEN`].
pub fn is_earth(name: &PotentialName, kind: Option<PotentialKind>) -> bool {
    kind == Some(PotentialKind::Earth) && !name.as_str().eq_ignore_ascii_case(PEN)
}

/// The supply of a row given as following the incoming supply `incoming`, `typed` being the supply given with it.
///
/// # Errors
/// An earth, or a typed supply that is another one, in words.
pub(crate) fn followed(
    name: &PotentialName, kind: Option<PotentialKind>, typed: Option<Supply>, incoming: Option<Supply>,
) -> Result<Option<Supply>, CmdError> {
    if is_earth(name, kind) {
        return Err(CmdError::refused(format!("{name} is an earth, at 0 V: it does not follow the incoming supply.")));
    }
    if typed.is_some() && typed != incoming {
        return Err(CmdError::refused(format!(
            "{name} is given a supply and `follows_incoming`: leave `supply` out to follow the incoming supply, or `follows_incoming` for one of its own."
        )));
    }
    Ok(incoming)
}

/// Adds to `ops` what the potentials that follow the incoming supply take from it, when `ops` change it.
///
/// # Errors
/// An op of `ops` that does not apply to `doc`.
pub(crate) fn follow(doc: &Document, ops: &mut Vec<Op>) -> Result<(), CmdError> {
    let mut then = doc.clone();
    for op in ops.iter() {
        op.apply(&mut then)?;
    }
    let (was, now) = (chosen(doc).0, chosen(&then).0);
    if was == now {
        return Ok(());
    }
    let before = then.settings().clone();
    let mut after = before.clone();
    for p in &mut after.wiring.potentials {
        let mains = MAINS.iter().any(|m| m.eq_ignore_ascii_case(p.name.as_str()));
        if !is_earth(&p.name, p.kind) && (p.follows_incoming || (mains && p.supply.is_none())) {
            p.follows_incoming = true;
            p.supply = now;
        }
    }
    if after != before {
        ops.push(Op::SetProjectSettings { before, after });
    }
    Ok(())
}

/// The incoming supply as `wiresettings` shows it.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Default)]
pub struct IncomingSetting {
    /// The supply (none: not chosen).
    pub supply: Option<Supply>,
    /// Whether it is the standard's rather than the project's own.
    pub from_standard: bool,
    /// The potentials that follow it, in the table's order; any other with a supply has its own.
    pub followed_by: Vec<PotentialName>,
    /// The usual ones to pick from; any other can be typed.
    pub usual: Vec<UsualSupply>,
}

/// The project's incoming supply as `wiresettings` shows it.
pub(crate) fn setting(doc: &Document) -> IncomingSetting {
    let (supply, from) = chosen(doc);
    let rows = doc.settings().wiring.potentials.iter();
    IncomingSetting {
        supply,
        from_standard: supply.is_some() && from == Source::Standard,
        followed_by: rows.filter(|p| supply.is_some() && p.follows_incoming).map(|p| p.name.clone()).collect(),
        usual: usual().to_vec(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usual_supplies_data_reads() {
        let file: File = toml::from_str(DATA).unwrap();
        assert!(!file.supply.is_empty());
        for u in &file.supply {
            let s = u.supply().unwrap_or_else(|| panic!("{u:?}: its phases and voltages do not go together"));
            assert_eq!(s.problem(), None, "{s}");
            assert_eq!(read(&s.to_string()).ok().flatten(), Some(s), "{s} reads back");
            assert!(!u.source.trim().is_empty(), "{s} names its source");
        }
    }
}
