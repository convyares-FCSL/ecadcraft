//! Wiring ▸ Wire types: the project's wire types as one table, the sizes of the one picked under it, and the colours the
//! picked size is sold in under those, each with its part numbers. The size holds every figure; a colour is ticked in its
//! size, and says nothing else of the wire. Each cell writes at once, one undo step each: a type's by `setstyle`, a size's
//! and a colour's by `wiresize`. A refusal shows under its cell. The ISO and the US series are offered, and any other size is
//! typed. The rest of a type (how its wires are drawn, their labels, the levels its values come from) is in Properties.
//!
//! **Update map:** the types are read again when the project has changed while the tab is shown, in one pass over its wires, and
//! the metres of its wires when the report models were worked out again.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use ecad_electrical::CmdError;
use ecad_electrical::reports::bom::Qty;
use ecad_electrical::reports::kept::ReportModels;
use ecad_electrical::reports::wire_types::WireTypeRow;
use ecad_electrical::styles::wire::{AWG_SERIES, CATALOGUE, ISO_SERIES, WireDraws, size_lines};
use ecad_model::objects::styles::wire::{RouteLabelForm, RouteLabels};
use ecad_model::objects::styles::wire_sizes::{SizeColour, SizeLine};
use ecad_model::objects::wire::{Colours, WireSize};
use ecad_model::registry::{self, Kind};
use ecad_model::{Document, StyleRef, Word as _};
use ecad_text_macros::{en, tr};
use ecad_widgets::control::{Select, TextEntry};
use ecad_widgets::pick::{Own, PickItem, PickList, PickSelect, Picked};
use ecad_widgets::prim::{self, Segmented, Tone};
use ecad_widgets::table::{Cell, Changed, Column, ColumnId, Holds, Swatch, Table, TableEvent, TableSource, Width};
use ecad_widgets::tokens::{size, space};
use eframe::egui;
use serde_json::{Value, json};

use super::style_catalogues::{self as sc, DetailState};
use crate::commands::ribbon::{TableExport, WireTypeRun};
use crate::shell::app::App;
use crate::shell::ribbon::Greyed;
use crate::wires::colour;

/// The stable ids (author ids) tests and the control channel find controls by.
pub const TYPES: &str = "ecad.wiretypes.types";
pub const SIZES: &str = "ecad.wiretypes.sizes";
pub const COLOURS: &str = "ecad.wiretypes.colours";
pub const SERIES: &str = "ecad.wiretypes.series";
/// The box the next size is picked or typed in.
pub const ADD_SIZE: &str = "ecad.wiretypes.add_size";
/// The entry of a new type's name, and of the type that takes a deleted one's place.
pub const NEW_NAME: &str = "ecad.wiretypes.new";
pub const REPLACE_WITH: &str = "ecad.wiretypes.replace_with";
pub const DELETE: &str = "ecad.wiretypes.delete";
/// Properties' scroll.
pub(crate) const DETAIL: &str = "ecad.wiretypes.detail";

pub const NAME: ColumnId = ColumnId(0);
/// The first of [`TYPE_FIELDS`]; the rest follow it.
const FIRST_FIELD: u16 = 1;
/// How many wires are of the type.
const USED: ColumnId = ColumnId(50);

/// The fields of a type the table has, by key.
const TYPE_FIELDS: [&str; 9] =
    ["insulation", "max_temperature", "rated_voltage", "conductor_class", "manufacturer", "supplier", "amps_are", "rated_at", "datasheet"];

pub const SIZE: ColumnId = ColumnId(0);
/// The usual colours as ticks, and any other the size has.
pub const TICKS: ColumnId = ColumnId(1);
/// Another colour, picked or mixed.
pub const OTHER: ColumnId = ColumnId(2);
pub const OUTSIDE: ColumnId = ColumnId(3);
pub const WEIGHT: ColumnId = ColumnId(4);
pub const COPPER: ColumnId = ColumnId(5);
pub const AMPS: ColumnId = ColumnId(6);
pub const RESISTANCE: ColumnId = ColumnId(7);
pub const PART_NO: ColumnId = ColumnId(8);
pub const DATASHEET: ColumnId = ColumnId(9);
pub const WIRES: ColumnId = ColumnId(10);
/// The metres of its wires: as typed on them, and as the BOM counts them.
pub const RUN_LENGTH: ColumnId = ColumnId(12);
pub const ESTIMATE: ColumnId = ColumnId(13);
/// The part number of the ferrule for its ends.
pub const FERRULE: ColumnId = ColumnId(11);
/// The sizes of wire that ferrule takes.
pub const FERRULE_TAKES: ColumnId = ColumnId(14);

pub const COLOUR: ColumnId = ColumnId(0);
pub const COLOUR_PART_NO: ColumnId = ColumnId(1);
pub const COLOUR_SUPPLIER_NO: ColumnId = ColumnId(2);

/// What stands for the colour in a part number typed for every colour of a size.
const ANY_COLOUR: char = '*';

/// The rows of the types table shown before it scrolls, and of the colours.
const TYPES_ROWS: usize = 6;
const COLOUR_ROWS: usize = 5;
/// A table's rows, its heading and the line under them: less, and it is cut into pages.
fn height_of(rows: usize) -> f32 {
    (rows as f32 + 2.0) * size::ROW_TABLE
}

/// One wire type, as the document has it.
#[derive(Debug, Clone, PartialEq)]
pub struct TypeRow {
    pub id: StyleRef,
    pub name: String,
    /// The text of each field, by its key.
    values: BTreeMap<&'static str, String>,
    pub sizes: Vec<SizeLine>,
    /// How many wires are of it, and of each size of it.
    pub wires: usize,
    by_size: BTreeMap<String, usize>,
}

impl TypeRow {
    fn value(&self, key: &str) -> &str {
        self.values.get(key).map_or("", String::as_str)
    }
}

/// Every wire type of `doc`, with how many wires are of it: one pass over the wires.
fn read(doc: &Document) -> Vec<TypeRow> {
    let mut of: BTreeMap<StyleRef, (usize, BTreeMap<String, usize>)> = BTreeMap::new();
    let draws = WireDraws::new(doc);
    for w in doc.wires().keys() {
        let Some(id) = draws.wire_type(doc, *w).0 else { continue };
        let n = of.entry(id).or_default();
        n.0 += 1;
        if let Some((size, _)) = draws.draw(doc, *w).cross_section {
            *n.1.entry(size.to_string()).or_default() += 1;
        }
    }
    let row = |r: registry::styles::Row| {
        let value = |key: &'static str| {
            let f = CATALOGUE.field(key)?;
            Some((key, registry::styles::field(doc, &CATALOGUE, &r.id, f, None).text()))
        };
        let (wires, by_size) = of.remove(&r.id).unwrap_or_default();
        TypeRow {
            values: TYPE_FIELDS.iter().filter_map(|k| value(k)).collect(),
            sizes: size_lines(doc, &r.id),
            name: r.name,
            id: r.id,
            wires,
            by_size,
        }
    };
    registry::styles::rows(doc, &CATALOGUE).into_iter().map(row).collect()
}

/// A field's stored word as a person reads it.
pub(super) fn word_shown(key: &str, word: &str) -> String {
    use super::potential_wire::{form_words, label_words};
    match (key, word) {
        ("line_colour", "ink") => tr!("settings.potential_wire.black").into(),
        ("line_colour", "wire") => tr!("settings.potential_wire.the_wires_colour").into(),
        ("line_type", w) => super::potentials::line_words(w).into(),
        ("label_rule", w) => RouteLabels::parse(w).map(label_words).unwrap_or_default().into(),
        ("label_form", w) => RouteLabelForm::parse(w).map(form_words).unwrap_or_default().into(),
        ("material", "cu") => tr!("lists.field.copper").into(),
        ("insulation", "rubber") => tr!("settings.wire_types.rubber").into(),
        ("insulation", "silicone") => tr!("settings.wire_types.silicone").into(),
        // The others are the materials' own short names: PVC, XLPE.
        ("insulation", w) => w.to_uppercase(),
        ("amps_are", "continuous") => tr!("settings.wire_types.continuous").into(),
        ("amps_are", "peak") => tr!("settings.wire_types.peak").into(),
        (_, w) => w.into(),
    }
}

/// The words `key` is one of; none for a field that is typed.
pub(super) fn words_of(key: &str) -> Option<&'static [&'static str]> {
    match CATALOGUE.field(key)?.kind {
        Kind::Choice(w) => Some(w),
        _ => None,
    }
}

/// The types.
#[derive(Debug, Default)]
pub struct TypesSource {
    cols: Vec<Column>,
    keys: Vec<usize>,
    pub rows: Vec<TypeRow>,
    writable: bool,
}

impl TypesSource {
    fn new() -> Self {
        let mut cols = vec![Column::set(NAME.0, en!("settings.potentials.wire_type"), Width::Initial(170.0)).holds(Holds::Item)];
        for (i, key) in TYPE_FIELDS.iter().enumerate() {
            let Some(f) = CATALOGUE.field(key) else { continue };
            let id = FIRST_FIELD.saturating_add(u16::try_from(i).unwrap_or(u16::MAX));
            let holds = match *key {
                "manufacturer" => Holds::Manufacturer,
                "supplier" => Holds::Supplier,
                _ => Holds::Own,
            };
            let (title, width) = match *key {
                "max_temperature" => (en!("settings.wire_types.up_to_c"), 80.0),
                "rated_at" => (en!("settings.wire_types.amps_at_c"), 90.0),
                "datasheet" => (f.label, 130.0),
                _ => (f.label, 120.0),
            };
            cols.push(match words_of(key) {
                Some(_) => Column::pick(id, title, Width::Initial(width)).holds(holds),
                None => Column::set(id, title, Width::Initial(width)).holds(holds),
            });
        }
        cols.push(Column::read(USED.0, en!("devices.renumber_dialog.wires"), Width::Initial(90.0)));
        Self { cols, ..Self::default() }
    }

    fn key(col: ColumnId) -> Option<&'static str> {
        TYPE_FIELDS.get(usize::from(col.0.checked_sub(FIRST_FIELD)?)).copied()
    }
}

impl TableSource for TypesSource {
    type Key = usize;
    fn columns(&self) -> &[Column] {
        &self.cols
    }
    fn keys(&self) -> &[usize] {
        &self.keys
    }
    fn cell(&self, k: usize, col: ColumnId) -> Cell {
        let Some(r) = self.rows.get(k) else { return Cell::Empty };
        let typed = |text: String| if self.writable { Cell::Input(text) } else { Cell::read(text) };
        match col {
            // The built-in type keeps its name.
            NAME if r.id.is_builtin() => Cell::Text(r.name.clone()),
            NAME => typed(r.name.clone()),
            USED => Cell::Number(r.wires as f64, ""),
            _ => match Self::key(col) {
                Some(key) if words_of(key).is_some() => typed(word_shown(key, r.value(key))),
                Some(key) => typed(r.value(key).to_string()),
                None => Cell::Empty,
            },
        }
    }
    fn is_picked_here(&self, _: usize, _: ColumnId) -> bool {
        self.writable
    }
    fn picks(&self, _: usize, col: ColumnId) -> PickList {
        let Some(key) = Self::key(col) else { return PickList::default() };
        let words = words_of(key).unwrap_or_default().iter();
        let none = PickItem { text: tr!("cables.editor.none").into(), ..PickItem::default() };
        let items = words.map(|w| PickItem { text: word_shown(key, w), value: (*w).into(), ..PickItem::default() });
        PickList { items: std::iter::once(none).chain(items).collect(), ..PickList::default() }
    }
}

/// The colours a size may be ticked in: the usual ones, then any other it has.
fn offered(line: &SizeLine) -> Vec<Colours> {
    let mut all = colour::usual();
    all.extend(line.colours.iter().map(|c| c.colours.clone()).filter(|c| !colour::usual().contains(c)));
    all
}

/// What a size's part number cell says: one number, or one with `*` where each colour's code stands. `Err`: how many
/// numbers there are that differ in more than the colour.
fn part_no(line: &SizeLine) -> Result<String, usize> {
    let numbered: Vec<(String, String)> =
        line.colours.iter().filter_map(|c| Some((c.colours.to_string(), c.manufacturer_part_no.as_ref()?.to_string()))).collect();
    let [(code, number), rest @ ..] = numbered.as_slice() else { return Ok(String::new()) };
    if rest.is_empty() && line.colours.len() == 1 {
        return Ok(number.clone());
    }
    let any = number.replacen(code.as_str(), &ANY_COLOUR.to_string(), 1);
    let same = any.contains(ANY_COLOUR) && numbered.len() == line.colours.len();
    let same = same && rest.iter().all(|(code, number)| any.replace(ANY_COLOUR, code) == *number);
    if same { Ok(any) } else { Err(numbered.len()) }
}

/// The sizes of the type picked, of the series shown.
#[derive(Debug, Default)]
pub struct SizesSource {
    cols: Vec<Column>,
    keys: Vec<usize>,
    pub lines: Vec<SizeLine>,
    wires: Vec<usize>,
    /// The wires of each size to cut, as the wire type list has them.
    cut: Vec<Option<WireTypeRow>>,
    writable: bool,
}

/// The wires to cut of each size of each wire type, all its colours together, from the report models.
fn cut_by_size(doc: &Document, o: &ReportModels) -> BTreeMap<(StyleRef, String), WireTypeRow> {
    let mut by: BTreeMap<(StyleRef, String), WireTypeRow> = BTreeMap::new();
    for r in ecad_electrical::reports::wire_types::rows(doc, o.wires()) {
        let Some((id, _)) = r.wire_type.clone() else { continue };
        match by.entry((id, r.size.clone())) {
            Entry::Vacant(e) => {
                e.insert(r);
            }
            Entry::Occupied(mut e) => {
                let all = e.get_mut();
                all.wires.extend(r.wires);
                all.length += r.length;
                all.without_length += r.without_length;
                all.estimate = match (all.estimate, r.estimate) {
                    (Some(a), Some(b)) => Some(Qty(a.0.saturating_add(b.0))),
                    (a, b) => a.or(b),
                };
            }
        }
    }
    by
}

impl SizesSource {
    fn new() -> Self {
        let set = |id: ColumnId, title: &'static str, w: f32| Column::set(id.0, title, Width::Initial(w));
        let cols = vec![
            Column::read(SIZE.0, en!("cables.list.size"), Width::Initial(90.0)).holds(Holds::Item),
            Column::read(TICKS.0, en!("settings.sheets.colours"), Width::Initial(250.0)),
            Column::pick(OTHER.0, en!("wires.colour.other"), Width::Initial(110.0)),
            set(OUTSIDE, en!("settings.wire_types.outside"), 100.0).retyped(),
            set(WEIGHT, en!("settings.wire_types.weight"), 100.0).retyped(),
            set(COPPER, en!("settings.wire_types.copper"), 100.0).retyped(),
            set(AMPS, en!("settings.wire_types.amps"), 80.0).retyped(),
            set(RESISTANCE, en!("registry.label.resistance_ohm_km"), 120.0).retyped(),
            set(PART_NO, en!("checks.which.field_manufacturer_part_no"), 170.0).holds(Holds::PartNo),
            set(DATASHEET, en!("wires.rating.datasheet"), 130.0),
            set(FERRULE, en!("printed.ferrule"), 130.0),
            set(FERRULE_TAKES, en!("settings.wire_types.ferrule_takes"), 130.0),
            Column::read(WIRES.0, en!("devices.renumber_dialog.wires"), Width::Initial(90.0)),
            Column::read(RUN_LENGTH.0, en!("reports.wire_types.run_length"), Width::Initial(190.0)),
            Column::read(ESTIMATE.0, en!("reports.wire_types.estimate"), Width::Initial(110.0)),
        ];
        Self { cols, ..Self::default() }
    }
}

impl SizesSource {
    /// The wires to cut of size row `k`, when there are any.
    fn cut(&self, k: usize) -> Option<&WireTypeRow> {
        self.cut.get(k)?.as_ref()
    }
}

/// A figure as its cell has it: the number, its unit being the heading's.
fn number(x: Option<f64>) -> String {
    x.map(|x| x.to_string()).unwrap_or_default()
}

impl TableSource for SizesSource {
    type Key = usize;
    fn columns(&self) -> &[Column] {
        &self.cols
    }
    fn keys(&self) -> &[usize] {
        &self.keys
    }
    fn cell(&self, k: usize, col: ColumnId) -> Cell {
        let Some(l) = self.lines.get(k) else { return Cell::Empty };
        let typed = |text: String| if self.writable { Cell::Input(text) } else { Cell::read(text) };
        match col {
            SIZE => Cell::Text(l.size.shown()),
            TICKS => {
                let shown = offered(l).into_iter().filter(|c| self.writable || l.colour(c).is_some());
                let swatch = |c: Colours| Swatch {
                    colours: colour::swatch(&c.to_string()).into_iter().flat_map(|s| s.list()).collect(),
                    name: format!("{}, {}", colour::name(&c), l.size.shown()),
                    on: l.colour(&c).is_some(),
                    code: c.to_string(),
                };
                Cell::Swatches(shown.map(swatch).collect())
            }
            OTHER if self.writable => Cell::Input(String::new()),
            OTHER => Cell::Empty,
            OUTSIDE => typed(number(l.outside_diameter.map(|v| v.0))),
            WEIGHT => typed(number(l.weight.map(|v| v.0))),
            COPPER => typed(number(l.copper.map(|v| v.0))),
            AMPS => typed(number(l.amps.map(|v| v.0))),
            RESISTANCE => typed(number(l.resistance.map(|v| v.0))),
            // A number is that of the size in a colour.
            PART_NO if l.colours.is_empty() => Cell::NotApplicable,
            PART_NO => match part_no(l) {
                Ok(text) => typed(text),
                Err(n) => Cell::read(tr!("settings.wire_types.n_numbers", n = n.to_string(), of = l.colours.len().to_string())),
            },
            DATASHEET => typed(l.datasheet.as_ref().map(ToString::to_string).unwrap_or_default()),
            FERRULE => typed(l.ferrule.as_ref().and_then(|f| f.manufacturer_part_no()).unwrap_or_default().to_string()),
            // A range is that of a ferrule there is.
            FERRULE_TAKES => l.ferrule.as_ref().map_or(Cell::NotApplicable, |f| typed(f.wire_sizes.map(|r| r.to_string()).unwrap_or_default())),
            WIRES => Cell::Number(self.wires.get(k).copied().unwrap_or_default() as f64, ""),
            RUN_LENGTH => self.cut(k).map_or(Cell::Empty, |r| Cell::read(crate::text::said(&r.length_text()))),
            ESTIMATE => self.cut(k).and_then(|r| r.estimate).map_or(Cell::Empty, |q| Cell::read(q.to_string())),
            _ => Cell::Empty,
        }
    }
    fn tip(&self, _: usize, col: ColumnId) -> Option<String> {
        (col == PART_NO).then(|| tr!("settings.wire_types.part_no_tip").into())
    }
    fn is_picked_here(&self, _: usize, _: ColumnId) -> bool {
        self.writable
    }
    fn picks(&self, _: usize, col: ColumnId) -> PickList {
        if col == OTHER { colour::list(None, None, String::new()) } else { PickList::default() }
    }
}

/// The colours of the size picked.
#[derive(Debug, Default)]
pub struct ColoursSource {
    cols: Vec<Column>,
    keys: Vec<usize>,
    pub rows: Vec<SizeColour>,
    writable: bool,
}

impl ColoursSource {
    fn new() -> Self {
        let cols = vec![
            Column::read(COLOUR.0, en!("cables.list.colour"), Width::Initial(200.0)).holds(Holds::Item),
            Column::set(COLOUR_PART_NO.0, en!("checks.which.field_manufacturer_part_no"), Width::Initial(220.0)).holds(Holds::PartNo),
            Column::set(COLOUR_SUPPLIER_NO.0, en!("checks.which.field_supplier_part_no"), Width::Initial(220.0)).holds(Holds::Supplier),
        ];
        Self { cols, ..Self::default() }
    }
}

impl TableSource for ColoursSource {
    type Key = usize;
    fn columns(&self) -> &[Column] {
        &self.cols
    }
    fn keys(&self) -> &[usize] {
        &self.keys
    }
    fn cell(&self, k: usize, col: ColumnId) -> Cell {
        let Some(c) = self.rows.get(k) else { return Cell::Empty };
        let typed = |text: String| if self.writable { Cell::Input(text) } else { Cell::read(text) };
        match col {
            COLOUR => {
                let code = c.colours.to_string();
                let bars = colour::swatch(&code).into_iter().flat_map(|s| s.list()).collect();
                Cell::Colour(bars, format!("{code}  {}", colour::name(&c.colours)))
            }
            COLOUR_PART_NO => typed(c.manufacturer_part_no.as_ref().map(ToString::to_string).unwrap_or_default()),
            COLOUR_SUPPLIER_NO => typed(c.supplier_part_no.as_ref().map(ToString::to_string).unwrap_or_default()),
            _ => Cell::Empty,
        }
    }
}

/// Where a refusal goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum From {
    Type(usize, ColumnId),
    Size(usize, ColumnId),
    Colour(usize, ColumnId),
    /// Above the tables.
    Tab,
}

/// The tab's state and its copy of the types.
#[derive(Debug)]
pub struct WireTypes {
    pub types: TypesSource,
    pub type_table: Table<usize>,
    pub sizes: SizesSource,
    pub size_table: Table<usize>,
    pub colours: ColoursSource,
    pub colour_table: Table<usize>,
    /// The type picked, by its ID: a row moves when a name changes.
    pub picked: Option<StyleRef>,
    /// The size picked.
    pub size: Option<WireSize>,
    /// The US series is shown; `None`: the one the type's sizes are of.
    pub us: Option<bool>,
    /// What a ribbon button asked for.
    pub(crate) ask: Option<WireTypeRun>,
    /// A new type's name being typed, and the type it is a copy of.
    adding: Option<(String, Option<StyleRef>)>,
    /// The type being deleted that wires are of, and the one to take its place.
    deleting: Option<(StyleRef, usize)>,
    /// The type a name is to be picked by once it is read.
    pub(crate) pending: Option<String>,
    focus: bool,
    pub refusal: Option<String>,
    /// Properties' typing.
    pub detail: DetailState,
    seen: Option<(u64, u64)>,
    /// The wires to cut, and the (project, report models) they were read at.
    cut: BTreeMap<(StyleRef, String), WireTypeRow>,
    cut_seen: Option<(u64, u64)>,
    pub(crate) stack: crate::workspace::panels::Stack,
}

impl Default for WireTypes {
    fn default() -> Self {
        let table = |id, name| {
            let mut t = Table::new(id, name);
            t.toolbar = false;
            t
        };
        Self {
            types: TypesSource::new(),
            type_table: table(TYPES, "types"),
            sizes: SizesSource::new(),
            size_table: table(SIZES, "sizes"),
            colours: ColoursSource::new(),
            colour_table: table(COLOURS, "colours"),
            picked: None,
            size: None,
            us: None,
            ask: None,
            adding: None,
            deleting: None,
            pending: None,
            focus: false,
            refusal: None,
            detail: DetailState::default(),
            seen: None,
            cut: BTreeMap::new(),
            cut_seen: None,
            stack: crate::workspace::panels::Stack::new(1),
        }
    }
}

/// `wiresize` on `size` of type `id`, with `more`.
fn wiresize(id: &StyleRef, size: WireSize, more: &Value) -> String {
    let mut p = json!({"wire_type": id.text(), "size": size.to_string()});
    if let (Some(p), Some(more)) = (p.as_object_mut(), more.as_object()) {
        p.extend(more.clone());
    }
    format!("wiresize {p}")
}

/// The whole list of a size's colours as `wiresize` takes it.
fn colours_param(all: &[SizeColour]) -> Value {
    let one = |c: &SizeColour| {
        let mut v = json!({"colour": c.colours.to_string()});
        for (key, no) in [("manufacturer_part_no", &c.manufacturer_part_no), ("supplier_part_no", &c.supplier_part_no)] {
            if let (Some(no), Some(v)) = (no, v.as_object_mut()) {
                v.insert(key.into(), json!(no.to_string()));
            }
        }
        v
    };
    json!({"colours": all.iter().map(one).collect::<Vec<_>>()})
}

/// The text of a cell: null clears what was there.
fn or_null(text: &str) -> Value {
    if text.trim().is_empty() { Value::Null } else { json!(text.trim()) }
}

impl WireTypes {
    /// The type picked.
    pub fn row(&self) -> Option<&TypeRow> {
        let id = self.picked.as_ref()?;
        self.types.rows.iter().find(|r| r.id == *id)
    }

    /// Whether the US series is shown.
    pub fn shows_us(&self) -> bool {
        let is_us = |l: &SizeLine| l.size.mm2().is_none();
        self.us.unwrap_or_else(|| self.row().is_some_and(|r| !r.sizes.is_empty() && r.sizes.iter().all(is_us)))
    }

    /// The sizes of the series shown that the type has not, the thinnest first.
    fn missing(&self) -> Vec<WireSize> {
        let series: &[&str] = if self.shows_us() { &AWG_SERIES } else { &ISO_SERIES };
        let has = |s: &WireSize| self.row().is_some_and(|r| r.sizes.iter().any(|l| l.size == *s));
        series.iter().filter_map(|s| WireSize::parse(s)).filter(|s| !has(s)).collect()
    }

    /// The copy brought up to date with `doc`.
    fn refresh(&mut self, at: (u64, u64), doc: &Document) {
        if self.seen == Some(at) {
            return;
        }
        if self.seen.is_some_and(|(serial, _)| serial != at.0) {
            // Another project: nothing of the last one stays.
            let (stack, ask) = (self.stack.clone(), self.ask.take());
            *self = Self { stack, ask, ..Self::default() };
        }
        self.seen = Some(at);
        self.types.rows = read(doc);
        self.types.keys = (0..self.types.rows.len()).collect();
        self.type_table.update(&self.types, Changed::All);
        if let Some(name) = self.pending.take() {
            self.picked = self.types.rows.iter().find(|r| r.name == name).map(|r| r.id.clone()).or(self.picked.take());
        }
        if self.row().is_none() {
            // The one with sizes, or that most wires are of, is what a person came for.
            self.picked = self.types.rows.iter().max_by_key(|r| (r.wires, r.sizes.len())).map(|r| r.id.clone());
        }
        self.follow();
    }

    /// The metres of each size brought up to date with the report models; read again only when those were worked out again.
    fn refresh_cut(&mut self, serial: u64, doc: &Document, o: Option<&ReportModels>) {
        let Some(o) = o.filter(|o| self.cut_seen != Some((serial, o.build_id))) else { return };
        self.cut_seen = Some((serial, o.build_id));
        self.cut = cut_by_size(doc, o);
        self.follow();
    }

    /// The two lower tables brought to the type and the size picked.
    fn follow(&mut self) {
        let us = self.shows_us();
        let at = self.types.rows.iter().position(|r| Some(&r.id) == self.picked.as_ref());
        self.type_table.selection.set(at);
        let (mut lines, mut wires, mut cut) = (Vec::new(), Vec::new(), Vec::new());
        if let Some(r) = self.row() {
            for l in r.sizes.iter().filter(|l| l.size.mm2().is_none() == us) {
                wires.push(r.by_size.get(&l.size.to_string()).copied().unwrap_or_default());
                cut.push(self.cut.get(&(r.id.clone(), l.size.to_string())).cloned());
                lines.push(l.clone());
            }
        }
        let k = self.size.and_then(|s| lines.iter().position(|l| l.size == s));
        self.size = k.and(self.size);
        self.colours.rows = k.and_then(|k| lines.get(k)).map(|l| l.colours.clone()).unwrap_or_default();
        self.colours.keys = (0..self.colours.rows.len()).collect();
        self.sizes.keys = (0..lines.len()).collect();
        (self.sizes.lines, self.sizes.wires, self.sizes.cut) = (lines, wires, cut);
        self.size_table.selection.set(k);
        self.size_table.update(&self.sizes, Changed::All);
        self.colour_table.update(&self.colours, Changed::All);
    }

    /// Pick type `id`, its sizes under it.
    pub fn pick(&mut self, id: Option<StyleRef>) {
        if self.picked != id {
            (self.picked, self.size, self.us) = (id, None, None);
            self.detail = DetailState::default();
            self.follow();
        }
    }

    /// The line a typed cell of the types runs.
    fn type_line(&self, k: usize, col: ColumnId, value: &str) -> Option<String> {
        let r = self.types.rows.get(k)?;
        let mut p = json!({"catalogue": "wire", "id": r.id.text()});
        let set = match TypesSource::key(col) {
            Some(key) => ("fields", json!({ key: or_null(value) })),
            None if col == NAME => ("rename", json!(value.trim())),
            None => return None,
        };
        p.as_object_mut()?.insert(set.0.into(), set.1);
        Some(format!("setstyle {p}"))
    }

    /// The line a typed cell of the sizes runs.
    ///
    /// # Errors
    /// One part number for several colours, with nothing that tells them apart.
    fn size_line(&self, k: usize, col: ColumnId, value: &str) -> Result<Option<String>, CmdError> {
        let (Some(id), Some(l)) = (&self.picked, self.sizes.lines.get(k)) else { return Ok(None) };
        let key = match col {
            OUTSIDE => "outside_diameter",
            WEIGHT => "weight",
            COPPER => "copper",
            AMPS => "amps",
            RESISTANCE => "resistance",
            DATASHEET => "datasheet",
            FERRULE | FERRULE_TAKES => {
                let key = if col == FERRULE { "manufacturer_part_no" } else { "wire_sizes" };
                return Ok(Some(wiresize(id, l.size, &json!({"ferrule": { key: or_null(value) }}))));
            }
            OTHER => {
                let Some(c) = Colours::parse(value).filter(|c| l.colour(c).is_none()) else { return Ok(None) };
                return Ok(Some(self.ticked(id, l, &c)));
            }
            PART_NO => {
                let typed = value.trim();
                if l.colours.len() > 1 && !typed.is_empty() && !typed.contains(ANY_COLOUR) {
                    return Err(CmdError::refused(tr!("settings.wire_types.one_number", n = l.colours.len() as u64)));
                }
                let mut all = l.colours.clone();
                for c in &mut all {
                    let no = typed.replace(ANY_COLOUR, &c.colours.to_string());
                    c.manufacturer_part_no = match no.as_str() {
                        "" => None,
                        no => Some(ecad_model::naming::text::Text::new(no).map_err(|e| CmdError::refused(e.to_string()))?),
                    };
                }
                return Ok(Some(wiresize(id, l.size, &colours_param(&all))));
            }
            _ => return Ok(None),
        };
        Ok(Some(wiresize(id, l.size, &json!({ key: or_null(value) }))))
    }

    /// The line that ticks colour `c` of size `l`, or takes its tick off.
    fn ticked(&self, id: &StyleRef, l: &SizeLine, c: &Colours) -> String {
        let mut all = l.colours.clone();
        match all.iter().position(|x| x.colours == *c) {
            Some(i) => {
                all.remove(i);
            }
            None => all.push(SizeColour::new(c.clone())),
        }
        wiresize(id, l.size, &colours_param(&all))
    }

    /// The line a typed part number of a colour runs.
    fn colour_line(&self, k: usize, col: ColumnId, value: &str) -> Result<Option<String>, CmdError> {
        let (Some(id), Some(size)) = (&self.picked, self.size) else { return Ok(None) };
        let mut all = self.colours.rows.clone();
        let Some(c) = all.get_mut(k) else { return Ok(None) };
        let no = match value.trim() {
            "" => None,
            no => Some(ecad_model::naming::text::Text::new(no).map_err(|e| CmdError::refused(e.to_string()))?),
        };
        *(if col == COLOUR_PART_NO { &mut c.manufacturer_part_no } else { &mut c.supplier_part_no }) = no;
        Ok(Some(wiresize(id, size, &colours_param(&all))))
    }

    /// What a ribbon button asked for. The lines to run.
    fn asked(&mut self, ctx: &egui::Context, out: &mut Vec<(From, String)>) -> bool {
        let Some(ask) = self.ask.take() else { return false };
        self.refusal = None;
        match ask {
            WireTypeRun::Add => (self.adding, self.focus) = (Some((String::new(), None)), true),
            WireTypeRun::Copy => {
                if let Some(r) = self.row() {
                    let name = tr!("settings.style_catalogues.name_copy", name = r.name.clone());
                    (self.adding, self.focus) = (Some((name, Some(r.id.clone()))), true);
                }
            }
            WireTypeRun::Delete => {
                if let Some(r) = self.row() {
                    if r.wires == 0 {
                        out.push((From::Tab, format!("deletestyle {}", json!({"catalogue": "wire", "id": r.id.text()}))));
                    } else {
                        self.deleting = Some((r.id.clone(), 0));
                    }
                }
            }
            WireTypeRun::AddSize => return true,
            WireTypeRun::DeleteSize => {
                if let (Some(id), Some(size)) = (&self.picked, self.size) {
                    out.push((From::Tab, wiresize(id, size, &json!({"remove": true}))));
                }
            }
            WireTypeRun::Datasheet => {
                if let Some(address) = self.address() {
                    crate::shell::web::open(ctx, &address);
                }
            }
        }
        false
    }

    /// The data sheet of the size picked, else the type's.
    pub(crate) fn address(&self) -> Option<String> {
        let of_size = self.size.and_then(|s| self.sizes.lines.iter().find(|l| l.size == s)).and_then(|l| l.datasheet.as_ref());
        of_size.map(ToString::to_string).or_else(|| self.row().map(|r| r.value("datasheet").to_string())).filter(|a| !a.is_empty())
    }

    /// The line a new type's name is typed in, and the question before a type wires are of goes.
    fn questions(&mut self, ui: &mut egui::Ui, out: &mut Vec<(From, String)>) {
        if let Some((name, copy_of)) = &mut self.adding {
            let mut done = None;
            ui.horizontal(|ui| {
                let hint = tr!("settings.wire_types.new_name");
                let r = TextEntry::new(name, hint).author_id(NEW_NAME).placeholder(hint).width(size::DIALOG_M / 2.0).show(ui);
                if std::mem::take(&mut self.focus) {
                    r.request_focus();
                } else if r.lost_focus() {
                    // Enter adds; Esc, or a click elsewhere, leaves the types as they were.
                    done = Some(ui.input(|i| i.key_pressed(egui::Key::Enter)));
                }
            });
            if let Some(enter) = done {
                let name = name.trim().to_string();
                if enter && !name.is_empty() {
                    let copy_of = copy_of.as_ref().map(StyleRef::text);
                    out.push((From::Tab, format!("setstyle {}", json!({"catalogue": "wire", "new": true, "name": name, "copy_of": copy_of}))));
                    self.pending = Some(name);
                }
                self.adding = None;
            }
        }
        let Some((id, mut at)) = self.deleting.clone() else { return };
        let Some(r) = self.types.rows.iter().find(|r| r.id == id) else {
            self.deleting = None;
            return;
        };
        let others: Vec<&TypeRow> = self.types.rows.iter().filter(|x| x.id != id).collect();
        let mut answer = None;
        ui.horizontal(|ui| {
            prim::note(ui, &tr!("settings.wire_types.wires_are_of_it", n = r.wires as u64, name = r.name.clone()), Tone::Warning);
            let names: Vec<&str> = others.iter().map(|r| r.name.as_str()).collect();
            Select::new(&mut at, &names, tr!("settings.style_catalogues.replace_with")).author_id(REPLACE_WITH).width(180.0).show(ui);
            let go = ui.add(prim::Button::new(tr!("commands.actions.delete")).small());
            prim::author_id(&go, DELETE);
            if go.clicked() {
                answer = Some(others.get(at).map(|r| r.id.text()));
            }
            if ui.add(prim::Button::new(tr!("agent.undo_session.cancel")).small()).clicked() {
                answer = Some(None);
            }
        });
        self.deleting = answer.is_none().then_some((id.clone(), at));
        if let Some(Some(with)) = answer {
            out.push((From::Tab, format!("deletestyle {}", json!({"catalogue": "wire", "id": id.text(), "replace_with": with}))));
        }
    }

    /// The head of the sizes: whose they are, the series, and the box that adds one.
    fn sizes_head(&mut self, ui: &mut egui::Ui, writable: bool, open: bool, out: &mut Vec<(From, String)>) {
        let Some(r) = self.row() else { return };
        let (id, name) = (r.id.clone(), r.name.clone());
        ui.horizontal(|ui| {
            ui.set_min_height(size::CONTROL);
            ui.label(egui::RichText::new(tr!("settings.wire_types.sizes_of", name = name)).strong());
            let mut us = usize::from(self.shows_us());
            let series = [tr!("settings.wire_types.iso"), tr!("settings.wire_types.us")];
            if Segmented::new(&mut us, &series).name(SERIES).show(ui).clicked.is_some() {
                (self.us, self.size) = (Some(us == 1), None);
                self.follow();
            }
            if !writable {
                return;
            }
            let items = self.missing().into_iter().map(|s| PickItem { text: s.shown(), value: s.to_string(), ..PickItem::default() });
            let own = Own { label: tr!("settings.wire_types.another_size").into(), ask: tr!("settings.wire_types.size_hint").into() };
            let offers = PickList { items: items.collect(), own: Some(own), ..PickList::default() };
            let add = tr!("settings.wire_types.add_size");
            let picked = PickSelect::new(&offers, "", add, add).author_id(ADD_SIZE).width(130.0).open(open).show(ui).picked;
            if let Some(Picked::Item(s) | Picked::Own(s)) = picked {
                match WireSize::parse(&s) {
                    Some(s) => {
                        out.push((From::Tab, wiresize(&id, s, &json!({}))));
                        (self.size, self.us) = (Some(s), Some(s.mm2().is_none()));
                    }
                    None => self.refusal = Some(tr!("settings.wire_types.not_a_size", text = s)),
                }
            }
            prim::note(ui, tr!("settings.wire_types.click_a_colour"), Tone::Neutral);
        });
    }

    /// The three tables. The lines to run, and where a refusal of each goes.
    pub fn show(&mut self, ui: &mut egui::Ui, writable: bool) -> Vec<(From, String)> {
        let mut out = Vec::new();
        if self.types.writable != writable {
            (self.types.writable, self.sizes.writable, self.colours.writable) = (writable, writable, writable);
            self.type_table.update(&self.types, Changed::All);
            self.follow();
        }
        let open = self.asked(ui.ctx(), &mut out);
        if !writable {
            (self.adding, self.deleting) = (None, None);
        }
        self.questions(ui, &mut out);
        if let Some(e) = &self.refusal {
            ecad_widgets::live::announce_new(ui.ctx(), "ecad.wiretypes", e);
            prim::note(ui, e, Tone::Error);
        }
        let all = ui.available_height();
        let types_h = height_of(self.types.rows.len().clamp(1, TYPES_ROWS)).min(all * 0.35);
        let events = ui.allocate_ui(egui::vec2(ui.available_width(), types_h), |ui| self.type_table.show(ui, &self.types)).inner;
        for e in events {
            match e {
                TableEvent::Selected(keys) => {
                    let id = keys.first().and_then(|k| self.types.rows.get(*k)).map(|r| r.id.clone());
                    if id.is_some() {
                        self.pick(id);
                    }
                }
                TableEvent::Commit { key, col, value } if writable => {
                    out.extend(self.type_line(key, col, &value).map(|l| (From::Type(key, col), l)));
                }
                TableEvent::Export(what) => crate::workspace::export(ui, what),
                _ => {}
            }
        }
        if self.row().is_none() {
            return out;
        }
        ui.add_space(space::S);
        self.sizes_head(ui, writable, open, &mut out);
        ui.add_space(space::XS);
        self.size_table.empty = tr!("settings.wire_types.no_sizes");
        let colours = self.colours.rows.len();
        // Room for the colours of the size picked: their heading, and as many rows as there are, up to a few.
        let below = if colours == 0 { 0.0 } else { height_of(colours.min(COLOUR_ROWS)).min(all * 0.3) + size::CONTROL + space::M };
        let sizes_h = (ui.available_height() - below).max(height_of(3));
        let events = ui.allocate_ui(egui::vec2(ui.available_width(), sizes_h), |ui| self.size_table.show(ui, &self.sizes)).inner;
        for e in events {
            self.size_event(ui, e, writable, &mut out);
        }
        if let Some(size) = self.size.filter(|_| colours > 0) {
            ui.horizontal(|ui| {
                ui.set_min_height(size::CONTROL);
                ui.label(egui::RichText::new(tr!("settings.wire_types.colours_of", size = size.shown())).strong());
            });
            for e in self.colour_table.show(ui, &self.colours) {
                match e {
                    TableEvent::Commit { key, col, value } if writable => match self.colour_line(key, col, &value) {
                        Ok(line) => out.extend(line.map(|l| (From::Colour(key, col), l))),
                        Err(e) => self.colour_table.refuse(key, col, e.to_string()),
                    },
                    TableEvent::Export(what) => crate::workspace::export(ui, what),
                    _ => {}
                }
            }
        }
        out
    }

    fn size_event(&mut self, ui: &egui::Ui, e: TableEvent<usize>, writable: bool, out: &mut Vec<(From, String)>) {
        match e {
            TableEvent::Selected(keys) => {
                let size = keys.first().and_then(|k| self.sizes.lines.get(*k)).map(|l| l.size);
                if size.is_some() && size != self.size {
                    self.size = size;
                    self.follow();
                }
            }
            TableEvent::Button { key, col: TICKS, index } if writable => {
                if let (Some(id), Some(l)) = (&self.picked, self.sizes.lines.get(key))
                    && let Some(c) = offered(l).get(index)
                {
                    out.push((From::Size(key, TICKS), self.ticked(id, l, c)));
                    self.size = Some(l.size);
                }
            }
            TableEvent::Commit { key, col, value } if writable => match self.size_line(key, col, &value) {
                Ok(line) => out.extend(line.map(|l| (From::Size(key, col), l))),
                Err(e) => self.size_table.refuse(key, col, e.to_string()),
            },
            TableEvent::Export(what) => crate::workspace::export(ui, what),
            _ => {}
        }
    }
}

impl App {
    /// Go to Wiring ▸ Wire types (leaving Settings).
    pub fn open_wire_types(&mut self) {
        self.close_settings();
        self.set_home(false);
        self.set_workspace(crate::shell::Workspace::Wiring);
        self.shell.state.set_tab(crate::shell::Tab::WireTypes);
    }

    /// Whether Wiring ▸ Wire types is shown.
    pub fn wire_types_shown(&self) -> bool {
        self.project_open() && self.shell.state.workspace == crate::shell::Workspace::Wiring && self.shell.state.tab() == crate::shell::Tab::WireTypes
    }

    /// Whether a ribbon button of the tab can be pressed.
    pub(crate) fn wire_type_enabled(&mut self, run: WireTypeRun) -> Result<(), Greyed> {
        let writable = self.writable();
        let v = &self.settings.wire_types;
        let no = |why: &str| Err(Greyed::from(why.to_string()));
        if !self.project_open() {
            return no(tr!("shell.ribbon.open_a_project"));
        }
        if run == WireTypeRun::Datasheet {
            return if v.address().is_some() { Ok(()) } else { no(tr!("settings.wire_types.no_datasheet")) };
        }
        if !writable {
            return no(crate::text::label(crate::commands::actions::READ_ONLY));
        }
        match run {
            WireTypeRun::Copy | WireTypeRun::Delete | WireTypeRun::AddSize if v.row().is_none() => no(tr!("settings.wire_types.pick_a_type")),
            WireTypeRun::Delete if v.row().is_some_and(|r| r.id.is_builtin()) => no(tr!("settings.wire_types.is_built_in")),
            WireTypeRun::DeleteSize if v.size.is_none() => no(tr!("settings.wire_types.pick_a_size")),
            _ => Ok(()),
        }
    }

    /// Wiring ▸ Wire types, as one panel on the backdrop with the workspaces' panel head.
    pub(crate) fn wire_types_view(&mut self, ui: &mut egui::Ui, main: egui::Rect) {
        use crate::workspace::panels::Stack;
        let Some(p) = self.project.clone() else { return };
        let mut view = std::mem::take(&mut self.settings.wire_types);
        let serial = self.seen.project_serial;
        let _ = p.read(&mut self.cad.session, |p, _| {
            view.refresh((serial, p.change_count()), p.ledger.document());
            view.refresh_cut(serial, p.ledger.document(), p.last_reports().map(|o| &o.rows));
        });
        if let Some(to) = self.shell.state.table_export.take() {
            use ecad_widgets::table::export::Export;
            crate::workspace::export(
                ui,
                match to {
                    TableExport::Copy => Export::Copy(view.size_table.csv(&view.sizes)),
                    TableExport::Excel => Export::Excel(view.size_table.grid(&view.sizes)),
                },
            );
        }
        let writable = self.project_writable();
        let mut lines = Vec::new();
        crate::shell::in_rect(ui, main, "ecad.wiring.wire_types", |ui| {
            let inside = Stack::inside(ui);
            let room = (ui.available_height() - 2.0 * (space::M + ecad_widgets::tokens::line::HAIRLINE_PX)).max(0.0);
            Stack::frame().show(ui, |ui| {
                ui.set_width(inside);
                ui.set_min_height(room);
                let summary = tr!("settings.wire_types.n_types", n = view.types.rows.len() as u64);
                let mut stack = view.stack.clone();
                let open = stack.head(ui, 0, tr!("generated.wire_types"), "", &summary);
                view.stack = stack;
                if open {
                    lines = view.show(ui, writable);
                }
            });
        });
        for (from, line) in lines {
            let refused = self.run_line(&line);
            match (from, refused) {
                (From::Type(k, col), Some(e)) => view.type_table.refuse(k, col, e),
                (From::Size(k, col), Some(e)) => view.size_table.refuse(k, col, e),
                (From::Colour(k, col), Some(e)) => view.colour_table.refuse(k, col, e),
                (From::Tab, refused) => view.refusal = refused,
                (_, None) => {}
            }
        }
        self.settings.wire_types = view;
    }

    /// Everything of the type picked, in Properties: each value with the level it comes from.
    pub(crate) fn wire_type_detail(&mut self, ui: &mut egui::Ui) {
        let (Some(p), Some(id)) = (self.project.clone(), self.settings.wire_types.row().map(|r| r.id.clone())) else {
            prim::read_value(ui, tr!("settings.wire_types.pick_a_type"));
            return;
        };
        let read = p.read(&mut self.cad.session, |p, _| {
            let doc = p.ledger.document();
            let others = registry::styles::rows(doc, &CATALOGUE).into_iter().filter(|r| r.id != id).map(|r| (r.id.text(), r.name));
            (sc::detail(doc, &CATALOGUE, &id), others.collect::<Vec<_>>())
        });
        let Ok((d, others)) = read else { return };
        let writable = self.project_writable();
        let mut state = std::mem::take(&mut self.settings.wire_types.detail);
        for sc::DetailAction::Run(line) in sc::show_detail(ui, &CATALOGUE, &d, &mut state, writable, &others) {
            state.error = match line {
                Ok(line) => self.run_line(&line),
                Err(e) => Some(e.to_string()),
            };
        }
        self.settings.wire_types.detail = state;
    }
}
