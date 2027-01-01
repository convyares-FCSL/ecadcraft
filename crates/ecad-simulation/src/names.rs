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
//! - **A position of a selector** is called as the description of its device has it, where that has as many names as there are positions,
//!   from position 0 on, with a stroke between: `Hand / Auto`. Else it has its number alone ([`PositionNames`]).
//! - **Beside its name a thing has its id** ([`Kept`]), which stays when it is called otherwise. Two parts that the project does not tell
//!   apart have one id between them, and it is the first one's.
//!
//! Excluded: the names of points, and what a person writes to do something to a thing ([`super::script`]).

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::connectivity::wiring;
use ecad_model::objects::plc::{ChannelKind, Signal};
use ecad_model::{DeviceId, Document, WireId};

use super::give::symbol_of;
use super::held::{Held, Kept};
use super::model::{Device, Hand, Kind, Moves, Names, Part, Thing};
use super::read::Read;
use super::read::steps::{Step, count};
use super::script::Wrong;
use ecad_electrical::devices::tags;
use ecad_electrical::plc::{address, channels, edit, signals, tagtable};
use ecad_electrical::wires::words;

/// What the drawing calls the positions of a selector, from position 0 on. Empty: it does not say.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PositionNames(Vec<String>);

impl PositionNames {
    /// The drawing does not say.
    pub const NONE: PositionNames = PositionNames(Vec::new());

    /// Those of `device`. One of two positions that stays has them too.
    pub(super) fn of(doc: &Document, device: &Device) -> PositionNames {
        let count = match &device.kind {
            Some(Kind::Hand(Hand::Turns { positions, .. })) => *positions,
            Some(Kind::Hand(Hand::Stays)) => 2,
            _ => return PositionNames::default(),
        };
        let said = PositionNames::said(&tags::description(doc, device.id), count);
        if !said.is_empty() {
            return said;
        }
        // Where the device says none, its symbol's.
        let of_symbol = symbol_of(doc, device.id).map(|b| b.main.figures.position_names.iter().map(ToString::to_string).collect::<Vec<_>>());
        PositionNames(of_symbol.filter(|names| u32::try_from(names.len()) == Ok(count)).unwrap_or_default())
    }

    /// Those that a description gives a selector with `count` positions.
    pub fn said(description: &str, count: u32) -> PositionNames {
        let names: Vec<String> = description.split('/').map(|name| name.trim().to_owned()).filter(|name| !name.is_empty()).collect();
        if u32::try_from(names.len()) == Ok(count) { PositionNames(names) } else { PositionNames::default() }
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The name of position `at`. `None`: the drawing does not say.
    pub fn own(&self, at: u32) -> Option<&str> {
        self.0.get(usize::try_from(at).ok()?).map(String::as_str)
    }

    /// What position `at` is called wherever it is read: its name, else its number, counted from 0 as a test counts them.
    pub fn called(&self, at: u32) -> String {
        self.own(at).map_or_else(|| at.to_string(), str::to_string)
    }

    /// The position that is called `name`, or has that number.
    pub fn place_of(&self, name: &str) -> Option<u32> {
        let place = self.0.iter().position(|own| key(own) == key(name)).and_then(|at| u32::try_from(at).ok());
        place.or_else(|| name.trim().parse().ok())
    }
}

/// The names of a circuit's things.
///
/// # Example
/// ```
/// use ecad_simulation::{model::Names, names::Named, read::read};
/// let doc = ecad_model::Document::default();
/// assert_eq!(Named::of(&doc, &read(&doc)).find("-K1"), None);
/// ```
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Named {
    names: BTreeMap<Thing, String>,
    /// What each name stands for; `None` for one that several things have.
    things: BTreeMap<String, Option<Thing>>,
    ids: BTreeMap<Thing, Kept>,
    by_id: BTreeMap<Kept, Thing>,
    /// Of the selectors that have any.
    positions: BTreeMap<Part, PositionNames>,
}

impl Names for Named {
    fn find(&self, name: &str) -> Option<Thing> {
        self.things.get(&key(name)).copied().flatten()
    }

    fn name(&self, thing: Thing) -> String {
        self.names.get(&thing).cloned().unwrap_or_else(|| "?".to_string())
    }

    fn id(&self, thing: Thing) -> Option<Kept> {
        self.ids.get(&thing).cloned()
    }

    fn with_id(&self, id: &Kept) -> Option<Thing> {
        self.by_id.get(id).copied()
    }

    fn positions(&self, part: Part) -> Option<&PositionNames> {
        self.positions.get(&part)
    }
}

/// What two names that are the same have in common.
fn key(name: &str) -> String {
    name.trim().to_lowercase()
}

/// A thing with what it can be called.
struct Called {
    thing: Thing,
    id: Option<Kept>,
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
        let mut positions = BTreeMap::new();
        for (i, d) in read.circuit.devices.iter().enumerate() {
            let part = Part(i);
            let of_positions = PositionNames::of(doc, d);
            if !of_positions.is_empty() {
                positions.insert(part, of_positions);
            }
            let of_part = |name: String| read.part_of(i).map_or(name.clone(), |p| format!("{name}:{p}"));
            let names: Vec<String> = device_names(doc, d.id).into_iter().map(of_part).collect();
            let printed = tags::tag_printed_of(doc, d.id).map(of_part);
            let id = Kept::Device { device: d.id, part: read.part_of(i).map(str::to_string) };
            all.push(Called { thing: Thing::Part(part), id: Some(id), names, also: printed.into_iter().collect() });
            if let Some(Kind::Card(card)) = &d.kind {
                let outputs = d.ways.iter().filter_map(|w| if let Moves::Channel(n) = w.moves { Some((n, Thing::Output(part, n))) } else { None });
                let inputs = card.inputs.iter().map(|x| (x.channel, Thing::Input(part, x.channel)));
                let values = card.value_outputs.iter().map(|x| (x.channel, Thing::Output(part, x.channel)));
                let read = card.value_inputs.iter().map(|x| (x.channel, Thing::Input(part, x.channel)));
                all.extend(outputs.chain(inputs).chain(values).chain(read).map(|(n, thing)| channel(doc, d.id, n, thing, &mut blocks)));
            }
        }
        let mut numbers = wire_numbers(doc);
        all.extend(read.circuit.wires.iter().map(|w| wire(doc, w.id, numbers.remove(&w.id))));
        for (i, m) in read.circuit.mains.iter().enumerate() {
            let names = m.lines.first().map(|l| doc.settings().wiring.potential_name(l.potential));
            let id = m.lines.first().map(|l| Kept::Mains(l.potential));
            all.push(Called { thing: Thing::Mains(i), id, names: names.into_iter().collect(), also: Vec::new() });
        }
        Named { positions, ..Named::apart(all) }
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
        for (id, thing) in all.iter().filter_map(|x| Some((x.id.clone()?, x.thing))) {
            if *out.by_id.entry(id.clone()).or_insert(thing) == thing {
                out.ids.insert(thing, id);
            }
        }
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

/// The device that `held` stands for.
///
/// # Errors
/// [`Wrong::Gone`] for an id that no device has, [`Wrong::Name`] for a name alone that none has, or several have.
pub fn device_of(doc: &Document, held: &Held<DeviceId>) -> Result<DeviceId, Wrong> {
    match held.id {
        Some(id) if doc.devices().contains_key(&id) => Ok(id),
        Some(_) => Err(Wrong::Gone(held.name.clone())),
        None => device_called(doc, &held.name).ok_or_else(|| Wrong::Name(held.name.clone())),
    }
}

/// Device `c` by its name and its id: the first of its names that is its alone, else its best one.
pub fn held_device(doc: &Document, c: DeviceId) -> Held<DeviceId> {
    let names = device_names(doc, c);
    let own = names.iter().find(|name| device_called(doc, name) == Some(c)).or(names.first());
    Held { name: own.cloned().unwrap_or_default(), id: Some(c) }
}

/// What device `c` can be called.
pub(super) fn device_names(doc: &Document, c: DeviceId) -> Vec<String> {
    let words = tags::holder_words(doc, c);
    let Some(tag) = tags::tag_shown_of(doc, c) else { return vec![words] };
    let place =
        [ecad_electrical::locations::resolve_function(doc, c), ecad_electrical::locations::resolve(doc, c)].into_iter().filter_map(|x| x.value);
    let placed = ecad_electrical::locations::located_tag(&place.collect::<String>(), &tag);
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
    let id = match thing {
        Thing::Output(..) => Some(Kept::Output { device: c, channel: i }),
        Thing::Input(..) => Some(Kept::Input { device: c, channel: i }),
        Thing::Part(_) | Thing::Wire(_) | Thing::Mains(_) => None,
    };
    Called { thing, id, also: also.collect(), names: address.into_iter().chain(device_names(doc, c).into_iter().map(on_card)).collect() }
}

/// The number that each wire shows, net by net: asked wire by wire, each would go through all the others of its net.
fn wire_numbers(doc: &Document) -> BTreeMap<WireId, String> {
    let mut out = BTreeMap::new();
    for (_, net) in doc.connectivity().nets() {
        count(Step::Numbers, net.wires.len());
        out.extend(wiring::shown_on(doc, net));
    }
    out
}

/// Wire `w`, which shows the number `shown`. One that shows none is known by its own, as a cable's core is.
fn wire(doc: &Document, w: WireId, shown: Option<String>) -> Called {
    let ends = words::wire_ends(doc, w);
    let back = doc.wires().get(&w).map(|x| format!("{} to {}", words::point_words(doc, x.ends[1]), words::point_words(doc, x.ends[0])));
    let number = shown.or_else(|| doc.wires().get(&w)?.number_text().map(str::to_string));
    let numbered = number.iter().map(|n| format!("{ends} ({n})")).collect::<Vec<_>>();
    Called {
        thing: Thing::Wire(w),
        id: Some(Kept::Wire(w)),
        names: std::iter::once(ends).chain(numbered).collect(),
        also: back.into_iter().chain(number).collect(),
    }
}
