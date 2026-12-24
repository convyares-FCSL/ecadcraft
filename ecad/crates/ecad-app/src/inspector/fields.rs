//! A property row of the Properties copy ([`crate::settings::sheets::PropsShared`]) drawn for the inspector:
//! the grey label, then an input box when it is set here (a value read from elsewhere shows as
//! its grey placeholder, with where it comes from at the right), or grey text when it cannot be
//! set. Edits go to the copy's `edits`, run by the app after the frame, exactly as before.

use ecad_electrical::properties::Row;
use ecad_electrical::properties::{Button, Target};
use ecad_text_macros::tr;
use ecad_widgets::tokens::ui_type;
use eframe::egui;

use crate::inspector::widgets as w;
use crate::settings::sheets::PropsShared;

/// Draw `row` of a section of `kind` editing `target`. `hint` is the grey word at the box's
/// right (`auto`, `from page`); empty for none.
pub(crate) fn prop(ui: &mut egui::Ui, sh: &mut PropsShared, target: &Option<Target>, kind: &str, row: &Row, label: &str, hint: &str) {
    let name = format!("ecad.props.{kind}.{}", row.key);
    let label = &crate::text::item_label(label);
    let error = sh.errors.get(&row.key).cloned();
    let writable = sh.writable && row.editable && target.is_some();
    if !writable {
        // The fixed English Core gives (a page at the top level, `none`, `auto`) is shown in the language shown.
        let value = read_value(row, &row.value);
        let r = w::read(ui, label, &value, &name);
        r.on_hover_text(if sh.writable {
            tr!("inspector.fields.read_from_the_drawing")
        } else {
            tr!("inspector.checks_tab.the_project_is_read_only")
        });
        return;
    }
    let entry = typed(ui, row, label, hint, &name, &format!("{target:?}"), error.is_some());
    let mut commit = entry.commit;
    // An unset function or location offers the selected symbol's
    // context as **Use +CP1**.
    if let Some((code, from)) = &row.proposal {
        ui.horizontal_wrapped(|ui| {
            ui.add_space(w::LABEL_W);
            let r = ecad_widgets::control::link(ui, &tr!("inspector.fields.use_code", code = code.to_string())).on_hover_text(from.as_str());
            ecad_widgets::prim::author_id(&r, &format!("ecad.inspector.{}.use", row.key));
            if r.clicked() {
                commit = Some(code.clone());
            }
        });
    }
    if entry.focused {
        // Kept with its object, so a selection that moves away before the field commits still writes it.
        sh.typing = target.clone().zip(entry.typing).map(|(tg, text)| (tg, row.key.clone(), text));
    } else if entry.ended && sh.typing.as_ref().is_some_and(|(t, k, _)| Some(t) == target.as_ref() && *k == row.key) {
        sh.typing = None;
    }
    // A choice (and the project's own sheet), shown in the language shown, is written as Core words it.
    let commit = commit.map(|v| row.choices.iter().find(|c| read_value(row, c) == v && **c != v).cloned().unwrap_or(v));
    if let (Some(v), Some(tg)) = (commit, target) {
        let value = if v.trim().is_empty() { None } else { Some(v) };
        sh.edits.push((tg.clone(), row.key.clone(), value));
    }
    if let Some(e) = error {
        refusal(ui, &e.to_string());
        tag_clash(ui, sh, target, row, &e);
    } else if let Some(n) = sh.notes.get(&row.key) {
        // What an edit that went through did beyond what was typed.
        ui.horizontal_wrapped(|ui| {
            ui.add_space(w::LABEL_W);
            ui.label(w::rich(ui, n, ui_type::SMALL, w::text_2()));
        });
    }
}

/// A refusal, in words, under its field.
pub(crate) fn refusal(ui: &mut egui::Ui, words: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.add_space(w::LABEL_W);
        ui.label(w::rich(ui, words, ui_type::SMALL, ecad_widgets::color(ecad_widgets::SHELL.error)));
    });
}

/// What a frame of [`typed`] asks for.
#[derive(Debug, Default)]
pub(crate) struct Typed {
    /// The value to write.
    pub commit: Option<String>,
    /// The text in the field while it has the keyboard, when it is not the value shown.
    pub typing: Option<String>,
    focused: bool,
    /// The edit ended this frame: Enter, Esc or the keyboard went elsewhere.
    pub ended: bool,
}

/// The input of an editable `row`: typed, or picked from its list. `owner` names the object it edits: a field of
/// another object is another field, never this one's typing.
pub(crate) fn typed(ui: &mut egui::Ui, row: &Row, label: &str, hint: &str, name: &str, owner: &str, invalid: bool) -> Typed {
    let mut out = Typed::default();
    w::row(ui, label, |ui| {
        let id = ui.make_persistent_id((name, owner));
        let menu = !row.choices.is_empty();
        // One of a list shows its words in the language shown, and writes the list's own word back.
        let word = |v: &str| if menu { read_value(row, v) } else { shown_value(v) };
        let shown = if row.varies || row.inherited { String::new() } else { word(&row.value) };
        let mut buf = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| shown.clone());
        let inherited = read_value(row, &row.value);
        let placeholder = if row.varies || row.inherited { inherited.as_str() } else { "" };
        // One of a list as well as typed: the chevron sits inside the box, at its right.
        let (r, chevron) = if menu {
            let (r, c) = w::input_choice(ui, &mut buf, (placeholder, hint, label, name), id.with("entry"), invalid, tr!("inspector.fields.choose"));
            (r, Some(c))
        } else {
            (w::input(ui, &mut buf, (placeholder, hint, label, name), id.with("entry"), invalid), None)
        };
        if r.has_focus() {
            ui.data_mut(|d| d.insert_temp(id, buf.clone()));
            out.typing = (buf != shown).then(|| buf.clone());
            out.focused = true;
        } else {
            ui.data_mut(|d| d.remove::<String>(id));
        }
        if r.lost_focus() {
            out.ended = true;
            // The Esc that ended the edit is the field's: taken, so the command line does not cancel a running tool too.
            if crate::shell::keys::take_escape(ui.ctx()) {
                ui.data_mut(|d| d.remove::<String>(id));
            } else if buf != shown {
                out.commit = Some(buf.clone());
            }
        }
        if let Some(c) = chevron {
            let c = c.on_hover_text(tr!("inspector.fields.choose"));
            let aspect = ecad_electrical::locations::designations::Aspect::of_property(&row.key);
            egui::Popup::menu(&c).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| match aspect {
                // A function or location: the project's tree, searched.
                Some(a) => {
                    if let Some(v) = tree_pick(ui, a, &row.choices, &row.choice_notes, &row.value, name) {
                        out.commit = Some(v);
                        ui.close();
                    }
                }
                None => {
                    for v in &row.choices {
                        if ui.button(read_value(row, v)).clicked() {
                            out.commit = Some(v.clone());
                            ui.close();
                        }
                    }
                }
            });
        }
    });
    out
}

/// A value Core words in English, in the language shown: the project's sheet (`Project (A3, 8×6)`) and a value
/// the page takes from the project (`+CP1 (project)`). Any other value is shown as it is.
pub(crate) fn shown_value(v: &str) -> String {
    if let Some(sheet) = v.strip_prefix("Project (").and_then(|r| r.strip_suffix(')')) {
        return tr!("inspector.fields.project_sheet", sheet = sheet.to_string());
    }
    match v.strip_suffix(" (project)") {
        Some(code) => tr!("inspector.fields.from_project", value = code.to_string()),
        None => v.to_string(),
    }
}

/// A value or choice of `row` only read or chosen from a list (never typed over), in the language shown: the
/// sentence the row says it is, else [`shown_value`], else the message that carries it in English (`none`, `auto`).
fn read_value(row: &Row, v: &str) -> String {
    if let Some(said) = row.said(v) {
        return crate::text::said(said);
    }
    let shown = shown_value(v);
    if shown != v {
        return shown;
    }
    crate::text::label(v).to_string()
}

/// A taken tag offers Swap first, then the same device, then the next
/// free tag. Nothing is written until a button is clicked.
fn tag_clash(ui: &mut egui::Ui, sh: &mut PropsShared, target: &Option<Target>, row: &Row, e: &crate::AppError) {
    if row.key != "tag" {
        return;
    }
    let (Some(tg), Some(t)) = (target, e.tag_taken()) else { return };
    let typed = t.tag.clone();
    let next = t.next.clone();
    let same_kind = t.same_kind();
    let noun = if matches!(tg, Target::Cable(_)) { "cable" } else { "device" };
    ui.horizontal_wrapped(|ui| {
        ui.add_space(w::LABEL_W);
        if same_kind {
            let swap = w::button(ui, tr!("devices.panel.swap"), true, None);
            ecad_widgets::prim::author_id(&swap, "ecad.tagclash.swap");
            if swap.clicked() {
                sh.edits.push((tg.clone(), ecad_electrical::properties::conflict_key("swap"), Some(typed.clone())));
            }
            let merge = w::button(ui, &tr!("inspector.fields.make_it_the_same_noun", noun = noun.to_string()), false, None);
            ecad_widgets::prim::author_id(&merge, "ecad.tagclash.merge");
            if merge.clicked() {
                sh.edits.push((tg.clone(), ecad_electrical::properties::conflict_key("merge"), Some(typed.clone())));
            }
        }
        let label =
            next.as_deref().map_or_else(|| tr!("devices.panel.use_the_next_free").to_string(), |n| tr!("devices.panel.use_n", n = n.to_string()));
        let next_button = w::button(ui, &label, false, None);
        ecad_widgets::prim::author_id(&next_button, "ecad.tagclash.next");
        if next_button.clicked() {
            sh.edits.push((tg.clone(), ecad_electrical::properties::conflict_key("next"), Some(typed.clone())));
        }
    });
}

/// A section's buttons, each pressed one pushed to the copy's `buttons`.
pub(crate) fn buttons(ui: &mut egui::Ui, sh: &mut PropsShared, list: &[Button]) {
    if list.is_empty() {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        for b in list {
            if w::button(ui, b.label(), false, None).clicked() {
                sh.buttons.push(b.clone());
            }
        }
    });
}

/// A function's or location's drop-down: the project's entries (`codes` with their `notes`) as a
/// tree, searched, `current` ticked. The code picked this frame, if any.
pub(crate) fn tree_pick(
    ui: &mut egui::Ui, a: ecad_electrical::locations::designations::Aspect, codes: &[String], notes: &[String], current: &str, name: &str,
) -> Option<String> {
    use ecad_electrical::locations::designations::Aspect;
    let items: Vec<ecad_widgets::control::TreeItem> = codes
        .iter()
        .enumerate()
        .map(|(i, code)| ecad_widgets::control::TreeItem { depth: 0, code: code.clone(), note: notes.get(i).cloned().unwrap_or_default() })
        .collect();
    let find = match a {
        Aspect::Location => tr!("devices.structure.find_a_location"),
        Aspect::Function => tr!("devices.structure.find_a_function"),
    };
    ecad_widgets::control::TreePick::new(&items, current, name).placeholder(find).show(ui)
}
