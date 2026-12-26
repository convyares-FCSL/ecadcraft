//! What the plugin keeps of what the person did in its panel: the row last clicked, for the buttons in the ribbon, to which SolidCraft
//! gives no row; which parts were dealt with last; the groups that are open; and what the last run said, for the line under the list and the panel Messages.
//!
//! # Semantics
//! - It is kept in the plugin's own settings of this user and never in a design, so a click is no edit and no undo step.
//! - It holds for the design it was done in, until SolidCraft opens that design again ([`Host::remember`]).

use std::collections::BTreeSet;

use serde_json::{Value, json};

use crate::{Error, Host};

/// Most characters kept of what a run said: SolidCraft gives all settings of a plugin 64 KiB.
const MOST_SAID: usize = 10_000;

/// A row clicked, and the parts a button has given it or taken off it since; none when no button has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Pick {
    pub(crate) row: String,
    pub(crate) done: BTreeSet<i64>,
}

/// All that is kept.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Kept {
    pub(crate) pick: Option<Pick>,
    /// The groups that are open, by their names.
    pub(crate) open: BTreeSet<String>,
    pub(crate) said: String,
    /// What stands under the list.
    pub(crate) status: String,
    /// The components that a click on a row selected, or a button assigned, last. One of them still selected is no choice for the next row.
    pub(crate) used: BTreeSet<i64>,
}

/// What is kept for the design that is open.
///
/// # Errors
/// Whatever SolidCraft refuses.
pub(crate) fn kept(host: &mut dyn Host) -> Result<Kept, Error> {
    let k = host.remembered()?.unwrap_or_default();
    let open = k["open"].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
    let ids = |key: &str| k[key].as_array().into_iter().flatten().filter_map(Value::as_i64).collect();
    let pick = k["row"].as_str().map(|row| Pick { row: row.to_string(), done: ids("done") });
    let text = |key: &str| k[key].as_str().unwrap_or_default().to_string();
    Ok(Kept { pick, open, said: text("said"), status: text("status"), used: ids("used") })
}

/// Keep what `change` makes of what is kept.
///
/// # Errors
/// Whatever SolidCraft refuses.
pub(crate) fn change(host: &mut dyn Host, change: impl FnOnce(&mut Kept)) -> Result<(), Error> {
    let before = kept(host)?;
    let mut now = before.clone();
    change(&mut now);
    if now == before {
        return Ok(());
    }
    let row = now.pick.as_ref().map(|p| p.row.as_str());
    let said: String = now.said.chars().take(MOST_SAID).collect();
    let done = now.pick.as_ref().map(|p| &p.done);
    host.remember(&json!({"row": row, "done": done, "open": now.open, "said": said, "status": now.status, "used": now.used}))
}

/// Keep `pick` in place of the row clicked before.
///
/// # Errors
/// Whatever SolidCraft refuses.
pub(crate) fn keep(host: &mut dyn Host, pick: Pick) -> Result<(), Error> {
    change(host, |k| k.pick = Some(pick))
}
