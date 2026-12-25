//! What a change of addressing does to a node's channels: every channel's address before and after, the ones typed by
//! hand that stay, and the addresses two channels would then share. Worked out on a copy, so it can be shown before
//! anything is written, and said of what was ([`compare`]).
//!
//! Excludes: making the change ([`crate::plc::commands::address`]) and the Checks rows ([`crate::plc::kept`]).

use std::collections::{BTreeMap, BTreeSet};

use crate::checks::{Fill, Sentence};
use ecad_model::{DeviceId, Document};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::address;
use super::{channels, node};

/// One address of one channel of a node (an IO-Link port has two).
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub node: DeviceId,
    pub slot: DeviceId,
    /// The slot's tag.
    pub tag: String,
    /// The channel's number, as shown.
    pub channel: u32,
    pub address: Option<String>,
    /// Typed by hand.
    pub typed: bool,
}

/// What two addresses that are one have in common however they are written: `%IX2.3`, `%I2.3` and `I2.3`.
pub fn same_address(a: &str) -> String {
    super::tagtable::key_of(a).unwrap_or_else(|| a.trim().to_uppercase())
}

/// Every address of the channels of node `node`'s CPU: node after node, each in slot order.
pub fn rows(doc: &Document, node: DeviceId) -> Vec<Row> {
    let mut out = Vec::new();
    let mut blocks = BTreeMap::new();
    let slots =
        node::nodes_of(doc, node::cpu_of(doc, node)).into_iter().flat_map(|n| node::slots_naming(doc, n).into_iter().map(move |(c, _)| (n, c)));
    for (node, c) in slots {
        let tag = crate::devices::tags::tag_words(doc, c);
        let first = channels::first_number(doc, c);
        for i in 0..node::channel_count(doc, c) {
            let (main, second) = address::of_channel(doc, c, i, None, &mut blocks);
            let (address, typed) = address::shown(doc, c, i, main);
            let row = |address, typed| Row { node, slot: c, tag: tag.clone(), channel: i.saturating_add(first), address, typed };
            out.push(row(address, typed));
            if second.is_some() {
                out.push(row(second, false));
            }
        }
    }
    out
}

/// What changes on one slot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SlotChange {
    /// The slot's tag.
    pub tag: String,
    /// How many of its addresses change.
    pub addresses: usize,
    /// The first and the last of them, before (null: no address).
    pub before: (Option<String>, Option<String>),
    /// And after.
    pub after: (Option<String>, Option<String>),
}

impl SlotChange {
    /// `-N01S01: I0.0 – I1.7 → %I0.0 – %I1.7`.
    pub fn words(&self) -> String {
        let range = |(a, b): &(Option<String>, Option<String>)| {
            let one = |v: &Option<String>| v.clone().unwrap_or_else(|| "\u{2014}".into());
            if a == b { one(a) } else { format!("{} \u{2013} {}", one(a), one(b)) }
        };
        format!("{}: {} \u{2192} {}", self.tag, range(&self.before), range(&self.after))
    }
}

/// What a change of addressing does.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Change {
    /// The slots whose addresses change, in slot order.
    pub slots: Vec<SlotChange>,
    /// How many channels of what is addressed keep an address typed by hand.
    pub typed: usize,
    /// The addresses more than one channel of the CPU then has.
    pub twice: Vec<Sentence>,
}

impl Change {
    /// How many typed addresses stay, when some do.
    pub fn typed_said(&self) -> Option<Sentence> {
        match self.typed {
            0 => None,
            1 => Some(Sentence::new("1 address typed by hand stays")),
            n => Some(Sentence::new("{n} addresses typed by hand stay").with("n", n)),
        }
    }
}

/// What changed from `before` to `after`, the same CPU's [`rows`].
/// Typed addresses are counted on `what`, the node or slot that is addressed.
pub fn compare(before: &[Row], after: &[Row], what: Option<DeviceId>) -> Change {
    let mut slots: Vec<(DeviceId, SlotChange)> = Vec::new();
    let mut nth: BTreeMap<(DeviceId, u32), Vec<&Row>> = BTreeMap::new();
    for r in before {
        nth.entry((r.slot, r.channel)).or_default().push(r);
    }
    let mut seen: BTreeMap<(DeviceId, u32), usize> = BTreeMap::new();
    for r in after {
        let k = seen.entry((r.slot, r.channel)).or_default();
        let was = nth.get(&(r.slot, r.channel)).and_then(|v| v.get(*k)).and_then(|x| x.address.clone());
        *k += 1;
        if was == r.address {
            continue;
        }
        match slots.last_mut().filter(|(c, _)| *c == r.slot) {
            Some((_, s)) => {
                s.addresses += 1;
                s.before.1 = was;
                s.after.1 = r.address.clone();
            }
            None => slots.push((
                r.slot,
                SlotChange { tag: r.tag.clone(), addresses: 1, before: (was.clone(), was), after: (r.address.clone(), r.address.clone()) },
            )),
        }
    }
    let mut held: BTreeMap<String, Vec<&Row>> = BTreeMap::new();
    for r in after {
        if let Some(a) = &r.address {
            held.entry(same_address(a)).or_default().push(r);
        }
    }
    let twice = held
        .into_values()
        .filter(|v| v.iter().map(|r| (r.slot, r.channel)).collect::<BTreeSet<_>>().len() > 1)
        .filter_map(|v| {
            let address = v.first()?.address.clone()?;
            let who = v
                .iter()
                .take(4)
                .map(|r| {
                    if r.typed { Sentence::new("{slot} channel {channel} (typed)") } else { Sentence::new("{slot} channel {channel}") }
                        .with("slot", r.tag.clone())
                        .with("channel", r.channel)
                })
                .collect();
            Some(Sentence::new("{address} is the address of {channels}").with("address", address).with("channels", Fill::Saids(who)))
        })
        .collect();
    Change {
        slots: slots.into_iter().map(|(_, s)| s).collect(),
        typed: after.iter().filter(|r| r.typed && what.is_none_or(|w| w == r.slot || w == r.node)).count(),
        twice,
    }
}
