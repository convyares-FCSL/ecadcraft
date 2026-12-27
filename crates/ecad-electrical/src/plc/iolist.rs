//! The I/O list: one row per channel of every slot with channels, drawn or not,
//! as `iolist` (read only), the generated page `iolist`, the release CSV and Lists ▸ I/O.
//!
//! # Semantics
//! - The page and the CSV have one set of columns, [`IoColumn`]. The page heads them with the node and the slot
//!   ([`crate::plc::sheets`]); the CSV says both on every row.
//! - Order: nodes by tag, their slots by slot number, then slots in no node by tag; channels by index.
//!   A slot lists its channels `0..count` and any channel drawn or described beyond them.
//! - Rows are derived from the kept `crate::plc::Plc` model and the document at the moment they are
//!   asked for; the page, the list and `iolist` callers redraw only when the model says a slot
//!   changed (`crate::plc::Plc::rows_changed`).
//! - `editable` names the fields the PLC manager (2.8) will edit, and the command that writes each.

use ecad_model::objects::plc::ChannelSafety;
use ecad_model::objects::signal_range::SignalRange;
use ecad_model::objects::slot_terminals::TerminalRole;
use ecad_model::{DeviceId, Document, PageId, Pt};
use std::collections::BTreeMap;

use crate::checks::{Fill, Sentence};
use crate::language::{Language, Prints};
use crate::plc::node::NodeRef;
use crate::plc::{ChannelState, SlotData, kept::Plc};
use crate::reports::{Cell, Table};

/// Said by the release when the project has no slot with channels.
pub const NO_SLOTS: &str = "No PLC slots with channels.";
/// Most targets one wire of a channel names, of the terminals it passes through and again of what it reaches.
pub(crate) const MAX_TARGETS: usize = 8;
/// The fields of a row the PLC manager edits, with the command that writes each.
pub(crate) const EDITABLE: [(&str, &str); 13] = [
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
    /// The Test column, always `None` for now.
    pub test: crate::plc::signals::TestState,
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

    /// A spare channel.
    pub fn is_free(&self) -> bool {
        self.state.is_free()
    }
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
                Landed { pins: vec![(*role, pin.clone())], wire: ecad_model::connectivity::wiring::net_number(doc, net), ..Landed::default() };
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
            beside: crate::plc::terminals::beside(doc, slot.id, i),
            terminals_from: slot.terminals_from,
            state: slot.state(i),
            text,
            safe: ch.and_then(|c| c.safe.clone()).filter(|_| safe_default.is_some()),
            safe_default,
            safe_fixed: kind.and_then(|k| crate::plc::signals::safe_fixed(k, slot.safety_of(i))),
            safety: slot.safety_of(i),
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

/// The terminals of channel `r`: its points', then its slot's others that serve it (`1, 2 supply out, 9 common`), in the words `say` gives.
pub fn terminals_words(r: &Row, say: impl Fn(&'static str) -> String) -> String {
    let pins = Some(pins_words(&r.pins)).filter(|p| !p.is_empty());
    pins.into_iter().chain(crate::plc::terminals::beside_words(&r.beside, say)).collect::<Vec<_>>().join(", ")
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

/// A column of the I/O list, on the page and in the CSV.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IoColumn {
    Channel,
    /// The input or the output address; a channel with both has its input address here.
    Address,
    OutputAddress,
    Variable,
    Description,
    Signal,
    /// What the value of an analogue channel stands for: `0..10 bar`.
    Range,
    /// Outputs only.
    SafeState,
    Safety,
    /// The printed terminals of the channel on its slot.
    Terminal,
    /// The number of the wire on the terminal.
    Wire,
    /// The devices and connection points it goes to.
    GoesTo,
    /// Where the channel is drawn.
    Page,
}

impl IoColumn {
    /// Every column, in the page's order.
    pub const ALL: [IoColumn; 13] = [
        IoColumn::Channel,
        IoColumn::Address,
        IoColumn::OutputAddress,
        IoColumn::Variable,
        IoColumn::Description,
        IoColumn::Signal,
        IoColumn::Range,
        IoColumn::SafeState,
        IoColumn::Safety,
        IoColumn::Terminal,
        IoColumn::Wire,
        IoColumn::GoesTo,
        IoColumn::Page,
    ];

    /// Its own English heading.
    pub fn heading(self) -> &'static str {
        match self {
            IoColumn::Channel => "Channel",
            IoColumn::Address => "Address",
            IoColumn::OutputAddress => "Output address",
            IoColumn::Variable => "PLC variable",
            IoColumn::Description => "Description",
            IoColumn::Signal => "Signal",
            IoColumn::Range => "Range",
            IoColumn::SafeState => "Safe state",
            IoColumn::Safety => "Safety",
            IoColumn::Terminal => "Terminal",
            IoColumn::Wire => "Wire",
            IoColumn::GoesTo => "Goes to",
            IoColumn::Page => "Page",
        }
    }

    /// The channel field it shows, which a project may give its own name.
    fn field(self) -> Option<ecad_model::objects::fields::FieldId> {
        use ecad_model::objects::fields::FieldId as F;
        match self {
            IoColumn::Address => Some(F::ChannelAddress),
            IoColumn::Variable => Some(F::PlcVariable),
            IoColumn::Description => Some(F::ChannelText),
            IoColumn::SafeState => Some(F::ChannelSafeState),
            IoColumn::Channel
            | IoColumn::OutputAddress
            | IoColumn::Signal
            | IoColumn::Range
            | IoColumn::Safety
            | IoColumn::Terminal
            | IoColumn::Wire
            | IoColumn::GoesTo
            | IoColumn::Page => None,
        }
    }

    /// The project's own name for the field it shows, when it has one.
    pub(crate) fn named(self, doc: &Document) -> Option<String> {
        self.field().and_then(|f| crate::required_fields::name_of(doc, f))
    }

    /// Its heading as `doc` shows it: the project's own name for the field, else [`IoColumn::heading`] in the drawing
    /// language.
    pub fn shown(self, doc: &Document) -> String {
        self.named(doc).unwrap_or_else(|| Language::of(doc).say(self.heading()).to_string())
    }

    /// Whether slot `slot` prints it: a column no channel of the slot has anything to say in is left out.
    fn is_said(self, slot: &SlotData) -> bool {
        match self {
            IoColumn::OutputAddress => slot.signals.iter().flatten().any(goes_both_ways),
            IoColumn::Range => slot.chans.values().any(|c| c.range.is_some()),
            IoColumn::Safety => slot.safety.is_rated() || slot.chans.values().any(|c| c.safety.is_some()),
            _ => true,
        }
    }

    /// The columns slot `slot` prints, each with its width on A3. Its descriptions take the width of those left out.
    pub fn of(slot: &SlotData) -> Vec<(IoColumn, f64)> {
        let spare: f64 = IoColumn::ALL.into_iter().filter(|c| !c.is_said(slot)).map(IoColumn::width).sum();
        IoColumn::ALL.into_iter().filter(|c| c.is_said(slot)).map(|c| (c, c.width() + if c == IoColumn::Description { spare } else { 0.0 })).collect()
    }

    /// Its width on A3, millimetres. A longer text goes on in the lines below ([`printed`]).
    fn width(self) -> f64 {
        match self {
            IoColumn::Channel => 15.0,
            IoColumn::Address => 24.0,
            IoColumn::OutputAddress => 22.0,
            IoColumn::Variable => 50.0,
            IoColumn::Description => 44.0,
            IoColumn::Signal => 23.0,
            IoColumn::Range => 26.0,
            IoColumn::SafeState => 24.0,
            IoColumn::Safety => 18.0,
            IoColumn::Terminal => 36.0,
            IoColumn::Wire => 20.0,
            IoColumn::GoesTo => 66.0,
            IoColumn::Page => 22.0,
        }
    }

    /// What it says of channel `r`, in `lang`.
    fn value(self, r: &Row, lang: Language) -> String {
        match self {
            IoColumn::Channel => r.channel.to_string(),
            IoColumn::Address => r.address.clone().unwrap_or_default(),
            IoColumn::OutputAddress => r.address_out.clone().unwrap_or_default(),
            IoColumn::Variable => r.plc_variable.clone().unwrap_or_default(),
            IoColumn::Description => r.text.clone().unwrap_or_default(),
            IoColumn::Signal => match &r.signal {
                Some(s) if r.mixed => {
                    format!("{} {}", lang.say(crate::plc::signals::kind_code(s.kind())), crate::plc::signals::signal_words(lang, s))
                }
                Some(s) => crate::plc::signals::signal_words(lang, s).to_string(),
                None => String::new(),
            },
            IoColumn::Range => r.range.as_ref().map(ToString::to_string).unwrap_or_default(),
            IoColumn::Safety => lang.say(r.safety.map(ChannelSafety::label).unwrap_or_default()).to_string(),
            IoColumn::SafeState => match (r.safe_fixed, r.safe_shown()) {
                (Some(s), _) => lang.said(&Sentence::new("{value} (fixed)").with("value", crate::plc::signals::safe_in(lang, s))),
                (None, Some((s, _))) => crate::plc::signals::safe_in(lang, s),
                (None, None) => String::new(),
            },
            IoColumn::Terminal => terminals_words(r, |w| lang.say(w).to_string()),
            IoColumn::Wire => wires_words(r),
            IoColumn::GoesTo => lang.said(&places_words(&r.targets, r.more)),
            IoColumn::Page => r.place.clone().unwrap_or_default(),
        }
    }

    /// Its text for channel `r` as printed: a typed address marked `*`, a channel spare or not used saying so.
    pub(crate) fn text(self, r: &Row, lang: Language) -> String {
        match self {
            IoColumn::Address => address_words(r),
            IoColumn::Description if r.text.is_none() => r.filler.clone().unwrap_or_default(),
            _ => self.value(r, lang),
        }
    }

    /// What it says of the terminals `l` of channel `r`, for the columns that are read across from one terminal.
    fn landed(self, r: &Row, l: &Landed, lang: Language) -> Option<String> {
        match self {
            IoColumn::Terminal if r.pins.len() > 1 => Some(roles_words(&l.pins)),
            IoColumn::Terminal => Some(pins_words(&l.pins)),
            IoColumn::Wire => Some(l.wire.clone().unwrap_or_default()),
            IoColumn::GoesTo => Some(lang.said(&places_words(&l.targets, l.more))),
            _ => None,
        }
    }
}

/// Whether a channel carrying `signal` has an output address beside its input address.
fn goes_both_ways(signal: &ecad_model::objects::plc::Signal) -> bool {
    signal.direction() == ecad_model::objects::plc::Direction::Both
}

/// The printed lines of channel `r` in `lang`, one list per column of `columns`: nothing is cut, and a terminal, its wire and
/// where that goes start on the same line. The terminals with no wire follow the wired ones.
pub fn printed(r: &Row, columns: &[(IoColumn, f64)], lang: Language) -> Vec<Vec<String>> {
    use crate::pages::generated::{whole_items, whole_lines};
    let bare = Landed { pins: r.pins.iter().filter(|p| !r.landed.iter().any(|l| l.pins.contains(p))).cloned().collect(), ..Landed::default() };
    let landed: Vec<&Landed> = r.landed.iter().chain((!bare.pins.is_empty()).then_some(&bare)).collect();
    let fold = |c: IoColumn, w: f64, text: &str| if c == IoColumn::GoesTo { whole_items(text, w) } else { whole_lines(text, w) };
    let mut out = vec![Vec::new(); columns.len()];
    for l in landed {
        let cells: Vec<Vec<String>> = columns.iter().map(|(c, w)| c.landed(r, l, lang).map(|t| fold(*c, *w, &t)).unwrap_or_default()).collect();
        let high = cells.iter().map(Vec::len).max().unwrap_or(0);
        for ((column, mut lines), (c, _)) in out.iter_mut().zip(cells).zip(columns) {
            if c.landed(r, l, lang).is_some() {
                lines.resize(high, String::new());
                column.extend(lines);
            }
        }
    }
    // Under those of its points, the slot's other terminals that serve it, a role to a line.
    if let Some((lines, (_, w))) = out.iter_mut().zip(columns).find(|(lines, (c, _))| *c == IoColumn::Terminal && !lines.is_empty()) {
        lines.extend(crate::plc::terminals::beside_words(&r.beside, |w| lang.say(w).to_string()).iter().flat_map(|t| whole_lines(t, *w)));
    }
    for (lines, (c, w)) in out.iter_mut().zip(columns) {
        if lines.is_empty() {
            *lines = fold(*c, *w, &c.text(r, lang));
        }
    }
    out
}

/// How high a row of `lines` lines is, in rows of one line: the lines of one cell stand closer together than two rows.
pub fn row_height(lines: usize) -> f64 {
    1.0 + LINE_PITCH * f64::from(u32::try_from(lines.saturating_sub(1)).unwrap_or(u32::MAX))
}

/// From one line of a cell to the next, in rows of one line.
pub const LINE_PITCH: f64 = 0.6;

/// A slot's columns with their widths against A3's, for a sheet narrower than A3, and how many lines each of its rows
/// prints on there.
#[derive(Debug, Clone, PartialEq)]
pub struct Fitted {
    pub columns: Vec<(IoColumn, f64)>,
    pub lines: Vec<usize>,
}

impl Fitted {
    /// `slot`'s on a drawing area `scale` as wide as A3's: each column as wide as its texts need, as far as there is room.
    pub(crate) fn of(doc: &Document, plc: &Plc, slot: &SlotData, scale: f64) -> Fitted {
        use crate::pages::generated::{A3_AREA, fitted_widths, width_for};
        let lang = Language::of(doc);
        let rows = rows_of(doc, plc, slot);
        let unbroken: Vec<(IoColumn, f64)> = IoColumn::of(slot).into_iter().map(|(c, _)| (c, f64::from(u16::MAX))).collect();
        let mut longest: Vec<usize> = unbroken.iter().map(|(c, _)| c.shown(doc).chars().count()).collect();
        for r in &rows {
            for (n, lines) in longest.iter_mut().zip(printed(r, &unbroken, lang)) {
                *n = lines.iter().map(|l| l.chars().count()).fold(*n, usize::max);
            }
        }
        let needs: Vec<f64> = longest.into_iter().map(width_for).collect();
        let on_sheet: Vec<(IoColumn, f64)> = unbroken.iter().map(|(c, _)| *c).zip(fitted_widths(&needs, A3_AREA * scale)).collect();
        let lines = rows.iter().map(|r| printed(r, &on_sheet, lang).iter().map(Vec::len).max().unwrap_or(1)).collect();
        Fitted { columns: on_sheet.into_iter().map(|(c, w)| (c, w / scale)).collect(), lines }
    }
}

/// How many lines each of slot `slot`'s rows prints on.
pub(crate) fn line_counts(doc: &Document, plc: &Plc, slot: &SlotData) -> Vec<usize> {
    let columns = IoColumn::of(slot);
    let lang = Language::of(doc);
    rows_of(doc, plc, slot).iter().map(|r| printed(r, &columns, lang).iter().map(Vec::len).max().unwrap_or(1)).collect()
}

/// The release CSV, `None` when no slot has channels.
pub(crate) fn csv_table(doc: &Document, plc: &Plc) -> Option<Table> {
    let slots = slots_in_order(plc);
    if slots.is_empty() {
        return None;
    }
    let lang = Language::of(doc);
    let mut headers = vec![
        "Node",
        "Location",
        "Network",
        "Network address",
        "Slot",
        "Slot tag",
        "PLC type",
        "Manufacturer",
        "Manufacturer Part No",
        "Used",
        "Reserved",
        "Spare",
        "Not used",
    ];
    let mut names: Vec<Option<String>> = vec![None; headers.len()];
    headers.extend(IoColumn::ALL.iter().map(|x| x.heading()));
    names.extend(IoColumn::ALL.iter().map(|x| x.named(doc)));
    // What a spreadsheet filters by, which the page says with a mark or not at all.
    headers.extend(["State", "Typed", "Drawn", "Channel type", "Marked not used", "Terminals"]);
    names.resize(headers.len(), None);
    let own = |v: &Option<String>| v.clone().unwrap_or_default();
    let yes = |b: bool| lang.say(if b { "yes" } else { "no" }).to_string();
    let mut rows = Vec::new();
    for slot in slots {
        let node = plc.node_of(slot);
        let counts = slot.counts();
        // The node's and the slot's cells, on every row.
        let mut heads: Vec<String> = match node {
            Some(n) => vec![n.tag.clone(), own(&n.location), own(&n.network), own(&n.address)],
            None => vec![String::new(); 4],
        };
        heads.extend([
            slot.slot_number.filter(|_| node.is_some()).map(|s| s.to_string()).unwrap_or_default(),
            slot.tag.clone(),
            slot.type_code(),
            own(&slot.manufacturer),
            own(&slot.manufacturer_part_no),
            counts.used.to_string(),
            counts.reserved.to_string(),
            counts.spare.to_string(),
            counts.not_used.to_string(),
        ]);
        for r in rows_of(doc, plc, slot) {
            let mut cells = heads.clone();
            cells.extend(IoColumn::ALL.iter().map(|x| x.value(&r, lang)));
            let kind = r.signal.as_ref().map(|s| crate::plc::signals::kind_code(s.kind()).to_string()).unwrap_or_default();
            cells.extend([
                lang.say(r.state.word()).to_string(),
                yes(r.typed),
                yes(r.drawn),
                kind,
                yes(r.not_used),
                lang.say(slot.terminals_from.label()).to_string(),
            ]);
            rows.push(cells.into_iter().map(Cell::ok).collect());
        }
    }
    Some(Table { names, headers, rows, units: Vec::new() }.with_counts(&["Slot", "Channel", "Used", "Reserved", "Spare", "Not used"]))
}
