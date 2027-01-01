//! Settings ▸ Checks: which checks run, which fields a complete object needs and the names fields are shown by. On the
//! left the groups of checks (each with how many are on), then the object types (each with how many of its fields are
//! required). On the right, for a group, its checks (On | Check | Severity | From | reset) at the level chosen, the
//! project or its standard; for a type, its field table (Field | Required | Shown as | From | reset), filter chips over
//! it, the type's identity fields under it, and the company defaults strip at the top. The checks and their groups are
//! read from [`CheckKind::ALL`]: a new one is here by itself.
//!
//! Every control runs a command ([`Checkrule`], [`Fieldrule`], [`Applyfielddefaults`], [`Requirenofields`]): one transaction, one `u`. Read
//! only (a revision open, writes off, an agent writing) disables every control.
//!
//! # Update map
//! The table is read from the project into [`Snapshot`] on first show and again only when the ledger's
//! head moves; nothing is read per frame beyond the head.

use std::collections::BTreeMap;

use ecad_electrical::checks::commands::{Checkrule, CheckruleParams};
use ecad_electrical::required_fields::blanks::never_blank;
use ecad_electrical::required_fields::commands::{
    Applyfielddefaults, ApplyfielddefaultsParams, FieldRow, Fieldrule, FieldruleParams, Requirenofields, RequirenofieldsParams, row as field_row,
};
use ecad_model::Word;
use ecad_model::objects::checks::{CheckGroup, CheckKind, CheckSwitches, check_on};
use ecad_model::objects::fields::{FieldId, Object, RuleSource};
use ecad_text_macros::tr;
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui::{self, Rect, pos2};

use crate::settings::search::Row as Go;
use crate::shell::app::App;
use crate::shell::bar;

/// Stable ids (author ids) that tests and the control channel find controls by.
pub const TABLE: &str = "ecad.settings.checks.table";
pub const APPLY: &str = "ecad.settings.checks.apply";
pub const APPLY_CONFIRM: &str = "ecad.settings.checks.apply.confirm";
/// Require none: every field's switch off.
pub const NONE: &str = "ecad.settings.checks.none";
/// Help on the required fields' check.
pub const HELP: &str = "ecad.settings.checks.help";
pub const FILTER: &str = "ecad.settings.checks.filter";
pub const FIND: &str = "ecad.settings.checks.find";
/// The checks' table of the group picked.
pub const CHECKS: &str = "ecad.settings.checks.on.table";
/// Whether the switches change the project or its standard.
pub const LEVEL: &str = "ecad.settings.checks.level";
/// The left list's width.
const LIST_W: f32 = 300.0;
/// The left list, for the page it shows.
const LIST: &str = "ecad.settings.checks.list";
/// The switches' column.
const SWITCH_W: f32 = 56.0;
/// An object type row's height.
const ROW_H: f32 = 26.0;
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
    /// The checks each level turns on or off.
    pub project_checks: CheckSwitches,
    pub standard_checks: Option<CheckSwitches>,
}

/// What is picked on the left: a group of checks or an object type's fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picked {
    Checks(CheckGroup),
    Fields(Object),
}

impl Snapshot {
    /// Whether `check` is on and which level said so: as the project resolves it, or as the standard does on its own.
    fn check(&self, check: CheckKind, at_standard: bool) -> (bool, RuleSource) {
        let none = CheckSwitches::new();
        check_on(self.standard_checks.as_ref(), if at_standard { &none } else { &self.project_checks }, check)
    }

    /// The checks of `group` on in the project, and all of them.
    pub fn checks_on(&self, group: CheckGroup) -> (usize, usize) {
        let of = CheckKind::ALL.iter().filter(|k| k.group() == group);
        (of.clone().filter(|k| self.check(**k, false).0).count(), of.count())
    }

    /// Required and all fields of `object`.
    pub fn count(&self, object: Object) -> (usize, usize) {
        let of = self.rows.iter().filter(|r| r.field.object() == object);
        (of.clone().filter(|r| r.row.required).count(), of.count())
    }
}

/// The screen's own state, kept while Settings is closed.
#[derive(Debug)]
pub struct ChecksView {
    pub picked: Picked,
    /// The switches change the standard, not the project.
    pub at_standard: bool,
    pub filter: Filter,
    pub find: String,
    pub snapshot: Option<Snapshot>,
    /// Each field's Shown as text being typed, from the snapshot it was read at.
    names: BTreeMap<FieldId, String>,
    /// The row to turn to, its switch under the keyboard: what the search of Settings found.
    go: Option<Go>,
    /// Apply company defaults asked, waiting for its confirm.
    pub confirming: bool,
    pub error: Option<String>,
}

impl Default for ChecksView {
    fn default() -> Self {
        ChecksView {
            picked: Picked::Checks(CheckGroup::Faults),
            at_standard: false,
            filter: Filter::All,
            find: String::new(),
            snapshot: None,
            names: BTreeMap::new(),
            go: None,
            confirming: false,
            error: None,
        }
    }
}

impl ChecksView {
    /// Show `row`, with nothing filtered out.
    pub(crate) fn go_to(&mut self, row: Go) {
        self.picked = match row {
            Go::Check(k) => Picked::Checks(k.group()),
            Go::Field(f) => Picked::Fields(f.object()),
            Go::Key(_) => return,
        };
        (self.filter, self.at_standard, self.go) = (Filter::All, false, Some(row));
        self.find.clear();
    }
}

/// Read the table from the project.
pub fn read(t: &mut App) -> Option<Snapshot> {
    let p = t.project.clone()?;
    p.read(&mut t.cad.session, |p, _| {
        let doc = p.ledger.document();
        let own = &doc.settings().fields;
        // A user field is never required; its name is set in Settings ▸ Your own fields.
        let rows = FieldId::ALL
            .into_iter()
            .filter(|f| f.user_no().is_none())
            .map(|f| Row { field: f, row: field_row(doc, f), project: own.contains_key(&f), never_blank: never_blank(f) })
            .collect();
        Snapshot {
            head: p.ledger.head(),
            rows,
            standard: doc.company_library().map(|(_, l)| l.name.to_string()),
            project_rules: own.keys().filter(|f| f.user_no().is_none()).count(),
            project_checks: doc.settings().checks.clone(),
            standard_checks: doc.company().map(|s| s.checks.clone()),
        }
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
        // A terminal has no field that a rule can require: its strip has them.
        Object::Strip | Object::TerminalBlock => tr!("settings.checks.identity_strip"),
        Object::Connector => tr!("settings.checks.identity_connector"),
        Object::Plc => tr!("settings.checks.identity_plc"),
        Object::Page => tr!("settings.checks.identity_page"),
        Object::Designation => tr!("settings.checks.identity_designation"),
        Object::Project => tr!("settings.checks.identity_project"),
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

/// The name of `field` where it stands among others: `Cable: Length`.
pub(crate) fn field_words(field: FieldId) -> String {
    let of = field.item().unwrap_or(field.object().label());
    format!("{}: {}", crate::text::label(of), crate::text::label(field.label()))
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
    Pick(Picked),
    AtStandard(bool),
    /// A check on, off, or as the level below says.
    Check(CheckKind, Option<bool>),
    Required(FieldId, bool),
    Name(FieldId, String),
    Reset(FieldId),
    Apply,
    /// No field required.
    RequireNone,
    Help,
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
    if let Picked::Fields(_) = t.settings.checks.picked {
        company_strip(t, ui, &snap, writable, &mut todo);
        ui.add_space(space::L);
    }
    let full = Rect::from_min_max(pos2(ui.max_rect().left(), ui.cursor().top()), ui.max_rect().max);
    let list = Rect::from_min_max(full.min, pos2(full.left() + LIST_W, full.bottom() - ROW_H));
    let table_r = Rect::from_min_max(pos2(list.right() + space::XL, full.top()), pos2(full.right(), list.bottom()));
    // The note keeps its line under the list, whatever page of it shows, and may be longer than the list is wide.
    let note = Rect::from_min_max(pos2(full.left(), full.bottom() - ROW_H), full.max);
    crate::settings::in_rect(ui, note, "settings.checks.note", |ui| {
        ui.label(egui::RichText::new(tr!("settings.checks.count_note")).small().color(ecad_widgets::color(s.text_3)));
    });
    crate::settings::in_rect(ui, list, "settings.checks.list", |ui| {
        let mut lines = vec![Line::Heading(tr!("settings.checks.which_checks"))];
        lines.extend(CheckGroup::ALL.into_iter().map(|g| Line::Pick(Picked::Checks(g))));
        lines.push(Line::Heading(tr!("settings.checks.required_fields")));
        lines.extend(<Object as Word>::ALL.iter().map(|o| Line::Pick(Picked::Fields(*o))));
        let picked = t.settings.checks.picked;
        crate::settings::in_rect(ui, ui.max_rect(), "settings.checks.rows", |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ecad_widgets::paging::list(ui, egui::Id::unique(LIST), lines.len(), ROW_H, None, |ui, i| match lines.get(i) {
                Some(Line::Heading(words)) => list_heading(ui, words),
                Some(Line::Pick(p)) => list_row(ui, picked, *p, &snap, &mut todo),
                None => {}
            });
        });
    });
    // A type has at most a dozen fields: the table fits its room without a list of its own.
    crate::settings::in_rect(ui, table_r, "settings.checks.table", |ui| match t.settings.checks.picked {
        Picked::Checks(g) => checks_table(t, ui, &snap, g, writable, &mut todo),
        Picked::Fields(o) => table(t, ui, &snap, o, writable, &mut todo),
    });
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
        let any = snap.rows.iter().any(|r| r.row.required);
        let none = ui
            .add_enabled(writable && any, ecad_widgets::prim::Button::new(tr!("settings.checks.require_none")).small())
            .on_hover_text(tr!("settings.checks.require_none_hover"));
        ecad_widgets::prim::author_id(&none, NONE);
        if none.clicked() {
            todo.push(Do::RequireNone);
        }
        let help = ui.add(ecad_widgets::prim::Button::new("?").small()).on_hover_text(tr!("checks.list.help_on_this_check"));
        help.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tr!("checks.list.help_on_this_check")));
        ecad_widgets::prim::author_id(&help, HELP);
        if help.clicked() {
            todo.push(Do::Help);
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

/// A line of the left list.
enum Line {
    Heading(&'static str),
    Pick(Picked),
}

/// A heading in the left list, at the foot of its row.
fn list_heading(ui: &mut egui::Ui, words: &str) {
    ui.add_space(space::S);
    ui.label(egui::RichText::new(words).small().strong().color(ecad_widgets::color(ecad_widgets::SHELL.text_2)));
}

/// A row of the left list: what it picks, and `n/m` at its end.
fn list_row(ui: &mut egui::Ui, current: Picked, is: Picked, snap: &Snapshot, todo: &mut Vec<Do>) {
    let (label, (n, m), id) = match is {
        Picked::Checks(g) => (g.label(), snap.checks_on(g), format!("group.{}", CheckGroup::ALL.iter().position(|x| *x == g).unwrap_or_default())),
        Picked::Fields(o) => (o.label(), snap.count(o), format!("object.{}", o.word())),
    };
    let label = crate::text::label(label);
    let s = ecad_widgets::SHELL;
    let on = is == current;
    let (r, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ROW_H), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, format!("{label}, {n}/{m}")));
    ecad_widgets::prim::author_id(&resp, &format!("ecad.settings.checks.{id}"));
    if on {
        ecad_widgets::prim::picked(ui.painter(), r, 0.0);
    } else if resp.hovered() {
        ui.painter().rect_filled(r, 0.0, ecad_widgets::color(s.hover));
    }
    if resp.has_focus() {
        ui.painter().rect_stroke(r, 0.0, ui.visuals().selection.stroke, egui::StrokeKind::Inside);
    }
    let colour = ecad_widgets::color(if on { s.text } else { s.text_2 });
    bar::text_at(ui, r.left() + space::M, r.center().y, label, ui_type::BODY, colour);
    bar::text_at(ui, r.right() - 44.0, r.center().y, &format!("{n}/{m}"), ui_type::BODY, ecad_widgets::color(s.text_3));
    if resp.clicked() {
        todo.push(Do::Pick(is));
    }
}

/// The words of a level a check's state comes from.
fn source_words(from: RuleSource) -> &'static str {
    match from {
        RuleSource::Project => tr!("inspector.checks_tab.project"),
        RuleSource::Standard => tr!("library.browser.standard"),
        RuleSource::Builtin => tr!("settings.standards_list.built_in"),
    }
}

/// The checks of `group`, or of every group while Find holds words: each with its switch at the level chosen.
fn checks_table(t: &mut App, ui: &mut egui::Ui, snap: &Snapshot, group: CheckGroup, writable: bool, todo: &mut Vec<Do>) {
    let s = ecad_widgets::SHELL;
    let at_standard = t.settings.checks.at_standard && snap.standard.is_some();
    ui.horizontal(|ui| {
        if let Some(name) = &snap.standard {
            ui.label(egui::RichText::new(tr!("settings.style_catalogues.change_at")).small().color(ecad_widgets::color(s.text_2)));
            let standard = format!("{} ({name})", tr!("library.browser.standard"));
            let mut i = usize::from(at_standard);
            let levels = [tr!("library.browser.this_project"), standard.as_str()];
            let r = ecad_widgets::prim::Segmented::new(&mut i, &levels).name(tr!("settings.style_catalogues.change_at")).show(ui);
            ecad_widgets::prim::author_id(&r.response, LEVEL);
            if (i == 1) != at_standard {
                todo.push(Do::AtStandard(i == 1));
            }
            ui.add_space(space::L);
        }
        ecad_widgets::control::TextEntry::new(&mut t.settings.checks.find, tr!("settings.checks.find_check"))
            .placeholder(tr!("settings.checks.find_check"))
            .author_id(FIND)
            .width(NAME_W)
            .show(ui);
    });
    ui.add_space(space::M);
    let find = t.settings.checks.find.trim().to_lowercase();
    let shown = |k: &CheckKind| if find.is_empty() { k.group() == group } else { crate::checks::kind_words(*k).to_lowercase().contains(&find) };
    let checks: Vec<(CheckKind, String)> = CheckKind::ALL.iter().filter(|k| shown(k)).map(|k| (*k, crate::checks::kind_words(*k))).collect();
    ui.label(egui::RichText::new(tr!("settings.checks.off_note")).small().color(ecad_widgets::color(s.text_3)));
    if let Some(e) = &t.settings.checks.error {
        ui.label(egui::RichText::new(e).small().color(ecad_widgets::color(s.error)));
    }
    ui.add_space(space::M);
    if checks.is_empty() {
        ui.label(egui::RichText::new(tr!("settings.checks.no_check_shown")).color(ecad_widgets::color(s.text_3)));
        return;
    }
    // Each column as wide as its widest words, so a name is never cut or broken.
    let widest = |ui: &egui::Ui, words: &mut dyn Iterator<Item = &str>| {
        let font = bar::font(ui, ui_type::BODY);
        words.map(|w| ui.painter().layout_no_wrap(w.to_string(), font.clone(), egui::Color32::PLACEHOLDER).size().x).fold(0.0, f32::max) + space::XL
    };
    let severities = [tr!("checks.list.error"), tr!("checks.list.warning"), tr!("checks.list.note"), tr!("checks.list.severity")];
    let levels = [source_words(RuleSource::Builtin), source_words(RuleSource::Standard), source_words(RuleSource::Project), tr!("cables.list.from")];
    let widths = Widths {
        on: SWITCH_W,
        name: widest(ui, &mut checks.iter().map(|(_, l)| l.as_str()).chain([tr!("settings.checks.check")])),
        severity: widest(ui, &mut severities.into_iter()),
        from: widest(ui, &mut levels.into_iter()),
    };
    let heads = [
        (tr!("settings.checks.on"), widths.on),
        (tr!("settings.checks.check"), widths.name),
        (tr!("checks.list.severity"), widths.severity),
        (tr!("cables.list.from"), widths.from),
    ];
    let grid = ui.scope(|ui| {
        ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
        ui.horizontal(|ui| {
            for (h, w) in heads {
                cell(ui, w, |ui| ui.label(egui::RichText::new(h).small().color(ecad_widgets::color(s.text_2))));
            }
        });
        // A list of its own for each group, so another group opens at its first page.
        let id = egui::Id::unique((CHECKS, crate::text::label(group.label()), find.is_empty()));
        let go = t.settings.checks.go;
        let jump = go.and_then(|go| checks.iter().position(|(k, _)| Go::Check(*k) == go));
        ecad_widgets::paging::list(ui, id, checks.len(), ROW_H, jump, |ui, i| {
            if let Some((k, label)) = checks.get(i) {
                let sw = ui.horizontal(|ui| check_row(ui, snap, (*k, label), &widths, at_standard, writable, todo)).inner;
                if go == Some(Go::Check(*k)) {
                    sw.request_focus();
                    t.settings.checks.go = None;
                }
            }
        });
    });
    grid.response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Grid, true, crate::text::label(group.label())));
    ecad_widgets::prim::author_id(&grid.response, CHECKS);
}

/// The widths of the checks' columns.
struct Widths {
    on: f32,
    name: f32,
    severity: f32,
    from: f32,
}

/// A cell `w` wide and a row high, its content in the middle of the height.
fn cell<R>(ui: &mut egui::Ui, w: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.allocate_ui_with_layout(egui::vec2(w, ROW_H), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_width(w);
        add(ui)
    })
    .inner
}

/// One check's row: its switch, its words, how serious it is, which level says so, and Reset where that level is the
/// one being changed.
fn check_row(
    ui: &mut egui::Ui, snap: &Snapshot, (k, label): (CheckKind, &str), w: &Widths, at_standard: bool, writable: bool, todo: &mut Vec<Do>,
) -> egui::Response {
    use ecad_electrical::checks::Severity;
    let s = ecad_widgets::SHELL;
    let (on, from) = snap.check(k, at_standard);
    let sw = cell(ui, w.on, |ui| crate::settings::pages::switch(ui, on, writable, label));
    ecad_widgets::prim::author_id(&sw, &format!("ecad.settings.checks.on.{}", k.name()));
    if sw.clicked() {
        todo.push(Do::Check(k, Some(!on)));
    }
    let severity = match k.severity() {
        Severity::Error => tr!("checks.list.error"),
        Severity::Warning => tr!("checks.list.warning"),
        Severity::Note => tr!("checks.list.note"),
    };
    for (text, w, colour) in
        [(label, w.name, if on { s.text } else { s.text_3 }), (severity, w.severity, s.text_2), (source_words(from), w.from, s.text_2)]
    {
        cell(ui, w, |ui| ui.label(egui::RichText::new(text).color(ecad_widgets::color(colour))));
    }
    if from == (if at_standard { RuleSource::Standard } else { RuleSource::Project }) {
        let b = ui.add_enabled(writable, ecad_widgets::prim::Button::new(tr!("inspector.reset")).small());
        ecad_widgets::prim::author_id(&b, &format!("ecad.settings.checks.on.reset.{}", k.name()));
        if b.clicked() {
            todo.push(Do::Check(k, None));
        }
        ui.add_space(space::L);
    }
    // The standard's switch does nothing here while the project has its own.
    if at_standard && let Some(own) = snap.project_checks.get(&k) {
        let state = if *own { tr!("settings.checks.on") } else { tr!("settings.checks.off") };
        ui.label(egui::RichText::new(tr!("settings.checks.project_over", state = state)).small().color(ecad_widgets::color(s.text_3)));
    }
    sw
}

fn table(t: &mut App, ui: &mut egui::Ui, snap: &Snapshot, object: Object, writable: bool, todo: &mut Vec<Do>) {
    let s = ecad_widgets::SHELL;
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
    let grid = egui::Grid::new(TABLE).num_columns(6).min_col_width(0.0).spacing([space::XL, space::S]).striped(false).show(ui, |ui| {
        for h in
            [tr!("title_blocks.inspector.field"), tr!("settings.checks.required"), tr!("settings.checks.shown_as"), tr!("cables.list.from"), "", ""]
        {
            ui.label(egui::RichText::new(h).small().color(ecad_widgets::color(s.text_2)));
        }
        ui.end_row();
        for r in &shown {
            let word = r.field.word();
            let label = name_of(r);
            let label = label.as_str();
            // The name, its switch, its box and where it comes from stand on one line; a note ends it.
            ui.add(egui::Label::new(egui::RichText::new(label).color(ecad_widgets::color(s.text))).extend());
            let name = format!("{} {}", tr!("settings.checks.required"), label);
            let sw = crate::settings::pages::switch(ui, r.row.required, writable, &name);
            ecad_widgets::prim::author_id(&sw, &format!("ecad.settings.checks.required.{word}"));
            if t.settings.checks.go == Some(Go::Field(r.field)) {
                sw.request_focus();
                sw.scroll_to_me(None);
                t.settings.checks.go = None;
            }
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
            // Rating has its own row per device (No rating); a field that always holds a value lists nothing.
            let note = if r.field == FieldId::DeviceRating {
                Some(tr!("settings.checks.rating_note"))
            } else {
                r.never_blank.then(|| tr!("settings.checks.always_set"))
            };
            ui.label(egui::RichText::new(note.unwrap_or_default()).small().color(ecad_widgets::color(s.text_3)));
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
        Do::Pick(p) => t.settings.checks.picked = p,
        Do::AtStandard(on) => t.settings.checks.at_standard = on,
        Do::Check(k, on) => {
            let on = match on {
                Some(true) => "yes",
                Some(false) => "no",
                None => "inherit",
            };
            let level = t.settings.checks.at_standard.then(|| "standard".to_string());
            run::<Checkrule>(t, CheckruleParams { check: k.name().to_string(), on: on.to_string(), level });
        }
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
        Do::RequireNone => {
            run::<Requirenofields>(t, RequirenofieldsParams::default());
        }
        Do::Help => t.open_help_on(CheckKind::RequiredBlank),
    }
}
