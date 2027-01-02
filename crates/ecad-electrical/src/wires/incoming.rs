//! The project's incoming supply: what the mains potentials of the potentials table are fed with, picked from the
//! usual ones (`library/iso/supplies.csv`) or typed.
//!
//! # Semantics
//! - It is the default `wiring.incoming_supply` ([`INCOMING_SUPPLY`]): the project's own, else its standard's, else none.
//!   ECAD ships none chosen.
//! - A row follows it when the row says so (`PotentialDef::follows_incoming`), never because the voltages are the same:
//!   a voltage typed in a row is the row's own.
//! - Whenever an edit changes it, the rows that follow it change in the same transaction ([`follow`]), and the mains
//!   potentials ([`mains`]) with no supply start following it. A row with a supply of its own keeps it. With none chosen
//!   any more, the rows that follow it have none, and follow the next one chosen.
//! - What it is **protected at** is a default of its own ([`INCOMING_PROTECTED_AT`]), blank until typed: the rating of the
//!   protective device ahead of it, which is on no page. Wires and cables from it, up to the first protective device drawn,
//!   are sized for that in full ([`protected`]). A potential with a supply of its own has its own
//!   (`PotentialDef::protected_at`).
//! - An earth is at 0 V: it is never given the supply and never follows it. What is typed on it is kept. A PEN is
//!   the neutral too ([`PotentialKind::Pen`]): it is given the supply as a neutral is.
//!
//! Excludes: reading the typed text ([`crate::devices::supply::read`]), and what a supply means for a wire
//! ([`crate::circuits::supply`]).

use ecad_model::connectivity::supply::Supply;
use ecad_model::connectivity::wiring::{PotentialDef, PotentialKind, PotentialName};
use ecad_model::geometry::units::Amps;
use ecad_model::registry::{Scope, Source};
use ecad_model::{Document, Op};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::circuits::upstream::Upstream;
use crate::defaults::wires::{INCOMING_PROTECTED_AT, INCOMING_SUPPLY};
use crate::devices::ratings::parse;
use crate::error::CmdError;

pub use crate::wires::supplies::{NONE, UsualSupply, for_a_trial, usual};
pub(crate) use crate::wires::supplies::{read, read_amps, stored, stored_amps};

/// Whether `name` is one that a line or the neutral of an incoming supply has: the names the table of potentials gives those kinds.
fn mains(doc: &Document, name: &str) -> bool {
    matches!(ecad_model::connectivity::potential_names::listed(doc.known_potentials(), name), Some(PotentialKind::Phase | PotentialKind::Neutral))
}

/// The project's incoming supply, and the level that says so.
pub(crate) fn chosen(doc: &Document) -> (Option<Supply>, Source) {
    let r = ecad_model::registry::resolve(doc, &INCOMING_SUPPLY, Scope::project());
    (read(&r.text()).ok().flatten(), r.from)
}

/// What the project's incoming supply is protected at, and the level that says so.
pub(crate) fn protected_at(doc: &Document) -> (Option<Amps>, Source) {
    let r = ecad_model::registry::resolve(doc, &INCOMING_PROTECTED_AT, Scope::project());
    (read_amps(&r.text()).ok().flatten(), r.from)
}

/// Whether `p` is fed by the incoming supply: it follows it, or would start to once one is chosen, as a row of a mains name
/// or a PEN with no supply does. An earth never is.
fn on_incoming(doc: &Document, p: &PotentialDef) -> bool {
    let mains = mains(doc, p.name.as_str());
    p.kind != Some(PotentialKind::Earth) && (p.follows_incoming || (p.supply.is_none() && (mains || p.kind == Some(PotentialKind::Pen))))
}

/// What the supply of potential `p` is protected at, and which supply that is; none when it is not typed. One that a device
/// drawn feeds is not fed by the incoming supply.
pub(crate) fn protected(doc: &Document, p: &PotentialDef) -> Option<(Upstream, Amps)> {
    if on_incoming(doc, p) {
        let drawn = p.fed_by.is_some_and(|c| doc.devices().contains_key(&c));
        return protected_at(doc).0.filter(|_| !drawn).map(|a| (Upstream::Incoming, a));
    }
    let own = p.protected_at.filter(|a| p.supply.is_some() && a.0 > 0.0 && a.0 <= parse::MAX_AMPS)?;
    Some((Upstream::Potential(p.id), own))
}

/// The supply of a row given as following the incoming supply `incoming`, `typed` being the supply given with it.
///
/// # Errors
/// An earth, or a typed supply that is another one, in words.
pub(crate) fn followed(
    name: &PotentialName, kind: Option<PotentialKind>, typed: Option<Supply>, incoming: Option<Supply>,
) -> Result<Option<Supply>, CmdError> {
    if kind == Some(PotentialKind::Earth) {
        return Err(CmdError::refused(format!(
            "{name} is an earth, at 0 V: it does not follow the incoming supply. If it is the neutral too, its kind is PEN."
        )));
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
        if on_incoming(doc, p) {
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
    /// What it is protected at, in amperes (none: not typed).
    #[serde(default)]
    pub protected_at: Option<Amps>,
    /// Whether that is the standard's rather than the project's own.
    #[serde(default)]
    pub protected_at_from_standard: bool,
    /// The usual ones to pick from, none where the project does not stand on ISO; any other can be typed.
    pub usual: Vec<UsualSupply>,
}

/// The project's incoming supply as `wiresettings` shows it.
pub(crate) fn setting(doc: &Document) -> IncomingSetting {
    let (supply, from) = chosen(doc);
    let (amps, amps_from) = protected_at(doc);
    let rows = doc.settings().wiring.potentials.iter();
    IncomingSetting {
        supply,
        from_standard: supply.is_some() && from == Source::Standard,
        followed_by: rows.filter(|p| supply.is_some() && p.follows_incoming).map(|p| p.name.clone()).collect(),
        protected_at: amps,
        protected_at_from_standard: amps.is_some() && amps_from == Source::Standard,
        // They are ISO's list.
        usual: if doc.stands_on_iso() { usual().to_vec() } else { Vec::new() },
    }
}
