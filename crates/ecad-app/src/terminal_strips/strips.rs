//! Project ▸ Terminals' strip list: one row per terminal strip (its tag, description, where it is, its
//! part, how many positions, levels, jumper bars and accessories it has). Selecting a strip shows its
//! terminals in the plan under it and the strip itself in Properties, where it is edited as a device.
//!
//! **Update map.** Rebuilt from the kept report models' strips when their revision or the model build
//! changed; any other commit: nothing.

use crate::checks::column::Checked as _;
use ecad_electrical::checks::About;
use ecad_text_macros::{en, tr};
use std::collections::{BTreeMap, BTreeSet};

use ecad_electrical::reports::kept::ReportModels;
use ecad_electrical::terminal_strips::ends::{Ends, Stripends, StripendsParams};
use ecad_electrical::terminal_strips::strip_model::StripData;
use ecad_model::DeviceId;
use ecad_widgets::table::{Align, Cell, Changed, Column, ColumnId, Holds, MenuItem, Table, TableEvent, TableSource, Width};

use crate::commands::ribbon::{RowRun, TerminalsPart, TerminalsRun};
use crate::workspace::ListAction;

pub const TAG: ColumnId = ColumnId(0);
pub const DESCRIPTION: ColumnId = ColumnId(1);
pub const LOCATION: ColumnId = ColumnId(2);
pub const FUNCTION: ColumnId = ColumnId(3);
pub const POSITIONS: ColumnId = ColumnId(4);
pub const LEVELS: ColumnId = ColumnId(5);
pub const JUMPER_BARS: ColumnId = ColumnId(6);
pub const ACCESSORIES: ColumnId = ColumnId(7);
pub const SPARE: ColumnId = ColumnId(8);
/// Its terminal plan page (a go-to).
pub const PLAN: ColumnId = ColumnId(9);
/// The room left, empty.
pub const REST: ColumnId = ColumnId(10);
/// What closes its ends, each a tick.
pub const END_STOP_START: ColumnId = ColumnId(11);
pub const END_STOP_END: ColumnId = ColumnId(12);
pub const END_PLATE: ColumnId = ColumnId(13);

/// The columns.
pub fn columns() -> Vec<Column> {
    vec![
        Column::read(TAG.0, en!("terminal_strips.detail.strip"), Width::Initial(90.0)).holds(Holds::Item),
        Column::read(DESCRIPTION.0, en!("cables.editor.description"), Width::Initial(240.0)).holds(Holds::Description),
        Column::read(LOCATION.0, en!("cables.editor.location"), Width::Initial(110.0)).groupable().holds(Holds::Location),
        Column::read(FUNCTION.0, en!("cables.editor.function"), Width::Initial(110.0)).groupable().holds(Holds::Function),
        Column::read(POSITIONS.0, en!("properties.positions"), Width::Initial(90.0)).align(Align::Right),
        Column::read(LEVELS.0, en!("terminal_strips.strips.levels"), Width::Initial(70.0)).align(Align::Right),
        Column::read(JUMPER_BARS.0, en!("terminal_strips.strips.jumper_bars"), Width::Initial(90.0)).align(Align::Right),
        Column::read(ACCESSORIES.0, en!("reports.panel.accessories"), Width::Initial(110.0)).align(Align::Right),
        Column::read(END_STOP_START.0, en!("terminal_strips.strips.end_stop_start"), Width::Initial(110.0)),
        Column::read(END_STOP_END.0, en!("terminal_strips.strips.end_stop_end"), Width::Initial(110.0)),
        Column::read(END_PLATE.0, en!("settings.strip_defaults.end_plate"), Width::Initial(90.0)),
        Column::read(SPARE.0, en!("reports.headers.spare"), Width::Initial(90.0)).align(Align::Right),
        crate::checks::column::column(),
        Column::read(PLAN.0, en!("terminal_strips.strips.plan_page"), Width::Initial(110.0)).holds(Holds::Page),
        Column::read(REST.0, "", Width::Remainder).holds(Holds::Page),
    ]
}

/// One strip as the list shows it.
#[derive(Debug, Clone, PartialEq)]
struct StripRow {
    tag: String,
    description: String,
    location: String,
    function: String,
    /// Its terminal plan page: its number, and the page.
    plan: Option<(String, ecad_model::PageId)>,
    positions: usize,
    levels: u32,
    jumper_bars: usize,
    accessories: usize,
    ends: Ends,
    spare: usize,
    /// Whether a page draws a terminal of it, and whether it is on a panel.
    drawn: bool,
    on_panel: bool,
}

impl StripRow {
    fn of(s: &StripData, doc: &ecad_model::Document, book: &ecad_model::document::book::Book) -> Self {
        let a = &s.acc;
        let accessories = a.start.len() + a.end.len() + a.after.values().map(Vec::len).sum::<usize>() + a.markers.len();
        StripRow {
            tag: s.tag.clone(),
            description: s.description.clone().unwrap_or_default(),
            location: s.location.clone().unwrap_or_default(),
            function: doc.devices().get(&s.component).and_then(|d| d.get("function").map(str::to_string)).unwrap_or_default(),
            plan: plan_page(doc, s.component).map(|pg| (book.number(doc, pg), pg)),
            positions: s.rows.iter().map(|r| r.label.as_str()).collect::<BTreeSet<_>>().len(),
            levels: s.rows.iter().map(|r| r.level).max().unwrap_or(1),
            jumper_bars: a.jumper_bars.len(),
            accessories,
            ends: ecad_electrical::terminal_strips::strip_of(doc, s.component).map(Ends::of).unwrap_or_default(),
            spare: s.spare + s.spare_pe,
            drawn: s.rows.iter().any(|r| r.connection_point.is_some()),
            on_panel: crate::workspace::rows::on_panel(doc, s.component).is_some(),
        }
    }
}

/// The strips as a table source.
#[derive(Debug, Default)]
pub struct StripsSource {
    cols: Vec<Column>,
    keys: Vec<DeviceId>,
    rows: BTreeMap<DeviceId, StripRow>,
    checks: crate::checks::column::RowChecks,
    /// Whether the project can be edited, and the strips picked: what a row's menu goes by.
    writable: bool,
    picked: BTreeSet<DeviceId>,
}

impl crate::checks::column::Checked for StripsSource {
    crate::checks::column::kept!();
    fn about(&self, key: DeviceId) -> Vec<About> {
        vec![About::Device(key)]
    }
}

/// A strip's menu, in order.
const MENU: [TerminalsRun; 9] = [
    TerminalsRun::AddLast,
    TerminalsRun::Plan,
    TerminalsRun::Row(TerminalsPart::Strip, RowRun::ItsPage),
    TerminalsRun::Row(TerminalsPart::Strip, RowRun::OnPanel),
    TerminalsRun::Renumber,
    TerminalsRun::PlaceByRule,
    TerminalsRun::Row(TerminalsPart::Strip, RowRun::Duplicate),
    TerminalsRun::Properties,
    TerminalsRun::Row(TerminalsPart::Strip, RowRun::Delete),
];

impl StripsSource {
    /// Strip `c`'s terminal plan page.
    pub(crate) fn plan_of(&self, c: DeviceId) -> Option<ecad_model::PageId> {
        self.rows.get(&c)?.plan.as_ref().map(|(_, pg)| *pg)
    }

    /// The command that turns the tick in column `col` of strip `c` over; with several strips picked, `c` among them, all get
    /// what `c` gets.
    fn turn_over(&self, c: DeviceId, col: ColumnId) -> Option<ListAction> {
        let ends = self.rows.get(&c).filter(|_| self.writable)?.ends;
        let strips = if self.picked.contains(&c) { self.picked.iter().copied().collect() } else { vec![c] };
        let mut p = StripendsParams { strips, ..StripendsParams::default() };
        match col {
            END_STOP_START => p.end_stop_start = Some(!ends.end_stop_start),
            END_STOP_END => p.end_stop_end = Some(!ends.end_stop_end),
            END_PLATE => p.end_plate = Some(!ends.end_plate),
            _ => return None,
        }
        ecad_engine::commands::line::<Stripends>(&p).ok().map(ListAction::Run)
    }

    /// `run` in strip `c`'s menu: its words, why it can't run on the strips picked, and its key.
    fn item(&self, run: TerminalsRun, c: DeviceId) -> MenuItem {
        use RowRun::{Delete, Duplicate, ItsPage, OnPanel};
        use TerminalsPart::Strip;
        let row = self.rows.get(&c);
        let several = self.picked.len() > 1 && self.picked.contains(&c);
        let one = |why: Option<&'static str>| if several { Some(tr!("workspace.rows.pick_one_row")) } else { why };
        let edit = |why: Option<&'static str>| if self.writable { why } else { Some(crate::text::label(crate::commands::actions::READ_ONLY)) };
        let (label, greyed, key) = match run {
            TerminalsRun::AddLast => (tr!("terminal_strips.menu.add_a_terminal"), edit(one(None)), None),
            TerminalsRun::Plan => {
                let none = self.plan_of(c).is_none().then(|| tr!("terminal_strips.edit.no_plan_page"));
                (tr!("terminal_strips.menu.go_to_its_plan"), one(none), None)
            }
            TerminalsRun::Row(Strip, ItsPage) => {
                let none = row.is_none_or(|r| !r.drawn).then(|| tr!("workspace.rows.device_not_drawn"));
                (tr!("cables.list.go_to_its_page"), one(none), None)
            }
            TerminalsRun::Row(Strip, OnPanel) => {
                let none = row.is_none_or(|r| !r.on_panel).then(|| tr!("workspace.rows.not_on_a_panel"));
                (tr!("terminal_strips.menu.go_to_its_panel"), one(none), None)
            }
            TerminalsRun::Renumber => (tr!("checks.panel.renumber"), edit(one(None)), None),
            TerminalsRun::PlaceByRule => (tr!("shell.ribbon.place_by_rule"), edit(None), None),
            TerminalsRun::Row(Strip, Duplicate) => (tr!("commands.actions.duplicate"), edit(None), Some("action.duplicate")),
            TerminalsRun::Row(Strip, Delete) => (tr!("commands.actions.delete"), edit(None), Some("action.delete")),
            _ => (tr!("commands.actions.properties"), one(None), None),
        };
        MenuItem { label: label.to_string(), greyed: greyed.map(str::to_string), key: key.and_then(crate::shell::keymap::first_words) }
    }
}

impl TableSource for StripsSource {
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

    fn group_levels(&self, col: ColumnId, group: &str) -> Vec<String> {
        crate::devices::list::groups_of(col == LOCATION || col == FUNCTION, group)
    }

    fn cell(&self, key: DeviceId, col: ColumnId) -> Cell {
        let Some(r) = self.rows.get(&key) else { return Cell::Empty };
        match col {
            TAG => Cell::Text(r.tag.clone()),
            crate::checks::column::CHECKS => self.checks_cell(key),
            DESCRIPTION => Cell::read(r.description.clone()),
            LOCATION => Cell::read(r.location.clone()),
            FUNCTION => Cell::read(r.function.clone()),
            PLAN => r.plan.as_ref().map_or(Cell::Empty, |(n, _)| Cell::go(n.clone())),
            POSITIONS => Cell::Number(r.positions as f64, ""),
            LEVELS => Cell::Number(f64::from(r.levels), ""),
            JUMPER_BARS => Cell::Number(r.jumper_bars as f64, ""),
            ACCESSORIES => Cell::Number(r.accessories as f64, ""),
            END_STOP_START => Cell::Check(r.ends.end_stop_start),
            END_STOP_END => Cell::Check(r.ends.end_stop_end),
            END_PLATE => Cell::Check(r.ends.end_plate),
            SPARE => Cell::Number(r.spare as f64, ""),
            _ => Cell::Empty,
        }
    }

    fn has_row_menu(&self) -> bool {
        true
    }

    fn row_menu(&self, key: DeviceId) -> Vec<MenuItem> {
        MENU.into_iter().map(|run| self.item(run, key)).collect()
    }

    fn row_label(&self, key: DeviceId, _: &ecad_widgets::table::Words) -> String {
        self.rows.get(&key).map(|r| tr!("terminal_strips.strips.strip_tag", tag = r.tag.clone())).unwrap_or_default()
    }
}

/// The strip list: its source, its table and what it last read.
#[derive(Debug)]
pub struct StripsView {
    pub source: StripsSource,
    pub table: Table<DeviceId>,
    built: Option<(u64, u64)>,
    /// The strips to pick once the list has them; the first is the one shown until then.
    wanted: Vec<DeviceId>,
    /// The strip shown last frame (its change moves Properties to the strip).
    shown: Option<DeviceId>,
}

impl Default for StripsView {
    fn default() -> Self {
        let mut table = Table::new("ecad.terminal_strips.list", tr!("generated.terminal_strips"));
        table.empty = tr!("reports.panel.no_terminal_strips_yet");
        Self { source: StripsSource { cols: columns(), ..StripsSource::default() }, table, built: None, wanted: Vec::new(), shown: None }
    }
}

impl StripsView {
    /// Pick `strips`, now or once the list has them; with none, the list shows its first.
    pub fn pick(&mut self, strips: Vec<DeviceId>) {
        self.table.selection.set([]);
        self.wanted = strips;
        self.pick_wanted();
    }

    fn pick_wanted(&mut self) {
        if !self.wanted.is_empty() && self.wanted.iter().all(|c| self.source.rows.contains_key(c)) {
            let wanted = std::mem::take(&mut self.wanted);
            self.table.reveal(&wanted);
            // Also those a filter hides: their terminals are shown.
            self.table.selection.set(wanted);
        }
    }

    /// Bring the list up to date with the models.
    pub fn sync(&mut self, serial: u64, doc: &ecad_model::Document, o: &ReportModels) {
        let key = (serial, o.build_id);
        if self.built == Some(key) {
            return;
        }
        self.built = Some(key);
        let shown = o.strips.sorted();
        self.source.keys = shown.iter().map(|s| s.component).collect();
        let book = ecad_model::document::book::Book::of(doc);
        self.source.rows = shown.iter().map(|s| (s.component, StripRow::of(s, doc, book))).collect();
        self.source.checks.copied();
        self.table.update(&self.source, Changed::All);
        self.wanted.retain(|c| doc.devices().contains_key(c));
        self.pick_wanted();
    }

    /// The selected strip, or the first when none is.
    pub fn selected(&self) -> Option<DeviceId> {
        let wanted = self.wanted.first().copied();
        wanted
            .or_else(|| self.table.selection.cursor())
            .or_else(|| self.table.selection.keys().iter().next().copied())
            .or_else(|| self.source.keys.first().copied())
    }

    /// The strips picked, in the order shown: the one its table is of when no more are.
    pub fn picked(&self) -> Vec<DeviceId> {
        let one = self.selected();
        let many = self.source.keys.iter().copied().filter(|k| self.table.selection.contains(*k)).collect::<Vec<_>>();
        if one.is_some_and(|c| many.contains(&c)) { many } else { one.into_iter().collect() }
    }

    /// Draw the list. Returns whether the person picked a strip this frame, the one shown too, and what the list asks for: the plan page
    /// whose go-to was clicked, or an item of a strip's menu.
    pub fn show(&mut self, ui: &mut eframe::egui::Ui, writable: bool) -> (bool, Vec<ListAction>) {
        let (mut out, mut clicked) = (Vec::new(), false);
        self.source.writable = writable;
        if self.source.picked != *self.table.selection.keys() {
            self.source.picked.clone_from(self.table.selection.keys());
        }
        for e in self.table.show(ui, &self.source) {
            if self.source.asks_checks(&e) {
                continue;
            }
            match e {
                TableEvent::Export(what) => crate::workspace::export(ui, what),
                TableEvent::Selected(_) => clicked = true,
                TableEvent::Button { key, col, .. } => out.extend(self.source.turn_over(key, col)),
                TableEvent::GoTo { key, .. } => {
                    out.extend(self.source.plan_of(key).map(|pg| ListAction::GoTo(pg, ecad_model::Pt::default())));
                }
                _ => {}
            }
        }
        if let Some((key, item)) = self.table.take_menu() {
            if !self.table.selection.contains(key) {
                self.table.selection.click(key);
            }
            out.extend(MENU.get(item).map(|run| ListAction::Terminals(*run, None)));
        }
        let now = self.selected();
        let picked = clicked || (now != self.shown && self.shown.is_some());
        self.shown = now;
        (picked, out)
    }
}

/// Strip `c`'s terminal plan page: its own plan page, else the book's terminal plan.
fn plan_page(doc: &ecad_model::Document, c: DeviceId) -> Option<ecad_model::PageId> {
    let own = doc.pages().iter().find(|(_, p)| matches!(p.kind, ecad_model::PageKind::TerminalStrip { strip } if strip == c)).map(|(k, _)| *k);
    own.or_else(|| {
        doc.pages()
            .iter()
            .find(|(_, p)| matches!(p.kind, ecad_model::PageKind::Generated(g) if g == ecad_model::GenKind::TerminalBlocks))
            .map(|(k, _)| *k)
    })
}

/// Properties for strip `c` as a group: its name and words, a go-to to its plan page, its own fields
/// (edited as the device it is: tag, description, location, function) and what it holds.
pub(crate) fn detail(t: &crate::shell::app::App, c: DeviceId) -> Option<crate::workspace::detail::Detail> {
    use crate::workspace::detail::{Detail, Go, Section, read};
    let r = t.dialogs.reports.as_ref()?.strip_list.source.rows.get(&c)?.clone();
    // A strip is a grouping, as a PLC node is: its head, Identity and what it holds. Each terminal in it
    // is the thing with a part and a symbol.
    let device = t.panel.devices.source.row(c).map(|d| &d.entry);
    let symbols = device.map(|e| e.symbols.as_slice()).unwrap_or_default();
    let place = symbols.first().map(|s| s.place.clone());
    let subtitle = crate::workspace::detail::kind_line(tr!("prompt.terminal_strips.interact.terminal_blocks.terminal_strip"), &[&r.description]);
    // The go-to names the place it goes to: where it is drawn, else its terminal plan.
    let go = match &place {
        Some(p) => Some((p.clone(), Go::Symbols(symbols.iter().map(|s| s.rep).collect()))),
        None => r.plan.as_ref().map(|(n, pg)| (n.clone(), Go::Place(*pg, ecad_model::Pt::default()))),
    };
    Some(Detail {
        title: r.tag.clone(),
        subtitle,
        go,
        about: vec![ecad_electrical::checks::About::Device(c)],
        editor: true,
        group: true,
        sections: vec![Section {
            title: tr!("terminal_strips.strips.holds"),
            props: vec![
                read(tr!("properties.positions"), r.positions.to_string()),
                read(tr!("terminal_strips.strips.levels"), r.levels.to_string()),
                read(tr!("terminal_strips.strips.jumper_bars"), r.jumper_bars.to_string()),
                read(tr!("reports.panel.accessories"), r.accessories.to_string()),
                read(tr!("reports.headers.spare"), r.spare.to_string()),
            ],
            ..Section::default()
        }],
        ..Detail::default()
    })
}
