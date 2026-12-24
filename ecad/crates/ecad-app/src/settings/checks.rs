//! Settings ▸ Checks: which fields a complete object needs and the names fields are shown by. A list of
//! object types on the left (each with how many of its fields are required), the selected type's field
//! table on the right (Field | Required | Shown as | From | reset), filter chips over it, the type's
//! identity fields under it, and the company defaults strip at the top.
//!
//! Every control runs a command ([`Fieldrule`], [`Applyfielddefaults`]): one transaction, one `u`. Read
//! only (a revision open, writes off, an agent writing) disables every control.
//!
//! # Update map
//! The table is read from the project into [`Snapshot`] on first show and again only when the ledger's
//! head moves; nothing is read per frame beyond the head.

use std::collections::BTreeMap;

use ecad_electrical::required_fields::blanks::never_blank;
use ecad_electrical::required_fields::commands::{
    Applyfielddefaults, ApplyfielddefaultsParams, FieldRow, Fieldrule, FieldruleParams, row as field_row,
};
use ecad_model::Word;
use ecad_model::objects::fields::{FieldId, Object};
use ecad_text_macros::tr;
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, Rect, pos2};

use crate::shell::app::App;
use crate::shell::bar;

/// Stable ids (author ids) that tests and the control channel find controls by.
pub const TABLE: &str = "ecad.settings.checks.table";
pub const APPLY: &str = "ecad.settings.checks.apply";
pub const APPLY_CONFIRM: &str = "ecad.settings.checks.apply.confirm";
pub const FILTER: &str = "ecad.settings.checks.filter";
pub const FIND: &str = "ecad.settings.checks.find";
/// The object type list's width.
const LIST_W: f32 = 240.0;
/// An object type row's height.
const ROW_H: f32 = 28.0;
/// The Shown as entry's width.
const NAME_W: f32 = 220.0;
/// The narrowest a Shown as box gets, and its share of the table's width below [`NAME_W`]: the row's other
/// columns (the field's words, the switch, the origin badge, Reset) keep their room in every language.
const NAME_MIN_W: f32 = 140.0;
const NAME_SHARE: f32 = 0.28;

/// The filter chips over the table.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    Required,
    Renamed,
    /// Fields this project changes.
    ThisProject,
}

impl Filter {
    const ALL: [Filter; 4] = [Filter::All, Filter::Required, Filter::Renamed, Filter::ThisProject];

    fn label(self) -> &'static str {
        match self {
            Filter::All => tr!("devices.renumber_dialog.all"),
            Filter::Required => tr!("settings.checks.required"),
            Filter::Renamed => tr!("settings.checks.renamed"),
            Filter::ThisProject => tr!("library.browser.this_project"),
        }
    }
}

/// One field as the screen shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub field: FieldId,
    pub row: FieldRow,
    /// The project has its own rule for it.
    pub project: bool,
    /// It always holds a value, so requiring it lists nothing.
    pub never_blank: bool,
}

/// What the screen shows, read at one ledger head.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapshot {
    pub head: u64,
    pub rows: Vec<Row>,
    /// The project's standard (the company's values), if it has one.
    pub standard: Option<String>,
    /// How many fields the project changes.
    pub project_rules: usize,
}

impl Snapshot {
    /// Required and all fields of `object`.
    pub fn count(&self, object: Object) -> (usize, usize) {
        let of = self.rows.iter().filter(|r| r.field.object() == object);
        (of.clone().filter(|r| r.row.required).count(), of.count())
    }
}

/// The screen's own state, kept while Settings is closed.
#[derive(Debug)]
pub struct ChecksView {
    pub object: Object,
    pub filter: Filter,
    pub find: String,
    pub snapshot: Option<Snapshot>,
    /// Each field's Shown as text being typed, from the snapshot it was read at.
    names: BTreeMap<FieldId, String>,
    /// Apply company defaults asked, waiting for its confirm.
    pub confirming: bool,
    pub error: Option<String>,
}

impl Default for ChecksView {
    fn default() -> Self {
        ChecksView {
            object: Object::Device,
            filter: Filter::All,
            find: String::new(),
            snapshot: None,
            names: BTreeMap::new(),
            confirming: false,
            error: None,
        }
    }
}

/// Read the table from the project.
pub fn read(t: &mut App) -> Option<Snapshot> {
    let p = t.project.clone()?;
    p.read(&mut t.cad.session, |p, _| {
        let doc = p.ledger.document();
        let own = &doc.settings().fields;
        let rows = FieldId::ALL
            .into_iter()
            .map(|f| Row { field: f, row: field_row(doc, f), project: own.contains_key(&f), never_blank: never_blank(f) })
            .collect();
        Snapshot { head: p.ledger.head(), rows, standard: doc.standard().map(|s| s.header.name.to_string()), project_rules: own.len() }
    })
    .ok()
}

fn head(t: &mut App) -> Option<u64> {
    let p = t.project.clone()?;
    p.read(&mut t.cad.session, |p, _| p.ledger.head()).ok()
}

/// The identity fields of `object`: always needed, so they have no switch.
fn identity(object: Object) -> &'static str {
    match object {
        Object::Device | Object::Cable => tr!("checks.which.field_tag"),
        Object::Part => tr!("settings.checks.identity_part"),
        Object::Item => tr!("settings.checks.identity_item"),
        Object::PanelPart => tr!("settings.checks.identity_panel_part"),
        Object::Wire => tr!("settings.checks.identity_wire"),
        Object::CableType => tr!("settings.checks.identity_cable_type"),
        Object::Strip => tr!("settings.checks.identity_strip"),
        Object::Connector => tr!("settings.checks.identity_connector"),
        Object::Plc => tr!("settings.checks.identity_plc"),
        Object::Page => tr!("settings.checks.identity_page"),
        Object::Designation => tr!("settings.checks.identity_designation"),
    }
}

/// A row's own name in the language shown, after its item where the object has more than one (`Terminal: Supplier`).
fn name_of(r: &Row) -> String {
    match r.field.item() {
        Some(item) => crate::text::item_label(&format!("{item}: {}", r.row.label)),
        // A connector's own size; "Size" elsewhere is a conductor's.
        None if r.field == FieldId::ConnectorSize && r.row.label == r.field.label() => tr!("cables.list.size").to_string(),
        None => crate::text::label(&r.row.label).to_string(),
    }
}

/// Which level a row's values come from: the project's own, else the standard's, else built in.
fn from_words(r: &Row) -> &'static str {
    let any = |w: &str| r.row.required_from == w || r.row.name_from == w;
    if r.project {
        tr!("inspector.checks_tab.project")
    } else if any("standard") {
        tr!("library.browser.standard")
    } else {
        tr!("settings.standards_list.built_in")
    }
}

/// What a control asked for.
enum Do {
    Object(Object),
    Required(FieldId, bool),
    Name(FieldId, String),
    Reset(FieldId),
    Apply,
}

/// Settings ▸ Checks.
pub fn show(t: &mut App, ui: &mut egui::Ui) {
    if !t.project_open() {
        ecad_widgets::prim::read_value(ui, crate::text::label(crate::settings::project::NO_PROJECT));
        return;
    }
    let now = head(t);
    if t.settings.checks.snapshot.as_ref().map(|s| s.head) != now
        && let Some(s) = read(t)
    {
        t.settings.checks.names =
            s.rows.iter().map(|r| (r.field, if r.row.name_from == "builtin" { String::new() } else { r.row.shown_as.clone() })).collect();
        t.settings.checks.snapshot = Some(s);
    }
    let Some(snap) = t.settings.checks.snapshot.clone() else { return };
    let writable = t.writable();
    let s = ecad_widgets::SHELL;
    let mut todo = Vec::new();
    company_strip(t, ui, &snap, writable, &mut todo);
    ui.add_space(space::L);
    let full = Rect::from_min_max(pos2(ui.max_rect().left(), ui.cursor().top()), ui.max_rect().max);
    let list = Rect::from_min_max(full.min, pos2(full.left() + LIST_W, full.bottom()));
    let table_r = Rect::from_min_max(pos2(list.right() + space::XL, full.top()), full.max);
    crate::settings::in_rect(ui, list, "settings.checks.list", |ui| {
        let current = t.settings.checks.object;
        for o in <Object as Word>::ALL.iter().copied() {
            let (n, m) = snap.count(o);
            let on = o == current;
            let (r, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW_H), egui::Sense::click());
            let label = crate::text::label(o.label());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, format!("{label}, {n}/{m}")));
            ecad_widgets::prim::author_id(&resp, &format!("ecad.settings.checks.object.{}", o.word()));
            if on {
                ui.painter().rect_filled(r, 0.0, ecad_widgets::color(s.accent_soft));
            } else if resp.hovered() {
                ui.painter().rect_filled(r, 0.0, ecad_widgets::color(s.hover));
            }
            if resp.has_focus() {
                ui.painter().rect_stroke(r, 0.0, ui.visuals().selection.stroke, egui::StrokeKind::Inside);
            }
            let colour = ecad_widgets::color(if on { s.text } else { s.text_2 });
            bar::text_at(ui, r.left() + space::M, r.center().y, label, ui_type::BODY, colour);
            bar::text_at(ui, r.right() - 44.0, r.center().y, &format!("{n}/{m}"), ui_type::SMALL, ecad_widgets::color(s.text_3));
            if resp.clicked() {
                todo.push(Do::Object(o));
            }
        }
        ui.add_space(space::S);
        ui.label(egui::RichText::new(tr!("settings.checks.count_note")).small().color(ecad_widgets::color(s.text_3)));
    });
    // A type has at most a dozen fields: the table fits its room without a list of its own.
    crate::settings::in_rect(ui, table_r, "settings.checks.table", |ui| table(t, ui, &snap, writable, &mut todo));
    for d in todo {
        act(t, d);
    }
}

/// The company defaults strip: where the company's values come from, how many fields the project
/// changes, and Apply company defaults (asked first).
fn company_strip(t: &mut App, ui: &mut egui::Ui, snap: &Snapshot, writable: bool, todo: &mut Vec<Do>) {
    let s = ecad_widgets::SHELL;
    ui.label(egui::RichText::new(tr!("settings.checks.company_defaults")).small().strong().color(ecad_widgets::color(s.text_2)));
    let n = snap.project_rules as u64;
    let line = match &snap.standard {
        Some(name) => tr!("settings.checks.standard_line", name = name.as_str(), n = n).to_string(),
        None => tr!("settings.checks.no_standard_line", n = n).to_string(),
    };
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(line).color(ecad_widgets::color(s.text)));
        ui.add_space(space::L);
        let b = ui.add_enabled(
            writable && n > 0 && !t.settings.checks.confirming,
            ecad_widgets::prim::Button::new(tr!("settings.checks.apply_company_defaults")).small(),
        );
        ecad_widgets::prim::author_id(&b, APPLY);
        if b.clicked() {
            t.settings.checks.confirming = true;
        }
    });
    if t.settings.checks.confirming {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(tr!("settings.checks.apply_confirm", n = n)).color(ecad_widgets::color(s.text)));
            let ok = ui.add_enabled(writable, ecad_widgets::prim::Button::new(tr!("settings.standards.apply")).small());
            ecad_widgets::prim::author_id(&ok, APPLY_CONFIRM);
            if ok.clicked() {
                todo.push(Do::Apply);
            }
            if ui.add(ecad_widgets::prim::Button::new(tr!("agent.undo_session.cancel")).small()).clicked() {
                t.settings.checks.confirming = false;
            }
        });
    }
}

fn table(t: &mut App, ui: &mut egui::Ui, snap: &Snapshot, writable: bool, todo: &mut Vec<Do>) {
    let s = ecad_widgets::SHELL;
    let object = t.settings.checks.object;
    // The filter chips and Find.
    ui.horizontal(|ui| {
        let labels: Vec<&str> = Filter::ALL.iter().map(|f| f.label()).collect();
        let mut i = Filter::ALL.iter().position(|f| *f == t.settings.checks.filter).unwrap_or(0);
        let r = ecad_widgets::prim::Segmented::new(&mut i, &labels).name(tr!("settings.checks.show")).show(ui);
        ecad_widgets::prim::author_id(&r.response, FILTER);
        t.settings.checks.filter = Filter::ALL[i];
        ui.add_space(space::L);
        ecad_widgets::control::TextEntry::new(&mut t.settings.checks.find, tr!("settings.checks.find"))
            .placeholder(tr!("settings.checks.find"))
            .author_id(FIND)
            .width(NAME_W)
            .show(ui);
    });
    ui.add_space(space::M);
    let find = t.settings.checks.find.trim().to_lowercase();
    let filter = t.settings.checks.filter;
    let shown: Vec<&Row> = snap
        .rows
        .iter()
        .filter(|r| r.field.object() == object)
        .filter(|r| match filter {
            Filter::All => true,
            Filter::Required => r.row.required,
            Filter::Renamed => r.row.name_from != "builtin",
            Filter::ThisProject => r.project,
        })
        .filter(|r| find.is_empty() || name_of(r).to_lowercase().contains(&find) || r.row.shown_as.to_lowercase().contains(&find))
        .collect();
    let name_w = (ui.available_width() * NAME_SHARE).clamp(NAME_MIN_W, NAME_W);
    let grid = egui::Grid::new(TABLE).num_columns(5).spacing([space::XL, space::S]).striped(false).show(ui, |ui| {
        for h in [tr!("title_blocks.inspector.field"), tr!("settings.checks.required"), tr!("settings.checks.shown_as"), tr!("cables.list.from"), ""]
        {
            ui.label(egui::RichText::new(h).small().color(ecad_widgets::color(s.text_2)));
        }
        ui.end_row();
        for r in &shown {
            let word = r.field.word();
            let label = name_of(r);
            let label = label.as_str();
            // The note sits under the field's words, so a long one in any language does not widen the row.
            ui.vertical(|ui| {
                ui.label(egui::RichText::new(label).color(ecad_widgets::color(s.text)));
                // Rating has its own row per device (No rating); a field that always holds a value lists nothing.
                let note = if r.field == FieldId::DeviceRating {
                    Some(tr!("settings.checks.rating_note"))
                } else {
                    r.never_blank.then(|| tr!("settings.checks.always_set"))
                };
                if let Some(note) = note {
                    ui.label(egui::RichText::new(note).small().color(ecad_widgets::color(s.text_3)));
                }
            });
            let name = format!("{} {}", tr!("settings.checks.required"), label);
            let sw = crate::settings::pages::switch(ui, r.row.required, writable, &name);
            ecad_widgets::prim::author_id(&sw, &format!("ecad.settings.checks.required.{word}"));
            if sw.clicked() {
                todo.push(Do::Required(r.field, !r.row.required));
            }
            let text = t.settings.checks.names.entry(r.field).or_default();
            let name = format!("{} {}", tr!("settings.checks.shown_as"), label);
            let e = ui
                .add_enabled_ui(writable, |ui| {
                    ecad_widgets::control::TextEntry::new(text, &name)
                        .placeholder(label)
                        .char_limit(40)
                        .author_id(&format!("ecad.settings.checks.name.{word}"))
                        .width(name_w)
                        .show(ui)
                })
                .inner;
            let typed = text.trim().to_string();
            let stored = if r.row.name_from == "builtin" { "" } else { r.row.shown_as.as_str() };
            if e.lost_focus() && typed != stored {
                todo.push(Do::Name(r.field, typed));
            }
            ui.label(egui::RichText::new(from_words(r)).color(ecad_widgets::color(s.text_2)));
            if r.project {
                let b = ui
                    .add_enabled(writable, ecad_widgets::prim::Button::new(tr!("inspector.reset")).small())
                    .on_hover_text(tr!("settings.checks.reset_hover"));
                ecad_widgets::prim::author_id(&b, &format!("ecad.settings.checks.reset.{word}"));
                if b.clicked() {
                    todo.push(Do::Reset(r.field));
                }
            } else {
                ui.label("");
            }
            ui.end_row();
        }
    });
    grid.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Grid, true, crate::text::label(object.label())));
    ecad_widgets::prim::author_id(&grid.response, TABLE);
    if shown.is_empty() {
        ui.label(egui::RichText::new(tr!("settings.checks.none_shown")).color(ecad_widgets::color(s.text_3)));
    }
    ui.add_space(space::L);
    ui.label(egui::RichText::new(tr!("settings.checks.identity_line", fields = identity(object))).small().color(ecad_widgets::color(s.text_3)));
    ui.label(egui::RichText::new(tr!("settings.checks.blank_note")).small().color(ecad_widgets::color(s.text_3)));
    if let Some(e) = &t.settings.checks.error {
        ui.label(egui::RichText::new(e).small().color(ecad_widgets::color(s.error)));
    }
}

fn run<C: ecad_electrical::commands::request::Request>(t: &mut App, params: C::Params) -> Option<C::Reply> {
    match t.call::<C>(params).map_err(|e| e.to_string()) {
        Ok(v) => {
            t.settings.checks.error = None;
            Some(v)
        }
        Err(e) => {
            t.settings.checks.error = Some(e.clone());
            t.cad.session.echo(e);
            None
        }
    }
}

fn act(t: &mut App, d: Do) {
    let rule = |field: FieldId| FieldruleParams { field: field.word().to_string(), ..FieldruleParams::default() };
    match d {
        Do::Object(o) => t.settings.checks.object = o,
        Do::Required(f, on) => {
            run::<Fieldrule>(t, FieldruleParams { required: Some(if on { "yes" } else { "no" }.into()), ..rule(f) });
        }
        Do::Name(f, name) => {
            run::<Fieldrule>(t, FieldruleParams { name: Some(name), ..rule(f) });
        }
        Do::Reset(f) => {
            run::<Fieldrule>(t, FieldruleParams { reset: Some(true), ..rule(f) });
        }
        Do::Apply => {
            t.settings.checks.confirming = false;
            run::<Applyfielddefaults>(t, ApplyfielddefaultsParams::default());
        }
    }
}
