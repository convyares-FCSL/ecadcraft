//! The terminal manager as a column set: the row model laid out
//! as a terminal plan, mirrored: clamp 1's columns right-aligned towards the strip, the strip in the
//! middle, clamp 2's columns left-aligned away from it. Only the editable fields are inputs, each where it takes something:
//! Position and Label (`terminalblocklabel`), Level and Type (`stripposition`), Rating on a drawn fuse position
//! (`setprop rating.<position>`). Position, Level and Type are for every terminal picked. The jumper bars are lanes beside
//! the terminals. Everything else is read.
//!
//! **Update map.** The rows are the report models' strip rows (`ReportModels::strips`), once they are worked out again. Only
//! the strips whose rows differ (or that appeared or went) are patched in the table. Full rebuild only on first show, or a
//! new strip filter, accessories switch or reference style.

use crate::checks::column::Checked as _;
use ecad_electrical::checks::About;
use ecad_text_macros::{en, tr};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use ecad_electrical::commands::input::Said;
use ecad_electrical::reports::kept::ReportModels;
use ecad_electrical::symbols::StarterKey;
use ecad_electrical::terminal_strips::commands::accessories::{JumperBarParam, JumperParams, Jumperbar, WordsParam};
use ecad_electrical::terminal_strips::commands::edit::{PositionEdit, Stripposition, StrippositionParams};
use ecad_electrical::terminal_strips::commands::levels::{Terminalblocklabel, TerminalblocklabelParams};
use ecad_electrical::terminal_strips::strip_model::{BlockRow, OpenLine, PlanItem, SideCell, StripData};
use ecad_electrical::terminal_strips::terminal_blocks as tt;
use ecad_model::objects::parts::PartLine;
use ecad_model::{DeviceId, StripItemId};
use ecad_widgets::pick::{PickItem, PickList};
use ecad_widgets::table::{
    Align, Cell, Changed, Column, ColumnId, GroupHead, Landing, Lane, LaneCell, MenuItem, Table, TableEvent, TableSource, TerminalCell, Width,
};
use serde_json::json;

use crate::commands::ribbon::{RowRun, TerminalsPart, TerminalsRun};
use crate::reports::report::{Lists, Names, user_cell, user_columns, user_field};
use crate::workspace::ListAction;

/// A row: its strip and its place in the strip's plan.
pub(crate) type BlockKey = (DeviceId, u32);

pub const STRIP: ColumnId = ColumnId(0);
pub const IN_TARGET: ColumnId = ColumnId(1);
pub const IN_WIRE: ColumnId = ColumnId(2);
pub const POSITION: ColumnId = ColumnId(3);
pub const LABEL: ColumnId = ColumnId(4);
pub const LEVEL: ColumnId = ColumnId(5);
pub const TYPE: ColumnId = ColumnId(6);
pub const RATING: ColumnId = ColumnId(7);
pub(crate) const JUMPER_BARS: ColumnId = ColumnId(8);
pub const OUT_WIRE: ColumnId = ColumnId(9);
pub const CABLE: ColumnId = ColumnId(10);
pub const CORE: ColumnId = ColumnId(11);
pub const OUT_TARGET: ColumnId = ColumnId(12);
pub const PLACE: ColumnId = ColumnId(13);
/// The accessories on a position (a marker, a fuse with its rating) and, on a gap row, what is in the gap.
pub const ACCESSORY: ColumnId = ColumnId(14);
/// The cable and core on the strip's other side (either side can be wired or cabled).
pub const IN_CABLE: ColumnId = ColumnId(15);
pub const IN_CORE: ColumnId = ColumnId(16);
/// The room left, empty.
pub const REST: ColumnId = ColumnId(17);
/// What the terminal is bought as: its own part number, else its type's.
pub const PART: ColumnId = ColumnId(18);
/// The cross-section of the wires on each side.
pub const IN_SIZE: ColumnId = ColumnId(19);
pub const OUT_SIZE: ColumnId = ColumnId(20);
/// The sizes of wire the terminal takes, as its part says.
pub const TERMINAL_SIZE: ColumnId = ColumnId(21);
pub(crate) const POTENTIAL: ColumnId = ColumnId(22);
/// Drawn, free or spare.
pub(crate) const STATE: ColumnId = ColumnId(23);
/// The rest of what it is bought as.
pub(crate) const DESCRIPTION: ColumnId = ColumnId(24);
pub(crate) const MANUFACTURER: ColumnId = ColumnId(25);
pub(crate) const SUPPLIER: ColumnId = ColumnId(26);
pub(crate) const SUPPLIER_PART: ColumnId = ColumnId(27);

/// The columns, in the order a terminal is wired: what clamp 1 goes to and its wire (right-aligned towards the terminal), the
/// terminal with the sizes it takes and its jumper bars, clamp 2's wire and what it goes to (left-aligned away from it), then what the
/// terminal is. Each strip is a group of rows (grouped by [`STRIP`], which is not a column).
/// The user fields of a terminal that have a name in `names` are ticked where they are wanted.
pub fn columns(names: &Names, lists: &Lists) -> Vec<Column> {
    use ecad_model::objects::fields::{FieldId, Object};
    let mut cols = vec![
        // Each side of the strip the same: what it goes to, its cable and core, its wire. Neither side is
        // assumed to be wires or a cable.
        Column::read(PLACE.0, en!("cables.detail.page"), Width::Initial(80.0)),
        Column::read(IN_TARGET.0, en!("cables.list.from"), Width::Initial(130.0)).align(Align::Right),
        Column::read(IN_CABLE.0, en!("cables.list.cable"), Width::Initial(70.0)).long(en!("terminal_strips.plan.from_cable")).align(Align::Right),
        Column::read(IN_CORE.0, en!("cables.list.core"), Width::Initial(60.0)).long(en!("terminal_strips.plan.from_core")).align(Align::Right),
        Column::read(IN_WIRE.0, en!("cables.list.wire"), Width::Initial(80.0)).long(en!("terminal_strips.plan.from_wire")).align(Align::Right),
        Column::read(IN_SIZE.0, en!("cables.list.size"), Width::Initial(60.0)).long(en!("terminal_strips.plan.from_size")).align(Align::Right),
        // The strip drawn: each terminal with its rings, its levels, PE in green and yellow.
        Column::set(POSITION.0, en!("commands.actions.terminal"), Width::Initial(140.0)).stays().align(Align::Center),
        Column::read(TERMINAL_SIZE.0, en!("terminal_strips.plan.terminal_size"), Width::Initial(100.0)),
        Column::read(JUMPER_BARS.0, en!("terminal_strips.plan.jumper_bars_bridges"), Width::Initial(130.0)),
        Column::read(OUT_WIRE.0, en!("cables.list.wire"), Width::Initial(80.0)).long(en!("terminal_strips.plan.to_wire")),
        Column::read(OUT_SIZE.0, en!("cables.list.size"), Width::Initial(60.0)).long(en!("terminal_strips.plan.to_size")),
        Column::read(CORE.0, en!("cables.list.core"), Width::Initial(60.0)).long(en!("terminal_strips.plan.to_core")),
        Column::read(CABLE.0, en!("cables.list.cable"), Width::Initial(70.0)).long(en!("terminal_strips.plan.to_cable")),
        Column::read(OUT_TARGET.0, en!("cables.list.to"), Width::Initial(130.0)),
        Column::pick(LEVEL.0, en!("terminal_strips.detail.level"), Width::Initial(70.0)),
        Column::pick(TYPE.0, en!("terminal_strips.detail.terminal_type"), Width::Initial(180.0)).groupable(),
        Column::read(PART.0, FieldId::StripNumber.label(), Width::Initial(130.0)).groupable(),
        Column::read(ACCESSORY.0, en!("commands.actions.accessory"), Width::Initial(100.0)),
        // Added where they are wanted.
        Column::set(LABEL.0, en!("terminal_strips.plan.label"), Width::Initial(100.0)).off_until_ticked(),
        Column::set(RATING.0, en!("devices.rating"), Width::Initial(100.0)).off_until_ticked(),
        Column::read(POTENTIAL.0, en!("wires.detail.potential"), Width::Initial(100.0)).groupable().off_until_ticked(),
        Column::read(STATE.0, en!("plc.list.state"), Width::Initial(80.0)).groupable().off_until_ticked(),
        Column::read(DESCRIPTION.0, en!("cables.editor.description"), Width::Initial(180.0)).off_until_ticked(),
        Column::read(MANUFACTURER.0, FieldId::StripMaker.label(), Width::Initial(130.0)).groupable().off_until_ticked(),
        Column::read(SUPPLIER.0, FieldId::StripSupplier.label(), Width::Initial(130.0)).groupable().off_until_ticked(),
        Column::read(SUPPLIER_PART.0, FieldId::StripOrderCode.label(), Width::Initial(130.0)).off_until_ticked(),
        crate::checks::column::column(),
        Column::read(REST.0, "", Width::Remainder).holds(ecad_widgets::table::Holds::Page),
    ];
    // Before the checks and the room left.
    let at = cols.len().saturating_sub(2);
    cols.splice(at..at, user_columns(Object::TerminalBlock, names, Some(lists)));
    cols
}

/// A jumper bar on a plan row.
#[derive(Debug, Clone, PartialEq)]
pub struct BarHere {
    pub n: u32,
    /// The positions it joins, as shown (`1-4`).
    pub text: String,
    /// Whether the schematic pages draw it.
    pub shown: bool,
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
        /// How it is drawn in the strip column.
        term: TerminalCell,
        /// What it is bought as: its own part, else its type's.
        part: Arc<PartLine>,
        /// The jumper bars on this level.
        bars: Vec<BarHere>,
        /// Whether a terminal plan goes on to a new sheet at its position; `None` for the first, which starts one anyway.
        new_sheet: Option<bool>,
    },
    /// An accessory in a gap.
    Gap {
        tag: String,
        mark: String,
        words: String,
        /// Its gap (`start`, `end` or the position it follows) and which accessory.
        gap: String,
        acc: ecad_electrical::terminal_strips::accessories::Acc,
    },
}

/// The terminal plan as a table source.
#[derive(Debug)]
pub struct TerminalStripPlanSource {
    cols: Vec<Column>,
    /// What a user field with a list offers.
    lists: Lists,
    keys: Vec<BlockKey>,
    rows: HashMap<BlockKey, PlanRow>,
    /// Each strip's keys, in plan order.
    by_strip: BTreeMap<DeviceId, Vec<BlockKey>>,
    /// Each strip's header line, by its tag (the group the rows are under).
    heads: HashMap<String, GroupHead>,
    /// Whether the project can be edited, and the rows picked: what a row's menu goes by.
    writable: bool,
    checks: crate::checks::column::RowChecks,
    picked: Vec<BlockKey>,
}

impl crate::checks::column::Checked for TerminalStripPlanSource {
    crate::checks::column::kept!();
    fn about(&self, key: BlockKey) -> Vec<About> {
        match self.rows.get(&key) {
            Some(PlanRow::Block { row, .. }) => row.points.iter().copied().map(About::ConnectionPoint).collect(),
            _ => Vec::new(),
        }
    }
    fn called(&self, key: BlockKey) -> String {
        match self.rows.get(&key) {
            Some(PlanRow::Block { tag, row, .. }) => format!("{tag}:{}", row.shown),
            _ => String::new(),
        }
    }
}

impl Default for TerminalStripPlanSource {
    fn default() -> Self {
        Self {
            cols: columns(&Names::new(), &Lists::new()),
            lists: Lists::new(),
            keys: Vec::new(),
            rows: HashMap::new(),
            by_strip: BTreeMap::new(),
            heads: HashMap::new(),
            writable: false,
            checks: Default::default(),
            picked: Vec::new(),
        }
    }
}

fn side(cells: Vec<&SideCell>, f: fn(&SideCell) -> Option<String>) -> String {
    let said: Vec<String> = cells.into_iter().map(|c| f(c).unwrap_or_else(|| "?".into())).collect();
    if said.iter().all(String::is_empty) {
        return String::new();
    }
    // Beside others, one with nothing due keeps its place.
    let dash = |s: String| if s.is_empty() { crate::reports::report::DASH.to_string() } else { s };
    said.into_iter().map(dash).collect::<Vec<_>>().join(", ")
}

/// A conductor's wire number, with its clamp from the third on.
fn number(c: &SideCell) -> Option<String> {
    c.number_said().map(|t| crate::text::said(&t))
}

/// A conductor's cross-section; blank where nothing gives one.
fn size(c: &SideCell) -> Option<String> {
    Some(c.size.clone().unwrap_or_default())
}

/// What column `col` says of what a terminal is bought as; `None` for a column of something else.
fn of_part(part: &PartLine, col: ColumnId) -> Option<String> {
    let text = |v: Option<&str>| Some(v.unwrap_or_default().to_string());
    match col {
        PART => text(part.manufacturer_part_no()),
        TERMINAL_SIZE => Some(part.wire_sizes.map(|r| r.to_string()).unwrap_or_default()),
        DESCRIPTION => text(part.description.as_ref().map(|d| d.as_str())),
        MANUFACTURER => text(part.manufacturer()),
        SUPPLIER => text(part.supplier()),
        SUPPLIER_PART => text(part.supplier_part_no()),
        _ => None,
    }
}

/// Strip `s`'s plan rows.
fn plan_rows(s: &StripData, accessories: bool, style: ecad_model::ReferenceStyle) -> Vec<PlanRow> {
    let mut out = Vec::new();
    // The levels of each position, to number and join them; the strip's first and last row, for the rail.
    let mut levels: HashMap<&str, u32> = HashMap::new();
    for r in &s.rows {
        let n = levels.entry(r.label.as_str()).or_default();
        *n = (*n).max(r.level);
    }
    let by_type: Vec<_> = s.types.iter().map(|t| (t.ty, Arc::new(t.line.clone()))).collect();
    let sheets_at: BTreeSet<&str> = s.rows.iter().filter(|r| r.new_sheet).map(|r| r.label.as_str()).collect();
    let first_row = s.rows.first().map(|r| (r.label.clone(), r.level));
    let last_row = s.rows.last().map(|r| (r.label.clone(), r.level));
    let earth = crate::wires::colour::swatch("GNYE").and_then(|c| c.dashes.map(|b| (c.solid, b)));
    for item in s.plan(accessories) {
        match item {
            PlanItem::Gap { gap, acc } => {
                let words = if *acc == ecad_electrical::terminal_strips::accessories::Acc::Gap(ecad_model::objects::devices::GapItem::StripLabel) {
                    tr!("terminal_strips.plan.strip_label_tag", tag = s.tag.to_string())
                } else {
                    crate::text::said(&acc.words())
                };
                out.push(PlanRow::Gap { tag: s.tag.clone(), mark: acc.mark().to_string(), words, gap: gap.to_string(), acc: acc.clone() });
            }
            PlanItem::Block(i, r) => {
                let at = s.jumper_bars_at(i);
                let n = at.iter().map(|(l, _)| l.lane + 1).max().unwrap_or(0);
                let mut lanes: Vec<Option<Lane>> = vec![None; n];
                for (l, on) in &at {
                    if let Some(slot) = lanes.get_mut(l.lane) {
                        *slot = Some(Lane { on: *on, up: l.rows().is_some_and(|r| i > r.0), down: l.rows().is_some_and(|r| i < r.1) });
                    }
                }
                // Where the terminal breaks the net, the clamp each bar is on; then the bridges, each with its clamp there.
                let on_clamp = |clamps: String| tr!("terminal_strips.plan.on_clamp", clamps = clamps);
                let bridge = |(g, clamps): (usize, Option<String>)| match clamps {
                    Some(c) => format!("{} {}", tr!("terminal_strips.detail.bridge_g", g = g.to_string()), on_clamp(c)),
                    None => tr!("terminal_strips.detail.bridge_g", g = g.to_string()),
                };
                // A bar the pages do not draw, said once, on its first terminal.
                let hidden = at.iter().filter(|(l, on)| *on && !l.shown && l.rows().is_none_or(|(first, _)| first == i));
                let hidden = hidden.map(|(l, _)| tr!("terminal_strips.plan.bar_hidden", bar = l.text.clone()));
                let text = s.bar_clamps(i).map(on_clamp).into_iter().chain(r.bridge_clamps().map(bridge)).chain(hidden).collect::<Vec<_>>().join(" ");
                out.push(PlanRow::Block {
                    tag: s.tag.clone(),
                    bars: at.iter().filter(|(_, on)| *on).map(|(l, _)| BarHere { n: l.n, text: l.text.clone(), shown: l.shown }).collect(),
                    first: s.first_of_position(i),
                    new_sheet: first_row.as_ref().is_some_and(|(l, _)| *l != r.label).then(|| sheets_at.contains(r.label.as_str())),
                    marker: s.acc.markers.contains(&r.label),
                    lanes: LaneCell { lanes, text },
                    place: r.place.as_ref().map(|p| p.text(style)).unwrap_or_default(),
                    part: match &r.part {
                        Some(own) => Arc::new((**own).clone()),
                        None => by_type.iter().find(|(ty, _)| std::ptr::eq(*ty, r.ty)).map(|(_, p)| p.clone()).unwrap_or_default(),
                    },
                    term: {
                        let n = levels.get(r.label.as_str()).copied().unwrap_or(1);
                        let at = Some((r.label.clone(), r.level));
                        TerminalCell {
                            label: r.shown.clone(),
                            typed: Some(r.label.clone()),
                            level: (n > 1).then(|| format!("{}.{}", r.label, r.level)),
                            pe: if r.pe { earth } else { None },
                            first: at == first_row,
                            last: at == last_row,
                            joins_next: r.level < n,
                            faint: r.connection_point.is_none(),
                            // The position's number or name is typed on its first level.
                            editable: s.first_of_position(i),
                        }
                    },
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

    /// Strip `c`'s rows, in plan order.
    pub(crate) fn strip_rows(&self, c: DeviceId) -> impl Iterator<Item = (BlockKey, &PlanRow)> {
        self.by_strip.get(&c).into_iter().flatten().filter_map(|k| Some((*k, self.rows.get(k)?)))
    }

    /// Replace strip `c`'s rows with `rows` (none: the strip went). Returns the keys touched: its
    /// old and new rows.
    /// Whether strip `c` shows `rows` under `head` already.
    fn holds(&self, c: DeviceId, rows: &[PlanRow], head: &GroupHead) -> bool {
        let keys = self.by_strip.get(&c).map(Vec::as_slice).unwrap_or_default();
        keys.len() == rows.len() && keys.iter().zip(rows).all(|(k, r)| self.rows.get(k) == Some(r)) && self.heads.get(&head.title) == Some(head)
    }

    fn set_strip(&mut self, c: DeviceId, rows: Vec<PlanRow>, head: Option<GroupHead>) -> Vec<BlockKey> {
        if let Some(h) = head {
            self.heads.insert(h.title.clone(), h);
        }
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

    /// What row `k`'s menu offers, and what each item does: on every row picked when `k` is one of them, else on `k` alone.
    /// What goes by its words with one terminal (a line to join, a bar to hide, a sheet's start) is for `k`.
    fn offered(&self, k: BlockKey) -> Vec<(MenuItem, ListAction)> {
        use RowRun::{Delete, ItsPage};
        let one = [k];
        let rows = if self.picked.contains(&k) { self.picked.as_slice() } else { &one };
        let item = |words: &str, run: TerminalsRun| {
            let reads = matches!(run, TerminalsRun::Row(_, ItsPage));
            let why = if self.writable || reads { self.refuses(run, rows) } else { Some(crate::text::label(crate::commands::actions::READ_ONLY)) };
            let key = matches!(run, TerminalsRun::Row(_, Delete)).then(|| crate::shell::keymap::first_words("action.delete")).flatten();
            (MenuItem { label: words.to_string(), greyed: why.map(str::to_string), key }, ListAction::Terminals(run, None))
        };
        let add_accessory = item(tr!("terminal_strips.menu.add_an_accessory"), TerminalsRun::Accessory);
        let delete = |part| item(tr!("commands.actions.delete"), TerminalsRun::Row(part, Delete));
        let Some(PlanRow::Block { row, new_sheet, bars, .. }) = self.rows.get(&k) else {
            return vec![add_accessory, delete(TerminalsPart::Accessory)];
        };
        let bar = if self.blocks(rows).len() > 1 {
            item(tr!("terminal_strips.menu.jumper_bar_on_the_picked"), TerminalsRun::JumperBar)
        } else {
            item(tr!("terminal_strips.menu.jumper_bar_to_the_next"), TerminalsRun::JumperToNext)
        };
        let (level_words, level) = parted(row);
        let mut out = vec![
            item(tr!("terminal_strips.menu.add_a_terminal_before"), TerminalsRun::InsertBefore),
            item(tr!("terminal_strips.menu.add_a_terminal_after"), TerminalsRun::Insert),
            add_accessory,
            bar,
            item(tr!("shell.ribbon.remove_jumper_bar"), TerminalsRun::RemoveJumperBar),
            item(tr!("commands.actions.swap_top_and_bottom"), TerminalsRun::Swap),
            item(tr!("terminal_strips.menu.change_the_number"), TerminalsRun::Number),
            item(tr!("terminal_strips.menu.change_the_type"), TerminalsRun::Type),
            item(level_words, level),
        ];
        if self.writable {
            out.extend(
                self.of_this_terminal(k, row, *new_sheet, bars).into_iter().map(|(label, a)| (MenuItem { label, greyed: None, key: None }, a)),
            );
        }
        out.push(item(tr!("cables.list.go_to_its_page"), TerminalsRun::Row(TerminalsPart::Terminal, ItsPage)));
        out.push(delete(TerminalsPart::Terminal));
        out
    }

    /// What the menu of the terminal at `k` has only when it is there to do: its open lines to join, its bars to hide or show,
    /// and where a sheet of the plan starts.
    fn of_this_terminal(&self, k: BlockKey, row: &BlockRow, new_sheet: Option<bool>, bars: &[BarHere]) -> Vec<(String, ListAction)> {
        let mut out: Vec<(String, ListAction)> = Vec::new();
        for o in &row.open {
            // By the column its button is under.
            let side = if o.clamp < 2 { tr!("cables.list.from") } else { tr!("cables.list.to") };
            out.push((format!("{} \u{b7} {side}", tr!("terminal_strips.plan.join_it")), ListAction::JoinEnd(*o)));
        }
        for b in bars {
            let words = if b.shown {
                tr!("terminal_strips.plan.hide_jumper_bar", bar = b.text.clone())
            } else {
                tr!("terminal_strips.plan.show_jumper_bar", bar = b.text.clone())
            };
            let jumper_bar = Some(JumperBarParam { strip: Some(k.0), n: Some(u64::from(b.n)) });
            let params = JumperParams { jumper_bar, shown: Some(!b.shown), ..JumperParams::default() };
            out.extend(ecad_engine::commands::line::<Jumperbar>(&params).ok().map(|l| (words, ListAction::Run(l))));
        }
        if let Some(on) = new_sheet {
            let (words, edit) = if on {
                (tr!("terminal_strips.plan.no_new_sheet_here"), PositionEdit::SameSheet)
            } else {
                (tr!("terminal_strips.plan.new_sheet_here"), PositionEdit::NewSheet)
            };
            let params = StrippositionParams {
                strip: k.0,
                edit,
                at: Some(WordsParam::List(vec![row.label.clone()])),
                to: None,
                level: None,
                ty: None,
                user: None,
            };
            out.extend(ecad_engine::commands::line::<Stripposition>(&params).ok().map(|l| (words.to_string(), ListAction::Run(l))));
        }
        out
    }

    /// The levels of strip `c`'s terminals, in rail order.
    fn blocks_of(&self, c: DeviceId) -> impl Iterator<Item = &BlockRow> {
        self.strip_rows(c).filter_map(|(_, r)| if let PlanRow::Block { row, .. } = r { Some(&**row) } else { None })
    }

    /// The levels of terminals among `keys`.
    pub(crate) fn blocks(&self, keys: &[BlockKey]) -> Vec<&PlanRow> {
        keys.iter().filter_map(|k| self.rows.get(k)).filter(|r| matches!(r, PlanRow::Block { .. })).collect()
    }

    /// Why `run` can't run on the rows `picked` of a strip (`None`: it can, as far as the rows say). The ribbon and a row's menu
    /// grey by it.
    pub(crate) fn refuses(&self, run: TerminalsRun, picked: &[BlockKey]) -> Option<&'static str> {
        use TerminalsPart::{Accessory, Terminal};
        let terminals: Vec<&BlockRow> =
            picked.iter().filter_map(|k| if let PlanRow::Block { row, .. } = self.rows.get(k)? { Some(&**row) } else { None }).collect();
        let labels: BTreeSet<&str> = terminals.iter().map(|r| r.label.as_str()).collect();
        let mixed = !terminals.is_empty() && terminals.len() < picked.len();
        let one = match labels.len() {
            0 => Some(tr!("terminal_strips.edit.pick_a_terminal_first")),
            1 => None,
            _ => Some(tr!("workspace.rows.pick_one_row")),
        };
        match run {
            TerminalsRun::JumperBar if terminals.len() < 2 => Some(tr!("terminal_strips.edit.pick_two_to_join")),
            TerminalsRun::JumperToNext => self.next_to_join(picked).err(),
            TerminalsRun::RemoveJumperBar => self.bar_on(picked).err(),
            TerminalsRun::MoveUp | TerminalsRun::MoveDown => one,
            TerminalsRun::Number | TerminalsRun::Type | TerminalsRun::Promote | TerminalsRun::Demote if labels.is_empty() => {
                Some(tr!("terminal_strips.edit.pick_a_terminal_first"))
            }
            TerminalsRun::Number | TerminalsRun::Type | TerminalsRun::Promote | TerminalsRun::Demote if mixed => {
                Some(tr!("workspace.rows.pick_terminals_alone"))
            }
            TerminalsRun::Promote if labels.len() > 1 && terminals.iter().any(|r| r.ty.key == StarterKey::TerminalBlockFuse) => {
                Some(tr!("terminal_strips.edit.one_fuse_at_a_time"))
            }
            TerminalsRun::Promote if terminals.iter().any(|r| Some(r.level) != terminals.first().map(|r| r.level)) => {
                Some(tr!("terminal_strips.edit.pick_one_level_of_each"))
            }
            TerminalsRun::Promote | TerminalsRun::Demote => {
                let strip = picked.first()?.0;
                terminals.iter().find_map(|row| self.stays_as_it_is(run, strip, row))
            }
            TerminalsRun::Swap | TerminalsRun::Row(Terminal, _) if labels.is_empty() => Some(tr!("terminal_strips.edit.pick_a_terminal_first")),
            TerminalsRun::Swap | TerminalsRun::InsertBefore | TerminalsRun::Insert | TerminalsRun::Accessory | TerminalsRun::Row(Terminal, _)
                if mixed =>
            {
                Some(tr!("workspace.rows.pick_terminals_alone"))
            }
            TerminalsRun::Swap => {
                let drawn: BTreeSet<&str> =
                    self.blocks_of(picked.first()?.0).filter(|r| r.connection_point.is_some()).map(|r| r.label.as_str()).collect();
                (!labels.is_subset(&drawn)).then(|| tr!("workspace.rows.terminal_not_drawn"))
            }
            TerminalsRun::Row(Terminal, RowRun::ItsPage) => {
                one.or_else(|| terminals.iter().all(|r| r.go.is_none()).then(|| tr!("workspace.rows.terminal_not_drawn")))
            }
            TerminalsRun::Row(Accessory, RowRun::Delete) => self.accessories_of(picked).err(),
            _ => None,
        }
    }

    /// What the levels at `rows` can become, in words and as the ribbon does it; `None` where they stay as they are.
    pub(crate) fn level_to(&self, rows: &[BlockKey]) -> Option<(&'static str, TerminalsRun)> {
        let Some(PlanRow::Block { row, .. }) = self.rows.get(rows.first()?) else { return None };
        // A fuse terminal has one level; it becomes a device from the ribbon and the menu.
        if row.ty.key == StarterKey::TerminalBlockFuse {
            return None;
        }
        let (words, run) = parted(row);
        self.refuses(run, rows).is_none().then_some((words, run))
    }

    /// Why the level at `row` of strip `strip` can't be made a terminal ([`TerminalsRun::Promote`]) or a level.
    fn stays_as_it_is(&self, run: TerminalsRun, strip: DeviceId, row: &BlockRow) -> Option<&'static str> {
        let fuse = row.ty.key == StarterKey::TerminalBlockFuse;
        if run == TerminalsRun::Promote {
            let parts = ecad_electrical::terminal_strips::commands::levels_apart::parts_at(row.ty, row.level);
            return match (fuse, parts) {
                (true, _) if row.connection_point.is_none() => Some(tr!("workspace.rows.terminal_not_drawn")),
                (true, _) | (_, true) => None,
                _ => Some(tr!("terminal_strips.edit.level_is_not_parted")),
            };
        }
        if !row.ty.passes_through() {
            return Some(tr!("terminal_strips.edit.not_a_level_of_another"));
        }
        let first = self.blocks_of(strip).next().map(|r| r.label.as_str());
        (first == Some(row.label.as_str())).then(|| tr!("terminal_strips.edit.no_terminal_before_it"))
    }

    /// The jumper bar taken off the terminals `picked`: the one on exactly those, else the only one on all of them.
    ///
    /// # Errors
    /// No terminal, no such bar, or several.
    pub(crate) fn bar_on(&self, picked: &[BlockKey]) -> Result<u32, &'static str> {
        let on = |r: &PlanRow, n: u32| matches!(r, PlanRow::Block { bars, .. } if bars.iter().any(|b| b.n == n));
        let rows = self.blocks(picked);
        let (Some(PlanRow::Block { bars, .. }), Some((strip, _))) = (rows.first(), picked.first()) else {
            return Err(tr!("terminal_strips.edit.pick_a_terminal_first"));
        };
        let common: Vec<u32> = bars.iter().map(|b| b.n).filter(|n| rows.iter().all(|r| on(r, *n))).collect();
        let size = |n: u32| self.strip_rows(*strip).filter(|(_, r)| on(r, n)).count();
        match common.as_slice() {
            [] => Err(tr!("terminal_strips.edit.no_jumper_bar_here")),
            [one] => Ok(*one),
            many => many.iter().copied().find(|n| size(*n) == rows.len()).ok_or(tr!("terminal_strips.edit.several_jumper_bars_here")),
        }
    }

    /// The jumper bar text that joins the one level picked with the same level of the next terminal.
    ///
    /// # Errors
    /// Not one level, no terminal after it, one without that level, or a bar that joins them already.
    pub(crate) fn next_to_join(&self, picked: &[BlockKey]) -> Result<String, &'static str> {
        let rows = self.blocks(picked);
        let ([PlanRow::Block { row, bars, .. }], Some((strip, _))) = (rows.as_slice(), picked.first()) else {
            return Err(if rows.is_empty() { tr!("terminal_strips.edit.pick_a_terminal_first") } else { tr!("workspace.rows.pick_one_row") });
        };
        let blocks = || self.strip_rows(*strip).filter_map(|(_, r)| if let PlanRow::Block { row, bars, .. } = r { Some((row, bars)) } else { None });
        let next = blocks().skip_while(|(r, _)| r.label != row.label).find(|(r, _)| r.label != row.label);
        let next = next.map(|(r, _)| &r.label).ok_or(tr!("terminal_strips.edit.no_terminal_after_it"))?;
        let (_, on_next) =
            blocks().find(|(r, _)| r.label == *next && r.level == row.level).ok_or(tr!("terminal_strips.edit.next_has_no_such_level"))?;
        if bars.iter().any(|b| on_next.iter().any(|x| x.n == b.n)) {
            return Err(tr!("terminal_strips.edit.joined_already"));
        }
        Ok(ecad_electrical::terminal_strips::terminal_blocks::jumper_bar_text(&[&row.label, next], &self.labels(*strip), row.level, None))
    }

    /// The labels of strip `c`'s terminals, each once, in rail order.
    pub(crate) fn labels(&self, c: DeviceId) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for row in self.blocks_of(c) {
            if out.last() != Some(&row.label) {
                out.push(row.label.clone());
            }
        }
        out
    }

    /// The accessories `picked`, as one `accessory` call takes them off: their places, and the items at each.
    ///
    /// # Errors
    /// None picked, terminals among them, or not the same items at every place.
    pub(crate) fn accessories_of(&self, picked: &[BlockKey]) -> Result<(Vec<String>, Vec<String>), &'static str> {
        let mut places: Vec<(String, Vec<String>)> = Vec::new();
        let mut terminals = false;
        for k in picked {
            match self.rows.get(k) {
                Some(PlanRow::Gap { gap, acc, .. }) => match places.iter_mut().find(|(g, _)| g == gap) {
                    Some((_, items)) => items.push(acc.to_string()),
                    None => places.push((gap.clone(), vec![acc.to_string()])),
                },
                Some(PlanRow::Block { .. }) => terminals = true,
                None => {}
            }
        }
        for (_, items) in &mut places {
            items.sort();
        }
        match places.first().map(|(_, items)| items.clone()) {
            None => Err(tr!("terminal_strips.edit.pick_an_accessory_first")),
            Some(_) if terminals => Err(tr!("workspace.rows.pick_terminals_alone")),
            Some(items) if places.iter().all(|(_, x)| *x == items) => Ok((places.into_iter().map(|(g, _)| g).collect(), items)),
            Some(_) => Err(tr!("terminal_strips.edit.pick_accessories_of_one_kind")),
        }
    }

    /// The strips in `order` (tag order), their keys laid end to end.
    fn order(&mut self, order: &[DeviceId]) {
        self.keys = order.iter().filter_map(|c| self.by_strip.get(c)).flatten().copied().collect();
        self.checks.copied();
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
        if col == crate::checks::column::CHECKS {
            return self.checks_cell(key);
        }
        let set = |text: String, takes: bool| if takes && self.writable { Cell::Input(text) } else { Cell::read(text) };
        let (tag, row, first, marker, lanes, place) = match r {
            PlanRow::Gap { tag, words, .. } => {
                return match col {
                    STRIP => Cell::read(tag.clone()),
                    ACCESSORY => Cell::read(words.clone()),
                    _ => Cell::Empty,
                };
            }
            PlanRow::Block { tag, row, first, marker, lanes, place, term, part, .. } => {
                if col == POSITION {
                    return Cell::Terminal(TerminalCell { editable: term.editable && self.writable, ..term.clone() });
                }
                if let Some(said) = of_part(part, col) {
                    return Cell::read(said);
                }
                if col == IN_CABLE || col == IN_CORE {
                    return side_cable(row.side(1), col == IN_CORE);
                }
                if col == CABLE || col == CORE {
                    return side_cable(row.side(2), col == CORE);
                }
                (tag, row, *first, *marker, lanes, place)
            }
        };
        match col {
            STRIP => Cell::read(tag.clone()),
            // Where nothing else is on the clamp, a line that ends on nothing is offered to be joined.
            IN_TARGET | OUT_TARGET if self.writable && row.side(clamp_of(col)).is_empty() && open_on(row, col).is_some() => {
                Cell::Buttons(vec![tr!("terminal_strips.plan.join_it").to_string()])
            }
            IN_TARGET => Cell::read(side(row.side(1), |c| c.target.clone())),
            IN_WIRE => Cell::read(side(row.side(1), number)),
            IN_SIZE => Cell::read(side(row.side(1), size)),
            OUT_SIZE => Cell::read(side(row.side(2), size)),
            POTENTIAL => Cell::read(row.potential()),
            STATE => Cell::read(crate::text::label(row.state())),
            LABEL => set(own_label(row), true),
            LEVEL => set(row.level.to_string(), self.level_to(&[key]).is_some()),
            TYPE => set(crate::text::label(row.ty.name).to_string(), true),
            RATING if row.ty.key != StarterKey::TerminalBlockFuse => Cell::NotApplicable,
            RATING => set(row.rating.clone().unwrap_or_default(), row.connection_point.is_some()),
            JUMPER_BARS => Cell::Lanes(lanes.clone()),
            OUT_WIRE => Cell::read(side(row.side(2), number)),
            // A marker on the position, a fuse with its rating.
            ACCESSORY => {
                let mut v = Vec::new();
                if marker && first {
                    v.push(tr!("wires.detail.marker").to_string());
                }
                if row.breaks() && first {
                    v.push(match &row.rating {
                        Some(r) if !r.is_empty() => tr!("terminal_strips.plan.fuse_rating", rating = r.to_string()),
                        _ => tr!("terminal_strips.plan.fuse").to_string(),
                    });
                }
                if row.new_sheet {
                    v.push(tr!("terminal_strips.plan.new_sheet").to_string());
                }
                if v.is_empty() { Cell::Empty } else { Cell::Badge(v.join(" \u{b7} "), ecad_widgets::prim::Tone::Neutral) }
            }
            OUT_TARGET => Cell::read(side(row.side(2), |c| c.target.clone())),
            PLACE => Cell::Read { text: place.clone(), go: row.go.is_some() },
            _ => user_cell(col, self.writable, |n| ecad_electrical::user_fields::text(&row.user, n)).unwrap_or(Cell::Empty),
        }
    }

    /// A terminal's number is said beside a label of its own or its level's (`1.2 1.N`), and the jumper bars drawn beside it by
    /// the terminals they join.
    fn copied(&self, key: BlockKey, col: ColumnId) -> Option<String> {
        let PlanRow::Block { row, term, bars, lanes, .. } = self.rows.get(&key)? else { return None };
        match col {
            POSITION => {
                let number = term.level.as_ref().unwrap_or(&row.label);
                Some(if *number == term.label { number.clone() } else { format!("{number} {}", term.label) })
            }
            JUMPER_BARS => {
                let bars = bars.iter().map(|b| b.text.as_str());
                Some(bars.chain(Some(lanes.text.as_str()).filter(|t| !t.is_empty())).collect::<Vec<_>>().join("; "))
            }
            _ => None,
        }
    }

    fn picks(&self, key: BlockKey, col: ColumnId) -> PickList {
        let Some(PlanRow::Block { row, .. }) = self.rows.get(&key) else { return PickList::default() };
        let item = |text: String, value: &str| PickItem { group: String::new(), text, value: value.into(), swatch: None, off: None };
        match col {
            TYPE => PickList {
                items: tt::TYPES.iter().map(|t| item(crate::text::label(t.name).to_string(), t.key_word())).collect(),
                find: tr!("plc.offers.find_a_type").into(),
                ..PickList::default()
            },
            LEVEL => {
                let level = row.level.to_string();
                let other = self.level_to(&[key]).map(|(words, run)| item(words.into(), level_word(run)));
                PickList { items: std::iter::once(item(level.clone(), &level)).chain(other).collect(), ..PickList::default() }
            }
            _ => crate::reports::report::user_picks(&self.lists, ecad_model::objects::fields::Object::TerminalBlock, col),
        }
    }

    fn has_row_menu(&self) -> bool {
        true
    }

    fn drop_onto(&self, key: BlockKey, onto: Option<BlockKey>) -> Landing {
        let label = |k: BlockKey| match self.rows.get(&k) {
            Some(PlanRow::Block { row, .. }) => Some(row.label.as_str()),
            _ => None,
        };
        let Some(from) = label(key) else { return Landing::Nowhere(tr!("terminal_strips.plan.an_accessory_goes_with_its_terminal").into()) };
        match onto.filter(|k| k.0 == key.0).and_then(label) {
            Some(to) if to == from => Landing::Nowhere(String::new()),
            Some(to) => Landing::There(tr!("terminal_strips.plan.takes_the_place_of", to = to.to_string())),
            None => Landing::Nowhere(tr!("terminal_strips.plan.drop_it_on_a_terminal").into()),
        }
    }

    fn row_menu(&self, key: BlockKey) -> Vec<MenuItem> {
        self.offered(key).into_iter().map(|(item, _)| item).collect()
    }

    fn group_head(&self, group: &str, _: usize) -> Option<GroupHead> {
        self.heads.get(group).cloned()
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

/// What makes the terminal or level at `row` something else, in words and as the ribbon does it: a terminal of its own, a
/// device, or a level of the terminal before it.
fn parted(row: &BlockRow) -> (&'static str, TerminalsRun) {
    if row.ty.multi() {
        (tr!("terminal_strips.plan.make_it_a_terminal"), TerminalsRun::Promote)
    } else if row.ty.key == StarterKey::TerminalBlockFuse {
        (tr!("terminal_strips.plan.make_it_a_device"), TerminalsRun::Promote)
    } else {
        (tr!("terminal_strips.plan.make_it_a_level"), TerminalsRun::Demote)
    }
}

/// The clamp whose conductors column `col` shows.
fn clamp_of(col: ColumnId) -> usize {
    if col == IN_TARGET { 1 } else { 2 }
}

/// The first open line on the side of `row` column `col` shows.
fn open_on(row: &BlockRow, col: ColumnId) -> Option<OpenLine> {
    row.open.iter().find(|o| (o.clamp < 2) == (clamp_of(col) < 2)).copied()
}

/// A side's cable, or its core (a colour bar when the core is named by its colour).
fn side_cable(cells: Vec<&SideCell>, core: bool) -> Cell {
    // Wires that are no cable's have none to name.
    if !cells.is_empty() && cells.iter().all(|c| c.cable.is_none()) {
        return Cell::NotApplicable;
    }
    let cabled: Vec<&SideCell> = cells.into_iter().filter(|c| c.cable.is_some()).collect();
    if !core {
        return Cell::read(
            cabled.iter().map(|c| c.cable.as_ref().and_then(|(_, t)| t.clone()).unwrap_or_else(|| "?".into())).collect::<Vec<_>>().join(", "),
        );
    }
    let cores: Vec<String> = cabled.iter().map(|c| c.core.clone().unwrap_or_else(|| "?".into())).collect();
    match cores.as_slice() {
        [one] => match crate::wires::colour::swatch(one) {
            Some(c) => Cell::Colour(c.list().collect(), one.clone()),
            None => Cell::read(one.clone()),
        },
        _ => Cell::read(cores.join(", ")),
    }
}

/// Strip `s`'s header line: its tag, its description and part, and at the right where it is, how many
/// positions, jumper bars and levels it has.
fn strip_head(s: &StripData) -> GroupHead {
    let positions = s.rows.iter().map(|r| r.label.as_str()).collect::<BTreeSet<_>>().len();
    let levels = s.rows.iter().map(|r| r.level).max().unwrap_or(1);
    let bars = s.acc.jumper_bars.len();
    let words =
        [s.description.clone(), s.manufacturer_part_no.clone()].into_iter().flatten().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" \u{b7} ");
    let mut right = Vec::new();
    if let Some(l) = s.location.clone().filter(|l| !l.is_empty()) {
        right.push(l);
    }
    right.push(tr!("terminal_strips.plan.n_position", n = positions as u64));
    if bars > 0 {
        right.push(tr!("terminal_strips.plan.n_jumper_bar", n = bars as u64));
    }
    if levels > 1 {
        right.push(tr!("terminal_strips.plan.n_levels", n = u64::from(levels)));
    }
    GroupHead { title: s.tag.clone(), words, right: right.join(" \u{b7} ") }
}

/// The level's own label; blank where it shows the one its number and level give it.
pub(crate) fn own_label(row: &BlockRow) -> String {
    if row.label_overridden { row.shown.clone() } else { String::new() }
}

/// The value a level is picked as to do `run`.
pub(crate) fn level_word(run: TerminalsRun) -> &'static str {
    if run == TerminalsRun::Demote { "demote" } else { "promote" }
}

/// The line that numbers the terminals `at` of strip `strip` on from `first`, or gives the one of them that number or name.
pub(crate) fn number_line(strip: DeviceId, at: Vec<String>, first: &str) -> Option<String> {
    let position = Some(first.trim().to_string());
    label_line(TerminalblocklabelParams { strip: Some(strip), at: Some(WordsParam::List(at)), position, ..TerminalblocklabelParams::default() })
}

/// The line that makes the terminals `at` of strip `strip` terminals of type `word`.
pub(crate) fn type_line(strip: DeviceId, at: Vec<String>, word: &str) -> Option<String> {
    let ty = Some(Said(tt::by_word(word)?));
    let params = StrippositionParams { strip, edit: PositionEdit::Type, at: Some(WordsParam::List(at)), to: None, level: None, ty, user: None };
    ecad_engine::commands::line::<Stripposition>(&params).ok()
}

/// The line that sets the user field `key` (`user.1`) of the terminals `at` of strip `strip` to `value`; empty clears it.
pub(crate) fn user_line(strip: DeviceId, at: Vec<String>, key: &str, value: &str) -> Option<String> {
    let number = key.strip_prefix(ecad_electrical::user_fields::PREFIX)?.to_string();
    let user = Some([(number, Some(value.trim().to_string()).filter(|v| !v.is_empty()))].into());
    let params = StrippositionParams { strip, edit: PositionEdit::Fields, at: Some(WordsParam::List(at)), to: None, level: None, ty: None, user };
    ecad_engine::commands::line::<Stripposition>(&params).ok()
}

/// The command line an edit of `col` on `row` (of strip `c`) runs, `value` trimmed.
pub fn edit_line(c: DeviceId, row: &BlockRow, col: ColumnId, value: &str) -> Option<String> {
    let v = value.trim();
    let strip = c.hex();
    match col {
        POSITION => number_line(c, vec![row.label.clone()], v),
        TYPE => type_line(c, vec![row.label.clone()], v),
        LABEL => label_line(TerminalblocklabelParams {
            strip: Some(c),
            at: Some(WordsParam::Text(row.label.clone())),
            level: Some(u64::from(row.level)),
            text: Some((!v.is_empty()).then(|| v.to_string())),
            ..TerminalblocklabelParams::default()
        }),
        RATING => {
            let value = if v.is_empty() { serde_json::Value::Null } else { json!(v) };
            Some(format!("setprop {}", json!({"device": strip, "key": format!("rating.{}", row.label), "value": value})))
        }
        _ if let Some(n) = user_field(col) => user_line(c, vec![row.label.clone()], ecad_electrical::user_fields::key(n), v),
        _ => None,
    }
}

/// The `terminalblocklabel` line of `params`.
fn label_line(params: TerminalblocklabelParams) -> Option<String> {
    ecad_engine::commands::line::<Terminalblocklabel>(&params).ok()
}

/// The terminals of Terminals ▸ Strips: the source, the table and what it last read.
#[derive(Debug)]
pub struct TerminalStripPlanView {
    pub source: TerminalStripPlanSource,
    pub table: Table<BlockKey>,
    /// (project serial, models build, strip filter, accessories, reference style) of the build.
    built: Option<(u64, Option<DeviceId>, bool, u64)>,
    /// The report models last read.
    read: u64,
    /// The cell whose edit is running (its refusal goes under it).
    pending: Option<(BlockKey, ColumnId)>,
    /// The position to pick at the next sync: the one an edit made, moved or left in its place. With none, what was picked
    /// stays picked, whatever its number or type became.
    pub(crate) pick: Option<(DeviceId, String)>,
    /// The row a report page's line goes to, once the strip's rows are read.
    pub(crate) wanted: Option<(DeviceId, PlanAt)>,
    /// Whether a row was clicked, or reached with the keyboard, when the table was last drawn.
    pub(crate) clicked: bool,
    /// Rebuilds and patched keys (tests).
    pub rebuilds: u64,
}

/// A row of a strip's plan, by what it is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PlanAt {
    /// Terminal row `n` of the strip.
    Terminal(usize),
    /// Accessory `n` between its terminals, counted from its start.
    Accessory(usize),
}

impl Default for TerminalStripPlanView {
    fn default() -> Self {
        let mut table = Table::new("ecad.terminal_blocks", tr!("reports.panel.terminals"));
        table.empty = tr!("reports.panel.no_terminal_strips_yet");
        // A group of rows per strip; no side captions: neither side is always the panel or the field.
        table.view.set_group(&TerminalStripPlanSource::default(), Some(STRIP));
        Self {
            source: TerminalStripPlanSource::default(),
            table,
            built: None,
            read: 0,
            pending: None,
            pick: None,
            wanted: None,
            clicked: false,
            rebuilds: 0,
        }
    }
}

impl TerminalStripPlanView {
    /// Forget what was read: the next sync rebuilds.
    pub fn invalidate(&mut self) {
        self.built = None;
    }

    /// Bring the view up to date with the models (the update map in the module docs), then pick the position the last
    /// edit left to look at.
    pub fn sync(
        &mut self, serial: u64, doc: &ecad_model::Document, o: &ReportModels, strip: Option<DeviceId>, accessories: bool,
        style: ecad_model::ReferenceStyle,
    ) {
        self.read(serial, doc, o, strip, accessories, style);
        if let Some((c, label)) = self.pick.take() {
            let at = self.source.by_strip.get(&c).into_iter().flatten().copied();
            let row = at.into_iter().find(|k| matches!(self.source.row(*k), Some(PlanRow::Block { row, .. }) if row.label == label));
            self.table.selection.set(row);
        }
        if let Some((c, at)) = self.wanted.take() {
            let (block, n) = match at {
                PlanAt::Terminal(n) => (true, n),
                PlanAt::Accessory(n) => (false, n),
            };
            let of_kind = |k: &BlockKey| self.source.row(*k).is_some_and(|r| matches!(r, PlanRow::Block { .. }) == block);
            let row = self.source.by_strip.get(&c).into_iter().flatten().copied().filter(of_kind).nth(n);
            self.table.go_to(&self.source, row.as_slice());
        }
    }

    /// The item and level at each row picked.
    fn picked_items(&self) -> Vec<(BlockKey, (StripItemId, u32))> {
        let of = |k: &BlockKey| match self.source.row(*k)? {
            PlanRow::Block { row, .. } => Some((*k, (row.item?, row.level))),
            PlanRow::Gap { .. } => None,
        };
        self.table.selection.keys().iter().filter_map(of).collect()
    }

    /// Pick the rows the items of `was` are on now. A row of no such item stays picked by its place.
    fn follow(&mut self, was: &[(BlockKey, (StripItemId, u32))]) {
        let strips: BTreeSet<DeviceId> = was.iter().map(|(k, _)| k.0).collect();
        let at: HashMap<(DeviceId, StripItemId, u32), BlockKey> = strips
            .into_iter()
            .flat_map(|c| self.source.strip_rows(c).map(move |(k, r)| (c, k, r)))
            .filter_map(|(c, k, r)| if let PlanRow::Block { row, .. } = r { Some(((c, row.item?, row.level), k)) } else { None })
            .collect();
        let now: HashMap<BlockKey, BlockKey> = was.iter().filter_map(|(k, (i, n))| Some((*k, *at.get(&(k.0, *i, *n))?))).collect();
        self.table.selection.remap(|k| Some(now.get(&k).copied().unwrap_or(k)));
    }

    fn read(
        &mut self, serial: u64, doc: &ecad_model::Document, o: &ReportModels, strip: Option<DeviceId>, accessories: bool,
        style: ecad_model::ReferenceStyle,
    ) {
        let key = (serial, strip, accessories, style as u64);
        let shown: Vec<&StripData> = match strip {
            Some(c) => o.strips.get(c).into_iter().collect(),
            None => o.strips.sorted(),
        };
        let order: Vec<DeviceId> = shown.iter().map(|s| s.component).collect();
        if self.built != Some(key) {
            let checks = std::mem::take(&mut self.source.checks);
            let lists = crate::reports::report::lists(doc);
            let cols = columns(o.field_names(), &lists);
            self.source = TerminalStripPlanSource { checks, cols, lists, ..TerminalStripPlanSource::default() };
            for s in &shown {
                self.source.set_strip(s.component, plan_rows(s, accessories, style), Some(strip_head(s)));
            }
            self.source.order(&order);
            self.read = o.build_id;
            self.built = Some(key);
            self.rebuilds += 1;
            self.table.update(&self.source, Changed::All);
            if strip.is_none() && self.table.view.group_by().is_none() && order.len() > 1 {
                self.table.view.set_group(&self.source, Some(STRIP));
            }
            return;
        }
        if o.build_id == self.read {
            return;
        }
        self.read = o.build_id;
        self.source.lists = crate::reports::report::lists(doc);
        let cols = columns(o.field_names(), &self.source.lists);
        if cols != self.source.cols {
            self.source.cols = cols;
            self.table.update(&self.source, Changed::All);
        }
        let picked = self.picked_items();
        let mut touched = Vec::new();
        let now: BTreeSet<DeviceId> = order.iter().copied().collect();
        for s in &shown {
            let (rows, head) = (plan_rows(s, accessories, style), strip_head(s));
            if !self.source.holds(s.component, &rows, &head) {
                touched.extend(self.source.set_strip(s.component, rows, Some(head)));
            }
        }
        let gone: Vec<DeviceId> = self.source.by_strip.keys().copied().filter(|c| !now.contains(c)).collect();
        for c in gone {
            touched.extend(self.source.set_strip(c, Vec::new(), None));
        }
        if touched.is_empty() {
            return;
        }
        self.source.order(&order);
        self.follow(&picked);
        self.table.update(&self.source, Changed::Keys(touched));
    }

    /// The rows picked among those shown, in their order.
    pub(crate) fn picked_keys(&self) -> Vec<BlockKey> {
        if self.table.selection.is_empty() { Vec::new() } else { self.table.selection.in_order(&self.table.view.visible_keys()) }
    }

    /// The labels of the terminals picked, each once, in the order shown.
    pub(crate) fn picked_labels(&self, strip: DeviceId) -> Vec<String> {
        let mut labels: Vec<String> = Vec::new();
        for k in self.table.view.visible_keys().into_iter().filter(|k| k.0 == strip && self.table.selection.contains(*k)) {
            if let Some(PlanRow::Block { row, .. }) = self.source.row(k)
                && labels.last() != Some(&row.label)
            {
                labels.push(row.label.clone());
            }
        }
        labels
    }

    /// What `value` set in `col` on row `key` does: a number, a level or a type on every terminal picked, where `key` is one of
    /// them, and anything else on it alone.
    fn edited(&self, key: BlockKey, col: ColumnId, value: &str) -> Option<ListAction> {
        let Some(PlanRow::Block { row, .. }) = self.source.row(key) else { return None };
        if col == LEVEL {
            let run = [TerminalsRun::Promote, TerminalsRun::Demote].into_iter().find(|r| level_word(*r) == value)?;
            return Some(ListAction::Terminals(run, None));
        }
        let several = if self.table.selection.contains(key) { self.picked_labels(key.0) } else { Vec::new() };
        let line = match col {
            POSITION if several.len() > 1 => number_line(key.0, several, value),
            TYPE if several.len() > 1 => type_line(key.0, several, value),
            _ if let Some(n) = user_field(col).filter(|_| several.len() > 1) => {
                user_line(key.0, several, ecad_electrical::user_fields::key(n), value)
            }
            _ => edit_line(key.0, row, col, value),
        };
        line.map(ListAction::Run)
    }

    /// The command line that takes the row `key` was dropped with to the place of `onto`: every terminal picked, when it is
    /// one of them.
    fn dropped(&mut self, key: BlockKey, onto: BlockKey) -> Option<String> {
        let (Some(PlanRow::Block { row, .. }), Some(PlanRow::Block { row: to, .. })) = (self.source.row(key), self.source.row(onto)) else {
            return None;
        };
        let to = to.label.clone();
        let at = if self.table.selection.contains(key) { self.picked_labels(key.0) } else { vec![row.label.clone()] };
        let at = Some(WordsParam::List(at));
        let params = StrippositionParams { strip: key.0, edit: PositionEdit::Move, at, to: Some(to.clone()), level: None, ty: None, user: None };
        self.pending = Some((key, POSITION));
        self.pick = Some((key.0, to));
        ecad_engine::commands::line::<Stripposition>(&params).ok()
    }

    /// The result of the last edit's command: a refusal shows under its cell.
    pub fn ran(&mut self, refusal: Option<String>) {
        if refusal.is_some() {
            self.pick = None;
        }
        if let (Some((k, col)), Some(msg)) = (self.pending.take(), refusal) {
            self.table.refuse(k, col, msg);
        }
    }

    /// Draw the table. Returns what it asks for.
    pub fn show(&mut self, ui: &mut eframe::egui::Ui, writable: bool) -> Vec<ListAction> {
        let mut out = Vec::new();
        self.source.writable = writable;
        self.source.picked = self.picked_keys();
        self.clicked = false;
        self.table.row_drop = writable;
        for e in self.table.show(ui, &self.source) {
            if self.source.asks_checks(&e) {
                continue;
            }
            match e {
                TableEvent::Commit { key, col, value } if writable => {
                    if let Some(action) = self.edited(key, col, &value) {
                        if matches!(action, ListAction::Run(_)) {
                            self.pending = Some((key, col));
                        } else if !self.table.selection.contains(key) {
                            self.table.selection.click(key);
                        }
                        out.push(action);
                    }
                }
                TableEvent::GoTo { key, .. } | TableEvent::Open(key) => {
                    if let Some(PlanRow::Block { row, .. }) = self.source.row(key)
                        && let Some((pg, at)) = row.go
                    {
                        out.push(ListAction::GoTo(pg, at));
                    }
                }
                TableEvent::Export(what) => {
                    if let ecad_widgets::table::export::Export::Cells(cells, _) = &what {
                        out.push(ListAction::Copied(cells.clone()));
                    }
                    crate::workspace::export(ui, what);
                }
                TableEvent::Button { key, col, .. } => {
                    if let Some(PlanRow::Block { row, .. }) = self.source.row(key) {
                        out.extend(open_on(row, col).map(ListAction::JoinEnd));
                    }
                }
                TableEvent::Selected(_) => self.clicked = true,
                TableEvent::Commit { .. } => {}
            }
        }
        if let Some((key, Some(onto))) = self.table.take_dropped() {
            out.extend(self.dropped(key, onto).map(ListAction::Run));
        }
        if let Some((key, item)) = self.table.take_menu() {
            let action = self.source.offered(key).into_iter().nth(item).map(|(_, a)| a);
            if !self.table.selection.contains(key) {
                self.table.selection.click(key);
            }
            // An item clicked opens what it opens where it stood; one picked with the keyboard, under the ribbon's button.
            let at = ui.input(|i| if i.pointer.any_click() { i.pointer.interact_pos() } else { None });
            out.extend(action.map(|a| if let ListAction::Terminals(run, _) = a { ListAction::Terminals(run, at) } else { a }));
        }
        out
    }
}
