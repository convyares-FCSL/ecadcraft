//! Devices as a column set: tag and description set here (inline edits run
//! `setprop`, the same command, transaction and refusal as on the page); function, location
//! ("from box" where a box gives it), symbol, pages placed (a go-to), part and state read. Filter
//! chips: Provisional, Not on a page yet. The search also finds a whole location or function tag (`+CP1`)
//! and a rating (`16 A`).
//!
//! **Update map.** The rows are the Devices list's entries ([`ecad_engine::reports::device_list`]) plus
//! each device's resolved location. On each sync the project's device feed
//! (`device_changes_since`) names the touched devices; only their rows are re-read and patched.
//! A touched location box (its outline or value) or changed project settings re-read every row's
//! location (rebuild); pages added, removed or renumbered change every place (rebuild). Every
//! other commit: nothing. What a device draws follows Power's kept currents ([`ecad_engine::Project::kept_power`]): when
//! they change, the devices it says draw another current are read again, that column only. Full rebuild only on first show,
//! a new project, or a feed that rolled over.

use crate::checks::column::Checked as _;
use crate::reports::report::{Lists, user_at, user_column};
use ecad_electrical::checks::About;
use ecad_model::UserFieldNo;
use ecad_model::objects::fields::{FieldId, Object};
use ecad_text_macros::{en, tr};
use std::collections::{BTreeSet, HashMap};

use ecad_electrical::circuits::budget::{self, CurrentFrom, Drawn, NotKnown};
use ecad_electrical::circuits::load::NetLoads;
use ecad_electrical::devices::device_list::{DeviceEntry, SymbolPage};
use ecad_electrical::devices::ratings::{RatedAt, rated_at};
use ecad_electrical::locations::designations::{self, Aspect};
use ecad_electrical::reports::device_list::applies;
use ecad_model::objects::panel::Mounting;
use ecad_model::objects::report::DeviceColumn;
use ecad_model::{DeviceId, Word};
use ecad_widgets::prim::Tone;
use ecad_widgets::table::{Cell, Changed, Column, ColumnId, Holds, TableSource, Width};

pub const TAG: ColumnId = ColumnId(0);
pub const DESCRIPTION: ColumnId = ColumnId(1);
pub const FUNCTION: ColumnId = ColumnId(2);
pub const LOCATION: ColumnId = ColumnId(3);
pub const SYMBOL: ColumnId = ColumnId(4);
pub const PAGES: ColumnId = ColumnId(5);
pub const PART: ColumnId = ColumnId(6);
pub const STATE: ColumnId = ColumnId(7);
/// How many part lines the device's part set has.
pub const PARTS: ColumnId = ColumnId(8);
/// The main part's manufacturer.
pub const MANUFACTURER: ColumnId = ColumnId(9);
/// Whether the BOM lists the device's main part.
pub const INCLUDE: ColumnId = ColumnId(10);

/// The heat the device gives off at its rated load, the current it draws, and whether it is in its panel.
pub const HEAT_LOSS: ColumnId = ColumnId(11);
pub const DRAWN: ColumnId = ColumnId(12);
pub const PANEL: ColumnId = ColumnId(13);
/// What the device has still to draw, which Place places.
/// How many of its main part it has.
pub const QTY: ColumnId = ColumnId(14);
/// What a breaker, fuse, contactor or supply is rated or set at.
pub const RATING: ColumnId = ColumnId(15);

/// The web addresses of the main part.
pub const DATASHEET: ColumnId = ColumnId(16);
pub const LINK: ColumnId = ColumnId(17);

/// What the panel layout draws the device by: its size, and how it mounts.
pub const SIZE: ColumnId = ColumnId(18);
pub const MOUNTING: ColumnId = ColumnId(19);

/// What Mounting is picked from: the words of [`Mounting`], after none.
pub const MOUNTINGS: &[&str] = &["", "rail", "plate", "door", "wall", "elsewhere"];

/// The chips.
pub(crate) const PROVISIONAL: &str = "Provisional";
pub(crate) const NOT_PLACED: &str = "Not on a page yet";
pub(crate) const NO_PART: &str = "No part";
pub(crate) const NOT_IN_PANEL: &str = "Not in panel";

/// Where a device stands in its location's panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InPanel {
    /// It has no location yet, so no enclosure is known to be its.
    #[default]
    NotKnown,
    /// Its location has no enclosure, it is mounted elsewhere, or it is no thing to mount.
    NoPanel,
    Placed,
    ToPlace,
}

/// The column a page of the device list has for column `col`; none where only the screen has it: what a device draws, whether
/// it is in its panel are work to do, and not on a page.
pub(crate) fn report_column(col: ColumnId) -> Option<DeviceColumn> {
    Some(match col {
        TAG => DeviceColumn::Tag,
        DESCRIPTION => DeviceColumn::Description,
        FUNCTION => DeviceColumn::Function,
        LOCATION => DeviceColumn::Location,
        MANUFACTURER => DeviceColumn::Manufacturer,
        PART => DeviceColumn::ManufacturerPartNo,
        SIZE => DeviceColumn::Size,
        MOUNTING => DeviceColumn::Mounting,
        PARTS => DeviceColumn::Parts,
        RATING => DeviceColumn::Rating,
        INCLUDE => DeviceColumn::InPartsList,
        HEAT_LOSS => DeviceColumn::HeatLoss,
        SYMBOL => DeviceColumn::Symbol,
        PAGES => DeviceColumn::Page,
        DATASHEET => DeviceColumn::Datasheet,
        LINK => DeviceColumn::Link,
        _ => {
            let at = user_at(col)?;
            DeviceColumn::User(*FIELDS_OF.get(at / UserFieldNo::COUNT)?, *UserFieldNo::ALL.get(at % UserFieldNo::COUNT)?)
        }
    })
}

/// The types of device that have user fields of their own, in the order the list has their columns.
const FIELDS_OF: [Object; 3] = [Object::Device, Object::Connector, Object::Plc];

/// The user fields the list has a column of: one for a name, whichever of the types have it.
fn shown_fields(names: &crate::reports::report::Names) -> impl Iterator<Item = (ColumnId, Object, UserFieldNo)> {
    let offered = ecad_electrical::user_fields::offered::<DeviceColumn>(names, &[]);
    offered.into_iter().filter_map(|c| {
        let DeviceColumn::User(of, n) = c else { return None };
        let at = FIELDS_OF.iter().position(|x| *x == of)? * UserFieldNo::COUNT + n.index();
        Some((user_column(u16::try_from(at).ok()?, String::new(), None).id, of, n))
    })
}

/// The user field each type of device shows in a column: its own where the column is its, else its first of the same name.
fn fields_in(names: &crate::reports::report::Names) -> HashMap<(ColumnId, Object), UserFieldNo> {
    let mut first: HashMap<(Object, String), UserFieldNo> = HashMap::new();
    for of in FIELDS_OF {
        for n in UserFieldNo::ALL {
            if let Some(name) = n.field(of).and_then(|f| names.get(&f)) {
                first.entry((of, name.to_lowercase())).or_insert(*n);
            }
        }
    }
    let mut out = HashMap::new();
    for (col, of, n) in shown_fields(names) {
        let Some(name) = n.field(of).and_then(|f| names.get(&f)) else { continue };
        for type_of in FIELDS_OF {
            let its = if type_of == of { Some(n) } else { first.get(&(type_of, name.to_lowercase())).copied() };
            out.extend(its.map(|its| ((col, type_of), its)));
        }
    }
    out
}

/// The property a set column writes, but for a user field's, which goes by the device ([`DevicesSource::property`]).
fn property(col: ColumnId) -> Option<&'static str> {
    match col {
        TAG => Some("tag"),
        DESCRIPTION => Some("description"),
        SIZE => Some("size"),
        MOUNTING => Some("mounting"),
        _ => None,
    }
}

/// The column a property is shown in.
pub fn column_of(key: &str) -> Option<ColumnId> {
    match key {
        "tag" => Some(TAG),
        "description" => Some(DESCRIPTION),
        "size" => Some(SIZE),
        "mounting" => Some(MOUNTING),
        _ => None,
    }
}

/// The columns, in order. The state (provisional, not on a page yet,
/// fixed) is no column of its own: the tag shows a provisional one, Symbols says "not yet", and
/// the chips still filter by both.
pub fn columns(names: &crate::reports::report::Names, lists: &Lists) -> Vec<Column> {
    let cols = vec![
        Column::set(TAG.0, en!("cables.editor.tag"), Width::Initial(90.0)).holds(Holds::Item),
        Column::set(DESCRIPTION.0, en!("cables.editor.description"), Width::Initial(190.0)).holds(Holds::Description),
        Column::read(FUNCTION.0, en!("cables.editor.function"), Width::Initial(90.0)).groupable().holds(Holds::Function),
        Column::read(LOCATION.0, en!("cables.editor.location"), Width::Initial(100.0)).groupable().holds(Holds::Location),
        Column::read(MANUFACTURER.0, FieldId::PartMaker.label(), Width::Initial(100.0)).groupable().holds(Holds::Manufacturer),
        Column::read(PART.0, FieldId::ManufacturerPartNo.label(), Width::Initial(150.0)).groupable().holds(Holds::PartNo),
        Column::set(SIZE.0, en!("inspector.datasheet.size"), Width::Initial(150.0)).off_until_ticked(),
        Column::choice(MOUNTING.0, en!("power.detail.mounting"), Width::Initial(100.0), MOUNTINGS).groupable().off_until_ticked(),
        Column::read(QTY.0, FieldId::PartQuantity.label(), Width::Initial(56.0)).align(ecad_widgets::table::Align::Right).holds(Holds::Quantity),
        Column::read(PARTS.0, en!("devices.detail.parts"), Width::Initial(56.0)).align(ecad_widgets::table::Align::Right).off_until_ticked(),
        Column::read(INCLUDE.0, en!("workspace.detail.include_in_bom"), Width::Initial(120.0)),
        Column::read(RATING.0, en!("devices.rating"), Width::Initial(120.0)).align(ecad_widgets::table::Align::Right),
        Column::read(DRAWN.0, en!("devices.list.current_drawn"), Width::Initial(150.0)).align(ecad_widgets::table::Align::Right),
        Column::read(HEAT_LOSS.0, en!("power.heat_loss"), Width::Initial(80.0)).align(ecad_widgets::table::Align::Right),
        Column::read(SYMBOL.0, en!("devices.list.symbol_name"), Width::Initial(160.0)).groupable().off_until_ticked(),
        crate::checks::column::column(),
        Column::read(PAGES.0, en!("library.browser.symbols"), Width::Initial(130.0)).holds(Holds::Page),
        Column::read(PANEL.0, en!("shell.ribbon.on_panel"), Width::Remainder).groupable().holds(Holds::Page),
        Column::read(DATASHEET.0, en!("wires.rating.datasheet"), Width::Initial(220.0)).off_until_ticked(),
        Column::read(LINK.0, en!("shell.web.link"), Width::Initial(220.0)).off_until_ticked(),
    ];
    let mut cols = crate::reports::report::named_columns(cols, &FIELDS, names);
    let fields = fields_in(names);
    cols.extend(shown_fields(names).filter_map(|(col, of, n)| {
        let name = names.get(&n.field(of)?)?.clone();
        // A list where any type of device has one there.
        let picks = |of: &Object| fields.get(&(col, *of)).and_then(|n| n.field(*of)).is_some_and(|f| lists.contains_key(&f));
        Some(user_column(u16::try_from(user_at(col)?).ok()?, name, Some(FIELDS_OF.iter().any(picks))))
    }));
    cols
}

/// The columns that show a field a project may rename.
const FIELDS: [(ColumnId, FieldId); 5] = [
    (DESCRIPTION, FieldId::DeviceDescription),
    (FUNCTION, FieldId::DeviceFunction),
    (LOCATION, FieldId::DeviceLocation),
    (MANUFACTURER, FieldId::PartMaker),
    (PART, FieldId::ManufacturerPartNo),
];

/// What the Main part column says of a device with no part.
pub(crate) const NO_PARTS: &str = "No parts yet";
/// What Symbols says of a device on no page.
pub const NOT_YET: &str = "not yet";

/// One device's row: its list entry and its location as shown.
#[derive(Debug, Clone, PartialEq)]
pub struct DeviceRow {
    /// The columns that do not apply to a device of its type.
    not_applicable: Vec<DeviceColumn>,
    /// Its user fields, those of its type.
    pub user: ecad_model::UserValues,
    /// The type whose user fields it has.
    fields_of: Object,
    pub entry: DeviceEntry,
    /// What it is (`Switching`); `None` for a device of no type.
    pub device_type: Option<&'static str>,
    /// `+CP1`, `+CP1 (from box on 105)`, `?`.
    pub location: String,
    /// The entries from the top of the project's locations, and of its functions, down to its own: each one's key and full
    /// designation. Empty when unset or the key has no entry.
    pub location_path: Vec<(String, String)>,
    pub function_path: Vec<(String, String)>,
    /// Its part set's lines (`ecad_electrical::reports::bom::part_set`).
    pub parts: usize,
    /// Whether the BOM lists its main part.
    pub on_bom: bool,
    /// Its datasheet's heat loss, watts.
    pub heat_loss: Option<f64>,
    /// The current it draws, as Project ▸ Power has it.
    pub drawn: Drawn,
    /// What it is rated or set at.
    pub rated: Vec<RatedAt>,
    /// The web addresses of its main part.
    pub web: crate::shell::web::Addresses,
    pub panel: InPanel,
    /// The page of its place on the panel; empty where it has none.
    pub panel_page: String,
    /// How many of its main part it has, and whether in metres; `None` for a device that is only the name of others, and for a
    /// strip, whose parts are its terminals.
    pub qty: Option<(f64, bool)>,
    /// Its own size as it is typed (`45x90x75`); empty when it has none.
    pub size: String,
    pub mounting: Option<Mounting>,
}

impl DeviceRow {
    /// Whether nothing is known in column `col`, one of those that some devices do not have.
    fn is_blank(&self, col: ColumnId) -> bool {
        let e = &self.entry;
        let none = |i: usize| e.properties.get(i).cloned().flatten().is_none_or(|p| p.trim().is_empty());
        match col {
            MANUFACTURER => none(2),
            PART => none(3),
            SYMBOL => e.symbols.is_empty() && e.given_symbol.is_none(),
            QTY => self.qty.is_none(),
            PAGES => e.symbols.is_empty(),
            RATING => self.rated.is_empty(),
            HEAT_LOSS => self.heat_loss.is_none(),
            DATASHEET | LINK => self.web[usize::from(col == LINK)].is_none(),
            _ => false,
        }
    }

    /// Where its symbols are on the pages, in order.
    fn places(&self) -> Vec<&str> {
        self.entry.symbols.iter().filter(|s| s.page_type != SymbolPage::Panel).map(|s| s.place.as_str()).collect()
    }

    /// Its symbols on the pages; those on the panel where it has no other.
    pub fn symbols(&self) -> Vec<ecad_model::RepresentationId> {
        let of = |panel: bool| self.entry.symbols.iter().filter(|s| (s.page_type == SymbolPage::Panel) == panel).map(|s| s.rep).collect::<Vec<_>>();
        Some(of(false)).filter(|v| !v.is_empty()).unwrap_or_else(|| of(true))
    }

    /// Whether `tag`, a whole location or function (`+CP1`, `=PUMP`), is the device's or one above it.
    pub(crate) fn is_in(&self, tag: &str) -> bool {
        self.location_path.iter().chain(&self.function_path).any(|(_, c)| c.eq_ignore_ascii_case(tag.trim()))
    }
}

/// The devices as a table source, in the Devices list's order.
#[derive(Debug)]
pub struct DevicesSource {
    cols: Vec<Column>,
    /// The user field each type of device shows in a column.
    fields: HashMap<(ColumnId, Object), UserFieldNo>,
    /// What one with a list offers.
    lists: Lists,
    keys: Vec<DeviceId>,
    rows: HashMap<DeviceId, DeviceRow>,
    /// The search matches as the Devices filter does (`k1` finds `-K01`).
    pub search: bool,
    /// What the menu of a PLC node or slot offers, here and in the Device browser.
    pub offered: crate::plc::menu::Offered,
    checks: crate::checks::column::RowChecks,
}

impl crate::checks::column::Checked for DevicesSource {
    crate::checks::column::kept!();
    fn about(&self, key: DeviceId) -> Vec<About> {
        vec![About::Device(key)]
    }
}

impl Default for DevicesSource {
    fn default() -> Self {
        Self {
            cols: columns(&Default::default(), &Default::default()),
            fields: HashMap::new(),
            lists: Lists::new(),
            keys: Vec::new(),
            rows: HashMap::new(),
            search: true,
            offered: Default::default(),
            checks: Default::default(),
        }
    }
}

fn location(doc: &ecad_model::Document, c: DeviceId, cache: &mut ecad_electrical::locations::BoxCache) -> String {
    ecad_electrical::locations::resolve_with(doc, c, cache).shown(doc)
}

/// The groups that a list's group `text` is in: a location or function (`place`) is in those above it.
pub(crate) fn groups_of(place: bool, text: &str) -> Vec<String> {
    if place { designations::levels(text).into_iter().map(str::to_string).collect() } else { vec![text.to_string()] }
}

/// The entries down to the one that `l`, a resolved value of aspect `a`, names.
fn path_of(doc: &ecad_model::Document, a: Aspect, l: ecad_electrical::locations::Located) -> Vec<(String, String)> {
    l.key.map(|k| designations::path_of(doc, a, &k)).unwrap_or_default()
}

/// The page of `e`'s place on the panel: its footprint's, or that of the enclosure it is a laid busbar of.
fn panel_page(doc: &ecad_model::Document, e: &DeviceEntry) -> String {
    let mut places: Vec<String> = e.symbols.iter().filter(|s| s.page_type == SymbolPage::Panel).map(|s| s.place.clone()).collect();
    places.dedup();
    if places.is_empty() {
        let page = crate::workspace::rows::page_on_panel(doc, e.id);
        let number = |p| ecad_model::document::book::page_number(doc, p);
        places.extend(page.map(|p| ecad_model::connectivity::derive::page_place(doc.settings().reference_style(), &number(p))));
    }
    places.join(", ")
}

/// What device `c` draws: from `loads`, the kept currents of Power, or read alone until they are kept.
fn drawn(doc: &ecad_model::Document, loads: Option<&NetLoads>, c: DeviceId) -> Drawn {
    loads.map_or_else(|| budget::drawn_alone(doc, c), |l| l.drawn_by(doc, c))
}

fn row(doc: &ecad_model::Document, loads: Option<&NetLoads>, e: &DeviceEntry, cache: &mut ecad_electrical::locations::BoxCache) -> DeviceRow {
    // A part set lists the main part first; a device with only a main part has that one line.
    let set = ecad_electrical::reports::bom::part_set(doc, e.id).len();
    let main = e.properties.get(3).is_some_and(|p| p.as_deref().is_some_and(|p| !p.trim().is_empty()));
    let device = doc.devices().get(&e.id);
    // Placed when it has a footprint or is a laid busbar; to place when its enclosure is waiting for it.
    let panel = if ecad_electrical::panel::is_placed(doc, e.id) {
        InPanel::Placed
    } else if ecad_electrical::panel::is_to_place(doc, e.id) {
        InPanel::ToPlace
    } else if device.is_some_and(|d| d.device_type.is_collection() || d.datasheet.mounting == Some(Mounting::Elsewhere))
        || ecad_electrical::locations::location_id(doc, e.id).is_some()
    {
        InPanel::NoPanel
    } else {
        InPanel::NotKnown
    };
    let not_applicable = device.map(|d| DeviceColumn::ALL.iter().copied().filter(|c| !applies(*c, &d.device_type)).collect());
    DeviceRow {
        not_applicable: not_applicable.unwrap_or_default(),
        entry: e.clone(),
        device_type: doc
            .devices()
            .get(&e.id)
            .map(|d| d.device_type.group())
            .filter(|g| *g != ecad_model::objects::devices::DeviceGroup::General)
            .map(|g| g.label()),
        location: location(doc, e.id, cache),
        location_path: path_of(doc, Aspect::Location, ecad_electrical::locations::resolve(doc, e.id)),
        function_path: path_of(doc, Aspect::Function, ecad_electrical::locations::resolve_function(doc, e.id)),
        parts: if set > 0 { set } else { usize::from(main) },
        on_bom: doc.devices().get(&e.id).is_none_or(|d| d.main.as_deref().and_then(|m| m.on_bom) != Some(ecad_model::objects::parts::OnBom::LeftOut)),
        heat_loss: doc.devices().get(&e.id).and_then(|d| d.datasheet.power.heat_loss).map(|w| w.0),
        drawn: drawn(doc, loads, e.id),
        user: device.map(|d| d.user.clone()).unwrap_or_default(),
        fields_of: device.map_or(Object::Device, |d| ecad_model::objects::user::object_of(&d.device_type)),
        rated: rated_at(doc, e.id),
        web: ecad_electrical::reports::bom::web_addresses(doc, e.id),
        panel,
        panel_page: if panel == InPanel::Placed { panel_page(doc, e) } else { String::new() },
        qty: device.filter(|d| !d.device_type.is_collection()).filter(|_| ecad_electrical::terminal_strips::strip_of(doc, e.id).is_none()).map(|d| {
            let main = d.main.as_deref();
            let metres = main.is_some_and(|m| m.counted_in() == ecad_model::objects::loose_part::ItemUnit::Metres);
            (main.map_or(1.0, |m| m.count().0 as f64 / 1000.0), metres)
        }),
        size: doc.devices().get(&e.id).and_then(|d| d.datasheet.size).map(|z| z.typed()).unwrap_or_default(),
        mounting: doc.devices().get(&e.id).and_then(|d| d.datasheet.mounting),
    }
}

/// `curve B, 16 A`; `2 A; 4 A`: each rating with its curve or trip class in the interface's language.
fn rated_text(rated: &[RatedAt]) -> String {
    let part = |(word, text): &(&'static str, String)| match (*word, text.rsplit_once(' ')) {
        ("curve", Some((_, curve))) => tr!("devices.list.trip_curve", curve = curve.to_string()),
        ("trip_class", Some((_, class))) => tr!("devices.list.trip_class", class = class.to_string()),
        _ => text.clone(),
    };
    rated.iter().map(|r| r.parts.iter().map(part).collect::<Vec<_>>().join(", ")).collect::<Vec<_>>().join("; ")
}

/// The cell of a current drawn: one worked out from other values says so, and one not known is blank with a tip that says why.
fn drawn_cell(d: &Drawn) -> Cell {
    let (amps, from) = match d {
        Drawn::NoLoad => return Cell::NotApplicable,
        Drawn::NotKnown(_) => return Cell::Empty,
        Drawn::Current { amps, from } => (amps, from),
    };
    if !from.is_worked_out() {
        return Cell::Number(*amps, "A");
    }
    let shown = Cell::Number(*amps, "A").text(&Default::default()).into_owned();
    Cell::Quantity { value: *amps, text: tr!("devices.list.worked_out", amps = shown) }
}

/// Where a current drawn comes from, or why it is not known; `None` when it is typed or there is none to know.
fn drawn_tip(d: &Drawn) -> Option<String> {
    let n = |v: f64| ecad_model::geometry::units::number_text(v, "");
    Some(match d {
        Drawn::NoLoad => return None,
        Drawn::Current { from, .. } => match from {
            CurrentFrom::Power { watts, volts } | CurrentFrom::Coil { watts, volts } => {
                tr!("devices.list.worked_out_from_power", watts = n(*watts), volts = n(*volts))
            }
            CurrentFrom::Motor { watts, volts } => tr!("devices.list.worked_out_from_shaft", watts = n(*watts), volts = n(*volts)),
            CurrentFrom::SupplyInput { share } => tr!("devices.list.worked_out_from_input", percent = n((share * 100.0).round())),
            CurrentFrom::Backplane => tr!("devices.list.from_the_backplane").into(),
            CurrentFrom::Typed | CurrentFrom::Datasheet | CurrentFrom::Branch | CurrentFrom::MotorNoCurrent | CurrentFrom::NoData => return None,
        },
        Drawn::NotKnown(NotKnown::MotorCurrent) => tr!("devices.list.no_motor_current").into(),
        Drawn::NotKnown(NotKnown::Voltage) => tr!("devices.list.no_voltage").into(),
        Drawn::NotKnown(NotKnown::Input) => tr!("devices.list.no_input_current").into(),
        Drawn::NotKnown(NotKnown::Nothing) => tr!("devices.list.no_current").into(),
    })
}

impl DevicesSource {
    /// What row `d` offers as a PLC node or slot: nothing for any other device.
    pub(crate) fn plc_items(&self, d: DeviceId) -> &'static [crate::plc::menu::PlcDo] {
        if self.rows.get(&d).is_some_and(|r| r.entry.is_plc()) { &crate::plc::menu::PlcDo::ALL } else { &[] }
    }

    pub fn row(&self, c: DeviceId) -> Option<&DeviceRow> {
        self.rows.get(&c)
    }

    /// Head the columns by the names the project gives their fields.
    pub(crate) fn name_columns(&mut self, names: &crate::reports::report::Names, lists: Lists) {
        self.cols = columns(names, &lists);
        self.fields = fields_in(names);
        self.lists = lists;
    }

    /// The user field that row `r` shows in column `col`: none where its type has none of that name.
    fn field_in(&self, r: &DeviceRow, col: ColumnId) -> Option<UserFieldNo> {
        self.fields.get(&(col, r.fields_of)).copied()
    }

    /// The property that column `col` writes of device `c`.
    pub(crate) fn property(&self, c: DeviceId, col: ColumnId) -> Option<&'static str> {
        property(col).or_else(|| self.field_in(self.rows.get(&c)?, col).map(ecad_electrical::user_fields::key))
    }

    /// Whether `c` is a row.
    pub fn contains_key(&self, c: DeviceId) -> bool {
        self.rows.contains_key(&c)
    }

    /// Read every row from `entries` (the whole list: first show, rebuild).
    pub fn build(&mut self, doc: &ecad_model::Document, loads: Option<&NetLoads>, entries: &[DeviceEntry]) {
        let mut cache = ecad_electrical::locations::BoxCache::default();
        self.keys = entries.iter().map(|e| e.id).collect();
        self.checks.copied();
        self.rows = entries.iter().map(|e| (e.id, row(doc, loads, e, &mut cache))).collect();
    }

    /// Re-read the rows of `touched` from `entries` (added, changed or removed), and the order.
    pub fn patch(&mut self, doc: &ecad_model::Document, loads: Option<&NetLoads>, entries: &[DeviceEntry], touched: &BTreeSet<DeviceId>) {
        let mut cache = ecad_electrical::locations::BoxCache::default();
        for c in touched {
            match entries.iter().find(|e| e.id == *c) {
                Some(e) => {
                    self.rows.insert(*c, row(doc, loads, e, &mut cache));
                }
                None => {
                    self.rows.remove(c);
                }
            }
        }
        if !touched.is_empty() {
            self.keys = entries.iter().map(|e| e.id).collect();
            self.checks.copied();
        }
    }

    /// Read again what `devices` draw, and nothing else of their rows.
    pub fn redraw(&mut self, doc: &ecad_model::Document, loads: &NetLoads, devices: &BTreeSet<DeviceId>) {
        for c in devices {
            if let Some(r) = self.rows.get_mut(c) {
                r.drawn = drawn(doc, Some(loads), *c);
            }
        }
    }
}

impl TableSource for DevicesSource {
    type Key = DeviceId;

    fn columns(&self) -> &[Column] {
        &self.cols
    }

    fn keys(&self) -> &[DeviceId] {
        &self.keys
    }

    fn contains(&self, key: DeviceId) -> bool {
        self.rows.contains_key(&key)
    }

    fn cell(&self, key: DeviceId, col: ColumnId) -> Cell {
        let Some(r) = self.rows.get(&key) else { return Cell::Empty };
        let e = &r.entry;
        if report_column(col).is_some_and(|c| r.not_applicable.contains(&c)) && r.is_blank(col) {
            return Cell::NotApplicable;
        }
        let prop = |i: usize| e.properties.get(i).cloned().flatten().unwrap_or_default();
        match col {
            TAG => match e.shown() {
                // Named by another device: renamed there, or in **Name there**.
                Some(t) if e.named_in.is_some() => Cell::read(t),
                Some(t) if e.tag_state.is_provisional() => Cell::Provisional(t),
                Some(t) => Cell::Input(t),
                None => Cell::Input(String::new()),
            },
            DESCRIPTION => Cell::Input(prop(1)),
            crate::checks::column::CHECKS => self.checks_cell(key),
            _ if user_at(col).is_some() => match self.field_in(r, col) {
                Some(n) => Cell::Input(ecad_electrical::user_fields::text(&r.user, n)),
                None => Cell::read(String::new()),
            },
            FUNCTION => Cell::read(prop(5)),
            LOCATION => Cell::read(r.location.clone()),
            // On no page yet: the symbol it will be drawn with, when it has one.
            SYMBOL if e.symbols.is_empty() => Cell::read(e.given_symbol.clone().unwrap_or_default()),
            SYMBOL => {
                let mut names: Vec<&str> = Vec::new();
                for s in &e.symbols {
                    if !names.contains(&s.name.as_str()) {
                        names.push(&s.name);
                    }
                }
                // A copy whose project symbol has a newer version.
                if e.symbols.iter().any(|s| s.update) {
                    return Cell::Badge(tr!("devices.list.names_update_available", names = names.join(", ").to_string()), Tone::Provisional);
                }
                Cell::read(names.join(", "))
            }
            PAGES => match r.places() {
                places if places.is_empty() => Cell::read(crate::text::label(NOT_YET)),
                places => Cell::Read { text: places.join(", "), go: true },
            },
            QTY => r.qty.map_or(Cell::NotApplicable, |(n, metres)| Cell::Number(n, if metres { "m" } else { "" })),
            // The main part's manufacturer and supplier part number; a device with no part says so quietly.
            MANUFACTURER => Cell::read(prop(2)),
            INCLUDE => Cell::Check(r.on_bom),
            PART => {
                let part = prop(3);
                if part.is_empty() { Cell::Badge(crate::text::label(NO_PARTS).into(), Tone::Neutral) } else { Cell::read(part) }
            }
            PARTS => Cell::Number(r.parts as f64, ""),
            DATASHEET | LINK => Cell::read(r.web[usize::from(col == LINK)].as_ref().map(ToString::to_string).unwrap_or_default()),
            HEAT_LOSS => r.heat_loss.map_or(Cell::Empty, |w| Cell::Number(w, "W")),
            SIZE => Cell::Input(r.size.clone()),
            MOUNTING => Cell::Input(r.mounting.map(|m| m.word().to_string()).unwrap_or_default()),
            RATING if r.rated.is_empty() => Cell::Empty,
            RATING => match r.rated.iter().filter_map(|x| x.amps).max_by(f64::total_cmp) {
                Some(value) => Cell::Quantity { value, text: rated_text(&r.rated) },
                // Rated by its power, curve or class, with no current.
                None => Cell::read(rated_text(&r.rated)),
            },
            DRAWN => drawn_cell(&r.drawn),
            PANEL => match r.panel {
                InPanel::Placed if r.panel_page.is_empty() => Cell::read(tr!("power.list.placed")),
                InPanel::Placed => Cell::Read { text: r.panel_page.clone(), go: true },
                InPanel::ToPlace => Cell::Badge(tr!("devices.list.to_place").into(), Tone::Warning),
                InPanel::NoPanel => Cell::NotApplicable,
                InPanel::NotKnown => Cell::Empty,
            },
            STATE => {
                if e.tag_state.is_provisional() {
                    Cell::Badge(crate::text::label(PROVISIONAL).into(), Tone::Provisional)
                } else if e.is_unplaced() {
                    Cell::Badge(crate::text::label(NOT_PLACED).into(), Tone::Warning)
                } else if e.tag_state == ecad_model::naming::tag::TagState::Fixed {
                    Cell::Badge(tr!("devices.list.fixed").into(), Tone::Neutral)
                } else {
                    Cell::Empty
                }
            }
            _ => Cell::Empty,
        }
    }

    /// A user field's list; where the device's own field of that name has none, the value is typed.
    fn picks(&self, key: DeviceId, col: ColumnId) -> ecad_widgets::pick::PickList {
        let Some((r, n)) = self.rows.get(&key).and_then(|r| Some((r, self.field_in(r, col)?))) else { return Default::default() };
        let list = n.field(r.fields_of).and_then(|f| self.lists.get(&f)).cloned();
        list.unwrap_or_else(|| crate::workspace::user_fields::typed(ecad_electrical::user_fields::text(&r.user, n)))
    }

    fn has_row_menu(&self) -> bool {
        true
    }

    fn row_menu(&self, key: DeviceId) -> Vec<ecad_widgets::table::MenuItem> {
        let own = self.plc_items(key).iter().map(|what| ecad_widgets::table::MenuItem {
            label: what.label().to_string(),
            greyed: self.offered.can(key, *what).err().map(str::to_string),
            key: None,
        });
        own.chain(crate::shell::web::menu(self.rows.get(&key).map(|r| &r.web))).collect()
    }

    fn tip(&self, key: DeviceId, col: ColumnId) -> Option<String> {
        (col == DRAWN).then(|| self.rows.get(&key).and_then(|r| drawn_tip(&r.drawn))).flatten()
    }

    fn row_label(&self, key: DeviceId, _: &ecad_widgets::table::Words) -> String {
        self.rows.get(&key).map(|r| crate::devices::panel::device_label(&r.entry)).unwrap_or_default()
    }

    fn chips(&self) -> &[&'static str] {
        // Names the table translates where it draws them.
        const CHIPS: &[&str] = &[PROVISIONAL, NOT_PLACED, NO_PART, NOT_IN_PANEL];
        CHIPS
    }

    fn chip(&self, key: DeviceId, chip: usize) -> bool {
        let Some(r) = self.rows.get(&key) else { return false };
        let e = &r.entry;
        match chip {
            0 => e.tag_state.is_provisional(),
            1 => e.is_unplaced(),
            2 => !e.is_collection && e.properties.get(3).cloned().flatten().is_none_or(|p| p.trim().is_empty()),
            3 => r.panel == InPanel::ToPlace,
            _ => true,
        }
    }

    fn group_levels(&self, col: ColumnId, group: &str) -> Vec<String> {
        groups_of(col == LOCATION || col == FUNCTION, group)
    }

    fn matches(&self, key: DeviceId, query: &str) -> Option<bool> {
        if !self.search {
            return None;
        }
        let q = query.trim();
        let close = |t: &str| t.to_lowercase().replace(' ', "");
        // A user field nobody sees finds nothing.
        let shown = |r: &DeviceRow| {
            self.cols.iter().filter_map(|c| r.user.get(&self.field_in(r, c.id)?)).any(|v| v.to_lowercase().contains(&q.to_lowercase()))
        };
        let user = |r: &DeviceRow| !r.user.is_empty() && shown(r);
        let rated = |r: &DeviceRow| close(&rated_text(&r.rated)).contains(&close(q));
        Some(
            self.rows.get(&key).is_some_and(|r| ecad_electrical::devices::device_list::matches(&r.entry, query) || r.is_in(q) || rated(r) || user(r)),
        )
    }
}

/// What the device feed says changed for the Devices table since change `since`: `All` when it
/// cannot say (rolled over) or when every row may differ (pages, settings). A location box is a
/// drawing aid: no row reads it (a device's location is its own).
pub fn changes(p: &ecad_engine::Project, since: Option<u64>) -> (Changed<DeviceId>, BTreeSet<DeviceId>) {
    let Some(t) = since.and_then(|n| p.device_changes_since(n)) else { return (Changed::All, BTreeSet::new()) };
    if t.pages || t.settings {
        return (Changed::All, BTreeSet::new());
    }
    if t.devices.is_empty() {
        return (Changed::Nothing, BTreeSet::new());
    }
    (Changed::Keys(t.devices.iter().copied().collect()), t.devices)
}
