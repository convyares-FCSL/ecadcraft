//! What the plugin keeps of what the person did in its panel: the row last clicked, for the buttons in the ribbon, to which SolidCraft
//! gives no row; which parts were dealt with last; the groups that are open; in which lists SolidCraft has a row blue; what the last run said,
//! for the line under the devices and the panel Messages; and what two forms open with: where the row last clicked is located, and which of
//! the cabinet's own parts are not assigned.
//!
//! # Semantics
//! - It is kept in the plugin's own settings of this user and never in a design, so a click is no edit and no undo step.
//! - It holds for the design it was done in, until SolidCraft opens that design again ([`Host::remember`]).

use std::collections::BTreeSet;

use serde_json::{Value, json};

use crate::facing::Side;
use crate::list::Pane;
use crate::{Error, Host, location};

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
    /// The lists in which a row was clicked since their rows got other ids, so that SolidCraft has one blue there.
    pub(crate) blue: BTreeSet<Pane>,
    /// The lists whose rows have the other of their two ids ([`crate::list::Lists::renamed`]).
    pub(crate) renamed: BTreeSet<Pane>,
    pub(crate) said: String,
    /// What stands under the devices.
    pub(crate) status: String,
    /// The components that a click on a row selected, or a button assigned, last. One of them still selected is no choice for the next row.
    pub(crate) used: BTreeSet<i64>,
    /// What the form Location is to say of the row clicked, as the list was filled last.
    pub(crate) located: Option<Located>,
    /// The words of the cabinet's own parts that had no part then, for the form that asks for them.
    pub(crate) missing: BTreeSet<String>,
}

impl Kept {
    /// Have no row blue but in the list `clicked`: the rows of every other list that has one get other ids.
    pub(crate) fn blue_only_in(&mut self, clicked: Option<Pane>) {
        for pane in std::mem::take(&mut self.blue).into_iter().filter(|p| Some(*p) != clicked) {
            if !self.renamed.remove(&pane) {
                self.renamed.insert(pane);
            }
        }
        self.blue.extend(clicked);
    }
}

/// What a row is called and where it is located.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Located {
    pub(crate) name: String,
    pub(crate) side: Side,
}

/// What is kept for the design that is open.
///
/// # Errors
/// Whatever SolidCraft refuses.
pub(crate) fn kept(host: &mut dyn Host) -> Result<Kept, Error> {
    let k = host.remembered()?.unwrap_or_default();
    let words = |key: &str| k[key].as_array().into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect();
    let ids = |key: &str| k[key].as_array().into_iter().flatten().filter_map(Value::as_i64).collect();
    let panes = |key: &str| k[key].as_array().into_iter().flatten().filter_map(Value::as_str).filter_map(Pane::of_panel).collect();
    let pick = k["row"].as_str().map(|row| Pick { row: row.to_string(), done: ids("done") });
    let text = |key: &str| k[key].as_str().unwrap_or_default().to_string();
    let located = k["at"].as_str().and_then(location::of_word).map(|side| Located { name: text("at_name"), side });
    Ok(Kept {
        pick,
        open: words("open"),
        blue: panes("blue"),
        renamed: panes("renamed"),
        said: text("said"),
        status: text("status"),
        used: ids("used"),
        located,
        missing: words("missing"),
    })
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
    let (at, at_name) = now.located.map(|l| (location::word(l.side), l.name)).unzip();
    let panes = |of: &BTreeSet<Pane>| of.iter().map(|p| p.panel()).collect::<Vec<_>>();
    host.remember(&json!({
        "row": row, "done": done, "open": now.open, "blue": panes(&now.blue), "renamed": panes(&now.renamed), "said": said, "status": now.status,
        "used": now.used, "at": at, "at_name": at_name, "missing": now.missing
    }))
}

/// Keep `pick` in place of the row clicked before.
///
/// # Errors
/// Whatever SolidCraft refuses.
pub(crate) fn keep(host: &mut dyn Host, pick: Pick) -> Result<(), Error> {
    change(host, |k| k.pick = Some(pick))
}
