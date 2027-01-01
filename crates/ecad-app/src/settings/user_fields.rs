//! Settings ▸ Your own fields: one table with a row for each user field that has a name: what it is on, the name, its kind, a
//! list's values and whether it prints ([`super::user_field_kinds`]), for this project or for the company's standard.
//!
//! - A name is written when its box is left with its text changed: one `fieldrule`, one transaction, so an agent names a field
//!   the same way. In the project a name the company gives is shown faint, and one typed over it wins.
//! - **+ Field** asks what the field is on and opens a row for the first number free there. A number that values were typed in
//!   under an earlier name is taken last, so that they don't turn up under another one.
//! - Taking a name off keeps the values. It asks first where that puts values out of sight, and a line under the table says
//!   where there are some, with the way to name the field again.
//!
//! Not here: a field's values (the object's own panel, [`ecad_electrical::user_fields`]) and the names of ECAD's own
//! fields ([`crate::settings::checks`]).
//!
//! # Update map
//! The names and counts are read again when the project's last transaction is another one.

use std::collections::BTreeMap;

use ecad_electrical::required_fields::commands::{Fieldrule, FieldruleParams};
use ecad_electrical::user_fields;
use ecad_model::UserFieldNo;
use ecad_model::naming::words::Word;
use ecad_model::objects::fields::{FieldId, FieldRules, Object};
use ecad_text_macros::tr;
use ecad_widgets::control::{TextEntry, link};
use ecad_widgets::prim::{Button, Segmented, Tone, author_id, icon_button, note};
use ecad_widgets::table::read;
use ecad_widgets::tokens::{Icon, size, space};
use eframe::egui::{self, Rect, vec2};

use super::user_field_kinds::{self as kinds, How, Of};
use crate::settings::texts::{within, write};
use crate::shell::app::App;
use crate::shell::sure::Act;

/// Stable ids (author ids): a name's box and what takes the name off, each followed by `.<field>` (`device.user_1`); the level's
/// switch; and the button that adds a field, whose choices are followed by `.<type>` (`device`).
pub const NAME: &str = "ecad.settings.user_fields.name";
pub const REMOVE: &str = "ecad.settings.user_fields.remove";
pub const LEVEL: &str = "ecad.settings.user_fields.level";
pub const ADD: &str = "ecad.settings.user_fields.add";

/// The table's pages.
pub const PAGES: &str = "ecad.settings.user_fields.pages";
/// The columns: what the field is on, its name, its kind, a list's values, whether it prints, and what takes the name off.
const COLUMNS: [f32; 6] = [190.0, 280.0, 180.0, 520.0, 90.0, 48.0];
/// The least a name and a list's values are wide.
const LEAST: f32 = 120.0;
/// The rows there is always room for.
const ROWS_MIN: f32 = 4.0;
/// Most characters of a name, as a field's display name holds.
const NAME_CHARS: usize = 40;

/// What the project says of one user field.
#[derive(Debug, Clone, Default, PartialEq)]
struct Row {
    project: String,
    standard: String,
    /// How many objects have a value in it.
    values: usize,
    more: Of,
}

impl Row {
    fn has_name(&self) -> bool {
        !self.project.is_empty() || !self.standard.is_empty()
    }

    /// The name this level gives.
    fn own(&self, at_standard: bool) -> &str {
        if at_standard { &self.standard } else { &self.project }
    }

    /// Whether the table of this level has it.
    fn listed(&self, at_standard: bool) -> bool {
        if at_standard { !self.standard.is_empty() } else { self.has_name() }
    }
}

#[derive(Debug, Clone, Default)]
struct Snapshot {
    /// The project and its last transaction.
    seen: (u64, u64),
    /// The company standard's name, when the project has one.
    standard: Option<String>,
    rows: BTreeMap<FieldId, Row>,
}

impl Snapshot {
    /// The user fields of `object`, in order.
    fn of(&self, object: Object) -> impl Iterator<Item = (FieldId, &Row)> {
        UserFieldNo::ALL.iter().filter_map(move |n| n.field(object)).filter_map(|f| Some((f, self.rows.get(&f)?)))
    }

    /// The field a new name of `object` goes to; `None` when each has one.
    fn free(&self, object: Object) -> Option<FieldId> {
        self.of(object).filter(|(_, r)| !r.has_name()).min_by_key(|(_, r)| r.values > 0).map(|(f, _)| f)
    }
}

/// The page's state.
#[derive(Debug, Default)]
pub struct UserFieldsView {
    at_standard: bool,
    snapshot: Option<Snapshot>,
    /// Each name being typed.
    names: BTreeMap<FieldId, String>,
    /// The field whose row is open and has no name yet.
    adding: Option<FieldId>,
    /// The field whose name takes the keyboard next.
    focus: Option<FieldId>,
    typing: kinds::Typing,
    error: Option<String>,
}

impl UserFieldsView {
    /// Drop what is typed.
    fn drop_typed(&mut self) {
        self.names.clear();
        self.typing.clear();
        self.adding = None;
        self.focus = None;
    }

    /// Open a row for `field`, with the cursor in its name.
    fn open(&mut self, field: FieldId) {
        self.names.remove(&field);
        self.adding = Some(field);
        self.focus = Some(field);
    }
}

fn read(doc: &ecad_model::Document, seen: (u64, u64)) -> Snapshot {
    let held = user_fields::held(doc);
    let name = |rules: Option<&FieldRules>, f: FieldId| {
        rules.and_then(|r| r.get(&f)).and_then(|r| r.name.as_ref()).map(ToString::to_string).unwrap_or_default()
    };
    let row = |f: FieldId| Row {
        project: name(Some(&doc.settings().fields), f),
        standard: name(doc.company().map(|s| &s.fields), f),
        values: held.get(&f).map_or(0, |h| h.values),
        more: Of::read(doc, f),
    };
    Snapshot {
        seen,
        standard: doc.company_library().map(|(_, l)| l.name.to_string()),
        rows: FieldId::ALL.into_iter().filter(|f| f.user_no().is_some()).map(|f| (f, row(f))).collect(),
    }
}

/// What a type of object is called here.
fn heading(object: Object) -> &'static str {
    match object {
        Object::Cable => tr!("devices.renumber_dialog.cables"),
        Object::PanelPart => tr!("panels.enclosures"),
        Object::Item => tr!("settings.user_fields.loose_items"),
        Object::Page => tr!("developer.debugger.pages"),
        Object::Connector => tr!("library.browser.connectors"),
        Object::Plc => tr!("settings.user_fields.plc"),
        Object::TerminalBlock => tr!("reports.panel.terminals"),
        Object::Wire => tr!("devices.renumber_dialog.wires"),
        Object::Designation => tr!("reports.headers.locations"),
        Object::Device => tr!("devices.panel.devices"),
        other => crate::text::label(other.label()),
    }
}

/// How wide each column is in a table `wide` wide: a narrow one takes from the names and the lists' values alike.
fn widths(wide: f32) -> [f32; 6] {
    let mut w = COLUMNS;
    let short = (COLUMNS.iter().sum::<f32>() - wide).max(0.0);
    let gives = COLUMNS[1] + COLUMNS[3];
    for i in [1, 3] {
        w[i] = (COLUMNS[i] - short * COLUMNS[i] / gives).max(LEAST);
    }
    w
}

/// What was done on the page.
enum Did {
    Rule(FieldruleParams),
    Name(FieldId, String),
    TakeOff(FieldId),
}

/// Settings ▸ Your own fields.
pub fn show(t: &mut App, ui: &mut egui::Ui) {
    if !t.project_open() {
        ecad_widgets::prim::read_value(ui, crate::text::label(crate::settings::project::NO_PROJECT));
        return;
    }
    let Some(p) = t.project.clone() else { return };
    let serial = t.seen.project_serial;
    let was = t.settings.user_fields.snapshot.as_ref().map(|s| s.seen);
    let fresh = p.read(&mut t.cad.session, |p, _| {
        let now = (serial, p.ledger.head());
        (was != Some(now)).then(|| read(p.ledger.document(), now))
    });
    let writable = t.writable();
    let view = &mut t.settings.user_fields;
    if let Ok(Some(s)) = fresh {
        view.snapshot = Some(s);
        view.drop_typed();
    }
    let Some(snap) = view.snapshot.clone() else { return };
    level(ui, view, &snap);
    let at_standard = view.at_standard && snap.standard.is_some();
    let fields: Vec<(FieldId, &Row)> =
        Object::WITH_USER_FIELDS.into_iter().flat_map(|o| snap.of(o)).filter(|(f, r)| r.listed(at_standard) || view.adding == Some(*f)).collect();
    let how = How { at_standard, has_standard: snap.standard.is_some(), writable };
    let mut did = None;
    if fields.is_empty() {
        write_line(ui, tr!("settings.user_fields.empty"), ecad_widgets::SHELL.text_2);
        ui.add_space(space::S);
    } else {
        did = table(ui, view, &fields, how);
        ui.add_space(space::M);
    }
    add(ui, view, &snap, writable);
    if !fields.is_empty() {
        ui.add_space(space::S);
        for line in [
            tr!("settings.user_fields.says_kind"),
            tr!("settings.user_fields.says_symbol"),
            tr!("settings.user_fields.says_location"),
            tr!("settings.user_fields.says_list"),
            tr!("settings.user_fields.says_parts"),
            tr!("settings.user_fields.says_page"),
        ] {
            write_line(ui, line, ecad_widgets::SHELL.text_3);
        }
    }
    if let Some(e) = &view.error {
        note(ui, e, Tone::Error);
    }
    match did {
        Some(Did::Rule(rule)) => t.write_user_field(rule, at_standard),
        Some(Did::Name(field, name)) => {
            let fresh = snap.rows.get(&field).is_some_and(|r| !r.has_name() && r.values == 0);
            t.write_user_field(named(field, name, fresh), at_standard);
        }
        Some(Did::TakeOff(field)) => take_off(t, field, snap.rows.get(&field), at_standard),
        None => {}
    }
}

/// The rule that names `field`. One that was used before and holds no value starts `fresh`: as text that does not print.
fn named(field: FieldId, name: String, fresh: bool) -> FieldruleParams {
    let inherit = || fresh.then(|| "inherit".to_string());
    FieldruleParams {
        field: field.word().to_string(),
        name: Some(name),
        kind: inherit(),
        prints: inherit().filter(|_| field.object() != Object::Page),
        ..FieldruleParams::default()
    }
}

/// Words of the page's own, on as many lines as they need.
fn write_line(ui: &mut egui::Ui, words: &str, ink: ecad_model::palette::Color) {
    ui.label(egui::RichText::new(words).small().color(ecad_widgets::color(ink)));
}

/// The level that is changed, where the project has a company's standard.
fn level(ui: &mut egui::Ui, view: &mut UserFieldsView, snap: &Snapshot) {
    let Some(name) = &snap.standard else { return };
    ui.horizontal(|ui| {
        write_line(ui, tr!("settings.style_catalogues.change_at"), ecad_widgets::SHELL.text_2);
        let standard = format!("{} ({name})", tr!("library.browser.standard"));
        let mut i = usize::from(view.at_standard);
        let levels = [tr!("library.browser.this_project"), standard.as_str()];
        let r = Segmented::new(&mut i, &levels).name(tr!("settings.style_catalogues.change_at")).show(ui);
        author_id(&r.response, LEVEL);
        if (i == 1) != view.at_standard {
            view.at_standard = i == 1;
            view.drop_typed();
        }
    });
    ui.add_space(space::M);
}

/// The table, on pages where it is longer than the window. What was done in it.
fn table(ui: &mut egui::Ui, view: &mut UserFieldsView, fields: &[(FieldId, &Row)], how: How) -> Option<Did> {
    let s = ecad_widgets::SHELL;
    let wide = ui.available_width();
    let widths = widths(wide);
    let spacing = std::mem::replace(&mut ui.spacing_mut().item_spacing.y, 0.0);
    let row_at = |ui: &mut egui::Ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(wide, size::ROW_TABLE), egui::Sense::hover());
        (rect, read::cells_of(rect, &widths).map(|c| c.shrink2(vec2(read::PAD.x, 0.0))).collect::<Vec<Rect>>())
    };
    let (head, _) = row_at(ui);
    let titles = [
        tr!("settings.user_fields.on"),
        tr!("settings.user_fields.name"),
        tr!("settings.user_fields.kind"),
        tr!("settings.user_fields.choices"),
        tr!("settings.user_fields.prints"),
        "",
    ];
    read::head(ui, head, &widths, &titles);
    // The button and the lines under the table keep their room.
    let under = 7.0 * size::ROW_TABLE;
    let room = (ui.available_height() - under).max(ROWS_MIN * size::ROW_TABLE);
    let jump = view.focus.and_then(|f| fields.iter().position(|(g, _)| *g == f));
    let mut did = None;
    ecad_widgets::paging::uneven(ui, egui::Id::unique(PAGES), &vec![size::ROW_TABLE; fields.len()], room, jump, |ui, i| {
        let Some((f, row)) = fields.get(i) else { return };
        let (rect, cell) = row_at(ui);
        read::ground(ui, rect, false);
        let [on, name, kind, choices, prints, remove] = cell.as_slice() else { return };
        let (of, own) = (heading(f.object()), row.own(how.at_standard));
        write(ui, *on, of, s.text_2);
        let text = view.names.entry(*f).or_insert_with(|| own.to_string());
        let id = format!("{NAME}.{}", f.word());
        let label = format!("{of}: {}", tr!("settings.user_fields.name"));
        let r = within(ui, *name, &id, |ui| {
            let given = if how.at_standard { "" } else { row.standard.as_str() };
            let entry = TextEntry::new(text, &label).author_id(&id).placeholder(given).char_limit(NAME_CHARS).width(name.width());
            ui.add_enabled_ui(how.writable, |ui| entry.show(ui)).inner
        });
        if view.focus == Some(*f) {
            r.request_focus();
            view.focus = None;
        }
        let typed = text.trim().to_string();
        if r.lost_focus() {
            if ecad_widgets::keys::take_escape(ui.ctx()) {
                view.names.remove(f);
                view.adding = view.adding.filter(|a| a != f);
            } else if typed != own {
                did = Some(if typed.is_empty() { Did::TakeOff(*f) } else { Did::Name(*f, typed) });
            }
        }
        // The rest of a field is said once it has its name.
        let named = row.listed(how.at_standard);
        let how = How { writable: how.writable && named, ..how };
        let called = format!("{of}: {}", if own.is_empty() { &row.standard } else { own });
        let typing = &mut view.typing;
        let rule = within(ui, *kind, "kind", |ui| kinds::kind(ui, *f, &row.more, typing, how, &called))
            .or(within(ui, *choices, "choices", |ui| kinds::choices(ui, *f, &row.more, typing, how, &called)))
            .or(within(ui, *prints, "prints", |ui| kinds::prints(ui, *f, &row.more, how, &called)));
        did = did.take().or(rule.map(Did::Rule));
        if !own.is_empty() || !named {
            let words = tr!("settings.user_fields.remove", name = called);
            let r = within(ui, *remove, "remove", |ui| ui.add_enabled_ui(how.writable || !named, |ui| icon_button(ui, Icon::Close, &words)).inner);
            author_id(&r, &format!("{REMOVE}.{}", f.word()));
            if r.clicked() {
                did = Some(Did::TakeOff(*f));
            }
        }
    });
    ui.spacing_mut().item_spacing.y = spacing;
    did
}

/// The button that adds a field, and beside it the fields that hold values and have no name.
fn add(ui: &mut egui::Ui, view: &mut UserFieldsView, snap: &Snapshot, writable: bool) {
    ui.horizontal_wrapped(|ui| {
        let button = ui.add_enabled_ui(writable, |ui| ui.add(Button::new(tr!("settings.user_fields.add")))).inner;
        author_id(&button, ADD);
        egui::Popup::menu(&button).show(|ui| {
            for object in Object::WITH_USER_FIELDS {
                let free = snap.free(object);
                let words = match free {
                    Some(_) => heading(object).to_string(),
                    None => tr!("settings.user_fields.full", on = heading(object), n = UserFieldNo::COUNT as u64).to_string(),
                };
                let r = ui.add_enabled(free.is_some(), egui::Button::new(words));
                author_id(&r, &format!("{ADD}.{}", object.word()));
                if let Some(f) = free.filter(|_| r.clicked()) {
                    view.open(f);
                    ui.close();
                }
            }
        });
        for (f, row) in Object::WITH_USER_FIELDS.into_iter().flat_map(|o| snap.of(o)) {
            if row.values == 0 || row.has_name() || view.adding == Some(f) {
                continue;
            }
            ui.add_space(space::L);
            let words = tr!("settings.user_fields.no_name", on = heading(f.object()), n = row.values as u64);
            write_line(ui, &words, ecad_widgets::SHELL.warning);
            if writable && link(ui, tr!("settings.user_fields.name_again")).clicked() {
                view.open(f);
            }
        }
    });
}

/// Take off the name this level gives `field`; it asks first where that puts values out of sight.
fn take_off(t: &mut App, field: FieldId, row: Option<&Row>, at_standard: bool) {
    let view = &mut t.settings.user_fields;
    view.names.remove(&field);
    let Some(row) = row.filter(|r| !r.own(at_standard).is_empty()) else {
        view.adding = view.adding.filter(|a| *a != field);
        return;
    };
    let stays = !row.own(!at_standard).is_empty();
    if row.values == 0 || stays {
        t.unname_user_field(field, at_standard);
        return;
    }
    let name = format!("{}: {}", heading(field.object()), row.own(at_standard));
    let lines = vec![tr!("settings.user_fields.in_use", n = row.values as u64, name = name), tr!("panels.delete.undo").to_string()];
    t.ask_with(lines, Act::UnnameField { field, at_standard });
}

/// Write the names typed in boxes that go away before they were left: another page is opened, or Settings is closed.
pub(super) fn leave(t: &mut App) {
    let view = &mut t.settings.user_fields;
    let names = std::mem::take(&mut view.names);
    view.drop_typed();
    let Some(snap) = view.snapshot.take().filter(|s| s.seen.0 == t.seen.project_serial) else { return };
    let at_standard = view.at_standard && snap.standard.is_some();
    if !t.project_open() || !t.writable() {
        return;
    }
    for (field, name) in names {
        let Some(row) = snap.rows.get(&field) else { continue };
        let name = name.trim();
        if !name.is_empty() && name != row.own(at_standard) {
            t.write_user_field(named(field, name.to_string(), !row.has_name() && row.values == 0), at_standard);
        }
    }
}

impl App {
    /// Write a rule of a user field at the level the page shows. A refusal is said on the page and keeps what was typed.
    fn write_user_field(&mut self, rule: FieldruleParams, at_standard: bool) {
        let asked = self.call::<Fieldrule>(FieldruleParams { level: at_standard.then(|| "standard".to_string()), ..rule });
        self.settings.user_fields.error = asked.err().map(|e| e.to_string());
    }

    /// Take off the name a level gives user field `field`. Its values stay.
    pub(crate) fn unname_user_field(&mut self, field: FieldId, at_standard: bool) {
        self.write_user_field(named(field, String::new(), false), at_standard);
    }
}
