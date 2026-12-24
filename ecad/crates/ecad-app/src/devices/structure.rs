//! Devices ▸ Structure: the project's locations (`+CP1`) and functions (`=PUMP`), each list a panel on the
//! backdrop, side by side. An entry shows its full designation, the entries under it after it. Its code and its description are
//! typed in their cells (a rename updates the drawing at once; `u` undoes it); Add, Remove, Remove unused and Merge are the ribbon's, and act on the list last
//! clicked in. Each list has its own search, and a right-click on an entry offers Make default, Merge into…,
//! Show devices (Devices, searched for its code) and Remove. Properties shows the picked entry: what it is, its
//! enclosure (a location), and what has it.
//!
//! **Update map:** the rows are Settings' own kept copy ([`crate::settings::designations::rows`]), read again
//! only after a commit that could change them; a location's enclosure is read when the change count moves.

use std::collections::BTreeMap;

use ecad_electrical::locations::commands::designations::{
    AddParams, DesignationRow, Designationadd, Designationedit, Designationmerge, Designationremove, EditParams, MergeParams, RemoveParams,
};
use ecad_electrical::locations::designations::Aspect;
use ecad_electrical::pages::commands::props::{Projectprops, ProjectpropsParams};
use ecad_widgets::table::{Cell, Changed, Column, ColumnId, MenuItem, Table, TableEvent, TableSource, Width};
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, Rect};

use crate::commands::ribbon::StructureRun;
use crate::reports::report::DASH;
use crate::shell::app::App;
use crate::shell::ribbon::Greyed;
use crate::workspace::panels::Stack;

const CODE: ColumnId = ColumnId(0);
const DESCRIPTION: ColumnId = ColumnId(1);
const DEVICES: ColumnId = ColumnId(2);
const PAGES: ColumnId = ColumnId(3);
const ENCLOSURE: ColumnId = ColumnId(4);
const LAYOUT: ColumnId = ColumnId(5);
const USED: ColumnId = ColumnId(6);

/// A location's enclosure: its size in words and its layout page.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Housing {
    size: String,
    page: Option<(ecad_model::PageId, String)>,
}

#[derive(Debug, Default)]
pub(crate) struct List {
    cols: Vec<Column>,
    pub(crate) rows: Vec<DesignationRow>,
    keys: Vec<usize>,
    /// By full designation, for locations.
    housing: BTreeMap<String, Housing>,
    writable: bool,
}

impl TableSource for List {
    type Key = usize;
    fn columns(&self) -> &[Column] {
        &self.cols
    }
    fn keys(&self) -> &[usize] {
        &self.keys
    }
    fn cell(&self, k: usize, col: ColumnId) -> Cell {
        let Some(r) = self.rows.get(k) else { return Cell::Empty };
        let dash = || Cell::Read { text: DASH.into(), go: false };
        let typed = |text: String| if self.writable { Cell::Input(text) } else { Cell::Read { text, go: false } };
        let h = self.housing.get(&r.designation);
        match col {
            CODE => typed(r.designation.clone()),
            DESCRIPTION => typed(r.description.clone().unwrap_or_default()),
            DEVICES => Cell::Number(r.devices as f64, ""),
            PAGES => Cell::Number(r.pages as f64, ""),
            ENCLOSURE => h.map_or_else(dash, |h| Cell::Read { text: h.size.clone(), go: false }),
            LAYOUT => h.and_then(|h| h.page.as_ref()).map_or_else(dash, |(_, n)| Cell::Read { text: n.clone(), go: true }),
            USED if r.default => Cell::Badge(ecad_text_macros::tr!("devices.structure.default").into(), ecad_widgets::prim::Tone::Neutral),
            USED if r.unused => Cell::Badge(ecad_text_macros::tr!("cables.list.not_used").into(), ecad_widgets::prim::Tone::Warning),
            USED => Cell::Read { text: crate::text::said(&r.said()), go: false },
            _ => Cell::Empty,
        }
    }
    fn has_row_menu(&self) -> bool {
        true
    }
    fn row_menu(&self, k: usize) -> Vec<MenuItem> {
        use ecad_text_macros::tr;
        let Some(r) = self.rows.get(k) else { return Vec::new() };
        let locked = (!self.writable).then(|| crate::text::label(crate::commands::actions::READ_ONLY).to_string());
        let item = |label: &str, why: Option<String>| MenuItem { label: label.to_string(), greyed: locked.clone().or(why) };
        vec![
            item(tr!("settings.designations.make_default"), r.default.then(|| tr!("devices.structure.already_the_default").to_string())),
            item(
                tr!("settings.designations.merge_into"),
                (self.rows.len() < 2).then(|| tr!("devices.structure.there_is_no_other_entry_to").to_string()),
            ),
            MenuItem {
                label: tr!("settings.designations.show_devices").to_string(),
                greyed: (r.devices == 0).then(|| tr!("devices.structure.no_device_has_it").to_string()),
            },
            item(
                tr!("cables.editor.remove"),
                (!r.unused).then(|| format!("{} {}", tr!("devices.structure.still_used_by"), crate::text::said(&r.said()))),
            ),
        ]
    }
}

/// The row menu's items, in [`List::row_menu`]'s order.
const MAKE_DEFAULT: usize = 0;
const MERGE: usize = 1;
const SHOW_DEVICES: usize = 2;
const REMOVE: usize = 3;

/// What the ribbon asked to type: a new entry's code, or the code to merge the picked entry into.
#[derive(Debug, Clone, PartialEq)]
enum Typing {
    Add(Aspect, String),
    Merge(Aspect, String, String),
}

/// Devices ▸ Structure's state.
#[derive(Debug)]
pub struct StructureView {
    lists: [List; 2],
    tables: [Table<usize>; 2],
    stacks: [Stack; 2],
    /// The list last clicked in: the ribbon acts on it.
    focus: usize,
    typing: Option<Typing>,
    focus_entry: bool,
    error: Option<String>,
    seen: Option<u64>,
}

fn at(a: Aspect) -> usize {
    match a {
        Aspect::Location => 0,
        Aspect::Function => 1,
    }
}

const ASPECTS: [Aspect; 2] = [Aspect::Location, Aspect::Function];

impl Default for StructureView {
    fn default() -> Self {
        let set = |id: ColumnId, title: &'static str, w: f32| Column::set(id.0, title, Width::Initial(w));
        let read = |id: ColumnId, title: &'static str, w: Width| Column::read(id.0, title, w);
        let mut locations = Table::new("ecad.structure.locations", "locations");
        locations.toolbar = false;
        locations.empty = ecad_text_macros::tr!("devices.structure.no_locations_yet_add_one_or");
        let mut functions = Table::new("ecad.structure.functions", "functions");
        functions.toolbar = false;
        functions.empty = ecad_text_macros::tr!("devices.structure.no_functions_yet_add_one_or");
        Self {
            lists: [
                List {
                    cols: vec![
                        set(CODE, ecad_text_macros::en!("settings.designations.code"), 160.0),
                        set(DESCRIPTION, ecad_text_macros::en!("cables.editor.description"), 130.0),
                        read(DEVICES, ecad_text_macros::en!("devices.panel.devices"), Width::Initial(70.0)),
                        read(PAGES, ecad_text_macros::en!("developer.debugger.pages"), Width::Initial(60.0)),
                        read(ENCLOSURE, ecad_text_macros::en!("inspector.panel_page.enclosure"), Width::Initial(120.0)),
                        read(LAYOUT, ecad_text_macros::en!("devices.structure.layout_page"), Width::Initial(90.0)),
                        read(USED, ecad_text_macros::en!("settings.style_catalogues.used_by"), Width::Remainder),
                    ],
                    ..List::default()
                },
                List {
                    cols: vec![
                        set(CODE, ecad_text_macros::en!("settings.designations.code"), 160.0),
                        set(DESCRIPTION, ecad_text_macros::en!("cables.editor.description"), 180.0),
                        read(DEVICES, ecad_text_macros::en!("devices.panel.devices"), Width::Initial(80.0)),
                        read(PAGES, ecad_text_macros::en!("developer.debugger.pages"), Width::Initial(70.0)),
                        read(USED, ecad_text_macros::en!("settings.style_catalogues.used_by"), Width::Remainder),
                    ],
                    ..List::default()
                },
            ],
            tables: [locations, functions],
            stacks: [Stack::new(1), Stack::new(1)],
            focus: 0,
            typing: None,
            focus_entry: false,
            error: None,
            seen: None,
        }
    }
}

impl StructureView {
    fn picked_in(&self, i: usize) -> Option<&DesignationRow> {
        let t = &self.tables[i];
        let k = t.selection.cursor().or_else(|| t.selection.keys().iter().next().copied())?;
        self.lists[i].rows.get(k)
    }

    /// Pick row `row` of list `list` (0 locations, 1 functions), as a click on it does.
    pub fn pick(&mut self, list: usize, row: usize) {
        if let Some(t) = self.tables.get_mut(list) {
            t.selection.set([row]);
            self.focus = list;
        }
    }

    /// The entries `a`'s list shows, in its order.
    pub fn entries(&self, a: Aspect) -> &[DesignationRow] {
        &self.lists[at(a)].rows
    }

    /// The refusal shown under the list last clicked in, if any.
    pub fn refusal(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// The picked entry of the list last clicked in.
    pub(crate) fn picked(&self) -> Option<(Aspect, &DesignationRow)> {
        self.picked_in(self.focus).map(|r| (ASPECTS[self.focus], r))
    }
}

fn line<C: ecad_electrical::commands::run::Request>(params: &C::Params) -> Option<String> {
    ecad_engine::commands::line::<C>(params).ok()
}

fn edit(a: Aspect, key: &str) -> EditParams {
    EditParams { aspect: a, key: Some(key.to_string()), code: None, to: None, new_code: None, description: None }
}

impl App {
    /// Whether Devices ▸ Structure is shown.
    pub fn structure_shown(&self) -> bool {
        self.project_open()
            && self.shell.state.workspace == crate::shell::Workspace::Devices
            && self.shell.state.tab() == crate::shell::Tab::Structure
    }

    /// Go to Devices \u{25b8} Structure (leaving Settings and Home); with `add`, ready to type a new entry of
    /// that list.
    pub fn open_structure(&mut self, add: Option<Aspect>) {
        self.close_settings();
        self.set_home(false);
        self.set_workspace(crate::shell::Workspace::Devices);
        self.shell.state.set_tab(crate::shell::Tab::Structure);
        if let Some(a) = add {
            let v = &mut self.shell.structure;
            v.focus = at(a);
            v.typing = Some(Typing::Add(a, String::new()));
            v.focus_entry = true;
        }
    }

    /// Whether a Structure ribbon button can run now, and why not.
    pub(crate) fn structure_run_enabled(&mut self, run: StructureRun) -> Result<(), Greyed> {
        if !self.project_open() {
            return Err(Greyed::from(ecad_text_macros::tr!("shell.ribbon.open_a_project").to_string()));
        }
        if !self.writable() {
            return Err(Greyed::from(crate::text::label(crate::commands::actions::READ_ONLY).to_string()));
        }
        let v = &self.shell.structure;
        let pick = || Err(Greyed::from(ecad_text_macros::tr!("devices.structure.pick_a_location_or_a_function").to_string()));
        match run {
            StructureRun::AddLocation | StructureRun::AddFunction => Ok(()),
            StructureRun::Remove => match v.picked() {
                None => pick(),
                Some((_, r)) if !r.unused => {
                    Err(Greyed::from(format!("{} {}", ecad_text_macros::tr!("devices.structure.still_used_by"), crate::text::said(&r.said()))))
                }
                Some(_) => Ok(()),
            },
            StructureRun::Merge => match v.picked() {
                None => pick(),
                Some(_) if v.lists[v.focus].rows.len() < 2 => {
                    Err(Greyed::from(ecad_text_macros::tr!("devices.structure.there_is_no_other_entry_to").to_string()))
                }
                Some(_) => Ok(()),
            },
            StructureRun::RemoveUnused => {
                if v.lists[v.focus].rows.iter().any(|r| r.unused) {
                    Ok(())
                } else {
                    Err(Greyed::from(ecad_text_macros::tr!("devices.structure.every_entry_is_used").to_string()))
                }
            }
        }
    }

    /// Run a Structure ribbon button.
    pub(crate) fn structure_run(&mut self, run: StructureRun) {
        let v = &mut self.shell.structure;
        v.error = None;
        let ask = match run {
            StructureRun::AddLocation | StructureRun::AddFunction => {
                let a = if run == StructureRun::AddLocation { Aspect::Location } else { Aspect::Function };
                v.focus = at(a);
                v.typing = Some(Typing::Add(a, String::new()));
                v.focus_entry = true;
                None
            }
            StructureRun::Merge => {
                if let Some((a, r)) = v.picked().map(|(a, r)| (a, r.clone())) {
                    v.typing = Some(Typing::Merge(a, r.key, String::new()));
                    v.focus_entry = true;
                }
                None
            }
            StructureRun::Remove => v.picked().and_then(|(a, r)| {
                line::<Designationremove>(&RemoveParams { aspect: Some(a), key: Some(r.key.clone()), code: None, children: None, unused: None })
            }),
            StructureRun::RemoveUnused => {
                line::<Designationremove>(&RemoveParams { aspect: Some(ASPECTS[v.focus]), key: None, code: None, children: None, unused: Some(true) })
            }
        };
        if let Some(l) = ask {
            self.structure_ask(&l);
        }
    }

    fn structure_ask(&mut self, line: &str) {
        let refused = self.run_line_refusal(line).map(|e| e.to_string());
        self.shell.structure.error = refused;
    }

    /// Bring the two lists up to date.
    fn structure_sync(&mut self, ctx: &egui::Context) {
        let rows = crate::settings::designations::rows(self, ctx);
        let writable = self.writable();
        let Some(p) = self.project.clone() else { return };
        let at_now = p.read(&mut self.cad.session, |p, _| p.change_count()).ok();
        let numbers: BTreeMap<ecad_model::PageId, String> = self.panel.rows().iter().map(|r| (r.id, r.number.clone())).collect();
        let mut v = std::mem::take(&mut self.shell.structure);
        let stale = v.seen != at_now || v.lists[0].writable != writable;
        if stale {
            let housing = p
                .read(&mut self.cad.session, |p, _| {
                    use ecad_electrical::panel;
                    let doc = p.ledger.document();
                    panel::enclosures(doc)
                        .map(|(e, enc)| {
                            let n = |v: ecad_model::geometry::units::Mm| ecad_model::geometry::units::number_text(v.0, "");
                            let page = panel::page_of(doc, e).map(|pg| (pg, numbers.get(&pg).cloned().unwrap_or_default()));
                            (
                                panel::checks::code(doc, enc),
                                Housing { size: format!("{} \u{d7} {} \u{d7} {}", n(enc.size.width), n(enc.size.height), n(enc.size.depth)), page },
                            )
                        })
                        .collect::<BTreeMap<_, _>>()
                })
                .unwrap_or_default();
            v.lists[0].housing = housing;
        }
        for (i, a) in ASPECTS.into_iter().enumerate() {
            let fresh = rows.entries(a);
            if stale || v.lists[i].rows.as_slice() != fresh {
                v.lists[i].rows = fresh.to_vec();
                v.lists[i].keys = (0..fresh.len()).collect();
                v.lists[i].writable = writable;
                v.tables[i].update(&v.lists[i], Changed::All);
            }
        }
        v.seen = at_now;
        self.shell.structure = v;
    }

    /// Devices ▸ Structure: the two lists side by side.
    pub(crate) fn structure_view(&mut self, ui: &mut egui::Ui, main: Rect) {
        if !self.project_open() {
            return;
        }
        self.structure_sync(ui.ctx());
        let s = ecad_widgets::SHELL;
        crate::shell::fill(ui, main, s.backdrop);
        let half = (main.width() - space::M) / 2.0;
        let mut asks: Vec<String> = Vec::new();
        let mut go = None;
        let mut show = None;
        for (i, a) in ASPECTS.into_iter().enumerate() {
            let rect = Rect::from_min_size(egui::pos2(main.left() + i as f32 * (half + space::M), main.top()), egui::vec2(half, main.height()));
            crate::shell::in_rect(ui, rect, ["ecad.structure.locations", "ecad.structure.functions"][i], |ui| {
                let v = &mut self.shell.structure;
                let inside = Stack::inside(ui);
                let room = (ui.available_height() - 2.0 * (space::M + ecad_widgets::tokens::line::HAIRLINE_PX)).max(0.0);
                let shown = Stack::frame().show(ui, |ui| {
                    ui.set_width(inside);
                    ui.set_min_height(room);
                    let n = v.lists[i].rows.len() as u64;
                    let (title, count) = match a {
                        Aspect::Location => {
                            (ecad_text_macros::tr!("reports.headers.locations"), ecad_text_macros::tr!("devices.structure.n_location", n = n))
                        }
                        Aspect::Function => {
                            (ecad_text_macros::tr!("devices.structure.functions"), ecad_text_macros::tr!("devices.structure.n_function", n = n))
                        }
                    };
                    let unused = v.lists[i].rows.iter().filter(|r| r.unused).count();
                    let summary =
                        if unused > 0 { format!("{count} \u{b7} {unused} {}", ecad_text_macros::tr!("cables.list.not_used_2")) } else { count };
                    if !v.stacks[i].head(ui, 0, title, "", &summary) {
                        return;
                    }
                    let find = match a {
                        Aspect::Location => ecad_text_macros::tr!("devices.structure.find_a_location"),
                        Aspect::Function => ecad_text_macros::tr!("devices.structure.find_a_function"),
                    };
                    v.tables[i].filter_field(ui, find, 220.0);
                    ui.add_space(space::S);
                    // What the ribbon asked to type, over this list.
                    let mut done = false;
                    if let Some(typing) = v.typing.as_mut().filter(|t| matches!(t, Typing::Add(x, _) | Typing::Merge(x, ..) if *x == a)) {
                        let (words, buf) = match typing {
                            Typing::Add(_, buf) => (ecad_text_macros::tr!("devices.structure.new_code_then_enter").to_string(), buf),
                            Typing::Merge(_, key, buf) => {
                                let from = v.lists[i].rows.iter().find(|r| r.key == *key).map_or_else(String::new, |r| r.designation.clone());
                                (
                                    format!(
                                        "{} {from} {}",
                                        ecad_text_macros::tr!("agent.busy.merge"),
                                        ecad_text_macros::tr!("devices.structure.into_the_code_typed_here_then")
                                    ),
                                    buf,
                                )
                            }
                        };
                        ui.horizontal(|ui| {
                            let r = ecad_widgets::control::TextEntry::new(buf, &words)
                                .author_id("ecad.structure.entry")
                                .placeholder(ecad_electrical::locations::designations::example(a))
                                .width(140.0)
                                .show(ui);
                            if std::mem::take(&mut v.focus_entry) {
                                r.request_focus();
                            }
                            ui.label(
                                egui::RichText::new(words).font(crate::shell::bar::font(ui, ui_type::SMALL)).color(ecad_widgets::color(s.text_3)),
                            );
                            done = r.lost_focus();
                        });
                        ui.add_space(space::S);
                    }
                    if done {
                        let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
                        match v.typing.take() {
                            Some(Typing::Add(a, buf)) if enter && !buf.trim().is_empty() => {
                                asks.extend(line::<Designationadd>(&AddParams {
                                    aspect: a,
                                    code: buf.trim().to_string(),
                                    parent: None,
                                    description: None,
                                }));
                            }
                            Some(Typing::Merge(a, from, buf)) if enter && !buf.trim().is_empty() => {
                                asks.extend(line::<Designationmerge>(&MergeParams { aspect: a, from, into: buf.trim().to_string() }));
                            }
                            _ => {}
                        }
                    }
                    if let Some(e) = v.error.as_ref().filter(|_| v.focus == i) {
                        ecad_widgets::live::announce_new(ui.ctx(), "ecad.structure", e);
                        ui.label(egui::RichText::new(e).font(crate::shell::bar::font(ui, ui_type::SMALL)).color(ecad_widgets::color(s.error)));
                        ui.add_space(space::S);
                    }
                    let h = ui.available_height().max(4.0 * ecad_widgets::tokens::size::ROW_TABLE);
                    ui.allocate_ui(egui::vec2(inside, h), |ui| {
                        ui.set_min_height(h);
                        for e in v.tables[i].show(ui, &v.lists[i]) {
                            match e {
                                TableEvent::Selected(_) => v.focus = i,
                                TableEvent::Commit { key, col, value } => {
                                    v.focus = i;
                                    let Some(r) = v.lists[i].rows.get(key) else { continue };
                                    let typed = value.trim().to_string();
                                    if col == CODE && !typed.is_empty() && typed != r.designation {
                                        asks.extend(line::<Designationedit>(&EditParams { code: Some(typed), ..edit(a, &r.key) }));
                                    } else if col == DESCRIPTION && typed != r.description.clone().unwrap_or_default() {
                                        let description = Some(Some(typed).filter(|d| !d.is_empty()));
                                        asks.extend(line::<Designationedit>(&EditParams { description, ..edit(a, &r.key) }));
                                    }
                                }
                                TableEvent::GoTo { key, .. } | TableEvent::Open(key) => {
                                    go = v.lists[i]
                                        .rows
                                        .get(key)
                                        .and_then(|r| v.lists[i].housing.get(&r.designation))
                                        .and_then(|h| h.page.as_ref().map(|p| p.0));
                                }
                                TableEvent::Export(csv) => crate::workspace::copy_csv(ui, csv),
                                TableEvent::Button { .. } => {}
                            }
                        }
                        if let Some((key, item)) = v.tables[i].take_menu() {
                            v.focus = i;
                            v.error = None;
                            let Some(r) = v.lists[i].rows.get(key).cloned() else { return };
                            match item {
                                MAKE_DEFAULT => {
                                    let p = match a {
                                        Aspect::Location => {
                                            ProjectpropsParams { location: Some(Some(r.designation)), ..ProjectpropsParams::default() }
                                        }
                                        Aspect::Function => {
                                            ProjectpropsParams { function: Some(Some(r.designation)), ..ProjectpropsParams::default() }
                                        }
                                    };
                                    asks.extend(line::<Projectprops>(&p));
                                }
                                MERGE => {
                                    v.typing = Some(Typing::Merge(a, r.key, String::new()));
                                    v.focus_entry = true;
                                }
                                SHOW_DEVICES => show = Some(r.designation),
                                REMOVE => asks.extend(line::<Designationremove>(&RemoveParams {
                                    aspect: Some(a),
                                    key: Some(r.key),
                                    code: None,
                                    children: None,
                                    unused: None,
                                })),
                                _ => {}
                            }
                        }
                    });
                });
                // A click anywhere in the panel makes it the one the ribbon acts on.
                if ui.input(|i| i.pointer.any_pressed()) && ui.rect_contains_pointer(shown.response.rect) {
                    v.focus = i;
                }
            });
        }
        for l in asks {
            self.structure_ask(&l);
        }
        if let Some(page) = go {
            let _ = self.show_page(page);
        }
        if let Some(code) = show {
            self.show_devices_of(&code);
        }
    }

    /// Devices ▸ Devices, searched for `code`: the devices with that location or function.
    pub fn show_devices_of(&mut self, code: &str) {
        self.shell.state.set_tab(crate::shell::Tab::Devices);
        self.panel.devices.filter = code.to_string();
    }

    /// The picked entry, as Properties shows it: a grouping, its Identity and what has it.
    pub(crate) fn structure_detail(&self) -> Option<crate::workspace::detail::Detail> {
        use crate::workspace::detail::{Detail, Go, Section, kind_line, read, set};
        let v = &self.shell.structure;
        let (a, r) = v.picked()?;
        let kind = match a {
            Aspect::Location => ecad_text_macros::tr!("cables.editor.location"),
            Aspect::Function => ecad_text_macros::tr!("cables.editor.function"),
        };
        let devices = format!("{} {}", r.devices, ecad_text_macros::tr!("devices.structure.devices"));
        let mut sections = vec![Section {
            title: ecad_text_macros::tr!("cables.editor.identity"),
            hint: ecad_text_macros::tr!("plc.detail.set_in_the_table").into(),
            props: vec![
                set(ecad_text_macros::en!("settings.designations.code"), r.designation.clone(), "").bold(),
                set(ecad_text_macros::en!("cables.editor.description"), r.description.clone().unwrap_or_else(|| DASH.into()), ""),
            ],
            ..Section::default()
        }];
        let housing = v.lists[0].housing.get(&r.designation).filter(|_| a == Aspect::Location);
        if a == Aspect::Location {
            sections.push(Section {
                title: ecad_text_macros::tr!("inspector.panel_page.enclosure"),
                hint: housing.map_or_else(|| ecad_text_macros::tr!("properties.none").to_string(), |h| h.size.clone()),
                props: match housing {
                    Some(h) => vec![
                        read(ecad_text_macros::tr!("cables.list.size"), format!("{} mm", h.size)),
                        read(
                            ecad_text_macros::tr!("devices.structure.layout_page"),
                            h.page.as_ref().map_or_else(|| DASH.to_string(), |(_, n)| n.clone()),
                        ),
                    ],
                    None => Vec::new(),
                },
                note: housing.is_none().then_some(ecad_text_macros::tr!("devices.structure.no_enclosure_panels_panels_gives_this")),
                ..Section::default()
            });
        }
        // What has it: the devices by tag, from the Devices table's rows.
        let mut tags: Vec<String> = ecad_widgets::table::TableSource::keys(&self.panel.devices.source)
            .iter()
            .filter_map(|k| self.panel.devices.source.row(*k))
            .filter(|d| match a {
                Aspect::Location => d.location.split_whitespace().next() == Some(r.designation.as_str()),
                Aspect::Function => d.entry.properties.get(5).cloned().flatten().is_some_and(|f| f == r.designation),
            })
            .filter_map(|d| d.entry.shown())
            .collect();
        tags.sort_by(|x, y| ecad_widgets::table::natural_cmp(x, y));
        sections.push(Section {
            title: ecad_text_macros::tr!("terminal_strips.strips.holds"),
            hint: devices.clone(),
            lines: tags.into_iter().map(|t| (t, String::new())).collect(),
            props: vec![
                read(ecad_text_macros::en!("developer.debugger.pages"), r.pages.to_string()),
                read(ecad_text_macros::en!("devices.structure.location_boxes"), r.boxes.to_string()),
            ],
            ..Section::default()
        });
        Some(Detail {
            group: true,
            title: r.designation.clone(),
            subtitle: kind_line(kind, &[r.description.as_deref().unwrap_or(""), &devices]),
            go: housing
                .and_then(|h| h.page.as_ref())
                .map(|(pg, _)| (ecad_text_macros::tr!("reports.detail.layout").to_string(), Go::Place(*pg, ecad_model::Pt::default()))),
            sections,
            ..Detail::default()
        })
    }
}
