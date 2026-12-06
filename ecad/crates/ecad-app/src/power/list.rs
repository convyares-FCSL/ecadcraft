//! Project ▸ Power: the head's Current | Heat switch (at its left, after the tabs) and Peak and
//! Diversity toggles (with the head's actions), Current's source tree, and Heat's enclosure cards over
//! the heat sources table.
//!
//! **Update map:** none of its own. The load tree is the project's kept view (it keeps its own); the
//! sums, the rows and the heat budgets are worked out again from it after each commit, only while the
//! tab is shown, and when a toggle changes.

use ecad_text_macros::tr;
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
pub const RUNNING: ColumnId = ColumnId(4);
pub const PEAK: ColumnId = ColumnId(5);
pub const USED: ColumnId = ColumnId(6);
pub const CHECK: ColumnId = ColumnId(7);

pub const DEVICE: ColumnId = ColumnId(0);
pub(crate) const ENCLOSURE: ColumnId = ColumnId(1);
pub(crate) const PLACED: ColumnId = ColumnId(2);
pub const LOSS: ColumnId = ColumnId(3);
pub(crate) const LOAD: ColumnId = ColumnId(4);
pub(crate) const SCALING: ColumnId = ColumnId(5);
pub const HEAT: ColumnId = ColumnId(6);
pub(crate) const HEAT_CHECK: ColumnId = ColumnId(7);

/// The element names.
pub const TABLE: &str = "ecad.project.power.table";
pub const HEAT_SOURCES: &str = "ecad.project.power.heat.sources";
pub const MODE: &str = "ecad.project.power.mode";
pub const TOGGLE_PEAK: &str = "ecad.project.power.toggle.peak";
pub const TOGGLE_DIVERSITY: &str = "ecad.project.power.toggle.diversity";
/// A card's element name: this, a dot, its location code.
pub const CARD: &str = "ecad.project.power.heat.card";

/// The switch's two modes.
pub const MODES: [&str; 2] = ["Current", "Heat"];
pub const EMPTY: &str = "No sources yet. A fuse, MCB or power supply with a rated current, drawn with loads, appears here.";
pub const EMPTY_HEAT: &str = "No enclosures yet. Add a Panel layout page for a location (+ Page \u{25b8} Panel layout) to make one.";
/// Heat's table with enclosures but no device losing heat in them.
pub const EMPTY_HEAT_SOURCES: &str = "No heat sources yet. A device with its dissipation typed in its datasheet values appears here.";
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
        c if c.starts_with("above") || c == "peak over" || c == "heater short" => Tone::Warning,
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
}

impl CurrentSource {
    fn columns(peak: bool) -> Vec<Column> {
        let mut v = vec![
            Column::read(SOURCE.0, tr!("library.browser.source"), Width::Initial(160.0)),
            Column::read(TYPE.0, tr!("cables.editor.type"), Width::Initial(130.0)),
            Column::read(POTENTIAL.0, tr!("wires.detail.potential"), Width::Initial(90.0)),
            Column::read(CAPACITY.0, tr!("power.detail.capacity"), Width::Initial(90.0)).align(Align::Right),
            Column::read(RUNNING.0, tr!("power.detail.running"), Width::Initial(90.0)).align(Align::Right),
        ];
        if peak {
            v.push(Column::read(PEAK.0, tr!("power.detail.peak"), Width::Initial(90.0)).align(Align::Right));
        }
        v.push(Column::read(USED.0, tr!("reports.headers.used"), Width::Initial(150.0)));
        v.push(Column::read(CHECK.0, tr!("power.list.check"), Width::Remainder));
        v
    }

    /// The rows shown: every line but those under a folded one (every line while flat).
    fn refold(&mut self) {
        self.keys.clear();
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
            SOURCE if self.flat => Cell::Tree { depth: 0, open: None, text: r.source.clone() },
            SOURCE => Cell::Tree {
                depth: u16::try_from(r.depth).unwrap_or(u16::MAX),
                open: l.branches.then(|| !self.folded.contains(&l.key)),
                text: r.source.clone(),
            },
            TYPE => Cell::read(crate::text::label(&r.r#type)),
            POTENTIAL => Cell::read(r.potential.clone().unwrap_or_else(|| DASH.into())),
            CAPACITY => amps(r.capacity),
            RUNNING => amps(Some(r.running)),
            PEAK => amps(r.peak),
            USED => r.used.map_or(Cell::Empty, |u| Cell::Meter { value: u / 100.0, mark: self.warn }),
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
        let mut v = vec![Column::read(DEVICE.0, tr!("commands.actions.device"), Width::Initial(100.0))];
        if all {
            v.push(Column::read(ENCLOSURE.0, tr!("inspector.panel_page.enclosure"), Width::Initial(90.0)).groupable());
        }
        v.extend([
            Column::read(PLACED.0, tr!("power.list.placed"), Width::Initial(100.0)),
            Column::read(LOSS.0, tr!("power.list.loss_at_rated"), Width::Initial(110.0)).align(Align::Right),
            Column::read(LOAD.0, tr!("wires.rating.load"), Width::Initial(80.0)).align(Align::Right),
            Column::read(SCALING.0, tr!("power.list.scaling"), Width::Initial(90.0)),
            Column::read(HEAT.0, tr!("power.list.heat"), Width::Initial(90.0)).align(Align::Right),
            Column::read(HEAT_CHECK.0, tr!("power.list.check"), Width::Remainder),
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
            LOSS => r.loss.map_or_else(|| Cell::read(DASH), |w| Cell::Number(round(w), "W")),
            LOAD => r.load.map_or_else(|| Cell::read(DASH), |p| Cell::Number(p.round(), "%")),
            SCALING => Cell::read(scaling_words(src.scaling)),
            HEAT => Cell::Number(round(r.heat), "W"),
            HEAT_CHECK if src.no_loss() => Cell::Badge(tr!("power.list.no_loss_typed").into(), Tone::Neutral),
            HEAT_CHECK if src.from_efficiency => Cell::read(tr!("power.list.from_efficiency")),
            HEAT_CHECK => Cell::Empty,
            _ => Cell::Empty,
        }
    }
}

/// Project ▸ Power's state and its copies of the rows.
#[derive(Debug)]
pub struct PowerView {
    /// 0: Current, 1: Heat.
    pub mode: usize,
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
        Some(Face::Door) => tr!("power.list.door"),
        None => tr!("power.list.not_placed"),
    }
}

/// How a heat source's loss follows its load, in words.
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
    pub stand: ecad_model::objects::power::Stand,
}

impl CardSize {
    fn of(e: &ecad_model::objects::panel::Enclosure) -> Self {
        let n = |v: ecad_model::geometry::units::Mm| ecad_model::geometry::units::number_text(v.0, "");
        Self {
            dims: format!("{} \u{d7} {} \u{d7} {}", n(e.size.width), n(e.size.height), n(e.size.depth)),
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

/// A card's heat and inside lines, each one whole sentence with its values in it.
fn card_lines(c: &EnclosureRow) -> (String, String) {
    let heat = c.heat_in.round().to_string();
    let heat_words = match c.can_lose {
        Some(l) => tr!("power.list.heat_in_heat_w_of_lose", heat = heat, lose = l.round().to_string()),
        None => tr!("power.list.heat_in_heat_w_no_heat", heat = heat),
    };
    let limit = c.limit.to_string();
    let inside_words = match c.inside {
        Some(t) => tr!("power.list.inside_inside_c_of_limit_c", inside = format!("{t:.1}"), limit = limit),
        None => tr!("power.list.inside_not_known_limit_limit_c", limit = limit),
    };
    (heat_words, inside_words)
}

/// The titles of `cols`, to see whether they are in the language shown.
fn titles(cols: &[Column]) -> Vec<&'static str> {
    cols.iter().map(|c| c.title).collect()
}

impl PowerView {
    /// Enclosure `id`'s size and installation in words (empty when not known).
    pub fn size_words(&self, id: EnclosureId) -> String {
        self.sizes.get(&id).map(CardSize::words).unwrap_or_default()
    }

    /// The tables' names, empty words and column titles in the language shown now: built again
    /// when the language changed (the titles differ), not kept from the first frame.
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
        let (lines, budget, heat, warn, cards) = p.power(|doc, view| {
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
            (lines, b, (heat, heat_rows), warn, (cards, sizes))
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
        let (cards, sizes) = cards;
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
                    Severity::Info => Tone::Neutral,
                };
                (c.what(), tone)
            })
            .collect()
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
        self.card = self.cards.iter().position(|(id, _)| *id == e);
        self.seen = None;
    }

    /// The foot's counts.
    pub fn counts(&self) -> Vec<(String, Tone)> {
        if self.mode == 1 {
            // The selected card's counts, else every card's; devices with no loss count only where the
            // enclosure has heat data, as the Checks list counts them.
            let shown: Vec<&(EnclosureId, EnclosureRow)> = match self.card.and_then(|c| self.cards.get(c)) {
                Some(one) => vec![one],
                None => self.cards.iter().collect(),
            };
            let with_data = |id: &EnclosureId| self.heat_budgets.iter().any(|b| b.enclosure == *id && b.has_heat_data);
            let devices: usize = shown.iter().map(|(_, c)| c.devices).sum();
            let not_placed: usize = shown.iter().map(|(_, c)| c.not_placed).sum();
            let no_loss: usize = shown.iter().filter(|(id, _)| with_data(id)).map(|(_, c)| c.no_loss).sum();
            let watts: f64 = shown.iter().map(|(_, c)| c.heat_in).sum();
            let mut v = match shown.as_slice() {
                [(_, one)] if self.card.is_some() => vec![(format!("{}:", one.enclosure), Tone::Neutral)],
                _ => vec![(tr!("power.list.n_enclosure", n = self.cards.len() as u64), Tone::Neutral)],
            };
            v.push((tr!("workspace.frame.n_device", n = devices as u64), Tone::Neutral));
            if not_placed > 0 {
                v.push((tr!("power.list.n_not_placed", n = not_placed.to_string()), Tone::Neutral));
            }
            v.push((format!("{} W", (watts * 10.0).round() / 10.0), Tone::Neutral));
            if no_loss > 0 {
                v.push((tr!("power.list.n_with_no_dissipation_typed", n = no_loss.to_string()), Tone::Neutral));
            }
            return v;
        }
        let rows = || self.current.lines.iter().map(|l| &l.row);
        let above = rows().filter(|r| r.check.starts_with("above")).count();
        let over = rows().filter(|r| r.check == "over").count();
        let no_data: usize = self.budget.sources.values().map(|b| b.no_data).sum();
        let mut v = vec![(tr!("power.list.n_source", n = self.current.lines.len() as u64), Tone::Neutral)];
        if above > 0 {
            v.push((tr!("power.list.n_above_warn", n = above.to_string(), warn = (self.current.warn * 100.0).round().to_string()), Tone::Warning));
        }
        if over > 0 {
            v.push((tr!("power.list.n_over", n = over.to_string()), Tone::Error));
        }
        if no_data > 0 {
            v.push((tr!("power.list.n_load_with_no_data", n = no_data as u64), Tone::Neutral));
        }
        v
    }

    /// The rows shown as CSV.
    pub fn csv(&self) -> String {
        if self.mode == 1 { self.heat_table.csv(&self.heat) } else { self.table.csv(&self.current) }
    }

    /// The Current | Heat switch, at the left of the head after the tabs.
    pub fn switch(&mut self, ui: &mut egui::Ui) {
        let before = self.mode;
        let labels = [crate::text::label(MODES[0]), crate::text::label(MODES[1])];
        ecad_widgets::prim::Segmented::new(&mut self.mode, &labels).name(MODE).show(ui);
        if self.mode != before {
            self.seen = None;
        }
    }

    /// Current's Peak and Diversity toggles, laid out right to left (the head's actions are), so
    /// they read Peak, Diversity.
    pub fn head(&mut self, ui: &mut egui::Ui) {
        let s = ecad_widgets::SHELL;
        if self.mode == 0 {
            for (on, words, name) in
                [(&mut self.diversity, tr!("power.detail.diversity"), TOGGLE_DIVERSITY), (&mut self.peak, tr!("power.detail.peak"), TOGGLE_PEAK)]
            {
                ecad_widgets::control::Toggle::new(on, name).show(ui);
                ui.label(egui::RichText::new(words).size(ui_type::SMALL.size).color(ecad_widgets::color(s.text_2)));
                ui.add_space(space::S);
            }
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
                    TableEvent::Export(csv) => crate::workspace::copy_csv(ui, csv),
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
            if let TableEvent::Export(csv) = e {
                crate::workspace::copy_csv(ui, csv);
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
            let label_w = cell_w(ui, &heat_words).max(cell_w(ui, &inside_words));
            let meter_min = ecad_widgets::tokens::size::LABEL_COLUMN;
            let w = (ecad_widgets::tokens::size::DIALOG_S - space::XXL).max(cell_w(ui, &head).max(label_w + meter_min) + 2.0 * space::M);
            let (rect, resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
            let name = format!("{CARD}.{}", c.enclosure);
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, self.card == Some(i), &name));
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
            let half = label_w.max(inner.width() * 0.55).min(inner.width() - meter_min);
            let label_r = |n: f32| egui::Rect::from_min_size(row(n).min, vec2(half, row_h));
            let meter_r = |n: f32| egui::Rect::from_min_max(egui::pos2(inner.left() + half, row(n).top()), row(n).max);
            ecad_widgets::table::cells::text(ui, label_r(1.0), &heat_words, ecad_widgets::color(s.text_2), Align::Left);
            if let Some(u) = c.used {
                ecad_widgets::table::cells::meter(ui, meter_r(1.0), u / 100.0, 1.0, space::S);
            }
            ecad_widgets::table::cells::text(ui, label_r(2.0), &inside_words, ecad_widgets::color(s.text_2), Align::Left);
            // No meter while the limit is not above the ambient: Checks says so.
            if let Some(t) = c.inside.filter(|_| c.limit > c.ambient) {
                ecad_widgets::table::cells::meter(ui, meter_r(2.0), (t - c.ambient).max(0.0) / (c.limit - c.ambient), 1.0, space::S);
            }
            if resp.clicked() {
                clicked = Some(i);
            }
        }
        clicked
    }
}
