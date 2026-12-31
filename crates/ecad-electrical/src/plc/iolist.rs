//! The I/O list: one row per channel of every slot with channels, drawn or not, as `iolist` (read only) and as a report
//! ([`ecad_model::objects::report::IO_LIST`]).
//!
//! # Semantics
//! - A report grouped by slot is headed by the node and the slot ([`crate::plc::sheets::full_heading`]); a file says both on
//!   every row. In a place, it has the channels of the nodes there.
//! - On the page a terminal, its wire and where that goes start on the same line, a typed address is marked `*`, and a channel
//!   spare or not used says so; a file has each in a column of its own.
//! - Order: nodes by tag, their slots by slot number, then slots in no node by tag; channels by index.
//!   A slot lists its channels `0..count` and any channel drawn or described beyond them.
//! - Rows are derived from the kept `crate::plc::Plc` model and the document at the moment they are
//!   asked for; the list and `iolist` callers redraw only when the model says a slot
//!   changed (`crate::plc::Plc::rows_changed`).
//! - `editable` names the fields the PLC manager (2.8) will edit, and the command that writes each.

use ecad_model::Word;
use ecad_model::objects::fields::FieldId;
use ecad_model::objects::plc::ChannelSafety;
use ecad_model::objects::report::ChannelColumn;
use ecad_model::objects::signal_range::SignalRange;
use ecad_model::objects::slot_terminals::TerminalRole;
use ecad_model::{DeviceId, Document, PageId, Pt};
use std::borrow::Cow;
use std::collections::BTreeMap;

use crate::checks::shown::Place;
use crate::checks::{About, Fill, Sentence, marks};
use crate::language::{Language, Prints};
use crate::pages::generated::Goes;
use crate::plc::node::NodeRef;
use crate::plc::{ChannelState, SlotData, kept::Plc};
use crate::reports::kept::{Across, Judge, ListRows, Read, RowsOf, Under};
use crate::reports::{Cell, ReportColumn};

/// Said by the release when the project has no slot with channels.
pub const NO_SLOTS: &str = "No PLC slots with channels.";
/// Most targets one wire of a channel names, of the terminals it passes through and again of what it reaches.
pub(crate) const MAX_TARGETS: usize = 8;
/// The fields of a row the PLC manager edits, with the command that writes each.
pub(crate) const EDITABLE: [(&str, &str); 14] = [
    ("address", "plcchannel"),
    ("pins", "plcchannel"),
    ("text", "plcchannel"),
    ("plc_variable", "plcchannel"),
    ("safe", "plcchannel"),
    ("kind", "plcchannel"),
    ("signal", "plcchannel"),
    ("range", "plcchannel"),
    ("min", "plcchannel"),
    ("max", "plcchannel"),
    ("unit", "plcchannel"),
    ("safety", "plcchannel"),
    ("not_used", "plcchannel"),
    ("test_pulse", "testpulse"),
];

/// What a channel is wired to: another connection point on its nets.
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    pub device: String,
    pub point: String,
    pub place: String,
    /// A terminal or connector half, which the channel passes through.
    pub through: bool,
    /// Where it is drawn (a go-to).
    pub page: Option<PageId>,
    pub at: Option<Pt>,
}

/// What one net of a channel joins: the channel's terminals on it, its wire number and where it goes.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Landed {
    pub pins: Vec<(ecad_model::ChannelRole, String)>,
    pub wire: Option<String>,
    pub targets: Vec<Target>,
    /// How many connection points it reaches beyond those `targets` names.
    pub more: usize,
}

impl Landed {
    /// Whether a wire joins it to anything.
    fn is_wired(&self) -> bool {
        self.wire.is_some() || self.more > 0 || !self.targets.is_empty()
    }
}

/// One I/O row.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub slot: DeviceId,
    pub slot_tag: String,
    pub node: Option<String>,
    pub slot_number: Option<u32>,
    /// Its slot's PLC type.
    pub ty: String,
    /// The channel number shown, and its index.
    pub channel: u32,
    pub index: u32,
    pub address: Option<String>,
    pub address_out: Option<String>,
    pub typed: bool,
    /// Its points' terminals: those drawn, and of a channel not drawn those its slot's terminals say.
    pub pins: Vec<(ecad_model::ChannelRole, String)>,
    /// Its points, when it is drawn.
    pub points: Vec<ecad_model::ConnectionPointId>,
    /// Its slot's other terminals that serve it: its common, its supply, its shield.
    pub beside: Vec<(TerminalRole, String)>,
    /// Where they come from.
    pub terminals_from: crate::plc::terminals::Source,
    pub text: Option<String>,
    pub state: ChannelState,
    pub drawn: bool,
    /// Where its cell is (`105-C-2`), its page and point.
    pub place: Option<String>,
    pub page: Option<PageId>,
    pub at: Option<Pt>,
    pub targets: Vec<Target>,
    /// How many connection points it reaches beyond those `targets` names.
    pub more: usize,
    /// The number of the first of its wires.
    pub wire: Option<String>,
    /// Its wired terminals, one entry per net: `targets` and `more` split by the terminal they are on.
    pub landed: Vec<Landed>,
    /// The signal it carries.
    pub signal: Option<ecad_model::objects::plc::Signal>,
    /// What its value stands for, where that is said.
    pub range: Option<SignalRange>,
    /// Its slot has channels of other kinds too, so its own is said with its signal.
    pub mixed: bool,
    /// Stated not to be used.
    pub not_used: bool,
    /// What its description prints as when it has none: a channel not used, or a spare one, says so.
    pub filler: Option<String>,
    /// The PLC variable, the own safe state, and the default an
    /// output without one takes (`None` for inputs).
    pub plc_variable: Option<String>,
    pub safe: Option<String>,
    pub safe_default: Option<String>,
    /// The safe state the part fixes, which wins over both and is not set.
    pub safe_fixed: Option<&'static str>,
    /// Whether it is a safety channel, its own or its slot's (`None`: nobody says).
    pub safety: Option<ChannelSafety>,
    /// The test pulse it gives or expects.
    pub test_pulse: Option<crate::wires::pulses::Shown>,
    /// The Test column, always `None` for now.
    pub test: crate::plc::signals::TestState,
    /// Its slot's values of a PLC node's or slot's user fields.
    pub user: std::sync::Arc<ecad_model::UserValues>,
}

/// The placeholder a spare channel's PLC variable cell shows; it is not a variable.
pub const FREE: &str = "spare";

/// The cells of an I/O row a person edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Text,
    Variable,
    Safe,
    Address,
    Pins,
    /// The kind of its signal ([`crate::plc::signals::kind_named`]).
    Kind,
    /// The signal of its kind ([`crate::plc::signals::signal_named`]).
    Signal,
    /// What its value stands for: a part of it, or all of it at once (`0..10 bar`).
    Min,
    Max,
    Unit,
    /// `safety`, `standard`, or `slot` for as its slot is.
    Safety,
    /// `yes` or `no`.
    NotUsed,
}

impl crate::plc::commands::channel::PlcchannelParams {
    /// Take `value`, typed in the part `field` of a range: that part, or the whole range where it writes the ends of one
    /// (`0..10 bar`).
    pub fn give_range(&mut self, field: Field, value: &str) {
        use crate::commands::input::TextOrNumber;
        let v = value.trim();
        let given = (!v.is_empty()).then(|| v.to_string());
        match field {
            _ if SignalRange::has_ends(v) => self.range = Some(given),
            Field::Min => self.min = Some(given.map(TextOrNumber::Text)),
            Field::Max => self.max = Some(given.map(TextOrNumber::Text)),
            _ => self.unit = Some(given),
        }
    }
}

impl Row {
    /// The `plcchannel` line an edit of `field` to `value` writes, or `None`
    /// when the edit changes nothing or is refused: an input has no safe state, the placeholder of
    /// a free channel is not a PLC variable, the own safe state typed again changes nothing, and pins that
    /// are not `role:pin` pairs (see [`crate::fields::pin_pairs`]).
    #[must_use]
    pub fn edit_line(&self, field: Field, value: &str) -> Option<String> {
        use crate::commands::input::TextOrNumber;
        use crate::plc::commands::channel::{Plcchannel, PlcchannelParams};
        let v = value.trim();
        let text = |v: &str| Some((!v.is_empty()).then(|| v.to_string()));
        let mut p =
            PlcchannelParams { slot: self.slot.hex(), channel: Some(TextOrNumber::Number(self.channel.into())), ..PlcchannelParams::default() };
        match field {
            Field::Text => p.text = text(v),
            Field::Variable if self.plc_variable.is_none() && (v == FREE || v.is_empty()) => return None,
            Field::Variable => p.plc_variable = text(v),
            Field::Safe => {
                self.safe_default.as_ref()?;
                if self.safe.as_deref().is_some_and(|s| crate::plc::signals::safe_words(s) == v) {
                    return None;
                }
                p.safe = text(v);
            }
            Field::Address => {
                // The `*` that marks a typed address is not part of it.
                p.address = text(v.strip_suffix('*').unwrap_or(v).trim());
            }
            Field::Kind => p.kind = text(v),
            Field::Signal if self.signal.as_ref().is_some_and(|s| s.label() == v || s.text() == v) => return None,
            Field::Signal => p.signal = text(v),
            Field::Min | Field::Max | Field::Unit => {
                if self.shown(field) == v {
                    return None;
                }
                p.give_range(field, v);
            }
            Field::Safety => p.safety = text(v),
            Field::NotUsed => p.not_used = Some(ecad_model::naming::words::flag(v)?),
            Field::Pins => {
                let mut pins = BTreeMap::new();
                match self.pins.as_slice() {
                    [(role, _)] => {
                        pins.insert(ecad_model::Word::word(*role).to_string(), v.to_string());
                    }
                    many => {
                        let roles: Vec<ecad_model::ChannelRole> = many.iter().map(|(r, _)| *r).collect();
                        for (role, pin) in crate::fields::pin_pairs(v, &roles).ok()? {
                            pins.insert(role, pin);
                        }
                    }
                }
                if pins.is_empty() {
                    return None;
                }
                p.pins = Some(Some(pins));
            }
        }
        crate::commands::request::line::<Plcchannel>(&p).ok()
    }

    /// Whether its channel can have a range.
    pub fn has_range(&self) -> bool {
        self.signal.as_ref().is_some_and(|s| s.kind().has_range())
    }

    /// Whether its signal is known and is of a kind with no range (a digital one).
    pub fn lacks_range(&self) -> bool {
        self.signal.is_some() && !self.has_range()
    }

    /// Whether its signal is known and its slot has no state to put it in when it stops (an input).
    pub fn lacks_safe_state(&self) -> bool {
        self.signal.is_some() && self.safe_shown().is_none()
    }

    /// The part of its range that `field` shows: [`Field::Min`], [`Field::Max`] or [`Field::Unit`].
    pub fn shown(&self, field: Field) -> String {
        let Some(r) = &self.range else { return String::new() };
        match field {
            Field::Min => r.min.map(|v| v.to_string()),
            Field::Max => r.max.map(|v| v.to_string()),
            Field::Unit => r.unit.as_ref().map(|u| u.label().to_string()),
            Field::Text
            | Field::Variable
            | Field::Safe
            | Field::Address
            | Field::Pins
            | Field::Kind
            | Field::Signal
            | Field::Safety
            | Field::NotUsed => None,
        }
        .unwrap_or_default()
    }

    /// The safe state shown: what the part fixes, else the own one, else the default; and whether it is the default.
    pub fn safe_shown(&self) -> Option<(&str, bool)> {
        if let Some(s) = self.safe_fixed {
            return Some((s, false));
        }
        match (&self.safe, &self.safe_default) {
            (Some(s), _) => Some((s.as_str(), false)),
            (None, Some(d)) => Some((d.as_str(), true)),
            (None, None) => None,
        }
    }

    /// Whether it is stated to be a safety channel, itself or by its slot.
    pub fn is_safety(&self) -> bool {
        self.safety == Some(ChannelSafety::Safety)
    }

    /// What it is, as its checks are looked for: its points, or the channel itself while it is not drawn.
    pub fn of(&self) -> marks::Row {
        place_of(&self.points, self.slot, self.index)
    }

    /// A spare channel.
    pub fn is_free(&self) -> bool {
        self.state.is_free()
    }
}

/// What the channel of these `points` is, as its checks are looked for.
fn place_of(points: &[ecad_model::ConnectionPointId], slot: DeviceId, index: u32) -> marks::Row {
    if points.is_empty() {
        return vec![Place::Channel(slot, index)];
    }
    points.iter().map(|t| About::ConnectionPoint(*t).into()).collect()
}

/// What channel `index` of `slot` is, as its checks are looked for: the same as [`Row::of`] for a list with rows of its own.
pub fn row_of(doc: &Document, slot: DeviceId, index: u32) -> marks::Row {
    place_of(&super::copies(doc, slot, index).concat(), slot, index)
}

/// The place of a symbol representation, in the project's reference style.
pub(crate) fn rep_place(doc: &Document, r: &ecad_model::Representation) -> (Option<String>, Option<Pt>) {
    let at = crate::devices::tags::rep_definition(doc, r).map(|(_, pl)| pl.origin).or_else(|| r.connection_points.values().next().copied());
    let place = at
        .and_then(|a| ecad_model::connectivity::wiring::place(doc, r.page, a))
        .map(|p| p.text(doc.settings().reference_style()))
        .or_else(|| Some(crate::references::cables::page_number_words(doc, r.page)));
    (place, at)
}

/// The slots with channels in list order.
pub fn slots_in_order(plc: &Plc) -> Vec<&SlotData> {
    let mut out: Vec<&SlotData> = Vec::new();
    for r in plc.nodes_by_tag() {
        out.extend(plc.slots_of(r.id).into_iter().filter(|c| c.has_channels));
    }
    out.extend(plc.no_node_by_tag().into_iter().filter_map(|c| plc.slots.get(&c)).filter(|c| c.has_channels));
    out
}

/// The indexes a slot lists: `0..count` and any channel drawn or described beyond.
pub fn indexes(slot: &SlotData) -> Vec<u32> {
    let mut v: std::collections::BTreeSet<u32> = (0..slot.channels).collect();
    v.extend(slot.chans.keys().copied());
    v.into_iter().collect()
}

/// Slot `slot`'s rows.
pub fn rows_of(doc: &Document, plc: &Plc, slot: &SlotData) -> Vec<Row> {
    let conn = doc.connectivity();
    let node = match slot.node {
        NodeRef::Node(r) => plc.nodes.get(&r).map(|x| x.tag.clone()),
        _ => None,
    };
    let mut out = Vec::new();
    let user = std::sync::Arc::new(doc.devices().get(&slot.id).map(|d| d.user.clone()).unwrap_or_default());
    let mixed = slot.is_mixed();
    let lang = Language::of(doc);
    let word = |e| lang.own(doc, e);
    let (spare, not_used) = (word(&crate::defaults::plc::SPARE_TEXT), word(&crate::defaults::plc::NOT_USED_TEXT));
    for i in indexes(slot) {
        let ch = slot.chans.get(&i);
        let signal = slot.signal(i);
        let kind = signal.map(ecad_model::objects::plc::Signal::kind);
        let safe_default = kind.and_then(|k| slot.safe_defaults.for_kind(k)).map(str::to_string);
        let (address, typed) = plc.address_of(slot.id, i);
        let address_out = if signal.is_some_and(goes_both_ways) { plc.automatic(slot.id, i, true) } else { None };
        let mut pins: Vec<(ecad_model::ChannelRole, String)> =
            ch.map(|c| c.points.iter().map(|(r, _, p)| (*r, p.clone())).collect()).unwrap_or_default();
        if pins.is_empty() {
            pins = crate::plc::terminals::pins(doc, slot.id, i);
        }
        let (place, page, at) = match ch.and_then(|c| c.cells.first()).and_then(|(rid, _, _)| doc.representations().get(rid)) {
            Some(r) => {
                let (p, a) = rep_place(doc, r);
                (p, Some(r.page), a)
            }
            None => (None, None, None),
        };
        let mut targets = Vec::new();
        let mut more = 0usize;
        let mut nets = Vec::new();
        let mut landed: Vec<Landed> = Vec::new();
        for (role, t, pin) in ch.map(|c| c.points.as_slice()).unwrap_or_default() {
            let Some(id) = conn.net_of_connection_point(*t) else { continue };
            let Some(net) = conn.net(id) else { continue };
            // Two of its terminals joined to each other go to the same places: said once.
            if let Some(l) = nets.iter().position(|n| *n == id).and_then(|i| landed.get_mut(i)) {
                l.pins.push((*role, pin.clone()));
                continue;
            }
            nets.push(id);
            let mut land =
                Landed { pins: vec![(*role, pin.clone())], wire: ecad_model::connectivity::wiring::number_seen(doc, net), ..Landed::default() };
            for o in &net.connection_points {
                let Some(term) = doc.connection_points().get(o) else { continue };
                if term.device() == Some(slot.id) {
                    continue;
                }
                // A junction or continuation is not a target.
                let Some(device) = term.device().filter(|c| crate::devices::tags::tag_of(doc, *c).is_some()) else {
                    continue;
                };
                // Pass-throughs and end devices are capped apart, so terminals never
                // crowd out what the channel drives, and no wire (a common return, say) crowds out another.
                let through = crate::plc::signals::is_pass_through(doc, device);
                if land.targets.iter().filter(|t| t.through == through).count() >= MAX_TARGETS {
                    more = more.saturating_add(1);
                    land.more = land.more.saturating_add(1);
                    continue;
                }
                let shown = doc.representations_showing(*o).next();
                let (place, at) = shown.map(|(_, r)| rep_place(doc, r)).unwrap_or((None, None));
                let at = shown.and_then(|(_, r)| r.connection_points.get(o).copied()).or(at);
                let target = Target {
                    device: crate::devices::tags::tag_words(doc, device),
                    point: crate::terminal_strips::terminal_blocks::connection_point_name(doc, *o),
                    place: place.unwrap_or_default(),
                    through,
                    page: shown.map(|(_, r)| r.page),
                    at,
                };
                land.targets.push(target.clone());
                targets.push(target);
            }
            in_order(&mut land.targets);
            landed.push(land);
        }
        in_order(&mut targets);
        landed.retain(Landed::is_wired);
        let text = ch.and_then(|c| c.text.clone());
        let plc_variable = ch.and_then(|c| c.plc_variable.clone());
        out.push(Row {
            user: user.clone(),
            slot: slot.id,
            slot_tag: slot.tag.clone(),
            node: node.clone(),
            slot_number: matches!(slot.node, NodeRef::Node(_)).then_some(slot.slot_number).flatten(),
            ty: slot.type_code(),
            channel: i.saturating_add(slot.first),
            index: i,
            address,
            address_out,
            typed,
            pins,
            points: ch.map(|c| c.points.iter().map(|(_, t, _)| *t).collect()).unwrap_or_default(),
            beside: crate::plc::terminals::beside(doc, slot.id, i),
            terminals_from: slot.terminals_from,
            state: slot.state(i),
            text,
            safe: ch.and_then(|c| c.safe.clone()).filter(|_| safe_default.is_some()),
            safe_default,
            safe_fixed: kind.and_then(|k| crate::plc::signals::safe_fixed(k, slot.safety_of(i))),
            safety: slot.safety_of(i),
            test_pulse: crate::wires::pulses::of_channel(doc, slot.id, i),
            range: ch.and_then(|c| c.range.clone()),
            signal: signal.cloned(),
            mixed,
            not_used: slot.is_not_used(i),
            filler: if slot.is_not_used(i) { Some(not_used.clone()) } else { (slot.state(i).is_free()).then(|| spare.clone()) },
            plc_variable,
            test: crate::plc::signals::TestState::None,
            drawn: ch.is_some_and(|c| !c.points.is_empty()),
            place,
            page,
            at,
            targets,
            more,
            wire: landed.iter().find_map(|l| l.wire.clone()),
            landed,
        });
    }
    out
}

/// Targets by device and connection point, each once.
fn in_order(targets: &mut Vec<Target>) {
    targets.sort_by(|a, b| (a.device.as_str(), a.point.as_str()).cmp(&(b.device.as_str(), b.point.as_str())));
    targets.dedup();
}

/// `+:1 -:5` (one column for the CSV and the page).
pub fn pins_words(pins: &[(ecad_model::ChannelRole, String)]) -> String {
    if pins.len() == 1 {
        return pins.first().map(|(_, p)| p.clone()).unwrap_or_default();
    }
    roles_words(pins)
}

/// The terminals of channel `r`: its points', then its slot's others that serve it (`1, 2 supply out, 9 common`).
pub fn terminals_words(r: &Row) -> Sentence {
    let pins = Some(pins_words(&r.pins)).filter(|p| !p.is_empty()).map(Sentence::subject);
    Sentence::subject(Fill::Saids(pins.into_iter().chain(crate::plc::terminals::beside_words(&r.beside)).collect()))
}

/// `+:1 -:5`: each terminal with its role.
fn roles_words(pins: &[(ecad_model::ChannelRole, String)]) -> String {
    pins.iter().map(|(r, p)| format!("{}:{p}", ecad_model::Word::word(*r))).collect::<Vec<_>>().join(" ")
}

/// The wire numbers of the channel, in the order of its terminals: `12, 14`.
pub fn wires_words(r: &Row) -> String {
    let mut wires: Vec<&str> = Vec::new();
    for w in r.landed.iter().filter_map(|l| l.wire.as_deref()) {
        if !wires.contains(&w) {
            wires.push(w);
        }
    }
    wires.join(", ")
}

/// `-S03:14, -K01:A1`; past the most a row names, how many more.
pub fn targets_words(r: &Row) -> String {
    places_words(&r.targets, r.more).english()
}

fn places_words(targets: &[Target], more: usize) -> Sentence {
    let mut words: Vec<Sentence> = targets.iter().map(|x| Sentence::subject(format!("{}:{}", x.device, x.point))).collect();
    if more > 0 {
        words.push(Sentence::new("and {n} more").with("n", more));
    }
    Sentence::subject(Fill::Saids(words))
}

/// The address as listed: a typed one marked `*`.
pub fn address_words(r: &Row) -> String {
    match &r.address {
        Some(a) if r.typed => format!("{a}*"),
        a => a.clone().unwrap_or_default(),
    }
}

/// A row of the I/O list: a channel, with its slot's and its node's data.
#[derive(Debug, Clone, PartialEq)]
pub struct ChannelRow {
    pub row: Row,
    /// Of its node: tag, location, network and address there; its slot's own location when it is in no node.
    node: Option<String>,
    location: Option<String>,
    network: Option<String>,
    network_address: Option<String>,
    manufacturer: Option<String>,
    manufacturer_part_no: Option<String>,
    /// The heading its slot has.
    slot: std::sync::Arc<str>,
}

/// The rows of slot `slot`.
fn channel_rows(doc: &Document, plc: &Plc, slot: &SlotData) -> Vec<ChannelRow> {
    let node = plc.node_of(slot);
    let location = node.map_or_else(|| crate::locations::resolve(doc, slot.id).value, |n| n.location.clone());
    let heading: std::sync::Arc<str> = crate::plc::sheets::full_heading(Language::of(doc), plc, slot, location.as_deref()).into();
    let row = |row: Row| ChannelRow {
        row,
        node: node.map(|n| n.tag.clone()),
        location: location.clone(),
        network: node.and_then(|n| n.network.clone()),
        network_address: node.and_then(|n| n.address.clone()),
        manufacturer: slot.manufacturer.clone(),
        manufacturer_part_no: slot.manufacturer_part_no.clone(),
        slot: heading.clone(),
    };
    rows_of(doc, plc, slot).into_iter().map(row).collect()
}

impl ReportColumn for ChannelColumn {
    fn header(self) -> &'static str {
        use ChannelColumn as C;
        match self {
            C::Node => "Node",
            C::Location => "Location",
            C::Network => "Network",
            C::NetworkAddress => "Network address",
            C::Slot => "Slot",
            C::SlotTag => "Slot tag",
            C::PlcType => "PLC type",
            C::Manufacturer => FieldId::PartMaker.label(),
            C::ManufacturerPartNo => FieldId::ManufacturerPartNo.label(),
            C::Channel => "Channel",
            C::Address => "Address",
            C::OutputAddress => "Output address",
            C::PlcVariable => "PLC variable",
            C::Description => "Description",
            C::Signal => "Signal",
            C::Range => "Range",
            C::SafeState => "Safe state",
            C::Safety => "Safety",
            C::Terminal => "Terminal",
            C::Wire => "Wire",
            C::GoesTo => "Goes to",
            C::Page => "Page",
            C::State => "State",
            C::Typed => "Typed",
            C::Drawn => "Drawn",
            C::ChannelType => "Channel type",
            C::NotUsed => "Marked not used",
            C::TestPulse => "Test pulse",
            C::TerminalsFrom => "Terminals",
            // Shown only with a name of its own, which heads it.
            C::User1 | C::User2 | C::User3 | C::User4 | C::User5 => self.user_field().map_or("", FieldId::word),
        }
    }

    /// The channel field or the slot's user field it shows, which a project may give its own name.
    fn field(self) -> Option<FieldId> {
        match self {
            ChannelColumn::Address => Some(FieldId::ChannelAddress),
            ChannelColumn::PlcVariable => Some(FieldId::PlcVariable),
            ChannelColumn::Description => Some(FieldId::ChannelText),
            ChannelColumn::SafeState => Some(FieldId::ChannelSafeState),
            _ => self.user_field(),
        }
    }

    fn key(self) -> Cow<'static, str> {
        Cow::Borrowed(self.word())
    }

    fn unit(self) -> Option<&'static str> {
        matches!(self, ChannelColumn::Slot | ChannelColumn::Channel).then_some("")
    }
}

/// The project's own name for the field `c` shows, when it has one.
pub(crate) fn named(c: ChannelColumn, doc: &Document) -> Option<String> {
    c.field().and_then(|f| crate::required_fields::name_of(doc, f))
}

/// What column `c` says of channel `r` itself; blank for its slot's and its node's.
fn cell_of(c: ChannelColumn, r: &Row, lang: Language) -> Cell {
    use ChannelColumn as C;
    let own = |v: &Option<String>| Cell::ok(v.clone().unwrap_or_default());
    let yes = |b: bool| Cell::word(if b { "yes" } else { "no" });
    match c {
        C::Channel => Cell::ok(r.channel.to_string()),
        C::Address => own(&r.address),
        C::OutputAddress => own(&r.address_out),
        C::PlcVariable => own(&r.plc_variable),
        C::Description => own(&r.text),
        C::Signal => Cell::ok(match &r.signal {
            Some(s) if r.mixed => {
                format!("{} {}", lang.say(crate::plc::signals::kind_code(s.kind())), crate::plc::signals::signal_words(lang, s))
            }
            Some(s) => crate::plc::signals::signal_words(lang, s).to_string(),
            None => String::new(),
        }),
        C::Range => Cell::ok(r.range.as_ref().map(ToString::to_string).unwrap_or_default()).or_not_applicable(r.lacks_range()),
        C::Safety => Cell::word(r.safety.map(ChannelSafety::label).unwrap_or_default()),
        C::SafeState => match (r.safe_fixed, r.safe_shown()) {
            (Some(s), _) => Cell::said(Sentence::new("{value} (fixed)").with("value", crate::plc::signals::safe_said(s))),
            (None, Some((s, _))) => Cell::said(crate::plc::signals::safe_said(s)),
            (None, None) => Cell::default().or_not_applicable(r.lacks_safe_state()),
        },
        C::Terminal => Cell::said(terminals_words(r)),
        C::Wire => Cell::ok(wires_words(r)),
        C::GoesTo => Cell::said(places_words(&r.targets, r.more)),
        C::Page => own(&r.place),
        C::State => Cell::word(r.state.word()),
        C::Typed => yes(r.typed),
        C::Drawn => yes(r.drawn),
        C::ChannelType => Cell::ok(r.signal.as_ref().map(|s| crate::plc::signals::kind_code(s.kind())).unwrap_or_default()),
        C::NotUsed => yes(r.not_used),
        C::TestPulse => r.test_pulse.as_ref().map(|p| Cell::said(p.said())).unwrap_or_default(),
        C::TerminalsFrom => Cell::word(r.terminals_from.label()),
        C::Node | C::Location | C::Network | C::NetworkAddress | C::Slot | C::SlotTag | C::PlcType | C::Manufacturer | C::ManufacturerPartNo => {
            Cell::default()
        }
        C::User1 | C::User2 | C::User3 | C::User4 | C::User5 => Cell::default(),
    }
}

/// What the page has in column `c` in place of its cell: a typed address marked `*`, a channel spare or not used saying so.
fn marked(c: ChannelColumn, r: &Row) -> Option<Cell> {
    match c {
        ChannelColumn::Address if r.typed => Some(Cell::ok(address_words(r))),
        ChannelColumn::Description if r.text.is_none() => r.filler.clone().map(Cell::ok),
        _ => None,
    }
}

/// The text of column `c` for channel `r` as printed.
pub(crate) fn text(c: ChannelColumn, r: &Row, lang: Language) -> String {
    lang.cell(&marked(c, r).unwrap_or_else(|| cell_of(c, r, lang)))
}

impl ListRows for ChannelColumn {
    type Row<'a> = ChannelRow;
    const COUNT: [&'static str; 2] = ["{n} channels", "{n} of {total} channels"];
    const NONE: [&'static str; 2] = [NO_SLOTS, "No channels to list."];

    fn rows<'a>(x: &Read<'a>, judge: &mut Judge<'a>, _: Option<Self>) -> (Vec<ChannelRow>, usize) {
        let mut rows: Vec<ChannelRow> = slots_in_order(&x.m.plc).into_iter().flat_map(|s| channel_rows(x.doc, &x.m.plc, s)).collect();
        let total = rows.len();
        rows.retain(|r| judge.is_all() || r.location.as_deref().is_some_and(|l| judge.location_once(l)));
        (rows, total)
    }

    fn cell(self, x: &Read<'_>, r: &ChannelRow) -> Cell {
        use ChannelColumn as C;
        let own = |v: &Option<String>| Cell::ok(v.clone().unwrap_or_default());
        match self {
            C::Node => own(&r.node),
            C::Location => Cell::ok(r.location.as_deref().map(|l| crate::defaults::bom::place(x.level, l).to_string()).unwrap_or_default()),
            C::Network => own(&r.network),
            C::NetworkAddress => own(&r.network_address),
            C::Slot => Cell::ok(r.row.slot_number.map(|s| s.to_string()).unwrap_or_default()),
            C::SlotTag => Cell::ok(r.row.slot_tag.clone()),
            C::PlcType => Cell::ok(r.row.ty.clone()),
            C::Manufacturer => own(&r.manufacturer),
            C::ManufacturerPartNo => own(&r.manufacturer_part_no),
            C::User1 | C::User2 | C::User3 | C::User4 | C::User5 => crate::reports::kept::user_cell(self.user_field(), &r.row.user),
            _ => cell_of(self, &r.row, Language::of(x.doc)),
        }
    }

    /// A slot's says its node, where that is, and what the slot is.
    fn heading(self, x: &Read<'_>, r: &ChannelRow) -> Cell {
        if self == ChannelColumn::SlotTag { Cell::ok(&*r.slot) } else { self.cell(x, r) }
    }

    /// The slots in no node are last.
    fn under(by: Option<Self>, x: &Read<'_>, r: &ChannelRow) -> Under {
        let last = by == Some(ChannelColumn::SlotTag) && r.node.is_none();
        Under { part: usize::from(last), words: by.map(|c| c.heading(x, r)) }
    }

    fn on_page(self, _: &Read<'_>, r: &ChannelRow) -> Option<Cell> {
        marked(self, &r.row)
    }

    /// A terminal, its wire and where that goes; then the terminals with no wire, and the slot's others that serve the channel,
    /// a role to a line.
    fn across(columns: &[Self], _: &Read<'_>, r: &ChannelRow) -> Vec<Across> {
        use ChannelColumn as C;
        let r = &r.row;
        let bare = Landed { pins: r.pins.iter().filter(|p| !r.landed.iter().any(|l| l.pins.contains(p))).cloned().collect(), ..Landed::default() };
        let landed = r.landed.iter().chain((!bare.pins.is_empty()).then_some(&bare));
        let of_landed = |c: C, l: &Landed| match c {
            C::Terminal if r.pins.len() > 1 => Some(Cell::ok(roles_words(&l.pins))),
            C::Terminal => Some(Cell::ok(pins_words(&l.pins))),
            C::Wire => Some(Cell::ok(l.wire.clone().unwrap_or_default())),
            C::GoesTo => Some(Cell::said(places_words(&l.targets, l.more))),
            _ => None,
        };
        let beside = crate::plc::terminals::beside_words(&r.beside);
        let of_beside = |c: C, words: &Sentence| match c {
            C::Terminal => Some(Cell::said(words.clone())),
            C::Wire | C::GoesTo => Some(Cell::default()),
            _ => None,
        };
        let lines: Vec<Across> = landed
            .map(|l| columns.iter().map(|c| of_landed(*c, l)).collect())
            .chain(beside.iter().map(|w| columns.iter().map(|c| of_beside(*c, w)).collect()))
            .collect();
        if lines.len() > 1 { lines } else { Vec::new() }
    }

    fn beside(by: Option<Self>) -> [Vec<Self>; 2] {
        use ChannelColumn as C;
        let heading = match by {
            Some(C::SlotTag) => {
                let node = [C::Node, C::Location, C::Network, C::NetworkAddress];
                [&node[..], &[C::Slot, C::SlotTag, C::PlcType, C::Manufacturer, C::ManufacturerPartNo]].concat()
            }
            by => by.into_iter().collect(),
        };
        [heading, vec![C::State, C::Typed, C::Drawn, C::ChannelType, C::NotUsed, C::TestPulse, C::TerminalsFrom]]
    }

    fn goes(self, r: &ChannelRow) -> Option<Goes> {
        r.row.page.zip(r.row.at).filter(|_| self == ChannelColumn::Page).map(Goes::spot)
    }

    fn rows_of(columns: Vec<Self>, rows: Vec<ChannelRow>) -> RowsOf {
        RowsOf::PlcChannels(columns, rows)
    }

    /// Those of the ready-made I/O list fill the page.
    fn width(self) -> Option<f64> {
        use ChannelColumn as C;
        Some(match self {
            C::Description => return None,
            C::Channel => 15.0,
            C::Address => 24.0,
            C::OutputAddress => 22.0,
            C::PlcVariable => 50.0,
            C::Signal => 23.0,
            C::Range => 26.0,
            C::SafeState => 24.0,
            C::Safety => 18.0,
            C::Terminal => 36.0,
            C::Wire => 20.0,
            C::GoesTo => 66.0,
            C::Page => 22.0,
            C::Slot => 14.0,
            C::Typed | C::Drawn | C::NotUsed | C::ChannelType | C::PlcType => 18.0,
            C::Node | C::SlotTag | C::Location | C::State | C::TestPulse | C::TerminalsFrom => 26.0,
            C::Network | C::NetworkAddress | C::Manufacturer => 36.0,
            C::ManufacturerPartNo => 50.0,
            C::User1 | C::User2 | C::User3 | C::User4 | C::User5 => crate::reports::kept::USER_W,
        })
    }

    /// A place is never broken over two lines.
    fn is_list(self) -> bool {
        self == ChannelColumn::GoesTo
    }
}

/// Whether a channel carrying `signal` has an output address beside its input address.
fn goes_both_ways(signal: &ecad_model::objects::plc::Signal) -> bool {
    signal.direction() == ecad_model::objects::plc::Direction::Both
}

/// How high a row of `lines` lines is, in rows of one line: the lines of one cell stand closer together than two rows.
pub fn row_height(lines: usize) -> f64 {
    1.0 + LINE_PITCH * f64::from(u32::try_from(lines.saturating_sub(1)).unwrap_or(u32::MAX))
}

/// From one line of a cell to the next, in rows of one line.
pub const LINE_PITCH: f64 = 0.6;
