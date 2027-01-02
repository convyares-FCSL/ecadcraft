//! Lists ▸ PLC: node chips, the node's tiles as
//! the table's group strip, and under them the I/O column set
//! (`ecad_electrical::plc::iolist`) filtered to the selected slot (`This slot`) or grouped by slot
//! (`All slots`). Description, Address and Pins are inputs that run `plcchannel`, a channel's type and signal are picked
//! from lists ([`offers`]) for every channel picked; everything else is read.
//!
//! **Update map.** The rows and tiles come from the kept PLC model (`Views::plc`) and the document, read again at each change: the
//! list waits for no other report. Only the slots whose rows differ are patched in the table, so what is selected, edited and scrolled to stays; the
//! shown node's few tiles are made again. A page renumber changes only the link words of the tiles whose pages moved.
//! Full rebuild only on first show, or another node chip.
//!
//! The node heading line, the tiles' kind words, the
//! slot header with the PLC chip, **Compare**, **Export PLC variables** and **→ Page**, the signal columns
//! `Ch, Address, Tag, Description, Type, Safe, Drives, Page, PLC, Test`, free channels folded
//! after the first of a run, and Import tags with its preview. Each row
//! carries its sync state from the kept index (`Plc::sync`).
//!
//! While a PLC is connected ([`crate::plc_link::listed`]) the PLC variable is picked from its names, and one it does not have is marked.

use crate::checks::column::Checked as _;
use ecad_electrical::checks::marks::{self, Marks, RowMarks};
use ecad_electrical::checks::{About, Severity};
use ecad_text_macros::{en, tr};
use std::collections::{BTreeMap, BTreeSet, HashMap};

use ecad_electrical::commands::input::{Said, TextOrNumber};
use ecad_electrical::commands::request::line as command_line;
use ecad_electrical::devices::network;
use ecad_electrical::devices::network_page::Shape;
use ecad_electrical::plc::commands::exchange::{Plcexport, PlcexportParams, Plcimport, PlcimportParams};
use ecad_electrical::plc::commands::nodes::{Plcadd, PlcaddParams};
use ecad_electrical::plc::commands::variables::{Plcmakevariables, PlcmakevariablesParams};

/// The row that asks what to add: the start of its buttons' ids (`ecad.plc.add.DQ`).
const ADD_ROW: &str = "ecad.plc.add";
/// The button that adds another CPU to a node that has one.
const SECOND_CPU: &str = "ecad.plc.add.second_cpu";
use crate::devices::test_pulse::{self, On};
use crate::plc::colours::Colours;
use crate::plc::menu::{self, Offered, PlcDo};
use crate::plc::offers;
use crate::plc_link::listed::Listed;
use crate::plc_link::offers::{ARROW, OneClick, follow_open};
use ecad_electrical::plc::ChannelState;
use ecad_electrical::plc::iolist::{self, Field, Row};
use ecad_electrical::plc::kept::Plc;
use ecad_electrical::plc::node::{SlotKind, SlotType};
use ecad_electrical::plc::overview::{self, Chip, Tile, TileKind};
use ecad_electrical::plc::signals;
use ecad_model::{DeviceId, Document, PageId};
use ecad_widgets::pick::PickList;
use ecad_widgets::prim;
use ecad_widgets::table::strip::{self, Link, Mark, StripEvent, Tone};
use ecad_widgets::table::{Cell, Changed, Column, ColumnId, ColumnKind, Editor, Holds, Table, TableEvent, TableSource, Width};

use crate::pages::project_panel::Action;
use crate::workspace::ListAction;

/// A row: its slot and channel index.
pub(crate) type IoKey = (DeviceId, u32);

pub const SLOT: ColumnId = ColumnId(0);
pub(crate) const NODE: ColumnId = ColumnId(1);
pub(crate) const SLOT_NUMBER: ColumnId = ColumnId(2);
pub(crate) const TYPE: ColumnId = ColumnId(3);
/// The PLC type column: its colour and its code.
const TYPE_W: f32 = 60.0;
/// The channel type column: its colour and the longest of its words (`Measurement`).
const KIND_W: f32 = 104.0;
/// The signal column: `4..20 mA`.
const SIGNAL_W: f32 = 152.0;
/// The test pulse column: `expects T1 of -K12`.
const PULSE_W: f32 = 170.0;
pub const CHANNEL: ColumnId = ColumnId(4);
pub const ADDRESS: ColumnId = ColumnId(5);
pub const PINS: ColumnId = ColumnId(6);
pub const TEXT: ColumnId = ColumnId(7);
pub const STATE: ColumnId = ColumnId(8);
pub(crate) const TARGETS: ColumnId = ColumnId(9);
pub const WIRE: ColumnId = ColumnId(10);
pub const PLACE: ColumnId = ColumnId(11);
/// The signal's tag.
pub const PLC_VARIABLE: ColumnId = ColumnId(12);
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
/// The test pulse the channel gives or expects.
pub const TEST_PULSE: ColumnId = ColumnId(25);
/// The arrow that opens the list of the names of the PLC, beside the variable. It is there while a PLC is connected.
const LIST: ColumnId = ColumnId(26);
const LIST_W: f32 = 42.0;
/// The slot's terminals that serve the channel, as the I/O list prints them.
pub const TERMINALS: ColumnId = ColumnId(24);
/// Whether the channel is stated not to be used: ticked here.
pub(crate) const NOT_USED: ColumnId = ColumnId(18);

/// Stable ids (egui ids and author ids).
pub(crate) const SLOT_HEAD: &str = "ecad.plc.slothead";
pub(crate) const ADD_NODE: &str = "ecad.plc.addnode";
pub(crate) const NODES: &str = "ecad.plc.nodes";
/// One network connection as the Network view lists it, or a node with none.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct NetRow {
    /// Whose it is: a slot, a drive, a valve block; the node itself when it has no connection.
    pub tag: String,
    /// What it is: a node's CPU or bus coupler (`CPU`), a device's description.
    pub kind: String,
    /// Where it is and what it is for (`+CAB1 · =CTRL`).
    pub place: String,
    pub network: String,
    pub address: String,
    pub ports: String,
    pub connected_by: Option<ecad_model::objects::network::ConnectedBy>,
    /// The cables at its ports.
    pub cables: String,
    /// The number of the page it is drawn on, or a slot not drawn its node.
    pub page: String,
    /// `06 / 32`, of a node.
    pub slots: String,
    pub at: NetAt,
    /// It is a connection, not a node with none.
    pub connection: bool,
    /// The device or slot whose connection it is, and which of its connections (from 0). A node with none has its CPU or bus
    /// coupler here, which a connection is added to.
    pub on: Option<(DeviceId, Option<usize>)>,
}

/// Where a go-to in the PLC list lands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Wanted {
    slot: DeviceId,
    /// The channel, by its index; `None` for the slot itself.
    index: Option<u32>,
    /// Its PLC variable cell opens for typing.
    edit: bool,
}

impl Wanted {
    fn channel(self) -> Option<IoKey> {
        self.index.map(|i| (self.slot, i))
    }
}

/// What a pick in the Network view goes to.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum NetAt {
    /// A node, by its place in the picker.
    Chip(usize),
    /// A device's symbols.
    Symbols(Vec<ecad_model::RepresentationId>),
    /// It is not drawn.
    #[default]
    Nowhere,
}

impl NetAt {
    fn action(&self) -> Option<ListAction> {
        match self {
            NetAt::Chip(i) => Some(ListAction::Chip(*i)),
            NetAt::Symbols(reps) => Some(ListAction::Panel(crate::pages::project_panel::Action::GotoSymbols(reps.clone()))),
            NetAt::Nowhere => None,
        }
    }
}

const NET_NODE: ColumnId = ColumnId(0);
const NET_KIND: ColumnId = ColumnId(1);
const NET_PLACE: ColumnId = ColumnId(2);
const NET_NETWORK: ColumnId = ColumnId(3);
const NET_ADDRESS: ColumnId = ColumnId(4);
const NET_SLOTS: ColumnId = ColumnId(5);
const NET_PORT: ColumnId = ColumnId(7);
const NET_CABLE: ColumnId = ColumnId(8);
const NET_PAGE: ColumnId = ColumnId(9);
const NET_CONNECTED_BY: ColumnId = ColumnId(10);

/// The network connections as a table source, one row each.
#[derive(Debug, Default)]
pub struct NetSource {
    cols: Vec<Column>,
    keys: Vec<usize>,
    pub rows: Vec<NetRow>,
    checks: crate::checks::column::RowChecks,
}

impl crate::checks::column::Checked for NetSource {
    crate::checks::column::kept!();
    fn about(&self, key: usize) -> Vec<About> {
        self.rows.get(key).and_then(|r| r.on.as_ref()).map(|(d, _)| About::Device(*d)).into_iter().collect()
    }
}

impl NetSource {
    fn set(&mut self, rows: Vec<NetRow>) -> bool {
        if self.cols.is_empty() {
            self.cols = vec![
                Column::read(NET_NODE.0, en!("commands.actions.device"), Width::Initial(96.0)).holds(Holds::Item),
                Column::read(NET_KIND.0, en!("cables.editor.type"), Width::Initial(96.0)),
                Column::read(NET_PLACE.0, en!("cables.editor.location"), Width::Initial(160.0)).holds(Holds::Location),
                Column::read(NET_NETWORK.0, en!("page_types.network"), Width::Initial(160.0)),
                Column::read(NET_ADDRESS.0, en!("plc.detail.address"), Width::Initial(140.0)),
                Column::read(NET_PORT.0, en!("devices.network.ports"), Width::Initial(120.0)),
                Column::read(NET_CONNECTED_BY.0, en!("devices.network.connected_by"), Width::Initial(104.0)),
                Column::read(NET_CABLE.0, en!("cables.list.cable"), Width::Initial(80.0)),
                crate::checks::column::column(),
                Column::read(NET_PAGE.0, en!("cables.detail.page"), Width::Initial(72.0)).holds(Holds::Page),
                Column::read(NET_SLOTS.0, en!("plc.list.slots"), Width::Remainder),
            ];
        }
        let changed = rows != self.rows;
        self.checks.copied();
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
            crate::checks::column::CHECKS => self.checks_cell(key),
            NET_KIND => Cell::read(r.kind.clone()),
            NET_PLACE => Cell::read(dash(&r.place)),
            NET_NETWORK => Cell::read(dash(&r.network)),
            NET_ADDRESS => Cell::read(dash(&r.address)),
            NET_PORT => Cell::read(dash(&r.ports)),
            NET_CONNECTED_BY => Cell::read(r.connected_by.map_or("\u{2014}", crate::devices::network::way)),
            NET_SLOTS => Cell::read(dash(&r.slots)),
            NET_CABLE => Cell::read(dash(&r.cables)),
            NET_PAGE => Cell::read(dash(&r.page)),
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
const NODE_PANEL: usize = 0;
const SLOTS: usize = 1;
const CHANNELS: usize = 2;
/// The Network view's two panels: the drawing and the table of connections.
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
/// The strip's line when the project has no PLC slots.
pub const NO_SLOTS: &str = "No PLC slots yet. Add a node, then its slots.";
/// The tooltip of a greyed write link.
pub const WRITES_OFF: &str = "Writes are off.";
/// The columns (without the PLC column):
/// one slot's signal columns `Ch, Address, Tag, Description, Type, Safe, Drives, Page, Test`;
/// every slot (`all`) keeps the same columns plus Tag and Safe. Address, Tag, Description, Safe and
/// Pins are set here. The test pulse is hidden until it is ticked, but for a slot with a safety channel
/// ([`IoSource::set_scope`]).
/// The slot's user fields that have a name in `names` stand among every slot's channels, ticked where they are wanted.
pub fn columns(all: bool, names: &crate::reports::report::Names) -> Vec<Column> {
    if all {
        let mut cols = vec![
            Column::read(SLOT.0, en!("plc.list.slot"), Width::Initial(56.0)).stays().groupable().holds(Holds::Item),
            Column::read(NODE.0, en!("shell.ribbon.node"), Width::Initial(56.0)).stays().groupable().holds(Holds::Item),
            Column::read(SLOT_NUMBER.0, en!("plc.slot"), Width::Initial(40.0)).stays().holds(Holds::Item),
            Column::read(TYPE.0, en!("checks.which.field_plc_type"), Width::Initial(TYPE_W)).groupable(),
            Column::read(CHANNEL.0, en!("plc.list.ch"), Width::Initial(32.0)).stays().holds(Holds::Item),
            Column::set(ADDRESS.0, en!("plc.detail.address"), Width::Initial(80.0)).stays().holds(Holds::Item),
            Column::set(PLC_VARIABLE.0, en!("plc.plc_variable"), Width::Initial(140.0)),
            Column::set(TEXT.0, en!("cables.editor.description"), Width::Initial(180.0)).holds(Holds::Description),
            Column::set(PINS.0, en!("commands.run.pins"), Width::Initial(64.0)),
            Column::read(STATE.0, en!("plc.list.state"), Width::Initial(80.0)).groupable(),
            Column::set(SAFE.0, en!("plc.detail.safe"), Width::Initial(84.0)),
            Column::pick(TEST_PULSE.0, en!("settings.potential_wire.test_pulse"), Width::Initial(PULSE_W)).off_until_ticked(),
            Column::read(TARGETS.0, en!("plc.list.wired_to"), Width::Initial(120.0)),
            Column::read(WIRE.0, en!("cables.list.wire"), Width::Initial(64.0)),
            crate::checks::column::column(),
            Column::read(PLACE.0, en!("library.browser.place"), Width::Remainder).holds(Holds::Page),
        ];
        let at = cols.len().saturating_sub(2);
        cols.splice(at..at, crate::reports::report::user_columns(ecad_model::objects::fields::Object::Plc, names, None));
        return crate::reports::report::named_columns(cols, &FIELDS, names);
    }
    let cols = vec![
        Column::read(CHANNEL.0, en!("plc.list.ch"), Width::Initial(32.0)).stays().holds(Holds::Item),
        Column::set(ADDRESS.0, en!("plc.detail.address"), Width::Initial(80.0)).stays().holds(Holds::Item),
        Column::set(PLC_VARIABLE.0, en!("plc.plc_variable"), Width::Initial(140.0)),
        Column::set(TEXT.0, en!("cables.editor.description"), Width::Initial(200.0)).holds(Holds::Description),
        Column::pick(TYPE.0, en!("plc.list.channel_type"), Width::Initial(KIND_W)),
        Column::pick(SIGNAL.0, en!("plc.detail.signal"), Width::Initial(SIGNAL_W)),
        Column::set(SCALE_MIN.0, en!("plc.list.min"), Width::Initial(56.0)),
        Column::set(SCALE_MAX.0, en!("plc.list.max"), Width::Initial(56.0)),
        Column::pick(SCALE_UNIT.0, en!("reports.headers.unit"), Width::Initial(64.0)),
        Column::set(SAFE.0, en!("plc.list.safe_state"), Width::Initial(84.0)),
        Column::pick(SAFETY.0, en!("plc.list.safety"), Width::Initial(80.0)),
        Column::pick(TEST_PULSE.0, en!("settings.potential_wire.test_pulse"), Width::Initial(PULSE_W)).off_until_ticked(),
        Column::read(NOT_USED.0, en!("cables.list.not_used"), Width::Initial(72.0)),
        Column::read(TERMINALS.0, en!("reports.panel.terminals"), Width::Initial(168.0)),
        Column::read(DRIVES.0, en!("plc.detail.drives"), Width::Initial(120.0)),
        crate::checks::column::column(),
        Column::read(PAGE.0, en!("cables.detail.page"), Width::Remainder).holds(Holds::Page),
    ];
    crate::reports::report::named_columns(cols, &FIELDS, names)
}

/// The channel columns that show a field, for its display name (Settings ▸ Checks).
const FIELDS: [(ColumnId, ecad_model::objects::fields::FieldId); 4] = {
    use ecad_model::objects::fields::FieldId as F;
    [(ADDRESS, F::ChannelAddress), (PLC_VARIABLE, F::PlcVariable), (TEXT, F::ChannelText), (SAFE, F::ChannelSafeState)]
};

/// The I/O rows as a table source.
#[derive(Debug)]
pub struct IoSource {
    cols: Vec<Column>,
    /// The colour of each PLC type, as the project sets it.
    pub(crate) colours: Colours,
    /// The test pulses of the project, to pick one of.
    pub(crate) pulses: std::rc::Rc<test_pulse::Offers>,
    /// The fields the project renamed: the channel columns are headed by those names.
    names: crate::reports::report::Names,
    keys: Vec<IoKey>,
    rows: HashMap<IoKey, Row>,
    by_slot: BTreeMap<DeviceId, Vec<IoKey>>,
    /// The slot `This slot` shows; `None`: every slot.
    only: Option<DeviceId>,
    /// Inputs are offered (the project can be written).
    pub writable: bool,
    /// Free channels folded away after the first of a run (`This slot` only), and whether the
    /// user unfolded them.
    pub folded: usize,
    pub unfold: bool,
    shown: std::collections::HashSet<IoKey>,
    /// The rows of one page (0: every row on one), the page shown from 0, and how many rows there are.
    pub per_page: usize,
    pub page: usize,
    pub total: usize,
    checks: crate::checks::column::RowChecks,
    /// The names of the PLC that is connected.
    plc: Option<std::sync::Arc<Listed>>,
    /// The channel whose list of them is open, and what that offers.
    list: Option<(IoKey, PickList)>,
}

impl crate::checks::column::Checked for IoSource {
    crate::checks::column::kept!();
    fn row_of(&self, key: IoKey) -> marks::Row {
        self.rows.get(&key).map(Row::of).unwrap_or_default()
    }
    fn called(&self, key: IoKey) -> String {
        self.rows.get(&key).map(|r| format!("{} {}", r.slot_tag, r.channel)).unwrap_or_default()
    }
}

impl Default for IoSource {
    fn default() -> Self {
        Self {
            cols: columns(true, &Default::default()),
            colours: Colours::default(),
            pulses: Default::default(),
            names: Default::default(),
            keys: Vec::new(),
            rows: HashMap::new(),
            by_slot: BTreeMap::new(),
            only: None,
            writable: false,
            folded: 0,
            unfold: true,
            shown: std::collections::HashSet::new(),
            per_page: 0,
            page: 0,
            total: 0,
            checks: Default::default(),
            plc: None,
            list: None,
        }
    }
}

impl IoSource {
    /// Replace slot `c`'s rows; the keys that changed.
    /// Whether slot `c` shows `rows` already.
    fn holds(&self, c: DeviceId, rows: &[Row]) -> bool {
        let keys = self.by_slot.get(&c).map(Vec::as_slice).unwrap_or_default();
        keys.len() == rows.len() && keys.iter().zip(rows).all(|(k, r)| k.1 == r.index && self.rows.get(k) == Some(r))
    }

    fn set_slot(&mut self, c: DeviceId, rows: Vec<Row>) -> Vec<IoKey> {
        let mut touched: Vec<IoKey> = self.by_slot.remove(&c).unwrap_or_default();
        for k in &touched {
            self.rows.remove(k);
        }
        let keys: Vec<IoKey> = rows.iter().map(|r| (c, r.index)).collect();
        for r in rows {
            self.rows.insert((c, r.index), r);
        }
        touched.extend(keys.iter().copied());
        if !keys.is_empty() {
            self.by_slot.insert(c, keys);
        }
        touched
    }

    /// Lay the keys out in slot order (only the shown slot's in `This slot`, its free channels
    /// folded after the first of each run unless unfolded).
    fn order(&mut self, slots: &[DeviceId]) {
        let shown: Vec<DeviceId> = match self.only {
            Some(c) => vec![c],
            None => slots.to_vec(),
        };
        let all: Vec<IoKey> = shown.iter().flat_map(|c| self.by_slot.get(c).cloned().unwrap_or_default()).collect();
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
        self.checks.copied();
    }

    /// A free channel: no tag, no description, not wired.
    pub fn is_free(&self, k: IoKey) -> bool {
        self.rows.get(&k).is_some_and(Row::is_free)
    }

    /// Show one slot's rows (`Some`) or every slot's.
    fn set_scope(&mut self, only: Option<DeviceId>) {
        self.only = only;
        self.cols = self.columns_of(only);
        self.offer_pulses();
    }

    /// The columns for one slot's rows or every slot's. While a PLC is connected the variable is picked from its names, with an arrow beside it.
    fn columns_of(&self, only: Option<DeviceId>) -> Vec<Column> {
        let mut cols = columns(only.is_none(), &self.names);
        if self.plc.is_some()
            && let Some(at) = cols.iter().position(|c| c.id == PLC_VARIABLE)
        {
            if let Some(c) = cols.get_mut(at) {
                c.kind = ColumnKind::Set(Editor::Pick);
            }
            // The arrow takes its room from the signal, so that the table is no wider.
            for c in cols.iter_mut().filter(|c| c.id == SIGNAL) {
                c.width = Width::Initial(SIGNAL_W - LIST_W);
            }
            cols.insert(at + 1, Column::read(LIST.0, "", Width::Fixed(LIST_W)).unsorted());
        }
        cols
    }

    /// Why the PLC that is connected can't have the variable of `key`.
    fn wrong(&self, key: IoKey) -> Option<&str> {
        self.plc.as_ref()?.wrong(key)
    }

    /// Whether the variable of a row can be set now. That of a spare channel is once there are names to pick from.
    fn is_variable_set(&self, key: IoKey) -> bool {
        let is_named = |r: &Row| r.plc_variable.is_some() || !r.is_free() || (self.plc.is_some() && !r.not_used);
        self.writable && self.rows.get(&key).is_some_and(is_named)
    }

    /// The test pulse column is there from the start where the slot shown has a safety channel.
    fn offer_pulses(&mut self) {
        let has_safety = self.only.and_then(|c| self.by_slot.get(&c)).into_iter().flatten().any(|k| self.rows.get(k).is_some_and(Row::is_safety));
        for c in self.cols.iter_mut().filter(|c| c.id == TEST_PULSE) {
            c.off = !has_safety;
        }
    }

    /// Row `k`.
    pub fn row(&self, k: IoKey) -> Option<&Row> {
        self.rows.get(&k)
    }

    /// The channels of slot `c` to say a test pulse of, by the number shown: its safety channels, and any other that says one.
    pub(crate) fn pulses_of(&self, c: DeviceId) -> Vec<(u32, String, Option<ecad_electrical::wires::pulses::Shown>)> {
        let rows = self.by_slot.get(&c).into_iter().flatten().filter_map(|k| self.rows.get(k));
        let rows = rows.filter(|r| r.is_safety() || r.test_pulse.is_some());
        rows.map(|r| (r.channel, r.address.clone().unwrap_or_default(), r.test_pulse.clone())).collect()
    }

    /// The slot `This slot` shows.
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
        if col == crate::checks::column::CHECKS {
            return self.checks_cell(key);
        }
        let input = |t: String| if self.writable { Cell::Input(t) } else { Cell::read(t) };
        // A free channel shows what its slot gives it (Ch, Address, Type, Signal, Terminals), `spare` in Tag, an empty
        // Description (typing it reserves the channel), its range, its safe state, its safety and its tick.
        let always = matches!(
            col,
            CHANNEL
                | ADDRESS
                | PLC_VARIABLE
                | LIST
                | TEXT
                | TYPE
                | NOT_USED
                | SAFETY
                | TEST_PULSE
                | SIGNAL
                | SAFE
                | SCALE_MIN
                | SCALE_MAX
                | SCALE_UNIT
                | TERMINALS
        );
        if self.only.is_some() && self.is_free(key) && !always {
            return Cell::Empty;
        }
        match col {
            PLC_VARIABLE if r.plc_variable.is_none() && self.is_free(key) => {
                let says = if r.not_used { tr!("cables.list.not_used") } else { crate::text::label(FREE) };
                if self.is_variable_set(key) { Cell::Input(says.into()) } else { Cell::read(says) }
            }
            PLC_VARIABLE if self.wrong(key).is_some() => Cell::Badge(r.plc_variable.clone().unwrap_or_default(), prim::Tone::Warning),
            // The open list has an arrow of its own.
            LIST if self.is_variable_set(key) && self.list.as_ref().is_none_or(|(open, _)| *open != key) => Cell::Buttons(vec![ARROW.to_owned()]),
            PLC_VARIABLE => input(r.plc_variable.clone().unwrap_or_default()),
            // What the part fixes is read, and says so; any other is set here by its word.
            SAFE if r.safe_fixed.is_some() => {
                Cell::read(tr!("plc.list.safe_fixed", state = r.safe_shown().map(|(s, _)| signals::safe_words(s)).unwrap_or_default()))
            }
            SAFE => match r.safe_shown() {
                Some((s, _)) => input(signals::safe_words(s)),
                None if r.lacks_safe_state() => Cell::NotApplicable,
                None => Cell::Empty,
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
            TEST_PULSE => input(r.test_pulse.as_ref().map(test_pulse::words).unwrap_or_default()),
            SIGNAL => input(r.signal.as_ref().map(|s| s.label().to_string()).unwrap_or_default()),
            // Only a channel of a value stands for one.
            SCALE_MIN | SCALE_MAX | SCALE_UNIT if r.lacks_range() => Cell::NotApplicable,
            SCALE_MIN | SCALE_MAX | SCALE_UNIT if !r.has_range() => Cell::Empty,
            SCALE_MIN => input(r.shown(Field::Min)),
            SCALE_MAX => input(r.shown(Field::Max)),
            SCALE_UNIT => input(r.shown(Field::Unit)),
            SLOT => Cell::read(r.slot_tag.clone()),
            NODE => Cell::read(r.node.clone().unwrap_or_default()),
            SLOT_NUMBER => Cell::read(r.slot_number.map(|s| s.to_string()).unwrap_or_default()),
            CHANNEL => Cell::read(r.channel.to_string()),
            ADDRESS => input(iolist::address_words(r)),
            PINS => input(iolist::pins_words(&r.pins)),
            TERMINALS => Cell::read(crate::text::said(&iolist::terminals_words(r))),
            TEXT => input(r.text.clone().unwrap_or_default()),
            STATE => Cell::read(r.state.word()),
            TARGETS => Cell::read(iolist::targets_words(r)),
            WIRE => Cell::read(iolist::wires_words(r)),
            PLACE => Cell::Read { text: r.place.clone().unwrap_or_default(), go: r.page.is_some() },
            _ => crate::reports::report::user_cell(col, false, |n| ecad_electrical::user_fields::text(&r.user, n)).unwrap_or(Cell::Empty),
        }
    }

    fn tip(&self, key: IoKey, col: ColumnId) -> Option<String> {
        self.wrong(key).filter(|_| col == PLC_VARIABLE).map(str::to_owned)
    }

    fn is_marked_set(&self, _: IoKey, col: ColumnId) -> bool {
        self.writable && col == PLC_VARIABLE
    }

    fn picks(&self, key: IoKey, col: ColumnId) -> ecad_widgets::pick::PickList {
        if col == PLC_VARIABLE {
            return self.list.as_ref().filter(|(open, _)| *open == key).map(|(_, list)| list.clone()).unwrap_or_default();
        }
        let kind = self.rows.get(&key).and_then(|r| r.signal.as_ref()).map(|s| s.kind());
        match (col, kind) {
            (TYPE, kind) => offers::kinds(&self.colours, kind),
            (SIGNAL, Some(kind)) => offers::signals(kind),
            (SCALE_UNIT, Some(kind)) if kind.has_range() => offers::units(),
            (SAFETY, _) => offers::safety(),
            (TEST_PULSE, _) => self.pulses.list(key.0),
            _ => ecad_widgets::pick::PickList::default(),
        }
    }

    fn own_value(&self, col: ColumnId, typed: &str) -> String {
        match col {
            SCALE_UNIT => offers::own_unit(typed),
            TEST_PULSE | PLC_VARIABLE => typed.to_string(),
            _ => offers::own_signal(typed),
        }
    }

    fn row_label(&self, key: IoKey, _: &ecad_widgets::table::Words) -> String {
        self.rows.get(&key).map_or_else(String::new, |r| {
            let says = tr!("plc.list.channel_slot_tag_channel", slot_tag = r.slot_tag.to_string(), channel = r.channel.to_string());
            self.wrong(key).map(|why| format!("{says}. {why}")).unwrap_or(says)
        })
    }
}

/// The `plcchannel` or `testpulse` line an edit of `col` in row `r` writes, or `None` when the
/// column is not set here or nothing would change.
pub fn edit_line(r: &Row, col: ColumnId, value: &str) -> Option<String> {
    if col == TEST_PULSE {
        return test_pulse::set_line(r.slot, &On::Channels(&[r.channel]), r.test_pulse.as_ref(), value).ok();
    }
    let field = match col {
        TEXT => Field::Text,
        PLC_VARIABLE => Field::Variable,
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
    let rows: Vec<&&Row> = rows.iter().filter(|r| r.slot == of.slot && (!is_signal || kind(r) == kind(of)) && (!is_range || r.has_range())).collect();
    if rows.len() < 2 {
        return None;
    }
    if col == TEST_PULSE {
        let channels: Vec<u32> = rows.iter().map(|r| r.channel).collect();
        return test_pulse::set_line(of.slot, &On::Channels(&channels), of.test_pulse.as_ref(), value).ok();
    }
    let channels = Some(rows.iter().map(|r| TextOrNumber::Number(r.channel.into())).collect());
    let mut p = PlcchannelParams { slot: of.slot.hex(), channels, ..PlcchannelParams::default() };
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

/// The checks on a tile's slot, as Checks has them.
#[derive(Debug, Clone, Default, PartialEq)]
struct TileChecks {
    mark: Option<marks::Mark>,
    /// The channels a check is of.
    channels: BTreeSet<u32>,
}

impl TileChecks {
    fn has(&self, channel: usize) -> bool {
        u32::try_from(channel).is_ok_and(|i| self.channels.contains(&i))
    }
}

/// The mark of a channel's square.
fn square(state: ChannelState, checked: bool) -> Mark {
    match state {
        _ if checked => Mark::Alert,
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
    Place { slot_number: u32 },
}

/// A tile as the strip draws it, and what its links do.
fn strip_tile(
    t: &Tile, numbers: &[String], writable: bool, doc: &Document, colours: &Colours, checks: &TileChecks,
) -> (strip::Tile, Vec<Vec<TileLink>>) {
    let name = format!("ecad.plc.tile.{}", t.element());
    let mut lines = Vec::new();
    let mut acts = Vec::new();
    let off = (!writable).then(|| crate::text::label(WRITES_OFF).into());
    let free = t.kind == TileKind::Free;
    // Only what can be acted on is a link: add to a free slot, a slot's checks. Where it is drawn, or
    // adding it to the project, is the mark beside the tag.
    match t.kind {
        TileKind::Free => {
            lines.push(vec![Link {
                text: tr!("plc.list.add_a_slot").into(),
                tone: Tone::Accent,
                enabled: writable,
                tip: off,
                name: format!("{name}.place"),
            }]);
            acts.push(vec![TileLink::Place { slot_number: t.slot_number.unwrap_or(0) }]);
        }
        TileKind::Slot(c) if let Some(m) = checks.mark => {
            let n = m.count();
            let tone = match m.worst {
                Severity::Error => Tone::Error,
                Severity::Warning => Tone::Warning,
                Severity::Note => Tone::Accent,
            };
            let words = if n == 1 { tr!("plc.list.n1_check").to_string() } else { tr!("plc.list.checks_checks", checks = n.to_string()) };
            lines.push(vec![Link { text: words, tone, enabled: true, tip: None, name: format!("{name}.checks") }]);
            acts.push(vec![TileLink::Checks(c)]);
        }
        TileKind::Slot(_) => {}
    }
    let head = match t.kind {
        // A slot by its number in the language shown; a slot in no slot or node by its words.
        TileKind::Slot(_) | TileKind::Free => match t.slot_number {
            Some(n) => tr!("plc.words.slot_n", n = n.to_string()),
            None => crate::text::label(&t.head).to_string(),
        },
    };
    let tips = match t.slot() {
        Some(c) => (0..t.squares.len()).map(|i| tip_words(doc, c, t, i, checks.has(i))).collect(),
        None => Vec::new(),
    };
    // The mark's stable id, its words and what it does.
    let go = match (t.kind, numbers.first()) {
        (TileKind::Free, _) => None,
        (TileKind::Slot(_), _) if !t.drawn => {
            Some((format!("{name}.toproject"), tr!("pages.add_page.add_to_project").to_string(), strip::GoKind::Make))
        }
        (_, Some(n)) => Some((format!("{name}.page.{n}"), tr!("plc.list.go_to_page_n", n = n.to_string()), strip::GoKind::GoTo)),
        (_, None) => None,
    };
    // What it is, less what the line above already says (a CPU, or a type of the person's own, with no description).
    let title = crate::text::label(&t.title).to_string();
    let kind = if free || t.kind_words.eq_ignore_ascii_case(&t.title) { String::new() } else { crate::text::said(&t.kind_said) };
    let kind = kind.strip_prefix(&format!("{title}, ")).map(str::to_string).unwrap_or(kind);
    let tile = strip::Tile {
        also: false,
        name: name.clone(),
        head,
        title: if free { String::new() } else { t.tag.clone() },
        lines: if free { Vec::new() } else { vec![title] },
        kind,
        hue: t.ty.and_then(|ty| colours.hue(ty)),
        marks: t.squares.iter().enumerate().map(|(i, s)| square(*s, checks.has(i))).collect(),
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

/// A square's hover words: `-N01S02 channel 3 · Q0.3 · Pump 1 run`.
fn tip_words(doc: &Document, c: DeviceId, t: &Tile, i: usize, checked: bool) -> String {
    let n = u32::try_from(i).unwrap_or(0);
    let first = ecad_electrical::plc::channels::first_number(doc, c);
    let state = if checked { tr!("plc.words.has_a_check") } else { t.squares.get(i).map_or("", |s| crate::text::label(s.word())) };
    tr!("plc.list.tag_channel_first_state", tag = t.tag.to_string(), first = n.saturating_add(first).to_string(), state = state.to_string())
}

/// What the add row is asked for: a node, by its CPU or bus coupler, or a slot at this number of the node shown, by its PLC type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Adding {
    Node,
    Slot(u32),
    /// A CPU at this number, in a node that has one: asked again before it is added.
    SecondCpu(u32),
}

/// A PLC type as the add row and a slot's Type offer it: its code and what it is.
pub(crate) fn plc_type_words(t: SlotKind) -> String {
    let what = match t {
        SlotKind::Cpu => return tr!("checks.word.cpu").into(),
        SlotKind::Im => return tr!("plc.words.bus_coupler").into(),
        SlotKind::Di => tr!("plc.words.digital_inputs"),
        SlotKind::Dq => tr!("plc.words.digital_outputs"),
        SlotKind::Ai => tr!("plc.words.analogue_inputs"),
        SlotKind::Ao => tr!("plc.words.analogue_outputs"),
        SlotKind::Mixed => tr!("plc.words.mixed_channels"),
        SlotKind::Position => tr!("plc.words.position_inputs"),
        SlotKind::Measurement => tr!("plc.words.measurement_inputs"),
        SlotKind::Drive => return tr!("plc.words.drive").into(),
        SlotKind::SafetyLogic => return tr!("plc.words.safety_logic").into(),
        SlotKind::PotentialDistribution => return tr!("plc.words.potential_distribution").into(),
        SlotKind::Fusing => return tr!("plc.words.fusing").into(),
        SlotKind::EndCap => return tr!("plc.words.end_cap").into(),
        SlotKind::Shield => return tr!("cables.editor.shield").into(),
        SlotKind::Iol => tr!("plc.words.io_link_ports"),
        SlotKind::Ps => tr!("checks.word.power_supply"),
        SlotKind::Pm => tr!("plc.words.power_feed"),
        SlotKind::Cm => tr!("plc.words.communication"),
        SlotKind::Custom => return tr!("plc.words.other_type").into(),
    };
    format!("{} \u{b7} {what}", t.shown())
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
    /// The project serial of the last full build.
    built: Option<u64>,
    /// The report models last read.
    read: u64,
    /// Full rebuilds, and the slots patched in all (tests).
    pub rebuilds: u64,
    pub patched: u64,
    /// The node chips, and the one shown.
    pub chips: Vec<Chip>,
    pub chip: usize,
    /// The shown chip's tiles, as read and as the strip draws them, and what their links do.
    pub tiles: Vec<Tile>,
    /// The checks on their slots.
    tile_marks: RowMarks,
    tile_checks: BTreeMap<DeviceId, TileChecks>,
    pub strip: Vec<strip::Tile>,
    /// Each tile's symbols, first page first: selecting a tile selects them, so the inspector
    /// shows the slot.
    pub symbols: Vec<Vec<ecad_model::RepresentationId>>,
    links: Vec<Vec<Vec<TileLink>>>,
    /// Each tile's page numbers as last shown.
    pub(crate) numbers: Vec<Vec<String>>,
    /// The node's channels counted: `9 used, 1 reserved, 6 spare`.
    pub totals: String,
    /// The selected tile.
    pub selected: Option<usize>,
    /// The slots picked with the selected one.
    also: BTreeSet<DeviceId>,
    /// What the menu of a tile offers.
    pub(crate) offered: Offered,
    /// The page **Go to** of the node in view shows.
    pub(crate) node_page: Option<PageId>,
    /// A slot of the node in view has something left to draw.
    pub(crate) any_left: bool,
    /// `All slots` (else `This slot`).
    pub all_slots: bool,
    /// The cell whose edit is running, for its refusal.
    pending: Option<(IoKey, ColumnId)>,
    /// A row to select once the table shows its slot.
    pending_reveal: Option<IoKey>,
    /// The slot or channel to go to at the next sync, wherever its slot is.
    wanted: Option<Wanted>,
    /// The device whose row of the Network view to go to at the next sync.
    wanted_net: Option<DeviceId>,
    /// `Slots 06 / 32 · Power 200 mA / 3 A`: the node's slots used of those it has, and the backplane current
    /// its slots draw of what others of them supply (only when a supply is stored).
    pub slots_line: String,
    /// What its slots draw from its backplane, of what others of them supply.
    pub backplane_line: String,
    /// What the picked node can hold and supply, as Properties sets it.
    pub slot_limit: String,
    /// The number its slots start at.
    pub first_slot: String,
    /// The selected slot's header.
    pub head: Option<SlotHead>,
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
    /// The `plcnodes` page and its number (the footer's sentence).
    pub book_page: Option<(PageId, String)>,
    /// Lay the rows out again (free channels unfolded).
    reorder: bool,
    /// The slot editor's fields, and its folded sections (the right panel).
    pub slot_editor: crate::plc::slot_editor::State,
    pub slot_folded: BTreeSet<String>,
    /// The node picker's tiles, one per chip.
    pub picks: Vec<strip::Pick>,
    /// The sections folded away: node, slots, channels.
    pub folded: [bool; 5],
    /// The slots in two rows (else one).
    pub two_rows: bool,
    /// The Network view's rows and table.
    pub net: NetSource,
    /// Each network's name, what its cables make of it and a line for each of them.
    net_cables: Vec<(String, Vec<Shape>, Vec<String>)>,
    pub net_table: Table<usize>,
    /// The level Properties shows.
    pub focus: Focus,
    /// The picked slot's values, read for Properties when it is drawn.
    pub slot_info: Option<crate::plc::slot_editor::Info>,
    /// The shown node's network connections: whose slot's, and its network and address there.
    pub node_net: Vec<(String, String)>,
    /// The CPU the picked node with a coupler names, by its tag; `None` for a node with a CPU of its own.
    pub node_cpu: Option<String>,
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

/// The slot header's words and targets.
#[derive(Debug, Clone, PartialEq)]
pub struct SlotHead {
    pub slot: Option<DeviceId>,
    pub node: Option<DeviceId>,
    /// `-N01S02 · output slot · slot 2`.
    pub title: String,
    /// `→ Page 5`.
    pub page: Option<(PageId, String)>,
}

/// What the path row does.
#[derive(Debug, Clone, PartialEq)]
pub enum PathKind {
    Import(OfCpu),
    Export(OfCpu),
}

/// Which CPU a tag table is of: that of the node in view, or every one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OfCpu {
    pub node: Option<DeviceId>,
    pub all: bool,
}

impl OfCpu {
    /// The node as the commands name it; `None` for every CPU.
    fn named(self) -> Option<String> {
        self.node.filter(|_| !self.all).map(|r| r.hex())
    }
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
        table.empty = tr!("plc.list.no_plc_slots_with_channels_yet");
        Self {
            source: IoSource::default(),
            table,
            built: None,
            read: 0,
            rebuilds: 0,
            patched: 0,
            chips: Vec::new(),
            chip: 0,
            tiles: Vec::new(),
            tile_marks: RowMarks::default(),
            tile_checks: BTreeMap::new(),
            strip: Vec::new(),
            symbols: Vec::new(),
            links: Vec::new(),
            numbers: Vec::new(),
            totals: String::new(),
            selected: None,
            also: BTreeSet::new(),
            offered: Offered::default(),
            node_page: None,
            any_left: false,
            all_slots: false,
            pending: None,
            pending_reveal: None,
            wanted: None,
            wanted_net: None,
            slots_line: String::new(),
            backplane_line: String::new(),
            slot_limit: String::new(),
            first_slot: String::new(),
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
            slot_editor: Default::default(),
            slot_folded: BTreeSet::new(),
            picks: Vec::new(),
            folded: [false; 5],
            two_rows: false,
            net: NetSource::default(),
            net_cables: Vec::new(),
            net_table: Table::new("ecad.plc.network", ecad_text_macros::tr!("page_types.network")),
            focus: Focus::default(),
            slot_info: None,
            node_net: Vec::new(),
            node_cpu: None,
            order: [NODE_PANEL, SLOTS, CHANNELS],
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
            Adding::Node => NODE_PANEL,
            Adding::Slot(_) | Adding::SecondCpu(_) => SLOTS,
        };
        self.folded[panel] = false;
        self.folded[TOPOLOGY] = false;
    }

    /// Add what the open row asks for as a `ty`, on no page: Add to project draws it.
    fn add(&mut self, ty: &str) -> Option<ListAction> {
        use ecad_electrical::commands::input::Words;
        let plc_type = Some(Said(SlotType::read(ty)?));
        if let Some(Adding::Slot(n)) = self.adding
            && ty == SlotKind::Cpu.code()
            && self.cpu_tag().is_some()
        {
            self.ask_type(Adding::SecondCpu(n));
            return None;
        }
        let p = match self.adding? {
            Adding::Node => PlcaddParams { plc_type, ..PlcaddParams::default() },
            Adding::Slot(slot_number) | Adding::SecondCpu(slot_number) => PlcaddParams {
                plc_type,
                node: Some(Some(self.node()?.hex())),
                slot_number: Some(TextOrNumber::Number(slot_number.into())),
                ..PlcaddParams::default()
            },
        };
        self.adding = None;
        self.added = true;
        run(command_line::<Plcadd>(&p))
    }

    /// The tag of the CPU in the node shown.
    fn cpu_tag(&self) -> Option<&str> {
        self.tiles.iter().find(|t| t.ty == Some(SlotKind::Cpu)).map(|t| t.tag.as_str())
    }

    /// Pick the node or slot just added when it is read.
    pub(crate) fn pick_added(&mut self) {
        self.added = true;
    }

    /// The devices the Rows buttons act on: the node, or the slots picked.
    pub(crate) fn picked_devices(&self) -> Vec<DeviceId> {
        match self.focus {
            Focus::Node => self.node().into_iter().collect(),
            Focus::Slot | Focus::Channel => self.picked_slots(),
        }
    }

    /// The slots picked, in the strip's order: the one shown and those picked with it.
    pub fn picked_slots(&self) -> Vec<DeviceId> {
        let on = |i: usize, c: &DeviceId| self.selected == Some(i) || self.also.contains(c);
        self.tiles.iter().enumerate().filter_map(|(i, t)| t.slot().filter(|c| on(i, c))).collect()
    }

    /// Pick tile `i` with the others, or no longer; `to`, every slot from the one shown up to it.
    fn pick_tile(&mut self, i: usize, to: bool) {
        let Some(c) = self.tiles.get(i).and_then(Tile::slot) else { return };
        let shown = self.selected_slot();
        self.focus = Focus::Slot;
        if to {
            let from = self.selected.unwrap_or(i);
            let range = self.tiles.get(from.min(i)..=from.max(i)).unwrap_or_default();
            self.also = range.iter().filter_map(Tile::slot).filter(|x| Some(*x) != shown).collect();
        } else if self.also.remove(&c) {
        } else if shown == Some(c) {
            // The one shown goes: another of the picked is shown in its place.
            if let Some(next) = self.also.pop_first() {
                self.selected = self.tile_of(next);
            }
        } else {
            self.also.extend(shown);
            self.selected = Some(i);
        }
        if self.selected_slot().is_none() {
            self.selected = Some(i);
            self.also.remove(&c);
        }
        self.mark_also();
    }

    /// The strip's tiles show which are picked with the one shown.
    fn mark_also(&mut self) {
        for (t, drawn) in self.tiles.iter().zip(&mut self.strip) {
            drawn.also = t.slot().is_some_and(|c| self.also.contains(&c));
        }
    }

    /// The first page the selected slot is drawn on.
    pub(crate) fn slot_page(&self) -> Option<PageId> {
        self.tiles.get(self.selected?)?.pages.first().copied()
    }

    /// The device Properties shows: the node or the picked slot.
    pub fn picked(&self) -> Option<DeviceId> {
        let node = || self.node().filter(|_| self.focus == Focus::Node);
        node().or_else(|| match self.selected_device()?.1 {
            TileKind::Slot(c) => Some(c),
            TileKind::Free => None,
        })
    }

    /// The Network view's row picked: the table's, else the first of the node shown.
    pub(crate) fn net_picked(&self) -> Option<&NetRow> {
        let here = |r: &&NetRow| !matches!(r.at, NetAt::Chip(i) if i != self.chip);
        let row = self.net_table.selection.cursor().and_then(|i| self.net.rows.get(i)).filter(here);
        row.or_else(|| self.net.rows.iter().find(|r| r.at == NetAt::Chip(self.chip)))
    }

    /// Show slot `c` of the node shown in Properties; `false` when it is none of its slots.
    pub(crate) fn show_slot(&mut self, c: DeviceId) -> bool {
        let Some(i) = self.tile_of(c) else { return false };
        self.select(i);
        self.focus = Focus::Slot;
        true
    }

    /// The row of the channel picked in the table shown.
    pub(crate) fn picked_channel(&self) -> Option<&Row> {
        self.picked_key().and_then(|k| self.source.row(k))
    }

    fn picked_key(&self) -> Option<IoKey> {
        let s = &self.table.selection;
        s.cursor().or_else(|| s.keys().iter().next().copied()).filter(|k| self.source.contains(*k))
    }

    /// State the picked channels not used, or used again when the one last picked is not used.
    pub(crate) fn toggle_not_used(&mut self) -> Option<ListAction> {
        let key = self.picked_key()?;
        let line = self.not_used_line(key)?;
        self.pending = Some((key, NOT_USED));
        Some(ListAction::Run(line))
    }

    fn not_used_line(&self, key: IoKey) -> Option<String> {
        self.line_of(key, NOT_USED, if self.source.row(key)?.not_used { "no" } else { "yes" })
    }

    /// The tile of device `c`.
    pub(crate) fn tile_of(&self, c: DeviceId) -> Option<usize> {
        self.tiles.iter().position(|t| t.slot() == Some(c))
    }

    /// The node shown: the picked chip's.
    pub(crate) fn node(&self) -> Option<DeviceId> {
        match self.chips.get(self.chip) {
            Some(Chip::Node(r, _)) => Some(*r),
            _ => None,
        }
    }

    /// The selected tile's device.
    pub(crate) fn selected_device(&self) -> Option<(usize, TileKind)> {
        self.selected.and_then(|i| self.tiles.get(i).map(|t| (i, t.kind)))
    }

    /// The selected slot, if the selected tile is one.
    pub(crate) fn selected_slot(&self) -> Option<DeviceId> {
        self.selected.and_then(|i| self.tiles.get(i)).and_then(Tile::slot)
    }

    /// The page numbers of a tile's pages.
    fn numbers_of(doc: &Document, t: &Tile) -> Vec<String> {
        t.pages.iter().map(|p| ecad_electrical::references::cables::page_number(doc, *p)).collect()
    }

    /// Make the shown chip's tiles again.
    fn build_strip(&mut self, doc: &Document, plc: &Plc) {
        let now = overview::chips(plc);
        let keep = self.chips.get(self.chip).cloned();
        let added = std::mem::take(&mut self.added);
        let new = now.iter().find(|c| added && !self.chips.iter().any(|b| same_chip(b, c))).cloned();
        let before: Vec<DeviceId> = self.tiles.iter().filter_map(Tile::slot).collect();
        self.chips = now;
        if new.is_some() {
            self.focus = Focus::Node;
        }
        self.chip = new.clone().or(keep).and_then(|k| self.chips.iter().position(|c| same_chip(c, &k))).unwrap_or(0);
        let wanted = self.wanted.and_then(|w| plc.slots.get(&w.slot));
        if let Some(slot) = wanted {
            let node = match slot.node {
                ecad_electrical::plc::node::NodeRef::Node(r) => Some(r),
                _ => None,
            };
            let holds = |c: &Chip| match c {
                Chip::Node(r, _) => Some(*r) == node,
                Chip::NoNode(_) => node.is_none(),
            };
            self.chip = self.chips.iter().position(holds).unwrap_or(self.chip);
        }
        let mut slot = wanted.map(|c| c.id).or_else(|| self.selected_slot());
        let tiles = self.chips.get(self.chip).map(|c| overview::chip_tiles(doc, plc, c)).unwrap_or_default();
        if added
            && new.is_none()
            && let Some(c) = tiles.iter().filter_map(Tile::slot).find(|c| !before.contains(c))
        {
            slot = Some(c);
            self.focus = Focus::Slot;
        }
        self.totals = self.chips.get(self.chip).map(|c| counts_words(overview::chip_counts(plc, c))).unwrap_or_default();
        self.numbers = tiles.iter().map(|t| Self::numbers_of(doc, t)).collect();
        let made: Vec<_> = tiles.iter().zip(&self.numbers).map(|(t, n)| self.drawn(t, n, doc)).collect();
        self.strip = made.iter().map(|(t, _)| t.clone()).collect();
        self.links = made.into_iter().map(|(_, l)| l).collect();
        self.symbols = tiles.iter().map(|t| symbols_of(doc, t)).collect();
        self.any_left = menu::any_left(doc, &tiles.iter().filter_map(Tile::slot).collect::<Vec<_>>());
        self.tiles = tiles;
        // Keep the selected slot when it is still shown, else the first with channels, else the first.
        self.selected = slot
            .and_then(|c| self.tiles.iter().position(|t| t.slot() == Some(c)))
            .or_else(|| self.tiles.iter().position(|t| !t.squares.is_empty()))
            .or_else(|| self.tiles.iter().position(|t| t.slot().is_some()));
        let shown = self.selected_slot();
        let here: BTreeSet<DeviceId> = self.tiles.iter().filter_map(Tile::slot).collect();
        self.also.retain(|c| here.contains(c) && Some(*c) != shown);
        self.mark_also();
    }

    /// The table's scope from the selection: the selected slot, or every slot.
    fn apply_scope(&mut self, slots: &[DeviceId]) {
        let only = if self.all_slots { None } else { self.selected_slot() };
        // The page of the rows that holds the channel wanted.
        if let Some(k) = self.wanted.and_then(Wanted::channel)
            && self.source.per_page > 0
            && let Some(at) = self.source.by_slot.get(&k.0).and_then(|keys| keys.iter().position(|x| *x == k))
        {
            self.source.page = at / self.source.per_page;
            self.reorder = true;
        }
        if only != self.source.only() || self.source.columns().len() != self.source.columns_of(only).len() || std::mem::take(&mut self.reorder) {
            self.source.set_scope(only);
            self.source.order(slots);
            self.table.reset();
            self.table.update(&self.source, Changed::All);
            if only.is_none() && self.table.view.group_by().is_none() && slots.len() > 1 {
                self.table.view.set_group(&self.source, Some(SLOT));
            }
        }
        if let Some(k) = self.pending_reveal.take() {
            self.table.reveal(&[k]);
        }
        if let Some((w, k)) = self.wanted.take().and_then(|w| Some((w, w.channel()?))) {
            self.table.go_to(&self.source, &[k]);
            if w.edit {
                self.table.start_edit(&self.source, k, PLC_VARIABLE);
            }
        }
    }

    /// Open the PLC variable cell of channel `i` of slot `c` for typing, at its node and slot.
    pub fn edit_variable(&mut self, c: DeviceId, i: u32) {
        self.go_to(Wanted { slot: c, index: Some(i), edit: true });
    }

    /// Show channel `i` of slot `c` picked, at its node and slot.
    pub(crate) fn show_channel(&mut self, c: DeviceId, i: u32) {
        self.go_to(Wanted { slot: c, index: Some(i), edit: false });
    }

    /// Show slot `c` picked, at its node.
    pub(crate) fn show_slot_of_any(&mut self, c: DeviceId) {
        self.go_to(Wanted { slot: c, index: None, edit: false });
    }

    /// Show the row of `device` picked in the Network view.
    pub(crate) fn show_on_network(&mut self, device: DeviceId) {
        self.wanted_net = Some(device);
        self.built = None;
    }

    fn go_to(&mut self, to: Wanted) {
        self.wanted = Some(to);
        self.all_slots = false;
        self.source.unfold = true;
        self.focus = if to.index.is_some() { Focus::Channel } else { Focus::Slot };
        self.table.query.clear();
        if let Some(folded) = self.folded.get_mut(CHANNELS) {
            *folded = false;
        }
        self.built = None;
    }

    /// Has the names of the PLC that is connected beside the channels: `now`, none while none is.
    pub(crate) fn follow_plc(&mut self, now: Option<&std::sync::Arc<Listed>>) {
        let was = &self.source.plc;
        if was.as_ref().map(std::sync::Arc::as_ptr) == now.map(std::sync::Arc::as_ptr) {
            return;
        }
        let was = std::mem::replace(&mut self.source.plc, now.cloned());
        self.source.list = None;
        if was.is_some() != now.is_some() {
            self.source.set_scope(self.source.only());
            self.table.update(&self.source, Changed::All);
            return;
        }
        let why = |of: Option<&std::sync::Arc<Listed>>, key: IoKey| of.and_then(|of| of.wrong(key)).map(str::to_owned);
        let changed = self.source.rows.keys().copied().filter(|key| why(was.as_ref(), *key) != why(now, *key)).collect();
        self.table.update(&self.source, Changed::Keys(changed));
    }

    /// Bring the view up to date with `doc`, `at` changes on, and its PLC model (the update map in the module docs).
    /// `writable`: the project can be written now.
    pub fn sync(&mut self, serial: u64, at: u64, doc: &Document, plc: &Plc, writable: bool) {
        let slots: Vec<DeviceId> = iolist::slots_in_order(plc).into_iter().map(|c| c.id).collect();
        // A changed display name heads the columns again: read everything again (rare).
        let colours = Colours::of(doc);
        let moved = self.built != Some(serial) || self.read != at;
        let names = if moved { ecad_electrical::required_fields::renamed(doc) } else { self.source.names.clone() };
        if self.source.writable != writable || self.source.names != names || self.source.colours != colours {
            self.source.writable = writable;
            self.source.colours = colours;
            self.built = None;
        }
        if moved {
            self.source.pulses = std::rc::Rc::new(test_pulse::Offers::read(doc));
        }
        if self.built != Some(serial) {
            let only = self.source.only();
            self.source = IoSource {
                writable,
                colours: self.source.colours.clone(),
                pulses: std::mem::take(&mut self.source.pulses),
                names,
                per_page: self.source.per_page,
                page: self.source.page,
                checks: std::mem::take(&mut self.source.checks),
                plc: self.source.plc.take(),
                ..IoSource::default()
            };
            for slot in iolist::slots_in_order(plc) {
                self.source.set_slot(slot.id, iolist::rows_of(doc, plc, slot));
            }
            self.build_strip(doc, plc);
            self.source.set_scope(only);
            self.source.order(&slots);
            self.built = Some(serial);
            self.read = at;
            self.rebuilds += 1;
            self.table.reset();
            self.table.update(&self.source, Changed::All);
            self.apply_scope(&slots);
            self.after_sync(doc, plc);
            return;
        }
        if at == self.read {
            self.renumbered(doc);
            self.apply_scope(&slots);
            self.after_sync(doc, plc);
            return;
        }
        self.read = at;
        let mut touched = Vec::new();
        for slot in iolist::slots_in_order(plc) {
            let rows = iolist::rows_of(doc, plc, slot);
            if !self.source.holds(slot.id, &rows) {
                touched.extend(self.source.set_slot(slot.id, rows));
                self.patched += 1;
            }
        }
        // A slot gone or no longer listed.
        let gone: Vec<DeviceId> = self.source.by_slot.keys().copied().filter(|c| !slots.contains(c)).collect();
        for c in gone {
            touched.extend(self.source.set_slot(c, Vec::new()));
        }
        self.build_strip(doc, plc);
        if !touched.is_empty() {
            self.source.offer_pulses();
            self.source.order(&slots);
            self.table.update(&self.source, Changed::Keys(touched));
        }
        self.apply_scope(&slots);
        self.after_sync(doc, plc);
    }

    /// The node heading, the slot header and the book's overview page, from the kept
    /// model (words only; no rows made).
    fn after_sync(&mut self, doc: &Document, plc: &Plc) {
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
                    Chip::Node(..) => {
                        words.split_once(' ').map_or((words.clone(), String::new()), |(a, b)| (a.to_string(), crate::text::label(b).to_string()))
                    }
                    Chip::NoNode(_) => (tr!("plc.list.no_node").to_string(), String::new()),
                };
                // Where it is, what it is for and its addresses on its networks; its channels when none is set.
                let line = match c {
                    Chip::Node(r, _) => [
                        ecad_electrical::locations::resolve(doc, *r).value,
                        ecad_electrical::locations::resolve_function(doc, *r).value,
                        network::line(network::of_node(doc, *r).map(|(_, x)| x), network::address_words),
                    ]
                    .into_iter()
                    .flatten()
                    .filter(|w| !w.is_empty())
                    .collect::<Vec<_>>()
                    .join(" \u{b7} "),
                    Chip::NoNode(_) => String::new(),
                };
                let n = overview::chip_counts(plc, c);
                let line =
                    if line.is_empty() { tr!("plc.list.used_of_channels", used = n.used.to_string(), n = n.total().to_string()) } else { line };
                strip::Pick { name: format!("ecad.plc.node.{title}"), title, kind, line }
            })
            .collect();
        // The Network view's rows: every connection by its network and address, then the nodes with none.
        let place = |d: DeviceId| {
            [ecad_electrical::locations::resolve(doc, d).value, ecad_electrical::locations::resolve_function(doc, d).value]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" \u{b7} ")
        };
        let book = ecad_model::document::book::Book::of(doc);
        let mut places = ecad_model::naming::numbering::Places::new(doc);
        let mut page = |d: DeviceId| ecad_electrical::symbols::reps::goto_place_in(&mut places, d).map(|(p, _)| book.number(doc, p));
        let of_slots = |r: &DeviceId| plc.nodes.get(r).map(|x| plc.slot_count(x)).map_or_else(String::new, |n| format!("{:02} / {}", n.used, n.of));
        let chip_of: BTreeMap<DeviceId, usize> =
            self.chips.iter().enumerate().filter_map(|(i, c)| if let Chip::Node(r, _) = c { Some((*r, i)) } else { None }).collect();
        let mut connected = BTreeSet::new();
        let mut rows: Vec<NetRow> = Vec::new();
        for (d, n) in doc.network_connections() {
            let Some(x) = network::connections(doc, d).get(n) else { continue };
            let node = ecad_electrical::plc::edit::slot_of(doc, d).and_then(|s| s.node).filter(|r| chip_of.contains_key(r));
            connected.extend(node);
            let chip = node.and_then(|r| chip_of.get(&r)).copied();
            rows.push(NetRow {
                tag: ecad_electrical::devices::tags::tag_words(doc, d),
                kind: chip.and_then(|i| self.picks.get(i)).map_or_else(|| ecad_electrical::devices::tags::description(doc, d), |p| p.kind.clone()),
                place: place(node.unwrap_or(d)),
                network: x.network_words(),
                address: network::address_words(x),
                ports: x.ports.iter().map(ToString::to_string).collect::<Vec<_>>().join(", "),
                connected_by: x.connected_by,
                cables: {
                    let at = x.ports.iter().flat_map(|p| doc.cables_at_port(d, &ecad_model::objects::network::port_key(p)));
                    at.map(|k| ecad_electrical::cables::cable_title(doc, k)).collect::<Vec<_>>().join(", ")
                },
                page: page(d).or_else(|| page(node?)).unwrap_or_default(),
                slots: node.as_ref().map(of_slots).unwrap_or_default(),
                at: chip.map_or_else(
                    || {
                        let reps: Vec<_> = doc.representations_of(ecad_model::Subject::Device(d)).map(|(r, _)| r).collect();
                        if reps.is_empty() { NetAt::Nowhere } else { NetAt::Symbols(reps) }
                    },
                    NetAt::Chip,
                ),
                connection: true,
                on: Some((d, Some(n))),
            });
        }
        rows.extend(self.chips.iter().zip(&self.picks).enumerate().filter_map(|(i, (c, pick))| {
            match c {
                Chip::Node(r, _) if !connected.contains(r) => Some(NetRow {
                    tag: pick.title.clone(),
                    kind: pick.kind.clone(),
                    place: place(*r),
                    page: page(*r).unwrap_or_default(),
                    slots: of_slots(r),
                    at: NetAt::Chip(i),
                    on: doc
                        .plc_slots(*r)
                        .find(|c| ecad_electrical::plc::slot_kind_of(doc, *c).is_some_and(ecad_electrical::plc::node::SlotKind::starts_node))
                        .map(|c| (c, None)),
                    ..NetRow::default()
                }),
                _ => None,
            }
        }));
        self.net_cables = ecad_electrical::devices::network_page::listed(doc);
        if self.net.set(rows) {
            self.net_table.update(&self.net, Changed::All);
        }
        if let Some(d) = self.wanted_net.take()
            && let Some(i) = self.net.rows.iter().position(|r| r.on.as_ref().is_some_and(|(on, _)| *on == d))
        {
            self.net_table.go_to(&self.net, &[i]);
            if let Some(NetAt::Chip(chip)) = self.net.rows.get(i).map(|r| r.at.clone()) {
                self.choose_chip(chip);
                self.focus = Focus::Node;
            }
        }
        let chip = self.chips.get(self.chip).cloned();
        self.node_net = self
            .node()
            .map(|r| {
                network::of_node(doc, r)
                    .map(|(d, x)| {
                        let said = [x.network_words(), network::address_words(x)].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>();
                        (ecad_electrical::devices::tags::tag_words(doc, d), said.join(" \u{b7} "))
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.node_cpu =
            self.node().filter(|r| !ecad_electrical::plc::node::has_cpu(doc, *r)).map(|r| match ecad_electrical::plc::node::cpu_ref(doc, r) {
                ecad_electrical::plc::node::NodeRef::None => String::new(),
                _ => ecad_electrical::plc::cpu_words(doc, r),
            });
        self.slots_line.clear();
        self.backplane_line.clear();
        self.slot_limit.clear();
        self.first_slot.clear();
        if let Some(Chip::Node(r, _)) = &chip {
            let n = plc.nodes.get(r).map(|x| plc.slot_count(x)).unwrap_or_default();
            self.slots_line = tr!("plc.list.slots_used_of", used = format!("{:02}", n.used), of = n.of.to_string());
            let b = overview::Backplane::of(doc, plc, *r);
            self.backplane_line = b.said().map(|s| crate::text::said(&s)).unwrap_or_default();
            self.slot_limit = plc.nodes.get(r).map(|x| x.slots.to_string()).unwrap_or_default();
            self.first_slot = plc.nodes.get(r).map(|x| x.first.to_string()).unwrap_or_default();
        }
        // The slot header.
        self.head = if self.all_slots {
            Some(SlotHead { slot: None, node: None, title: tr!("plc.list.all_slots").into(), page: None })
        } else {
            self.selected_slot().and_then(|c| plc.slots.get(&c)).map(|slot| {
                let t = self.selected.and_then(|i| self.tiles.get(i));
                let numbers: Vec<String> = t.map(|t| Self::numbers_of(doc, t)).unwrap_or_default();
                let node = match slot.node {
                    ecad_electrical::plc::node::NodeRef::Node(r) => Some(r),
                    _ => None,
                };
                SlotHead {
                    slot: Some(slot.id),
                    node,
                    title: tr!(
                        "plc.list.slot_tag_desc",
                        slot_number = slot.slot_number.map(|s| s.to_string()).unwrap_or_else(|| "\u{2014}".into()),
                        tag = slot.tag.to_string(),
                        desc = t.map(|t| t.title.clone()).unwrap_or_default()
                    ),
                    page: t.and_then(|t| t.pages.first().copied()).zip(numbers.first().cloned()),
                }
            })
        };
        // The book's overview page.
        self.book_page = menu::nodes_page(doc).map(|p| (p, ecad_electrical::references::cables::page_number(doc, p)));
        self.node_page = self.node().and_then(|n| menu::node_page(doc, n));
    }

    /// Whose tag table is offered: the CPU's of the node in view, else every one's.
    fn of_cpu(&self) -> OfCpu {
        let node = self.head.as_ref().and_then(|h| h.node);
        OfCpu { node, all: node.is_none() }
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

    /// Tile `t` as the strip draws it, and what its links do.
    fn drawn(&self, t: &Tile, numbers: &[String], doc: &Document) -> (strip::Tile, Vec<Vec<TileLink>>) {
        let none = TileChecks::default();
        let checks = t.slot().and_then(|c| self.tile_checks.get(&c)).unwrap_or(&none);
        strip_tile(t, numbers, self.source.writable, doc, &self.source.colours, checks)
    }

    /// Bring the checks on the tiles up to date with `marks`: the count, and the channels in red. None while the checks are being
    /// read.
    pub(crate) fn follow_tiles(&mut self, doc: &Document, marks: Option<&Marks>) {
        let slots: Vec<DeviceId> = self.tiles.iter().filter_map(Tile::slot).collect();
        let now: BTreeMap<DeviceId, TileChecks> = match marks {
            Some(marks) => {
                self.tile_marks.follow(doc, marks, slots.iter().map(|c| vec![About::Device(*c).into()]));
                let of = |c: DeviceId| TileChecks { mark: self.tile_marks.of(&[About::Device(c).into()]), channels: marks.channels(c) };
                slots.into_iter().map(|c| (c, of(c))).collect()
            }
            None => {
                self.tile_marks = RowMarks::default();
                BTreeMap::new()
            }
        };
        let was = std::mem::replace(&mut self.tile_checks, now);
        for i in 0..self.tiles.len() {
            let other = |t: &&Tile| t.slot().is_some_and(|c| was.get(&c) != self.tile_checks.get(&c));
            let Some(t) = self.tiles.get(i).filter(other) else { continue };
            let Some(numbers) = self.numbers.get(i) else { continue };
            let (tile, links) = self.drawn(t, numbers, doc);
            if let (Some(b), Some(c)) = (self.strip.get_mut(i), self.links.get_mut(i)) {
                (*b, *c) = (tile, links);
            }
        }
        self.mark_also();
    }

    /// A page renumbered: the link words of the tiles whose numbers moved.
    fn renumbered(&mut self, doc: &Document) {
        for i in 0..self.tiles.len() {
            let Some(t) = self.tiles.get(i) else { continue };
            let now = Self::numbers_of(doc, t);
            if self.numbers.get(i) != Some(&now) {
                let (st, links) = self.drawn(t, &now, doc);
                if let (Some(b), Some(c), Some(d)) = (self.strip.get_mut(i), self.links.get_mut(i), self.numbers.get_mut(i)) {
                    *b = st;
                    *c = links;
                    *d = now;
                }
            }
        }
    }

    /// Show node chip `i`.
    pub(crate) fn choose_chip(&mut self, i: usize) {
        if i != self.chip && i < self.chips.len() {
            self.chip = i;
            self.selected = None;
            self.also.clear();
            self.built = None;
        }
    }

    /// Select tile `i` (filters the table to its slot).
    pub fn select(&mut self, i: usize) {
        if i < self.tiles.len() {
            self.selected = Some(i);
            self.also.clear();
            self.mark_also();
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
                    NODE_PANEL => self.node_panel(ui, &mut out),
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

    /// The Network view: the devices drawn by the networks they are on, over the table of their connections. The cables
    /// between their ports are listed under each; the network page draws them.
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
        // The networks, each a line with its devices hanging from it; what is on no network comes last.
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
            if at + 1 < order.len() {
                ui.add_space(gap);
            }
        }
        self.drag_line(ui, gap);
        out
    }

    /// Topology: each network a line with its devices hanging from it.
    fn topology_panel(&mut self, ui: &mut eframe::egui::Ui, networks: &[String], out: &mut Vec<ListAction>) {
        use eframe::egui;
        let s = ecad_widgets::SHELL;
        let gap = ecad_widgets::tokens::space::M;
        let n = tr!("devices.network.n_connections", n = self.net.rows.iter().filter(|r| r.connection).count() as u64);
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
            // The network's line, with a drop to each device.
            let (bus, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), gap), egui::Sense::hover());
            let ink = egui::Stroke::new(
                ecad_widgets::tokens::line::EMPHASIS_PX,
                ecad_widgets::color(if name.is_empty() { s.line_strong } else { s.accent }),
            );
            ui.painter().hline(bus.x_range(), bus.top(), ink);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for r in self.net.rows.iter().filter(|r| &r.network == name) {
                    let pick = strip::Pick {
                        name: format!("ecad.plc.network.node.{}", r.tag),
                        title: r.tag.clone(),
                        kind: r.kind.clone(),
                        line: if r.address.is_empty() { r.place.clone() } else { r.address.clone() },
                    };
                    let at = ui.cursor().left() + strip::PICK_WIDTH / 2.0;
                    ui.painter().vline(at, bus.top()..=bus.bottom(), ink);
                    if strip::pick_tile(ui, &pick, r.at == NetAt::Chip(self.chip)).clicked() {
                        out.extend(r.at.action());
                    }
                }
            });
            if let Some((_, shapes, cables)) = self.net_cables.iter().find(|(n, ..)| n == name && !n.is_empty()) {
                Self::cables_listed(ui, shapes, cables);
            }
        }
        // The cables whose ports are on no network are the last listed.
        for (_, shapes, cables) in self.net_cables.iter().filter(|(n, ..)| n.is_empty()) {
            Self::cables_listed(ui, shapes, cables);
        }
        ui.add_space(gap);
    }

    /// What the cables of a network make of it, and a line for each.
    fn cables_listed(ui: &mut eframe::egui::Ui, shapes: &[Shape], cables: &[String]) {
        let words = |s: &Shape| match s {
            Shape::Line => tr!("printed.network.line"),
            Shape::Ring => tr!("printed.network.ring"),
            Shape::Star => tr!("printed.network.star"),
            Shape::Tree => tr!("printed.network.tree"),
            Shape::Mesh => tr!("printed.network.mesh"),
        };
        let font = crate::shell::bar::font(ui, ecad_widgets::tokens::ui_type::SMALL);
        let small = |text: String| eframe::egui::RichText::new(text).font(font.clone()).color(ecad_widgets::color(ecad_widgets::SHELL.text_2));
        if !shapes.is_empty() {
            ui.label(small(shapes.iter().map(words).collect::<Vec<_>>().join(", ")));
        }
        for line in cables {
            ui.label(small(line.clone()));
        }
    }

    /// Connections: the table of them, as high as the room left over `below`.
    fn nodes_panel(&mut self, ui: &mut eframe::egui::Ui, out: &mut Vec<ListAction>, below: f32) {
        use eframe::egui;
        if !self.panel_head(ui, NODES_TABLE, tr!("devices.network.title"), "", "") {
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
            if self.net.asks_checks(&e) {
                continue;
            }
            if let TableEvent::Selected(keys) = e
                && let Some(r) = keys.first().and_then(|i| self.net.rows.get(*i))
            {
                out.extend(r.at.action());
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
            (Some(Adding::Node), Adding::Node) => tr!("plc.list.add_a_node_with").to_string(),
            (Some(Adding::Slot(n)), Adding::Slot(_)) => tr!("plc.list.add_slot_n_as", n = n.to_string()),
            (Some(Adding::SecondCpu(_)), Adding::Slot(_)) => {
                tr!("plc.list.the_node_has_a_cpu_already", cpu = self.cpu_tag().unwrap_or_default().to_string())
            }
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
                for (i, t) in offers::NODE_STARTS.iter().enumerate() {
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
            } else if matches!(self.adding, Some(Adding::SecondCpu(_))) {
                let r = ecad_widgets::prim::button(ui, tr!("plc.list.add_another_cpu"), ecad_widgets::prim::Kind::Secondary);
                ecad_widgets::prim::author_id(&r, SECOND_CPU);
                if r.clicked() {
                    out.push(ListAction::AddType(SlotKind::Cpu.code().to_string()));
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
        if !self.panel_head(ui, NODE_PANEL, tr!("shell.ribbon.node"), "", "") {
            return;
        }
        let add = strip::Pick { name: ADD_NODE.into(), title: tr!("plc.list.add_a_node").into(), ..strip::Pick::default() };
        let arrows = strip::Arrows { earlier: tr!("plc.list.earlier_nodes"), later: tr!("plc.list.later_nodes") };
        let mut asked: Vec<ListAction> = Vec::new();
        let mut on_tile = |resp: &eframe::egui::Response, i: usize| {
            let Some(Chip::Node(n, _)) = self.chips.get(i) else { return };
            // A right-click picks the node first.
            if resp.secondary_clicked() && (self.chip != i || self.focus != Focus::Node) {
                asked.push(ListAction::Chip(i));
            }
            asked.extend(self.offered.menu(resp, *n).map(|what| ListAction::Panel(Action::Plc(*n, what))));
        };
        let nodes = eframe::egui::Id::unique(NODES);
        let event = strip::picker(ui, nodes, &self.picks, Some(self.chip), &add, self.source.writable, arrows, &mut on_tile);
        out.extend(asked);
        match event {
            Some(strip::PickEvent::Select(i)) => out.push(ListAction::Chip(i)),
            Some(strip::PickEvent::Add) => out.push(ListAction::AddNode),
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
        let mut asked: Vec<ListAction> = Vec::new();
        let mut on_tile = |resp: &egui::Response, i: usize| {
            let Some(c) = self.tiles.get(i).and_then(Tile::slot) else { return };
            // A right-click picks the slot first, and keeps the slots picked when it is one of them.
            if resp.secondary_clicked() && !(self.focus == Focus::Slot && (self.selected == Some(i) || self.also.contains(&c))) {
                asked.push(ListAction::Tile(i));
            }
            asked.extend(self.offered.menu(resp, c).map(|what| ListAction::Panel(Action::Plc(c, what))));
        };
        let rows = if self.two_rows { 2 } else { 1 };
        let shown = strip::show(ui, egui::Id::unique(STRIP), &self.strip, self.selected, rows, arrows, &mut on_tile);
        out.extend(asked);
        self.add_row(ui, Adding::Slot(0), out);
        // `Slots 1 to 9 of 64`, when some are out of view.
        if let Some((a, b)) = shown.in_view.filter(|(a, b)| b - a + 1 < self.strip.len()) {
            let words = tr!("plc.list.slots_a_to_b_of_n", a = (a + 1).to_string(), b = (b + 1).to_string(), n = self.strip.len().to_string());
            ui.vertical_centered(|ui| ui.label(egui::RichText::new(words).size(small.size).color(ecad_widgets::color(s.text_3))));
        }
        for e in shown.events {
            match e {
                StripEvent::Select(i) => out.push(ListAction::Tile(i)),
                StripEvent::Also { tile, to } => out.push(ListAction::PickTile { tile, to }),
                // The mark beside the tag: to its page, or a slot not drawn yet to the project.
                StripEvent::Go(i) => {
                    let Some(t) = self.tiles.get(i) else { continue };
                    match (t.kind, t.pages.first()) {
                        (TileKind::Slot(c), _) if !t.drawn => out.push(ListAction::Panel(Action::Plc(c, PlcDo::AddToProject))),
                        (_, Some(p)) => out.push(ListAction::GoToSlot(*p, t.slot())),
                        (_, None) => {}
                    }
                }
                StripEvent::Mark { tile, mark, double } => {
                    out.push(ListAction::Tile(tile));
                    let Some(c) = self.tiles.get(tile).and_then(Tile::slot) else { continue };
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
                    Some(TileLink::Place { slot_number }) => out.push(ListAction::PlaceSlot(*slot_number)),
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
        let centre = self.head.as_ref().filter(|h| h.slot.is_some()).map(|h| h.title.clone()).unwrap_or_default();
        if !ui.push_id(SLOT_HEAD, |ui| self.panel_head(ui, CHANNELS, tr!("plc.list.channels"), &centre, "")).inner {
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
                    PathKind::Import(_) => tr!("plc.list.fill_tags_and_descriptions_from"),
                    PathKind::Export(_) => tr!("plc.list.save_the_tag_table_as"),
                };
                ui.label(egui::RichText::new(label).size(ty.size).color(ecad_widgets::color(s.text_2)));
                // Three label columns wide: room for a path, in the components' sizes.
                let spec = match row.kind {
                    PathKind::Import(_) => crate::shell::pick::PathSpec::open(crate::shell::pick::TABLES, None),
                    PathKind::Export(_) => crate::shell::pick::PathSpec::save(crate::shell::pick::OUTPUTS, None),
                };
                crate::shell::pick::path_field(
                    ui,
                    &mut row.path,
                    tr!("plc.list.tag_table_file"),
                    spec,
                    Some(3.0 * ecad_widgets::tokens::size::LABEL_COLUMN),
                );
                let (of, go) = match &mut row.kind {
                    PathKind::Import(of) => (of, tr!("plc.list.import")),
                    PathKind::Export(of) => (of, tr!("plc.list.export")),
                };
                if of.node.is_some() {
                    ecad_widgets::control::Toggle::new(&mut of.all, tr!("plc.list.every_cpu")).show(ui);
                    ui.label(egui::RichText::new(tr!("plc.list.every_cpu")).size(ty.size).color(ecad_widgets::color(s.text_2)));
                }
                let ok = ecad_widgets::prim::button(ui, go, ecad_widgets::prim::Kind::Primary).clicked();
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
            // A cell just opened, or the channel picked, stays on the page shown.
            let edited = self.table.edit.as_ref().filter(|e| e.col == PLC_VARIABLE).map(|e| e.key);
            let stays = edited.or_else(|| self.picked_key());
            self.wanted = stays.map(|(slot, i)| Wanted { slot, index: Some(i), edit: edited.is_some() });
            self.source.per_page = per_page;
            self.reorder = true;
            ui.ctx().request_repaint();
        }
        let paged = self.source.per_page > 0 && self.source.total > self.source.per_page;
        let h = if paged { room - PAGER_PX } else { room };
        let mut open = self.source.list.take();
        follow_open(&mut self.table, PLC_VARIABLE, &mut open, |key| {
            let now = self.source.rows.get(&key)?.plc_variable.clone();
            Some((self.source.plc.as_ref()?.offers(key, now.as_deref().unwrap_or_default()), now))
        });
        self.source.list = open;
        let click = self.source.plc.is_some().then(|| OneClick::before(ui, &self.table));
        let table = ui.allocate_ui(egui::vec2(ui.available_width(), h), |ui| {
            ui.set_max_height(h);
            self.table.show(ui, &self.source)
        });
        let mut events = table.inner;
        // The names of the PLC open with one click.
        if let Some(key) = click.and_then(|click| click.opens(&self.table, &mut events, PLC_VARIABLE, LIST)) {
            self.table.start_edit(&self.source, key, PLC_VARIABLE);
        }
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
            if self.source.asks_checks(&e) {
                continue;
            }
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
                TableEvent::Selected(keys) if self.all_slots => {
                    if let Some(c) = keys.first().map(|k| k.0)
                        && let Some(i) = self.tiles.iter().position(|t| t.slot() == Some(c))
                    {
                        self.selected = Some(i);
                    }
                }
                TableEvent::Export(what) => crate::workspace::export(ui, what),
                TableEvent::Button { key, col: NOT_USED, .. } if self.source.writable => {
                    if let Some(line) = self.not_used_line(key) {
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
                // The slot's symbols selected on its first page: the inspector shows the slot.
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
                self.all_slots = all;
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
            ListAction::MakeVariables => {
                let c = self.selected_slot()?;
                run(command_line::<Plcmakevariables>(&PlcmakevariablesParams { slot: Some(c.hex()), node: None }))
            }
            // A node or a slot is added by what it is, asked for in a row under its panel's tiles.
            ListAction::AddNode => {
                self.ask_type(Adding::Node);
                None
            }
            ListAction::NodeAddresses => {
                self.focus = Focus::Node;
                None
            }
            ListAction::AddType(t) => self.add(&t),
            ListAction::AddSlot => {
                let slot_number = self.tiles.iter().find(|t| t.kind == TileKind::Free).and_then(|t| t.slot_number)?;
                self.ask_type(Adding::Slot(slot_number));
                None
            }
            ListAction::PlaceSlot(slot_number) => {
                self.ask_type(Adding::Slot(slot_number));
                None
            }
            ListAction::PickTile { tile, to } => {
                self.pick_tile(tile, to);
                None
            }
            ListAction::ImportVariables => {
                let path = if self.folder.is_empty() { String::new() } else { format!("{}{}", self.folder, std::path::MAIN_SEPARATOR) };
                self.path_row = Some(PathRow { kind: PathKind::Import(self.of_cpu()), path, error: None });
                None
            }
            ListAction::ExportVariables => {
                self.path_row = Some(PathRow { kind: PathKind::Export(self.of_cpu()), path: self.offered_path(), error: None });
                None
            }
            ListAction::PathOk => {
                let row = self.path_row.clone()?;
                let path = row.path.trim().to_string();
                self.remember(&path);
                match row.kind {
                    // One way, one transaction; `u` undoes it.
                    PathKind::Import(of) => {
                        self.importing = true;
                        if let Some(r) = self.path_row.as_mut() {
                            r.error = None;
                        }
                        run(command_line::<Plcimport>(&PlcimportParams { path: Some(path), cpu: of.named(), ..PlcimportParams::default() }))
                    }
                    PathKind::Export(of) => {
                        self.path_row = None;
                        run(command_line::<Plcexport>(&PlcexportParams { path: Some(path), cpu: of.named(), format: None }))
                    }
                }
            }
            other => Some(other),
        }
    }
}

/// The symbols of a tile's slot, by page in book order (at most 256).
fn symbols_of(doc: &Document, t: &Tile) -> Vec<ecad_model::RepresentationId> {
    let c = match t.kind {
        TileKind::Slot(c) => c,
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
        (Chip::Node(x, _), Chip::Node(y, _)) => x == y,
        (Chip::NoNode(_), Chip::NoNode(_)) => true,
        _ => false,
    }
}
