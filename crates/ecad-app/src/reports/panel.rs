//! The report windows: **Reports** (BOM, wires, cables, each exported to
//! CSV) and **Print Book**. Both read the project and record nothing. Also here: the
//! **Terminals** tab (the terminal plan, per strip or all) and a cable's core list on the Cables
//! tab (double-click a cable).
//!
//! The Reports window shows a copy of a table of the project's report models
//! ([`ecad_electrical::reports::kept::ReportModels`]); the copy is taken again only when they were worked out again, or the
//! tab or the grouping changed. After an edit they are worked out off the window's thread, because the window is open; the
//! last rows stay until then. No refresh button. Rows are virtualised.

use crate::shell::Hosted;
use ecad_electrical::circuits::RatedSubject;
use ecad_text_macros::tr;

/// The line writing a project default of the BOM (`None` when it cannot be written, never expected).
fn project_default(key: &str, value: &str) -> Option<Out> {
    use ecad_electrical::styles::commands::defaults::{Setdefault, Target, call};
    ecad_engine::commands::line::<Setdefault>(&call(key, ecad_model::registry::Level::Project, Target::Project, Some(value))).ok().map(Out::Run)
}
/// A tick for each of `fields`, by its name: the report has a column for those in `ticked`, which `key` stores.
fn user_columns(ui: &mut egui::Ui, fields: &[(FieldId, String)], ticked: &[String], key: &str, out: &mut Option<Out>) {
    // A column is ticked for its name, whichever type's field of that name it was ticked for.
    let on = |name: &str| ticked.iter().any(|t| t.to_lowercase() == name.to_lowercase());
    for (field, name) in fields {
        let mut now = on(name);
        let r = Checkbox::new(&mut now, name).show(ui);
        prim::author_id(&r, &format!("{COLUMN_USER}.{}", field.word()));
        if r.changed() {
            let words: Vec<&str> = fields.iter().filter(|(f, n)| if f == field { now } else { on(n) }).map(|(f, _)| f.word()).collect();
            *out = project_default(key, &if words.is_empty() { "none".to_string() } else { words.join(", ") });
            ui.close();
        }
    }
}

use ecad_electrical::commands::input::Said;
use ecad_electrical::defaults::print::PrintColour;
use ecad_engine::reports::commands::{PrintbookParams, ScopeParam};
use ecad_model::objects::fields::{FieldId, Object};
use ecad_widgets::control::{Select, TextEntry, Toggle};
use ecad_widgets::prim::{self, Button, Checkbox, Kind, Radio, SearchField, Tone};
use ecad_widgets::tokens::{size, space};
use eframe::egui::{self, Sense, pos2, vec2};
use {ecad_electrical::reports::BomView, ecad_electrical::reports::Group, ecad_electrical::reports::Table};

/// The tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Bom,
    Wires,
    Cables,
    /// The terminal plan.
    TerminalBlocks,
}

impl Tab {
    pub fn name(self) -> &'static str {
        match self {
            Tab::Bom => "bom",
            Tab::Wires => "wires",
            Tab::Cables => "cables",
            Tab::TerminalBlocks => "terminal_blocks",
        }
    }
    pub(crate) fn label(self) -> &'static str {
        match self {
            Tab::Bom => "BOM",
            Tab::Wires => tr!("devices.renumber_dialog.wires"),
            Tab::Cables => tr!("devices.renumber_dialog.cables"),
            Tab::TerminalBlocks => tr!("reports.panel.terminals"),
        }
    }
    fn empty(self) -> &'static str {
        match self {
            Tab::Bom => tr!("devices.panel.no_devices_yet"),
            Tab::Wires => tr!("reports.panel.no_wires_yet"),
            Tab::Cables => tr!("reports.panel.no_cables_yet"),
            Tab::TerminalBlocks => tr!("reports.panel.no_terminal_strips_yet"),
        }
    }
    pub(crate) fn file(self) -> &'static str {
        match self {
            Tab::Bom => "bom",
            Tab::Wires => "wires",
            Tab::Cables => "cables",
            Tab::TerminalBlocks => "terminal_blocks",
        }
    }
}

/// The tabs in order.
const TABS: [Tab; 4] = [Tab::Bom, Tab::Wires, Tab::Cables, Tab::TerminalBlocks];

/// Row height.
const ROW: f32 = 20.0;

/// What the window asks the app for.
#[derive(Debug, Clone, PartialEq)]
pub enum Out {
    /// Go to a row (index into the shown rows).
    Goto(Tab, usize),
    /// Show a row's object in Properties.
    Select(Tab, usize),
    /// Write the shown table as CSV to this path.
    Export(String),
    /// Run this command line (the Accessory menu: a terminal plan edit,
    /// whose refusal goes back through [`Reports::ran`]).
    Run(String),
    /// Show this page, centred on this point (a Terminals row's place).
    GotoAt(ecad_model::PageId, ecad_model::Pt),
    /// Join the open end of a line drawn from a terminal (a Terminals row's).
    JoinEnd(ecad_electrical::terminal_strips::strip_model::OpenLine),
    Close,
}

/// How the BOM page is laid out, which its Item numbers follow (none on the other tabs).
type Numbered = Option<(ecad_electrical::defaults::bom::PageForm, ecad_electrical::defaults::bom::PageGroup)>;

/// The Reports window's state.
#[derive(Debug, Default)]
pub struct Reports {
    /// The report models' first build is still running on the background pool (issue 48): the
    /// window says so instead of the table.
    pub building: bool,
    /// The shell's slot it fills (no title bar, not movable), or `None` to float.
    pub host: Option<egui::Rect>,
    /// Its workspace is not shown, so it is not drawn.
    pub hidden: bool,
    pub tab: Tab,
    pub group: Group,
    pub find: String,
    pub only_flagged: bool,
    /// Sort column and direction (kept for the session).
    pub sort: Option<(usize, bool)>,
    /// The project's table copy and the (serial, revision, tab and whether by type, group) it was taken at.
    table: Table,
    counts: [usize; 4],
    seen: Option<((u64, u64, u64), (Tab, bool, Numbered), Group, Option<ecad_model::DeviceId>, Option<ecad_model::CableId>)>,
    /// The (project, report models) the tab counts were taken at.
    counted: Option<(u64, u64, Group)>,
    /// The report models the strip picker was taken at.
    strips_seen: Option<(u64, u64)>,
    /// The strip the Terminals tab shows (`None`: all), and the strips to pick from.
    pub strip: Option<ecad_model::DeviceId>,
    pub strips: Vec<(ecad_model::DeviceId, String)>,
    /// The Accessories check box is off (gap rows hidden; view only).
    pub hide_accessories: bool,
    /// Include not-drawn cables is off for this run (view only;
    /// on by default).
    pub hide_not_drawn: bool,
    /// The Wires tab shows the wire types, not each wire (view only).
    pub by_type: bool,
    /// The cable whose core list the Cables tab shows instead of the schedule.
    pub cores_of: Option<ecad_model::CableId>,
    /// Where each Terminals row goes.
    pub gos: Vec<Option<(ecad_model::PageId, ecad_model::Pt)>>,
    /// The rows shown after Find, Only ? and sort: indexes into `table.rows`.
    pub shown: Vec<usize>,
    /// The Export path box, when open.
    pub export: Option<String>,
    /// The + Item line (the new item's description), when open.
    pub item: Option<String>,
    /// A message under the toolbar (the export echo or a refusal).
    pub note: Option<String>,
    /// How many times the copy was taken (tests: only when the models changed).
    pub copies: u64,
    /// The copy's cells marked `?`, counted when it is taken (Project ▸ Reports' right panel).
    pub flagged: usize,
    pub rows_drawn: usize,
    /// The project folder and name, for the export path's default.
    pub stem: String,
    /// The Terminals tab as the one table's terminal manager.
    pub connection_points: crate::terminal_strips::plan::TerminalStripPlanView,
    /// Project ▸ Terminals' strip list over the plan; Properties shows the strip while it has focus.
    pub strip_list: crate::terminal_strips::strips::StripsView,
    pub strips_focus: bool,
    /// The plan row selected last frame (picking one moves Properties to the terminal).
    pub plan_selected: Option<crate::terminal_strips::plan::BlockKey>,
    /// Lists ▸ PLC, kept in step while it is shown.
    pub io: crate::plc::list::IoView,
    pub io_shown: bool,
    /// Project ▸ Wires and Cables, kept in step while shown.
    pub wires: crate::wires::list::WiresView,
    pub cables: crate::cables::list::CablesView,
    pub wires_shown: bool,
    pub cables_shown: bool,
    /// Project ▸ Power, kept in step while shown.
    pub power: crate::power::list::PowerView,
    pub power_shown: bool,
    /// Project ▸ Reports' list of reports; the window is its preview,
    /// shown without its own tab row.
    pub list: crate::reports::list::ReportsList,
    pub preview: bool,
    /// The Project tabs' counts (terminals, PLC channels, wires, cables), from kept
    /// counts, taken with the Reports tab counts.
    pub tab_counts: [usize; 4],
    /// The project's BOM report settings (the Columns menu reads
    /// them; ticking writes `setdefault`), whether the project can be written (Columns and the
    /// add-item button are greyed when not), each BOM row's item when it lists one item only, and
    /// the BOM as CSV (Qty a number, a Unit column), row for row with the shown table.
    pub view: BomView,
    /// The user fields the cable report shows.
    cable_user: Vec<FieldId>,
    /// The fields the project shows by another name (Settings ▸ Checks).
    pub(crate) names: crate::reports::report::Names,
    pub writable: bool,
    /// The **BOM setup** dialog, when open, and whether the project has a company standard.
    pub setup: Option<crate::reports::bom_setup::BomSetup>,
    has_standard: bool,
    /// The levels of the project's locations, for that dialog.
    places: Vec<String>,
    /// Each BOM row's Order qty.
    pub(crate) orders: Vec<crate::reports::list::RowOrder>,
    pub items: Vec<Option<ecad_model::LoosePartId>>,
    /// The web addresses of each BOM row's part.
    pub(crate) web: Vec<crate::shell::web::Addresses>,
    csv: Option<Table>,
    /// The rating fields some device in the BOM has a value for, with their headers: what Columns ▸ Rating offers.
    pub ratings_in_use: Vec<(&'static str, &'static str)>,
}

/// The BOM's controls' stable ids (author ids).
pub const COLUMNS: &str = "ecad.reports.columns";
pub const COLUMN_ARTICLE: &str = "ecad.reports.columns.article";
pub const COLUMN_PART_TYPE: &str = "ecad.reports.columns.part_type";
/// Followed by `datasheet` or `link`.
pub const COLUMN_WEB: &str = "ecad.reports.columns.web";
pub const COLUMN_NESTED: &str = "ecad.reports.columns.nested";
/// The Columns menu's Rating submenu; each of its checkboxes is `ecad.reports.columns.rating.<word>`.
pub const COLUMN_RATING: &str = "ecad.reports.columns.rating";
/// A user field's checkbox in a Columns menu: `ecad.reports.columns.user.<field>`.
pub const COLUMN_USER: &str = "ecad.reports.columns.user";
pub const ADD_ITEM: &str = "ecad.reports.additem";
pub const SETUP: &str = "ecad.reports.setup";
/// The status words for an item row (it is on no page).
pub const ITEM_NO_PAGE: &str = "Items are on no page.";

/// The + Item line's stable id (its author id; tests find it by it).
pub const ITEM_ENTRY: &str = "ecad.reports.item.description";
pub const READ_ONLY: &str = "The project is read-only.";

impl Reports {
    /// The table shown now (all rows; [`Reports::shown`] says which are visible).
    pub fn table(&self) -> &Table {
        &self.table
    }

    /// Which report models the rows shown were made from ([`ecad_electrical::reports::kept::ReportModels::build_id`]).
    pub fn models_shown(&self) -> Option<u64> {
        self.seen.as_ref().map(|(o, ..)| o.1)
    }

    /// Which report models the lists were last brought up to date with.
    pub(crate) fn models_counted(&self) -> Option<u64> {
        self.counted.map(|(_, build, _)| build)
    }

    /// Bring what follows the edits by itself up to date: the rating results, Power, the picked cable's colours and checks.
    pub(crate) fn sync(&mut self, serial: u64, p: &mut ecad_engine::Project) {
        // The rating results the Wires and Cables tabs show (kept by their own view).
        if self.wires_shown || self.cables_shown {
            let kept = p.rating();
            if self.wires_shown {
                self.wires.sync_rating(serial, kept);
            }
            if self.cables_shown {
                self.cables.sync_rating(serial, kept);
            }
            if self.wires_shown {
                self.wires.pages.sync((serial, p.change_count()), p.ledger.document());
                let s = self.wires.selected().and_then(|k| self.wires.source.ids.get(k).copied()).map(RatedSubject::Wire);
                self.wires.source.rating.sync_from_supply(serial, p, s);
            }
            if self.cables_shown {
                let s = self.cables.selected().and_then(|k| self.cables.ids.get(k).copied()).map(RatedSubject::Cable);
                self.cables.source.rating.sync_from_supply(serial, p, s);
            }
        }
        if self.power_shown {
            self.power.sync(serial, p);
        }
        // The selected cable's core colours.
        if self.cables_shown {
            let count = p.change_count();
            self.cables.sync_colours(p.ledger.document(), count);
            // The Details pane's Checks tab.
            self.cables.sync_checks(p, count);
        }
        self.has_standard = p.ledger.document().standard().is_some();
    }

    /// Bring the lists made from the report models up to date with them, once they are of the project as it is.
    pub(crate) fn sync_reports(&mut self, serial: u64, p: &ecad_engine::Project) {
        let (doc, o) = (p.ledger.document(), p.reports());
        let reference_style = doc.settings().reference_style();
        let style = reference_style as u64;
        if self.io_shown {
            self.io.sync(serial, doc, o, self.writable);
        }
        // Project ▸ Terminals' strip list reads the pages too (each strip's plan page).
        if self.tab == Tab::TerminalBlocks {
            self.strip_list.sync(serial, doc, o);
        }
        if self.wires_shown {
            self.wires.sync(serial, doc, o, self.writable);
        }
        if self.cables_shown {
            self.cables.sync(serial, o);
        }
        // The counts on the tabs, from kept counts (no rows made).
        if self.counted != Some((serial, o.build_id, self.group)) {
            self.counts = [o.bom_count(self.group), o.wire_count(), o.cable_count(), o.strips.len()];
            let connection_points = o.strips.sorted().iter().map(|s| s.rows.len()).sum();
            let channels = o.plc.slots.values().map(|c| c.counts().total() as usize).sum();
            self.tab_counts = [connection_points, channels, o.wire_count(), o.cable_count()];
            self.counted = Some((serial, o.build_id, self.group));
        }
        let shown = style.wrapping_mul(4).wrapping_add(u64::from(self.hide_accessories)).wrapping_add(u64::from(self.hide_not_drawn) << 1);
        if self.tab == Tab::TerminalBlocks {
            self.connection_points.sync(serial, o, self.strip, !self.hide_accessories, reference_style);
        }
        // The BOM's Item numbers are the BOM page's, in its form and grouping.
        let numbered = (self.tab == Tab::Bom).then(|| {
            let page = ecad_electrical::reports::bom::PageView::of(doc);
            (page.form, page.group)
        });
        let key = ((serial, o.build_id, shown), (self.tab, self.by_type, numbered), self.group, self.strip, self.cores_of);
        if self.seen == Some(key) {
            self.filter();
            return;
        }
        self.gos.clear();
        self.view = o.view.clone();
        self.cable_user = o.cable_user_columns().to_vec();
        self.places = crate::reports::bom_setup::location_levels(doc);
        self.names.clone_from(o.field_names());
        self.ratings_in_use = o.ratings_in_use();
        self.items.clear();
        self.web.clear();
        self.orders.clear();
        self.csv = None;
        if self.tab == Tab::Bom {
            let rows = o.bom(self.group);
            // Nested lines are of one device each; the order is of the whole row.
            let nested = o.view.nested && self.group == Group::Location;
            self.orders = rows.iter().map(|r| crate::reports::list::RowOrder::of(r, nested)).collect();
            self.items = rows.iter().map(|r| if r.entries.len() == 1 { r.entries.first().and_then(|e| e.0.loose()) } else { None }).collect();
            self.web = rows.iter().map(|r| r.web_addresses()).collect();
            self.csv = Some(o.bom_table_numbered(doc, self.group, o.view.clone(), true));
        }
        self.table = match (self.tab, self.cores_of) {
            (Tab::Bom, _) => o.bom_table_numbered(doc, self.group, o.view.clone(), false),
            // The types read the project too: below.
            (Tab::Wires, _) if self.by_type => Table::default(),
            (Tab::Wires, _) => o.wire_table(),
            (Tab::Cables, Some(k)) => o.core_table(k),
            (Tab::Cables, None) => o.cable_table_with(!self.hide_not_drawn),
            (Tab::TerminalBlocks, _) => {
                let (t, gos) = o.terminal_block_table_with(self.strip, !self.hide_accessories);
                self.gos = gos;
                t
            }
        };
        if self.strips_seen != Some((serial, o.build_id)) {
            self.strips = o.strips.sorted().iter().map(|s| (s.component, s.tag.clone())).collect();
            self.strips_seen = Some((serial, o.build_id));
        }
        if self.tab == Tab::Wires && self.by_type {
            self.table = o.wire_type_table(&ecad_electrical::reports::wire_types::rows(doc, o.wires()));
        }
        self.seen = Some(key);
        self.copies += 1;
        self.flagged = self.table.flagged();
        self.filter();
    }

    /// The loose item of the row picked in Devices ▸ Parts list, when that row is one item's.
    pub(crate) fn picked_item(&self) -> Option<ecad_model::LoosePartId> {
        self.list.parts.picked.filter(|_| self.preview)
    }

    /// Forget the copy.
    pub fn invalidate(&mut self) {
        self.seen = None;
        self.counted = None;
        self.strips_seen = None;
        self.connection_points.invalidate();
        self.wires.invalidate();
        self.cables.invalidate();
    }

    /// The result of the last [`Out::Run`]: a terminal plan edit's refusal shows under its cell.
    pub fn ran(&mut self, refusal: Option<String>) {
        // Only the view whose edit is running holds it.
        self.io.ran(refusal.clone());
        self.connection_points.ran(refusal);
    }

    fn filter(&mut self) {
        let q = self.find.trim().to_lowercase();
        let mut v: Vec<usize> = (0..self.table.rows.len())
            .filter(|i| {
                let Some(r) = self.table.rows.get(*i) else { return false };
                (q.is_empty() || r.iter().any(|c| c.text.to_lowercase().contains(&q))) && (!self.only_flagged || r.iter().any(|c| c.flag.is_some()))
            })
            .collect();
        if let Some((col, desc)) = self.sort {
            v.sort_by(|a, b| {
                let get = |i: &usize| self.table.rows.get(*i).and_then(|r| r.get(col)).map(|c| c.text.clone()).unwrap_or_default();
                let o = ecad_electrical::locations::natural_cmp(&get(a), &get(b));
                if desc { o.reverse() } else { o }
            });
        }
        self.shown = v;
    }

    /// The row `i` of the shown rows, as an index into the table (and so the report model order).
    pub fn row_index(&self, i: usize) -> Option<usize> {
        self.shown.get(i).copied()
    }

    /// The table as shown (grouping, sort and filter), for CSV. The BOM in its CSV
    /// form, the same rows.
    pub fn shown_table(&self) -> Table {
        let t = self.csv.as_ref().filter(|_| self.tab == Tab::Bom).unwrap_or(&self.table);
        let rows = self.shown.iter().filter_map(|i| t.rows.get(*i).cloned()).collect();
        Table { names: t.names.clone(), headers: t.headers.clone(), units: t.units.clone(), rows }
    }

    /// The names `fields` are shown by.
    fn names_of(&self, fields: &[FieldId]) -> Vec<String> {
        fields.iter().filter_map(|f| self.names.get(f).cloned()).collect()
    }

    /// The BOM tab's Columns menu and + Item.
    pub(crate) fn bom_tools(&mut self, ui: &mut egui::Ui, out: &mut Option<Out>, item: bool) {
        let writable = self.writable;
        let r = ui.add_enabled_ui(writable, |ui| {
            let columns = ui.menu_button(tr!("reports.panel.columns"), |ui| {
                let mut article = self.view.article;
                let name = crate::reports::report::field_name(&self.names, ecad_model::objects::fields::FieldId::PartOrderCode);
                let r = Checkbox::new(&mut article, &name).show(ui);
                prim::author_id(&r, COLUMN_ARTICLE);
                if r.changed() {
                    let v = ecad_model::naming::words::flag_word(article);
                    *out = project_default("bom.column.supplier_part_no", v);
                    ui.close();
                }
                let mut part_type = self.view.part_type;
                let r = Checkbox::new(&mut part_type, crate::text::label(ecad_model::objects::parts::PART_TYPE)).show(ui);
                prim::author_id(&r, COLUMN_PART_TYPE);
                if r.changed() {
                    *out = project_default("bom.column.part_type", ecad_model::naming::words::flag_word(part_type));
                    ui.close();
                }
                let web = [
                    (ecad_model::objects::parts::DATASHEET, "datasheet", self.view.datasheet),
                    (ecad_model::objects::parts::LINK, "link", self.view.link),
                ];
                for (label, word, shown) in web {
                    let mut on = shown;
                    let r = Checkbox::new(&mut on, crate::text::label(label)).show(ui);
                    prim::author_id(&r, &format!("{COLUMN_WEB}.{word}"));
                    if r.changed() {
                        *out = project_default(&format!("bom.column.{word}"), ecad_model::naming::words::flag_word(on));
                        ui.close();
                    }
                }
                let rating = ui.menu_button(tr!("reports.panel.rating"), |ui| {
                    // The fields some device has a value for, and any column already on (so it can be turned off).
                    let choices: Vec<(&str, &str)> = ecad_electrical::reports::bom::rating_column_choices()
                        .into_iter()
                        .filter(|(w, _)| self.view.ratings.contains(w) || self.ratings_in_use.iter().any(|(u, _)| u == w))
                        .collect();
                    for (word, label) in &choices {
                        // A header two words share says which it is.
                        let shown = crate::text::label(label);
                        let text =
                            if choices.iter().filter(|(_, l)| l == label).count() > 1 { format!("{shown} ({word})") } else { shown.to_string() };
                        let mut on = self.view.ratings.contains(word);
                        let r = Checkbox::new(&mut on, &text).show(ui);
                        prim::author_id(&r, &format!("{COLUMN_RATING}.{word}"));
                        if r.changed() {
                            let words: Vec<&str> =
                                choices.iter().map(|(w, _)| *w).filter(|w| if w == word { on } else { self.view.ratings.contains(w) }).collect();
                            let v = if words.is_empty() { "none".to_string() } else { words.join(", ") };
                            *out = project_default("bom.column.rating", &v);
                            ui.close();
                        }
                    }
                    // Where a rating not offered yet comes from.
                    ui.label(egui::RichText::new(tr!("reports.panel.other_ratings")).small().weak());
                });
                prim::author_id(&rating.response, COLUMN_RATING);
                // A user field of the devices, items, enclosures or cables the BOM lists, once for each name.
                let mut names = std::collections::BTreeSet::new();
                let lists = |f: &FieldId| f.user_no().is_some() && f.object() != Object::Page;
                let fields: Vec<_> =
                    self.names.iter().filter(|(f, n)| lists(f) && names.insert(n.to_lowercase())).map(|(f, n)| (*f, n.clone())).collect();
                user_columns(ui, &fields, &self.names_of(&self.view.user), "bom.column.user", out);
                if self.group == Group::Location {
                    let mut nested = self.view.nested;
                    let r = Checkbox::new(&mut nested, tr!("reports.panel.lines_under_devices")).show(ui);
                    prim::author_id(&r, COLUMN_NESTED);
                    if r.changed() {
                        let v = if nested { "nested" } else { "flat" };
                        *out = project_default("bom.lines", v);
                        ui.close();
                    }
                }
            });
            prim::author_id(&columns.response, COLUMNS);
            let setup = ui.add(Button::new(tr!("reports.bom_setup.open")).small());
            prim::author_id(&setup, SETUP);
            if setup.clicked() {
                self.setup = Some(crate::reports::bom_setup::BomSetup {
                    setup: self.view.setup,
                    places: self.places.clone(),
                    company: false,
                    has_standard: self.has_standard,
                });
            }
            // In the workspace's own table the ribbon adds an item.
            if item {
                let add = ui.add(Button::new(tr!("reports.panel.item")).small());
                prim::author_id(&add, ADD_ITEM);
                if add.clicked() {
                    self.item = Some(String::new());
                }
            }
        });
        if !writable {
            r.response.on_hover_text(crate::text::label(READ_ONLY));
        }
    }

    /// The window. Returns what it asks for.
    pub fn show(&mut self, ctx: &egui::Context) -> Option<Out> {
        let mut out = None;
        let mut open = true;
        let s = ecad_widgets::SHELL;
        egui::Window::new("REPORTS")
            .id(egui::Id::unique("ecad.reports"))
            .default_size(vec2(size::DIALOG_M * 1.6, size::DIALOG_M * 0.85))
            .resizable(true)
            .collapsible(false)
            .open(&mut open)
            .hosted(self.host)
            .show(ctx, |ui| {
                if self.building {
                    prim::note(ui, crate::text::label(crate::checks::panel::RUNNING), Tone::Neutral);
                    return;
                }
                ui.horizontal(|ui| {
                    // As Project ▸ Reports' preview the list above picks the tab.
                    for (i, tab) in TABS.into_iter().enumerate().filter(|_| !self.preview) {
                        let n = self.counts.get(i).copied().unwrap_or(0);
                        let text = format!("{} ({n})", tab.label());
                        let b = prim::Chip::new(&text).selected(self.tab == tab).show(ui).response;
                        prim::author_id(&b, &format!("ecad.reports.{}", tab.name()));
                        if b.clicked() && (self.tab != tab || self.cores_of.is_some()) {
                            self.tab = tab;
                            self.sort = None;
                            self.export = None;
                            self.cores_of = None;
                        }
                    }
                });
                ui.horizontal(|ui| {
                    // Which strip, or all.
                    if self.tab == Tab::TerminalBlocks {
                        let strips = self.strips.clone();
                        let names: Vec<&str> =
                            std::iter::once(tr!("devices.renumber_dialog.all")).chain(strips.iter().map(|(_, t)| t.as_str())).collect();
                        let mut k = self.strip.and_then(|c| strips.iter().position(|(x, _)| *x == c)).map_or(0, |i| i + 1);
                        if Select::new(&mut k, &names, tr!("terminal_strips.detail.strip"))
                            .author_id("ecad.reports.strip")
                            .width(size::LABEL_COLUMN * 1.5)
                            .show(ui)
                            .changed()
                        {
                            self.strip = k.checked_sub(1).and_then(|i| strips.get(i)).map(|(c, _)| *c);
                        }
                        // Accessories at the strip's ends and markers,
                        // for the strip picked (or the only one).
                        let only = match self.strips.as_slice() {
                            [(c, _)] => Some(*c),
                            _ => None,
                        };
                        let one = self.strip.or(only);
                        let mut acc = !self.hide_accessories;
                        let r = Checkbox::new(&mut acc, tr!("reports.panel.accessories")).show(ui);
                        prim::author_id(&r, "ecad.reports.terminal_blocks.acc");
                        if r.changed() {
                            self.hide_accessories = !acc;
                        }
                        ui.add_enabled_ui(one.is_some(), |ui| {
                            let menu = ui.menu_button(tr!("reports.panel.accessory"), |ui| {
                                let Some(c) = one else { return };
                                for (label, params) in accessory_menu(c) {
                                    if ui.button(label).clicked() {
                                        out = Some(Out::Run(format!("accessory {params}")));
                                        ui.close();
                                    }
                                }
                            });
                            prim::author_id(&menu.response, "ecad.reports.terminal_blocks.accessory");
                            menu.response.on_disabled_hover_text(tr!("reports.panel.pick_one_strip_or_place_terminals"));
                        });
                    }
                    // Each wire, or the wire types.
                    if self.tab == Tab::Wires {
                        prim::body(ui, tr!("reports.panel.group"), true);
                        let mut k = usize::from(self.by_type);
                        if Select::new(&mut k, &[tr!("reports.panel.each_wire"), tr!("reports.panel.by_wire_type")], tr!("reports.panel.group"))
                            .author_id("ecad.reports.wires.group")
                            .width(size::LABEL_COLUMN * 1.25)
                            .show(ui)
                            .changed()
                        {
                            self.by_type = k == 1;
                            self.sort = None;
                        }
                    }
                    // Include not-drawn cables, for this run.
                    if self.tab == Tab::Cables && self.cores_of.is_none() {
                        let mut on = !self.hide_not_drawn;
                        prim::body(ui, tr!("reports.panel.include_not_drawn_cables"), true);
                        if Toggle::new(&mut on, tr!("reports.panel.include_not_drawn_cables"))
                            .author_id("ecad.reports.cables.include_not_drawn")
                            .show(ui)
                            .changed()
                        {
                            self.hide_not_drawn = !on;
                        }
                    }
                    let fields: Vec<_> = self
                        .names
                        .iter()
                        .filter(|(f, _)| f.user_no().is_some() && f.object() == Object::Cable)
                        .map(|(f, n)| (*f, n.clone()))
                        .collect();
                    if self.tab == Tab::Cables && self.cores_of.is_none() && !fields.is_empty() {
                        let ticked = self.names_of(&self.cable_user);
                        let menu = ui.add_enabled_ui(self.writable, |ui| {
                            ui.menu_button(tr!("reports.panel.columns"), |ui| user_columns(ui, &fields, &ticked, "bom.column.cable_user", &mut out))
                        });
                        prim::author_id(&menu.inner.response, COLUMNS);
                    }
                    if self.tab == Tab::Cables && self.cores_of.is_some() {
                        let back = ui.add(Button::new(tr!("reports.panel.all_cables")).small());
                        prim::author_id(&back, "ecad.reports.cables.back");
                        if back.clicked() {
                            self.cores_of = None;
                        }
                    }
                    if self.tab == Tab::Bom {
                        prim::body(ui, tr!("reports.panel.group"), true);
                        let mut k = usize::from(self.group != Group::Location);
                        if Select::new(&mut k, &[tr!("reports.panel.by_location"), tr!("reports.panel.by_part")], tr!("reports.panel.group"))
                            .author_id("ecad.reports.group")
                            .width(size::LABEL_COLUMN * 1.25)
                            .show(ui)
                            .changed()
                        {
                            self.group = if k == 0 { Group::Location } else { Group::Part };
                        }
                        self.bom_tools(ui, &mut out, true);
                    }
                    let find = SearchField::new(&mut self.find, tr!("reports.panel.find"))
                        .placeholder(tr!("reports.panel.find"))
                        .width(size::LABEL_COLUMN * 1.5)
                        .show(ui);
                    prim::author_id(&find, "ecad.reports.find");
                    if find.changed() {
                        self.filter();
                    }
                    let flagged_only = Checkbox::new(&mut self.only_flagged, tr!("reports.panel.only_flagged")).show(ui);
                    prim::author_id(&flagged_only, "ecad.reports.flagged");
                    if flagged_only.changed() {
                        self.filter();
                    }
                    let flagged = self.table.flagged();
                    if flagged > 0 {
                        prim::note(ui, &tr!("reports.panel.n_flagged", n = flagged as u64), Tone::Warning);
                    }
                    let export = ui.add(Button::new(tr!("reports.panel.export_csv")).small());
                    prim::author_id(&export, "ecad.reports.export");
                    if export.clicked() {
                        self.export = Some(format!("{}-{}.csv", self.stem, self.file()));
                    }
                    let excel = ui.add(Button::new(tr!("lists.excel.save")).small());
                    prim::author_id(&excel, "ecad.reports.export.excel");
                    if excel.clicked() {
                        self.export = Some(format!("{}-{}.xlsx", self.stem, self.file()));
                    }
                });
                if let Some(path) = &mut self.export {
                    let mut go = false;
                    let mut cancel = false;
                    ui.horizontal(|ui| {
                        prim::body(ui, tr!("reports.panel.save_as"), true);
                        let r = crate::shell::pick::path_field(
                            ui,
                            path,
                            "ecad.reports.export.path",
                            crate::shell::pick::list_out(path),
                            Some(size::DIALOG_M * 0.6),
                        );
                        go = ui.add(Button::new(tr!("reports.panel.save")).kind(Kind::Primary).small()).clicked()
                            || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                        cancel = ui.add(Button::new(tr!("agent.undo_session.cancel")).small()).clicked();
                    });
                    if go {
                        out = Some(Out::Export(path.clone()));
                    }
                    if cancel {
                        self.export = None;
                    }
                }
                if let Some(n) = &self.note {
                    prim::note(ui, n, Tone::Neutral);
                }
                ui.separator();
                // The terminal manager is the one table, mirrored.
                if self.tab == Tab::TerminalBlocks {
                    for a in self.connection_points.show(ui, true) {
                        out = Some(match a {
                            crate::workspace::ListAction::Run(line) => Out::Run(line),
                            crate::workspace::ListAction::GoTo(pg, at) => Out::GotoAt(pg, at),
                            crate::workspace::ListAction::JoinEnd(open) => Out::JoinEnd(open),
                            _ => continue,
                        });
                    }
                    self.rows_drawn = self.connection_points.table.rows_drawn;
                    return;
                }
                if self.table.rows.is_empty() {
                    prim::body(ui, self.tab.empty(), true);
                    self.rows_drawn = 0;
                    return;
                }
                let widths = self.widths(ui);
                let font = egui::TextStyle::Monospace.resolve(ui.style());
                // Header: click sorts, again reverses.
                let (hr, _) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::hover());
                let mut x = hr.left();
                for col in 0..self.table.headers.len() {
                    // A renamed field's heading is the project's name, shown as typed.
                    let h = if self.table.named(col) {
                        self.table.heading(col).to_string()
                    } else {
                        crate::text::label(self.table.heading(col)).to_string()
                    };
                    let w = widths.get(col).copied().unwrap_or(80.0);
                    let r = egui::Rect::from_min_size(pos2(x, hr.top()), vec2(w, ROW));
                    let resp = ui.interact(r, ui.scope_id().with(("hdr", col)), Sense::click());
                    let arrow = match self.sort {
                        Some((c, false)) if c == col => " ^",
                        Some((c, true)) if c == col => " v",
                        _ => "",
                    };
                    ui.painter().text(
                        pos2(x + 2.0, hr.center().y),
                        egui::Align2::LEFT_CENTER,
                        format!("{h}{arrow}"),
                        font.clone(),
                        ecad_widgets::color(s.text_2),
                    );
                    if resp.clicked() {
                        self.sort = match self.sort {
                            Some((c, d)) if c == col => Some((col, !d)),
                            _ => Some((col, false)),
                        };
                        self.filter();
                    }
                    x += w;
                }
                let tab = self.tab;
                let items = std::mem::take(&mut self.items);
                let writable = self.writable;
                let mut note = None;
                let mut drawn = 0;
                ecad_widgets::paging::rows(ui, egui::Id::unique("ecad.reports.rows"), self.shown.len(), ROW, None, |ui, range| {
                    for i in range {
                        let Some(row) = self.shown.get(i).and_then(|k| self.table.rows.get(*k)) else { continue };
                        drawn += 1;
                        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
                        let p = ui.painter_at(rect);
                        if resp.hovered() {
                            p.rect_filled(rect, 0.0, ecad_widgets::color(s.hover));
                        }
                        let mut x = rect.left();
                        let mut tip: Vec<String> = Vec::new();
                        for (col, c) in row.iter().enumerate() {
                            let w = widths.get(col).copied().unwrap_or(80.0);
                            let colour = ecad_widgets::color(if c.flag.is_some() { s.warning } else { s.text });
                            let text = cut(&c.text, w);
                            p.text(pos2(x + 2.0, rect.center().y), egui::Align2::LEFT_CENTER, text, font.clone(), colour);
                            if let Some(f) = &c.flag {
                                tip.push(f.clone());
                            }
                            x += w;
                        }
                        let label = format!("{}: {}", row.first().map_or("", |c| c.text.as_str()), row.get(1).map_or("", |c| c.text.as_str()));
                        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
                        prim::author_id(&resp, &format!("ecad.reports.{}.row.{i}", tab.name()));
                        let resp = if tip.is_empty() { resp } else { resp.on_hover_text(tip.join("\n")) };
                        // An item row has no page; its menu deletes it.
                        let item = if tab == Tab::Bom { self.shown.get(i).and_then(|k| items.get(*k).copied().flatten()) } else { None };
                        if let Some(c) = item {
                            if resp.clicked() || resp.double_clicked() {
                                note = Some(crate::text::label(ITEM_NO_PAGE).to_string());
                            }
                            resp.context_menu(|ui| {
                                let d = ui
                                    .add_enabled_ui(writable, |ui| ui.add(Button::new(tr!("reports.panel.delete_item")).kind(Kind::Danger).small()))
                                    .inner;
                                prim::author_id(&d, &format!("ecad.reports.bom.row.{i}.delete"));
                                if d.clicked() {
                                    out = ecad_engine::commands::line::<ecad_electrical::reports::commands::bom::Bomitem>(
                                        &ecad_electrical::reports::commands::bom::BomitemParams {
                                            item: Some(c),
                                            delete: Some(true),
                                            ..Default::default()
                                        },
                                    )
                                    .ok()
                                    .map(Out::Run);
                                    ui.close();
                                }
                            });
                        } else if resp.double_clicked() {
                            out = Some(Out::Select(tab, i));
                        } else if resp.clicked() {
                            out = Some(Out::Goto(tab, i));
                        }
                    }
                });
                self.items = items;
                if note.is_some() {
                    self.note = note;
                }
                self.rows_drawn = drawn;
            });
        if !open {
            out = Some(Out::Close);
        }
        out
    }

    /// The name its export starts from, after the project's.
    fn file(&self) -> &'static str {
        if self.tab == Tab::Wires && self.by_type { "wire_types" } else { self.tab.file() }
    }

    fn widths(&self, ui: &egui::Ui) -> Vec<f32> {
        let total = ui.available_width().max(200.0);
        let weights: Vec<f32> = match self.tab {
            Tab::Bom => {
                let mut v = vec![1.2, 0.6, 1.4, 2.0, 2.5, 1.2, 1.6];
                v.extend(std::iter::repeat_n(1.2, self.table.headers.len().saturating_sub(7)));
                v
            }
            Tab::Wires if self.by_type => vec![1.6, 1.6, 1.2, 1.4, 0.6, 0.8, 0.6, 1.6, 0.9],
            Tab::Wires => vec![1.0, 1.4, 1.0, 1.4, 1.0, 0.9, 0.8, 0.8, 1.2, 0.9],
            Tab::Cables if self.cores_of.is_some() => vec![0.6, 1.0, 1.4, 1.4, 0.6],
            Tab::Cables => {
                let mut v = vec![1.0, 1.0, 0.6, 1.2, 1.4, 0.6, 1.0, 1.4, 1.4];
                v.extend(std::iter::repeat_n(1.0, self.table.headers.len().saturating_sub(9)));
                v
            }
            Tab::TerminalBlocks => vec![0.7, 1.6, 0.7, 0.5, 0.9, 0.6, 0.5, 0.9, 0.7, 0.5, 1.6, 0.9],
        };
        let sum: f32 = weights.iter().sum();
        weights.iter().map(|w| total * w / sum).collect()
    }
}

/// `text` cut with `…` to about `width` points of monospace 12.
fn cut(text: &str, width: f32) -> String {
    let n = ((width - 4.0) / 7.2).max(1.0) as usize;
    if text.chars().count() <= n {
        return text.to_string();
    }
    let mut s: String = text.chars().take(n.saturating_sub(1)).collect();
    s.push('\u{2026}');
    s
}

/// Print Book's scope.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScopeKind {
    #[default]
    All,
    Folder,
    Pages,
}

/// The Print Book dialog.
#[derive(Debug, Clone, Default)]
pub struct PrintBook {
    /// The shell's slot it fills (no title bar, not movable), or `None` to float.
    pub host: Option<egui::Rect>,
    /// Its workspace is not shown, so it is not drawn.
    pub hidden: bool,
    pub scope: ScopeKind,
    /// The folders to choose from: (id, path), and the chosen one.
    pub folders: Vec<(ecad_model::FolderId, String)>,
    pub folder: usize,
    pub pages: String,
    pub path: String,
    pub mono: bool,
    pub lineweights: bool,
    /// Sheet text in its family's regular face instead of semi-bold (Publish's Text weight).
    pub regular_text: bool,
    /// Sheets the scope prints, numbers that match no page, and `?` values on generated pages.
    pub sheets: usize,
    pub unknown: Vec<String>,
    pub flagged: usize,
    /// What Print Book will note (a continuation number prints its whole page; the
    /// drawing changed since the newest issue).
    pub notes: Vec<String>,
    pub error: Option<String>,
}

impl PrintBook {
    /// The `printbook` parameters.
    pub fn params(&self) -> PrintbookParams {
        let scope = match self.scope {
            ScopeKind::All => ScopeParam::Word("all".to_string()),
            ScopeKind::Folder => ScopeParam::Pick { folder: self.folders.get(self.folder).map(|f| f.0), pages: None },
            ScopeKind::Pages => ScopeParam::Pick { folder: None, pages: Some(self.pages.clone()) },
        };
        let colour = if self.mono { PrintColour::Mono } else { PrintColour::Colour };
        PrintbookParams {
            scope: Some(scope),
            set: None,
            path: Some(self.path.clone()),
            colour: Some(Said(colour)),
            lineweights: Some(self.lineweights),
            text_weight: Some(self.text_weight()),
            date: None,
        }
    }

    /// The sheet text weight Publish asks for.
    pub fn text_weight(&self) -> ecad_engine::styles::draw::TextWeight {
        if self.regular_text { ecad_engine::styles::draw::TextWeight::Regular } else { ecad_engine::styles::draw::TextWeight::Semibold }
    }

    /// The dialog. `Some(true)`: Print; `Some(false)`: Cancel.
    pub fn show(&mut self, ctx: &egui::Context) -> Option<bool> {
        let mut out = None;
        let mut open = true;
        egui::Window::new(tr!("reports.panel.print_book"))
            .id(egui::Id::unique("ecad.printbook"))
            .collapsible(false)
            .resizable(false)
            .default_width(size::DIALOG_S)
            .open(&mut open)
            .hosted(self.host)
            .show(ctx, |ui| {
                prim::PropertyGrid::new().show(ui, |g| {
                    let all = if self.scope == ScopeKind::All {
                        tr!("reports.panel.all_pages_sheets_sheets", sheets = self.sheets.to_string())
                    } else {
                        tr!("reports.panel.all_pages").into()
                    };
                    g.row(tr!("developer.debugger.pages"), |ui| {
                        let r = Radio::new(self.scope == ScopeKind::All, &all).show(ui);
                        prim::author_id(&r, "ecad.printbook.scope.all");
                        if r.clicked() {
                            self.scope = ScopeKind::All;
                        }
                    });
                    g.row("", |ui| {
                        ui.add_enabled_ui(!self.folders.is_empty(), |ui| {
                            let r = Radio::new(self.scope == ScopeKind::Folder, tr!("devices.renumber_dialog.folder")).show(ui);
                            prim::author_id(&r, "ecad.printbook.scope.folder");
                            if r.clicked() {
                                self.scope = ScopeKind::Folder;
                            }
                            let paths: Vec<&str> = self.folders.iter().map(|f| f.1.as_str()).collect();
                            let mut k = self.folder;
                            if Select::new(&mut k, &paths, tr!("devices.renumber_dialog.folder"))
                                .author_id("ecad.printbook.folder")
                                .show(ui)
                                .changed()
                                && k < self.folders.len()
                            {
                                self.folder = k;
                                self.scope = ScopeKind::Folder;
                            }
                        });
                    });
                    g.row("", |ui| {
                        let r = Radio::new(self.scope == ScopeKind::Pages, tr!("developer.debugger.pages")).show(ui);
                        prim::author_id(&r, "ecad.printbook.scope.pages");
                        if r.clicked() {
                            self.scope = ScopeKind::Pages;
                        }
                        if TextEntry::new(&mut self.pages, tr!("developer.debugger.pages"))
                            .author_id("ecad.printbook.pages")
                            .placeholder("1-4, 7")
                            .show(ui)
                            .changed()
                        {
                            self.scope = ScopeKind::Pages;
                        }
                    });
                    if self.scope == ScopeKind::Pages && !self.unknown.is_empty() {
                        for n in &self.unknown {
                            g.row("", |ui| prim::note(ui, &tr!("reports.panel.no_page_n_it_is_left", n = n.to_string()), Tone::Warning));
                        }
                    }
                    g.row(tr!("developer.debugger.file"), |ui| {
                        crate::shell::pick::path_field(ui, &mut self.path, "ecad.printbook.path", crate::shell::pick::PDF_OUT, None)
                    });
                    g.row(tr!("cables.list.colour"), |ui| {
                        let mut k = usize::from(!self.mono);
                        if prim::Segmented::new(&mut k, &[tr!("reports.panel.black_on_white"), tr!("reports.panel.as_on_screen")])
                            .name("ecad.printbook.colour")
                            .show(ui)
                            .clicked
                            .is_some()
                        {
                            self.mono = k == 0;
                        }
                    });
                    g.row("", |ui| Checkbox::new(&mut self.lineweights, tr!("publish.line_weights")).show(ui));
                });
                ui.add_space(space::XS);
                for n in &self.notes {
                    let r = prim::note(ui, n, Tone::Warning);
                    prim::author_id(&r, "ecad.printbook.note");
                }
                if self.flagged > 0 {
                    let n = if self.flagged == 1 {
                        tr!("publish.n1_value").to_string()
                    } else {
                        tr!("publish.flagged_values", flagged = self.flagged.to_string())
                    };
                    prim::note(ui, &tr!("publish.n_marked_on_generated_pages", n = n.to_string()), Tone::Neutral);
                }
                if let Some(e) = &self.error {
                    prim::note(ui, e, Tone::Error);
                }
                let none = self.sheets == 0;
                if none {
                    prim::note(ui, tr!("publish.no_page_matches"), Tone::Warning);
                }
                let blocked = if none {
                    Some(tr!("publish.no_page_matches"))
                } else if self.path.trim().is_empty() {
                    Some(tr!("reports.panel.choose_a_file_first"))
                } else {
                    None
                };
                ui.add_space(space::S);
                ui.allocate_ui_with_layout(vec2(ui.available_width(), size::CONTROL), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ecad_widgets::dialog::action(ui, "Print", Kind::Primary, "ecad.printbook.print", blocked).clicked() {
                        out = Some(true);
                    }
                    if ecad_widgets::dialog::action(ui, "Cancel", Kind::Secondary, "ecad.printbook.cancel", None).clicked() {
                        out = Some(false);
                    }
                });
            });
        if !open {
            out = Some(false);
        }
        out
    }
}

/// What the Accessory menu offers at position `at` of strip `c`, which has a marker or not: (words, `accessory` params).
pub(crate) fn accessory_menu_at(c: ecad_model::DeviceId, at: &str, marked: bool) -> Vec<(String, serde_json::Value)> {
    use serde_json::json;
    let s = c.hex();
    let marker = if marked {
        (tr!("reports.panel.remove_the_marker_on", at = at.to_string()), json!({"strip": s, "at": at, "on": true, "items": null}))
    } else {
        (tr!("reports.panel.marker_on", at = at.to_string()), json!({"strip": s, "at": at, "on": true, "items": ["marker"]}))
    };
    vec![
        (tr!("reports.panel.after_partition", at = at.to_string()), json!({"strip": s, "at": at, "add": ["partition"]})),
        (tr!("reports.panel.after_end_plate", at = at.to_string()), json!({"strip": s, "at": at, "add": ["end_plate"]})),
        (tr!("reports.panel.after_end_stop", at = at.to_string()), json!({"strip": s, "at": at, "add": ["end_stop"]})),
        (tr!("reports.panel.after_strip_label", at = at.to_string()), json!({"strip": s, "at": at, "add": ["strip_label"]})),
        (tr!("reports.panel.after_test_plug", at = at.to_string()), json!({"strip": s, "at": at, "add": ["test_plug"]})),
        (tr!("reports.panel.after_shield_clamp", at = at.to_string()), json!({"strip": s, "at": at, "add": ["shield_clamp"]})),
        marker,
    ]
}

/// The Accessory menu's items: (words, `accessory` params) for strip `c`.
pub(crate) fn accessory_menu(c: ecad_model::DeviceId) -> Vec<(&'static str, serde_json::Value)> {
    use serde_json::json;
    let s = c.hex();
    vec![
        (tr!("reports.panel.at_start_end_stop"), json!({"strip": s, "at": "start", "add": ["end_stop"]})),
        (tr!("reports.panel.at_start_strip_label"), json!({"strip": s, "at": "start", "add": ["strip_label"]})),
        (tr!("reports.panel.at_end_end_plate"), json!({"strip": s, "at": "end", "add": ["end_plate"]})),
        (tr!("reports.panel.at_end_end_stop"), json!({"strip": s, "at": "end", "add": ["end_stop"]})),
        (tr!("reports.panel.marker_on_every_position"), json!({"strip": s, "at": "all", "on": true, "items": ["marker"]})),
        (tr!("reports.panel.remove_every_marker"), json!({"strip": s, "at": "all", "on": true, "items": null})),
        (tr!("reports.panel.clear_the_ends"), json!({"strip": s, "at": ["start", "end"], "items": null})),
    ]
}
