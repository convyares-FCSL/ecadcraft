//! The I/O list: one row per channel of every card with channels, drawn or not,
//! as `iolist` (read only), the generated page `iolist`, the release CSV and Lists ▸ I/O.
//!
//! # Semantics
//! - The page and the CSV have one set of columns, [`IoColumn`]. The page heads them with the node and the slot
//!   ([`crate::plc::sheets`]); the CSV says both on every row.
//! - Order: racks by tag, their cards by slot, then cards in no rack by tag; channels by index.
//!   A card lists its channels `0..count` and any channel drawn or described beyond them.
//! - Rows are derived from the kept `crate::plc::Plc` model and the document at the moment they are
//!   asked for; the page, the list and `iolist` callers redraw only when the model says a card
//!   changed (`crate::plc::Plc::rows_changed`).
//! - `editable` names the fields the PLC manager (2.8) will edit, and the command that writes each.

use ecad_model::{DeviceId, Document, PageId, Pt};
use std::collections::BTreeMap;

use crate::plc::rack::RackRef;
use crate::plc::{CardData, ChannelState, channels, kept::Plc};
use crate::reports::{Cell, Table};

/// Said by the release when the project has no card with channels.
pub const NO_CARDS: &str = "No PLC cards with channels.";
/// Most targets one row names.
pub(crate) const MAX_TARGETS: usize = 8;
/// The fields of a row the PLC manager edits, with the command that writes each.
pub(crate) const EDITABLE: [(&str, &str); 5] =
    [("address", "plcchannel"), ("pins", "plcchannel"), ("text", "plcchannel"), ("tag", "plcchannel"), ("safe", "plcchannel")];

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

/// One I/O row.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub card: DeviceId,
    pub card_tag: String,
    pub rack: Option<String>,
    pub slot: Option<u32>,
    pub ty: &'static str,
    /// The channel number shown, and its index.
    pub channel: u32,
    pub index: u32,
    pub address: Option<String>,
    pub address_out: Option<String>,
    pub typed: bool,
    pub pins: Vec<(ecad_model::ChannelRole, String)>,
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
    pub wire: Option<String>,
    /// The signal it carries, when its slot has it.
    pub signal: Option<ecad_model::objects::plc::Signal>,
    /// The PLC tag, the own safe state, and the default an
    /// output without one takes (`None` for inputs).
    pub tag: Option<String>,
    pub safe: Option<String>,
    pub safe_default: Option<String>,
    /// The safe state the part fixes, which wins over both and is not set.
    pub safe_fixed: Option<&'static str>,
    /// Its slot is stated to be safety-rated (`false`: not stated).
    pub safety: bool,
    /// The Test column, always `None` for now.
    pub test: crate::plc::signals::TestState,
}

/// The placeholder a spare channel's tag cell shows; it is not a tag.
pub const FREE: &str = "spare";

/// The cells of an I/O row a person edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Text,
    Tag,
    Safe,
    Address,
    Pins,
}

impl Row {
    /// The `plcchannel` line an edit of `field` to `value` writes, or `None`
    /// when the edit changes nothing or is refused: an input has no safe state, the placeholder of
    /// a free channel is not a tag, the own safe state typed again changes nothing, and pins that
    /// are not `role:pin` pairs (see [`crate::fields::pin_pairs`]).
    #[must_use]
    pub fn edit_line(&self, field: Field, value: &str) -> Option<String> {
        use crate::commands::input::TextOrNumber;
        use crate::plc::commands::channel::{Plcchannel, PlcchannelParams};
        let v = value.trim();
        let text = |v: &str| Some((!v.is_empty()).then(|| v.to_string()));
        let mut p =
            PlcchannelParams { card: self.card.hex(), channel: Some(TextOrNumber::Number(self.channel.into())), ..PlcchannelParams::default() };
        match field {
            Field::Text => p.text = text(v),
            Field::Tag if self.tag.is_none() && (v == FREE || v.is_empty()) => return None,
            Field::Tag => p.tag = text(v),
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
        self.state == ChannelState::Spare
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

/// The cards with channels in list order.
pub fn cards_in_order(plc: &Plc) -> Vec<&CardData> {
    let mut out: Vec<&CardData> = Vec::new();
    for r in plc.racks_by_tag() {
        out.extend(plc.cards_of(r.id).into_iter().filter(|c| c.ty.has_channels()));
    }
    out.extend(plc.unracked_by_tag().into_iter().filter_map(|c| plc.cards.get(&c)).filter(|c| c.ty.has_channels()));
    out
}

/// The indexes a card lists: `0..count` and any channel drawn or described beyond.
pub fn indexes(card: &CardData) -> Vec<u32> {
    let mut v: std::collections::BTreeSet<u32> = (0..card.channels).collect();
    v.extend(card.chans.keys().copied());
    v.into_iter().collect()
}

/// Card `card`'s rows.
pub fn rows_of(doc: &Document, plc: &Plc, card: &CardData) -> Vec<Row> {
    let conn = doc.connectivity();
    let rack = match card.rack {
        RackRef::Rack(r) => plc.racks.get(&r).map(|x| x.tag.clone()),
        _ => None,
    };
    let mut out = Vec::new();
    let safe_default = &card.safe_default;
    let safe_fixed = crate::plc::signals::safe_fixed(doc, card.id, card.ty);
    for i in indexes(card) {
        let ch = card.chans.get(&i);
        let (address, typed) = plc.address_of(card.id, i);
        let address_out = (card.ty == crate::plc::rack::CardType::Iol).then(|| plc.automatic(card.id, i, true)).flatten();
        let pins: Vec<(ecad_model::ChannelRole, String)> = ch.map(|c| c.points.iter().map(|(r, _, p)| (*r, p.clone())).collect()).unwrap_or_default();
        let (place, page, at) = match ch.and_then(|c| c.cells.first()).and_then(|(rid, _, _)| doc.representations().get(rid)) {
            Some(r) => {
                let (p, a) = rep_place(doc, r);
                (p, Some(r.page), a)
            }
            None => (None, None, None),
        };
        let mut targets = Vec::new();
        let mut more = 0usize;
        let mut wire = None;
        for (_, t, _) in ch.map(|c| c.points.as_slice()).unwrap_or_default() {
            let Some(net) = conn.net_of_connection_point(*t).and_then(|n| conn.net(n)) else { continue };
            if wire.is_none() {
                wire = ecad_model::connectivity::wiring::net_number(doc, net);
            }
            for o in &net.connection_points {
                let Some(term) = doc.connection_points().get(o) else { continue };
                if term.device() == Some(card.id) {
                    continue;
                }
                // A junction or continuation is not a target.
                let Some(device) = term.device().filter(|c| crate::devices::tags::tag_of(doc, *c).is_some()) else {
                    continue;
                };
                // Pass-throughs and end devices are capped apart, so terminals never
                // crowd out what the channel drives.
                let through = crate::plc::signals::is_pass_through(doc, device);
                if targets.iter().filter(|t: &&Target| t.through == through).count() >= MAX_TARGETS {
                    more = more.saturating_add(1);
                    continue;
                }
                let shown = doc.representations_showing(*o).next();
                let (place, at) = shown.map(|(_, r)| rep_place(doc, r)).unwrap_or((None, None));
                let at = shown.and_then(|(_, r)| r.connection_points.get(o).copied()).or(at);
                targets.push(Target {
                    device: crate::devices::tags::tag_words(doc, device),
                    point: crate::terminal_strips::terminal_blocks::connection_point_name(doc, *o),
                    place: place.unwrap_or_default(),
                    through,
                    page: shown.map(|(_, r)| r.page),
                    at,
                });
            }
        }
        targets.sort_by(|a, b| (a.device.as_str(), a.point.as_str()).cmp(&(b.device.as_str(), b.point.as_str())));
        targets.dedup();
        let text = ch.and_then(|c| c.text.clone());
        let tag = ch.and_then(|c| c.tag.clone());
        out.push(Row {
            card: card.id,
            card_tag: card.tag.clone(),
            rack: rack.clone(),
            slot: matches!(card.rack, RackRef::Rack(_)).then_some(card.slot).flatten(),
            ty: card.ty.code(),
            channel: i.saturating_add(card.first),
            index: i,
            address,
            address_out,
            typed,
            pins,
            state: card.state(i),
            text,
            safe: ch.and_then(|c| c.safe.clone()).filter(|_| safe_default.is_some()),
            safe_default: safe_default.clone(),
            safe_fixed,
            safety: card.safety.is_rated(),
            signal: usize::try_from(i).ok().and_then(|i| card.signals.get(i).copied()).flatten(),
            tag,
            test: crate::plc::signals::TestState::None,
            drawn: ch.is_some_and(|c| !c.points.is_empty()),
            place,
            page,
            at,
            targets,
            more,
            wire,
        });
    }
    out
}

/// `+:1 -:5` (one column for the CSV and the page).
pub fn pins_words(pins: &[(ecad_model::ChannelRole, String)]) -> String {
    if pins.len() == 1 {
        return pins.first().map(|(_, p)| p.clone()).unwrap_or_default();
    }
    pins.iter().map(|(r, p)| format!("{}:{p}", ecad_model::Word::word(*r))).collect::<Vec<_>>().join(" ")
}

/// `-S03:14, -K01:A1`; past the most a row names, how many more.
pub fn targets_words(r: &Row) -> String {
    let mut words: Vec<String> = r.targets.iter().map(|x| format!("{}:{}", x.device, x.point)).collect();
    if r.more > 0 {
        words.push(format!("and {} more", r.more));
    }
    words.join(", ")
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
    /// Outputs only.
    SafeState,
    /// The printed terminals of the channel on its slot.
    Terminal,
    /// The devices and connection points it goes to.
    GoesTo,
    /// Where the channel is drawn.
    Page,
}

impl IoColumn {
    /// Every column, in the page's order.
    pub const ALL: [IoColumn; 10] = [
        IoColumn::Channel,
        IoColumn::Address,
        IoColumn::OutputAddress,
        IoColumn::Variable,
        IoColumn::Description,
        IoColumn::Signal,
        IoColumn::SafeState,
        IoColumn::Terminal,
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
            IoColumn::SafeState => "Safe state",
            IoColumn::Terminal => "Terminal",
            IoColumn::GoesTo => "Goes to",
            IoColumn::Page => "Page",
        }
    }

    /// The channel field it shows, which a project may give its own name.
    fn field(self) -> Option<ecad_model::objects::fields::FieldId> {
        use ecad_model::objects::fields::FieldId as F;
        match self {
            IoColumn::Address => Some(F::ChannelAddress),
            IoColumn::Variable => Some(F::ChannelTag),
            IoColumn::Description => Some(F::ChannelText),
            IoColumn::SafeState => Some(F::ChannelSafeState),
            IoColumn::Channel | IoColumn::OutputAddress | IoColumn::Signal | IoColumn::Terminal | IoColumn::GoesTo | IoColumn::Page => None,
        }
    }

    /// Its heading as `doc` shows it: the project's own name for the field, else [`IoColumn::heading`].
    pub fn shown(self, doc: &Document) -> String {
        self.field().map_or_else(|| self.heading().to_string(), |f| crate::required_fields::heading(doc, f, self.heading()))
    }

    /// Its width on A3, millimetres. A longer text goes on in the lines below ([`IoColumn::lines`]).
    pub fn width(self) -> f64 {
        match self {
            IoColumn::Channel => 15.0,
            IoColumn::Address => 24.0,
            IoColumn::OutputAddress => 25.0,
            IoColumn::Variable => 62.0,
            IoColumn::Description => 88.0,
            IoColumn::Signal => 26.0,
            IoColumn::SafeState => 24.0,
            IoColumn::Terminal => 38.0,
            IoColumn::GoesTo => 66.0,
            IoColumn::Page => 22.0,
        }
    }

    /// What it says of channel `r`.
    fn value(self, r: &Row) -> String {
        match self {
            IoColumn::Channel => r.channel.to_string(),
            IoColumn::Address => r.address.clone().unwrap_or_default(),
            IoColumn::OutputAddress => r.address_out.clone().unwrap_or_default(),
            IoColumn::Variable => r.tag.clone().unwrap_or_default(),
            IoColumn::Description => r.text.clone().unwrap_or_default(),
            IoColumn::Signal => r.signal.map(|s| s.label().to_string()).unwrap_or_default(),
            IoColumn::SafeState => match (r.safe_fixed, r.safe_shown()) {
                (Some(s), _) => format!("{} (fixed)", crate::plc::signals::safe_words(s)),
                (None, Some((s, _))) => crate::plc::signals::safe_words(s),
                (None, None) => String::new(),
            },
            IoColumn::Terminal => pins_words(&r.pins),
            IoColumn::GoesTo => targets_words(r),
            IoColumn::Page => r.place.clone().unwrap_or_default(),
        }
    }

    /// Its printed lines for channel `r`: a typed address marked `*`, a spare channel saying `spare`, and nothing cut.
    pub fn lines(self, r: &Row, spare: &str) -> Vec<String> {
        let text = match self {
            IoColumn::Address => address_words(r),
            IoColumn::Description if r.text.is_none() && r.is_free() => spare.to_string(),
            _ => self.value(r),
        };
        crate::pages::generated::whole_lines(&text, self.width())
    }
}

/// The text a spare channel's description prints as.
pub fn spare_words(doc: &Document) -> String {
    ecad_model::registry::resolve(doc, &crate::defaults::plc::SPARE_TEXT, ecad_model::registry::Scope::project()).text()
}

/// How many lines each of card `card`'s rows prints on.
pub(crate) fn line_counts(doc: &Document, plc: &Plc, card: &CardData) -> Vec<usize> {
    let spare = spare_words(doc);
    rows_of(doc, plc, card).iter().map(|r| IoColumn::ALL.iter().map(|c| c.lines(r, &spare).len()).max().unwrap_or(1)).collect()
}

/// The release CSV, `None` when no card has channels.
pub(crate) fn csv_table(doc: &Document, plc: &Plc) -> Option<Table> {
    let cards = cards_in_order(plc);
    if cards.is_empty() {
        return None;
    }
    let c = |t: String| Cell { text: t, flag: None };
    let mut headers = vec![
        "Node",
        "Head",
        "Location",
        "Network",
        "Network address",
        "Node manufacturer",
        "Slot",
        "Slot tag",
        "PLC type",
        "Manufacturer",
        "Manufacturer Part No",
        "Used",
        "Reserved",
        "Spare",
    ];
    let mut names: Vec<Option<String>> = vec![None; headers.len()];
    headers.extend(IoColumn::ALL.iter().map(|x| x.heading()));
    names.extend(IoColumn::ALL.iter().map(|x| x.field().and_then(|f| crate::required_fields::name_of(doc, f))));
    // What a spreadsheet filters by, which the page says with a mark or not at all.
    headers.extend(["State", "Wire", "Typed", "Drawn"]);
    names.resize(headers.len(), None);
    let own = |v: &Option<String>| v.clone().unwrap_or_default();
    let yes = |b: bool| if b { "yes" } else { "no" }.to_string();
    let mut rows = Vec::new();
    for card in cards {
        let node = plc.node_of(card);
        let counts = card.counts();
        // The node's and the slot's cells, on every row.
        let mut heads: Vec<String> = match node {
            Some(n) => vec![n.tag.clone(), n.ty.code().to_string(), own(&n.location), own(&n.network), own(&n.address), own(&n.maker)],
            None => vec![String::new(); 6],
        };
        heads.extend([
            card.slot.filter(|_| node.is_some()).map(|s| s.to_string()).unwrap_or_default(),
            card.tag.clone(),
            card.ty.code().to_string(),
            own(&card.maker),
            own(&card.part_number),
            counts.used.to_string(),
            counts.reserved.to_string(),
            counts.spare.to_string(),
        ]);
        for r in rows_of(doc, plc, card) {
            let mut cells = heads.clone();
            cells.extend(IoColumn::ALL.iter().map(|x| x.value(&r)));
            cells.extend([r.state.word().to_string(), own(&r.wire), yes(r.typed), yes(r.drawn)]);
            rows.push(cells.into_iter().map(c).collect());
        }
    }
    Some(Table { names, headers, rows })
}

/// The cards a change of device `d` (its tag) or conductor `w` (its number) touches through their
/// nets: the cards with a channel point on them.
pub(crate) fn cards_on_nets_of(doc: &Document, plc: &Plc, d: Option<DeviceId>, w: Option<ecad_model::WireId>) -> Vec<DeviceId> {
    let conn = doc.connectivity();
    let mut nets = Vec::new();
    if let Some(d) = d {
        nets.extend(doc.connection_points_of(d).filter_map(|(t, _)| conn.net_of_connection_point(t)));
    }
    if let Some(w) = w {
        nets.extend(conn.net_of_conductor(w));
    }
    let mut out = Vec::new();
    for n in nets {
        let Some(net) = conn.net(n) else { continue };
        for t in &net.connection_points {
            if let Some(x) = doc.connection_points().get(t)
                && let Some(c) = x.device()
                && plc.cards.contains_key(&c)
                && channels::point_of(doc, *t).is_some()
            {
                out.extend(x.device());
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// The cards with a channel point on the nets of terminals `ts`.
pub(crate) fn cards_on_nets_of_connection_points(doc: &Document, plc: &Plc, ts: &[ecad_model::ConnectionPointId]) -> Vec<DeviceId> {
    let conn = doc.connectivity();
    let mut out = Vec::new();
    for n in ts.iter().filter_map(|t| conn.net_of_connection_point(*t)) {
        let Some(net) = conn.net(n) else { continue };
        for t in &net.connection_points {
            if let Some(x) = doc.connection_points().get(t)
                && let Some(c) = x.device()
                && plc.cards.contains_key(&c)
                && channels::point_of(doc, *t).is_some()
            {
                out.extend(x.device());
            }
        }
    }
    out.sort();
    out.dedup();
    out
}
