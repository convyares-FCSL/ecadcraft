//! An I/O list's rows: the nodes, devices and slots they name, then what each says of its channel.
//!
//! Nodes come first, then the devices of the Tag column, then the slots, so a tag ECAD gives a slot is never one the list
//! uses. Slots are made once every row has been read: a slot has as many channels as its rows need.

use std::collections::{BTreeSet, HashMap, HashSet};

use ecad_model::{DeviceId, Op};

use crate::CmdError;
use crate::commands::input::Words;
use crate::devices::tags::{TagHigh, tag_shown_of, tag_words};
use crate::lists::columns::{Headings, ListField as F, letter};
use crate::lists::commands::{CellProblem, FieldChange, ListPlace, ListRow, MadeSlot, RowState};
use crate::lists::devices::{Devices, parts};
use crate::lists::file::Row;
use crate::plc::kept::Plc;
use crate::plc::node::{self, NodeRef, SlotKind, SlotType};
use crate::plc::types::NewSlot;
use crate::plc::{channels, iolist, signals, tagtable};

/// A channel: its slot's device and its place in it.
type Chan = (DeviceId, u32);

/// What the project's PLC says before the list: each channel's address, and the PLC variables in use.
#[derive(Debug, Default)]
pub(crate) struct Known {
    by_address: HashMap<String, Chan>,
    address_of: HashMap<Chan, String>,
    variables: Vec<(Option<DeviceId>, Chan, String)>,
}

impl Known {
    pub(crate) fn of(plc: &Plc) -> Known {
        let mut out = Known::default();
        for slot in iolist::slots_in_order(plc) {
            let node = match slot.node {
                NodeRef::Node(r) => Some(r),
                _ => None,
            };
            for i in iolist::indexes(slot) {
                let at = (slot.id, i);
                if let Some(a) = plc.address_of(slot.id, i).0.and_then(|a| tagtable::key_of(&a)) {
                    out.by_address.entry(a.clone()).or_insert(at);
                    out.address_of.insert(at, a);
                }
                if let Some(v) = slot.chans.get(&i).and_then(|x| x.plc_variable.as_deref()) {
                    out.variables.push((node, at, signals::name_key(v)));
                }
            }
        }
        out
    }
}

/// Where a row's channel is, as its cells say.
#[derive(Debug, Clone, Copy)]
enum Target {
    /// A slot of a node by its number, and the channel's number.
    Slot(DeviceId, u32, Option<u32>),
    Channel(Chan),
}

/// The rows that name a slot its node has not.
#[derive(Debug, Default)]
struct Wanted {
    rows: Vec<usize>,
    /// The PLC types they give.
    types: Vec<SlotType>,
    /// The highest channel number they give.
    last: Option<u32>,
}

/// The planning of an I/O list.
pub(crate) struct IoRows<'a, 'd> {
    devices: &'a mut Devices<'d>,
    high: &'a mut TagHigh,
    known: Known,
    at: &'a Headings,
    out: Vec<ListRow>,
    /// The nodes met, by the text that named them.
    nodes: HashMap<String, Result<DeviceId, CmdError>>,
    /// The slots each node has.
    slots: HashMap<(DeviceId, u32), DeviceId>,
    made: Vec<MadeSlot>,
    made_ids: HashSet<DeviceId>,
}

fn refused<T>(words: String) -> Result<T, CmdError> {
    Err(CmdError::refused(words))
}

/// A whole number, as a slot or a channel is written.
fn number(text: &str, what: &str) -> Result<u32, CmdError> {
    text.trim().parse::<u32>().or_else(|_| refused(format!("{} is not a {what} number.", ecad_model::naming::text::clip(text, 32))))
}

impl<'a, 'd> IoRows<'a, 'd> {
    pub(crate) fn new(devices: &'a mut Devices<'d>, high: &'a mut TagHigh, known: Known, at: &'a Headings) -> Self {
        let mut slots = HashMap::new();
        for r in node::nodes(&devices.work) {
            slots.extend(node::slots_naming(&devices.work, r).into_iter().filter_map(|(c, s)| Some(((r, s?), c))));
        }
        IoRows { devices, high, known, at, out: Vec::new(), nodes: HashMap::new(), slots, made: Vec::new(), made_ids: HashSet::new() }
    }

    /// The cell of `field` in `row`, when the list has that column and the row a value.
    fn cell<'r>(&self, row: &'r Row, field: F) -> Option<&'r str> {
        self.at.at(field).map(|i| row.cell(i)).filter(|t| !t.is_empty())
    }

    /// Say of row `k` that its cell of `field` (none: the row) did not go in.
    fn problem(&mut self, k: usize, field: Option<F>, words: String) {
        let column = field.and_then(|f| self.at.at(f)).map(letter);
        if let Some(r) = self.out.get_mut(k) {
            r.problems.push(CellProblem { column, words });
        }
    }

    fn change(&mut self, k: usize, change: FieldChange) {
        if let Some(r) = self.out.get_mut(k) {
            r.changes.push(change);
        }
    }

    /// Every row of the list, those of `left_out` only named; and the slots made.
    pub(crate) fn rows(mut self, rows: &[&Row], left_out: &BTreeSet<u32>) -> (Vec<ListRow>, Vec<MadeSlot>) {
        // Whether each row makes something, whatever it changes.
        let mut makes = vec![false; rows.len()];
        let mut open: Vec<usize> = Vec::new();
        for (k, r) in rows.iter().enumerate() {
            let name = self.cell(r, F::Tag).map(|t| ecad_model::naming::text::clip(t, 60));
            let state = if left_out.contains(&r.number) { RowState::LeftOut } else { RowState::Same };
            self.out.push(ListRow { row: r.number, state, name, ..ListRow::default() });
            if state != RowState::LeftOut {
                open.push(k);
                // A slot added here never takes a tag that the list names.
                for f in [F::Node, F::Tag] {
                    if let Some(text) = self.cell(r, f) {
                        self.high.note(text);
                    }
                }
            }
        }
        // The nodes.
        let mut types: HashMap<usize, SlotType> = HashMap::new();
        open.retain(|k| {
            let Some(r) = rows.get(*k) else { return false };
            let Some(text) = self.cell(r, F::PlcType) else { return true };
            match SlotType::read(text) {
                Some(SlotType(t)) if self.adds_node(r, &t) => {
                    match self.node(*k, r, &t) {
                        Ok(new) => {
                            if let Some(m) = makes.get_mut(*k) {
                                *m = new;
                            }
                        }
                        Err((f, e)) => {
                            self.problem(*k, f, e.to_string());
                            self.unread(*k);
                        }
                    }
                    false
                }
                Some(t) => {
                    types.insert(*k, t);
                    true
                }
                None => {
                    let words = format!("{} is not a PLC type: {}.", ecad_model::naming::text::clip(text, 32), SlotType::WORDS.join(", "));
                    self.problem(*k, Some(F::PlcType), words);
                    true
                }
            }
        });
        // The devices.
        let mut of_row: HashMap<usize, DeviceId> = HashMap::new();
        for k in &open {
            let Some(r) = rows.get(*k) else { continue };
            if let Some((id, new)) = self.device(*k, r) {
                of_row.insert(*k, id);
                if let Some(m) = makes.get_mut(*k) {
                    *m = new;
                }
            }
        }
        // Where each row's channel is, and the slots to make.
        let mut targets: Vec<(usize, Target)> = Vec::new();
        let mut wanted: Vec<((DeviceId, u32), Wanted)> = Vec::new();
        let mut place_of: HashMap<(DeviceId, u32), usize> = HashMap::new();
        for k in &open {
            let Some(r) = rows.get(*k) else { continue };
            let target = match self.target(r) {
                Ok(t) => t,
                Err((f, e)) => {
                    self.problem(*k, f, e.to_string());
                    self.nothing(*k, of_row.contains_key(k));
                    continue;
                }
            };
            if let Target::Slot(node, slot_number, channel) = target
                && !self.slots.contains_key(&(node, slot_number))
            {
                let i = *place_of.entry((node, slot_number)).or_insert_with(|| {
                    wanted.push(((node, slot_number), Wanted::default()));
                    wanted.len() - 1
                });
                let given = types.get(k).cloned().or_else(|| self.kind_as_type(r));
                if let Some((_, w)) = wanted.get_mut(i) {
                    w.rows.push(*k);
                    w.last = w.last.max(channel);
                    if let Some(t) = given
                        && !w.types.contains(&t)
                    {
                        w.types.push(t);
                    }
                }
            }
            targets.push((*k, target));
        }
        let mut no_slot: HashSet<usize> = HashSet::new();
        for ((node, slot_number), w) in wanted {
            match self.make_slot(node, slot_number, &w) {
                Ok(()) => {
                    if let Some(m) = w.rows.first().and_then(|k| makes.get_mut(*k)) {
                        *m = true;
                    }
                }
                Err((f, e)) => {
                    for k in w.rows {
                        self.problem(k, Some(f), e.to_string());
                        self.nothing(k, of_row.contains_key(&k));
                        no_slot.insert(k);
                    }
                }
            }
        }
        // The channels.
        let mut met: HashMap<Chan, u32> = HashMap::new();
        let mut here: Vec<(usize, Chan)> = Vec::new();
        for (k, target) in targets {
            let Some(r) = rows.get(k).filter(|_| !no_slot.contains(&k)) else { continue };
            match self.channel(k, r, target, types.get(&k)) {
                Ok(None) => {}
                Ok(Some(c)) => {
                    if let Some(first) = met.get(&c) {
                        let words = format!("{} is in row {first} already.", channels::channel_words(&self.devices.work, c.0, c.1));
                        self.problem(k, Some(F::Channel), words);
                        self.nothing(k, of_row.contains_key(&k));
                        continue;
                    }
                    met.insert(c, r.number);
                    here.push((k, c));
                    if self.made_ids.contains(&c.0)
                        && let Some(m) = makes.get_mut(k)
                    {
                        *m = true;
                    }
                    self.say(k, r, c, of_row.get(&k).copied());
                }
                Err((f, e)) => {
                    self.problem(k, Some(f), e.to_string());
                    self.nothing(k, of_row.contains_key(&k));
                }
            }
        }
        self.variables(rows, &here);
        for (r, makes) in self.out.iter_mut().zip(makes) {
            if matches!(r.state, RowState::LeftOut | RowState::Unread) {
                continue;
            }
            r.changes.sort_by_key(|c| c.field);
            r.state = match (makes, r.changes.is_empty()) {
                (true, _) => RowState::New,
                (false, true) => RowState::Same,
                (false, false) => RowState::Changed,
            };
        }
        (self.out, self.made)
    }

    fn unread(&mut self, k: usize) {
        if let Some(r) = self.out.get_mut(k) {
            r.state = RowState::Unread;
        }
    }

    /// Row `k`'s channel did not go in: the row is not read, unless its device did.
    fn nothing(&mut self, k: usize, device: bool) {
        if !device {
            self.unread(k);
        }
    }

    /// Whether a row of PLC type `t` is about a node: a CPU or a coupler with no slot number given.
    fn adds_node(&self, r: &Row, t: &ecad_model::objects::plc::PlcType) -> bool {
        SlotKind::of_stated(t).starts_node() && self.cell(r, F::Slot).is_none()
    }

    /// The node a row of PLC type `t` names, added with a slot of that type when the project has not got it. Whether it was.
    fn node(&mut self, k: usize, r: &Row, t: &ecad_model::objects::plc::PlcType) -> Result<bool, (Option<F>, CmdError)> {
        let field = if self.cell(r, F::Node).is_some() { F::Node } else { F::Tag };
        let Some(text) = self.cell(r, field) else { return Err((None, CmdError::refused("A node needs its tag."))) };
        let failed = |e| (Some(field), e);
        let had = node::node_named(&self.devices.work, text);
        let (id, new) = match had {
            Ok(id) => (id, false),
            Err(_) => {
                let slot = self.new_slot(t.clone()).map_err(|e| (Some(F::PlcType), e))?;
                let node = self.devices.node_of(text, slot).map_err(failed)?;
                self.slots.insert((node, 0), slot);
                (node, true)
            }
        };
        self.nodes.clear();
        if let Some(o) = self.out.get_mut(k) {
            o.name = tag_shown_of(&self.devices.work, id);
        }
        for f in [F::Description, F::Function, F::Location] {
            self.device_field(k, r, id, f);
        }
        Ok(new)
    }

    /// Set `field` of device `id` as row `k` says.
    fn device_field(&mut self, k: usize, r: &Row, id: DeviceId, field: F) {
        let Some(text) = self.cell(r, field) else { return };
        match self.devices.field(id, field, text, None, false) {
            Ok(Some(c)) => self.change(k, c),
            Ok(None) => {}
            Err(e) => self.problem(k, Some(field), e.to_string()),
        }
    }

    /// The device row `k` names, and whether this row makes it.
    fn device(&mut self, k: usize, r: &Row) -> Option<(DeviceId, bool)> {
        let (function, location, bare) = parts(self.cell(r, F::Tag)?);
        match self.devices.tagged(bare, r.number) {
            Ok((id, new)) => {
                if let Some(o) = self.out.get_mut(k) {
                    o.name = tag_shown_of(&self.devices.work, id);
                }
                for (f, said) in [(F::Function, function), (F::Location, location)] {
                    if self.cell(r, f).is_none()
                        && let Some(said) = said
                    {
                        match self.devices.field(id, f, said, None, false) {
                            Ok(c) => c.into_iter().for_each(|c| self.change(k, c)),
                            Err(e) => self.problem(k, Some(F::Tag), e.to_string()),
                        }
                    }
                }
                for f in [F::Symbol, F::Function, F::Location] {
                    self.device_field(k, r, id, f);
                }
                Some((id, new && self.devices.first_met(id) == Some(r.number)))
            }
            Err(e) => {
                self.problem(k, Some(F::Tag), e.to_string());
                None
            }
        }
    }

    /// The kind in a row's Signal cell (`DI`) as the PLC type of a slot of it.
    fn kind_as_type(&self, r: &Row) -> Option<SlotType> {
        let kind = signals::kind_named(self.cell(r, F::Signal)?).ok()?;
        SlotType::read(signals::kind_code(kind))
    }

    /// The channel row `r` names: by its slot number, else by its address.
    fn target(&mut self, r: &Row) -> Result<Target, (Option<F>, CmdError)> {
        let Some(slot_number) = self.cell(r, F::Slot) else {
            let Some(address) = self.cell(r, F::Address) else {
                return Err((None, CmdError::refused("It names no slot and no address, so its channel is not assigned.")));
            };
            let found = tagtable::key_of(address).and_then(|a| self.known.by_address.get(&a));
            return found.map(|c| Target::Channel(*c)).ok_or_else(|| {
                let a = ecad_model::naming::text::clip(address, 32);
                (Some(F::Address), CmdError::not_found("channel", format!("No channel has the address {a}: give its node, slot and channel.")))
            });
        };
        let node = self.node_of(self.cell(r, F::Node).unwrap_or_default()).map_err(|e| (Some(F::Node), e))?;
        let slot_number = node::read_slot_number(slot_number).map_err(|e| (Some(F::Slot), e))?;
        let types = self.cell(r, F::PlcType).and_then(SlotType::read).map(|t| SlotKind::of_stated(&t.0));
        let (first, last) = node::places(&self.devices.work, node, types.or_else(|| self.slot_type(node, slot_number)));
        if !(first..=last).contains(&slot_number) {
            let words = format!("{} has slots {first} to {last}.", tag_words(&self.devices.work, node));
            return Err((Some(F::Slot), CmdError::refused(words)));
        }
        let channel = self.cell(r, F::Channel).map(|t| number(t, "channel")).transpose().map_err(|e| (Some(F::Channel), e))?;
        Ok(Target::Slot(node, slot_number, channel))
    }

    /// The type of the slot at `slot_number` of `node`.
    fn slot_type(&self, node: DeviceId, slot_number: u32) -> Option<SlotKind> {
        crate::plc::slot_kind_of(&self.devices.work, *self.slots.get(&(node, slot_number))?)
    }

    /// The node `text` names; blank: the project's only one.
    fn node_of(&mut self, text: &str) -> Result<DeviceId, CmdError> {
        if let Some(n) = self.nodes.get(text) {
            return n.clone();
        }
        let doc = &self.devices.work;
        let node = match text {
            "" => match node::nodes(doc).as_slice() {
                [one] => Ok(*one),
                [] => refused("The project has no node. Give the list a row with the node's tag and the PLC type CPU, or add it in PLC.".into()),
                several => refused(format!("The project has {} nodes: say which.", several.len())),
            },
            _ if crate::devices::tags::device_named(doc, text).is_err() => refused(format!(
                "The project has no node {}. Give the list a row with its tag and the PLC type CPU, or add it in PLC.",
                ecad_model::naming::text::clip(text, 32)
            )),
            _ => node::node_named(doc, text),
        };
        self.nodes.insert(text.to_string(), node.clone());
        node
    }

    /// A new slot of type `stated`, in no node yet.
    fn new_slot(&mut self, stated: ecad_model::objects::plc::PlcType) -> Result<DeviceId, CmdError> {
        let starter = SlotKind::of_stated(&stated).drawn_as().map(crate::symbols::catalogue::starter);
        let starter = starter.ok_or(CmdError::refused("No symbol for that type."))?;
        let prefix = crate::devices::prefix_for(&self.devices.work, starter);
        let given = self.high.next_auto_in(&self.devices.work, &prefix)?;
        self.devices.made(&given, starter, Some(NewSlot { plc_type: Some(stated), ..NewSlot::default() }))
    }

    /// Add slot `slot` to `node`, of the type its rows give and with the channels they need.
    fn make_slot(&mut self, node: DeviceId, slot_number: u32, w: &Wanted) -> Result<(), (F, CmdError)> {
        let who = tag_words(&self.devices.work, node);
        let (stated, of) = match w.types.as_slice() {
            [SlotType(t)] => (t.clone(), SlotKind::of_stated(t)),
            [] => return Err((F::Slot, CmdError::refused(format!("{who} has no slot {slot_number}: give its PLC type to have it added.")))),
            several => {
                let types: Vec<String> = several.iter().map(SlotType::text).collect();
                let words = format!("The rows of {who} slot {slot_number} say {}: add that slot in PLC first.", types.join(" and "));
                return Err((F::PlcType, CmdError::refused(words)));
            }
        };
        let failed = |e| (F::PlcType, e);
        let id = self.new_slot(stated).map_err(failed)?;
        let mut ops: Vec<Op> = Vec::new();
        node::put_new_slot(&self.devices.work, &mut ops, id, node, slot_number);
        for op in &ops {
            self.devices.put(op).map_err(failed)?;
        }
        // As many channels as the rows need, when that is more than the type starts with.
        let first = channels::first_number(&self.devices.work, id);
        let has = node::channel_count(&self.devices.work, id);
        let needs = w.last.map_or(0, |n| n.saturating_sub(first).saturating_add(1));
        if has > 0
            && needs > has
            && let Ok(n) = u16::try_from(needs)
            && n <= ecad_model::objects::plc::MAX_CHANNELS
        {
            let mut ops: Vec<Op> = Vec::new();
            crate::plc::edit::slot(&self.devices.work, &mut ops, id, |m| {
                m.set_channel_count(n);
            });
            for op in &ops {
                self.devices.put(op).map_err(failed)?;
            }
        }
        self.slots.insert((node, slot_number), id);
        self.made_ids.insert(id);
        self.made.push(MadeSlot {
            tag: tag_words(&self.devices.work, id),
            node: who,
            slot_number,
            plc_type: node::type_name_of(&self.devices.work, id, of),
            channels: node::channel_count(&self.devices.work, id),
        });
        Ok(())
    }

    /// Row `k`'s channel, once its slot is there; none for a row that is about a slot only.
    fn channel(&mut self, k: usize, r: &Row, target: Target, stated: Option<&SlotType>) -> Result<Option<Chan>, (F, CmdError)> {
        let (slot, number) = match target {
            Target::Channel((slot, i)) => {
                let n = i + channels::first_number(&self.devices.work, slot);
                (slot, Some(n))
            }
            Target::Slot(node, slot_number, channel) => {
                let none = || (F::Slot, CmdError::not_found("slot", "That slot is not there."));
                (*self.slots.get(&(node, slot_number)).ok_or_else(none)?, channel)
            }
        };
        let doc = &self.devices.work;
        let node = match node::node_ref(doc, slot) {
            NodeRef::Node(r) => Some(tag_words(doc, r)),
            _ => None,
        };
        let place = ListPlace { node, slot_number: node::slot_number_of(doc, slot), channel: number };
        let of = crate::plc::slot_kind_of(doc, slot);
        let other = stated.filter(|t| of != Some(SlotKind::of_stated(&t.0)));
        let (first, n) = (channels::first_number(doc, slot), node::channel_count(doc, slot));
        let who = tag_words(doc, slot);
        if let Some(o) = self.out.get_mut(k) {
            o.place = Some(place);
        }
        let Some(number) = number else {
            // The row adds or names the slot; anything it says of a channel has none to go to.
            for f in [F::Description, F::Signal, F::Range, F::Address, F::PlcVariable, F::SafeState] {
                if self.cell(r, f).is_some() && !(f == F::Signal && self.kind_as_type(r).is_some()) {
                    self.problem(k, Some(f), "Say which channel this is of.".into());
                }
            }
            return Ok(None);
        };
        let i = match number.checked_sub(first) {
            Some(i) if i < n => i,
            _ if n == 0 => return Err((F::Channel, CmdError::refused(format!("{who} has no channels.")))),
            _ => {
                let last = first.saturating_add(n).saturating_sub(1);
                return Err((F::Channel, CmdError::refused(format!("{who} has channels {first} to {last}."))));
            }
        };
        let kind = channels::field(&self.devices.work, slot, i, signals::KIND);
        if let Some(t) = other
            && kind.as_deref() != Some(t.text().as_str())
        {
            let is = of.map(|t| node::type_name_of(&self.devices.work, slot, t)).unwrap_or_default();
            self.problem(k, Some(F::PlcType), format!("{who} is {is}: a list does not change a slot's type."));
        }
        Ok(Some((slot, i)))
    }

    /// Set what row `k` says of its channel; its PLC variable comes after, once every row's is known.
    fn say(&mut self, k: usize, r: &Row, (slot, i): Chan, device: Option<DeviceId>) {
        let has = |x: &Self, what| channels::field(&x.devices.work, slot, i, what);
        if let Some(text) = self.cell(r, F::Description) {
            self.set(k, F::Description, (slot, i), "text", text);
        } else if let Some(tag) = device.and_then(|d| tag_shown_of(&self.devices.work, d))
            && has(self, "text").is_none()
        {
            // With no words of its own, the channel says which device is to be wired to it.
            self.set(k, F::Description, (slot, i), "text", &tag);
        }
        if let Some(text) = self.cell(r, F::Signal) {
            match (signals::kind_named(text), has(self, signals::KIND)) {
                (Ok(kind), Some(is)) if signals::kind_code(kind) != is => {
                    let who = channels::channel_words(&self.devices.work, slot, i);
                    self.problem(k, Some(F::Signal), format!("{who} is {is}: a list does not change that."));
                }
                (Ok(_), _) => {}
                (Err(_), _) => self.set(k, F::Signal, (slot, i), signals::SIGNAL, text),
            }
        }
        if let Some(text) = self.cell(r, F::Range) {
            self.set(k, F::Range, (slot, i), signals::RANGE, text);
        }
        if let Some(text) = self.cell(r, F::SafeState) {
            self.set(k, F::SafeState, (slot, i), signals::SAFE, text);
        }
        if let Some(text) = self.cell(r, F::Address) {
            // The address it has anyway is not typed over it.
            let key = tagtable::key_of(text);
            if key.is_none() || self.known.address_of.get(&(slot, i)) != key.as_ref() {
                self.set(k, F::Address, (slot, i), "address", text);
            }
        }
    }

    /// Set `what` of a channel to `text`, as row `k`'s `field` says.
    fn set(&mut self, k: usize, field: F, (slot, i): Chan, what: &str, text: &str) {
        let from = channels::field(&self.devices.work, slot, i, what);
        let mut ops: Vec<Op> = Vec::new();
        let done = channels::ch_value(what, Some(text))
            .and_then(|v| channels::set_field(&self.devices.work, &mut ops, slot, i, what, v.as_deref()))
            .and_then(|()| ops.iter().try_for_each(|op| self.devices.put(op)));
        if let Err(e) = done {
            self.problem(k, Some(field), e.to_string());
            return;
        }
        self.devices.touched(slot);
        let to = channels::field(&self.devices.work, slot, i, what);
        if to != from {
            self.change(k, FieldChange { field, from, to: to.unwrap_or_default() });
        }
    }

    /// Set the PLC variables of the rows in `here`. A PLC has each name once: where two channels would have one, the
    /// channel that has it, else the first row, keeps it.
    fn variables(&mut self, rows: &[&Row], here: &[(usize, Chan)]) {
        /// Who has a name: a channel that has it already (no row), or the row that gives it.
        type Who = (Option<usize>, Chan);
        let mut wants: HashMap<Chan, (usize, String)> = HashMap::new();
        for (k, c) in here {
            let Some(text) = rows.get(*k).and_then(|r| self.cell(r, F::PlcVariable)) else { continue };
            match signals::variable_value(Some(text)) {
                Ok(Some(v)) => {
                    wants.insert(*c, (*k, v));
                }
                Ok(None) => {}
                Err(e) => self.problem(*k, Some(F::PlcVariable), e.to_string()),
            }
        }
        if wants.is_empty() {
            return;
        }
        let known = std::mem::take(&mut self.known.variables);
        let had: HashMap<Chan, &str> = known.iter().map(|(_, c, v)| (*c, v.as_str())).collect();
        let node = |x: &Self, c: Chan| match node::node_ref(&x.devices.work, c.0) {
            NodeRef::Node(r) => Some(r),
            _ => None,
        };
        let mut by_name: HashMap<(Option<DeviceId>, String), BTreeSet<Who>> = HashMap::new();
        for (n, c, v) in known.iter().filter(|(_, c, _)| !wants.contains_key(c)) {
            by_name.entry((*n, v.clone())).or_default().insert((None, *c));
        }
        for (c, (k, v)) in &wants {
            // A channel that has the name already stands before any row that gives it.
            let key = signals::name_key(v);
            let row = (had.get(c) != Some(&key.as_str())).then_some(*k);
            by_name.entry((node(self, *c), key)).or_default().insert((row, *c));
        }
        let mut twice: Vec<(Option<DeviceId>, String)> = by_name.iter().filter(|(_, w)| w.len() > 1).map(|(n, _)| n.clone()).collect();
        twice.sort();
        while let Some(name) = twice.pop() {
            let Some(who) = by_name.get_mut(&name) else { continue };
            let mut back: Vec<Chan> = Vec::new();
            while who.len() > 1
                && let Some((Some(k), c)) = who.last().copied()
            {
                who.pop_last();
                let first = who.first().map(|(_, c)| channels::channel_words(&self.devices.work, c.0, c.1)).unwrap_or_default();
                if let Some(r) = self.out.get_mut(k) {
                    let column = self.at.at(F::PlcVariable).map(letter);
                    r.problems.push(CellProblem { column, words: format!("{first} has this PLC variable: a PLC has each once.") });
                }
                wants.remove(&c);
                back.push(c);
            }
            // A channel that keeps its old name may now share it with a row that was to take it.
            for c in back {
                if let Some(v) = had.get(&c) {
                    let name = (name.0, (*v).to_string());
                    by_name.entry(name.clone()).or_default().insert((None, c));
                    twice.push(name);
                }
            }
        }
        for (k, c) in here {
            if let Some((_, v)) = wants.get(c) {
                self.set(*k, F::PlcVariable, *c, signals::PLC_VARIABLE, v);
            }
        }
    }
}
