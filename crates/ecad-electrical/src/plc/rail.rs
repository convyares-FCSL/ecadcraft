//! Which slots of a node are fed through its rail, and from where.
//!
//! # Semantics
//! - A supply group with channels and no terminals of its own is fed through the rail ([`feeds`]): from the nearest slot
//!   before it in the node with a group of the same name. That slot may be fed through the rail itself.
//! - A slot whose terminals nobody has said is fed by nothing here.
//!
//! What the stored groups cannot say: that a slot with supply terminals of its own is fed through the rail all the same,
//! and that two groups of different names are one supply.

use ecad_model::objects::slot_terminals::{GroupName, SupplyGroup};
use ecad_model::{DeviceId, Document, PageId, Subject};

use crate::language::Prints as _;
use crate::plc::{node, terminals};

/// The supply groups of slot `c`.
fn groups(doc: &Document, c: DeviceId) -> &[SupplyGroup] {
    terminals::of(doc, c).map(|(t, _)| t.supply_groups()).unwrap_or_default()
}

/// Whether the rail feeds `g`: it has channels, and no terminal its supply is wired to.
fn by_rail(g: &SupplyGroup) -> bool {
    g.terminals.is_empty() && !g.channels.is_empty()
}

/// The slots of `node` in the order they stand.
fn in_order(doc: &Document, node: DeviceId) -> Vec<DeviceId> {
    let mut out: Vec<(u32, DeviceId)> = doc.plc_slots(node).filter_map(|c| Some((node::slot_number_of(doc, c)?, c))).collect();
    out.sort_unstable();
    out.into_iter().map(|(_, c)| c).collect()
}

/// The supply groups of slot `c` the rail feeds, each with the slot it comes from where there is one.
pub(crate) fn feeds(doc: &Document, c: DeviceId) -> Vec<(&GroupName, Option<DeviceId>)> {
    let fed: Vec<&SupplyGroup> = groups(doc, c).iter().filter(|g| by_rail(g)).collect();
    if fed.is_empty() {
        return Vec::new();
    }
    let node::NodeRef::Node(n) = node::node_ref(doc, c) else { return fed.into_iter().map(|g| (&g.name, None)).collect() };
    let order = in_order(doc, n);
    let before = order.split(|x| *x == c).next().unwrap_or_default();
    let from = |g: &SupplyGroup| before.iter().rev().copied().find(|x| groups(doc, *x).iter().any(|h| h.name == g.name));
    fed.into_iter().map(|g| (&g.name, from(g))).collect()
}

/// One supply group along a node, by the tags of its slots.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Supply {
    pub group: GroupName,
    pub runs: Vec<Run>,
}

/// The slots one feed of a supply group reaches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    /// The slot the supply is wired to; `None` where no slot before the first has terminals for it.
    pub wired: Option<String>,
    /// The slots the rail takes it on to, in order.
    pub fed: Vec<String>,
}

/// How each supply group of `node` goes along it, by the slot it starts at.
pub(crate) fn supplies(doc: &Document, node: DeviceId) -> Vec<Supply> {
    let mut out: Vec<Supply> = Vec::new();
    for c in in_order(doc, node) {
        for g in groups(doc, c) {
            let k = out.iter().position(|x| x.group == g.name).unwrap_or_else(|| {
                out.push(Supply { group: g.name.clone(), runs: Vec::new() });
                out.len() - 1
            });
            let Some(supply) = out.get_mut(k) else { continue };
            let tag = crate::devices::tags::tag_words(doc, c);
            match (by_rail(g), supply.runs.last_mut()) {
                (true, Some(run)) => run.fed.push(tag),
                (true, None) => supply.runs.push(Run { wired: None, fed: vec![tag] }),
                (false, _) => supply.runs.push(Run { wired: Some(tag), fed: Vec::new() }),
            }
        }
    }
    out
}

impl Supply {
    /// `24V supply: wired to -N01S01, on through the rail to -N01S02, -N01S03`, in `lang`.
    pub fn words(&self, lang: crate::language::Language) -> String {
        use crate::checks::{Fill, Sentence};
        let runs: Vec<String> = self
            .runs
            .iter()
            .map(|r| {
                let said = match (&r.wired, r.fed.is_empty()) {
                    (Some(_), true) => Sentence::new("wired to {slot}"),
                    (Some(_), false) => Sentence::new("wired to {slot}, on through the rail to {slots}"),
                    (None, _) => Sentence::new("through the rail to {slots}, wired to no slot before"),
                };
                let said = if let Some(slot) = &r.wired { said.with("slot", Fill::own(slot.clone())) } else { said };
                lang.said(&if r.fed.is_empty() { said } else { said.with("slots", Fill::own(r.fed.join(", "))) })
            })
            .collect();
        lang.said(&Sentence::new("{group} supply: {slot}").with("group", Fill::own(self.group.to_string())).with("slot", Fill::own(runs.join("; "))))
    }
}

/// The pages of the slots that say they are fed from slot `c`, or from one after it that is.
pub(crate) fn pages_fed_from(doc: &Document, c: DeviceId) -> Vec<PageId> {
    let node::NodeRef::Node(n) = node::node_ref(doc, c) else { return Vec::new() };
    let fed = doc.plc_slots(n).filter(|x| *x != c && groups(doc, *x).iter().any(by_rail));
    fed.flat_map(|x| doc.representations_of(Subject::Device(x)).map(|(_, r)| r.page)).collect()
}
