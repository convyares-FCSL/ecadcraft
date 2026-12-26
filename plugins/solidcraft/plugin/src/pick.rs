//! The row last clicked in the list, kept for the buttons in the ribbon, to which SolidCraft gives no row.
//!
//! # Semantics
//! - It is kept in the plugin's own settings of this user and never in a design, so a click is no edit and no undo step.
//! - It holds for the design it was clicked in, until SolidCraft opens that design again ([`Host::remember`]).

use serde_json::json;

use crate::{Error, Host};

/// A row clicked, and whether it has had its part since.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Pick {
    pub(crate) row: String,
    pub(crate) is_done: bool,
}

/// Keep `pick`.
///
/// # Errors
/// Whatever SolidCraft refuses.
pub(crate) fn keep(host: &mut dyn Host, pick: &Pick) -> Result<(), Error> {
    host.remember(&json!({"row": pick.row, "is_done": pick.is_done}))
}

/// The row kept for the design that is open.
///
/// # Errors
/// Whatever SolidCraft refuses.
pub(crate) fn kept(host: &mut dyn Host) -> Result<Option<Pick>, Error> {
    let kept = host.remembered()?;
    Ok(kept.and_then(|k| Some(Pick { row: k["row"].as_str()?.to_string(), is_done: k["is_done"].as_bool()? })))
}
