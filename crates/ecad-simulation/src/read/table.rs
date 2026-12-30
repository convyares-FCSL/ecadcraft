//! The potentials table of a project, looked up by id and by name, and what each net carries of it.
//!
//! # Semantics
//! - A table has as many rows as a project has lines, and every net is asked for its potential, so a row is found without going through the
//!   others. The answers are those of the settings: [`WiringSettings::by_id`](ecad_model::connectivity::wiring::WiringSettings::by_id),
//!   [`WiringSettings::potential`](ecad_model::connectivity::wiring::WiringSettings::potential) and
//!   [`net_potential`](ecad_model::connectivity::wiring::net_potential). Of two rows that are alike the first counts.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::connectivity::NetData;
use ecad_model::connectivity::wiring::PotentialDef;
use ecad_model::{Document, NetKey, PotentialId};

use super::steps::{Step, count};

pub(super) struct Table<'d> {
    doc: &'d Document,
    rows: &'d [PotentialDef],
    by_id: BTreeMap<PotentialId, usize>,
    by_name: BTreeMap<String, usize>,
}

impl<'d> Table<'d> {
    pub(super) fn of(doc: &'d Document) -> Table<'d> {
        let rows = doc.settings().wiring.potentials.as_slice();
        let (mut by_id, mut by_name) = (BTreeMap::new(), BTreeMap::new());
        for (i, p) in rows.iter().enumerate() {
            by_id.entry(p.id).or_insert(i);
            by_name.entry(p.name.as_str().to_ascii_lowercase()).or_insert(i);
        }
        Table { doc, rows, by_id, by_name }
    }

    /// The place of row `id` in the table.
    pub(super) fn place(&self, id: PotentialId) -> Option<usize> {
        self.by_id.get(&id).copied()
    }

    pub(super) fn row(&self, id: PotentialId) -> Option<&'d PotentialDef> {
        count(Step::Table, 1);
        self.rows.get(self.place(id)?)
    }

    pub(super) fn named(&self, name: &str) -> Option<&'d PotentialDef> {
        count(Step::Table, 1);
        self.rows.get(*self.by_name.get(&name.trim().to_ascii_lowercase())?)
    }

    /// The potential of `net`: the one that most of its wires carry, of as many the first by name; else that of an arrow.
    pub(super) fn on(&self, net: &NetData) -> Option<&'d PotentialDef> {
        let name = |id: PotentialId| self.row(id).map_or("?", |p| p.name.as_str());
        let carried = net.potentials.iter().map(|(id, n)| (name(*id), *n)).max_by(|a, b| a.1.cmp(&b.1).then(b.0.cmp(a.0)));
        match carried {
            Some((name, _)) => self.named(name),
            None => net.names.iter().find_map(|name| self.named(name)),
        }
    }

    /// Whether nothing gives `net` the name of a potential.
    pub(super) fn is_nameless(&self, net: &NetData) -> bool {
        net.potentials.is_empty() && !net.names.iter().any(|name| self.named(name).is_some())
    }

    /// The potentials that net `n` carries, in the order of the table: by its wires, and by the arrows that come to it. More than one where they
    /// are joined.
    pub(super) fn carried(&self, n: Option<NetKey>) -> Vec<&'d PotentialDef> {
        let Some(net) = n.and_then(|n| self.doc.connectivity().net(n)) else { return Vec::new() };
        let by_wires = net.potentials.keys().filter_map(|id| self.place(*id));
        let by_arrows = net.names.iter().filter_map(|name| self.place(self.named(name)?.id));
        let rows: BTreeSet<usize> = by_wires.chain(by_arrows).collect();
        count(Step::Table, rows.len());
        rows.into_iter().filter_map(|i| self.rows.get(i)).collect()
    }
}
