//! The connector types saved in the project, wherever they are picked or made: the list the default type is picked from, and
//! **Save as type**, which the connector builder and a connector's Properties share. They are renamed and deleted in the table
//! of connector types ([`crate::settings::standards::catalogue`]).
//!
//! A saved type is a pattern a new connector is filled in from. A connector holds a copy, so nothing here changes one already
//! drawn, and the name box says so.
//!
//! **Update map.** [`read`] runs when a page of settings or the defaults list is first shown after a change; what is being typed
//! is in [`SaveAs`].

use ecad_electrical::connectors::{FamilyRules, families, saved};
use ecad_model::Document;
use ecad_model::objects::devices::ConnectorFamily;
use ecad_text_macros::tr;
use ecad_widgets::control::{self, Select, TextEntry};
use ecad_widgets::prim::{self, author_id};
use ecad_widgets::tokens::space;
use eframe::egui;

/// The width of the box a type is named in.
const VALUE_W: f32 = 200.0;

/// A saved type, as it is picked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnType {
    /// Its id, as the default type is stored.
    pub id: String,
    pub name: String,
}

/// The project's saved types, by name.
pub(crate) fn read(doc: &Document) -> Vec<OwnType> {
    saved::list(doc).into_iter().map(|(id, name)| OwnType { id: id.text(), name }).collect()
}

/// The list a connector type is picked from: the project's own, the listed ones, then **Custom** and its name, typed in the box
/// `naming` holds. Returns the type picked, as it is stored.
pub(crate) fn pick(
    ui: &mut egui::Ui, id: &str, name: &str, width: f32, own: &[OwnType], current: &str, naming: &mut Option<String>,
) -> (egui::Response, Option<String>) {
    let listed = families::families();
    let typed = families::read(current).ok().filter(|f| matches!(f, ConnectorFamily::Custom(_)));
    let custom = typed.as_ref().map(|f| f.name());
    let mut stored: Vec<String> = own.iter().map(|t| t.id.clone()).chain(listed.iter().map(|f| f.row.key.clone())).collect();
    let mut shown: Vec<&str> = own.iter().map(|t| t.name.as_str()).chain(listed.iter().map(|f| crate::text::label(&f.name))).collect();
    if let Some(name) = custom {
        stored.push(current.to_string());
        shown.push(name);
    }
    let other = shown.len();
    shown.push(tr!("settings.connector_types.custom_name"));
    let mut at = if naming.is_some() { other } else { stored.iter().position(|w| w.eq_ignore_ascii_case(current)).unwrap_or(usize::MAX) };
    let mut out = None;
    let r = ui.vertical(|ui| {
        let r = Select::new(&mut at, &shown, name).author_id(id).width(width).show(ui);
        if r.changed() {
            *naming = (at == other).then(String::new);
            out = stored.get(at).cloned();
        }
        if let Some(text) = naming {
            let label = tr!("connectors.builder.type_name");
            let typed = TextEntry::new(text, label).author_id(&format!("{id}.name")).placeholder(label).width(width).show(ui);
            if typed.lost_focus() {
                if !crate::shell::keys::escape_pressed(ui.ctx()) && !text.trim().is_empty() {
                    out = Some(format!("{}{}", families::CUSTOM, text.trim()));
                }
                *naming = None;
            } else if !typed.has_focus() {
                typed.request_focus();
            }
        }
        r
    });
    (r.inner, out)
}

/// **Save as type** and the name asked for, once it is.
#[derive(Debug, Clone, Default)]
pub struct SaveAs {
    name: Option<String>,
    /// The name it was last saved under.
    pub(crate) done: Option<String>,
    pub(crate) error: Option<String>,
}

/// Draw **Save as type**; its stable ids start with `id`. Returns the name to save under, and whether it takes the place of the
/// type in `own` that has it: the button says Replace then, and the line under it that connectors already drawn stay as they are.
pub(crate) fn save_as(ui: &mut egui::Ui, id: &str, state: &mut SaveAs, own: &[String]) -> Option<(String, bool)> {
    let mut out = None;
    let note = |ui: &mut egui::Ui, words: &str| {
        let words = egui::RichText::new(words).small().color(ecad_widgets::color(ecad_widgets::SHELL.text_2));
        ui.add(egui::Label::new(words).wrap());
    };
    if let Some(name) = &mut state.name {
        let taken = own.iter().any(|n| n.eq_ignore_ascii_case(name.trim()));
        let mut closed = false;
        ui.horizontal(|ui| {
            let label = tr!("settings.custom_type.type_name");
            let fresh = name.is_empty();
            let r = TextEntry::new(name, label)
                .author_id(&format!("{id}.type_name"))
                .placeholder(label)
                .char_limit(ecad_model::objects::styles::MAX_NAME_CHARS)
                .width(VALUE_W)
                .show(ui);
            ui.add_space(space::S);
            let words = if taken { tr!("settings.connector_types.replace") } else { tr!("settings.connector_types.save") };
            let ok = ui.add(prim::Button::new(words).small());
            author_id(&ok, &format!("{id}.save_type"));
            let enter = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (ok.clicked() || enter) && !name.trim().is_empty() {
                out = Some((name.trim().to_string(), taken));
            } else if r.lost_focus() && crate::shell::keys::take_escape(ui.ctx()) {
                closed = true;
            } else if fresh && !r.has_focus() && !r.lost_focus() {
                r.request_focus();
            }
        });
        note(ui, if taken { tr!("settings.connector_types.name_taken") } else { tr!("settings.connector_types.kept_in_the_project") });
        if closed {
            state.name = None;
        }
    } else {
        let r = control::link(ui, tr!("settings.custom_type.save_as_type"));
        author_id(&r, &format!("{id}.save_as_type"));
        if r.clicked() {
            *state = SaveAs { name: Some(String::new()), ..SaveAs::default() };
        }
        if let Some(name) = &state.done {
            note(ui, &tr!("settings.connector_types.saved_as", name = name.clone()));
        }
    }
    if let Some(why) = &state.error {
        ui.label(egui::RichText::new(why).small().color(ecad_widgets::color(ecad_widgets::SHELL.error)));
    }
    out
}

impl SaveAs {
    /// After it was asked to save as `name`: `refusal`, or done.
    pub(crate) fn settle(&mut self, name: String, refusal: Option<String>) {
        *self = match refusal {
            Some(why) => SaveAs { name: Some(name), done: None, error: Some(why) },
            None => SaveAs { name: None, done: Some(name), error: None },
        };
    }
}
