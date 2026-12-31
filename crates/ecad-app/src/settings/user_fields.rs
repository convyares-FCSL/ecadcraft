//! Settings ▸ Your own fields: a small table per type of object that has them ([`Object::WITH_USER_FIELDS`]) with the names of its
//! user fields, and under each its kind and whether it prints ([`super::user_field_kinds`]), for this project or for the
//! company's standard.
//!
//! - A name is written when its entry is left with its text changed: one `fieldrule`, one transaction, so an agent names
//!   a field the same way. A blank entry has no name at that level; in the project it takes the company's, shown faint.
//! - Under each entry: how many objects have a value there, said in the warning colour where the field has no name and
//!   so nobody sees them.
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
use ecad_model::objects::fields::{FieldId, Object};
use ecad_text_macros::tr;
use ecad_widgets::tokens::space;
use eframe::egui;

use crate::shell::app::App;

/// Stable ids (author ids): a name's entry, followed by `.<field>` (`device.user_1`), and the level's switch.
pub const NAME: &str = "ecad.settings.user_fields.name";
pub const LEVEL: &str = "ecad.settings.user_fields.level";

/// The most a name's entry is wide, and the least.
const NAME_W: (f32, f32) = (90.0, 170.0);
/// Most characters of a name, as a field's display name holds.
const NAME_CHARS: usize = 40;

/// What the project says of one user field.
#[derive(Debug, Clone, Default, PartialEq)]
struct Row {
    project: String,
    standard: String,
    /// How many objects have a value in it.
    values: usize,
    more: super::user_field_kinds::Of,
}

#[derive(Debug, Clone, Default)]
struct Snapshot {
    head: u64,
    /// The company standard's name, when the project has one.
    standard: Option<String>,
    rows: BTreeMap<FieldId, Row>,
}

/// The page's state.
#[derive(Debug, Default)]
pub struct UserFieldsView {
    at_standard: bool,
    snapshot: Option<Snapshot>,
    /// Each name being typed.
    names: BTreeMap<FieldId, String>,
    typing: super::user_field_kinds::Typing,
    error: Option<String>,
}

fn read(doc: &ecad_model::Document, head: u64) -> Snapshot {
    let held = user_fields::held(doc);
    let name = |rules: Option<&ecad_model::objects::fields::FieldRules>, f: FieldId| {
        rules.and_then(|r| r.get(&f)).and_then(|r| r.name.as_ref()).map(ToString::to_string).unwrap_or_default()
    };
    let row = |f: FieldId| {
        let held = held.get(&f).copied().unwrap_or_default();
        Row {
            project: name(Some(&doc.settings().fields), f),
            standard: name(doc.standard().map(|s| &s.fields), f),
            values: held.values,
            more: super::user_field_kinds::Of::read(doc, f, held.misfits),
        }
    };
    Snapshot {
        head,
        standard: doc.standard().map(|s| s.header.name.to_string()),
        rows: FieldId::ALL.into_iter().filter(|f| f.user_no().is_some()).map(|f| (f, row(f))).collect(),
    }
}

/// A type's heading.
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

/// Settings ▸ Your own fields.
pub fn show(t: &mut App, ui: &mut egui::Ui) {
    if !t.project_open() {
        ecad_widgets::prim::read_value(ui, crate::text::label(crate::settings::project::NO_PROJECT));
        return;
    }
    let Some(p) = t.project.clone() else { return };
    let was = t.settings.user_fields.snapshot.as_ref().map(|s| s.head);
    let fresh = p.read(&mut t.cad.session, |p, _| {
        let head = p.ledger.head();
        (was != Some(head)).then(|| read(p.ledger.document(), head))
    });
    let view = &mut t.settings.user_fields;
    if let Ok(Some(s)) = fresh {
        view.snapshot = Some(s);
        view.names.clear();
        view.typing.clear();
    }
    let writable = t.writable();
    let view = &mut t.settings.user_fields;
    let Some(snap) = view.snapshot.clone() else { return };
    let s = ecad_widgets::SHELL;
    if let Some(name) = &snap.standard {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(tr!("settings.style_catalogues.change_at")).small().color(ecad_widgets::color(s.text_2)));
            let standard = format!("{} ({name})", tr!("library.browser.standard"));
            let mut i = usize::from(view.at_standard);
            let levels = [tr!("library.browser.this_project"), standard.as_str()];
            let r = ecad_widgets::prim::Segmented::new(&mut i, &levels).name(tr!("settings.style_catalogues.change_at")).show(ui);
            ecad_widgets::prim::author_id(&r.response, LEVEL);
            if (i == 1) != view.at_standard {
                view.at_standard = i == 1;
                view.names.clear();
                view.typing.clear();
            }
        });
    }
    let at_standard = view.at_standard && snap.standard.is_some();
    ui.label(egui::RichText::new(tr!("settings.user_fields.note")).small().color(ecad_widgets::color(s.text_3)));
    ui.label(egui::RichText::new(tr!("settings.user_fields.what_kind_and_prints_do")).small().color(ecad_widgets::color(s.text_3)));
    ui.add_space(space::M);
    let (mut named, mut ruled) = (None, None);
    let how = super::user_field_kinds::Shown { at_standard, has_standard: snap.standard.is_some(), writable, width: NAME_W.0 };
    for object in Object::WITH_USER_FIELDS {
        crate::settings::card(
            ui,
            heading(object),
            |_| {},
            |ui| {
                let across = UserFieldNo::COUNT;
                let gaps = (across - 1) as f32 * space::M;
                let w = ((ui.available_width() - gaps) / across as f32).clamp(NAME_W.0, NAME_W.1);
                egui::Grid::new(("ecad.settings.user_fields", object.word())).num_columns(across).spacing([space::M, space::XS]).show(ui, |ui| {
                    let fields: Vec<(&UserFieldNo, FieldId)> = UserFieldNo::ALL.iter().filter_map(|n| Some((n, n.field(object)?))).collect();
                    for (n, _) in &fields {
                        ui.label(egui::RichText::new(tr!("settings.user_fields.field_n", n = n.word())).small().color(ecad_widgets::color(s.text_2)));
                    }
                    ui.end_row();
                    for (n, f) in &fields {
                        let Some(row) = snap.rows.get(f) else { continue };
                        let stored = if at_standard { &row.standard } else { &row.project };
                        let text = view.names.entry(*f).or_insert_with(|| stored.clone());
                        let label = format!("{}: {}", heading(object), tr!("settings.user_fields.field_n", n = n.word()));
                        let e = ui
                            .add_enabled_ui(writable, |ui| {
                                ecad_widgets::control::TextEntry::new(text, &label)
                                    .placeholder(if at_standard { "" } else { &row.standard })
                                    .char_limit(NAME_CHARS)
                                    .author_id(&format!("{NAME}.{}", f.word()))
                                    .width(w)
                                    .show(ui)
                            })
                            .inner;
                        if e.lost_focus() && text.trim() != stored.as_str() {
                            named = Some((*f, text.trim().to_string()));
                        }
                    }
                    ui.end_row();
                    let all: Vec<_> = fields.iter().filter_map(|(_, f)| Some((*f, &snap.rows.get(f)?.more))).collect();
                    let called = |f: FieldId| {
                        format!("{}: {}", heading(object), tr!("settings.user_fields.field_n", n = f.user_no().map_or("", |n| n.word())))
                    };
                    let how = super::user_field_kinds::Shown { width: w, ..how };
                    ruled = super::user_field_kinds::rows(ui, &all, &mut view.typing, how, called).or(ruled.take());
                    for (_, f) in &fields {
                        let row = snap.rows.get(f).cloned().unwrap_or_default();
                        let hidden = row.project.is_empty() && row.standard.is_empty();
                        let (words, ink) = match (row.values as u64, hidden) {
                            (0, _) => (String::new(), s.text_3),
                            (n, true) => (tr!("settings.user_fields.hidden", n = n).to_string(), s.warning),
                            (_, false) if row.more.misfits > 0 => {
                                (tr!("settings.user_fields.do_not_fit", n = row.more.misfits as u64).to_string(), s.warning)
                            }
                            (n, false) => (tr!("settings.user_fields.filled", n = n).to_string(), s.text_3),
                        };
                        ui.label(egui::RichText::new(words).small().color(ecad_widgets::color(ink)));
                    }
                    ui.end_row();
                });
            },
        );
        ui.add_space(space::M);
    }
    if let Some(e) = &view.error {
        ui.label(egui::RichText::new(e).small().color(ecad_widgets::color(s.error)));
    }
    let named = named.map(|(field, name)| FieldruleParams { field: field.word().to_string(), name: Some(name), ..FieldruleParams::default() });
    // A name left by picking a kind is written first; the kind is there to pick again.
    if let Some(rule) = named.or(ruled) {
        let asked = t.call::<Fieldrule>(FieldruleParams { level: at_standard.then(|| "standard".to_string()), ..rule });
        // A refusal keeps what was typed; a name written is read again with the project.
        t.settings.user_fields.error = asked.err().map(|e| e.to_string());
    }
}
