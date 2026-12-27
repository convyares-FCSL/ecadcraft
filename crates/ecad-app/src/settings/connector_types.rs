//! The connector types saved in the project, wherever they are listed: the card under Settings ▸ Terminals and connectors
//! (rename, delete), the list the default type is picked from, and **Save as type**, which the connector builder and a
//! connector's Properties share.
//!
//! A saved type is a pattern a new connector is filled in from. A connector holds a copy, so nothing here changes one already
//! drawn, and the card and the name box both say so.
//!
//! **Update map.** [`read`] runs with the defaults list ([`crate::settings::standards_list::DefaultsSource`]), after a change; what
//! is being typed is in [`TypesView`] and [`SaveAs`].

use ecad_electrical::connectors::{FamilyRules, families, saved};
use ecad_electrical::styles::commands::styles::{Deletestyle, DeletestyleParams, Setstyle, SetstyleParams};
use ecad_model::objects::devices::ConnectorFamily;
use ecad_model::{Document, StyleCatalogue};
use ecad_text_macros::tr;
use ecad_widgets::control::{self, Select, TextEntry};
use ecad_widgets::prim::{self, author_id};
use ecad_widgets::tokens::space;
use eframe::egui;

use crate::shell::app::App;

/// Stable ids (author ids): a type's name, its Rename and its Delete, each followed by `.<n>`, its place in the list from 0.
pub const NAME: &str = "ecad.connector_types.name";
pub const RENAME: &str = "ecad.connector_types.rename";
pub const DELETE: &str = "ecad.connector_types.delete";
/// The box a type's new name is typed in.
pub const NEW_NAME: &str = "ecad.connector_types.new_name";

const NAME_W: f32 = 200.0;
const SUMMARY_W: f32 = 380.0;

/// A saved type as listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnType {
    /// Its id, as the default type is stored.
    pub id: String,
    pub name: String,
    /// The listed type it is of, and its pin count.
    family: String,
    pins: usize,
    pieces: usize,
}

/// The project's saved types, by name.
pub(crate) fn read(doc: &Document) -> Vec<OwnType> {
    let types = saved::list(doc).into_iter().filter_map(|(id, name)| {
        let t = saved::get(doc, &id)?;
        let family = t.connector.family.name().to_string();
        Some(OwnType { id: id.text(), name, family, pins: t.pins().len(), pieces: t.accessories.len() })
    });
    types.collect()
}

/// What is being typed in the card, and the last refusal.
#[derive(Debug, Default)]
pub struct TypesView {
    /// The type being renamed, by its id, and its new name as typed.
    rename: Option<(String, String)>,
    error: Option<String>,
}

/// One line of text in a column `width` wide.
fn cell(ui: &mut egui::Ui, width: f32, words: egui::RichText) -> egui::Response {
    let size = egui::vec2(width, ecad_widgets::tokens::size::CONTROL);
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    let shown = ui.allocate_ui_with_layout(size, layout, |ui| {
        ui.set_min_size(size);
        ui.add(egui::Label::new(words).truncate())
    });
    shown.inner
}

/// The card: every saved type with what it is, Rename and Delete.
pub(crate) fn show(t: &mut App, ui: &mut egui::Ui) {
    enum Do {
        Rename(String, String),
        Delete(String),
    }
    crate::settings::standards::sync(t);
    let writable = t.project_open() && !t.header().read_only;
    let types = t.settings.standards.defaults.connector_types.clone();
    let view = &mut t.settings.connector_types;
    let mut todo = None;
    let small = |ui: &mut egui::Ui, words: &str| {
        ui.label(egui::RichText::new(words).small().color(ecad_widgets::color(ecad_widgets::SHELL.text_3)));
    };
    crate::settings::card(
        ui,
        tr!("settings.connector_types.title"),
        |_| {},
        |ui| {
            ui.set_max_width(ui.available_width());
            small(ui, tr!("settings.connector_types.note"));
            ui.add_space(space::S);
            if types.is_empty() {
                small(ui, tr!("settings.connector_types.none"));
            }
            egui::Grid::new("ecad.connector_types").num_columns(3).spacing([space::M, space::S]).show(ui, |ui| {
                for (i, x) in types.iter().enumerate() {
                    if let Some((_, text)) = view.rename.as_mut().filter(|(id, _)| *id == x.id) {
                        let r = TextEntry::new(text, tr!("settings.custom_type.type_name")).author_id(NEW_NAME).width(NAME_W).show(ui);
                        if r.lost_focus() {
                            let kept = !crate::shell::keys::escape_pressed(ui.ctx()) && !text.trim().is_empty() && text.trim() != x.name;
                            if kept {
                                todo = Some(Do::Rename(x.id.clone(), text.trim().to_string()));
                            }
                            view.rename = None;
                        } else if !r.has_focus() {
                            r.request_focus();
                        }
                    } else {
                        let r = cell(ui, NAME_W, egui::RichText::new(&x.name));
                        author_id(&r, &format!("{NAME}.{i}"));
                    }
                    let family = crate::text::label(&x.family).to_string();
                    let summary = match x.pieces {
                        0 => tr!("settings.connector_types.family_n_pins", family = family, n = x.pins),
                        k => tr!("settings.connector_types.family_n_pins_k_parts", family = family, n = x.pins, k = k),
                    };
                    let muted = egui::RichText::new(summary).color(ecad_widgets::color(ecad_widgets::SHELL.text_2));
                    cell(ui, SUMMARY_W, muted);
                    ui.horizontal(|ui| {
                        let rename = ui.add_enabled(writable, egui::Button::new(tr!("commands.actions.rename")));
                        author_id(&rename, &format!("{RENAME}.{i}"));
                        if rename.clicked() {
                            view.rename = Some((x.id.clone(), x.name.clone()));
                            view.error = None;
                        }
                        let delete = ui.add_enabled(writable, egui::Button::new(tr!("commands.actions.delete")));
                        author_id(&delete, &format!("{DELETE}.{i}"));
                        if delete.clicked() {
                            todo = Some(Do::Delete(x.id.clone()));
                        }
                    });
                    ui.end_row();
                }
            });
            if let Some(why) = &view.error {
                ui.label(egui::RichText::new(why).small().color(ecad_widgets::color(ecad_widgets::SHELL.error)));
            }
        },
    );
    ui.add_space(space::L);
    let catalogue = StyleCatalogue::Connector;
    match todo {
        Some(Do::Rename(id, name)) => {
            let p = SetstyleParams { catalogue, id: Some(id), name: None, new: None, copy_of: None, rename: Some(name), fields: None, layer: None };
            t.settings.connector_types.error = t.run_typed::<Setstyle>(&p);
        }
        Some(Do::Delete(id)) => {
            let p = DeletestyleParams { catalogue, id: Some(id), name: None, replace_with: None };
            t.settings.connector_types.error = t.run_typed::<Deletestyle>(&p);
        }
        None => {}
    }
}

/// The list a connector type is picked from: the project's own, the listed ones, then **Custom** and its name, typed in the box
/// `naming` holds. Returns the type picked, as it is stored.
pub(crate) fn pick(
    ui: &mut egui::Ui, id: &str, name: &str, width: f32, own: &[OwnType], current: &str, naming: &mut Option<String>,
) -> (egui::Response, Option<String>) {
    let listed = families::families();
    let typed = families::read(current).ok().filter(|f| matches!(f, ConnectorFamily::Custom(_)));
    let custom = typed.as_ref().map(|f| f.name());
    let mut stored: Vec<String> = own.iter().map(|t| t.id.clone()).chain(listed.iter().map(|f| f.word.clone())).collect();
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
                .width(NAME_W)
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
