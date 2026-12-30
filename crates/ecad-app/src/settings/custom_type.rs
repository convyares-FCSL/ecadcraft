//! The boxes for **Custom**: the values of one cable, one wire or one gland, typed under the list its type is picked
//! from, and **Save as type**, which keeps them under a name for the next one.
//!
//! **Update map.** [`read`] runs with the copy of the panel that shows it (a cable's Details, the Inspector's rows), never
//! per frame; what is being typed is in [`State`], and each box commits on Enter or focus loss as one `customtype`.

use std::collections::BTreeMap;

use ecad_electrical::styles::commands::custom::CustomtypeParams;
use ecad_electrical::styles::commands::styles::FieldParam;
use ecad_electrical::styles::custom::{On, WIRE_LINE, WORD, wire_line_value};
use ecad_model::registry::Kind;
use ecad_model::{Document, StyleCatalogue};
use ecad_text_macros::tr;
use ecad_widgets::control::{self, Select, TextEntry};
use ecad_widgets::pick::PickItem;
use eframe::egui;

use crate::wires::colour;

/// The list item that picks it: the word a type is picked by, and its name.
pub fn item() -> (String, String) {
    (WORD.to_string(), ecad_model::registry::styles::CUSTOM.to_string())
}

/// One value and how it is typed.
#[derive(Debug, Clone, PartialEq)]
struct Field {
    key: &'static str,
    label: &'static str,
    text: String,
    /// The words of a value picked from a list; empty for a typed one.
    choices: &'static [&'static str],
    flag: bool,
}

/// The values of one object, as shown.
#[derive(Debug, Clone, PartialEq)]
pub struct Values {
    on: On,
    fields: Vec<Field>,
}

impl Values {
    /// What they are the values of.
    pub fn on(&self) -> On {
        self.on
    }
}

/// The keys shown for `on`, in order: a cable's cores, shield and part have rows of their own in its panel.
fn keys(on: On) -> &'static [&'static str] {
    match on.catalogue().catalogue {
        StyleCatalogue::Cable => &[
            "size",
            "core_colours",
            "outer_diameter",
            "armoured",
            "rated_current",
            "rated_at",
            "max_temperature",
            "conductor_class",
            "rated_voltage",
            "sheath",
            "approval",
        ],
        StyleCatalogue::Wire => &[
            "size",
            "colours",
            "insulation",
            "manufacturer",
            "manufacturer_part_no",
            "description",
            "pack_size",
            "datasheet",
            "link",
            "amps",
            "amps_are",
            "resistance",
            "rated_at",
            "max_temperature",
        ],
        _ => &[
            "size",
            "diameter_from",
            "diameter_to",
            "for_shielded",
            "for_armoured",
            "manufacturer",
            "manufacturer_part_no",
            "supplier",
            "supplier_part_no",
            "description",
            "datasheet",
            "link",
        ],
    }
}

/// The values of `on`; `None` when it has a type from the list, or none.
pub fn read(doc: &Document, on: On) -> Option<Values> {
    let id = on.values(doc)?;
    let cat = on.catalogue();
    let record = ecad_model::registry::styles::record(doc, ecad_model::StyleLayer::Project, cat.catalogue, &id)?;
    let fields = keys(on).iter().filter_map(|k| {
        // What goes by a wire's size is on the wire and in the line of that size.
        if let On::Wire(w) = on
            && let Some((key, label)) = WIRE_LINE.iter().find(|(key, _)| key == k)
        {
            return Some(Field { key, label, text: wire_line_value(doc, w, key).unwrap_or_default(), choices: &[], flag: false });
        }
        let f = cat.field(k)?;
        Some(Field {
            key: f.key,
            label: f.label,
            text: ecad_model::registry::styles::record_text(record, f.key).unwrap_or_default(),
            choices: if let Kind::Choice(w) = f.kind { w } else { &[] },
            flag: matches!(f.kind, Kind::Flag),
        })
    });
    Some(Values { on, fields: fields.collect() })
}

/// What is being typed.
#[derive(Debug, Default)]
pub struct State {
    edits: BTreeMap<&'static str, String>,
    /// The name for **Save as type**, once asked for.
    name: Option<String>,
    /// The last refusal.
    pub error: Option<String>,
}

/// A change asked for.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// Set a value; empty clears it.
    Field(&'static str, String),
    /// Keep the values as a type of this name.
    SaveAs(String),
}

/// The call making `change` on `on`.
pub fn params(on: On, change: Change) -> CustomtypeParams {
    let mut p = CustomtypeParams::on(on);
    match change {
        Change::Field(key, text) => {
            let value = (!text.trim().is_empty()).then(|| FieldParam::Text(text.trim().to_string()));
            p.fields = Some(BTreeMap::from([(key.to_string(), value)]));
        }
        Change::SaveAs(name) => p.save_as = Some(name),
    }
    p
}

/// Draw the values and **Save as type**; each control's stable id starts with `id`. Returns what to change.
pub fn show(ui: &mut egui::Ui, id: &str, values: &Values, state: &mut State, writable: bool) -> Option<(On, Change)> {
    let mut out = None;
    for f in &values.fields {
        let name = format!("{id}.{}", f.key);
        let label = crate::text::label(f.label);
        if f.flag {
            let before = ecad_model::naming::words::flag(&f.text).unwrap_or(false);
            let mut on = before;
            control::row(ui, "", |ui| {
                let r = control::switch_row(ui, &mut on, label, writable);
                ecad_widgets::prim::author_id(&r, &name);
            });
            if on != before {
                out = Some(Change::Field(f.key, ecad_model::naming::words::flag_word(on).to_string()));
            }
        } else if !f.choices.is_empty() {
            let mut words = vec![crate::reports::report::DASH];
            words.extend(f.choices.iter().map(|w| crate::text::label(w)));
            let before = f.choices.iter().position(|w| *w == f.text).map_or(0, |i| i + 1);
            let mut at = before;
            control::row(ui, label, |ui| Select::new(&mut at, &words, label).author_id(&name).read_only(!writable).show(ui));
            if at != before {
                let word = at.checked_sub(1).and_then(|i| f.choices.get(i)).copied().unwrap_or_default();
                out = Some(Change::Field(f.key, word.to_string()));
            }
        } else {
            let mut text = state.edits.get(f.key).cloned().unwrap_or_else(|| f.text.clone());
            let mut picked = None;
            let r = control::row(ui, label, |ui| {
                if f.key == "colours" && writable {
                    let none = PickItem { text: tr!("cables.editor.none").into(), ..PickItem::default() };
                    let offers = colour::list(Some(none), None, f.text.clone());
                    let entry = TextEntry::new(&mut text, label).swatch(colour::swatch(&f.text));
                    let (r, code) = colour::entry(ui, entry, &offers, &f.text, &name);
                    picked = code;
                    return r;
                }
                crate::shell::web::beside(ui, &name, f.key, &f.text, |ui, width| {
                    let entry = TextEntry::new(&mut text, label).author_id(&name).read_only(!writable);
                    if ecad_electrical::styles::is_web(f.key) { entry.width(width).show(ui) } else { entry.show(ui) }
                })
            });
            if r.lost_focus() {
                state.edits.remove(f.key);
                if !crate::shell::keys::escape_pressed(ui.ctx()) && text.trim() != f.text {
                    out = Some(Change::Field(f.key, text));
                }
            } else if r.changed() {
                state.edits.insert(f.key, text);
            }
            if f.key == "core_colours" && writable {
                control::row(ui, "", |ui| picked = colour::cores(ui, &name, &f.text));
            }
            if let Some(to) = picked.filter(|to| *to != f.text) {
                state.edits.remove(f.key);
                out = Some(Change::Field(f.key, to));
            }
        }
    }
    if let Some(e) = &state.error {
        ecad_widgets::panel::status_pill(ui, ecad_widgets::prim::Tone::Error, e, e);
    }
    if !writable {
        return out.map(|c| (values.on, c));
    }
    if let Some(name) = &mut state.name {
        let label = tr!("settings.custom_type.type_name");
        let r = control::row(ui, label, |ui| TextEntry::new(name, label).author_id(&format!("{id}.name")).show(ui));
        if r.lost_focus() {
            let name = state.name.take().unwrap_or_default();
            if !crate::shell::keys::escape_pressed(ui.ctx()) && !name.trim().is_empty() {
                out = Some(Change::SaveAs(name.trim().to_string()));
            }
        } else if !r.has_focus() {
            r.request_focus();
        }
    } else {
        if save_link(ui, id) {
            state.name = Some(String::new());
        }
    }
    out.map(|c| (values.on, c))
}

/// **Save as type** as a row of its own; its stable id starts with `id`. Whether it was clicked.
pub(crate) fn save_link(ui: &mut egui::Ui, id: &str) -> bool {
    let mut clicked = false;
    control::row(ui, "", |ui| {
        let r = control::link(ui, tr!("settings.custom_type.save_as_type"));
        ecad_widgets::prim::author_id(&r, &format!("{id}.save_as_type"));
        clicked = r.clicked();
    });
    clicked
}
