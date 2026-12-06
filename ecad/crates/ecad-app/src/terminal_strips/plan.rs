//! The terminal manager as a column set: the row model laid out
//! as a terminal plan, mirrored: inside columns right-aligned towards the strip, the strip in the
//! middle, outside columns left-aligned away from it. Only the editable fields are inputs:
//! Position and Label (`terminalblocklabel`), Rating on a fuse position (`setprop rating.<position>`); the
//! jumper bars are lanes beside the terminals. Everything else is read.
//!
//! **Update map.** The rows are the kept report models' strip rows (`ReportModels::strips`, kept from
//! each change's ops). Per strip, the revision it last changed at
//! (`Strips::changed_at`) is compared with the one the table last read: only strips that changed
//! (or appeared or went) have their rows re-read and patched. Every other commit: nothing. Full
//! rebuild only on first show, a reload of the models (`build_id`), or a new strip filter,
//! accessories switch or reference style.

use ecad_text_macros::tr;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use ecad_electrical::reports::kept::ReportModels;
use ecad_electrical::terminal_strips::commands::levels::{Terminalblocklabel, TerminalblocklabelParams};
use ecad_electrical::terminal_strips::strip_model::{BlockRow, PlanItem, SideCell, StripData};
use ecad_model::DeviceId;
use ecad_widgets::table::{Align, Cell, Changed, Column, ColumnId, Lane, LaneCell, Table, TableEvent, TableSource, Width};
use serde_json::json;

use crate::workspace::ListAction;

/// A row: its strip and its place in the strip's plan.
pub(crate) type BlockKey = (DeviceId, u32);

pub const STRIP: ColumnId = ColumnId(0);
pub const IN_TARGET: ColumnId = ColumnId(1);
pub const IN_WIRE: ColumnId = ColumnId(2);
pub const POSITION: ColumnId = ColumnId(3);
pub const LABEL: ColumnId = ColumnId(4);
pub const LEVEL: ColumnId = ColumnId(5);
pub(crate) const TYPE: ColumnId = ColumnId(6);
pub const RATING: ColumnId = ColumnId(7);
pub(crate) const JUMPER_BARS: ColumnId = ColumnId(8);
pub const OUT_WIRE: ColumnId = ColumnId(9);
pub const CABLE: ColumnId = ColumnId(10);
pub const CORE: ColumnId = ColumnId(11);
pub const OUT_TARGET: ColumnId = ColumnId(12);
pub const PLACE: ColumnId = ColumnId(13);

/// The columns, laid out as a terminal plan: inside (read from the
/// drawing, right-aligned towards the strip), the strip (what you set), outside (read, left-aligned
/// away from it). Each strip is a group of rows (grouped by [`STRIP`], which is not a column).
pub fn columns() -> Vec<Column> {
    vec![
        Column::read(PLACE.0, tr!("cables.detail.page"), Width::Initial(90.0)),
        Column::read(IN_TARGET.0, tr!("cables.list.from"), Width::Initial(150.0)).align(Align::Right),
        Column::read(IN_WIRE.0, tr!("cables.list.wire"), Width::Initial(100.0)).align(Align::Right),
        Column::read(JUMPER_BARS.0, tr!("inspector.device.jumper_bar"), Width::Initial(64.0)).unsorted(),
        Column::set(POSITION.0, tr!("commands.actions.terminal"), Width::Initial(80.0)).align(Align::Center),
        Column::set(LABEL.0, tr!("terminal_strips.plan.label"), Width::Initial(72.0)).align(Align::Center),
        Column::read(LEVEL.0, tr!("terminal_strips.detail.level"), Width::Initial(56.0)).align(Align::Center),
        Column::read(TYPE.0, tr!("terminal_strips.plan.type_and_part"), Width::Initial(170.0)).groupable(),
        Column::set(RATING.0, tr!("devices.rating"), Width::Initial(90.0)).align(Align::Center),
        Column::read(OUT_WIRE.0, tr!("cables.list.wire"), Width::Initial(100.0)),
        Column::read(CABLE.0, tr!("cables.list.cable"), Width::Initial(90.0)),
        Column::read(CORE.0, tr!("cables.list.core"), Width::Initial(80.0)),
        Column::read(OUT_TARGET.0, tr!("cables.list.to"), Width::Remainder),
    ]
}

/// The band captions over the plan's three parts.
pub fn bands() -> Vec<ecad_widgets::table::Band> {
    use ecad_widgets::table::Band;
    vec![
        Band { caption: tr!("terminal_strips.plan.inside_panel_side_read_from_the"), first: PLACE, last: JUMPER_BARS },
        Band { caption: tr!("terminal_strips.plan.the_strip_what_you_set"), first: POSITION, last: RATING },
        Band { caption: tr!("terminal_strips.plan.outside_field_side_read_from_the"), first: OUT_WIRE, last: OUT_TARGET },
    ]
}

/// One plan row, copied from the strip model.
#[derive(Debug, Clone, PartialEq)]
pub enum PlanRow {
    /// A level of a position.
    Block {
        tag: String,
        row: Box<BlockRow>,
        /// The first row of its position (the Position cell is an input only there).
        first: bool,
        marker: bool,
        lanes: LaneCell,
        place: String,
    },
    /// An accessory in a gap.
    Gap { tag: String, mark: String, words: String },
}

/// The terminal plan as a table source.
#[derive(Debug)]
pub struct TerminalStripPlanSource {
    cols: Vec<Column>,
    keys: Vec<BlockKey>,
    rows: HashMap<BlockKey, PlanRow>,
    /// Each strip's keys, in plan order.
    by_strip: BTreeMap<DeviceId, Vec<BlockKey>>,
}

impl Default for TerminalStripPlanSource {
    fn default() -> Self {
        Self { cols: columns(), keys: Vec::new(), rows: HashMap::new(), by_strip: BTreeMap::new() }
    }
}

fn side(cells: &[SideCell], f: fn(&SideCell) -> Option<String>) -> String {
    cells.iter().map(|c| f(c).unwrap_or_else(|| "?".into())).collect::<Vec<_>>().join(", ")
}

/// Strip `s`'s plan rows.
fn plan_rows(s: &StripData, accessories: bool, style: ecad_model::ReferenceStyle) -> Vec<PlanRow> {
    let mut out = Vec::new();
    for item in s.plan(accessories) {
        match item {
            PlanItem::Gap { acc, .. } => {
                let words = if acc == ecad_electrical::terminal_strips::accessories::Acc::StripLabel {
                    tr!("terminal_strips.plan.strip_label_tag", tag = s.tag.to_string())
                } else {
                    acc.words().to_string()
                };
                out.push(PlanRow::Gap { tag: s.tag.clone(), mark: acc.mark().to_string(), words });
            }
            PlanItem::Block(i, r) => {
                let pi = s.position_index(i);
                let at = s.jumper_bars_at(i);
                let n = at.iter().map(|(l, _)| l.lane + 1).max().unwrap_or(0);
                let mut lanes: Vec<Option<Lane>> = vec![None; n];
                for (l, on) in &at {
                    if let Some(slot) = lanes.get_mut(l.lane) {
                        *slot = Some(Lane { on: *on, up: pi > l.first, down: pi < l.last });
                    }
                }
                let text = r.bridge_group.map_or_else(String::new, |g| format!("\u{25cf} {g}"));
                out.push(PlanRow::Block {
                    tag: s.tag.clone(),
                    first: s.first_of_position(i),
                    marker: s.acc.markers.contains(&r.label),
                    lanes: LaneCell { lanes, text },
                    place: r.place.as_ref().map(|p| p.text(style)).unwrap_or_default(),
                    row: Box::new(r.clone()),
                });
            }
        }
    }
    out
}

impl TerminalStripPlanSource {
    pub fn row(&self, k: BlockKey) -> Option<&PlanRow> {
        self.rows.get(&k)
    }

    /// Replace strip `c`'s rows with `rows` (none: the strip went). Returns the keys touched: its
    /// old and new rows.
    fn set_strip(&mut self, c: DeviceId, rows: Vec<PlanRow>) -> Vec<BlockKey> {
        let mut touched = self.by_strip.remove(&c).unwrap_or_default();
        for k in &touched {
            self.rows.remove(k);
        }
        let keys: Vec<BlockKey> = (0..rows.len()).map(|i| (c, u32::try_from(i).unwrap_or(u32::MAX))).collect();
        for (k, r) in keys.iter().zip(rows) {
            self.rows.insert(*k, r);
        }
        touched.extend(keys.iter().copied());
        if !keys.is_empty() {
            self.by_strip.insert(c, keys);
        }
        touched.sort();
        touched.dedup();
        touched
    }

    /// The strips in `order` (tag order), their keys laid end to end.
    fn order(&mut self, order: &[DeviceId]) {
        self.keys = order.iter().filter_map(|c| self.by_strip.get(c)).flatten().copied().collect();
    }
}

impl TableSource for TerminalStripPlanSource {
    type Key = BlockKey;

    fn columns(&self) -> &[Column] {
        &self.cols
    }

    fn keys(&self) -> &[BlockKey] {
        &self.keys
    }

    fn contains(&self, key: BlockKey) -> bool {
        self.rows.contains_key(&key)
    }

    fn cell(&self, key: BlockKey, col: ColumnId) -> Cell {
        let Some(r) = self.rows.get(&key) else { return Cell::Empty };
        let (tag, row, first, marker, lanes, place) = match r {
            PlanRow::Gap { tag, mark, words } => {
                return match col {
                    STRIP => Cell::read(tag.clone()),
                    POSITION => Cell::read(mark.clone()),
                    LABEL => Cell::read(words.clone()),
                    _ => Cell::Empty,
                };
            }
            PlanRow::Block { tag, row, first, marker, lanes, place } => (tag, row, *first, *marker, lanes, place),
        };
        let drawn = row.connection_point.is_some();
        let cable = |c: &SideCell| c.cable.as_ref().map(|(_, t)| t.clone().unwrap_or_else(|| "?".into()));
        match col {
            STRIP => Cell::read(tag.clone()),
            IN_TARGET => Cell::read(side(&row.inside, |c| c.target.clone())),
            IN_WIRE => Cell::read(side(&row.inside, |c| c.wire.clone())),
            POSITION if first && drawn => Cell::Input(row.label.clone()),
            POSITION if first => Cell::read(format!("{}{}", row.label, if marker { " \u{25ad}" } else { "" })),
            POSITION => Cell::Empty,
            LABEL if drawn => Cell::Input(row.shown.clone()),
            LABEL => Cell::read(format!("{} ({})", row.shown, row.state())),
            LEVEL => Cell::read(row.level_name.clone()),
            TYPE => Cell::read(row.ty.name),
            RATING if row.breaks() && first => Cell::Input(row.rating.clone().unwrap_or_default()),
            RATING => Cell::Empty,
            JUMPER_BARS => Cell::Lanes(lanes.clone()),
            OUT_WIRE => Cell::read(side(&row.outside, |c| c.wire.clone())),
            CABLE => Cell::read(row.outside.iter().filter_map(cable).collect::<Vec<_>>().join(", ")),
            CORE => Cell::read(
                row.outside.iter().filter(|c| c.cable.is_some()).map(|c| c.core.clone().unwrap_or_else(|| "?".into())).collect::<Vec<_>>().join(", "),
            ),
            OUT_TARGET => Cell::read(side(&row.outside, |c| c.target.clone())),
            PLACE => Cell::Read { text: place.clone(), go: row.go.is_some() },
            _ => Cell::Empty,
        }
    }

    fn row_label(&self, key: BlockKey, _: &ecad_widgets::table::Words) -> String {
        match self.rows.get(&key) {
            Some(PlanRow::Block { tag, row, .. }) => {
                tr!("terminal_strips.plan.terminal_tag_shown", tag = tag.to_string(), shown = row.shown.to_string())
            }
            Some(PlanRow::Gap { tag, words, .. }) => {
                tr!("terminal_strips.plan.accessory_tag_words", tag = tag.to_string(), words = words.to_string())
            }
            None => String::new(),
        }
    }
}

/// The command line an edit of `col` on `row` (of strip `c`) runs, `value` trimmed.
pub fn edit_line(c: DeviceId, row: &BlockRow, col: ColumnId, value: &str) -> Option<String> {
    let v = value.trim();
    let strip = c.hex();
    match col {
        POSITION => label_line(TerminalblocklabelParams {
            strip: Some(c),
            at: Some(row.label.clone()),
            position: Some(v.to_string()),
            ..TerminalblocklabelParams::default()
        }),
        LABEL => label_line(TerminalblocklabelParams {
            strip: Some(c),
            at: Some(row.label.clone()),
            level: Some(u64::from(row.level)),
            text: Some((!v.is_empty()).then(|| v.to_string())),
            ..TerminalblocklabelParams::default()
        }),
        RATING => {
            let value = if v.is_empty() { serde_json::Value::Null } else { json!(v) };
            Some(format!("setprop {}", json!({"device": strip, "key": format!("rating.{}", row.label), "value": value})))
        }
        _ => None,
    }
}

/// The `terminalblocklabel` line of `params`.
fn label_line(params: TerminalblocklabelParams) -> Option<String> {
    ecad_engine::commands::line::<Terminalblocklabel>(&params).ok()
}

/// Reports ▸ Terminals: the source, the table and what it last read.
#[derive(Debug)]
pub struct TerminalStripPlanView {
    pub source: TerminalStripPlanSource,
    pub table: Table<BlockKey>,
    /// (project serial, models build, strip filter, accessories, reference style) of the build.
    built: Option<(u64, u64, Option<DeviceId>, bool, u64)>,
    /// The strips revision last read, and each strip's own.
    revision: u64,
    strips: BTreeMap<DeviceId, u64>,
    /// The cell whose edit is running (its refusal goes under it).
    pending: Option<(BlockKey, ColumnId)>,
    /// Rebuilds and patched keys (tests).
    pub rebuilds: u64,
}

impl Default for TerminalStripPlanView {
    fn default() -> Self {
        let mut table = Table::new("ecad.terminal_blocks", tr!("reports.panel.terminals"));
        table.empty = tr!("reports.panel.no_terminal_strips_yet");
        // The plan's bands, a group of rows per strip.
        table.bands = bands();
        table.view.set_group(&TerminalStripPlanSource::default(), Some(STRIP));
        Self { source: TerminalStripPlanSource::default(), table, built: None, revision: 0, strips: BTreeMap::new(), pending: None, rebuilds: 0 }
    }
}

impl TerminalStripPlanView {
    /// Forget what was read: the next sync rebuilds.
    pub fn invalidate(&mut self) {
        self.built = None;
    }

    /// Bring the view up to date with the models (the update map in the module docs).
    pub fn sync(&mut self, serial: u64, o: &ReportModels, strip: Option<DeviceId>, accessories: bool, style: ecad_model::ReferenceStyle) {
        let key = (serial, o.build_id, strip, accessories, style as u64);
        let shown: Vec<&StripData> = match strip {
            Some(c) => o.strips.get(c).into_iter().collect(),
            None => o.strips.sorted(),
        };
        let order: Vec<DeviceId> = shown.iter().map(|s| s.component).collect();
        if self.built != Some(key) {
            self.source = TerminalStripPlanSource::default();
            for s in &shown {
                self.source.set_strip(s.component, plan_rows(s, accessories, style));
            }
            self.source.order(&order);
            self.strips = shown.iter().map(|s| (s.component, o.strips.changed_at(Some(s.component)))).collect();
            self.revision = o.strips.revision;
            self.built = Some(key);
            self.rebuilds += 1;
            self.table.update(&self.source, Changed::All);
            if strip.is_none() && self.table.view.group_by().is_none() && order.len() > 1 {
                self.table.view.set_group(&self.source, Some(STRIP));
            }
            return;
        }
        if o.strips.revision == self.revision {
            return;
        }
        self.revision = o.strips.revision;
        let mut touched = Vec::new();
        let now: BTreeSet<DeviceId> = order.iter().copied().collect();
        for s in &shown {
            let at = o.strips.changed_at(Some(s.component));
            if self.strips.get(&s.component) != Some(&at) {
                self.strips.insert(s.component, at);
                touched.extend(self.source.set_strip(s.component, plan_rows(s, accessories, style)));
            }
        }
        let gone: Vec<DeviceId> = self.strips.keys().copied().filter(|c| !now.contains(c)).collect();
        for c in gone {
            self.strips.remove(&c);
            touched.extend(self.source.set_strip(c, Vec::new()));
        }
        if touched.is_empty() {
            return;
        }
        self.source.order(&order);
        self.table.update(&self.source, Changed::Keys(touched));
    }

    /// The result of the last edit's command: a refusal shows under its cell.
    pub fn ran(&mut self, refusal: Option<String>) {
        if let (Some((k, col)), Some(msg)) = (self.pending.take(), refusal) {
            self.table.refuse(k, col, msg);
        }
    }

    /// Draw the table. Returns what it asks for.
    pub fn show(&mut self, ui: &mut eframe::egui::Ui, writable: bool) -> Vec<ListAction> {
        let mut out = Vec::new();
        for e in self.table.show(ui, &self.source) {
            match e {
                TableEvent::Commit { key, col, value } if writable => {
                    if let Some(PlanRow::Block { row, .. }) = self.source.row(key)
                        && let Some(line) = edit_line(key.0, row, col, &value)
                    {
                        self.pending = Some((key, col));
                        out.push(ListAction::Run(line));
                    }
                }
                TableEvent::GoTo { key, .. } | TableEvent::Open(key) => {
                    if let Some(PlanRow::Block { row, .. }) = self.source.row(key)
                        && let Some((pg, at)) = row.go
                    {
                        out.push(ListAction::GoTo(pg, at));
                    }
                }
                TableEvent::Export(csv) => crate::workspace::copy_csv(ui, csv),
                TableEvent::Commit { .. } | TableEvent::Selected(_) | TableEvent::Button { .. } => {}
            }
        }
        out
    }
}
