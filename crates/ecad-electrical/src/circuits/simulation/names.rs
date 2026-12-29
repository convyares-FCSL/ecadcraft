//! What the things of a circuit are called on the drawing, and which thing a name stands for.
//!
//! # Semantics
//! - **A device** is called by its tag as it is drawn (`-Q1`), and one part of it by the tag and the part: a terminal's position,
//!   an output's number, a coil's points (`-X1:4`, `-F10:3`, `-Y1:A1/A2`).
//! - **A channel of a PLC card** is called by its address, typed or counted (`%Q0.0`), and by its card, its kind and its number
//!   there (`-A1:DQ0`). An address that is written in another style is found too.
//! - **A wire** is called by its two ends (`-Q1:2 to -K1:1`), either way round, and by its number when it is the only one with it.
//! - **A mains** is called by its first line (`L1`).
//! - **Every name is of one thing.** Where several things have the same, each gets what tells it apart: a device its function and
//!   location, else its description and page; a channel its card; a wire its number. When that is the same too they are counted, in the
//!   order of the circuit (`#1`, `#2`). The name they share then stands for none of them.
//! - Capitals and the spaces around a name do not count.
//!
//! Excluded: the names of points, and what a person writes to do something to a thing ([`super::script`]).

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::objects::plc::{ChannelKind, Signal};
use ecad_model::{DeviceId, Document, WireId};

use super::model::{Kind, Moves, Names, Part, Thing};
use super::read::Read;
use crate::devices::tags;
use crate::plc::{address, channels, edit, signals, tagtable};
use crate::wires::words;

/// The names of a circuit's things.
///
/// # Example
/// ```
/// use ecad_electrical::circuits::simulation::{model::Names, names::Named, read::read};
/// let doc = ecad_model::Document::default();
/// assert_eq!(Named::of(&doc, &read(&doc)).find("-K1"), None);
/// ```
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Named {
    names: BTreeMap<Thing, String>,
    /// What each name stands for; `None` for one that several things have.
    things: BTreeMap<String, Option<Thing>>,
}

impl Names for Named {
    fn find(&self, name: &str) -> Option<Thing> {
        self.things.get(&key(name)).copied().flatten()
    }

    fn name(&self, thing: Thing) -> String {
        self.names.get(&thing).cloned().unwrap_or_else(|| "?".to_string())
    }
}

/// What two names that are the same have in common.
fn key(name: &str) -> String {
    name.trim().to_lowercase()
}

/// A thing with what it can be called.
struct Called {
    thing: Thing,
    /// The best first.
    names: Vec<String>,
    /// What it is found by as well, as far as nothing else is called that.
    also: Vec<String>,
}

impl Named {
    /// The names of all that is in the circuit `read` of `doc`.
    pub fn of(doc: &Document, read: &Read) -> Named {
        let mut all: Vec<Called> = Vec::new();
        let mut blocks = BTreeMap::new();
        for (i, d) in read.circuit.devices.iter().enumerate() {
            let part = Part(i);
            let of_part = |name: String| read.part_of(i).map_or(name.clone(), |p| format!("{name}:{p}"));
            let names: Vec<String> = device_names(doc, d.id).into_iter().map(of_part).collect();
            let printed = tags::tag_printed_of(doc, d.id).map(of_part);
            all.push(Called { thing: Thing::Part(part), names, also: printed.into_iter().collect() });
            if let Some(Kind::Card(card)) = &d.kind {
                let outputs = d.ways.iter().filter_map(|w| if let Moves::Channel(n) = w.moves { Some((n, Thing::Output(part, n))) } else { None });
                let inputs = card.inputs.iter().map(|x| (x.channel, Thing::Input(part, x.channel)));
                let values = card.value_outputs.iter().map(|x| (x.channel, Thing::Output(part, x.channel)));
                let read = card.value_inputs.iter().map(|x| (x.channel, Thing::Input(part, x.channel)));
                all.extend(outputs.chain(inputs).chain(values).chain(read).map(|(n, thing)| channel(doc, d.id, n, thing, &mut blocks)));
            }
        }
        all.extend(read.circuit.wires.iter().map(|w| wire(doc, w.id)));
        for (i, m) in read.circuit.mains.iter().enumerate() {
            let names = m.lines.first().map(|l| doc.settings().wiring.potential_name(l.potential));
            all.push(Called { thing: Thing::Mains(i), names: names.into_iter().collect(), also: Vec::new() });
        }
        Named::apart(all)
    }

    /// One name for each of `all`.
    fn apart(all: Vec<Called>) -> Named {
        let mut with: BTreeMap<String, BTreeSet<Thing>> = BTreeMap::new();
        let mut also: BTreeMap<String, BTreeSet<Thing>> = BTreeMap::new();
        for x in &all {
            x.names.iter().for_each(|n| _ = with.entry(key(n)).or_default().insert(x.thing));
            x.also.iter().for_each(|n| _ = also.entry(key(n)).or_default().insert(x.thing));
        }
        let only = |of: BTreeSet<Thing>| of.first().copied().filter(|_| of.len() == 1);
        let mut out = Named::default();
        let mut left = Vec::new();
        for x in all {
            match x.names.iter().find(|n| with.get(&key(n)).is_some_and(|of| of.len() == 1)) {
                Some(name) => _ = out.names.insert(x.thing, name.clone()),
                None => left.push(x),
            }
        }
        out.things = with.into_iter().map(|(name, of)| (name, only(of))).collect();
        for (name, of) in also {
            out.things.entry(name).or_insert_with(|| only(of));
        }
        let mut counted: BTreeMap<String, usize> = BTreeMap::new();
        for x in left {
            let name = x.names.into_iter().next().unwrap_or_else(|| "?".to_string());
            let count = counted.entry(key(&name)).or_default();
            // It ends: each step takes a name that none has yet.
            let name = loop {
                *count += 1;
                let next = format!("{name} #{count}");
                if !out.things.contains_key(&key(&next)) {
                    break next;
                }
            };
            out.things.insert(key(&name), Some(x.thing));
            out.names.insert(x.thing, name);
        }
        out
    }
}

/// The one device that is called `name`, whatever part of the circuit it is. `None`: none is, or several are.
pub(super) fn device_called(doc: &Document, name: &str) -> Option<DeviceId> {
    let name = key(name);
    let is_called = |c: &DeviceId| device_names(doc, *c).into_iter().chain(tags::tag_printed_of(doc, *c)).any(|n| key(&n) == name);
    let mut found = doc.devices().keys().copied().filter(is_called);
    found.next().filter(|_| found.next().is_none())
}

/// What device `c` can be called.
pub(super) fn device_names(doc: &Document, c: DeviceId) -> Vec<String> {
    let words = tags::holder_words(doc, c);
    let Some(tag) = tags::tag_shown_of(doc, c) else { return vec![words] };
    let place = [crate::locations::resolve_function(doc, c), crate::locations::resolve(doc, c)].into_iter().filter_map(|x| x.value);
    let placed = crate::locations::located_tag(&place.collect::<String>(), &tag);
    vec![tag, placed, words]
}

/// The channel that card `c` shows as number `n`.
fn channel(doc: &Document, c: DeviceId, n: u32, thing: Thing, blocks: &mut BTreeMap<DeviceId, BTreeMap<DeviceId, address::Block>>) -> Called {
    let i = n.saturating_sub(channels::first_number(doc, c));
    let kind = edit::slot_of(doc, c).and_then(|m| m.signal_of(i)).map_or(ChannelKind::DigitalIn, Signal::kind);
    let on_card = |tag: String| format!("{tag}:{}{n}", signals::kind_code(kind));
    let (address, _) = address::shown(doc, c, i, address::of_channel(doc, c, i, None, blocks).0);
    let plain = address.as_deref().and_then(tagtable::key_of);
    let also = plain.into_iter().flat_map(|a| [tagtable::percent(&a), a]).chain(tags::tag_printed_of(doc, c).map(on_card));
    Called { thing, also: also.collect(), names: address.into_iter().chain(device_names(doc, c).into_iter().map(on_card)).collect() }
}

fn wire(doc: &Document, w: WireId) -> Called {
    let ends = words::wire_ends(doc, w);
    let back = doc.wires().get(&w).map(|x| format!("{} to {}", words::point_words(doc, x.ends[1]), words::point_words(doc, x.ends[0])));
    let number = words::number_known(doc, w);
    let numbered = number.iter().map(|n| format!("{ends} ({n})")).collect::<Vec<_>>();
    Called { thing: Thing::Wire(w), names: std::iter::once(ends).chain(numbered).collect(), also: back.into_iter().chain(number).collect() }
}
