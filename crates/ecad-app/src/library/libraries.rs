//! Library ▸ Libraries: the libraries of this computer, and under them what the one picked holds, what the open project took from it and
//! what of it was left out. What is offered to pick from is switched here for each group. Beside it stands In this project
//! ([`super::in_project`]).
//!
//! The list is the computer's ([`Shelf`]), read beside the window; the project adds what it uses. Nothing in the list changes the project.
//!
//! **Update map:** the rows are worked out again when the shelf or the project changed, another library is picked or the language is
//! another.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use ecad_engine::images::commands::size_words;
use ecad_engine::libraries::{Finding, Group, Header, Holds, Listed, Place, Shelf, State, Used, Why, used};
use ecad_model::{Document, LibraryId};
use ecad_text_macros::{en, tr};
use ecad_widgets::prim::{self, Button, Kind, Tone};
use ecad_widgets::table::{Align, Cell, Changed, Column, ColumnId, Table, TableEvent, TableSource, Width};
use ecad_widgets::tokens::{line, size, space, ui_type};
use eframe::egui::{self, Rect, RichText, pos2, vec2};

use crate::commands::ribbon::LibrariesRun;
use crate::reports::report::DASH;
use crate::shell::app::App;
use crate::shell::bar;
use crate::shell::ribbon::Greyed;
use crate::workspace::panels::Stack;

/// Stable ids (author ids).
pub const LIST: &str = "ecad.libraries.list";
pub const GROUPS: &str = "ecad.libraries.groups";
pub const HOLDS: &str = "ecad.libraries.holds";
pub const USED: &str = "ecad.libraries.used";
pub const LEFT_OUT: &str = "ecad.libraries.left_out";
pub const IN_PROJECT: &str = "ecad.libraries.in_project";
pub const COPY: &str = "ecad.libraries.copy";
pub const TRY_AGAIN: &str = "ecad.libraries.try_again";
pub const SHOW_FOLDER: &str = "ecad.libraries.show_folder";
pub const STANDARD: &str = "ecad.libraries.standard";
/// The view's area.
const VIEW: &str = "ecad.library.libraries.view";

/// How high the row of the two tabs is, and that of the tabs of the library picked.
const HEAD_H: f32 = 34.0;
const TABS_H: f32 = 28.0;
/// The list shows at most so many rows before it scrolls, and at least so many.
const LIST_ROWS: std::ops::RangeInclusive<usize> = 2..=8;
/// How soon the window looks again while files are read.
const SOON: Duration = Duration::from_millis(100);

/// The column of [`GROUPS`] with the switch, and the one that says where a group's things are found.
const OFFERED: ColumnId = ColumnId(2);
const FOUND_AT: ColumnId = ColumnId(4);

/// The headings of the columns with a count.
const COUNTS: [&str; 2] = [en!("libraries.used_here"), en!("power.list.placed")];

/// Rows worked out before they are drawn.
#[derive(Debug, Default)]
pub(crate) struct Rows {
    cols: Vec<Column>,
    keys: Vec<usize>,
    pub(crate) cells: Vec<Vec<Cell>>,
}

impl Rows {
    /// These columns with these cells, a row for each list of them.
    pub(super) fn new(cols: Vec<Column>, cells: Vec<Vec<Cell>>) -> Rows {
        Rows { cols, keys: (0..cells.len()).collect(), cells }
    }

    /// Columns of these titles and widths; a width of 0 takes what is left.
    fn of(cols: &[(&'static str, f32)], cells: Vec<Vec<Cell>>) -> Rows {
        let col = |(i, (title, w)): (usize, &(&'static str, f32))| {
            let width = if *w > 0.0 { Width::Initial(*w) } else { Width::Remainder };
            let c = Column::read(u16::try_from(i).unwrap_or_default(), *title, width).unsorted();
            if COUNTS.contains(title) { c.align(Align::Right) } else { c }
        };
        Rows::new(cols.iter().enumerate().map(col).collect(), cells)
    }
}

impl TableSource for Rows {
    type Key = usize;
    fn columns(&self) -> &[Column] {
        &self.cols
    }
    fn keys(&self) -> &[usize] {
        &self.keys
    }
    fn cell(&self, k: usize, col: ColumnId) -> Cell {
        self.cells.get(k).and_then(|r| r.get(usize::from(col.0))).cloned().unwrap_or(Cell::Empty)
    }
}

/// A table with its rows.
#[derive(Debug)]
pub(crate) struct Sheet {
    pub(crate) rows: Rows,
    table: Table<usize>,
}

impl Sheet {
    pub(super) fn new(id: &'static str, name: &'static str) -> Sheet {
        let mut table = Table::new(id, name);
        table.toolbar = false;
        Sheet { rows: Rows::default(), table }
    }

    pub(super) fn put(&mut self, rows: Rows) {
        self.rows = rows;
        self.table.update(&self.rows, Changed::All);
    }

    /// Picks the row `at`, or none.
    pub(super) fn pick(&mut self, at: Option<usize>) {
        self.table.selection.set(at);
    }

    /// Draws it, `high` at most; what was done in it.
    pub(super) fn show(&mut self, ui: &mut egui::Ui, high: f32) -> Vec<TableEvent<usize>> {
        let wide = ui.available_width();
        let shown = ui.allocate_ui(vec2(wide, high), |ui| {
            ui.set_min_height(high);
            self.table.show(ui, &self.rows)
        });
        let mut events = shown.inner;
        events.retain(|e| match e {
            TableEvent::Export(what) => {
                crate::workspace::export(ui, what.clone());
                false
            }
            _ => true,
        });
        events
    }
}

/// The height of a table of `n` rows with its heading.
pub(super) fn rows_h(n: usize) -> f32 {
    (n as f32 + 1.0) * size::ROW_TABLE + 14.0
}

/// What is shown of the library picked.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Part {
    #[default]
    Holds,
    Used,
    LeftOut,
}

/// A library as the list shows it.
#[derive(Debug, Clone)]
pub(crate) struct Row {
    pub(crate) listed: Listed,
    /// What the project goes by it for; blank with no project open.
    place: String,
    /// What the project took from it.
    pub(crate) used: Vec<Used>,
}

/// What the rows were worked out for: the shelf's serial, the project and its change count, and the language.
pub(super) type Seen = (u64, Option<crate::library::search::At>, &'static str);

/// Library ▸ Libraries' state.
#[derive(Debug)]
pub struct Libraries {
    /// The libraries of this computer, which the open project places from too.
    pub shelf: Arc<Shelf>,
    /// The file of the library picked; `None` is ISO.
    pub picked: Option<PathBuf>,
    pub part: Part,
    /// In this project is shown, not the list.
    pub in_project: bool,
    pub(crate) project: Box<super::in_project::InProject>,
    /// A change of the project's standard that was asked for, and the question about it.
    pub(crate) wanted: Option<super::standard_change::Wanted>,
    pub(crate) ask: Option<Box<super::standard_change::Ask>>,
    pub(crate) rows: Vec<Row>,
    pub(crate) list: Sheet,
    pub(crate) groups: Sheet,
    pub(crate) took: Sheet,
    pub(crate) left_out: Sheet,
    stack: Stack,
    seen: Option<Seen>,
    /// Which library the three tables of the one picked were filled for.
    filled: Option<Option<PathBuf>>,
    /// The files were looked at since the program started.
    looked: bool,
    /// The window had the keyboard last frame: its files are looked at again when it comes back.
    focused: bool,
    /// The pass it was last drawn in: shown again after another view, the files are looked at.
    drawn: u64,
}

impl Default for Libraries {
    fn default() -> Self {
        let host = crate::shell::host::host();
        Libraries {
            shelf: Shelf::with_installed(host.settings.clone(), host.libraries.clone()),
            picked: None,
            part: Part::Holds,
            in_project: false,
            project: Box::default(),
            wanted: None,
            ask: None,
            rows: Vec::new(),
            list: Sheet::new(LIST, en!("settings.later.libraries")),
            groups: Sheet::new(GROUPS, en!("libraries.what_it_holds")),
            took: Sheet::new(USED, en!("library.browser.used_in_this_project")),
            left_out: Sheet::new(LEFT_OUT, en!("reports.bom_setup.wires_out")),
            stack: Stack::new(2),
            seen: None,
            filled: None,
            looked: false,
            focused: false,
            drawn: 0,
        }
    }
}

/// The name of a group.
pub(super) fn group_name(g: Group) -> &'static str {
    match g {
        Group::Symbols => tr!("library.browser.symbols"),
        Group::Rules => tr!("libraries.group.rules"),
        Group::Wires => tr!("shell.home.guide_wires"),
        Group::Terminals => tr!("settings.topic.terminals_and_connectors"),
        Group::Plc => tr!("shell.workspace.plc_tab"),
        Group::Pages => tr!("developer.debugger.pages"),
        Group::Panel => tr!("wires.rating.panel"),
        Group::Reports => tr!("shell.reports"),
        Group::Parts => tr!("devices.detail.parts"),
        Group::Circuits => tr!("libraries.group.circuits"),
        Group::Tags => tr!("libraries.group.tags"),
        Group::Text => tr!("libraries.group.text"),
        Group::Company => tr!("settings.project.company"),
    }
}

/// `38 symbols`.
fn holds_words(what: Holds, n: usize) -> String {
    let n = n as u64;
    match what {
        Holds::Symbols => tr!("library.browser.n_symbol", n = n),
        Holds::Supplies => tr!("libraries.n_supplies", n = n),
        Holds::Potentials => tr!("libraries.n_potentials", n = n),
        Holds::WireSizes => tr!("libraries.n_wire_sizes", n = n),
        Holds::Colours => tr!("libraries.n_colours", n = n),
        Holds::CoreSchemes => tr!("libraries.n_core_schemes", n = n),
        Holds::CableTypes => tr!("libraries.n_cable_types", n = n),
        Holds::WireTypes => tr!("libraries.n_wire_types", n = n),
        Holds::Glands => tr!("libraries.n_glands", n = n),
        Holds::TerminalTypes => tr!("libraries.n_terminal_types", n = n),
        Holds::ConnectorFamilies => tr!("libraries.n_connector_families", n = n),
        Holds::SlotWirings => tr!("libraries.n_slot_wirings", n = n),
        Holds::Papers => tr!("libraries.n_papers", n = n),
        Holds::TitleBlocks => tr!("libraries.n_title_blocks", n = n),
        Holds::Reports => tr!("libraries.n_reports", n = n),
        Holds::Circuits => tr!("libraries.n_circuits", n = n),
        Holds::Parts => tr!("libraries.n_parts", n = n),
        Holds::Pictures => tr!("libraries.n_pictures", n = n),
        Holds::Values => tr!("libraries.n_values", n = n),
    }
}

/// Where a person finds the things of `g` of `l`. The other half says whether it is a way there.
fn found_at(l: &Listed, g: Group) -> (String, bool) {
    let symbols_off = g == Group::Symbols && !l.offers(g);
    if symbols_off {
        return (tr!("libraries.not_shown").to_string(), false);
    }
    if matches!(g, Group::Tags | Group::Text | Group::Company) {
        return (tr!("commands.actions.settings_standards").to_string(), true);
    }
    if g == Group::Symbols {
        let not_yet = l.read.as_ref().map_or(0, |r| r.not_placed);
        let own = tr!("shell.symbol_library.name").to_string();
        return (if not_yet == 0 { own } else { format!("{own}. {}", tr!("libraries.n_not_placed", n = not_yet as u64)) }, false);
    }
    if l.file.is_some() {
        return (tr!("libraries.not_picked_yet").to_string(), false);
    }
    let at = match g {
        Group::Rules => tr!("libraries.at.rules"),
        Group::Wires => tr!("libraries.at.wires"),
        Group::Terminals => tr!("libraries.at.terminals"),
        Group::Plc => tr!("shell.workspace.plc_tab"),
        Group::Pages => tr!("libraries.at.pages"),
        Group::Reports => tr!("shell.reports"),
        _ => tr!("commands.actions.settings_standards"),
    };
    (at.to_string(), false)
}

/// Why a library can't be used, as a sentence.
fn why_words(why: &Why) -> String {
    match why {
        Why::Gone => tr!("libraries.why.gone").to_string(),
        Why::SameAs(name) => tr!("libraries.why.same_as", name = name.clone()),
        Why::Said(said) => tr!("libraries.why.said", why = said.clone()),
    }
}

/// Where a finding is, as `parts/breakers.csv, column 9`.
fn where_words(f: &Finding) -> String {
    let at = match f.place {
        Place::File => return f.file.to_string(),
        Place::Line(n) => tr!("libraries.place.line", n = n.to_string()),
        Place::Row(n) => tr!("libraries.place.row", n = n.to_string()),
        Place::Column(n) => tr!("libraries.place.column", n = n.to_string()),
        Place::Cell { row, column } => tr!("libraries.place.cell", row = row.to_string(), column = column.to_string()),
    };
    format!("{}, {at}", f.file)
}

/// What was left out: its kind, by the folder it stands in, and the name of its file.
fn left_out_name(f: &Finding) -> String {
    let (folder, name) = f.file.rsplit_once('/').unwrap_or(("", &f.file));
    let kind = match folder.split('/').next().unwrap_or_default() {
        "symbols" | "symbol" => tr!("commands.actions.symbol"),
        "parts" | "part_terminals" | "part" => tr!("cables.editor.part"),
        "images" => tr!("library.images.image"),
        "reports" => tr!("cmd.report"),
        _ => return name.to_string(),
    };
    format!("{kind}: {}", name.split('.').next().unwrap_or(name))
}

/// What the project goes by the library `id` for: its standard, the layer under another, or to pick from.
fn place_words(doc: &Document, id: Option<LibraryId>) -> String {
    let layers: Vec<(LibraryId, String)> = doc.standard_layers().map(|(l, x)| (l, x.name.to_string())).collect();
    match id.and_then(|id| layers.iter().position(|(l, _)| *l == id)) {
        Some(0) => tr!("library.browser.standard").to_string(),
        Some(n) => {
            tr!("devices.structure.under_name", name = n.checked_sub(1).and_then(|n| layers.get(n)).map(|(_, x)| x.clone()).unwrap_or_default())
        }
        None => tr!("libraries.to_pick_from").to_string(),
    }
}

/// A text, a dash where there is none.
fn or_dash(t: &str) -> String {
    if t.is_empty() { DASH.to_string() } else { t.to_string() }
}

/// What the list says of how a library is.
fn state_cell(l: &Listed) -> Cell {
    let left_out = l.read.as_ref().map_or(0, |r| r.left_out_count);
    match &l.state {
        State::Reading => Cell::read(tr!("libraries.state.reading")),
        State::Away => Cell::Badge(tr!("libraries.state.away").to_string(), Tone::Warning),
        State::Unreadable(_) => Cell::Badge(tr!("libraries.state.unreadable").to_string(), Tone::Error),
        State::UpToDate if l.read.as_ref().is_some_and(|r| r.layers.iter().any(|x| !x.lacks.is_empty())) => {
            Cell::Badge(tr!("libraries.state.no_standard").to_string(), Tone::Warning)
        }
        State::UpToDate if left_out > 0 => Cell::Badge(tr!("libraries.n_left_out", n = left_out as u64), Tone::Warning),
        State::UpToDate => Cell::read(tr!("libraries.state.up_to_date")),
    }
}

fn count_cell(n: usize) -> Cell {
    if n == 0 { Cell::Empty } else { Cell::Number(n as f64, "") }
}

fn file_words(l: &Listed) -> String {
    match &l.file {
        None => tr!("settings.style_catalogues.badge_built_in").to_string(),
        Some(_) if l.installed => tr!("libraries.installed").to_string(),
        Some(f) => f.display().to_string(),
    }
}

/// That the same library is there from the other place too, and why this one is used.
fn instead_words(l: &Listed) -> Option<String> {
    let o = l.instead_of.as_ref()?;
    Some(if o.installed {
        tr!("libraries.instead_of_installed", version = o.version.clone())
    } else {
        tr!("libraries.instead_of_opened", version = o.version.clone(), file = o.file.display().to_string())
    })
}

fn list_rows(rows: &[Row]) -> Rows {
    const COLS: &[(&str, f32)] = &[
        (en!("shell.state.library"), 165.0),
        (en!("simulation.plc.opcua.made_by"), 130.0),
        (en!("publish.version"), 70.0),
        (en!("library.images.state"), 200.0),
        (en!("libraries.in_this_project"), 175.0),
        (en!("libraries.used_here"), 85.0),
        (en!("developer.debugger.file"), 0.0),
    ];
    let row = |r: &Row| {
        let h = r.listed.header();
        vec![
            Cell::Text(r.listed.name()),
            Cell::read(or_dash(h.and_then(|h| h.made_by.as_deref()).unwrap_or_default())),
            Cell::Text(or_dash(&h.map(|h| h.version.to_string()).unwrap_or_default())),
            state_cell(&r.listed),
            Cell::read(r.place.clone()),
            count_cell(r.used.len()),
            Cell::read(file_words(&r.listed)),
        ]
    };
    Rows::of(COLS, rows.iter().map(row).collect())
}

fn group_rows(r: &Row) -> Rows {
    const COLS: &[(&str, f32)] = &[
        (en!("reports.panel.group"), 190.0),
        (en!("terminal_strips.strips.holds"), 285.0),
        (en!("libraries.offered"), 75.0),
        (en!("libraries.used_here"), 85.0),
        (en!("libraries.where_you_find_it"), 0.0),
    ];
    let l = &r.listed;
    let row = |(g, holds): &(Group, Vec<(Holds, usize)>)| {
        let (at, go) = found_at(l, *g);
        vec![
            Cell::Text(group_name(*g).to_string()),
            Cell::read(holds.iter().map(|(what, n)| holds_words(*what, *n)).collect::<Vec<_>>().join(", ")),
            if g.offered() { Cell::Toggle(l.offers(*g)) } else { Cell::Empty },
            count_cell(r.used.iter().filter(|u| u.group == *g).count()),
            if go { Cell::go(at) } else { Cell::read(at) },
        ]
    };
    Rows::of(COLS, l.read.iter().flat_map(|x| &x.groups).map(row).collect())
}

fn used_rows(r: &Row) -> Rows {
    const COLS: &[(&str, f32)] = &[
        (en!("library.images.name"), 285.0),
        (en!("reports.panel.group"), 190.0),
        (en!("publish.version"), 90.0),
        (en!("power.list.placed"), 85.0),
        (en!("libraries.this_projects_copy"), 0.0),
    ];
    let own = r.listed.file.is_some();
    let row = |u: &Used| {
        let copy = match (own, u.edited) {
            (_, true) => tr!("libraries.copy_edited"),
            (true, false) => tr!("libraries.copy_as_taken"),
            (false, false) => tr!("settings.style_catalogues.badge_built_in"),
        };
        vec![Cell::Text(u.name.clone()), Cell::read(group_name(u.group)), Cell::Text(u.version.to_string()), count_cell(u.placed), Cell::read(copy)]
    };
    Rows::of(COLS, r.used.iter().map(row).collect())
}

fn left_out_rows(r: &Row) -> Rows {
    const COLS: &[(&str, f32)] = &[
        (en!("reports.bom_setup.wires_out"), 260.0),
        (en!("inspector.layout_tab.where"), 300.0),
        (en!("libraries.what_is_wrong"), 300.0),
        (en!("libraries.what_to_write"), 0.0),
    ];
    let row = |f: &Finding| vec![Cell::Text(left_out_name(f)), Cell::read(where_words(f)), Cell::read(f.what.clone()), Cell::read(or_dash(&f.write))];
    Rows::of(COLS, r.listed.left_out().iter().map(row).collect())
}

/// `Example Works 1.4`, `ISO 1.2 with Base 1.0`.
fn title(l: &Listed) -> String {
    let Some(read) = &l.read else { return l.name() };
    let named = |h: &Header| format!("{} {}", h.name, h.version);
    match &read.with {
        Some(base) => tr!("libraries.title_with", library = named(&read.header), base = named(base)),
        None => named(&read.header),
    }
}

/// How many of the groups with things to pick are offered. Those of ISO always are, but its symbols can be turned off; of another library,
/// those that nothing is picked from yet are not.
fn offered_words(l: &Listed) -> String {
    let things = |holds: &[(Holds, usize)]| holds.iter().any(|(what, _)| *what != Holds::Values);
    let groups: Vec<Group> = l.read.iter().flat_map(|r| &r.groups).filter(|(_, holds)| things(holds)).map(|(g, _)| *g).collect();
    let on = |g: &&Group| if g.offered() { l.offers(**g) } else { l.file.is_none() };
    match (groups.iter().filter(on).count(), groups.len()) {
        (_, 0) => String::new(),
        (on, all) if on == all => tr!("libraries.all_offered").to_string(),
        (on, all) => tr!("libraries.some_offered", on = on.to_string(), all = all.to_string()),
    }
}

/// What a person did in the view.
enum Did {
    Pick(Option<PathBuf>),
    Offer(Group, bool),
    Standard,
    TryAgain,
}

impl Libraries {
    /// Reads the libraries of this computer, when that was not begun yet.
    pub(crate) fn read_once(&self) {
        if !self.shelf.reading() && self.shelf.listed().iter().any(|l| l.state == State::Reading) {
            self.shelf.look();
        }
    }

    /// The row of the library picked, or of the one that is used for it; ISO when it is gone.
    pub(crate) fn current(&self) -> Option<&Row> {
        let passed_over = |r: &&Row| r.listed.instead_of.as_ref().is_some_and(|o| Some(&o.file) == self.picked.as_ref());
        let rows = || self.rows.iter();
        rows().find(|r| r.listed.file == self.picked).or_else(|| rows().find(passed_over)).or_else(|| self.rows.first())
    }

    fn fill(&mut self, seen: Seen, rows: Vec<Row>) {
        self.rows = rows;
        self.picked = self.current().and_then(|r| r.listed.file.clone());
        self.list.put(list_rows(&self.rows));
        self.seen = Some(seen);
        self.filled = None;
    }

    /// Fills the tables of the library picked.
    fn fill_picked(&mut self) {
        if self.filled.as_ref() == Some(&self.picked) {
            return;
        }
        let Some(r) = self.current().cloned() else { return };
        self.groups.put(group_rows(&r));
        self.took.put(used_rows(&r));
        self.left_out.put(left_out_rows(&r));
        if self.part == Part::LeftOut && r.listed.left_out().is_empty() {
            self.part = Part::Holds;
        }
        let at = self.rows.iter().position(|x| x.listed.file == self.picked);
        self.list.table.selection.set(at);
        self.filled = Some(self.picked.clone());
    }

    /// The library picked, under the list.
    fn show_picked(&mut self, ui: &mut egui::Ui) -> Option<Did> {
        let r = self.current()?.clone();
        if let State::Unreadable(why) = &r.listed.state {
            return cant_open(ui, why, &r);
        }
        if r.listed.read.is_none() {
            small(ui, tr!("libraries.state.reading"));
            return None;
        }
        if let Some(words) = instead_words(&r.listed) {
            prim::note(ui, &words, Tone::Neutral);
            ui.add_space(space::S);
        }
        let left_out = r.listed.read.as_ref().map_or(0, |x| x.left_out_count);
        let used = format!("{}  {}", tr!("library.browser.used_in_this_project"), r.used.len());
        let left = format!("{}  {left_out}", tr!("reports.bom_setup.wires_out"));
        let all = [(HOLDS, tr!("libraries.what_it_holds")), (USED, used.as_str()), (LEFT_OUT, left.as_str())];
        let parts = [Part::Holds, Part::Used, Part::LeftOut];
        let shown = if left_out > 0 { &all[..] } else { &all[..2] };
        let on = parts.iter().position(|p| *p == self.part).unwrap_or_default();
        if let Some(part) = prim::tabs(ui, TABS_H, shown, on).and_then(|i| parts.get(i)) {
            self.part = *part;
        }
        ui.add_space(space::S);
        let room = |ui: &egui::Ui, n: usize, under: f32| rows_h(n).min(ui.available_height() - under).max(rows_h(1));
        match self.part {
            Part::Holds => {
                let high = room(ui, self.groups.rows.keys.len(), 0.0);
                self.groups.show(ui, high).into_iter().find_map(|e| group_event(&r.listed, &e))
            }
            Part::Used if r.used.is_empty() => {
                small(ui, tr!("libraries.nothing_used"));
                None
            }
            Part::Used => {
                let high = room(ui, self.took.rows.keys.len(), 0.0);
                self.took.show(ui, high);
                None
            }
            Part::LeftOut => {
                let high = room(ui, self.left_out.rows.keys.len(), size::CONTROL + space::S);
                self.left_out.show(ui, high);
                ui.horizontal(|ui| {
                    let b = ui.add(Button::new(tr!("libraries.copy_this_list")).kind(Kind::Secondary).small());
                    prim::author_id(&b, COPY);
                    if b.clicked() {
                        ui.ctx().copy_text(r.listed.left_out().iter().map(ToString::to_string).collect::<Vec<_>>().join("\n"));
                    }
                    let more = left_out.saturating_sub(r.listed.left_out().len());
                    if more > 0 {
                        small(ui, &tr!("libraries.n_more", n = more.to_string()));
                    }
                    small(ui, tr!("libraries.the_rest_is_used"));
                });
                None
            }
        }
    }
}

/// What a click in the groups of `l` asks.
fn group_event(l: &Listed, e: &TableEvent<usize>) -> Option<Did> {
    let group = |key: &usize| l.read.as_ref()?.groups.get(*key).map(|(g, _)| *g);
    match e {
        TableEvent::Button { key, col: OFFERED, .. } => group(key).filter(|g| g.offered()).map(|g| Did::Offer(g, !l.offers(g))),
        TableEvent::GoTo { col: FOUND_AT, .. } => Some(Did::Standard),
        _ => None,
    }
}

/// A library that can't be used: why, and what that means for the project.
fn cant_open(ui: &mut egui::Ui, why: &Why, r: &Row) -> Option<Did> {
    ui.add_space(space::S);
    prim::note(ui, &why_words(why), Tone::Error);
    ui.add_space(space::S);
    let keeps = (!r.used.is_empty()).then(|| tr!("libraries.project_keeps", what = holds_words(Holds::Symbols, r.used.len())));
    for words in [Some(tr!("libraries.nothing_offered").to_string()), keeps].into_iter().flatten() {
        let ink = ecad_widgets::color(ecad_widgets::SHELL.text);
        ui.add(egui::Label::new(RichText::new(words).font(bar::font(ui, ui_type::BODY)).color(ink)).wrap());
    }
    ui.add_space(space::M);
    let b = ui.add(Button::new(tr!("libraries.try_again")).kind(Kind::Secondary).small());
    prim::author_id(&b, TRY_AGAIN);
    b.clicked().then_some(Did::TryAgain)
}

pub(super) fn small(ui: &mut egui::Ui, words: &str) {
    let ink = ecad_widgets::color(ecad_widgets::SHELL.text_2);
    ui.add(egui::Label::new(RichText::new(words).font(bar::font(ui, ui_type::SMALL)).color(ink)).wrap());
}

/// A language, said in its own words.
fn language_name(l: ecad_model::Language) -> &'static str {
    match l {
        ecad_model::Language::English => tr!("languages.english"),
        ecad_model::Language::German => tr!("languages.deutsch"),
        ecad_model::Language::French => tr!("languages.fran_ais"),
    }
}

/// The library's own folder, to show it in the system's file manager.
fn folder_of(l: &Listed) -> Option<&Path> {
    l.file.as_deref().and_then(Path::parent)
}

impl App {
    /// Has the files looked at when the program starts with some and when the window gets the keyboard back, and draws again while they are
    /// read. Called every frame.
    pub(crate) fn follow_libraries(&mut self, ctx: &egui::Context) {
        let focused = ctx.input(|i| i.focused);
        let v = &mut self.library.libraries;
        let back = focused && !std::mem::replace(&mut v.focused, focused);
        if (!v.looked || back) && v.shelf.has_files() {
            v.looked = true;
            v.shelf.look();
        }
        if v.shelf.reading() {
            ctx.request_repaint_after(SOON);
        }
        if let Some(said) = v.shelf.take_said() {
            self.cad.session.echo(said);
        }
    }

    /// What the rows of Libraries are worked out for now.
    pub(super) fn libraries_seen(&mut self) -> Seen {
        let at = self.project_open().then(|| (self.seen.project_serial, self.change_count()));
        (self.library.libraries.shelf.serial(), at, crate::text::current())
    }

    /// The libraries and what the project took from each, when something of it changed. Those of the project's standard come first.
    fn read_libraries(&mut self) {
        let seen = self.libraries_seen();
        if self.library.libraries.seen == Some(seen) {
            return;
        }
        let on_iso = self.read_doc(Document::stands_on_iso).unwrap_or(true);
        let listed = self.library.libraries.shelf.listed_for(on_iso);
        let rows = |doc: Option<&Document>| {
            let layers: Vec<LibraryId> = doc.map(|d| d.standard_layers().map(|(id, _)| id).collect()).unwrap_or_default();
            let row = |l: &Listed| Row {
                place: doc.map(|d| place_words(d, l.id())).unwrap_or_default(),
                used: doc.zip(l.id()).map(|(d, id)| used(d, id)).unwrap_or_default(),
                listed: l.clone(),
            };
            let mut rows: Vec<Row> = listed.iter().map(row).collect();
            rows.sort_by_key(|r| r.listed.id().and_then(|id| layers.iter().position(|l| *l == id)).unwrap_or(layers.len()));
            rows
        };
        let rows = self.read_doc(|doc| rows(Some(doc))).unwrap_or_else(|| rows(None));
        self.library.libraries.fill(seen, rows);
    }

    /// Library ▸ Libraries: the list, and the library picked under it.
    pub(crate) fn libraries_view(&mut self, ui: &mut egui::Ui, main: Rect) {
        let s = ecad_widgets::SHELL;
        let pass = ui.ctx().cumulative_pass_nr();
        let v = &mut self.library.libraries;
        if pass > v.drawn + 1 || v.drawn == 0 {
            v.shelf.look();
            ui.ctx().request_repaint_after(SOON);
        }
        v.drawn = pass;
        self.read_libraries();
        let v = &mut self.library.libraries;
        v.fill_picked();
        crate::shell::fill(ui, main, s.backdrop);
        let head = Rect::from_min_size(main.min, vec2(main.width(), HEAD_H));
        ui.painter().rect_filled(head, 0.0, ecad_widgets::color(s.panel));
        ui.painter().hline(head.x_range(), head.bottom() - 0.5, egui::Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(s.line)));
        ui.scope_builder(egui::UiBuilder::new().max_rect(head.shrink2(vec2(space::M, 0.0))), |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = space::XS;
                let tabs = [("ecad.libraries.tab", tr!("settings.later.libraries")), (IN_PROJECT, tr!("libraries.in_this_project"))];
                if let Some(at) = prim::tabs(ui, HEAD_H, &tabs, usize::from(v.in_project)) {
                    v.in_project = at == 1;
                }
            });
        });
        let body = Rect::from_min_max(pos2(main.left(), head.bottom() + space::S), main.max);
        if v.in_project {
            crate::shell::in_rect(ui, body, VIEW, |ui| self.in_project_view(ui));
            return;
        }
        let mut did = None;
        crate::shell::in_rect(ui, body, VIEW, |ui| {
            ui.spacing_mut().item_spacing.y = space::S;
            did = v.show(ui);
        });
        if let Some(did) = did {
            self.libraries_do(did);
        }
    }

    fn libraries_do(&mut self, did: Did) {
        let on_iso = self.read_doc(Document::stands_on_iso).unwrap_or(true);
        let v = &mut self.library.libraries;
        let file = v.picked.clone();
        let r = match did {
            Did::Pick(file) => {
                v.picked = file;
                self.open_inspector();
                Ok(())
            }
            Did::Offer(group, on) => v.shelf.offer(file.as_deref(), group, on, on_iso),
            Did::Standard => {
                self.open_settings(crate::settings::Section::Standard);
                Ok(())
            }
            Did::TryAgain => {
                if let Some(file) = file {
                    v.shelf.try_again(&file);
                }
                Ok(())
            }
        };
        if let Err(e) = r {
            self.show_error(e.to_string());
        }
    }

    /// Opens the library file at `path` and picks it. What comes of reading it is said in the list.
    pub fn open_library(&mut self, path: &str) {
        let r = self.resolve(path).map_err(|e| e.to_string()).and_then(|at| {
            let v = &mut self.library.libraries;
            v.picked = Some(v.shelf.open(&at).map_err(|e| e.to_string())?);
            v.filled = None;
            Ok(())
        });
        if let Err(e) = r {
            self.show_error(e);
        }
    }

    /// Whether a button of the Libraries tab can run now, and why not.
    pub(crate) fn libraries_run_enabled(&mut self, run: LibrariesRun) -> Result<(), Greyed> {
        let grey = |why: &str| Err(Greyed::from(why.to_string()));
        let l = self.library.libraries.current().map(|r| &r.listed);
        match run {
            LibrariesRun::Open if self.typed_paths() => grey(tr!("libraries.no_file_window")),
            LibrariesRun::Open => Ok(()),
            LibrariesRun::NewFrom if l.and_then(Listed::header).is_some_and(|h| h.stands_on.is_none()) => grey(tr!("libraries.no_standard")),
            LibrariesRun::NewFrom => grey(tr!("libraries.new_from_later")),
            LibrariesRun::SendOut => grey(tr!("libraries.send_out_later")),
            LibrariesRun::Remove if l.is_none_or(|l| l.file.is_none()) => grey(tr!("libraries.iso_stays")),
            LibrariesRun::Remove if l.is_some_and(|l| l.installed && l.instead_of.is_none()) => grey(tr!("libraries.installed_stays")),
            LibrariesRun::Remove => Ok(()),
            LibrariesRun::Update => grey(tr!("libraries.update_later")),
        }
    }

    /// Runs a button of the Libraries tab.
    pub(crate) fn libraries_run(&mut self, run: LibrariesRun) {
        match run {
            LibrariesRun::Open => self.choose_file(crate::shell::pick::PickFor::Library),
            LibrariesRun::Remove => {
                let Some(l) = self.library.libraries.current().map(|r| r.listed.clone()) else { return };
                let Some(file) = &l.file else { return };
                match self.library.libraries.shelf.remove(file) {
                    Ok(()) => self.cad.session.echo(tr!("libraries.removed", name = l.name())),
                    Err(e) => self.show_error(e.to_string()),
                }
            }
            LibrariesRun::NewFrom | LibrariesRun::SendOut | LibrariesRun::Update => {}
        }
    }

    /// The Properties of the library picked.
    pub(crate) fn libraries_right(&mut self, ui: &mut egui::Ui) {
        use crate::workspace::detail::{kind_line, prop_row, read, section_head};
        if self.library.libraries.in_project {
            return self.in_project_right(ui);
        }
        self.read_libraries();
        let s = ecad_widgets::SHELL;
        let open = self.project_open();
        let Some(r) = self.library.libraries.current().cloned() else { return };
        let (l, h) = (&r.listed, r.listed.header());
        ui.add(egui::Label::new(RichText::new(l.name()).font(bar::font(ui, ui_type::TITLE)).color(ecad_widgets::color(s.text))).wrap());
        let unreadable = matches!(l.state, State::Unreadable(_)).then(|| tr!("libraries.state.unreadable"));
        let by = h.and_then(|h| h.made_by.clone()).unwrap_or_default();
        small(ui, &kind_line(tr!("shell.state.library"), &[unreadable.unwrap_or(&by)]));
        ui.add_space(space::M);
        let section = |ui: &mut egui::Ui, id: &str, title: &str, hint: &str, rows: &[(&'static str, String)]| {
            let open = section_head(ui, egui::Id::unique(("ecad.libraries.section", id)), title, hint);
            if open {
                for (name, value) in rows {
                    prop_row(ui, &read(*name, value.clone()));
                }
            }
            open
        };
        if let Some(h) = h {
            let layer = |id: LibraryId| {
                let base = l.read.as_ref().and_then(|x| x.with.as_ref()).filter(|b| b.id == id);
                let other = self.library.libraries.rows.iter().filter_map(|r| r.listed.header()).find(|x| x.id == id);
                base.or(other).map_or_else(|| id.hex(), |x| format!("{} {}", x.name, x.version))
            };
            let rows = [
                (tr!("publish.version"), h.version.to_string()),
                (tr!("libraries.stands_on"), h.stands_on.map_or_else(|| tr!("printed.simulation.nothing").to_string(), layer)),
                (tr!("settings.appearance.language"), language_name(h.language).to_string()),
                (tr!("libraries.licence"), h.licence.clone().unwrap_or_else(|| tr!("cables.editor.earth_not_said").to_string())),
            ];
            section(ui, "library", tr!("shell.state.library"), "", &rows);
            ui.add_space(space::S);
        }
        let mut show_folder = false;
        match &l.file {
            None => {
                let rows = [(tr!("inspector.layout_tab.where"), tr!("settings.style_catalogues.badge_built_in").to_string())];
                section(ui, "file", tr!("developer.debugger.file"), "", &rows);
            }
            Some(file) => {
                if section(ui, "file", tr!("developer.debugger.file"), &l.size.map(size_words).unwrap_or_default(), &[]) {
                    let at = RichText::new(file.display().to_string()).font(bar::font(ui, ui_type::BODY)).color(ecad_widgets::color(s.text));
                    ui.add(egui::Label::new(at).wrap());
                    let b = ui.add(Button::new(tr!("libraries.show_in_folder")).kind(Kind::Secondary).small());
                    prim::author_id(&b, SHOW_FOLDER);
                    show_folder = b.clicked();
                }
            }
        }
        ui.add_space(space::S);
        let mut standard = false;
        if open {
            let layer = h.and_then(|h| self.read_doc(|doc| doc.standard_layers().find(|(id, _)| *id == h.id).map(|(_, x)| x.version.clone())));
            let version = layer.flatten().flatten().map_or_else(|| DASH.to_string(), |v| v.to_string());
            let rows = [
                (tr!("libraries.used_as"), r.place.clone()),
                (tr!("publish.version"), version),
                (tr!("reports.headers.used"), holds_words(Holds::Symbols, r.used.len())),
            ];
            if section(ui, "project", tr!("libraries.in_this_project"), "", &rows) {
                let go = ecad_widgets::control::link(ui, tr!("commands.actions.settings_standards"));
                prim::author_id(&go, STANDARD);
                standard = go.clicked();
            }
        }
        if show_folder
            && let Some(folder) = folder_of(l)
            && let Err(e) = crate::history::release_dialog::open_folder(folder)
        {
            self.show_error(e.to_string());
        }
        if standard {
            self.libraries_do(Did::Standard);
        }
    }
}

impl Libraries {
    fn show(&mut self, ui: &mut egui::Ui) -> Option<Did> {
        let mut did = None;
        let inside = Stack::inside(ui);
        let n = self.rows.len();
        Stack::frame().show(ui, |ui| {
            ui.set_width(inside);
            if self.stack.head(ui, 0, tr!("libraries.on_this_computer"), "", &tr!("libraries.n_libraries", n = n as u64)) {
                let high = rows_h(n.clamp(*LIST_ROWS.start(), *LIST_ROWS.end()));
                for e in self.list.show(ui, high) {
                    if let TableEvent::Selected(keys) = e
                        && let Some(r) = keys.last().and_then(|k| self.rows.get(*k))
                    {
                        did = Some(Did::Pick(r.listed.file.clone()));
                    }
                }
            }
        });
        let room = (ui.available_height() - 2.0 * (space::M + line::HAIRLINE_PX)).max(0.0);
        let (name, summary) = self.current().map(|r| (title(&r.listed), offered_words(&r.listed))).unwrap_or_default();
        Stack::frame().show(ui, |ui| {
            ui.set_width(inside);
            ui.set_min_height(room);
            if self.stack.head(ui, 1, &name, "", &summary) {
                did = self.show_picked(ui).or(did.take());
            }
        });
        did
    }
}
