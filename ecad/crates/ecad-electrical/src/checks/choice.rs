//! What the project chose about its checks: the checks turned off, the potentials left out, and the findings a person ignored.
//!
//! # Semantics
//! - A check that is off, at the project or the company standard, makes no row at all, an ignored one included.
//! - A row is ignored while its [`Check::finding`] is one the project ignores (`docs/design/checks.md`).
//! - A potential can be left out ([`PotentialDef::checked`]): the checks on supplies and joins read it as not named, and
//!   say nothing of a net that carries it, or of a volt drop of a line of it (`docs/design/checks.md`).
//! - The kept lists hold every row and give the open ones: turning a check back on, or putting a row back, works
//!   nothing out again.
//!
//! Excludes: storing the choice (`ecad_model::objects::checks`) and the commands that change it.

use std::collections::BTreeSet;

use ecad_model::connectivity::wiring::{PotentialDef, PotentialName};
use ecad_model::objects::checks::{Ignore, Ignored, check_on};
use ecad_model::{Document, NetData};

use super::{Check, Kind};

/// The project's choice, as the kept lists apply it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Choice {
    off: BTreeSet<Kind>,
    ignored: Ignored,
    /// The checks with an ignored finding: a row of any other needs no finding worked out.
    kinds: BTreeSet<Kind>,
}

/// An ignored row, and why.
#[derive(Debug, Clone, PartialEq)]
pub struct IgnoredRow {
    pub check: Check,
    pub reason: Option<String>,
}

/// The checks of `doc` that are off.
pub fn off(doc: &Document) -> BTreeSet<Kind> {
    let (standard, project) = (doc.standard().map(|s| &s.checks), &doc.settings().checks);
    Kind::ALL.iter().copied().filter(|k| !check_on(standard, project, *k).0).collect()
}

/// The potentials of `doc` left out of the checks on supplies and joins.
pub fn potentials_left_out(doc: &Document) -> BTreeSet<PotentialName> {
    doc.settings().wiring.potentials.iter().filter(|p| !p.checked).map(|p| p.name.clone()).collect()
}

/// Whether net `net` carries a potential that is left out, by its wires or its arrows.
pub(crate) fn carries_left_out(doc: &Document, net: &NetData) -> bool {
    let w = &doc.settings().wiring;
    let out = |p: Option<&PotentialDef>| p.is_some_and(|p| !p.checked);
    net.potentials.keys().any(|p| out(w.by_id(*p))) || net.names.iter().any(|n| out(w.potential(n)))
}

impl Choice {
    pub fn of(doc: &Document) -> Self {
        Choice { off: off(doc), ignored: doc.ignored().clone(), kinds: doc.ignored().keys().map(|f| f.check).collect() }
    }

    /// The choice of `doc`, when it is not this one.
    pub(crate) fn changed(&self, doc: &Document) -> Option<Self> {
        (off(doc) != self.off || *doc.ignored() != self.ignored).then(|| Choice::of(doc))
    }

    /// Whether every row is open: no check is off and nothing is ignored.
    pub(crate) fn is_all_open(&self) -> bool {
        self.off.is_empty() && self.ignored.is_empty()
    }

    fn ignore(&self, row: &Check) -> Option<&Ignore> {
        self.kinds.contains(&row.kind).then(|| self.ignored.get(&row.finding())).flatten()
    }

    /// Whether `row` shows, counts and holds a release.
    pub(crate) fn is_open(&self, row: &Check) -> bool {
        !self.off.contains(&row.kind) && self.ignore(row).is_none()
    }

    /// `row` with its reason, when it is ignored and its check is on.
    pub(crate) fn as_ignored(&self, row: &Check) -> Option<IgnoredRow> {
        if self.off.contains(&row.kind) {
            return None;
        }
        self.ignore(row).map(|i| IgnoredRow { check: row.clone(), reason: i.reason.as_ref().map(ToString::to_string) })
    }
}

/// Open rows by severity: (errors, warnings, info).
pub(crate) fn tally<'r>(rows: impl Iterator<Item = &'r Check>) -> [usize; 3] {
    let mut out = [0; 3];
    for c in rows {
        if let Some(n) = out.get_mut(c.severity() as usize) {
            *n += 1;
        }
    }
    out
}
