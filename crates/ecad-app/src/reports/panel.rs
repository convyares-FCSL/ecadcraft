//! What the lists of the workspaces keep in step with the project, and **Print Book**. Both read the project and record nothing.
//!
//! A list shows a copy of a table of the project's report models
//! ([`ecad_electrical::reports::kept::ReportModels`]); the copy is taken again only when they were worked out again, or what the
//! list is grouped by changed, and only while the list is shown. After an edit they are worked out off the window's thread; the
//! last rows stay until then.

use crate::shell::Hosted;
use ecad_electrical::circuits::RatedSubject;
use ecad_text_macros::tr;

/// The line writing a project default of the BOM (`None` when it cannot be written, never expected).
fn project_default(key: &str, value: &str) -> Option<Out> {
    use ecad_electrical::styles::commands::defaults::{Setdefault, Target, call};
    ecad_engine::commands::line::<Setdefault>(&call(key, ecad_model::registry::Level::Project, Target::Project, Some(value))).ok().map(Out::Run)
}

use ecad_electrical::commands::input::Said;
use ecad_electrical::defaults::print::PrintColour;
use ecad_electrical::reports::ReportColumn as _;
use ecad_engine::reports::commands::{PrintbookParams, ScopeParam};
use ecad_model::Word as _;
use ecad_model::objects::report::{self, PartColumn};
use ecad_widgets::control::{Select, TextEntry};
use ecad_widgets::prim::{self, Button, Checkbox, Kind, Radio, Tone};
use ecad_widgets::tokens::{size, space};
use eframe::egui::{self, vec2};
use {ecad_electrical::reports::BomView, ecad_electrical::reports::Table};

/// What the parts list asks the app for.
#[derive(Debug, Clone, PartialEq)]
pub enum Out {
    /// Write the list to this path.
    Export(String),
    /// Run this command line.
    Run(String),
}

/// What the lists show.
#[derive(Debug, Default)]
pub struct Reports {
    /// The types of cable and wire of the libraries that are on.
    pub(crate) library_types: crate::library::types::LibraryTypes,
    /// The report models' first build is still running on the background pool (issue 48): the
    /// list says so instead of its rows.
    pub building: bool,
    /// The parts list or the purchase list is shown.
    pub parts_shown: bool,
    /// The strips and their terminals are shown.
    pub strips_shown: bool,
    /// The parts list's rows and the (project, report models, reference style), whether they are to buy and the group they were
    /// taken at.
    table: Table,
    seen: Option<((u64, u64, u64), bool, Option<Option<PartColumn>>)>,
    /// The (project, report models) the tab counts were taken at.
    counted: Option<(u64, u64)>,
    /// The report models the strip picker was taken at.
    strips_seen: Option<(u64, u64)>,
    /// The strip whose terminals are shown (`None`: all), and every strip.
    pub strip: Option<ecad_model::DeviceId>,
    pub strips: Vec<(ecad_model::DeviceId, String)>,
    /// **Accessories** over the terminals is off (gap rows hidden; view only).
    pub hide_accessories: bool,
    /// The Export path box, when open.
    pub export: Option<String>,
    /// The + Item line (the new item's description), when open.
    pub item: Option<String>,
    /// The line that names a group of the parts list, when open: the group renamed (none: a new one), and its name.
    pub group_name: Option<(Option<ecad_model::BomGroupId>, String)>,
    /// A message under the toolbar (the export echo or a refusal).
    pub note: Option<String>,
    /// How many times the copy was taken (tests: only when the models changed).
    pub copies: u64,
    /// The copy's cells marked `?`, counted when it is taken (the right panel).
    pub flagged: usize,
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
    /// Wiring ▸ Connectors, kept in step while shown.
    pub connectors: crate::reports::plain_list::PlainList<ecad_model::objects::report::ConnectorColumn>,
    /// Terminals ▸ Terminal list and PLC ▸ I/O list, the same.
    pub terminal_list: crate::reports::plain_list::PlainList<ecad_model::objects::report::TerminalColumn>,
    pub io_list: crate::reports::plain_list::PlainList<ecad_model::objects::report::ChannelColumn>,
    /// Project ▸ Power, kept in step while shown.
    pub power: crate::power::list::PowerView,
    pub power_shown: bool,
    /// Devices ▸ Parts list and Purchase list.
    pub list: crate::reports::list::ReportsList,
    /// The Project tabs' counts (terminals, PLC channels, wires, cables), from kept
    /// counts.
    pub tab_counts: [usize; 4],
    /// The project's BOM report settings (the Columns menu reads
    /// them; ticking writes `setdefault`), whether the project can be written (Columns and the
    /// add-item button are greyed when not), and each BOM row's item when it lists one item only.
    pub view: BomView,
    /// The fields the project shows by another name (Settings ▸ Checks).
    pub(crate) names: crate::reports::report::Names,
    pub writable: bool,
    /// The **BOM setup** dialog, when open, and whether the project has a company standard.
    pub setup: Option<crate::reports::bom_setup::BomSetup>,
    has_standard: bool,
    /// Each BOM row's Order qty.
    pub(crate) orders: Vec<crate::reports::list::RowOrder>,
    pub items: Vec<Option<ecad_model::LoosePartId>>,
    /// The web addresses of each BOM row's part.
    pub(crate) web: Vec<crate::shell::web::Addresses>,
    /// The rating fields some device in the BOM has a value for, with their headers: what Columns ▸ Rating offers.
    pub ratings_in_use: Vec<(&'static str, &'static str)>,
}

/// The BOM's controls' stable ids (author ids).
/// The picker of what the list is grouped by.
pub const GROUP: &str = "ecad.reports.group";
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
pub const SETUP: &str = "ecad.reports.setup";
/// The status words for an item row (it is on no page).
pub const ITEM_NO_PAGE: &str = "Items are on no page.";

/// The + Item line's stable id (its author id; tests find it by it).
pub const ITEM_ENTRY: &str = "ecad.reports.item.description";
/// The line that names a group (its author id; tests find it by it).
pub const GROUP_ENTRY: &str = "ecad.reports.group.name";
pub const READ_ONLY: &str = "The project is read-only.";

impl Reports {
    /// The parts list, as its file has it.
    pub fn table(&self) -> &Table {
        &self.table
    }

    /// Which report models the rows shown were made from ([`ecad_electrical::reports::kept::ReportModels::build_id`]).
    pub fn models_shown(&self) -> Option<u64> {
        self.seen.map(|(o, ..)| o.1)
    }

    /// Which report models the lists were last brought up to date with.
    pub(crate) fn models_counted(&self) -> Option<u64> {
        self.counted.map(|(_, build)| build)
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
                self.wires.source.library_types.clone_from(&self.library_types.wires);
                self.wires.sync_picked((serial, p.change_count()), p.ledger.document());
            }
            if self.cables_shown {
                self.cables.pages.sync((serial, p.change_count()), p.ledger.document());
                let s = self.cables.selected().and_then(|k| self.cables.ids.get(k).copied()).map(RatedSubject::Cable);
                self.cables.source.rating.sync_from_supply(serial, p, s);
            }
        }
        for list in self.plains_mut().into_iter().filter(|l| l.is_shown()) {
            list.sync_pages((serial, p.change_count()), p.ledger.document());
        }
        if self.power_shown {
            self.power.sync(serial, p);
        }
        // The selected cable's core colours.
        if self.cables_shown {
            let count = p.change_count();
            self.cables.edit.library_types.clone_from(&self.library_types.cables);
            self.cables.sync_colours(p.ledger.document(), count);
        }
        self.has_standard = p.ledger.document().company().is_some();
    }

    /// Bring the PLC list up to date: it reads the PLC model alone, so it follows an edit in the frame after it.
    pub(crate) fn sync_plc(&mut self, serial: u64, p: &ecad_engine::Project) {
        if self.io_shown {
            let doc = p.ledger.document();
            self.io.sync(serial, p.change_count(), doc, p.derived().plc(doc), self.writable);
        }
    }

    /// Bring the lists made from the report models up to date with them, once they are of the project as it is.
    pub(crate) fn sync_reports(&mut self, serial: u64, p: &ecad_engine::Project) {
        let (doc, o) = (p.ledger.document(), p.reports());
        let reference_style = doc.reference_style();
        // Project ▸ Terminals' strip list reads the pages too (each strip's plan page).
        if self.strips_shown {
            self.strip_list.sync(serial, doc, o);
        }
        if self.wires_shown {
            self.wires.sync(serial, doc, o, self.writable);
        }
        if self.cables_shown {
            self.cables.sync(serial, doc, o);
        }
        for list in self.plains_mut().into_iter().filter(|l| l.is_shown()) {
            list.sync_rows(serial, doc, o);
        }
        // The counts on the tabs, from kept counts (no rows made).
        if self.counted != Some((serial, o.build_id)) {
            let connection_points = o.strips.sorted().iter().map(|s| s.rows.len()).sum();
            let channels = o.plc.slots.values().map(|c| c.counts().total() as usize).sum();
            self.tab_counts = [connection_points, channels, o.wire_count(), o.cable_count()];
            self.counted = Some((serial, o.build_id));
        }
        if self.strips_seen != Some((serial, o.build_id)) {
            self.strips = o.strips.sorted().iter().map(|s| (s.component, s.tag.clone())).collect();
            self.strips_seen = Some((serial, o.build_id));
        }
        if self.strips_shown {
            self.connection_points.sync(serial, doc, o, self.strip, !self.hide_accessories, reference_style);
        }
        if !self.parts_shown {
            return;
        }
        self.list.parts.sync_pages((serial, p.change_count()), doc);
        let key = ((serial, o.build_id, reference_style as u64), self.list.parts.purchase, self.list.parts.group());
        if self.seen == Some(key) {
            return;
        }
        self.view = o.view.clone();
        self.names.clone_from(o.field_names());
        self.ratings_in_use = o.ratings_in_use();
        self.list.parts.list(o, doc);
        self.list.parts.own = crate::reports::list::OwnOrder::of(o);
        let rows = self.list.parts.rows();
        // Nested lines are of one device each; the order is of the whole row.
        let nested = !self.list.parts.purchase && o.view.nested && self.list.parts.grouped() == Some(PartColumn::Location);
        self.orders = rows.iter().map(|r| crate::reports::list::RowOrder::of(r, nested)).collect();
        self.items = rows.iter().map(|r| if r.entries.len() == 1 { r.entries.first().and_then(|e| e.0.loose()) } else { None }).collect();
        self.web = rows.iter().map(|r| r.web_addresses()).collect();
        self.table = self.list.parts.listed.as_ref().map(ecad_electrical::reports::kept::Listed::file_table).unwrap_or_default();
        self.seen = Some(key);
        self.copies += 1;
        self.flagged = self.table.flagged();
    }

    /// The loose item of the row picked in Devices ▸ Parts list, when that row is one item's.
    pub(crate) fn picked_item(&self) -> Option<ecad_model::LoosePartId> {
        self.list.parts.picked.filter(|_| self.parts_shown)
    }

    /// Forget the copy.
    pub fn invalidate(&mut self) {
        self.seen = None;
        self.counted = None;
        self.strips_seen = None;
        self.connection_points.invalidate();
        self.wires.invalidate();
        self.cables.invalidate();
        self.plains_mut().into_iter().for_each(|l| l.invalidate());
    }

    /// The result of the last [`Out::Run`]: a terminal plan edit's refusal shows under its cell.
    pub fn ran(&mut self, refusal: Option<String>) {
        // Only the view whose edit is running holds it.
        self.io.ran(refusal.clone());
        self.connection_points.ran(refusal);
    }

    /// A tick for each column the parts list shown can have: its report has those ticked, on its page and in its files too.
    fn parts_columns(&self, ui: &mut egui::Ui, out: &mut Option<Out>) {
        let ticked = &self.list.parts.columns;
        let has = |c: PartColumn| ticked.iter().any(|t| t.field == c);
        // A tick on or off: the report with its columns after it. A column ticked comes last.
        let mut tick = |ui: &mut egui::Ui, c: PartColumn, name: &str, id: &str| {
            let mut on = has(c);
            let r = Checkbox::new(&mut on, name).show(ui);
            prim::author_id(&r, id);
            if r.changed() {
                let mut after = ticked.clone();
                after.retain(|t| t.field != c);
                if on {
                    after.push(report::ReportColumn { field: c, heading: None });
                }
                *out = self.list.parts.set_columns(after);
                ui.close();
            }
        };
        let name = |c: PartColumn| match c.field() {
            Some(f) => crate::reports::report::field_name(&self.names, f),
            None => crate::text::label(c.header()).into(),
        };
        for c in PartColumn::ALL.iter().copied().filter(|c| c.rating().is_none() && c.user_field().is_none()) {
            let id = match c {
                PartColumn::SupplierPartNo => COLUMN_ARTICLE.to_string(),
                PartColumn::Datasheet | PartColumn::Link => format!("{COLUMN_WEB}.{}", c.word()),
                _ => format!("{COLUMNS}.{}", c.word()),
            };
            tick(ui, c, &name(c), &id);
        }
        let rating = ui.menu_button(tr!("reports.panel.rating"), |ui| {
            // The fields some device has a value for, and any column already on (so it can be turned off).
            let offered = |c: &PartColumn| c.rating().is_some_and(|w| has(*c) || self.ratings_in_use.iter().any(|(u, _)| *u == w));
            let choices: Vec<PartColumn> = PartColumn::ALL.iter().copied().filter(offered).collect();
            for c in &choices {
                // A header two words share says which it is.
                let shown = crate::text::label(c.header());
                let word = c.rating().unwrap_or_default();
                let twice = choices.iter().filter(|x| x.header() == c.header()).count() > 1;
                let text = if twice { format!("{shown} ({word})") } else { shown.to_string() };
                tick(ui, *c, &text, &format!("{COLUMN_RATING}.{word}"));
            }
            // Where a rating not offered yet comes from.
            ui.label(egui::RichText::new(tr!("reports.panel.other_ratings")).small().weak());
        });
        prim::author_id(&rating.response, COLUMN_RATING);
        // A user field of the devices, items, enclosures or cables the list has, once for each name.
        let mut names = std::collections::BTreeSet::new();
        for c in PartColumn::ALL.iter().copied() {
            let Some((f, name)) = c.user_field().and_then(|f| Some((f, self.names.get(&f)?))) else { continue };
            // Ticked for its name, whichever type's field of that name it was ticked for.
            let same = |t: &report::ReportColumn<PartColumn>| {
                t.field.user_field().and_then(|f| self.names.get(&f)).is_some_and(|n| n.to_lowercase() == name.to_lowercase())
            };
            if names.insert(name.to_lowercase()) {
                let c = ticked.iter().find(|t| same(t)).map_or(c, |t| t.field);
                tick(ui, c, name, &format!("{COLUMN_USER}.{}", f.word()));
            }
        }
    }

    /// The parts list's Columns menu and BOM setup.
    pub(crate) fn bom_tools(&mut self, ui: &mut egui::Ui, out: &mut Option<Out>) {
        let writable = self.writable;
        let r = ui.add_enabled_ui(writable, |ui| {
            let columns = ui.menu_button(tr!("reports.panel.columns"), |ui| {
                self.parts_columns(ui, out);
                if !self.list.parts.purchase && self.list.parts.grouped() == Some(PartColumn::Location) {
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
                self.setup = Some(crate::reports::bom_setup::BomSetup { setup: self.view.setup, company: false, has_standard: self.has_standard });
            }
        });
        if !writable {
            r.response.on_hover_text(crate::text::label(READ_ONLY));
        }
    }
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
            ScopeKind::Folder => ScopeParam::Pick { folder: self.folders.get(self.folder).map(|f| f.0), pages: None, page: None, sheet: None },
            ScopeKind::Pages => ScopeParam::pages(self.pages.clone()),
        };
        let colour = if self.mono { PrintColour::Mono } else { PrintColour::Colour };
        PrintbookParams {
            scope: Some(scope),
            path: Some(self.path.clone()),
            colour: Some(Said(colour)),
            lineweights: Some(self.lineweights),
            text_weight: Some(self.text_weight()),
            ..PrintbookParams::default()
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
