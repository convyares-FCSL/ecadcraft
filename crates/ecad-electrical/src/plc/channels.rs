//! Channels: channel points, pins, joining a slot, Place Channels (the fence
//! and the rest) and `plcchannel`.
//!
//! # Semantics
//! - A channel point is a `ConnectionPoint` of the slot: its **label is the pin** (what is printed and
//!   typed after the tag, `-N01S01:4`), its **key is `.<i>.<role>`** (the 0-based channel index and
//!   the role). The channel number shown is `i + plc.channel.first`, so changing the first
//!   number never rewrites a terminal.
//! - A channel symbol's own points are keyed by role alone (`.in`, [`PointKey::Role`]); joining
//!   a slot gives each the channel's index ([`PointKey::Channel`]).
//! - Pins are the printed texts of the slot's terminals ([`crate::plc::terminals`]). Where nobody says them they come
//!   from its pin layout (`plc.pins`) once, when drawn, and are never recomputed; `plcchannel {pins}` relabels them.
//! - Spare and reserved are derived, never stored.
//!
//! Every write (the commands, in ecad-engine's `cmd::plc`) is one transaction.

use crate::CmdError;
use ecad_model::Word;
use std::collections::{BTreeMap, BTreeSet};

use ecad_model::{
    ChannelRole, ConnectionPoint, ConnectionPointId, DefinitionId, DeviceId, Document, Form, IdAllocator, Item, ItemId, ItemKind, Op, PageId,
    Placement, PointKey, Pt, Representation, RepresentationId, Style, Subject, SymbolInstance,
};

use crate::defaults::{self};
use crate::plc::draw::Stand;
use crate::plc::node::{MAX_CHANNELS, channel_count};
use crate::plc::points::Wiring;
use crate::plc::slot_kind_of;
use crate::symbols::{Kind, Starter};
use ecad_model::registry::Scope;

/// The property prefix of a channel's own data (`plc.ch.<i>.text`, `plc.ch.<i>.address`).
pub(crate) const CH_PREFIX: &str = "plc.ch.";
/// Most characters of a channel description.
pub const MAX_TEXT: usize = 80;
/// Most characters of a typed address.
pub(crate) const MAX_ADDRESS: usize = 32;
/// Most characters of a pin.
pub(crate) const MAX_PIN: usize = 16;
/// Most wires one Place Channels line lands on.
pub const MAX_FENCE: usize = 256;
/// The highest channel index read from a key (larger keys are not channel points).
pub const MAX_INDEX: u32 = 9_999;

/// A channel point's key: `.<i>.<role>`; `None` for an index over [`MAX_INDEX`].
pub fn key(i: u32, role: ChannelRole) -> Option<PointKey> {
    let index = u16::try_from(i).ok().filter(|n| u32::from(*n) <= MAX_INDEX)?;
    Some(PointKey::Channel { index, role })
}

/// The channel and role of terminal `t` of a slot; `None` for a point that is not a channel's.
pub fn point_of(doc: &Document, t: ConnectionPointId) -> Option<(u32, ChannelRole)> {
    let (i, role) = doc.connection_points().get(&t)?.key.as_ref()?.channel()?;
    Some((u32::from(i), role))
}

/// The channel points of slot `c`: index → (role, terminal, pin), roles in their cell order.
pub fn points(doc: &Document, c: DeviceId) -> BTreeMap<u32, Vec<(ChannelRole, ConnectionPointId, String)>> {
    let mut out: BTreeMap<u32, Vec<(ChannelRole, ConnectionPointId, String)>> = BTreeMap::new();
    for (t, term) in doc.connection_points_of(c) {
        if let Some((i, role)) = point_of(doc, t) {
            out.entry(i).or_default().push((role, t, term.label.as_ref().map(ToString::to_string).unwrap_or_default()));
        }
    }
    for v in out.values_mut() {
        v.sort_by_key(|(r, t, _)| (*r, *t));
    }
    out
}

/// How the channel a channel symbol draws is wired.
pub fn cell_type(s: &Starter) -> Option<Wiring> {
    match s.kind {
        Kind::Channel(w) => Some(w),
        _ => None,
    }
}

/// The roles a channel symbol has, in its definition order ([`crate::plc::points`]).
pub fn roles_of(s: &Starter) -> Vec<ChannelRole> {
    if cell_type(s).is_none() {
        return Vec::new();
    }
    let Ok(def) = s.definition() else { return Vec::new() };
    def.connection_points.iter().filter_map(|td| td.key.role()).collect()
}

/// `chdi, di` for a digital input: the symbols that draw a channel wired as `w`.
fn cells_words(w: Wiring) -> String {
    let cell = w.cell().word();
    match w {
        Wiring::Di => format!("{cell}, {}", crate::symbols::StarterKey::Di.word()),
        Wiring::Dq => format!("{cell}, {}", crate::symbols::StarterKey::Do.word()),
        Wiring::Ai | Wiring::Rtd | Wiring::Thermocouple | Wiring::Ao | Wiring::Iol => cell.to_string(),
    }
}

/// The first channel number shown on slot `c`: its own, else the project's `plc.channel.first` (0 or 1).
pub fn first_number(doc: &Document, c: DeviceId) -> u32 {
    let own = crate::plc::edit::slot_of(doc, c).and_then(|m| m.first_channel);
    own.or_else(|| ecad_model::registry::resolve(doc, &defaults::plc::CHANNEL_FIRST, Scope::project()).choice())
        .map_or(0, defaults::plc::FirstNumber::number)
}

/// Where channel `i` of slot `c` is drawn, in words (`105-C-2`, or `page 3`).
pub(crate) fn drawn_words(doc: &Document, t: ConnectionPointId) -> String {
    let Some((_, r)) = doc.representations_showing(t).next() else { return "no page".into() };
    let at = crate::devices::tags::rep_definition(doc, r).map(|(_, pl)| pl.origin);
    match at.and_then(|a| ecad_model::connectivity::wiring::place(doc, r.page, a)) {
        Some(p) => p.text(doc.settings().reference_style()),
        None => crate::references::cables::page_number_words(doc, r.page),
    }
}

/// Whether slot `c` (`None`: a new one) numbers its pins channel by channel: its own pin layout, else the project's.
fn by_channel(doc: &Document, c: Option<DeviceId>) -> bool {
    let own = c.and_then(|c| crate::plc::edit::slot_of(doc, c)).and_then(|m| m.pins);
    let layout = own.or_else(|| ecad_model::registry::resolve(doc, &defaults::plc::PINS, Scope::project()).choice());
    layout == Some(defaults::plc::PinLayout::Channel)
}

/// The pin the layout gives point `r` of channel `i`, on a slot whose channels have `points` points each: channel by
/// channel, or the first point of every channel, then the second of those that have one, and so on.
fn layout_pin(by_channel: bool, points: &[u32], i: u32, r: u32) -> u32 {
    let at = usize::try_from(i).unwrap_or(usize::MAX);
    let before = points.get(..at.min(points.len())).unwrap_or_default();
    let have = |of: &[u32], r: u32| u32::try_from(of.iter().filter(|n| **n > r).count()).unwrap_or(u32::MAX);
    let n = if by_channel {
        before.iter().fold(r, |a, n| a.saturating_add(*n))
    } else {
        (0..r).fold(have(before, r), |a, x| a.saturating_add(have(points, x)))
    };
    n.saturating_add(1)
}

/// How many points each of the first `n` channels of slot `c` has, its slot being `m`: those of the cell that draws
/// it, else those of its signal. A signal no cell draws takes no pin.
fn point_counts(doc: &Document, c: DeviceId, m: &ecad_model::objects::plc::PlcSlot, n: u32) -> Vec<u32> {
    let drawn = points(doc, c);
    (0..n)
        .map(|i| {
            let of_drawn = drawn.get(&i).map(|v| v.iter().map(|(r, _, _)| *r).collect::<BTreeSet<_>>().len());
            let count = of_drawn.or_else(|| m.signal_of(i).and_then(Wiring::of).map(|w| w.points().len()));
            count.and_then(|n| u32::try_from(n).ok()).unwrap_or(0)
        })
        .collect()
}

/// `pin`, or the next whole number not in `used`, which gains it.
fn free_pin(mut pin: u32, used: &mut BTreeSet<String>) -> String {
    // Bounded: at most a few thousand labels on a slot.
    let mut tries = 0;
    while used.contains(&pin.to_string()) && tries < 100_000 {
        pin = pin.saturating_add(1);
        tries += 1;
    }
    used.insert(pin.to_string());
    pin.to_string()
}

/// The channels slot `c` numbers its pins for: its count, or as many as reach its last channel drawn (or `with`, about
/// to be drawn) when that lies beyond its count.
pub fn numbered_for(doc: &Document, c: DeviceId, with: Option<u32>) -> u32 {
    let last = points(doc, c).last_key_value().map(|(i, _)| *i).max(with);
    channel_count(doc, c).max(last.map_or(0, |i| i.saturating_add(1)))
}

/// Slot `c`'s channel pins moved from the layout of its slot `from.0` numbered for `from.1` channels to that of `to`,
/// and the labels its points have then. Only a pin that is what the layout gave it moves; one typed by hand stays, and no
/// pin takes its number. A slot with no channel numbered by the layout (its layout was changed after they were drawn, or
/// all were typed) keeps every pin.
///
/// # Errors
/// A pin that is no point label (never for a whole number).
fn renumber_as(
    doc: &Document, c: DeviceId, from: (&ecad_model::objects::plc::PlcSlot, u32), to: (&ecad_model::objects::plc::PlcSlot, u32),
) -> Result<(Vec<Op>, BTreeSet<String>), CmdError> {
    let layout = by_channel(doc, Some(c));
    let mut used = crate::devices::placing::labels_of(doc, c);
    // Its part's terminals do not move with its channel count.
    if crate::plc::terminals::of(doc, c).is_some() {
        return Ok((Vec::new(), used));
    }
    let (before, after) = (point_counts(doc, c, from.0, from.1), point_counts(doc, c, to.0, to.1));
    if before == after {
        return Ok((Vec::new(), used));
    }
    let mut given = Vec::new();
    let mut numbered = false;
    for (i, v) in points(doc, c) {
        // The points in the order their cell draws them.
        let roles = cell_order(doc, c, i, &v);
        let (all, had) = (v.len(), given.len());
        for (role, t, pin) in v {
            let r = roles.iter().position(|x| *x == role).and_then(|r| u32::try_from(r).ok());
            if let Some(r) = r.filter(|r| layout_pin(layout, &before, i, *r).to_string() == pin) {
                used.remove(&pin);
                given.push((i, r, t, pin));
            }
        }
        numbered |= given.len() == had + all;
    }
    if !numbered {
        return Ok((Vec::new(), crate::devices::placing::labels_of(doc, c)));
    }
    // Every pin that moves is let go before one takes its place.
    let (mut off, mut on) = (Vec::new(), Vec::new());
    for (i, r, t, old) in given {
        let pin = free_pin(layout_pin(layout, &after, i, r), &mut used);
        if pin == old {
            continue;
        }
        let point = doc.connection_points().get(&t).cloned().ok_or(CmdError::NotFound(ecad_model::Noun::Point))?;
        let after = ConnectionPoint { label: Some(crate::devices::point_label(&pin)?), ..point.clone() };
        off.push(Op::RemoveConnectionPoint { id: t, connection_point: point });
        on.push(Op::AddConnectionPoint { id: t, connection_point: after });
    }
    off.append(&mut on);
    Ok((off, used))
}

/// [`renumber_as`] for a slot that stays as it is but is numbered for `to` channels instead of `from`.
///
/// # Errors
/// As [`renumber_as`].
pub fn renumber(doc: &Document, c: DeviceId, from: u32, to: u32) -> Result<(Vec<Op>, BTreeSet<String>), CmdError> {
    match crate::plc::edit::slot_of(doc, c) {
        Some(m) => renumber_as(doc, c, (m, from), (m, to)),
        None => Ok((Vec::new(), crate::devices::placing::labels_of(doc, c))),
    }
}

/// The roles of channel `i`'s drawn points `v`, in the order of the wiring that draws them.
fn cell_order(doc: &Document, c: DeviceId, i: u32, v: &[(ChannelRole, ConnectionPointId, String)]) -> Vec<ChannelRole> {
    let holds = |w: &Wiring| v.iter().all(|(r, _, _)| w.points().contains(r));
    let own = wiring_of(doc, c, i).filter(holds);
    match own.or_else(|| Wiring::ALL.into_iter().find(holds)) {
        Some(w) => w.points().to_vec(),
        None => v.iter().map(|(r, _, _)| *r).collect(),
    }
}

/// `op`, with the slot's pins moved to the layout for its new count when `op` changes a slot's channel count or
/// what its channels carry.
///
/// # Errors
/// As [`renumber`].
pub(crate) fn with_pins(doc: &Document, op: Op) -> Result<Vec<Op>, CmdError> {
    let mut ops = Vec::new();
    if let Op::ModifyDevice { id, after, .. } = &op
        && let ecad_model::DeviceType::PlcSlot(m) = &after.device_type
        && let Some(was) = crate::plc::edit::slot_of(doc, *id)
    {
        let last = points(doc, *id).last_key_value().map_or(0, |(i, _)| i.saturating_add(1));
        ops = renumber_as(doc, *id, (was, numbered_for(doc, *id, None)), (m, m.channel_count().max(last)))?.0;
    }
    ops.insert(0, op);
    Ok(ops)
}

/// The pins a new channel `i` of slot `c` gets for `roles` (one channel's points, in order): the printed texts of its
/// terminals where the slot has them ([`crate::plc::terminals`]), else from the pin layout for
/// `n` channels, or the next free whole number when the computed one is taken (`used`, which gains them).
pub fn pins_for(doc: &Document, c: Option<DeviceId>, n: u32, i: u32, roles: &[ChannelRole], used: &mut BTreeSet<String>) -> Vec<String> {
    let layout = by_channel(doc, c);
    let count = u32::try_from(roles.len()).unwrap_or(0);
    let n = n.max(i.saturating_add(1));
    let mut counts = match c.and_then(|c| Some((c, crate::plc::edit::slot_of(doc, c)?))) {
        Some((c, m)) => point_counts(doc, c, m, n),
        None => vec![count; usize::try_from(n).unwrap_or_default()],
    };
    if let Some(own) = usize::try_from(i).ok().and_then(|i| counts.get_mut(i)) {
        *own = count;
    }
    let named = |role: ChannelRole| c.and_then(|c| crate::plc::terminals::pin(doc, c, i, role));
    let mut pins = Vec::new();
    for (r, role) in (0..count).zip(roles) {
        pins.push(match named(*role) {
            Some(name) => {
                used.insert(name.clone());
                name
            }
            None => free_pin(layout_pin(layout, &counts, i, r), used),
        });
    }
    pins
}

/// The pin counted for point `role` of drawn channel `i` of slot `c`, or the next free whole number (`used`, which gains it).
pub(crate) fn counted_pin(doc: &Document, c: DeviceId, i: u32, role: ChannelRole, used: &mut BTreeSet<String>) -> String {
    let drawn = points(doc, c).remove(&i).unwrap_or_default();
    let r = cell_order(doc, c, i, &drawn).iter().position(|x| *x == role).and_then(|r| u32::try_from(r).ok()).unwrap_or(0);
    let counts = crate::plc::edit::slot_of(doc, c).map(|m| point_counts(doc, c, m, numbered_for(doc, c, None))).unwrap_or_default();
    free_pin(layout_pin(by_channel(doc, Some(c)), &counts, i, r), used)
}

/// What a channel symbol gets joining a slot.
#[derive(Debug, Clone, PartialEq)]
pub struct Join {
    pub index: u32,
    /// (role, pin), in the symbol's definition order.
    pub pins: Vec<(ChannelRole, String)>,
    /// The slot's other pins moved to the layout for its new last channel ([`renumber`]).
    pub renumbered: Vec<Op>,
}

/// The channel and pins symbol `s` gets joining slot `c`: the channel numbered
/// `named` (as shown), else the lowest not drawn yet that is wired as the symbol is. `extra` are labels already
/// given in the same transaction; `taken` indexes too.
///
/// # Errors
/// The refusals, each with the way out.
pub fn join(doc: &Document, c: DeviceId, s: &Starter, named: Option<u32>, extra: &BTreeSet<String>, taken: &BTreeSet<u32>) -> Result<Join, CmdError> {
    let who = crate::devices::tags::tag_words(doc, c);
    let cell = cell_type(s).ok_or(CmdError::refused("That symbol is not a PLC channel."))?;
    let ct = match slot_kind_of(doc, c) {
        Some(ct) => ct,
        None if crate::plc::edit::node_of(doc, c).is_some() => {
            return Err(CmdError::refused(format!("{who} is a PLC node; channels go on its slots. Pick a slot, or add one first.")));
        }
        None => return Err(CmdError::refused(format!("{who} is not a PLC slot; pick a slot, or place the channel on its own for a new slot."))),
    };
    if !crate::plc::node::has_channels(doc, c) {
        return Err(CmdError::refused(if ct.keeps_channels() {
            format!("{who} is a {} with no channels yet: say how many it has first, or pick another slot.", ct.noun())
        } else {
            format!("{who} is a {}, which has no channels: pick another slot.", ct.noun())
        }));
    }
    // A cell draws a channel that has its points: a compact input stands for a `chdi` cell.
    let fits = |i: u32| wiring_of(doc, c, i) == Some(cell);
    // One wiring for every channel: the slot itself is said, not a channel of it.
    let alike = wiring_of(doc, c, 0).filter(|w| (1..channel_count(doc, c)).all(|i| wiring_of(doc, c, i) == Some(*w)));
    let unfit = |i: Option<u32>| {
        if let Some(w) = alike {
            return CmdError::refused(if w.kind() == cell.kind() {
                let names: Vec<&str> = w.points().iter().map(|r| r.word()).collect();
                format!("{who}'s channels have the points {}; pick a {} cell.", names.join(" "), w.cell().word())
            } else {
                format!("{who} is a {}; pick a {} channel ({}), or another slot.", ct.noun(), ct.code(), cells_words(w))
            });
        }
        let shown = i.map(|i| format!("{who}'s channel {}", i + first_number(doc, c)));
        let wiring = i.or(Some(0)).and_then(|i| wiring_of(doc, c, i));
        let subject = shown.unwrap_or_else(|| who.clone());
        CmdError::refused(match wiring {
            Some(w) if i.is_some() => format!("{subject} is {}, not {}; pick {} for it, or another channel.", w.noun(), cell.noun(), cells_words(w)),
            Some(w) => format!("{subject} has no channel that is {}; its first is {} ({}).", cell.noun(), w.noun(), cells_words(w)),
            None => format!("{subject} is not {}; pick another channel or slot.", cell.noun()),
        })
    };
    let n = channel_count(doc, c);
    let pts = points(doc, c);
    let drawn = |i: u32| pts.contains_key(&i) || taken.contains(&i);
    let first = first_number(doc, c);
    let all = 0..n.min(MAX_CHANNELS);
    if n > 0 && named.is_none() && !all.clone().any(fits) {
        return Err(unfit(None));
    }
    let next_free = all.clone().find(|i| !drawn(*i) && fits(*i));
    let index = match named {
        Some(shown) => {
            let i = shown.checked_sub(first).ok_or_else(|| CmdError::refused(format!("{who}'s channels start at {first}.")))?;
            if i > MAX_INDEX {
                return Err(CmdError::refused(format!("{who} has {n} channels.")));
            }
            if let Some((_, t0, _)) = pts.get(&i).and_then(|v| v.first()) {
                let next = next_free.map_or_else(|| "none is free".to_string(), |x| (x + first).to_string());
                return Err(CmdError::refused(format!(
                    "Channel {shown} of {who} is drawn on {}. Pick another channel, or Enter for the next free one ({next}).",
                    drawn_words(doc, *t0)
                )));
            }
            if !fits(i) {
                return Err(unfit(Some(i)));
            }
            if taken.contains(&i) {
                return Err(CmdError::refused(format!("Channel {shown} of {who} is already being placed.")));
            }
            i
        }
        None => next_free.ok_or_else(|| {
            CmdError::refused(if all.clone().all(drawn) {
                format!("{who}'s {n} channels are all drawn. Raise its channel count in Properties, or pick another slot.")
            } else {
                format!("Every channel of {who} that is {} is drawn. Pick another channel symbol, or another slot.", cell.noun())
            })
        })?,
    };
    let count = numbered_for(doc, c, Some(index));
    let (renumbered, mut used) = renumber(doc, c, numbered_for(doc, c, None), count)?;
    used.extend(extra.iter().cloned());
    let roles = roles_of(s);
    let pins = pins_for(doc, Some(c), count, index, &roles, &mut used);
    Ok(Join { index, pins: roles.into_iter().zip(pins).collect(), renumbered })
}

/// The pins `s` would get joining `c` (`join_labels` for [`Kind::Channel`]).
///
/// # Errors
/// As [`join`].
pub fn join_labels(doc: &Document, c: DeviceId, s: &Starter, extra: &BTreeSet<String>) -> Result<Vec<String>, CmdError> {
    join(doc, c, s, None, extra, &BTreeSet::new()).map(|j| j.pins.into_iter().map(|(_, p)| p).collect())
}

/// One planned cell: its terminals (role, terminal, pin, local point) and its representation.
#[derive(Debug, Clone)]
pub struct Cell {
    pub index: u32,
    pub connection_points: Vec<(ChannelRole, ConnectionPointId, String, Pt)>,
    pub representation: RepresentationId,
    pub item: ItemId,
}

/// Plan one channel symbol of `slot` for channel `j` at `placement`: the slot's pins it renumbers, its points
/// (label = pin, key = `.<i>.<role>`), the symbol and its representation with explicit connection
/// points.
#[allow(clippy::too_many_arguments)]
pub fn plan_cell(
    ids: &mut IdAllocator, page: PageId, style: Style, def_id: DefinitionId, s: &Starter, slot: DeviceId, j: &Join, placement: Placement,
    ops: &mut Vec<Op>,
) -> Result<Cell, CmdError> {
    let def = s.definition()?;
    ops.extend(j.renumbered.iter().cloned());
    let mut connection_points = Vec::new();
    let mut cps = BTreeMap::new();
    for (role, pin) in &j.pins {
        let at = def
            .connection_points
            .iter()
            .find(|td| td.key.role() == Some(*role))
            .map(|td| td.at)
            .ok_or(CmdError::refused("The channel symbol has no point for that role."))?;
        let t: ConnectionPointId = ids.fresh();
        ops.push(Op::AddConnectionPoint {
            id: t,
            connection_point: ConnectionPoint {
                owner: slot.into(),
                label: Some(crate::devices::point_label(pin)?),
                key: Some(key(j.index, *role).ok_or(CmdError::not_found("connection point", "That channel has no such point."))?),
                accepts: Default::default(),
                polarity: role.polarity(),
                protective_earth: false,
                not_used: false,
                heading: None,
                seat: None,
                test_pulse: None,
                role: None,
            },
        });
        cps.insert(t, at);
        connection_points.push((*role, t, pin.clone(), at));
    }
    let (item, representation): (ItemId, RepresentationId) = (ids.fresh(), ids.fresh());
    ops.push(Op::AddItem { id: item, item: Item::new(page, style, ItemKind::Symbol(SymbolInstance { definition: def_id, placement })) });
    ops.push(Op::LinkRepresentation {
        id: representation,
        rep: Representation {
            texts: Default::default(),
            description: None,
            subject: Subject::Device(slot),
            page,
            form: Form::Symbol,
            role: ecad_model::Role::Part(s.part_role()),
            items: vec![item],
            connection_points: cps,
            locked: false,
        },
    });
    Ok(Cell { index: j.index, connection_points, representation, item })
}

/// A new slot device for channel symbols: prefix `A`, no description (lists show the
/// body's name), no node.
pub fn new_slot_ops(
    ledger: &ecad_model::Ledger, ids: &mut IdAllocator, high: &mut crate::devices::tags::TagHigh, s: &Starter, def: DefinitionId,
    tag: Option<ecad_model::naming::tag::Entry>, ops: &mut Vec<Op>,
) -> Result<(DeviceId, String), CmdError> {
    let doc = ledger.document();
    let tag = high.given(ledger, tag, &crate::devices::prefix_for(doc, s))?;
    let c: DeviceId = ids.fresh();
    ops.push(Op::CreateDevice {
        id: c,
        device: crate::devices::with_given(
            ecad_model::Device {
                definition: Some(def),
                device_type: crate::plc::types::new_type(doc, &s.device_type()),
                ..ecad_model::Device::default()
            },
            &tag,
        )?,
    });
    Ok((c, tag.shown()))
}

/// `channel 3` / `channels 0–7`, as shown.
pub fn channels_words(first: u32, idx: &[u32]) -> String {
    match idx {
        [] => "no channel".into(),
        [one] => format!("channel {}", one + first),
        [a, .., b] => format!("channels {}–{}", a + first, b + first),
    }
}

/// `pin 4` / `pins 1–8`.
pub fn pins_words(pins: &[String]) -> String {
    match pins {
        [] => "no pin".into(),
        [one] => format!("pin {one}"),
        [a, .., b] => format!("pins {a}–{b}"),
    }
}

/// A cell placed this close to the line of its slot's cells on the page goes onto it, mm.
pub const SNAP_TO_LINE: f64 = 2.0 * crate::symbols::cells::CELL_TOP;

/// The world point of a cell's first point at `pl`.
pub fn first_point(s: &Starter, pl: &Placement) -> Option<Pt> {
    let def = s.definition().ok()?;
    def.connection_points.first().map(|td| pl.apply(td.at))
}

/// Where a cell put at `pl` goes: near the line of the cells of `slot`, the slot it joins, onto that line
/// ([`snap_to_slot_line`]); with its first point on a wire, shifted onto the wire, which is given too.
pub fn cell_placement(
    doc: &Document, page: PageId, slot: Option<DeviceId>, starter: &Starter, mut pl: Placement, turn: bool,
) -> (Placement, Option<crate::wires::placing::OnRoute>) {
    if let Some(slot) = slot {
        snap_to_slot_line(doc, slot, page, starter, &mut pl, turn);
    }
    let landing = first_point(starter, &pl).and_then(|q| crate::wires::placing::landing_point(doc, page, q).map(|on| (q, on)));
    if let Some((q, on)) = &landing {
        pl.origin = Pt::new(pl.origin.x + on.at.x - q.x, pl.origin.y + on.at.y - q.y);
    }
    (pl, landing.map(|(_, on)| on))
}

/// A cell or slot body placed near the line of its slot's cells on `page` goes onto that line, so the slot keeps one
/// frame; with no rotation given (`turn`) it also stands as that line's pieces do.
pub fn snap_to_slot_line(doc: &Document, slot: DeviceId, page: PageId, starter: &Starter, pl: &mut Placement, turn: bool) {
    let runs = crate::plc::draw::runs_of_slot(doc, slot, page);
    let tries: Vec<Stand> = if turn { vec![Stand::of(pl), Stand::BOTTOM] } else { vec![Stand::of(pl)] };
    let mut best: Option<(f64, Stand, f64, Pt)> = None;
    for stand in tries {
        let trial = Placement { rotation: stand.rotation, mirror: stand.mirror, ..*pl };
        let Some(q) = first_point(starter, &trial) else { continue };
        let dir = if (ecad_model::geometry::units::Degrees::from(stand.rotation).0.rem_euclid(360.0) - 180.0).abs() < 0.5 { 1.0 } else { -1.0 };
        for r in runs.iter().filter(|r| r.dir == dir && r.top.is_finite() && (r.top - q.y).abs() <= SNAP_TO_LINE) {
            let d = (r.top - q.y).abs();
            if best.is_none_or(|b| d < b.0) {
                best = Some((d, stand, r.top, q));
            }
        }
    }
    if let Some((_, stand, y, q)) = best {
        (pl.rotation, pl.mirror) = (stand.rotation, stand.mirror);
        pl.origin.y += y - q.y;
    }
}

/// One cell the fence lands: how it stands and which of its points lands on which crossed
/// wire, the first being the one the cell is placed by.
#[derive(Debug, Clone, PartialEq)]
pub struct Landing {
    pub stand: Stand,
    pub points: Vec<(ChannelRole, crate::cables::slash::Crossing)>,
}

/// The local place of point `role` in a channel symbol's definition terminals.
pub(crate) fn role_at(terms: &[ecad_model::ConnectionPointDef], role: ChannelRole) -> Option<Pt> {
    terms.iter().find(|td| td.key.role() == Some(role)).map(|td| td.at)
}

/// The role `word` names among channel symbol `s`'s points (case ignored).
///
/// # Errors
/// No such point, naming the cell's points.
pub(crate) fn role_named(s: &Starter, word: &str) -> Result<ChannelRole, CmdError> {
    let roles = roles_of(s);
    let w = word.trim();
    ChannelRole::parse(w).filter(|r| roles.contains(r)).ok_or_else(|| {
        let names: Vec<&str> = roles.iter().map(|r| r.word()).collect();
        CmdError::refused(format!("A {} cell has no point \"{}\". Its points: {}.", s.key, w.chars().take(16).collect::<String>(), names.join(", ")))
    })
}

/// The point a cell lands on a single wire by default: its first, which its slot type's data lists first as its
/// signal point (an IO-Link port's `C`, not its supply).
pub(crate) fn landing_role(s: &Starter) -> Option<ChannelRole> {
    roles_of(s).first().copied()
}

/// Whether the wire crossed at `m` runs mostly down from the crossing (pack re-run, bug 8): its
/// route reaches further below than above. A cell on such a wire is turned over, its frame and
/// texts above its points and clear of the wire, as a page of the slot draws outputs.
fn runs_down(doc: &Document, m: &crate::cables::slash::Crossing) -> bool {
    let Some(v) = doc.routes().get(&m.route).map(|r| &r.points) else { return false };
    let up = v.iter().map(|p| p.y - m.at.y).fold(0.0, f64::max);
    let down = v.iter().map(|p| m.at.y - p.y).fold(0.0, f64::max);
    down > up + 1e-6
}

/// Points of one cell closer than this to its wires' spacing still match them, mm.
const POINT_MATCH: f64 = 0.5;

/// The cells a fence over `members` lands (in crossing order). A cell with more than one point
/// (AI, AO, RTD, IO-Link) lands each point on its own wire when the crossings come in groups of
/// its point count spaced as its points are (pack re-run, bug 6); otherwise, or when `role` names
/// one point, one cell per wire with that point (else [`landing_role`]) on it. Each cell is turned
/// over when its first wire runs down (`runs_down`).
pub fn landings(doc: &Document, s: &Starter, members: &[crate::cables::slash::Crossing], role: Option<ChannelRole>) -> Vec<Landing> {
    let roles = roles_of(s);
    let terms = s.definition().map(|d| d.connection_points.clone()).unwrap_or_default();
    let stand = |m: &crate::cables::slash::Crossing| if runs_down(doc, m) { Stand::BOTTOM } else { Stand::TOP };
    let n = roles.len();
    if role.is_none() && n > 1 && members.len().is_multiple_of(n) {
        let groups: Option<Vec<Landing>> = members
            .chunks(n)
            .map(|chunk| {
                let mut chunk: Vec<crate::cables::slash::Crossing> = chunk.to_vec();
                chunk.sort_by(|a, b| a.at.x.total_cmp(&b.at.x));
                let first = *chunk.first()?;
                let stand = stand(&first);
                // The points as they lie left to right, the cell standing so.
                let turn = stand.place(Pt::new(0.0, 0.0), Pt::new(0.0, 0.0));
                let mut lie: Vec<(ChannelRole, Pt)> = roles.iter().filter_map(|r| Some((*r, turn.apply(role_at(&terms, *r)?)))).collect();
                lie.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
                let p0 = lie.first()?.1;
                let fits = lie.len() == chunk.len()
                    && lie
                        .iter()
                        .zip(&chunk)
                        .all(|((_, p), m)| ((m.at.x - first.at.x) - (p.x - p0.x)).abs() <= POINT_MATCH && (m.at.y - first.at.y).abs() <= POINT_MATCH);
                fits.then(|| Landing { stand, points: lie.iter().map(|(r, _)| *r).zip(chunk.iter().copied()).collect() })
            })
            .collect();
        if let Some(g) = groups {
            return g;
        }
    }
    let Some(role) = role.or_else(|| landing_role(s)) else { return Vec::new() };
    members.iter().map(|m| Landing { stand: stand(m), points: vec![(role, *m)] }).collect()
}

/// The ops landing a channel cell's point `t` on its route at `on`
/// The route is split at the point as Place Terminals splits it, but a cell has
/// one point, not a way through: a part whose far end lands on nothing (a free end, and no route
/// landing on it) carries nothing past the cell, so it is not kept. The route ends at the point
/// instead of running on through the cell box, where its wire's number label covered the channel
/// number. A part that reaches something is kept, as before.
/// Its changes to existing routes go to `edits`, shared by the cells of one transaction (a wire teed onto two crossed
/// leads changes once); the caller adds `edits.ops()` after the cells' ops.
///
/// # Errors
/// As [`crate::connectors::plan_land`].
pub(crate) fn land_cell(
    doc: &Document, ids: &mut IdAllocator, on: crate::wires::placing::OnRoute, t: ConnectionPointId, edits: &mut crate::wires::routes::RouteEdits<'_>,
) -> Result<Vec<Op>, CmdError> {
    let route = doc.routes().get(&on.route).ok_or(CmdError::NotFound(ecad_model::Noun::Wire))?;
    let (a_free, b_free) = (route.ends[0] == ecad_model::RouteEnd::Free, route.ends[1] == ecad_model::RouteEnd::Free);
    if a_free == b_free || doc.tees_of(on.route).next().is_some() {
        return Ok(crate::connectors::plan_land_in(doc, ids, on, t, edits)?.ops);
    }
    // Refusals as a split's (a route end, a strip terminal there).
    crate::connectors::plan_land(doc, ids, on, t)?;
    let v = &route.points;
    let seg = on.segment;
    let points: Vec<Pt> = if a_free {
        // The far side (end B's) is kept, from the point.
        std::iter::once(on.at).chain(v.get(seg + 1..).unwrap_or_default().iter().copied().filter(|p| !p.near(on.at, 1e-9))).collect()
    } else {
        v.get(..=seg).unwrap_or_default().iter().copied().filter(|p| !p.near(on.at, 1e-9)).chain(std::iter::once(on.at)).collect()
    };
    if let Some(x) = edits.get(on.route) {
        x.points = points;
        let end = if a_free { 0 } else { 1 };
        if let Some(e) = x.ends.get_mut(end) {
            *e = ecad_model::RouteEnd::Point(t);
        }
    }
    Ok(Vec::new())
}

/// A channel's own field as `setprop` names it: `plc.ch.<i>.<what>`.
pub(crate) fn ch_key(i: u32, what: &str) -> String {
    format!("{CH_PREFIX}{i}.{what}")
}

/// The index and field of a channel key: `plc.ch.<i>.text`, `.address`, `.plc_variable`, `.safe`, `.signal`, `.kind`, `.range`,
/// `.min`, `.max`, `.unit`, `.safety` or `.not_used`.
pub fn parse_ch_key(k: &str) -> Option<(u32, &'static str)> {
    let rest = k.strip_prefix(CH_PREFIX)?;
    let (i, what) = rest.split_once('.')?;
    if i.len() > 4 || !ecad_model::naming::words::is_digits(i) {
        return None;
    }
    let i: u32 = i.parse().ok().filter(|n| *n <= MAX_INDEX)?;
    use crate::plc::signals::{KIND, MAX, MIN, NOT_USED, PLC_VARIABLE, RANGE, SAFE, SAFETY, SIGNAL, UNIT};
    let what = ["text", "address", PLC_VARIABLE, SAFE, SIGNAL, KIND, RANGE, MIN, MAX, UNIT, SAFETY, NOT_USED].into_iter().find(|w| *w == what)?;
    Some((i, what))
}

/// The value check of a channel's text or address.
///
/// # Errors
/// Too long, or a control character.
pub(crate) fn ch_value(what: &str, value: Option<&str>) -> Result<Option<String>, CmdError> {
    match what {
        crate::plc::signals::PLC_VARIABLE => return crate::plc::signals::variable_value(value),
        crate::plc::signals::SAFE => return crate::plc::signals::safe_value(None, value),
        // Read by the channel they are set on ([`set_field`]).
        crate::plc::signals::SIGNAL
        | crate::plc::signals::KIND
        | crate::plc::signals::RANGE
        | crate::plc::signals::MIN
        | crate::plc::signals::MAX
        | crate::plc::signals::UNIT
        | crate::plc::signals::SAFETY
        | crate::plc::signals::NOT_USED => {
            return Ok(value.map(str::trim).filter(|v| !v.is_empty()).map(str::to_string));
        }
        _ => {}
    }
    let Some(v) = value.map(str::trim).filter(|v| !v.is_empty()) else { return Ok(None) };
    let max = if what == "address" { MAX_ADDRESS } else { MAX_TEXT };
    if v.chars().count() > max || v.chars().any(char::is_control) {
        let noun = if what == "address" { "An address" } else { "A channel description" };
        return Err(CmdError::refused(format!("{noun} is 1 to {max} characters, with no control characters.")));
    }
    Ok(Some(v.to_string()))
}

/// Field `what` (as [`parse_ch_key`] gives it) of channel `i` of slot `c`, as text. A signal is the one the channel
/// carries, its own or its group's.
pub fn field(doc: &Document, c: DeviceId, i: u32, what: &str) -> Option<String> {
    field_in(crate::plc::edit::slot_of(doc, c)?, i, what)
}

/// [`field`] of slot `m`.
pub(crate) fn field_in(m: &ecad_model::objects::plc::PlcSlot, i: u32, what: &str) -> Option<String> {
    match what {
        crate::plc::signals::SIGNAL => return m.signal_of(i).map(ecad_model::objects::plc::Signal::text),
        crate::plc::signals::KIND => return m.signal_of(i).map(|s| crate::plc::signals::kind_code(s.kind()).to_string()),
        _ => {}
    }
    let ch = m.channel(i)?;
    match what {
        "text" => ch.text.as_ref().map(ToString::to_string),
        "address" => ch.address.as_ref().map(ToString::to_string),
        crate::plc::signals::PLC_VARIABLE => ch.plc_variable.as_ref().map(ToString::to_string),
        crate::plc::signals::SAFE => ch.safe.as_ref().map(ToString::to_string),
        crate::plc::signals::RANGE => ch.range.as_ref().map(ecad_model::objects::signal_range::SignalRange::text),
        crate::plc::signals::MIN => ch.range.as_ref()?.min.map(|v| v.to_string()),
        crate::plc::signals::MAX => ch.range.as_ref()?.max.map(|v| v.to_string()),
        crate::plc::signals::UNIT => ch.range.as_ref()?.unit.as_ref().map(ecad_model::objects::signal_range::EngineeringUnit::text),
        crate::plc::signals::SAFETY => ch.safety.map(|s| s.word().to_string()),
        crate::plc::signals::NOT_USED => ch.not_used.then(|| ecad_model::naming::words::flag_word(true).to_string()),
        _ => None,
    }
}

/// Set field `what` (as [`parse_ch_key`] gives it) of channel `i` of slot `c` to `value` (already checked with
/// [`ch_value`]; `None` clears it), adding the change to `ops`. A new kind starts with that kind's first signal, and a
/// safe state or a range the channel can no longer hold goes; a cleared signal is the group's again, a cleared kind the one of the
/// slot's type. A slot whose addresses do not follow the channel's place keeps its channels in groups of one kind.
///
/// # Errors
/// `c` is not a slot with channels; a value with a hidden character; a signal the channel's kind does not have.
pub fn set_field(doc: &Document, ops: &mut Vec<Op>, c: DeviceId, i: u32, what: &str, value: Option<&str>) -> Result<(), CmdError> {
    use ecad_model::objects::plc::SafeState;
    use ecad_model::objects::plc::Signal;
    let refused = |e: ecad_model::naming::text::TextError| CmdError::refused(format!("{e}."));
    // The signal it has as `ops` leave it: a kind and a signal of that kind are set together.
    let (has, group, by_place) = match crate::plc::edit::current(doc, ops, c).map(|d| d.device_type) {
        Some(ecad_model::DeviceType::PlcSlot(m)) => {
            (m.signal_of(i).cloned(), m.locate(i).and_then(|(g, _)| m.groups.get(g)).map(|g| g.signal.kind()), m.is_by_place())
        }
        _ => (None, None, false),
    };
    let carry = |s: Option<Signal>| -> Box<dyn FnMut(&mut ecad_model::objects::plc::Channel)> {
        Box::new(move |ch| {
            crate::plc::signals::drop_what_does_not_fit(ch, s.as_ref().map(Signal::kind).or(group));
            ch.signal = s.clone();
        })
    };
    let mut field: Box<dyn FnMut(&mut ecad_model::objects::plc::Channel)> = match what {
        "text" => {
            let v = value.map(ecad_model::objects::plc::ChannelText::new).transpose().map_err(refused)?;
            Box::new(move |ch| ch.text = v.clone())
        }
        "address" => {
            let v = value.map(ecad_model::objects::plc::ChannelAddress::new).transpose().map_err(refused)?;
            Box::new(move |ch| ch.address = v.clone())
        }
        crate::plc::signals::PLC_VARIABLE => {
            let v = value.map(ecad_model::objects::plc::PlcVariable::new).transpose().map_err(refused)?;
            Box::new(move |ch| ch.plc_variable = v.clone())
        }
        crate::plc::signals::SAFE => {
            let v = match value {
                None => None,
                Some(t) => Some(SafeState::parse(t).ok_or_else(|| CmdError::refused(format!("{t} is not a safe state.")))?),
            };
            Box::new(move |ch| ch.safe = v.clone())
        }
        crate::plc::signals::SIGNAL => {
            let none = || CmdError::refused(format!("{} has no channels.", crate::devices::tags::tag_words(doc, c)));
            let kind = has.as_ref().map(Signal::kind).ok_or_else(none)?;
            carry(value.map(|t| crate::plc::signals::signal_named(kind, t)).transpose()?)
        }
        crate::plc::signals::KIND => {
            let kind = match value {
                Some(t) => Some(crate::plc::signals::kind_named(t)?),
                None => crate::plc::slot_kind_of(doc, c).and_then(|t| t.first_signal()).map(|s| s.kind()),
            };
            match (kind, has) {
                (Some(k), Some(s)) if s.kind() == k => return Ok(()),
                (k, _) => carry(k.map(Signal::first_of)),
            }
        }
        crate::plc::signals::RANGE | crate::plc::signals::MIN | crate::plc::signals::MAX | crate::plc::signals::UNIT => {
            if let Some(kind) = has.as_ref().map(Signal::kind).filter(|k| value.is_some() && !k.has_range()) {
                return Err(crate::plc::signals::no_range(kind));
            }
            let (what, value) = (what.to_string(), value.map(str::to_string));
            let now = crate::plc::edit::current(doc, ops, c).and_then(|d| match d.device_type {
                ecad_model::DeviceType::PlcSlot(m) => m.channel(i).and_then(|ch| ch.range.clone()),
                _ => None,
            });
            let range = crate::plc::signals::range_with(now.unwrap_or_default(), &what, value.as_deref())?;
            Box::new(move |ch| ch.range = Some(range.clone()))
        }
        crate::plc::signals::SAFETY => {
            let safety = value.map(crate::plc::signals::safety_named).transpose()?.flatten();
            Box::new(move |ch| ch.safety = safety)
        }
        crate::plc::signals::NOT_USED => {
            let not_used = match value {
                None => false,
                Some(t) => ecad_model::naming::words::flag(t).ok_or_else(|| CmdError::refused("Not used is yes or no."))?,
            };
            Box::new(move |ch| ch.not_used = not_used)
        }
        _ => {
            return Err(CmdError::input("a channel has text, address, plc_variable, safe, signal, kind, range, min, max, unit, safety and not_used"));
        }
    };
    let mut fits = true;
    let data = crate::plc::edit::slot(doc, ops, c, |m| {
        fits = m.edit_channel(i, &mut *field);
        if what == crate::plc::signals::KIND && !by_place {
            m.group_by_kind();
        }
    });
    if data && fits { Ok(()) } else { Err(CmdError::refused(format!("{} has no channels.", crate::devices::tags::tag_words(doc, c)))) }
}

/// `-N01S01 channel 3`.
pub(crate) fn channel_words(doc: &Document, c: DeviceId, i: u32) -> String {
    format!("{} channel {}", crate::devices::tags::tag_words(doc, c), i + first_number(doc, c))
}

/// The fence's refusal when two crossed wires are closer than a channel is wide, for example
/// `Wires 24V-12 and 24V-13 are 10 mm apart; a DI cell is 20 mm wide. Space the wires
/// 20 mm apart, or place compact di symbols.` Wires exactly one width apart give abutting cells. A
/// cell with N points also names the other way: N wires per cell, a step of the slot's grid apart.
pub(crate) fn spacing_refusal(doc: &Document, s: &Starter, t: Wiring, members: &[crate::cables::slash::Crossing]) -> Option<String> {
    let (w, points) = crate::symbols::cells::cell_shape(s.key)?;
    let said = |v: f64| doc.settings().length_unit.said(v);
    let mut at: Vec<(f64, f64, ecad_model::CorePosition)> = members.iter().map(|m| (m.at.x, m.at.y, m.position)).collect();
    at.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let (a, b, d) = at.windows(2).find_map(|pair| {
        let (a, b) = (pair.first()?, pair.get(1)?);
        let d = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        (d.is_finite() && d + 1e-6 < w).then_some((a, b, d))
    })?;
    let step = crate::plc::points::POINT_PITCH;
    let other = match t {
        Wiring::Di => ", or place compact di symbols".to_string(),
        Wiring::Dq => ", or place compact do symbols".to_string(),
        _ if points.len() > 1 => {
            let names: Vec<&str> = points.iter().map(|(r, _)| r.word()).collect();
            format!(", or cross {} wires {} apart for each cell ({})", points.len(), said(step), names.join(" "))
        }
        _ => String::new(),
    };
    let (one, two) = (wire_words(doc, a.2), wire_words(doc, b.2));
    let (apart, wide) = (said(d), said(w));
    Some(format!("Wires {one} and {two} are {apart} apart; {} is {wide} wide. Space the wires {wide} apart{other}.", t.cell_noun()))
}

/// A wire in a sentence that already says "Wires": its name, without a leading `wire `.
fn wire_words(doc: &Document, c: ecad_model::CorePosition) -> String {
    let n = crate::cables::slash::position_name(doc, c);
    n.strip_prefix("wire ").map(str::to_string).unwrap_or(n)
}

/// How channel `i` of slot `c` is wired; `None` for one with no signal or a signal no cell draws.
pub fn wiring_of(doc: &Document, c: DeviceId, i: u32) -> Option<Wiring> {
    crate::plc::edit::slot_of(doc, c)?.signal_of(i).and_then(Wiring::of)
}
