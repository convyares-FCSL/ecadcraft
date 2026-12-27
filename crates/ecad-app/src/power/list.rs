//! Calculations: Power's source tree and Heat's enclosure cards over the heat sources table. The
//! ribbon's Power and Heat tabs choose which; Peak, Diversity and Above warn are ribbon buttons.
//!
//! **Update map:** none of its own. The load tree is the project's kept view (it keeps its own); the
//! sums, the rows and the heat budgets are worked out again from it after each commit, only while the
//! tab is shown, and when a toggle changes.

use ecad_text_macros::{en, tr};
use std::collections::{BTreeMap, BTreeSet};

use ecad_electrical::circuits::budget::{Budget, Options};
use ecad_electrical::circuits::heat_command::{EnclosureRow, HeatSourceRow};
use ecad_electrical::circuits::load_tree::SourceKey;
use ecad_electrical::circuits::power_command::SourceRow;
use ecad_electrical::panel::heat::{EnclosureBudget, HeatSource, Scaling};
use ecad_model::{DeviceId, EnclosureId};
use ecad_widgets::prim::Tone;
use ecad_widgets::table::{Align, Cell, Changed, Column, ColumnId, Table, TableEvent, TableSource, Width};
use ecad_widgets::tokens::{line, radius, space, ui_type};
use eframe::egui::{self, Sense, Stroke, StrokeKind, vec2};

pub const SOURCE: ColumnId = ColumnId(0);
pub(crate) const TYPE: ColumnId = ColumnId(1);
pub(crate) const POTENTIAL: ColumnId = ColumnId(2);
pub const CAPACITY: ColumnId = ColumnId(3);
pub const CURRENT_DRAWN: ColumnId = ColumnId(4);
pub const INRUSH: ColumnId = ColumnId(5);
pub const SOURCE_LOAD: ColumnId = ColumnId(6);
pub const CHECK: ColumnId = ColumnId(7);

pub const DEVICE: ColumnId = ColumnId(0);
pub(crate) const ENCLOSURE: ColumnId = ColumnId(1);
pub(crate) const PLACED: ColumnId = ColumnId(2);
pub const RATED_HEAT_LOSS: ColumnId = ColumnId(3);
pub(crate) const LOAD: ColumnId = ColumnId(4);
pub(crate) const SCALING: ColumnId = ColumnId(5);
pub const HEAT_LOSS: ColumnId = ColumnId(6);
pub(crate) const HEAT_CHECK: ColumnId = ColumnId(7);

/// The tables' salts (their egui ids).
pub const TABLE: &str = "ecad.project.power.table";
pub const HEAT_SOURCES: &str = "ecad.project.power.heat.sources";
/// A card's stable id (its author id): this, a dot, its location code.
pub const CARD: &str = "ecad.project.power.heat.card";

pub const EMPTY: &str = "No sources yet. A fuse, MCB or power supply with a rated current, drawn with loads, appears here.";
pub const EMPTY_HEAT: &str = "No enclosures yet. Add a Panel layout page for a location (+ Page \u{25b8} Panel layout) to make one.";
/// Heat's table with enclosures but no device losing heat in them.
pub const EMPTY_HEAT_SOURCES: &str = "No heat sources yet. A device with its heat loss typed in its datasheet values appears here.";
const DASH: &str = "\u{2014}";

/// Whether a Checks row is one of Power's or Heat's.
fn is_power_row(kind: ecad_electrical::checks::Kind) -> bool {
    let id = kind.name();
    id.starts_with("power-") || id.starts_with("heat-")
}

/// A check word's tone.
pub fn tone_of(check: &str) -> Tone {
    match check {
        "over" | "limit not above ambient" => Tone::Error,
        c if c.starts_with("above") || c == "inrush over" || c == "heater short" => Tone::Warning,
        _ => Tone::Neutral,
    }
}

/// One source row with what the tree knows of it.
#[derive(Debug, Clone, PartialEq)]
pub struct SourceLine {
    pub key: SourceKey,
    pub row: SourceRow,
    /// It feeds a source of its own (the row after it is deeper).
    pub branches: bool,
}

/// Power ▸ Current as a table source: one row per source shown (the rows under a folded one left out),
/// keyed by its place in [`CurrentSource::lines`].
#[derive(Debug, Default)]
pub struct CurrentSource {
    cols: Vec<Column>,
    pub lines: Vec<SourceLine>,
    pub folded: BTreeSet<SourceKey>,
    keys: Vec<usize>,
    /// The warn level, a share.
    pub warn: f64,
    /// Sorted by a column other than Source: every row shown, flat, with no chevrons.
    pub flat: bool,
    /// Only the sources above the warn level are shown (flat).
    pub above_only: bool,
}

impl CurrentSource {
    fn columns(inrush: bool) -> Vec<Column> {
        let mut v = vec![
            Column::read(SOURCE.0, en!("library.browser.source"), Width::Initial(160.0)),
            Column::read(TYPE.0, en!("checks.which.field_device_type"), Width::Initial(130.0)),
            Column::read(POTENTIAL.0, en!("wires.detail.potential"), Width::Initial(90.0)),
            Column::read(CAPACITY.0, en!("power.detail.capacity"), Width::Initial(90.0)).align(Align::Right),
            Column::read(CURRENT_DRAWN.0, en!("devices.list.current_drawn"), Width::Initial(105.0)).align(Align::Right),
        ];
        if inrush {
            v.push(Column::read(INRUSH.0, en!("power.inrush"), Width::Initial(90.0)).align(Align::Right));
        }
        v.push(Column::read(SOURCE_LOAD.0, en!("power.load_percent"), Width::Initial(150.0)));
        v.push(Column::read(CHECK.0, en!("power.list.check"), Width::Remainder));
        v
    }

    /// The rows shown: every line but those under a folded one (every line while flat).
    fn refold(&mut self) {
        self.keys.clear();
        if self.above_only {
            let warn = self.warn * 100.0;
            self.keys = (0..self.lines.len()).filter(|i| self.lines.get(*i).is_some_and(|l| l.row.load.is_some_and(|u| u >= warn))).collect();
            return;
        }
        if self.flat {
            self.keys = (0..self.lines.len()).collect();
            return;
        }
        let mut hide_below: Option<usize> = None;
        for (i, l) in self.lines.iter().enumerate() {
            if let Some(d) = hide_below {
                if l.row.depth > d {
                    continue;
                }
                hide_below = None;
            }
            self.keys.push(i);
            if l.branches && self.folded.contains(&l.key) {
                hide_below = Some(l.row.depth);
            }
        }
    }
}

fn amps(v: Option<f64>) -> Cell {
    match v {
        Some(a) => Cell::Number((a * 100.0).round() / 100.0, "A"),
        None => Cell::read(DASH),
    }
}

/// A number of the loads whose current is known, when others' is not: `at least 2 A`.
fn at_least(c: Cell, known_only: bool) -> Cell {
    match c {
        Cell::Number(value, unit) if known_only => {
            let value_text = format!("{} {unit}", ecad_model::geometry::units::number_text(value, ""));
            Cell::Quantity { value, text: tr!("power.list.at_least", value = value_text) }
        }
        c => c,
    }
}

/// A capacity that may be less: `at most 4.8 A`.
fn at_most(c: Cell, may_be_less: bool) -> Cell {
    match c {
        Cell::Number(value, unit) if may_be_less => {
            let value_text = format!("{} {unit}", ecad_model::geometry::units::number_text(value, ""));
            Cell::Quantity { value, text: tr!("power.detail.at_most", value = value_text) }
        }
        c => c,
    }
}

/// A source's load against what it may give, in words: `-G01: 6.2 A of 10 A`; with `over` or `above 80 %` when it is.
pub(crate) fn load_words(r: &SourceRow) -> String {
    let words = |c: Cell| match c {
        Cell::Number(v, unit) => format!("{} {unit}", ecad_model::geometry::units::number_text(v, "")),
        Cell::Quantity { text, .. } => text,
        _ => String::new(),
    };
    let mut load = words(at_least(amps(Some(r.current_drawn)), r.at_least));
    if let Some(line) = &r.line {
        load = tr!("power.list.load_on_line", load = load, line = line.clone());
    }
    let source = r.source.clone();
    let mut out = match r.capacity {
        Some(_) => tr!("power.list.load_of", source = source, load = load, capacity = words(at_most(amps(r.capacity), r.capacity_at_most))),
        None => tr!("power.list.load_alone", source = source, load = load),
    };
    if tone_of(&r.check) != Tone::Neutral {
        out = format!("{out}, {}", crate::text::label(&r.check));
    }
    out
}

impl TableSource for CurrentSource {
    type Key = usize;
    fn columns(&self) -> &[Column] {
        &self.cols
    }
    fn keys(&self) -> &[usize] {
        &self.keys
    }
    fn cell(&self, k: usize, col: ColumnId) -> Cell {
        let Some(l) = self.lines.get(k) else { return Cell::Empty };
        let r = &l.row;
        match col {
            SOURCE if self.flat || self.above_only => Cell::Tree { depth: 0, open: None, text: r.source.clone(), set: false },
            SOURCE => Cell::Tree {
                depth: u16::try_from(r.depth).unwrap_or(u16::MAX),
                open: l.branches.then(|| !self.folded.contains(&l.key)),
                text: r.source.clone(),
                set: false,
            },
            TYPE => Cell::read(crate::text::label(&r.r#type)),
            POTENTIAL => Cell::read(r.potential.clone().unwrap_or_else(|| DASH.into())),
            CAPACITY => at_most(amps(r.capacity), r.capacity_at_most),
            CURRENT_DRAWN => at_least(amps(Some(r.current_drawn)), r.at_least),
            INRUSH => at_least(amps(r.inrush), r.at_least),
            SOURCE_LOAD => r.load.map_or(Cell::Empty, |u| Cell::Meter { value: u / 100.0, mark: self.warn }),
            // Fine is a tick; anything else says what in words.
            CHECK if r.check == "ok" => Cell::Badge("\u{2713}".into(), Tone::Ok),
            CHECK => Cell::Badge(crate::text::label(&r.check).to_string(), tone_of(&r.check)),
            _ => Cell::Empty,
        }
    }
}

/// Power ▸ Heat's heat sources as a table source, keyed by place in [`HeatTable::rows`].
#[derive(Debug, Default)]
pub struct HeatTable {
    cols: Vec<Column>,
    /// Each row's enclosure code, device, row and the heat source it shows (its words come from
    /// the source's own face, scaling and note, each a word of the catalog).
    pub rows: Vec<(String, DeviceId, HeatSourceRow, HeatSource)>,
    keys: Vec<usize>,
}

impl HeatTable {
    fn columns(all: bool) -> Vec<Column> {
        let mut v = vec![Column::read(DEVICE.0, en!("commands.actions.device"), Width::Initial(100.0))];
        if all {
            v.push(Column::read(ENCLOSURE.0, en!("inspector.panel_page.enclosure"), Width::Initial(90.0)).groupable());
        }
        v.extend([
            Column::read(PLACED.0, en!("power.list.placed"), Width::Initial(100.0)),
            Column::read(RATED_HEAT_LOSS.0, en!("power.list.rated_heat_loss"), Width::Initial(150.0)).align(Align::Right),
            Column::read(LOAD.0, en!("power.load_percent"), Width::Initial(110.0)).align(Align::Right),
            Column::read(SCALING.0, en!("power.list.scaling"), Width::Initial(90.0)),
            Column::read(HEAT_LOSS.0, en!("power.heat_loss"), Width::Initial(120.0)).align(Align::Right),
            Column::read(HEAT_CHECK.0, en!("power.list.check"), Width::Remainder),
        ]);
        v
    }
}

impl TableSource for HeatTable {
    type Key = usize;
    fn columns(&self) -> &[Column] {
        &self.cols
    }
    fn keys(&self) -> &[usize] {
        &self.keys
    }
    fn cell(&self, k: usize, col: ColumnId) -> Cell {
        let Some((code, _, r, src)) = self.rows.get(k) else { return Cell::Empty };
        let round = |v: f64| (v * 10.0).round() / 10.0;
        match col {
            DEVICE => Cell::Text(r.device.clone()),
            ENCLOSURE => Cell::read(code.clone()),
            PLACED => Cell::read(placed_words(src.placed)),
            RATED_HEAT_LOSS => r.rated_heat_loss.map_or_else(|| Cell::read(DASH), |w| Cell::Number(round(w), "W")),
            LOAD => r.load.map_or_else(|| Cell::read(DASH), |p| at_least(Cell::Number(p.round(), "%"), r.at_least)),
            SCALING => Cell::read(scaling_words(src.scaling)),
            HEAT_LOSS => at_least(Cell::Number(round(r.heat_loss), "W"), r.at_least),
            // Counted at its heat loss at rated load, its load not being known.
            HEAT_CHECK if r.note.is_empty() && r.load.is_none() && r.rated_heat_loss.is_some() && src.scaling != Scaling::Fixed => {
                Cell::Badge(tr!("power.list.rated").to_string(), Tone::Neutral)
            }
            HEAT_CHECK if src.no_heat_loss() => Cell::Badge(tr!("power.list.no_heat_loss_typed").into(), Tone::Neutral),
            HEAT_CHECK if r.at_least => Cell::Badge(tr!("wires.rating.only_known_loads").into(), Tone::Neutral),
            HEAT_CHECK if src.from_efficiency => Cell::read(tr!("power.list.from_efficiency")),
            HEAT_CHECK => Cell::Empty,
            _ => Cell::Empty,
        }
    }
}

/// Project ▸ Power's state and its copies of the rows.
#[derive(Debug)]
pub struct PowerView {
    /// 0: Current, 1: Heat. The ribbon's Power and Heat tabs choose it.
    pub mode: usize,
    /// The mode a go-to asked for, taken by the frame to show that tab.
    pub go_mode: Option<usize>,
    /// The tags of the loads no source reaches.
    pub unreached: Vec<String>,
    /// Each source device's derating as it is typed (`40C 2%/K`).
    pub derating: BTreeMap<DeviceId, String>,
    /// Each device's tag as shown, for the right panel's Feeds, fans and heaters.
    pub tags: BTreeMap<DeviceId, String>,
    /// Each enclosure's panel layout page, where it has one.
    pub pages: BTreeMap<EnclosureId, ecad_model::PageId>,
    /// Each enclosure's heat transfer as it is typed: an entry's name, or `11.9 W/K`.
    pub transfers: BTreeMap<EnclosureId, String>,
    pub peak: bool,
    pub diversity: bool,
    pub current: CurrentSource,
    pub table: Table<usize>,
    /// The sums behind the rows (the right panel reads a source's loads and groups here).
    pub budget: Budget,
    /// Each enclosure's card, its ID and its budget, in location order.
    pub cards: Vec<(EnclosureId, EnclosureRow)>,
    pub heat_budgets: Vec<EnclosureBudget>,
    /// Each enclosure's size and installation, put into words when drawn (in the language shown).
    pub sizes: BTreeMap<EnclosureId, CardSize>,
    /// The card selected (an index into `cards`).
    pub card: Option<usize>,
    pub heat: HeatTable,
    pub heat_table: Table<usize>,
    /// The Power and Heat rows of the Checks list, for the right panel and the foot.
    pub checks: Vec<ecad_electrical::checks::Check>,
    seen: Option<(u64, u64, bool, bool)>,
    /// Full copies (tests: the copy follows the project, not the frame).
    pub copies: u64,
}

impl Default for PowerView {
    fn default() -> Self {
        let mut table = Table::new(TABLE, tr!("power.list.power_sources"));
        table.toolbar = false;
        table.empty = crate::text::label(EMPTY);
        let mut heat_table = Table::new(HEAT_SOURCES, tr!("power.list.heat_sources"));
        heat_table.toolbar = false;
        heat_table.empty = crate::text::label(EMPTY_HEAT);
        Self {
            mode: 0,
            go_mode: None,
            unreached: Vec::new(),
            derating: BTreeMap::new(),
            tags: BTreeMap::new(),
            pages: BTreeMap::new(),
            transfers: BTreeMap::new(),
            peak: true,
            diversity: true,
            current: CurrentSource { cols: CurrentSource::columns(true), ..CurrentSource::default() },
            table,
            budget: Budget::default(),
            cards: Vec::new(),
            heat_budgets: Vec::new(),
            sizes: BTreeMap::new(),
            card: None,
            heat: HeatTable { cols: HeatTable::columns(true), ..HeatTable::default() },
            heat_table,
            checks: Vec::new(),
            seen: None,
            copies: 0,
        }
    }
}

/// Where a heat source is placed, in words.
fn placed_words(f: Option<ecad_model::objects::panel::Face>) -> &'static str {
    use ecad_model::objects::panel::Face;
    match f {
        Some(Face::Plate) => tr!("power.list.plate"),
        Some(Face::DoorOutside) => tr!("power.list.door"),
        Some(face) => crate::panels::views::face_word(face),
        None => tr!("power.list.not_placed"),
    }
}

/// How a heat source's heat loss follows its load, in words.
fn scaling_words(s: Scaling) -> &'static str {
    match s {
        Scaling::Fixed => tr!("power.list.fixed"),
        Scaling::Linear => tr!("power.list.load"),
        Scaling::Square => tr!("power.list.load_2"),
    }
}

/// An enclosure's size and how it stands, kept as data and put into words when drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct CardSize {
    /// Width × height × depth in mm, as numbers.
    pub dims: String,
    /// The size as the `enclosure` command takes it: `600x800x250`.
    pub typed: String,
    /// Its plate and its door as that command takes them (`530x730`; the door `none` without one).
    pub plate: String,
    pub door: String,
    /// Its one part line.
    pub(crate) part: crate::workspace::detail::PartLine,
    pub stand: ecad_model::objects::power::Stand,
}

impl CardSize {
    pub(crate) fn of(e: &ecad_model::objects::panel::Enclosure) -> Self {
        let n = |v: ecad_model::geometry::units::Mm| ecad_model::geometry::units::number_text(v.0, "");
        let own = |v: Option<&str>| v.unwrap_or_default().to_string();
        Self {
            dims: format!("{} \u{d7} {} \u{d7} {}", n(e.size.width), n(e.size.height), n(e.size.depth)),
            typed: format!("{}x{}x{}", n(e.size.width), n(e.size.height), n(e.size.depth)),
            plate: format!("{}x{}", n(e.plate.width), n(e.plate.height)),
            door: e.door.map_or_else(|| "none".to_string(), |d| format!("{}x{}", n(d.width), n(d.height))),
            part: crate::workspace::detail::PartLine {
                n: 0,
                qty: "1".into(),
                description: own(e.part.description.as_ref().map(|d| d.as_str())),
                described: crate::text::said(&ecad_electrical::panel::enclosure_description(e)),
                manufacturer: own(e.part.manufacturer()),
                manufacturer_part_no: own(e.part.manufacturer_part_no()),
                supplier: own(e.part.supplier()),
                supplier_part_no: own(e.part.supplier_part_no()),
                pack_size: e.part.pack_size.to_string(),
                datasheet: own(e.part.datasheet()),
                link: own(e.part.link()),
                on_bom: crate::workspace::detail::Ticks::of(e.part.on_bom, ecad_model::objects::parts::OnBom::Listed),
                ..crate::workspace::detail::PartLine::default()
            },
            stand: e.heat.as_ref().map(|h| h.installation.stand).unwrap_or_default(),
        }
    }

    /// `600 × 800 × 250, wall`, in the language shown.
    pub fn words(&self) -> String {
        use ecad_model::objects::power::Stand;
        let stand = match self.stand {
            Stand::Wall => tr!("power.list.wall"),
            Stand::FreeStanding => tr!("power.list.free_standing"),
        };
        tr!("power.list.size_stand", size = self.dims.clone(), stand = stand.to_string())
    }
}

/// A card's figure `v`, `at least` that when a load's current is not known.
fn least(c: &EnclosureRow, v: String) -> String {
    if c.at_least { tr!("power.list.at_least", value = v) } else { v }
}

/// A card's heat and inside lines, each one whole sentence with its values in it.
fn card_lines(c: &EnclosureRow) -> (String, String) {
    let heat = least(c, c.heat_loss.round().to_string());
    let heat_words = match c.capacity {
        Some(l) => tr!("power.list.heat_loss_of_capacity", heat = heat, capacity = l.round().to_string()),
        None => tr!("power.list.heat_loss_no_transfer", heat = heat),
    };
    let limit = c.limit.to_string();
    let inside_words = match c.inside {
        Some(t) => tr!("power.list.inside_inside_c_of_limit_c", inside = least(c, format!("{t:.1}")), limit = limit),
        None => tr!("power.list.inside_not_known_limit_limit_c", limit = limit),
    };
    (heat_words, inside_words)
}

/// The titles of `cols`, to see whether the columns changed.
fn titles(cols: &[Column]) -> Vec<&str> {
    cols.iter().map(|c| c.title.as_ref()).collect()
}

impl PowerView {
    /// Enclosure `id`'s size and installation in words (empty when not known).
    pub fn size_words(&self, id: EnclosureId) -> String {
        self.sizes.get(&id).map(CardSize::words).unwrap_or_default()
    }

    /// The tables' names and empty words in the language shown now, and their columns built again when the inrush or
    /// card choice changed them (the titles differ). Column titles are English; the table shows them in the language
    /// shown.
    fn relabel(&mut self) {
        self.table.name = tr!("power.list.power_sources");
        self.table.empty = crate::text::label(EMPTY);
        self.heat_table.name = tr!("power.list.heat_sources");
        let current = CurrentSource::columns(self.peak);
        if titles(&current) != titles(&self.current.cols) {
            self.current.cols = current;
            self.table.update(&self.current, Changed::All);
        }
        let heat = HeatTable::columns(self.card.is_none());
        if titles(&heat) != titles(&self.heat.cols) {
            self.heat.cols = heat;
            self.heat_table.update(&self.heat, Changed::All);
        }
    }

    /// Bring the copy up to date with the project (only when it changed or a toggle did).
    pub fn sync(&mut self, serial: u64, p: &mut ecad_engine::Project) {
        let key = (serial, p.change_count(), self.peak, self.diversity);
        if self.seen == Some(key) {
            return;
        }
        self.seen = Some(key);
        self.copies += 1;
        let (peak, diversity) = (self.peak, self.diversity);
        let (lines, budget, heat, warn, cards, (tags, unreached)) = p.power(|doc, view| {
            use ecad_electrical::circuits::{budget, heat_command, power_command};
            let opts = Options { diversity, all_start: ecad_electrical::defaults::power::all_start(doc) };
            let warn = ecad_electrical::defaults::power::warn_level(doc);
            let (b, heat) = budget::derated(doc, view.tree(), opts);
            let rows = power_command::source_rows(doc, view.tree(), &b, warn, peak);
            let depths: Vec<usize> = rows.iter().map(|(_, r)| r.depth).collect();
            let lines: Vec<SourceLine> = rows
                .into_iter()
                .enumerate()
                .map(|(i, (key, row))| {
                    let branches = depths.get(i + 1).is_some_and(|d| *d > row.depth);
                    SourceLine { key, row, branches }
                })
                .collect();
            let mut cards: Vec<(EnclosureId, EnclosureRow)> = heat.iter().map(|e| (e.enclosure, heat_command::row(doc, e, warn))).collect();
            cards.sort_by(|a, b| ecad_widgets::table::natural_cmp(&a.1.enclosure, &b.1.enclosure));
            let heat_rows: Vec<(String, EnclosureId, DeviceId, HeatSourceRow, HeatSource)> = heat
                .iter()
                .flat_map(|e| {
                    let code = heat_command::enclosure_code(doc, e.enclosure);
                    e.sources
                        .iter()
                        .map(move |s| (code.clone(), e.enclosure, s.device, heat_command::source_row(doc, s), s.clone()))
                        .collect::<Vec<_>>()
                })
                .collect();
            let sizes: BTreeMap<EnclosureId, CardSize> =
                heat.iter().filter_map(|b| doc.enclosures().get(&b.enclosure).map(|e| (b.enclosure, CardSize::of(e)))).collect();
            let number = |v: f64| ecad_model::geometry::units::number_text(v, "");
            let derating: BTreeMap<DeviceId, String> = lines
                .iter()
                .filter_map(|l| {
                    let d = doc.devices().get(&l.key.device)?.datasheet.power.usable().derating?;
                    Some((l.key.device, format!("{}C {}%/K", number(d.from.0), number(d.slope.0))))
                })
                .collect();
            let pages: BTreeMap<EnclosureId, ecad_model::PageId> =
                heat.iter().filter_map(|b| ecad_electrical::panel::page_of(doc, b.enclosure).map(|p| (b.enclosure, p))).collect();
            let transfers: BTreeMap<EnclosureId, String> = cards
                .iter()
                .filter_map(|(id, row)| {
                    let t = row.transfer.as_ref()?;
                    // A value typed for the whole enclosure reads back as that value.
                    let typed = row.ua.filter(|_| t == "typed").map(|ua| format!("{} W/K", ecad_model::geometry::units::number_text(ua, "")));
                    Some((*id, typed.unwrap_or_else(|| t.split(" \u{b7} ").next().unwrap_or(t).to_string())))
                })
                .collect();
            // Every tag, read from the project (not from a list another workspace keeps).
            let tags: BTreeMap<DeviceId, String> =
                doc.devices().keys().filter_map(|c| ecad_electrical::devices::tags::tag_shown_of(doc, *c).map(|t| (*c, t))).collect();
            let unreached: Vec<String> = power_command::unreached_rows(doc, view.tree()).into_iter().map(|r| r.device).collect();
            (lines, b, (heat, heat_rows), warn, (cards, sizes, derating, pages, transfers), (tags, unreached))
        });
        self.checks = p.checks().rows().filter(|c| is_power_row(c.kind)).cloned().collect();
        // The selection follows its source and its enclosure, not its place in the list.
        let was_line = self.selected_key();
        let was_card = self.card.and_then(|c| self.cards.get(c)).map(|(id, _)| *id);
        let keep: BTreeSet<SourceKey> = lines.iter().map(|l| l.key.clone()).collect();
        self.current.folded.retain(|k| keep.contains(k));
        self.current.lines = lines;
        self.current.warn = warn;
        self.current.cols = CurrentSource::columns(peak);
        self.current.refold();
        self.budget = budget;
        let (heat, heat_rows) = heat;
        let (cards, sizes, derating, pages, transfers) = cards;
        self.derating = derating;
        self.tags = tags;
        self.unreached = unreached;
        self.pages = pages;
        self.transfers = transfers;
        self.sizes = sizes;
        self.heat_budgets = heat;
        self.card = was_card.and_then(|id| cards.iter().position(|(e, _)| *e == id));
        self.cards = cards;
        let only = self.card.and_then(|c| self.cards.get(c)).map(|(id, _)| *id);
        self.heat.rows =
            heat_rows.into_iter().filter(|(_, e, _, _, _)| only.is_none_or(|o| o == *e)).map(|(code, _, d, r, s)| (code, d, r, s)).collect();
        self.heat.keys = (0..self.heat.rows.len()).collect();
        self.heat.cols = HeatTable::columns(only.is_none());
        self.table.update(&self.current, Changed::All);
        if let Some(i) = was_line.as_ref().and_then(|k| self.current.lines.iter().position(|l| l.key == *k)) {
            self.table.selection.set([i]);
        } else if was_line.is_some() {
            self.table.selection.set([]);
        }
        self.heat_table.update(&self.heat, Changed::All);
    }

    /// The selected source's key.
    fn selected_key(&self) -> Option<SourceKey> {
        let k = self.table.selection.cursor().or_else(|| self.table.selection.keys().iter().next().copied())?;
        self.current.lines.get(k).map(|l| l.key.clone())
    }

    /// The Checks rows on `object`, as the right panel lists them.
    pub fn rows_on(&self, object: ecad_electrical::checks::Object) -> Vec<(String, Tone)> {
        use ecad_electrical::checks::Severity;
        self.checks
            .iter()
            .filter(|c| c.object == object)
            .map(|c| {
                let tone = match c.severity() {
                    Severity::Error => Tone::Error,
                    Severity::Warning => Tone::Warning,
                    Severity::Note => Tone::Neutral,
                };
                (crate::checks::what(c), tone)
            })
            .collect()
    }

    /// How enclosure `id` is cooled, in words: `no fan`, or how many fans.
    fn cooling_words(&self, id: EnclosureId) -> String {
        match self.heat_budgets.iter().find(|b| b.enclosure == id).map_or(0, |b| b.fans.len()) {
            0 => tr!("power.detail.no_fan").to_string(),
            n => tr!("power.list.n_fan", n = n as u64).to_string(),
        }
    }

    /// The picked enclosure's panel layout page.
    pub fn picked_page(&self) -> Option<ecad_model::PageId> {
        self.selected_card().and_then(|(_, (id, _))| self.pages.get(id).copied())
    }

    /// Forget the copy: it is taken again on the next show.
    pub fn invalidate(&mut self) {
        self.seen = None;
    }

    /// The selected source's line.
    pub fn selected(&self) -> Option<&SourceLine> {
        if self.mode != 0 {
            return None;
        }
        let k = self.table.selection.cursor().or_else(|| self.table.selection.keys().iter().next().copied())?;
        self.current.lines.get(k)
    }

    /// The selected enclosure's card.
    pub fn selected_card(&self) -> Option<(usize, &(EnclosureId, EnclosureRow))> {
        if self.mode != 1 {
            return None;
        }
        self.card.and_then(|c| self.cards.get(c).map(|x| (c, x)))
    }

    /// Select the row of source device `c`, or of the first source a load `c` is under (Current shown,
    /// its rows unfolded).
    pub fn select_device(&mut self, c: DeviceId) {
        self.mode = 0;
        self.go_mode = Some(0);
        self.current.folded.clear();
        self.current.refold();
        self.table.update(&self.current, Changed::All);
        let feeds = |l: &SourceLine| self.budget.sources.get(&l.key).is_some_and(|b| b.loads.iter().any(|x| x.device == c));
        let at = self.current.lines.iter().position(|l| l.key.device == c).or_else(|| self.current.lines.iter().position(feeds));
        if let Some(i) = at {
            self.table.reveal(&[i]);
        }
    }

    /// Select enclosure `e`'s card (Heat shown).
    pub fn select_enclosure(&mut self, e: EnclosureId) {
        self.mode = 1;
        self.go_mode = Some(1);
        self.card = self.cards.iter().position(|(id, _)| *id == e);
        self.seen = None;
    }

    /// The foot's counts.
    pub fn counts(&self) -> Vec<(String, Tone)> {
        if self.mode == 1 {
            // The selected card's counts, else every card's; devices with no heat loss count only where the
            // enclosure has heat data, as the Checks list counts them.
            let shown: Vec<&(EnclosureId, EnclosureRow)> = match self.card.and_then(|c| self.cards.get(c)) {
                Some(one) => vec![one],
                None => self.cards.iter().collect(),
            };
            let with_data = |id: &EnclosureId| self.heat_budgets.iter().any(|b| b.enclosure == *id && b.has_heat_data);
            let devices: usize = shown.iter().map(|(_, c)| c.devices).sum();
            let not_placed: usize = shown.iter().map(|(_, c)| c.not_placed).sum();
            let no_heat_loss: usize = shown.iter().filter(|(id, _)| with_data(id)).map(|(_, c)| c.no_heat_loss).sum();
            let watts: f64 = shown.iter().map(|(_, c)| c.heat_loss).sum();
            let mut v = match shown.as_slice() {
                [(_, one)] if self.card.is_some() => vec![(one.enclosure.clone(), Tone::Neutral)],
                _ => vec![(tr!("power.list.n_enclosure", n = self.cards.len() as u64), Tone::Neutral)],
            };
            v.push((tr!("workspace.frame.n_device", n = devices as u64), Tone::Neutral));
            if not_placed > 0 {
                v.push((tr!("power.list.n_not_placed", n = not_placed.to_string()), Tone::Warning));
            }
            let watts = format!("{} W", ecad_model::geometry::units::number_text((watts * 10.0).round() / 10.0, ""));
            let some = shown.iter().any(|(_, c)| c.at_least);
            v.push((if some { tr!("power.list.at_least", value = watts) } else { watts }, Tone::Neutral));
            if no_heat_loss > 0 {
                v.push((tr!("power.list.n_with_no_heat_loss_typed", n = no_heat_loss.to_string()), Tone::Neutral));
            }
            return v;
        }
        let rows = || self.current.lines.iter().map(|l| &l.row);
        let above = rows().filter(|r| r.check.starts_with("above")).count();
        let over = rows().filter(|r| r.check == "over").count();
        let no_data: usize = self.budget.sources.values().map(|b| b.no_data).sum();
        let mut v = vec![(tr!("power.list.n_source", n = self.current.lines.len() as u64), Tone::Neutral)];
        if above == 0 && over == 0 && !self.current.lines.is_empty() {
            v.push((tr!("power.list.none_above_warn", warn = (self.current.warn * 100.0).round().to_string()), Tone::Neutral));
        }
        if above > 0 {
            v.push((tr!("power.list.n_above_warn", n = above.to_string(), warn = (self.current.warn * 100.0).round().to_string()), Tone::Warning));
        }
        if over > 0 {
            v.push((tr!("power.list.n_over", n = over.to_string()), Tone::Error));
        }
        if no_data > 0 {
            v.push((tr!("power.list.n_load_with_no_data", n = no_data as u64), Tone::Neutral));
        }
        // Named, not only counted: nothing else in the table shows them.
        const NAMED: usize = 3;
        let named = self.unreached.iter().take(NAMED).cloned().collect::<Vec<_>>().join(", ");
        match self.unreached.len() {
            0 => {}
            n if n <= NAMED => v.push((tr!("power.list.unreached", tags = named), Tone::Warning)),
            n => v.push((tr!("power.list.unreached_more", tags = named, n = (n - NAMED).to_string()), Tone::Warning)),
        }
        v
    }

    /// The rows shown as CSV.
    pub fn csv(&self) -> String {
        if self.mode == 1 { self.heat_table.csv(&self.heat) } else { self.table.csv(&self.current) }
    }

    /// The rows shown, for a workbook.
    pub fn grid(&self) -> ecad_widgets::table::export::Grid {
        if self.mode == 1 { self.heat_table.grid(&self.heat) } else { self.table.grid(&self.current) }
    }

    /// Show Current (0) or Heat (1), as the ribbon's Power and Heat tabs choose.
    pub fn set_mode(&mut self, mode: usize) {
        if self.mode != mode {
            self.mode = mode;
            self.seen = None;
        }
    }

    /// The tab's body: Current's table, or Heat's cards over its table.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        self.relabel();
        if self.mode == 0 {
            // Sorted by another column: flat. Sorting by Source brings the tree back.
            if self.table.view.sort().is_some_and(|(c, _)| c == SOURCE) {
                self.table.view.set_sort(&self.current, None);
            }
            let flat = self.table.view.sort().is_some();
            if flat != self.current.flat {
                self.current.flat = flat;
                self.current.refold();
                self.table.update(&self.current, Changed::All);
            }
            for e in self.table.show(ui, &self.current) {
                match e {
                    TableEvent::Button { key, col: SOURCE, .. } if !self.current.flat => {
                        if let Some(l) = self.current.lines.get(key) {
                            if !self.current.folded.remove(&l.key) {
                                self.current.folded.insert(l.key.clone());
                            }
                            self.current.refold();
                            self.table.update(&self.current, Changed::All);
                        }
                    }
                    TableEvent::Export(what) => crate::workspace::export(ui, what),
                    _ => {}
                }
            }
            return;
        }
        // With enclosures, an empty table means no device loses heat in them, not no enclosure.
        self.heat_table.empty = if self.cards.is_empty() { crate::text::label(EMPTY_HEAT) } else { crate::text::label(EMPTY_HEAT_SOURCES) };
        if !self.cards.is_empty() {
            let picked = ui.horizontal_wrapped(|ui| self.cards_row(ui)).inner;
            if let Some(c) = picked {
                self.card = if self.card == Some(c) { None } else { Some(c) };
                self.seen = None;
            }
            ui.add_space(space::S);
        }
        for e in self.heat_table.show(ui, &self.heat) {
            if let TableEvent::Export(what) = e {
                crate::workspace::export(ui, what);
            }
        }
    }

    /// One card per enclosure; returns the card clicked.
    fn cards_row(&self, ui: &mut egui::Ui) -> Option<usize> {
        let s = ecad_widgets::SHELL;
        let mut clicked = None;
        let h = 3.0 * ecad_widgets::tokens::size::CONTROL + space::M;
        // A text cell's width: its words and the cell's padding on both sides.
        let font = ecad_widgets::fonts::font(ui.ctx(), ui_type::BODY);
        let cell_w = |ui: &egui::Ui, t: &str| {
            ui.painter().layout_no_wrap(t.to_string(), font.clone(), ecad_widgets::color(s.text_2)).size().x + 2.0 * space::M + 1.0
        };
        for (i, (id, c)) in self.cards.iter().enumerate() {
            let head = format!("{}  {}", c.enclosure, self.size_words(*id));
            let (heat_words, inside_words) = card_lines(c);
            // Each line's words whole: the card is as wide as they need, at least its usual width,
            // with room for a meter beside a line that has one.
            let label_w = cell_w(ui, &heat_words).max(cell_w(ui, &format!("{inside_words} \u{b7} {}", self.cooling_words(*id))));
            let meter_min = ecad_widgets::tokens::size::LABEL_COLUMN;
            let w = (ecad_widgets::tokens::size::DIALOG_S - space::XXL).max(cell_w(ui, &head).max(label_w + meter_min) + 2.0 * space::M);
            let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
            let words = format!("{head}, {heat_words}, {inside_words}");
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, self.card == Some(i), &words));
            ecad_widgets::prim::author_id(&resp, &format!("{CARD}.{}", c.enclosure));
            let tone = tone_of(&c.check);
            let edge = match tone {
                Tone::Error => s.error,
                Tone::Warning => s.warning,
                _ if self.card == Some(i) => s.accent,
                _ => s.line,
            };
            let p = ui.painter();
            p.rect(
                rect,
                ecad_widgets::style::corner(radius::BUTTON),
                ecad_widgets::color(s.panel),
                Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(edge)),
                StrokeKind::Inside,
            );
            // Tab reaches a card; Enter or Space picks it, as a click does.
            if resp.has_focus() {
                p.rect_stroke(
                    rect,
                    ecad_widgets::style::corner(radius::BUTTON),
                    Stroke::new(line::FOCUS_RING_PX, ecad_widgets::color(s.accent_text)),
                    StrokeKind::Outside,
                );
            }
            let inner = rect.shrink(space::M);
            let row_h = (inner.height() / 3.0).max(1.0);
            let row = |n: f32| egui::Rect::from_min_size(egui::pos2(inner.left(), inner.top() + n * row_h), vec2(inner.width(), row_h));
            ecad_widgets::table::cells::text(ui, row(0.0), &head, ecad_widgets::color(s.text), Align::Left);
            // The heat line: a bar of the heat loss against the capacity with the watts after it, or,
            // while that is not known, the words that say why.
            match (c.load, c.capacity) {
                (Some(u), Some(capacity)) => {
                    let watts =
                        tr!("power.list.heat_of_capacity", heat = least(c, c.heat_loss.round().to_string()), capacity = capacity.round().to_string());
                    let words_w = cell_w(ui, &watts);
                    let bar =
                        egui::Rect::from_min_max(row(1.0).min, egui::pos2((row(1.0).right() - words_w).max(row(1.0).left()), row(1.0).bottom()));
                    ecad_widgets::table::cells::meter(ui, bar, u / 100.0, 1.0, space::S);
                    let at = egui::Rect::from_min_max(egui::pos2(bar.right(), row(1.0).top()), row(1.0).max);
                    ecad_widgets::table::cells::text(ui, at, &watts, ecad_widgets::color(s.text), Align::Left);
                }
                _ => ecad_widgets::table::cells::text(ui, row(1.0), &heat_words, ecad_widgets::color(s.text_2), Align::Left),
            }
            let cooling = self.cooling_words(*id);
            ecad_widgets::table::cells::text(ui, row(2.0), &format!("{inside_words} \u{b7} {cooling}"), ecad_widgets::color(s.text_2), Align::Left);
            if resp.clicked() {
                clicked = Some(i);
            }
        }
        clicked
    }
}
