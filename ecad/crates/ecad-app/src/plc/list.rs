//! Lists ▸ PLC: rack chips, the rack's tiles as
//! the table's group strip, and under them the I/O column set
//! (`ecad_electrical::plc::iolist`) filtered to the selected card (`This card`) or grouped by card
//! (`All cards`). Description, Address and Pins are inputs that run `plcchannel`, a channel's type and signal are picked
//! from lists ([`offers`]) for every channel picked; everything else is read.
//!
//! **Update map.** The rows and tiles come from the kept PLC model (`ReportModels::plc`). After a commit
//! only the cards in `Plc::rows_changed` have their rows re-read and patched, and only the tiles
//! of the cards in `Plc::last_changed` or `rows_changed` are made again (a rack among them, or a
//! change in the chips, makes the shown rack's tiles again). A page renumber changes only the link
//! words of the tiles whose pages moved (their numbers are compared per tile, no rows made). A
//! commit that touches no PLC data patches nothing. Full rebuild only on first show, a reload of
//! the models (`build_id`), or another rack chip.
//!
//! The rack heading line, the tiles' kind words, the
//! card header with the PLC chip, **Compare**, **Export PLC variables** and **→ Page**, the signal columns
//! `Ch, Address, Tag, Description, Type, Safe, Drives, Page, PLC, Test`, free channels folded
//! after the first of a run, and Import tags with its preview. Each row
//! carries its sync state from the kept index (`Plc::sync`); the same update map patches it.

use ecad_text_macros::{en, tr};
use std::collections::{BTreeMap, BTreeSet, HashMap};

use ecad_electrical::commands::input::{Said, TextOrNumber};
use ecad_electrical::commands::request::line as command_line;
use ecad_electrical::plc::commands::exchange::{Plcexport, PlcexportParams, Plcimport, PlcimportParams};
use ecad_electrical::plc::commands::racks::{Plcadd, PlcaddParams};
use ecad_electrical::plc::commands::tags::{Plcmaketags, PlcmaketagsParams};

/// The row that asks what to add: the start of its buttons' ids (`ecad.plc.add.DQ`).
const ADD_ROW: &str = "ecad.plc.add";
use crate::plc::colours::Colours;
use crate::plc::offers;
use ecad_electrical::plc::iolist::{self, Field, Row};
use ecad_electrical::plc::overview::{self, Chip, Square, Tile, TileKind};
use ecad_electrical::plc::rack::{CardType, HEAD_TYPES, PlcType};
use ecad_electrical::plc::signals;
use ecad_electrical::reports::kept::ReportModels;
use ecad_engine::plc::commands::page::{Plcpage, PlcpageParams};
use ecad_model::{DeviceId, Document, PageId};
use ecad_widgets::table::strip::{self, Link, Mark, StripEvent, Tone};
use ecad_widgets::table::{Cell, Changed, Column, ColumnId, Table, TableEvent, TableSource, Width};

use crate::workspace::ListAction;

/// A row: its card and channel index.
pub(crate) type IoKey = (DeviceId, u32);

pub const CARD: ColumnId = ColumnId(0);
pub(crate) const RACK: ColumnId = ColumnId(1);
pub(crate) const SLOT: ColumnId = ColumnId(2);
pub(crate) const TYPE: ColumnId = ColumnId(3);
/// The PLC type column: its colour and its code.
const TYPE_W: f32 = 60.0;
/// The channel type column: its colour and the longest of its words (`Measurement`).
const KIND_W: f32 = 104.0;
pub const CHANNEL: ColumnId = ColumnId(4);
pub const ADDRESS: ColumnId = ColumnId(5);
pub const PINS: ColumnId = ColumnId(6);
pub const TEXT: ColumnId = ColumnId(7);
pub const STATE: ColumnId = ColumnId(8);
pub(crate) const TARGETS: ColumnId = ColumnId(9);
pub const WIRE: ColumnId = ColumnId(10);
pub const PLACE: ColumnId = ColumnId(11);
/// The signal's tag.
pub const TAG: ColumnId = ColumnId(12);
pub const SAFE: ColumnId = ColumnId(13);
pub(crate) const DRIVES: ColumnId = ColumnId(14);
pub const PAGE: ColumnId = ColumnId(15);
/// The signal the channel carries, by its exact name (`4..20 mA`): the slot's, or its own typed here.
pub(crate) const SIGNAL: ColumnId = ColumnId(20);
/// What the signal means in the plant: the value at its low end, at its high end, and their unit
/// (`0`, `1000`, `bar`). `0..1000 bar` typed in any of them sets all three.
pub const SCALE_MIN: ColumnId = ColumnId(21);
pub const SCALE_MAX: ColumnId = ColumnId(22);
pub const SCALE_UNIT: ColumnId = ColumnId(23);
/// Whether the channel is a safety channel: its own word, else its slot's, blank when nobody says.
pub const SAFETY: ColumnId = ColumnId(19);
/// Whether the channel is stated not to be used: ticked here.
pub(crate) const NOT_USED: ColumnId = ColumnId(18);

/// Stable ids (egui ids and author ids).
pub(crate) const CARD_HEAD: &str = "ecad.plc.cardhead";
pub(crate) const ADD_NODE: &str = "ecad.plc.addnode";
pub(crate) const NODES: &str = "ecad.plc.nodes";
/// A node as the Network view lists it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NodeRow {
    pub tag: String,
    /// What its head is (`CPU`).
    pub kind: String,
    /// Where it is and what it is for (`+CAB1 · =CTRL`).
    pub place: String,
    pub network: String,
    pub address: String,
    /// `06 / 32`.
    pub slots: String,
}

const NET_NODE: ColumnId = ColumnId(0);
const NET_KIND: ColumnId = ColumnId(1);
const NET_PLACE: ColumnId = ColumnId(2);
const NET_NETWORK: ColumnId = ColumnId(3);
const NET_ADDRESS: ColumnId = ColumnId(4);
const NET_SLOTS: ColumnId = ColumnId(5);
/// Its name on the network, the port it is connected by, the cable there and the page it is drawn on: no data yet.
const NET_NAME: ColumnId = ColumnId(6);
const NET_PORT: ColumnId = ColumnId(7);
const NET_CABLE: ColumnId = ColumnId(8);
const NET_PAGE: ColumnId = ColumnId(9);

/// The nodes as a table source, one row per node.
#[derive(Debug, Default)]
pub struct NetSource {
    cols: Vec<Column>,
    keys: Vec<usize>,
    pub rows: Vec<NodeRow>,
}

impl NetSource {
    fn set(&mut self, rows: Vec<NodeRow>) -> bool {
        if self.cols.is_empty() {
            self.cols = vec![
                Column::read(NET_NODE.0, en!("shell.ribbon.node"), Width::Initial(96.0)),
                Column::read(NET_KIND.0, en!("cables.editor.type"), Width::Initial(96.0)),
                Column::read(NET_PLACE.0, en!("cables.editor.location"), Width::Initial(160.0)),
                Column::read(NET_NETWORK.0, en!("page_types.network"), Width::Initial(160.0)),
                Column::read(NET_ADDRESS.0, en!("plc.detail.address"), Width::Initial(140.0)),
                Column::read(NET_NAME.0, en!("plc.list.name_on_the_network"), Width::Initial(160.0)),
                Column::read(NET_PORT.0, en!("developer.port"), Width::Initial(72.0)),
                Column::read(NET_CABLE.0, en!("cables.list.cable"), Width::Initial(80.0)),
                Column::read(NET_PAGE.0, en!("cables.detail.page"), Width::Initial(72.0)),
                Column::read(NET_SLOTS.0, en!("plc.list.slots"), Width::Remainder),
            ];
        }
        let changed = rows != self.rows;
        self.keys = (0..rows.len()).collect();
        self.rows = rows;
        changed
    }
}

impl TableSource for NetSource {
    type Key = usize;

    fn columns(&self) -> &[Column] {
        &self.cols
    }

    fn keys(&self) -> &[usize] {
        &self.keys
    }

    fn cell(&self, key: usize, col: ColumnId) -> Cell {
        let Some(r) = self.rows.get(key) else { return Cell::Empty };
        let dash = |v: &String| if v.is_empty() { "\u{2014}".to_string() } else { v.clone() };
        match col {
            NET_NODE => Cell::Text(r.tag.clone()),
            NET_KIND => Cell::read(r.kind.clone()),
            NET_PLACE => Cell::read(dash(&r.place)),
            NET_NETWORK => Cell::read(dash(&r.network)),
            NET_ADDRESS => Cell::read(dash(&r.address)),
            NET_SLOTS => Cell::read(r.slots.clone()),
            NET_NAME | NET_PORT | NET_CABLE | NET_PAGE => Cell::read("\u{2014}"),
            _ => Cell::Empty,
        }
    }
}

/// What Properties shows: the level last picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Focus {
    Node,
    #[default]
    Slot,
    Channel,
}

/// The three panels: node, slots, channels.
const NODE: usize = 0;
const SLOTS: usize = 1;
const CHANNELS: usize = 2;
/// The Network view's two panels: the drawing and the table of nodes.
const TOPOLOGY: usize = 3;
const NODES_TABLE: usize = 4;
/// A panel grip's width, px.
const GRIP_W: f32 = 14.0;
/// The room the pager takes under the channel table, px.
const PAGER_PX: f32 = 36.0;
/// A table row's height, px (a 30 px row; the header is one row too).
const TABLE_ROW_PX: f32 = 30.0;
/// The spare channel's Tag placeholder.
pub const FREE: &str = ecad_electrical::plc::iolist::FREE;

/// The strip's egui id.
pub const STRIP: &str = "ecad.plc.strip";
/// The strip's line when the project has no PLC cards.
pub const NO_CARDS: &str = "No PLC slots yet. Add a node, then its slots.";
/// The tooltip of a greyed write link.
pub const WRITES_OFF: &str = "Writes are off.";
/// The columns (without the PLC column):
/// one card's signal columns `Ch, Address, Tag, Description, Type, Safe, Drives, Page, Test`;
/// every card (`all`) keeps the same columns plus Tag and Safe. Address, Tag, Description, Safe and
/// Pins are set here.
pub fn columns(all: bool) -> Vec<Column> {
    if all {
        return vec![
            Column::read(CARD.0, en!("plc.list.card"), Width::Initial(56.0)).groupable(),
            Column::read(RACK.0, en!("shell.ribbon.node"), Width::Initial(56.0)).groupable(),
            Column::read(SLOT.0, en!("plc.slot"), Width::Initial(40.0)),
            Column::read(TYPE.0, en!("checks.which.field_card_function"), Width::Initial(TYPE_W)).groupable(),
            Column::read(CHANNEL.0, en!("plc.list.ch"), Width::Initial(32.0)),
            Column::set(ADDRESS.0, en!("plc.detail.address"), Width::Initial(80.0)),
            Column::set(TAG.0, en!("plc.tag"), Width::Initial(140.0)),
            Column::set(TEXT.0, en!("cables.editor.description"), Width::Initial(180.0)),
            Column::set(PINS.0, en!("commands.run.pins"), Width::Initial(64.0)),
            Column::read(STATE.0, en!("plc.list.state"), Width::Initial(80.0)).groupable(),
            Column::set(SAFE.0, en!("plc.detail.safe"), Width::Initial(84.0)),
            Column::read(TARGETS.0, en!("plc.list.wired_to"), Width::Initial(120.0)),
            Column::read(WIRE.0, en!("cables.list.wire"), Width::Initial(64.0)),
            Column::read(PLACE.0, en!("library.browser.place"), Width::Remainder),
        ];
    }
    vec![
        Column::read(CHANNEL.0, en!("plc.list.ch"), Width::Initial(32.0)),
        Column::set(ADDRESS.0, en!("plc.detail.address"), Width::Initial(80.0)),
        Column::set(TAG.0, en!("plc.tag"), Width::Initial(140.0)),
        Column::set(TEXT.0, en!("cables.editor.description"), Width::Initial(200.0)),
        Column::pick(TYPE.0, en!("plc.list.channel_type"), Width::Initial(KIND_W)),
        Column::pick(SIGNAL.0, en!("plc.detail.signal"), Width::Initial(152.0)),
        Column::set(SCALE_MIN.0, en!("plc.list.min"), Width::Initial(56.0)),
        Column::set(SCALE_MAX.0, en!("plc.list.max"), Width::Initial(56.0)),
        Column::pick(SCALE_UNIT.0, en!("reports.headers.unit"), Width::Initial(64.0)),
        Column::set(SAFE.0, en!("plc.list.safe_state"), Width::Initial(84.0)),
        Column::pick(SAFETY.0, en!("plc.list.safety"), Width::Initial(80.0)),
        Column::read(NOT_USED.0, en!("cables.list.not_used"), Width::Initial(72.0)),
        Column::read(DRIVES.0, en!("plc.detail.drives"), Width::Initial(120.0)),
        Column::read(PAGE.0, en!("cables.detail.page"), Width::Remainder),
    ]
}

/// The channel columns that show a field, for its display name (Settings ▸ Checks).
const FIELDS: [(ColumnId, ecad_model::objects::fields::FieldId); 4] = {
    use ecad_model::objects::fields::FieldId as F;
    [(ADDRESS, F::ChannelAddress), (TAG, F::ChannelTag), (TEXT, F::ChannelText), (SAFE, F::ChannelSafeState)]
};

/// The I/O rows as a table source.
#[derive(Debug)]
pub struct IoSource {
    cols: Vec<Column>,
    /// The colour of each PLC type, as the project sets it.
    pub(crate) colours: Colours,
    /// The fields the project renamed: the channel columns are headed by those names.
    names: crate::reports::report::Names,
    keys: Vec<IoKey>,
    rows: HashMap<IoKey, Row>,
    by_card: BTreeMap<DeviceId, Vec<IoKey>>,
    /// The card `This card` shows; `None`: every card.
    only: Option<DeviceId>,
    /// Inputs are offered (the project can be written).
    pub writable: bool,
    /// Free channels folded away after the first of a run (`This card` only), and whether the
    /// user unfolded them.
    pub folded: usize,
    pub unfold: bool,
    shown: std::collections::HashSet<IoKey>,
    /// The rows of one page (0: every row on one), the page shown from 0, and how many rows there are.
    pub per_page: usize,
    pub page: usize,
    pub total: usize,
}

impl Default for IoSource {
    fn default() -> Self {
        Self {
            cols: columns(true),
            colours: Colours::default(),
            names: Default::default(),
            keys: Vec::new(),
            rows: HashMap::new(),
            by_card: BTreeMap::new(),
            only: None,
            writable: false,
            folded: 0,
            unfold: true,
            shown: std::collections::HashSet::new(),
            per_page: 0,
            page: 0,
            total: 0,
        }
    }
}

impl IoSource {
    /// Replace card `c`'s rows; the keys that changed.
    fn set_card(&mut self, c: DeviceId, rows: Vec<Row>) -> Vec<IoKey> {
        let mut touched: Vec<IoKey> = self.by_card.remove(&c).unwrap_or_default();
        for k in &touched {
            self.rows.remove(k);
        }
        let keys: Vec<IoKey> = rows.iter().map(|r| (c, r.index)).collect();
        for r in rows {
            self.rows.insert((c, r.index), r);
        }
        touched.extend(keys.iter().copied());
        if !keys.is_empty() {
            self.by_card.insert(c, keys);
        }
        touched
    }

    /// Lay the keys out in card order (only the shown card's in `This card`, its free channels
    /// folded after the first of each run unless unfolded).
    fn order(&mut self, cards: &[DeviceId]) {
        let shown: Vec<DeviceId> = match self.only {
            Some(c) => vec![c],
            None => cards.to_vec(),
        };
        let all: Vec<IoKey> = shown.iter().flat_map(|c| self.by_card.get(c).cloned().unwrap_or_default()).collect();
        self.folded = 0;
        if self.only.is_some() && !self.unfold {
            let mut keys = Vec::with_capacity(all.len());
            let mut run = false;
            for k in all {
                let free = self.is_free(k);
                if free && run {
                    self.folded += 1;
                    continue;
                }
                run = free;
                keys.push(k);
            }
            self.keys = keys;
        } else {
            self.keys = all;
        }
        // One page of them when they do not fit the room.
        self.total = self.keys.len();
        if self.per_page > 0 && self.total > self.per_page {
            self.page = self.page.min((self.total - 1) / self.per_page);
            self.keys = self.keys.iter().copied().skip(self.page * self.per_page).take(self.per_page).collect();
        } else {
            self.page = 0;
        }
        self.shown = self.keys.iter().copied().collect();
    }

    /// A free channel: no tag, no description, not wired.
    pub fn is_free(&self, k: IoKey) -> bool {
        self.rows.get(&k).is_some_and(Row::is_free)
    }

    /// Show one card's rows (`Some`) or every card's.
    fn set_scope(&mut self, only: Option<DeviceId>) {
        self.only = only;
        self.cols = crate::reports::report::named_columns(columns(only.is_none()), &FIELDS, &self.names);
    }

    /// Row `k`.
    pub fn row(&self, k: IoKey) -> Option<&Row> {
        self.rows.get(&k)
    }

    /// The card `This card` shows.
    pub fn only(&self) -> Option<DeviceId> {
        self.only
    }
}

impl TableSource for IoSource {
    type Key = IoKey;

    fn columns(&self) -> &[Column] {
        &self.cols
    }

    fn keys(&self) -> &[IoKey] {
        &self.keys
    }

    fn contains(&self, key: IoKey) -> bool {
        self.only.is_none_or(|c| c == key.0) && self.rows.contains_key(&key) && self.shown.contains(&key)
    }

    fn cell(&self, key: IoKey, col: ColumnId) -> Cell {
        let Some(r) = self.rows.get(&key) else { return Cell::Empty };
        let input = |t: String| if self.writable { Cell::Input(t) } else { Cell::read(t) };
        // A free channel shows what its slot gives it (Ch, Address, Type, Signal), `spare` in Tag, an empty
        // Description (typing it reserves the channel), its range, its safe state, its safety and its tick.
        let always = matches!(col, CHANNEL | ADDRESS | TAG | TEXT | TYPE | NOT_USED | SAFETY | SIGNAL | SAFE | SCALE_MIN | SCALE_MAX | SCALE_UNIT);
        if self.only.is_some() && self.is_free(key) && !always {
            return Cell::Empty;
        }
        match col {
            TAG if r.tag.is_none() && self.is_free(key) => {
                Cell::read(if r.not_used { tr!("cables.list.not_used") } else { crate::text::label(FREE) })
            }
            TAG => input(r.tag.clone().unwrap_or_default()),
            // What the part fixes is read, and says so; any other is set here by its word.
            SAFE if r.safe_fixed.is_some() => {
                Cell::read(tr!("plc.list.safe_fixed", state = r.safe_shown().map(|(s, _)| signals::safe_words(s)).unwrap_or_default()))
            }
            SAFE => match r.safe_shown() {
                Some((s, _)) => input(signals::safe_words(s)),
                None => Cell::read("\u{2014}"),
            },
            // In a slot's own table, what each channel is; among every slot's, the slot's type.
            TYPE => {
                let own = r.signal.as_ref().filter(|_| self.only.is_some()).map(|s| signals::kind_code(s.kind()));
                let code = own.unwrap_or(&r.ty);
                match self.colours.of_code(code) {
                    Some(h) => Cell::Colour(vec![h.shown()], code.into()),
                    None => Cell::read(code),
                }
            }
            DRIVES => {
                let (d, _) = signals::drives(&r.targets);
                let go = d.first().is_some_and(|t| t.page.is_some() && t.at.is_some());
                Cell::Read { text: signals::drives_words(&r.targets), go }
            }
            PAGE => Cell::Read { text: r.place.clone().unwrap_or_else(|| "none".into()), go: r.page.is_some() },
            NOT_USED => Cell::Check(r.not_used),
            // Its own, else its slot's; blank when nobody says, which is not "no".
            SAFETY => input(r.safety.map(|s| offers::safety_words(s).to_string()).unwrap_or_default()),
            SIGNAL => input(r.signal.as_ref().map(|s| s.label().to_string()).unwrap_or_default()),
            // Only a channel of a value stands for one.
            SCALE_MIN | SCALE_MAX | SCALE_UNIT if !r.has_range() => Cell::read("\u{2014}"),
            SCALE_MIN => input(r.shown(Field::Min)),
            SCALE_MAX => input(r.shown(Field::Max)),
            SCALE_UNIT => input(r.shown(Field::Unit)),
            CARD => Cell::read(r.card_tag.clone()),
            RACK => Cell::read(r.rack.clone().unwrap_or_default()),
            SLOT => Cell::read(r.slot.map(|s| s.to_string()).unwrap_or_default()),
            CHANNEL => Cell::read(r.channel.to_string()),
            ADDRESS => input(iolist::address_words(r)),
            PINS => input(iolist::pins_words(&r.pins)),
            TEXT => input(r.text.clone().unwrap_or_default()),
            STATE => Cell::read(r.state.word()),
            TARGETS => Cell::read(iolist::targets_words(r)),
            WIRE => Cell::read(iolist::wires_words(r)),
            PLACE => Cell::Read { text: r.place.clone().unwrap_or_default(), go: r.page.is_some() },
            _ => Cell::Empty,
        }
    }

    fn picks(&self, key: IoKey, col: ColumnId) -> ecad_widgets::pick::PickList {
        let kind = self.rows.get(&key).and_then(|r| r.signal.as_ref()).map(|s| s.kind());
        match (col, kind) {
            (TYPE, kind) => offers::kinds(&self.colours, kind),
            (SIGNAL, Some(kind)) => offers::signals(kind),
            (SCALE_UNIT, Some(kind)) if kind.has_range() => offers::units(),
            (SAFETY, _) => offers::safety(),
            _ => ecad_widgets::pick::PickList::default(),
        }
    }

    fn own_value(&self, col: ColumnId, typed: &str) -> String {
        if col == SCALE_UNIT { offers::own_unit(typed) } else { offers::own_signal(typed) }
    }

    fn row_label(&self, key: IoKey, _: &ecad_widgets::table::Words) -> String {
        self.rows.get(&key).map_or_else(String::new, |r| {
            tr!("plc.list.channel_card_tag_channel", card_tag = r.card_tag.to_string(), channel = r.channel.to_string())
        })
    }
}

/// The `plcchannel` line an edit of `col` in row `r` writes, or `None` when the
/// column is not set here or nothing would change.
pub fn edit_line(r: &Row, col: ColumnId, value: &str) -> Option<String> {
    let field = match col {
        TEXT => Field::Text,
        TAG => Field::Tag,
        SAFE => Field::Safe,
        ADDRESS => Field::Address,
        PINS => Field::Pins,
        // One of the person's own is a signal of the kind the channel has.
        TYPE if value.trim_start().starts_with(ecad_model::objects::plc::CUSTOM_SIGNAL) => Field::Signal,
        TYPE => Field::Kind,
        SIGNAL => Field::Signal,
        SCALE_MIN => Field::Min,
        SCALE_MAX => Field::Max,
        SCALE_UNIT => Field::Unit,
        SAFETY => Field::Safety,
        NOT_USED => Field::NotUsed,
        _ => return None,
    };
    r.edit_line(field, value)
}

/// The line that sets `col` of every channel in `rows` to `value` together, as [`edit_line`] does one. A signal goes to
/// those of `of`'s kind, and a range to those that can have one: another kind does not carry it. `None` for one channel, or a column that is each channel's own.
fn edit_lines(rows: &[&Row], of: &Row, col: ColumnId, value: &str) -> Option<String> {
    use ecad_electrical::plc::commands::channel::{Plcchannel, PlcchannelParams};
    let kind = |r: &Row| r.signal.as_ref().map(ecad_model::objects::plc::Signal::kind);
    let is_range = matches!(col, SCALE_MIN | SCALE_MAX | SCALE_UNIT);
    let is_signal = col == SIGNAL || col == TYPE && value.trim_start().starts_with(ecad_model::objects::plc::CUSTOM_SIGNAL);
    let rows: Vec<&&Row> = rows.iter().filter(|r| r.card == of.card && (!is_signal || kind(r) == kind(of)) && (!is_range || r.has_range())).collect();
    if rows.len() < 2 {
        return None;
    }
    let channels = Some(rows.iter().map(|r| TextOrNumber::Number(r.channel.into())).collect());
    let mut p = PlcchannelParams { card: of.card.hex(), channels, ..PlcchannelParams::default() };
    let text = Some(Some(value.trim().to_string()));
    match col {
        TYPE | SIGNAL if is_signal => p.signal = text,
        TYPE => p.kind = text,
        SCALE_MIN => p.give_range(Field::Min, value),
        SCALE_MAX => p.give_range(Field::Max, value),
        SCALE_UNIT => p.give_range(Field::Unit, value),
        SAFETY => p.safety = text,
        NOT_USED => p.not_used = ecad_model::naming::words::flag(value),
        _ => return None,
    }
    command_line::<Plcchannel>(&p).ok()
}

/// The mark of a square.
fn mark_of(s: Square) -> Mark {
    use ecad_electrical::plc::ChannelState;
    match s.state {
        _ if s.check => Mark::Alert,
        ChannelState::Used => Mark::On,
        ChannelState::Spare | ChannelState::NotUsed => Mark::Off,
        ChannelState::Reserved => Mark::Soft,
    }
}

/// `9 used, 1 reserved, 6 spare`, and `, 1 not used` when one is, in the language shown.
fn counts_words(n: ecad_electrical::plc::ChannelCounts) -> String {
    if n.not_used > 0 {
        return tr!(
            "plc.list.counts_not_used",
            used = n.used.to_string(),
            reserved = n.reserved.to_string(),
            spare = n.spare.to_string(),
            not_used = n.not_used.to_string()
        );
    }
    tr!("plc.list.counts", used = n.used.to_string(), reserved = n.reserved.to_string(), spare = n.spare.to_string())
}

/// The list action that runs `line`, when it could be written.
fn run(line: Result<String, ecad_electrical::CmdError>) -> Option<ListAction> {
    line.ok().map(ListAction::Run)
}

/// What a tile's link part does.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum TileLink {
    Checks(DeviceId),
    Place { slot: u32 },
}

/// A tile as the strip draws it, and what its links do.
fn strip_tile(t: &Tile, numbers: &[String], writable: bool, doc: &Document, colours: &Colours) -> (strip::Tile, Vec<Vec<TileLink>>) {
    let name = format!("ecad.plc.tile.{}", t.element());
    let mut lines = Vec::new();
    let mut acts = Vec::new();
    let off = (!writable).then(|| crate::text::label(WRITES_OFF).into());
    let free = t.kind == TileKind::Free;
    // Only what can be acted on is a link: add to a free slot, a slot's checks. Where it is drawn, or
    // making its page, is the mark beside the tag.
    match t.kind {
        TileKind::Free => {
            lines.push(vec![Link {
                text: tr!("plc.list.add_a_slot").into(),
                tone: Tone::Accent,
                enabled: writable,
                tip: off,
                name: format!("{name}.place"),
            }]);
            acts.push(vec![TileLink::Place { slot: t.slot.unwrap_or(0) }]);
        }
        TileKind::Card(c) | TileKind::Rack(c) if t.checks > 0 => {
            let words =
                if t.checks == 1 { tr!("plc.list.n1_check").to_string() } else { tr!("plc.list.checks_checks", checks = t.checks.to_string()) };
            lines.push(vec![Link { text: words, tone: Tone::Error, enabled: true, tip: None, name: format!("{name}.checks") }]);
            acts.push(vec![TileLink::Checks(c)]);
        }
        TileKind::Card(_) | TileKind::Rack(_) => {}
    }
    let head = match t.kind {
        TileKind::Rack(_) => crate::text::label(&t.head).to_string(),
        // A slot by its number in the language shown; a card in no slot or rack by its words.
        TileKind::Card(_) | TileKind::Free => match t.slot {
            Some(n) => tr!("plc.words.slot_n", n = n.to_string()),
            None => crate::text::label(&t.head).to_string(),
        },
    };
    let tips = match t.card() {
        Some(c) => (0..t.squares.len()).map(|i| tip_words(doc, c, t, i)).collect(),
        None => Vec::new(),
    };
    // The mark's stable id, its words and what it does.
    let go = match (t.kind, numbers.first()) {
        (TileKind::Free, _) => None,
        (TileKind::Card(_) | TileKind::Rack(_), _) if !t.drawn => {
            Some((format!("{name}.makepage"), tr!("plc.card_editor.make_its_page").to_string(), strip::GoKind::Make))
        }
        (_, Some(n)) => Some((format!("{name}.page.{n}"), tr!("plc.list.go_to_page_n", n = n.to_string()), strip::GoKind::GoTo)),
        (_, None) => None,
    };
    // What it is, less what the line above already says (a CPU, or a type of the person's own, with no description).
    let title = crate::text::label(&t.title).to_string();
    let kind = if free || t.kind_words.eq_ignore_ascii_case(&t.title) { String::new() } else { crate::text::said(&t.kind_said) };
    let kind = kind.strip_prefix(&format!("{title}, ")).map(str::to_string).unwrap_or(kind);
    let tile = strip::Tile {
        name: name.clone(),
        head,
        title: if free { String::new() } else { t.tag.clone() },
        lines: if free { Vec::new() } else { vec![title] },
        kind,
        hue: t.ty.and_then(|ty| colours.hue(ty)),
        marks: t.squares.iter().map(|s| mark_of(*s)).collect(),
        mark_name: format!("{name}.ch."),
        tips,
        links: lines,
        dashed: free,
        go_enabled: go.as_ref().is_none_or(|(_, _, k)| *k == strip::GoKind::GoTo || writable),
        go_tip: go.as_ref().map(|(_, words, _)| words.clone()).unwrap_or_default(),
        go: go.map(|(name, _, k)| (name, k)),
    };
    (tile, acts)
}

/// A square's hover words: `-A03 channel 3 · Q0.3 · Pump 1 run`.
fn tip_words(doc: &Document, c: DeviceId, t: &Tile, i: usize) -> String {
    let n = u32::try_from(i).unwrap_or(0);
    let first = ecad_electrical::plc::channels::first_number(doc, c);
    let state = t.squares.get(i).map_or("", |s| crate::text::label(s.words()));
    tr!("plc.list.tag_channel_first_state", tag = t.tag.to_string(), first = n.saturating_add(first).to_string(), state = state.to_string())
}

/// What the add row is asked for: a node, by its head, or a slot at this number of the node shown, by its PLC type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Adding {
    Node,
    Slot(u32),
}

/// A PLC type as the add row and a slot's Type offer it: its code and what it is.
pub(crate) fn plc_type_words(t: CardType) -> String {
    let what = match t {
        CardType::Cpu => return tr!("checks.word.cpu").into(),
        CardType::Im => return tr!("plc.words.bus_coupler").into(),
        CardType::Di => tr!("plc.words.digital_inputs"),
        CardType::Dq => tr!("plc.words.digital_outputs"),
        CardType::Ai => tr!("plc.words.analogue_inputs"),
        CardType::Ao => tr!("plc.words.analogue_outputs"),
        CardType::Mixed => tr!("plc.words.mixed_channels"),
        CardType::Position => tr!("plc.words.position_inputs"),
        CardType::Measurement => tr!("plc.words.measurement_inputs"),
        CardType::Drive => return tr!("plc.words.drive").into(),
        CardType::SafetyLogic => return tr!("plc.words.safety_logic").into(),
        CardType::PotentialDistribution => return tr!("plc.words.potential_distribution").into(),
        CardType::Fusing => return tr!("plc.words.fusing").into(),
        CardType::EndCap => return tr!("plc.words.end_cap").into(),
        CardType::Shield => return tr!("cables.editor.shield").into(),
        CardType::Iol => tr!("plc.words.io_link_ports"),
        CardType::Ps => tr!("checks.word.power_supply"),
        CardType::Pm => tr!("plc.words.power_feed"),
        CardType::Cm => tr!("plc.words.communication"),
        CardType::Custom => return tr!("plc.words.other_type").into(),
    };
    format!("{} \u{b7} {what}", t.shown())
}

/// What a node can hold and supply, as Properties sets it: its slot limit and its head's backplane current (`2000 mA`,
/// empty when not set).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Limits {
    pub slots: String,
    pub backplane: String,
}

/// A current in mA with its unit, empty when it is not known.
pub(crate) fn milliamps(v: Option<f64>) -> String {
    v.map(|v| format!("{} mA", ecad_model::geometry::units::number_text(v, ""))).unwrap_or_default()
}

/// Lists ▸ PLC: the chips, the strip, the source, the table and what it last read.
#[derive(Debug)]
pub struct IoView {
    pub source: IoSource,
    pub table: Table<IoKey>,
    /// (project serial, models build) of the last full build, and the models' revision read.
    built: Option<(u64, u64)>,
    /// The model's update count read (`Plc::updates`).
    revision: u64,
    /// Full rebuilds, and the cards patched in all (tests).
    pub rebuilds: u64,
    pub patched: u64,
    /// The rack chips, and the one shown.
    pub chips: Vec<Chip>,
    pub chip: usize,
    /// The shown chip's tiles, as read and as the strip draws them, and what their links do.
    pub tiles: Vec<Tile>,
    pub strip: Vec<strip::Tile>,
    /// Each tile's symbols, first page first: selecting a tile selects them, so the inspector
    /// shows the card.
    pub symbols: Vec<Vec<ecad_model::RepresentationId>>,
    links: Vec<Vec<Vec<TileLink>>>,
    /// Each tile's page numbers as last shown.
    pub(crate) numbers: Vec<Vec<String>>,
    /// The node's channels counted: `9 used, 1 reserved, 6 spare`.
    pub totals: String,
    /// The selected tile.
    pub selected: Option<usize>,
    /// `All cards` (else `This card`).
    pub all_cards: bool,
    /// Tile builds of the whole strip, and single tiles made again (tests: the update map).
    pub strip_builds: u64,
    pub tiles_patched: u64,
    /// The cell whose edit is running, for its refusal.
    pending: Option<(IoKey, ColumnId)>,
    /// A row to select once the table shows its card.
    pending_reveal: Option<IoKey>,
    /// `Slots 06 / 32 · Power 200 mA / 3 A`: the node's slots used of those it has, and the backplane current
    /// its slots draw of what its head supplies (only when the head's supply is stored).
    pub slots_line: String,
    /// What its slots draw from its backplane, of what its head supplies.
    pub backplane_line: String,
    /// What the picked node can hold and supply, as Properties sets it.
    pub limits: Limits,
    /// The selected card's header.
    pub head: Option<CardHead>,
    /// The path row of Import or Export PLC variables.
    pub path_row: Option<PathRow>,
    /// The add row, when it is open: what is being added, and whether its first choice takes the focus next frame.
    pub adding: Option<Adding>,
    add_focus: bool,
    /// Something was added here: it is picked when it is read.
    added: bool,
    /// An import is running: its refusal shows in the path row; done, the row closes.
    importing: bool,
    /// The folder last used, while the app runs.
    pub folder: String,
    /// The project's name, for the file name offered.
    project_name: String,
    /// The `plcrack` page and its number (the footer's sentence).
    pub book_page: Option<(PageId, String)>,
    /// Lay the rows out again (free channels unfolded).
    reorder: bool,
    /// The card editor's fields, and its folded sections (the right panel).
    pub card_editor: crate::plc::card_editor::State,
    pub card_folded: BTreeSet<String>,
    /// The node picker's tiles, one per chip.
    pub picks: Vec<strip::Pick>,
    /// The sections folded away: node, slots, channels.
    pub folded: [bool; 5],
    /// The slots in two rows (else one).
    pub two_rows: bool,
    /// The Network view's rows and table.
    pub net: NetSource,
    pub net_table: Table<usize>,
    /// The level Properties shows.
    pub focus: Focus,
    /// The picked slot's values, read for Properties when it is drawn.
    pub slot_info: Option<crate::plc::card_editor::Info>,
    /// The shown node's network and its address there (empty: not set).
    pub node_net: (String, String),
    /// The panels from the top down, each one's height as last drawn, and where each was drawn.
    pub order: [usize; 3],
    /// The Network view's two panels from the top down.
    pub net_order: [usize; 2],
    heights: [f32; 5],
    rects: [eframe::egui::Rect; 5],
    /// The remembered arrangement was applied.
    remembered: bool,
    /// A panel being dragged by its grip, and the pointer's height.
    panel_drag: Option<(usize, f32)>,
}

/// The card header's words and targets.
#[derive(Debug, Clone, PartialEq)]
pub struct CardHead {
    pub card: Option<DeviceId>,
    pub rack: Option<DeviceId>,
    /// `-A03 · output card · slot 2`.
    pub title: String,
    /// `→ Page 5`.
    pub page: Option<(PageId, String)>,
}

/// What the path row does.
#[derive(Debug, Clone, PartialEq)]
pub enum PathKind {
    Import,
    /// Export the rack of the selected card, or every rack.
    Export {
        rack: Option<DeviceId>,
        all: bool,
    },
}

/// The app's path row: the file and its refusal.
#[derive(Debug, Clone, PartialEq)]
pub struct PathRow {
    pub kind: PathKind,
    pub path: String,
    pub error: Option<String>,
}

impl Default for IoView {
    fn default() -> Self {
        let mut table = Table::new("ecad.iolist", "I/O");
        table.empty = tr!("plc.list.no_plc_cards_with_channels_yet");
        Self {
            source: IoSource::default(),
            table,
            built: None,
            revision: 0,
            rebuilds: 0,
            patched: 0,
            chips: Vec::new(),
            chip: 0,
            tiles: Vec::new(),
            strip: Vec::new(),
            symbols: Vec::new(),
            links: Vec::new(),
            numbers: Vec::new(),
            totals: String::new(),
            selected: None,
            all_cards: false,
            strip_builds: 0,
            tiles_patched: 0,
            pending: None,
            pending_reveal: None,
            slots_line: String::new(),
            backplane_line: String::new(),
            limits: Limits::default(),
            head: None,
            path_row: None,
            adding: None,
            add_focus: false,
            added: false,
            importing: false,
            folder: String::new(),
            project_name: String::new(),
            book_page: None,
            reorder: false,
            card_editor: Default::default(),
            card_folded: BTreeSet::new(),
            picks: Vec::new(),
            folded: [false; 5],
            two_rows: false,
            net: NetSource::default(),
            net_table: Table::new("ecad.plc.network", ecad_text_macros::tr!("page_types.network")),
            focus: Focus::default(),
            slot_info: None,
            node_net: Default::default(),
            order: [NODE, SLOTS, CHANNELS],
            net_order: [TOPOLOGY, NODES_TABLE],
            heights: [0.0; 5],
            rects: [eframe::egui::Rect::ZERO; 5],
            remembered: false,
            panel_drag: None,
        }
    }
}

impl IoView {
    /// Forget what was read: the next sync rebuilds.
    pub fn invalidate(&mut self) {
        self.built = None;
    }

    /// Open the row that asks what `what` is to be, in its panel.
    fn ask_type(&mut self, what: Adding) {
        self.adding = Some(what);
        self.add_focus = true;
        let panel = match what {
            Adding::Node => NODE,
            Adding::Slot(_) => SLOTS,
        };
        self.folded[panel] = false;
        self.folded[TOPOLOGY] = false;
    }

    /// Add what the open row asks for as a `ty`, on no page: Make its page draws it.
    fn add(&mut self, ty: &str) -> Option<ListAction> {
        use ecad_electrical::commands::input::Words;
        let plc_type = Some(Said(PlcType::read(ty)?));
        let p = match self.adding? {
            Adding::Node => PlcaddParams { plc_type, ..PlcaddParams::default() },
            Adding::Slot(slot) => PlcaddParams {
                plc_type,
                rack: Some(Some(self.node()?.hex())),
                slot: Some(TextOrNumber::Number(slot.into())),
                ..PlcaddParams::default()
            },
        };
        self.adding = None;
        self.added = true;
        run(command_line::<Plcadd>(&p))
    }

    /// Pick the node or slot just added when it is read.
    pub(crate) fn pick_added(&mut self) {
        self.added = true;
    }

    /// The device Make its page, Go to its page and the Rows buttons act on: what Properties shows, the node or the picked slot.
    pub fn picked(&self) -> Option<DeviceId> {
        let node = || self.node().filter(|_| self.focus == Focus::Node);
        node().or_else(|| match self.selected_device()?.1 {
            TileKind::Card(c) | TileKind::Rack(c) => Some(c),
            TileKind::Free => None,
        })
    }

    /// The tile of device `c`.
    pub(crate) fn tile_of(&self, c: DeviceId) -> Option<usize> {
        self.tiles.iter().position(|t| matches!(t.kind, TileKind::Card(x) | TileKind::Rack(x) if x == c))
    }

    /// The node shown: the picked chip's head device.
    pub(crate) fn node(&self) -> Option<DeviceId> {
        match self.chips.get(self.chip) {
            Some(Chip::Rack(r, _)) => Some(*r),
            _ => None,
        }
    }

    /// The selected tile's device: a slot's card, or the node's head.
    pub(crate) fn selected_device(&self) -> Option<(usize, TileKind)> {
        self.selected.and_then(|i| self.tiles.get(i).map(|t| (i, t.kind)))
    }

    /// The selected card, if the selected tile is one.
    pub(crate) fn selected_card(&self) -> Option<DeviceId> {
        self.selected.and_then(|i| self.tiles.get(i)).and_then(Tile::card)
    }

    /// The page numbers of a tile's pages.
    fn numbers_of(doc: &Document, t: &Tile) -> Vec<String> {
        t.pages.iter().map(|p| ecad_electrical::references::cables::page_number(doc, *p)).collect()
    }

    /// Make the shown chip's tiles again.
    fn build_strip(&mut self, doc: &Document, o: &ReportModels) {
        let plc = &o.plc;
        let now = overview::chips(plc);
        let keep = self.chips.get(self.chip).cloned();
        let added = std::mem::take(&mut self.added);
        let new = now.iter().find(|c| added && !self.chips.iter().any(|b| same_chip(b, c))).cloned();
        let before: Vec<DeviceId> = self.tiles.iter().filter_map(Tile::card).collect();
        self.chips = now;
        if new.is_some() {
            self.focus = Focus::Node;
        }
        self.chip = new.clone().or(keep).and_then(|k| self.chips.iter().position(|c| same_chip(c, &k))).unwrap_or(0);
        let mut card = self.selected_card();
        let tiles = self.chips.get(self.chip).map(|c| overview::chip_tiles(doc, plc, c)).unwrap_or_default();
        if added
            && new.is_none()
            && let Some(c) = tiles.iter().filter_map(Tile::card).find(|c| !before.contains(c))
        {
            card = Some(c);
            self.focus = Focus::Slot;
        }
        self.totals = self.chips.get(self.chip).map(|c| counts_words(overview::chip_counts(plc, c))).unwrap_or_default();
        self.numbers = tiles.iter().map(|t| Self::numbers_of(doc, t)).collect();
        let made: Vec<_> = tiles.iter().zip(&self.numbers).map(|(t, n)| strip_tile(t, n, self.source.writable, doc, &self.source.colours)).collect();
        self.strip = made.iter().map(|(t, _)| t.clone()).collect();
        self.links = made.into_iter().map(|(_, l)| l).collect();
        self.symbols = tiles.iter().map(|t| symbols_of(doc, t)).collect();
        self.tiles = tiles;
        // Keep the selected card when it is still shown, else the first card tile.
        self.selected =
            card.and_then(|c| self.tiles.iter().position(|t| t.card() == Some(c))).or_else(|| self.tiles.iter().position(|t| t.card().is_some()));
        self.strip_builds += 1;
    }

    /// Make tile `i` again from the model.
    fn patch_tile(&mut self, doc: &Document, o: &ReportModels, i: usize) {
        let Some(c) = self.tiles.get(i).and_then(Tile::card) else { return };
        let Some(card) = o.plc.cards.get(&c) else { return };
        let head = self.tiles.get(i).map(|t| t.head.clone()).unwrap_or_default();
        let t = overview::card_tile(doc, &o.plc, card, head);
        let numbers = Self::numbers_of(doc, &t);
        let (st, links) = strip_tile(&t, &numbers, self.source.writable, doc, &self.source.colours);
        if let Some(s) = self.symbols.get_mut(i) {
            *s = symbols_of(doc, &t);
        }
        if let (Some(a), Some(b), Some(c2), Some(d)) = (self.tiles.get_mut(i), self.strip.get_mut(i), self.links.get_mut(i), self.numbers.get_mut(i))
        {
            *a = t;
            *b = st;
            *c2 = links;
            *d = numbers;
        }
        self.tiles_patched += 1;
    }

    /// The table's scope from the selection: the selected card, or every card.
    fn apply_scope(&mut self, cards: &[DeviceId]) {
        let only = if self.all_cards { None } else { self.selected_card() };
        if only != self.source.only() || self.source.columns().len() != columns(only.is_none()).len() || std::mem::take(&mut self.reorder) {
            self.source.set_scope(only);
            self.source.order(cards);
            self.table.reset();
            self.table.update(&self.source, Changed::All);
            if only.is_none() && self.table.view.group_by().is_none() && cards.len() > 1 {
                self.table.view.set_group(&self.source, Some(CARD));
            }
        }
        if let Some(k) = self.pending_reveal.take() {
            self.table.reveal(&[k]);
        }
    }

    /// Bring the view up to date with the models (the update map in the module docs). `writable`:
    /// the project can be written now.
    pub fn sync(&mut self, serial: u64, doc: &Document, o: &ReportModels, writable: bool) {
        let cards: Vec<DeviceId> = iolist::cards_in_order(&o.plc).into_iter().map(|c| c.id).collect();
        // A changed display name heads the columns again: read everything again (rare).
        let colours = Colours::of(doc);
        if self.source.writable != writable || self.source.names != *o.field_names() || self.source.colours != colours {
            self.source.writable = writable;
            self.source.colours = colours;
            self.built = None;
        }
        if self.built != Some((serial, o.build_id)) {
            let only = self.source.only();
            self.source = IoSource {
                writable,
                colours: self.source.colours.clone(),
                names: o.field_names().clone(),
                per_page: self.source.per_page,
                page: self.source.page,
                ..IoSource::default()
            };
            for card in iolist::cards_in_order(&o.plc) {
                self.source.set_card(card.id, iolist::rows_of(doc, &o.plc, card));
            }
            self.build_strip(doc, o);
            self.source.set_scope(only);
            self.source.order(&cards);
            self.built = Some((serial, o.build_id));
            self.revision = o.plc.updates;
            self.rebuilds += 1;
            self.table.reset();
            self.table.update(&self.source, Changed::All);
            self.apply_scope(&cards);
            self.after_sync(doc, o);
            return;
        }
        if o.plc.updates == self.revision {
            self.renumbered(doc);
            self.apply_scope(&cards);
            self.after_sync(doc, o);
            return;
        }
        // An update missed (the view was not shown): read everything again.
        if o.plc.updates != self.revision.wrapping_add(1) {
            self.built = None;
            return self.sync(serial, doc, o, writable);
        }
        self.revision = o.plc.updates;
        let mut touched = Vec::new();
        for c in &o.plc.rows_changed {
            let rows = o.plc.cards.get(c).filter(|x| x.has_channels).map(|card| iolist::rows_of(doc, &o.plc, card)).unwrap_or_default();
            touched.extend(self.source.set_card(*c, rows));
            self.patched += 1;
        }
        // A card gone or no longer listed.
        let gone: Vec<DeviceId> = self.source.by_card.keys().copied().filter(|c| !cards.contains(c)).collect();
        for c in gone {
            touched.extend(self.source.set_card(c, Vec::new()));
        }
        // The strip: the tiles of the changed cards; a changed rack or chip set makes it again.
        let changed: BTreeSet<DeviceId> = o.plc.last_changed.iter().chain(o.plc.rows_changed.iter()).copied().collect();
        if !changed.is_empty() {
            let rack_changed = changed.iter().any(|c| o.plc.racks.contains_key(c) || !o.plc.cards.contains_key(c));
            let chips_moved = overview::chips(&o.plc) != self.chips;
            let shown: Vec<usize> =
                self.tiles.iter().enumerate().filter(|(_, t)| t.card().is_some_and(|c| changed.contains(&c))).map(|(i, _)| i).collect();
            // A card that moved in or out of the shown rack changes the layout.
            let moved = changed.iter().any(|c| {
                let here = self.tiles.iter().any(|t| t.card() == Some(*c));
                let belongs = o.plc.cards.get(c).is_some_and(|card| match (self.chips.get(self.chip), card.rack) {
                    (Some(Chip::Rack(r, _)), ecad_electrical::plc::rack::RackRef::Rack(x)) => *r == x,
                    (Some(Chip::NoRack(_)), ecad_electrical::plc::rack::RackRef::Rack(_)) => false,
                    (Some(Chip::NoRack(_)), _) => true,
                    _ => false,
                });
                here != belongs || (here && o.plc.cards.get(c).map(|x| x.slot) != self.tiles.iter().find(|t| t.card() == Some(*c)).map(|t| t.slot))
            });
            if rack_changed || chips_moved || moved {
                self.build_strip(doc, o);
            } else {
                for i in shown {
                    self.patch_tile(doc, o, i);
                }
                self.totals = self.chips.get(self.chip).map(|c| counts_words(overview::chip_counts(&o.plc, c))).unwrap_or_default();
            }
        }
        if !touched.is_empty() {
            self.source.order(&cards);
            self.table.update(&self.source, Changed::Keys(touched));
        }
        self.apply_scope(&cards);
        self.after_sync(doc, o);
    }

    /// The rack heading, the card header and the book's overview page, from the kept
    /// model (words only; no rows made).
    fn after_sync(&mut self, doc: &Document, o: &ReportModels) {
        let plc = &o.plc;
        self.project_name = ecad_electrical::pages::frames::project_text(doc, ecad_electrical::pages::frames::TITLE)
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| tr!("inspector.checks_tab.project").into());
        // The node picker: tag and kind, then its channels.
        self.picks = self
            .chips
            .iter()
            .map(|c| {
                let words = c.words();
                let (title, kind) = match c {
                    Chip::Rack(..) => {
                        words.split_once(' ').map_or((words.clone(), String::new()), |(a, b)| (a.to_string(), crate::text::label(b).to_string()))
                    }
                    Chip::NoRack(_) => (tr!("plc.list.no_node").to_string(), String::new()),
                };
                // Where it is, what it is for and its address on the network; its channels when none is set.
                let line = match c {
                    Chip::Rack(r, _) => [
                        ecad_electrical::locations::resolve(doc, *r).value,
                        ecad_electrical::locations::resolve_function(doc, *r).value,
                        ecad_electrical::plc::edit::station_of(doc, *r).and_then(|s| s.address.as_ref()).map(ToString::to_string),
                    ]
                    .into_iter()
                    .flatten()
                    .filter(|w| !w.is_empty())
                    .collect::<Vec<_>>()
                    .join(" \u{b7} "),
                    Chip::NoRack(_) => String::new(),
                };
                let n = overview::chip_counts(plc, c);
                let line =
                    if line.is_empty() { tr!("plc.list.used_of_channels", used = n.used.to_string(), n = n.total().to_string()) } else { line };
                strip::Pick { name: format!("ecad.plc.node.{title}"), title, kind, line }
            })
            .collect();
        // The Network view's rows: every node with its place, its network and its address there.
        let nodes: Vec<NodeRow> = self
            .chips
            .iter()
            .zip(&self.picks)
            .filter_map(|(c, pick)| match c {
                Chip::Rack(r, _) => {
                    let st = ecad_electrical::plc::edit::station_of(doc, *r);
                    let text = |v: Option<String>| v.unwrap_or_default();
                    let place = [ecad_electrical::locations::resolve(doc, *r).value, ecad_electrical::locations::resolve_function(doc, *r).value]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>()
                        .join(" \u{b7} ");
                    Some(NodeRow {
                        tag: pick.title.clone(),
                        kind: pick.kind.clone(),
                        place,
                        network: text(st.and_then(|s| s.network.as_ref().map(ToString::to_string))),
                        address: text(st.and_then(|s| s.address.as_ref().map(ToString::to_string))),
                        slots: plc.racks.get(r).map(|x| plc.slot_count(x)).map_or_else(String::new, |n| format!("{:02} / {}", n.used, n.of)),
                    })
                }
                Chip::NoRack(_) => None,
            })
            .collect();
        if self.net.set(nodes) {
            self.net_table.update(&self.net, Changed::All);
        }
        let chip = self.chips.get(self.chip).cloned();
        self.node_net = self
            .node()
            .and_then(|r| ecad_electrical::plc::edit::station_of(doc, r))
            .map(|s| {
                (s.network.as_ref().map(ToString::to_string).unwrap_or_default(), s.address.as_ref().map(ToString::to_string).unwrap_or_default())
            })
            .unwrap_or_default();
        self.slots_line.clear();
        self.backplane_line.clear();
        self.limits = Limits::default();
        if let Some(Chip::Rack(r, _)) = &chip {
            let n = plc.racks.get(r).map(|x| plc.slot_count(x)).unwrap_or_default();
            self.slots_line = tr!("plc.list.slots_used_of", used = format!("{:02}", n.used), of = n.of.to_string());
            let b = overview::Backplane::of(doc, plc, *r);
            self.backplane_line = b.said().map(|s| crate::text::said(&s)).unwrap_or_default();
            self.limits = Limits { slots: n.of.to_string(), backplane: milliamps(b.supplied) };
        }
        // The card header.
        self.head = if self.all_cards {
            Some(CardHead { card: None, rack: None, title: tr!("plc.list.all_cards").into(), page: None })
        } else {
            self.selected_card().and_then(|c| plc.cards.get(&c)).map(|card| {
                let t = self.selected.and_then(|i| self.tiles.get(i));
                let numbers: Vec<String> = t.map(|t| Self::numbers_of(doc, t)).unwrap_or_default();
                let rack = match card.rack {
                    ecad_electrical::plc::rack::RackRef::Rack(r) => Some(r),
                    _ => None,
                };
                CardHead {
                    card: Some(card.id),
                    rack,
                    title: tr!(
                        "plc.list.slot_tag_desc",
                        slot = card.slot.map(|s| s.to_string()).unwrap_or_else(|| "\u{2014}".into()),
                        tag = card.tag.to_string(),
                        desc = t.map(|t| t.title.clone()).unwrap_or_default()
                    ),
                    page: t.and_then(|t| t.pages.first().copied()).zip(numbers.first().cloned()),
                }
            })
        };
        // The book's overview page.
        self.book_page = doc
            .page_order()
            .iter()
            .find(|p| ecad_electrical::pages::generated::kind_of(doc, **p) == Some(ecad_model::GenKind::PlcRack))
            .map(|p| (*p, ecad_electrical::references::cables::page_number(doc, *p)));
    }

    /// The file name offered for a tag table: `<project> PLC tags.csv` in the
    /// folder last used.
    fn offered_path(&self) -> String {
        let name = tr!("plc.list.project_name_plc_tags_csv", project_name = self.project_name.to_string());
        if self.folder.is_empty() { name } else { std::path::Path::new(&self.folder).join(name).to_string_lossy().into_owned() }
    }

    /// Remember the folder of `path`.
    fn remember(&mut self, path: &str) {
        if let Some(d) = std::path::Path::new(path).parent().filter(|d| !d.as_os_str().is_empty()) {
            self.folder = d.to_string_lossy().into_owned();
        }
    }

    /// A page renumbered: the link words of the tiles whose numbers moved.
    fn renumbered(&mut self, doc: &Document) {
        for i in 0..self.tiles.len() {
            let Some(t) = self.tiles.get(i) else { continue };
            let now = Self::numbers_of(doc, t);
            if self.numbers.get(i) != Some(&now) {
                let (st, links) = strip_tile(t, &now, self.source.writable, doc, &self.source.colours);
                if let (Some(b), Some(c), Some(d)) = (self.strip.get_mut(i), self.links.get_mut(i), self.numbers.get_mut(i)) {
                    *b = st;
                    *c = links;
                    *d = now;
                }
                self.tiles_patched += 1;
            }
        }
    }

    /// Show rack chip `i`.
    pub(crate) fn choose_chip(&mut self, i: usize) {
        if i != self.chip && i < self.chips.len() {
            self.chip = i;
            self.selected = None;
            self.built = None;
        }
    }

    /// Select tile `i` (filters the table to its card).
    pub fn select(&mut self, i: usize) {
        if i < self.tiles.len() {
            self.selected = Some(i);
        }
    }

    /// The result of the last edit's command: a refusal shows under its cell.
    pub fn ran(&mut self, refusal: Option<String>) {
        // An import's refusal stays in its path row; done, the row closes.
        if std::mem::take(&mut self.importing) {
            match refusal {
                Some(m) => {
                    if let Some(r) = self.path_row.as_mut() {
                        r.error = Some(m);
                    }
                }
                None => self.path_row = None,
            }
            return;
        }
        if refusal.is_some() {
            self.added = false;
        }
        if let (Some((k, col)), Some(msg)) = (self.pending.take(), refusal) {
            self.table.refuse(k, col, msg);
        }
    }

    /// Draw the three panels (node, slots, channels) in the person's order. Returns what they ask for.
    pub fn show(&mut self, ui: &mut eframe::egui::Ui) -> Vec<ListAction> {
        use eframe::egui;
        let mut out = Vec::new();
        let s = ecad_widgets::SHELL;
        let gap = ecad_widgets::tokens::space::M;
        let order = self.order;
        // A panel's inside width: the room less its margins and its edge.
        let inside = (ui.available_width() - 2.0 * (ecad_widgets::tokens::space::M + ecad_widgets::tokens::line::HAIRLINE_PX)).max(0.0);
        for (at, panel) in order.into_iter().enumerate() {
            // The panels under this one keep their height: the channel table takes what is left.
            let below: f32 = order.iter().skip(at + 1).map(|p| self.heights[*p] + gap).sum();
            let frame = egui::Frame::new()
                .fill(ecad_widgets::color(s.panel))
                .stroke(egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line_strong)))
                .corner_radius(ecad_widgets::style::corner(ecad_widgets::tokens::radius::TILE))
                .inner_margin(ecad_widgets::tokens::space::M);
            let r = frame.show(ui, |ui| {
                ui.set_width(inside);
                match panel {
                    NODE => self.node_panel(ui, &mut out),
                    SLOTS => self.slots_panel(ui, &mut out),
                    _ => self.channels_panel(ui, &mut out, below),
                }
            });
            self.rects[panel] = r.response.rect;
            self.heights[panel] = r.response.rect.height();
            if at + 1 < order.len() {
                ui.add_space(gap);
            }
        }
        self.drag_line(ui, gap);
        out
    }

    /// The Network view: the nodes drawn by the network each is on, over the table of them. One connection
    /// per node is stored, so the drawing is marked work in progress.
    pub fn show_network(&mut self, ui: &mut eframe::egui::Ui) -> Vec<ListAction> {
        use eframe::egui;
        let mut out = Vec::new();
        let s = ecad_widgets::SHELL;
        let gap = ecad_widgets::tokens::space::M;
        let inside = (ui.available_width() - 2.0 * (gap + ecad_widgets::tokens::line::HAIRLINE_PX)).max(0.0);
        let frame = || {
            egui::Frame::new()
                .fill(ecad_widgets::color(s.panel))
                .stroke(egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ecad_widgets::color(s.line_strong)))
                .corner_radius(ecad_widgets::style::corner(ecad_widgets::tokens::radius::TILE))
                .inner_margin(gap)
        };
        // The networks, each a line with its nodes hanging from it; nodes on no network come last.
        let mut networks: Vec<String> = Vec::new();
        for r in &self.net.rows {
            if !networks.contains(&r.network) {
                networks.push(r.network.clone());
            }
        }
        networks.sort_by_key(|n| n.is_empty());
        let order = self.net_order;
        for (at, panel) in order.into_iter().enumerate() {
            let below: f32 = order.iter().skip(at + 1).map(|p| self.heights[*p] + gap).sum();
            let r = frame().show(ui, |ui| {
                ui.set_width(inside);
                if panel == TOPOLOGY {
                    self.topology_panel(ui, &networks, &mut out);
                } else {
                    self.nodes_panel(ui, &mut out, below);
                }
            });
            self.rects[panel] = r.response.rect;
            self.heights[panel] = r.response.rect.height();
            if panel == TOPOLOGY && !self.folded[TOPOLOGY] {
                ecad_widgets::panel::wip_watermark(ui, r.response.rect, tr!("plc.list.wip"), tr!("plc.list.wip_network"));
            }
            if at + 1 < order.len() {
                ui.add_space(gap);
            }
        }
        self.drag_line(ui, gap);
        out
    }

    /// Topology: each network a line with its nodes hanging from it.
    fn topology_panel(&mut self, ui: &mut eframe::egui::Ui, networks: &[String], out: &mut Vec<ListAction>) {
        use eframe::egui;
        let s = ecad_widgets::SHELL;
        let gap = ecad_widgets::tokens::space::M;
        let n = tr!("plc.list.n_node", n = self.net.rows.len() as u64);
        if !self.panel_head(ui, TOPOLOGY, tr!("plc.list.topology"), "", &n) {
            return;
        }
        self.add_row(ui, Adding::Node, out);
        if self.net.rows.is_empty() {
            Self::say(ui, tr!("plc.list.add_a_node_to_see_its_slots"), strip::TILE_MIN_HEIGHT);
        }
        for name in networks {
            let label = if name.is_empty() { tr!("plc.list.no_network").to_string() } else { name.clone() };
            ui.add_space(ecad_widgets::tokens::space::S);
            ui.label(
                egui::RichText::new(label)
                    .font(ecad_widgets::fonts::font(ui.ctx(), ecad_widgets::tokens::ui_type::BODY_EMPHASIS))
                    .color(ecad_widgets::color(s.text)),
            );
            // The network's line, with a drop to each node.
            let (bus, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), gap), egui::Sense::hover());
            let ink = egui::Stroke::new(
                ecad_widgets::tokens::line::EMPHASIS_PX,
                ecad_widgets::color(if name.is_empty() { s.line_strong } else { s.accent }),
            );
            ui.painter().hline(bus.x_range(), bus.top(), ink);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (i, r) in self.net.rows.iter().enumerate().filter(|(_, r)| &r.network == name) {
                    let pick = strip::Pick {
                        name: format!("ecad.plc.network.node.{}", r.tag),
                        title: r.tag.clone(),
                        kind: r.kind.clone(),
                        line: if r.address.is_empty() { r.place.clone() } else { r.address.clone() },
                    };
                    let at = ui.cursor().left() + strip::PICK_WIDTH / 2.0;
                    ui.painter().vline(at, bus.top()..=bus.bottom(), ink);
                    if strip::pick_tile(ui, &pick, self.chip == i).clicked() {
                        out.push(ListAction::Chip(i));
                    }
                }
            });
        }
        ui.add_space(gap);
    }

    /// Nodes: the table of them, as high as the room left over `below`.
    fn nodes_panel(&mut self, ui: &mut eframe::egui::Ui, out: &mut Vec<ListAction>, below: f32) {
        use eframe::egui;
        if !self.panel_head(ui, NODES_TABLE, tr!("plc.list.nodes"), "", "") {
            return;
        }
        self.net_table.toolbar = false;
        let h = (ui.available_height() - below).max(4.0 * TABLE_ROW_PX);
        let events = ui
            .allocate_ui(egui::vec2(ui.available_width(), h), |ui| {
                ui.set_max_height(h);
                self.net_table.show(ui, &self.net)
            })
            .inner;
        for e in events {
            if let TableEvent::Selected(keys) = e
                && let Some(i) = keys.first()
            {
                out.push(ListAction::Chip(*i));
            }
        }
    }

    /// How the panels are arranged now.
    pub(crate) fn panels(&self) -> crate::shell::state::PlcPanels {
        crate::shell::state::PlcPanels { order: self.order, net_order: self.net_order, folded: self.folded, two_rows: self.two_rows }
    }

    /// Arrange the panels as remembered, once: after that the view's own arrangement is what is kept.
    pub(crate) fn arrange(&mut self, p: crate::shell::state::PlcPanels) {
        if !std::mem::replace(&mut self.remembered, true) {
            let p = p.checked();
            (self.order, self.net_order, self.folded, self.two_rows) = (p.order, p.net_order, p.folded, p.two_rows);
        }
    }

    /// The panels that move among themselves with `panel`, from the top down.
    fn group(&self, panel: usize) -> Vec<usize> {
        if panel < TOPOLOGY { self.order.to_vec() } else { self.net_order.to_vec() }
    }

    /// Put `panel`'s group in the order `to`.
    fn set_group(&mut self, panel: usize, to: &[usize]) {
        if panel < TOPOLOGY {
            if let Ok(o) = <[usize; 3]>::try_from(to) {
                self.order = o;
            }
        } else if let Ok(o) = <[usize; 2]>::try_from(to) {
            self.net_order = o;
        }
    }

    /// A panel held by its grip: a line where it would land; Esc lets go of it.
    fn drag_line(&mut self, ui: &eframe::egui::Ui, gap: f32) {
        use eframe::egui;
        let Some((panel, y)) = self.panel_drag else { return };
        if crate::shell::keys::escape_pressed(ui.ctx()) {
            self.panel_drag = None;
            return;
        }
        let others: Vec<usize> = self.group(panel).into_iter().filter(|p| *p != panel).collect();
        let to = others.iter().filter(|p| self.rects[**p].center().y < y).count();
        let line_y = match others.get(to) {
            Some(p) => self.rects[*p].top() - gap / 2.0,
            None => others.last().map_or(y, |p| self.rects[*p].bottom() + gap / 2.0),
        };
        ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("ecad.plc.panel.to"))).hline(
            self.rects[panel].x_range(),
            line_y,
            egui::Stroke::new(ecad_widgets::tokens::line::EMPHASIS_PX, ecad_widgets::color(ecad_widgets::SHELL.accent)),
        );
    }

    /// A panel's grip at its head's left: drag it up or down to put the panel above or below another.
    fn grip(&mut self, ui: &mut eframe::egui::Ui, panel: usize) {
        use eframe::egui;
        let s = ecad_widgets::SHELL;
        let (rect, r) = ui.allocate_exact_size(egui::vec2(GRIP_W, ecad_widgets::tokens::size::CONTROL), egui::Sense::click_and_drag());
        let label = tr!("plc.list.move_panel");
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
        let r = r.on_hover_text(tr!("plc.list.move_panel_how"));
        let held = r.hovered() || r.dragged();
        let c = rect.center();
        for (dx, dy) in [(-1.75, -3.5), (-1.75, 0.0), (-1.75, 3.5), (1.75, -3.5), (1.75, 0.0), (1.75, 3.5)] {
            ui.painter().circle_filled(egui::pos2(c.x + dx, c.y + dy), 0.8, ecad_widgets::color(if held { s.text } else { s.line_strong }));
        }
        if held {
            ui.ctx().set_cursor_icon(if r.dragged() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
        }
        if r.dragged()
            && let Some(p) = r.interact_pointer_pos()
        {
            self.panel_drag = Some((panel, p.y));
            ui.ctx().request_repaint();
        }
        if r.drag_stopped()
            && let Some((panel, y)) = self.panel_drag.take()
        {
            let mut others: Vec<usize> = self.group(panel).into_iter().filter(|p| *p != panel).collect();
            let to = others.iter().filter(|p| self.rects[**p].center().y < y).count();
            others.insert(to, panel);
            self.set_group(panel, &others);
        }
    }

    /// A panel's head, the same on all three: its grip, its name (a click folds it), `centre` in the
    /// middle, `summary` at the right, and last its options menu. Returns whether the panel is open.
    fn panel_head(&mut self, ui: &mut eframe::egui::Ui, panel: usize, title: &str, centre: &str, summary: &str) -> bool {
        use eframe::egui;
        let s = ecad_widgets::SHELL;
        ui.horizontal(|ui| {
            self.grip(ui, panel);
            let open = !self.folded[panel];
            let side = ecad_widgets::tokens::size::ICON_BUTTON;
            let w = (ui.available_width() - side - ecad_widgets::tokens::space::M).max(0.0);
            let head = ui
                .allocate_ui(egui::vec2(w, ecad_widgets::tokens::size::CONTROL), |ui| ecad_widgets::panel::section_header(ui, open, title, summary))
                .inner;
            head.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, open, title));
            if !centre.is_empty() {
                let font = ecad_widgets::fonts::font(ui.ctx(), ecad_widgets::tokens::ui_type::BODY_EMPHASIS);
                let g = ui.painter().layout_no_wrap(centre.to_string(), font, ecad_widgets::color(s.text));
                ui.painter().galley(head.rect.center() - g.size() / 2.0, g, ecad_widgets::color(s.text));
            }
            if head.clicked() {
                self.folded[panel] = open;
            }
            let mut group = self.group(panel);
            let at = group.iter().position(|p| *p == panel).unwrap_or(0);
            ui.push_id(("ecad.plc.panel.menu", panel), |ui| {
                let menu = ui.menu_button("\u{2026}", |ui| {
                    if panel == SLOTS {
                        for (two, words) in [(false, tr!("plc.list.one_row")), (true, tr!("plc.list.two_rows"))] {
                            if ui.selectable_label(self.two_rows == two, words).clicked() {
                                self.two_rows = two;
                                ui.close();
                            }
                        }
                        ui.separator();
                    }
                    if ui.add_enabled(at > 0, egui::Button::new(tr!("shell.ribbon.move_up"))).clicked() {
                        group.swap(at, at - 1);
                        self.set_group(panel, &group);
                        ui.close();
                    }
                    if ui.add_enabled(at + 1 < group.len(), egui::Button::new(tr!("shell.ribbon.move_down"))).clicked() {
                        group.swap(at, at + 1);
                        self.set_group(panel, &group);
                        ui.close();
                    }
                    let fold = if open { tr!("plc.list.fold") } else { tr!("plc.list.unfold") };
                    if ui.button(fold).clicked() {
                        self.folded[panel] = open;
                        ui.close();
                    }
                });
                menu.response
                    .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tr!("plc.list.panel_options", panel = title.to_string())));
            });
            open
        })
        .inner
    }

    /// A panel's one line when there is nothing to show in it yet, in its middle.
    fn say(ui: &mut eframe::egui::Ui, words: &str, height: f32) {
        use eframe::egui;
        let s = ecad_widgets::SHELL;
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), height),
            egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
            |ui| {
                ui.label(egui::RichText::new(words).color(ecad_widgets::color(s.text_3)));
            },
        );
    }

    /// The row that asks what to add, while it is open for `what`'s panel: the list of PLC types, open, for a slot; CPU
    /// and bus coupler for a node. Esc or Cancel closes it.
    fn add_row(&mut self, ui: &mut eframe::egui::Ui, what: Adding, out: &mut Vec<ListAction>) {
        use eframe::egui;
        let words = match (self.adding, what) {
            (Some(Adding::Node), Adding::Node) => tr!("plc.list.add_a_node_headed_by").to_string(),
            (Some(Adding::Slot(n)), Adding::Slot(_)) => tr!("plc.list.add_slot_n_as", n = n.to_string()),
            _ => return,
        };
        let s = ecad_widgets::SHELL;
        let body = ecad_widgets::tokens::ui_type::BODY;
        ui.add_space(ecad_widgets::tokens::space::S);
        ui.horizontal_wrapped(|ui| {
            ui.add_space(GRIP_W);
            ui.label(egui::RichText::new(&words).size(body.size).color(ecad_widgets::color(s.text_2)));
            let opened = std::mem::take(&mut self.add_focus);
            if what == Adding::Node {
                for (i, t) in HEAD_TYPES.iter().enumerate() {
                    let r = ecad_widgets::prim::button(ui, &plc_type_words(*t), ecad_widgets::prim::Kind::Secondary);
                    ecad_widgets::prim::author_id(&r, &format!("{ADD_ROW}.{}", t.code()));
                    if let Some(h) = self.source.colours.hue(*t) {
                        strip::edge(ui, r.rect, h);
                    }
                    if opened && i == 0 {
                        r.request_focus();
                    }
                    if r.clicked() {
                        out.push(ListAction::AddType(t.code().to_string()));
                    }
                }
            } else {
                let list = offers::types(&self.source.colours, false);
                let shown = ecad_widgets::pick::PickSelect::new(&list, "", tr!("plc.offers.pick_a_type"), &words)
                    .author_id(ADD_ROW)
                    .width(2.0 * ecad_widgets::tokens::size::LABEL_COLUMN)
                    .open(opened)
                    .show(ui);
                if let Some(picked) = shown.picked {
                    out.push(ListAction::AddType(offers::picked_type(picked)));
                }
            }
            if ecad_widgets::prim::button(ui, tr!("agent.undo_session.cancel"), ecad_widgets::prim::Kind::Quiet).clicked()
                || crate::shell::keys::escape_pressed(ui.ctx())
            {
                self.adding = None;
            }
        });
        ui.add_space(ecad_widgets::tokens::space::S);
    }

    /// Node: the nodes to choose from, and one more to add.
    fn node_panel(&mut self, ui: &mut eframe::egui::Ui, out: &mut Vec<ListAction>) {
        if !self.panel_head(ui, NODE, tr!("shell.ribbon.node"), "", "") {
            return;
        }
        let add = strip::Pick { name: ADD_NODE.into(), title: tr!("plc.list.add_a_node").into(), ..strip::Pick::default() };
        let arrows = strip::Arrows { earlier: tr!("plc.list.earlier_nodes"), later: tr!("plc.list.later_nodes") };
        match strip::picker(ui, eframe::egui::Id::unique(NODES), &self.picks, Some(self.chip), &add, self.source.writable, arrows) {
            Some(strip::PickEvent::Select(i)) => out.push(ListAction::Chip(i)),
            Some(strip::PickEvent::Add) => out.push(ListAction::AddRack),
            None => {}
        }
        self.add_row(ui, Adding::Node, out);
        ui.add_space(ecad_widgets::tokens::space::M);
    }

    /// Slots: the picked node's slots, paged along; one row or two from the options.
    fn slots_panel(&mut self, ui: &mut eframe::egui::Ui, out: &mut Vec<ListAction>) {
        use eframe::egui;
        let s = ecad_widgets::SHELL;
        let small = ecad_widgets::tokens::ui_type::SMALL;
        let line =
            [self.slots_line.as_str(), self.backplane_line.as_str()].into_iter().filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" \u{b7} ");
        if !self.panel_head(ui, SLOTS, tr!("plc.list.slots"), "", &line) {
            return;
        }
        if self.tiles.is_empty() {
            Self::say(ui, tr!("plc.list.add_a_node_to_see_its_slots"), strip::TILE_MIN_HEIGHT);
            return;
        }
        let arrows = strip::Arrows { earlier: tr!("plc.list.earlier_slots"), later: tr!("plc.list.later_slots") };
        let shown = strip::show(ui, egui::Id::unique(STRIP), &self.strip, self.selected, if self.two_rows { 2 } else { 1 }, arrows);
        self.add_row(ui, Adding::Slot(0), out);
        // `Slots 1 to 9 of 64`, when some are out of view.
        if let Some((a, b)) = shown.in_view.filter(|(a, b)| b - a + 1 < self.strip.len()) {
            let words = tr!("plc.list.slots_a_to_b_of_n", a = (a + 1).to_string(), b = (b + 1).to_string(), n = self.strip.len().to_string());
            ui.vertical_centered(|ui| ui.label(egui::RichText::new(words).size(small.size).color(ecad_widgets::color(s.text_3))));
        }
        for e in shown.events {
            match e {
                StripEvent::Select(i) => out.push(ListAction::Tile(i)),
                // The mark beside the tag: to its page, or make the page of a slot not drawn yet.
                StripEvent::Go(i) => {
                    let Some(t) = self.tiles.get(i) else { continue };
                    match (t.kind, t.pages.first()) {
                        (TileKind::Card(c) | TileKind::Rack(c), _) if !t.drawn => {
                            out.extend(run(command_line::<Plcpage>(&PlcpageParams { card: c.hex(), after: None })))
                        }
                        (_, Some(p)) => out.push(ListAction::GoToCard(*p, t.card())),
                        (_, None) => {}
                    }
                }
                StripEvent::Mark { tile, mark, double } => {
                    out.push(ListAction::Tile(tile));
                    let Some(c) = self.tiles.get(tile).and_then(Tile::card) else { continue };
                    let key = (c, u32::try_from(mark).unwrap_or(0));
                    if double {
                        match self.source.row(key).and_then(|r| r.page.zip(r.at)) {
                            Some((pg, at)) => out.push(ListAction::GoTo(pg, at)),
                            None => {
                                let n = self.source.row(key).map_or(mark as u32, |r| r.channel);
                                out.push(ListAction::Say(tr!("plc.list.channel_n_is_not_drawn_yet", n = n.to_string())));
                            }
                        }
                    } else {
                        out.push(ListAction::Reveal(key));
                    }
                }
                StripEvent::Link { tile, line, part } => match self.links.get(tile).and_then(|l| l.get(line)).and_then(|l| l.get(part)) {
                    Some(TileLink::Checks(c)) => out.push(ListAction::ChecksOf(*c)),
                    Some(TileLink::Place { slot }) => out.push(ListAction::PlaceCard(*slot)),
                    None => {}
                },
            }
        }
    }

    /// Channels: the picked slot's header with the filter and the scope, then its table, as high as the
    /// room left over `below`.
    fn channels_panel(&mut self, ui: &mut eframe::egui::Ui, out: &mut Vec<ListAction>, below: f32) {
        use eframe::egui;
        let s = ecad_widgets::SHELL;
        let ty = ecad_widgets::tokens::ui_type::BODY;
        let small = ecad_widgets::tokens::ui_type::SMALL;
        // The picked slot named in the middle of the head.
        let centre = self.head.as_ref().filter(|h| h.card.is_some()).map(|h| h.title.clone()).unwrap_or_default();
        if !ui.push_id(CARD_HEAD, |ui| self.panel_head(ui, CHANNELS, tr!("plc.list.channels"), &centre, "")).inner {
            return;
        }
        // No slot picked above, or one with no channels: say so in the panel's middle.
        let none = match self.source.only() {
            None => Some(tr!("plc.list.select_a_slot_to_see_its_channels")),
            Some(_) if self.source.keys().is_empty() => Some(tr!("plc.list.this_slot_has_no_channels")),
            Some(_) => None,
        };
        if let Some(words) = none {
            Self::say(ui, words, (ui.available_height() - below).max(3.0 * TABLE_ROW_PX));
            return;
        }
        // The path row of Import or Export PLC variables.
        if let Some(row) = self.path_row.as_mut() {
            let mut close = false;
            ui.horizontal(|ui| {
                let label = match row.kind {
                    PathKind::Import => tr!("plc.list.fill_tags_and_descriptions_from"),
                    PathKind::Export { .. } => tr!("plc.list.save_the_tag_table_as"),
                };
                ui.label(egui::RichText::new(label).size(ty.size).color(ecad_widgets::color(s.text_2)));
                // Three label columns wide: room for a path, in the components' sizes.
                let spec = match row.kind {
                    PathKind::Import => crate::shell::pick::PathSpec::open(crate::shell::pick::TABLES, None),
                    PathKind::Export { .. } => crate::shell::pick::PathSpec::save(crate::shell::pick::OUTPUTS, None),
                };
                crate::shell::pick::path_field(
                    ui,
                    &mut row.path,
                    tr!("plc.list.tag_table_file"),
                    spec,
                    Some(3.0 * ecad_widgets::tokens::size::LABEL_COLUMN),
                );
                let ok = match &mut row.kind {
                    PathKind::Import => ecad_widgets::prim::button(ui, tr!("plc.list.import"), ecad_widgets::prim::Kind::Primary).clicked(),
                    PathKind::Export { all, .. } => {
                        ecad_widgets::control::Toggle::new(all, tr!("plc.list.all_racks")).show(ui);
                        ui.label(egui::RichText::new(tr!("plc.list.all_racks")).size(ty.size).color(ecad_widgets::color(s.text_2)));
                        ecad_widgets::prim::button(ui, tr!("plc.list.export"), ecad_widgets::prim::Kind::Primary).clicked()
                    }
                };
                if ecad_widgets::prim::button(ui, tr!("agent.undo_session.cancel"), ecad_widgets::prim::Kind::Quiet).clicked()
                    || crate::shell::keys::escape_pressed(ui.ctx())
                {
                    close = true;
                }
                if ok && !row.path.trim().is_empty() {
                    out.push(ListAction::PathOk);
                }
                if let Some(e) = &row.error {
                    ui.label(egui::RichText::new(e).size(small.size).color(ecad_widgets::color(s.error)));
                }
            });
            if close {
                self.path_row = None;
            }
        }
        // The table takes the room left over the panels below. Rows that do not fit it go on further
        // pages, with the pager under the table.
        let room = (ui.available_height() - below).max(4.0 * TABLE_ROW_PX);
        let fit = |h: f32| (((h - ecad_widgets::tokens::space::M) / TABLE_ROW_PX).floor() as usize).saturating_sub(1).max(1);
        let per_page = if self.source.total > fit(room) { fit(room - PAGER_PX) } else { 0 };
        if per_page != self.source.per_page {
            self.source.per_page = per_page;
            self.reorder = true;
            ui.ctx().request_repaint();
        }
        let paged = self.source.per_page > 0 && self.source.total > self.source.per_page;
        let h = if paged { room - PAGER_PX } else { room };
        let table = ui.allocate_ui(egui::vec2(ui.available_width(), h), |ui| {
            ui.set_max_height(h);
            self.table.show(ui, &self.source)
        });
        let events = table.inner;
        if paged {
            let (per, total) = (self.source.per_page, self.source.total);
            let mut page = self.source.page;
            let (a, b) = (page * per + 1, ((page + 1) * per).min(total));
            let range = tr!("plc.list.a_b_of_n", a = a.to_string(), b = b.to_string(), n = total.to_string());
            ui.add_space(ecad_widgets::tokens::space::S);
            if ecad_widgets::panel::pager(ui, &mut page, total.div_ceil(per), tr!("plc.list.prev"), tr!("plc.list.next"), &range) {
                self.source.page = page;
                self.reorder = true;
            }
        }
        for e in events {
            match e {
                TableEvent::Commit { key, col, value } if self.source.writable => {
                    if let Some(line) = self.line_of(key, col, &value) {
                        self.pending = Some((key, col));
                        out.push(ListAction::Run(line));
                    }
                }
                TableEvent::GoTo { key, col } if col == DRIVES => {
                    if let Some((pg, at)) = self.source.row(key).and_then(|r| signals::drives(&r.targets).0.first().and_then(|t| t.page.zip(t.at))) {
                        out.push(ListAction::GoTo(pg, at));
                    }
                }
                TableEvent::GoTo { key, .. } | TableEvent::Open(key) => {
                    if let Some((pg, at)) = self.source.row(key).and_then(|r| r.page.zip(r.at)) {
                        out.push(ListAction::GoTo(pg, at));
                    }
                }
                TableEvent::Selected(keys) if self.all_cards => {
                    if let Some(c) = keys.first().map(|k| k.0)
                        && let Some(i) = self.tiles.iter().position(|t| t.card() == Some(c))
                    {
                        self.selected = Some(i);
                    }
                }
                TableEvent::Export(csv) => crate::workspace::copy_csv(ui, csv),
                TableEvent::Button { key, col: NOT_USED, .. } if self.source.writable => {
                    let line = self.source.row(key).and_then(|r| self.line_of(key, NOT_USED, if r.not_used { "no" } else { "yes" }));
                    if let Some(line) = line {
                        self.pending = Some((key, NOT_USED));
                        out.push(ListAction::Run(line));
                    }
                }
                TableEvent::Button { .. } => {}
                TableEvent::Selected(_) => self.focus = Focus::Channel,
                TableEvent::Commit { .. } => {}
            }
        }
    }

    /// The command an edit of `col` on row `key` writes: for every channel picked, where `key` is one of several.
    fn line_of(&self, key: IoKey, col: ColumnId, value: &str) -> Option<String> {
        let of = self.source.row(key)?;
        let picked: Vec<&Row> = match self.table.selection.contains(key) {
            true => self.table.selection.in_order(&self.table.view.visible_keys()).into_iter().filter_map(|k| self.source.row(k)).collect(),
            false => Vec::new(),
        };
        edit_lines(&picked, of, col, value).or_else(|| edit_line(of, col, value))
    }

    /// Act on what [`IoView::show`] asked that the view itself answers (tile, chip, scope, reveal,
    /// Compare, the path row); the rest goes back to the app.
    pub fn handle(&mut self, a: ListAction) -> Option<ListAction> {
        match a {
            ListAction::Tile(i) => {
                let changed = self.selected != Some(i);
                self.select(i);
                self.focus = Focus::Slot;
                // The card's symbols selected on its first page: the inspector shows the card.
                let reps = self.symbols.get(i).cloned().unwrap_or_default();
                (changed && !reps.is_empty()).then_some(ListAction::Panel(crate::pages::project_panel::Action::GotoSymbols(reps)))
            }
            ListAction::Chip(i) => {
                self.choose_chip(i);
                self.adding = None;
                self.focus = Focus::Node;
                None
            }
            ListAction::Scope(all) => {
                self.all_cards = all;
                None
            }
            ListAction::Reveal(key) => {
                self.pending_reveal = Some(key);
                None
            }
            ListAction::Unfold => {
                self.source.unfold = true;
                self.reorder = true;
                None
            }
            ListAction::MakeTags => {
                let c = self.selected_card()?;
                run(command_line::<Plcmaketags>(&PlcmaketagsParams { card: Some(c.hex()), rack: None }))
            }
            // A node or a slot is added by what it is, asked for in a row under its panel's tiles.
            ListAction::AddRack => {
                self.ask_type(Adding::Node);
                None
            }
            ListAction::NodeAddresses => {
                self.focus = Focus::Node;
                None
            }
            ListAction::AddType(t) => self.add(&t),
            ListAction::AddSlot => {
                let slot = self.tiles.iter().find(|t| t.kind == TileKind::Free).and_then(|t| t.slot)?;
                self.ask_type(Adding::Slot(slot));
                None
            }
            ListAction::PlaceCard(slot) => {
                self.ask_type(Adding::Slot(slot));
                None
            }
            ListAction::GoSlotPage => {
                let c = self.picked()?;
                let t = self.tiles.get(self.tile_of(c)?)?;
                Some(ListAction::GoToCard(*t.pages.first()?, Some(c)))
            }
            ListAction::MakePage => {
                let c = self.picked()?;
                run(command_line::<Plcpage>(&PlcpageParams { card: c.hex(), after: None }))
            }
            ListAction::ImportTags => {
                let path = if self.folder.is_empty() { String::new() } else { format!("{}{}", self.folder, std::path::MAIN_SEPARATOR) };
                self.path_row = Some(PathRow { kind: PathKind::Import, path, error: None });
                None
            }
            ListAction::ExportTags => {
                let rack = self.head.as_ref().and_then(|h| h.rack);
                self.path_row = Some(PathRow { kind: PathKind::Export { rack, all: rack.is_none() }, path: self.offered_path(), error: None });
                None
            }
            ListAction::PathOk => {
                let row = self.path_row.clone()?;
                let path = row.path.trim().to_string();
                self.remember(&path);
                match row.kind {
                    // One way, one transaction; `u` undoes it.
                    PathKind::Import => {
                        self.importing = true;
                        if let Some(r) = self.path_row.as_mut() {
                            r.error = None;
                        }
                        run(command_line::<Plcimport>(&PlcimportParams { path: Some(path), ..PlcimportParams::default() }))
                    }
                    PathKind::Export { rack, all } => {
                        self.path_row = None;
                        let rack = if all { None } else { rack.map(|r| r.hex()) };
                        run(command_line::<Plcexport>(&PlcexportParams { path: Some(path), rack, format: None }))
                    }
                }
            }
            other => Some(other),
        }
    }
}

/// The symbols of a tile's card or rack, by page in book order (at most 256).
fn symbols_of(doc: &Document, t: &Tile) -> Vec<ecad_model::RepresentationId> {
    let c = match t.kind {
        TileKind::Card(c) | TileKind::Rack(c) => c,
        TileKind::Free => return Vec::new(),
    };
    let mut out = Vec::new();
    for page in &t.pages {
        out.extend(doc.representations_of(ecad_model::Subject::Device(c)).filter(|(_, r)| r.page == *page).map(|(id, _)| id));
        if out.len() >= 256 {
            out.truncate(256);
            break;
        }
    }
    out
}

fn same_chip(a: &Chip, b: &Chip) -> bool {
    match (a, b) {
        (Chip::Rack(x, _), Chip::Rack(y, _)) => x == y,
        (Chip::NoRack(_), Chip::NoRack(_)) => true,
        _ => false,
    }
}
