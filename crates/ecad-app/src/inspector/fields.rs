//! A property row of the Properties copy ([`crate::settings::sheets::PropsShared`]) drawn for the inspector:
//! the grey label, then an input box when it is set here (a value read from elsewhere shows as
//! its grey placeholder, with where it comes from at the right), or grey text when it cannot be
//! set. Edits go to the copy's `edits`, run by the app after the frame, exactly as before.

use ecad_electrical::locations::designations::{Aspect, Entry};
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
        below(ui, row);
        return;
    }
    let entry = typed(ui, row, label, hint, &name, &format!("{target:?}"), error.is_some());
    let mut commit = entry.commit;
    // An unset function or location offers the selected symbol's
    // context as **Use +CP1**.
    if let Some((tag, from)) = &row.proposal {
        ui.horizontal_wrapped(|ui| {
            ui.add_space(w::LABEL_W);
            let r = ecad_widgets::control::link(ui, &tr!("inspector.fields.use_tag", tag = tag.to_string())).on_hover_text(from.as_str());
            ecad_widgets::prim::author_id(&r, &format!("ecad.inspector.{}.use", row.key));
            if r.clicked() {
                commit = Some(tag.clone());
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
        under(ui, n);
    }
    below(ui, row);
}

/// What a row says of its value, under it.
fn below(ui: &mut egui::Ui, row: &Row) {
    if let Some(s) = &row.below {
        under(ui, &crate::text::said(s));
    }
}

/// Words under a field, in line with it however many lines they take.
pub(crate) fn under(ui: &mut egui::Ui, words: &str) {
    ui.horizontal_top(|ui| {
        ui.add_space(w::LABEL_W);
        ui.vertical(|ui| ui.label(w::rich(ui, words, ui_type::SMALL, w::text_2())));
    });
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
        let word = |v: &str| row_value(row, v);
        let shown = if row.varies || row.inherited { String::new() } else { word(&row.value) };
        // The text in it, with the value it was typed over: one nothing was typed in follows its value.
        let kept = ui.data_mut(|d| d.get_temp::<(String, String)>(id)).filter(|(over, text)| text != over || *over == shown);
        let mut buf = kept.map_or_else(|| shown.clone(), |(_, text)| text);
        let inherited = read_value(row, &row.value);
        let placeholder = if row.varies || row.inherited { inherited.as_str() } else { "" };
        // One of a list as well as typed: the chevron sits inside the box, at its right.
        // A wire's colour has the picker at its chevron.
        let colours = row.key == "colours";
        let (r, chevron) = if menu || colours {
            let (r, c) = w::input_choice(ui, &mut buf, (placeholder, hint, label, name), id.with("entry"), invalid, tr!("inspector.fields.choose"));
            (r, Some(c))
        } else {
            (w::input(ui, &mut buf, (placeholder, hint, label, name), id.with("entry"), invalid), None)
        };
        if r.has_focus() {
            ui.data_mut(|d| d.insert_temp(id, (shown.clone(), buf.clone())));
            out.typing = (buf != shown).then(|| buf.clone());
            out.focused = true;
        } else {
            ui.data_mut(|d| d.remove::<(String, String)>(id));
        }
        if r.lost_focus() {
            out.ended = true;
            // The Esc that ended the edit is the field's: taken, so the command line does not cancel a running tool too.
            if crate::shell::keys::take_escape(ui.ctx()) {
                ui.data_mut(|d| d.remove::<(String, String)>(id));
            } else if buf != shown {
                out.commit = Some(buf.clone());
            }
        }
        if let Some(c) = chevron.as_ref().filter(|_| colours) {
            ecad_widgets::prim::author_id(c, &format!("{name}.choose"));
            let given = ecad_widgets::pick::PickItem { text: tr!("wires.taken.give_back").into(), ..Default::default() };
            let offers = crate::wires::colour::list(Some(given), None, shown.clone());
            out.commit = crate::wires::colour::under(ui, c, &offers, &shown, name).or(out.commit.take());
        } else if let Some(c) = chevron {
            let c = c.on_hover_text(tr!("inspector.fields.choose"));
            let aspect = Aspect::of_property(&row.key);
            egui::Popup::menu(&c).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| match aspect {
                // A function or location: the project's tree, searched.
                Some(a) => {
                    if let Some(v) = tree_pick(ui, a, &row.entries, &row.value, name, None, true) {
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
/// the page takes from the project (`+CP1 (project)`), a motor's figure worked out from the others, a
/// speed's unit. Any other value is shown as it is.
pub(crate) fn shown_value(v: &str) -> String {
    if let Some(sheet) = v.strip_prefix("Project (").and_then(|r| r.strip_suffix(')')) {
        return tr!("inspector.fields.project_sheet", sheet = sheet.to_string());
    }
    if let Some(tag) = v.strip_suffix(" (project)") {
        return tr!("inspector.fields.from_project", value = tag.to_string());
    }
    if let Some(figure) = v.strip_suffix(ecad_electrical::properties::WORKED_OUT) {
        return tr!("inspector.fields.worked_out", value = figure.to_string());
    }
    if let Some(speed) = v.strip_suffix(" rpm") {
        return tr!("inspector.fields.speed", value = speed.to_string());
    }
    match v.strip_suffix(ecad_electrical::properties::SUPPLIED) {
        Some(volts) => tr!("inspector.fields.its_supply", value = volts.to_string()),
        None => v.to_string(),
    }
}

/// The value `v` of `row` as its field shows it, in the language shown: a word of a list as its message says it.
pub(crate) fn row_value(row: &Row, v: &str) -> String {
    if row.choices.is_empty() { shown_value(v) } else { read_value(row, v) }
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
    let (same_kind, can_merge) = (t.same_kind(), t.can_merge);
    let noun = if matches!(tg, Target::Cable(_)) { "cable" } else { "device" };
    ui.horizontal_wrapped(|ui| {
        ui.add_space(w::LABEL_W);
        if same_kind {
            let swap = w::button(ui, tr!("devices.panel.swap"), true, None);
            ecad_widgets::prim::author_id(&swap, "ecad.tagclash.swap");
            if swap.clicked() {
                sh.edits.push((tg.clone(), ecad_electrical::properties::conflict_key("swap"), Some(typed.clone())));
            }
        }
        if can_merge {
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
            if w::button(ui, crate::text::label(b.label()), false, None).clicked() {
                sh.buttons.push(b.clone());
            }
        }
    });
}

/// The list of a function or location, wherever one is picked: the project's `entries` in tree order, searched, the one
/// whose full designation is `current` ticked. `none`: a first row that picks nothing (an empty value). `add`: a designation
/// typed whole that is not there is offered too, for a value that adds its levels. The value picked this frame, if any.
pub(crate) fn tree_pick(ui: &mut egui::Ui, a: Aspect, entries: &[Entry], current: &str, name: &str, none: Option<&str>, add: bool) -> Option<String> {
    let items = tree_items(entries);
    let find = match a {
        Aspect::Location => tr!("devices.structure.find_a_location"),
        Aspect::Function => tr!("devices.structure.find_a_function"),
    };
    let pick = ecad_widgets::control::TreePick::new(&items, current, name).placeholder(find).none(none);
    if add { pick.add(a.sign(), tr!("plc.slot_editor.add")) } else { pick }.show(ui)
}

/// [`tree_pick`]'s list standing in a card, where a designation that is not there yet can be typed.
pub(crate) fn tree_within(ui: &mut egui::Ui, a: Aspect, entries: &[Entry], current: &str, name: &str) -> Option<String> {
    let find = match a {
        Aspect::Location => tr!("shell.box_card.find_or_type_a_location"),
        Aspect::Function => tr!("shell.box_card.find_or_type_a_function"),
    };
    let items = tree_items(entries);
    let pick = ecad_widgets::control::TreePick::new(&items, current, name).placeholder(find).add(a.sign(), tr!("plc.slot_editor.add"));
    // The list lays its rows out by its own spacing, not that of the lines under it.
    ui.scope(|ui| pick.within().show(ui)).inner
}

fn tree_items(entries: &[Entry]) -> Vec<ecad_widgets::control::TreeItem> {
    entries
        .iter()
        .map(|e| ecad_widgets::control::TreeItem {
            depth: u16::try_from(e.depth).unwrap_or(u16::MAX),
            above: e.designation.strip_suffix(e.tag.as_str()).unwrap_or_default().to_string(),
            tag: e.tag.clone(),
            note: e.description.clone().unwrap_or_default(),
        })
        .collect()
}

/// What [`tree_select`] did this frame.
#[derive(Debug, Default)]
pub(crate) struct TreePicked {
    /// The value picked.
    pub value: Option<String>,
    /// The list is open.
    pub open: bool,
}

/// The box of a function or location that is picked and never typed over.
#[derive(Debug)]
pub(crate) struct TreeBox<'a> {
    /// What it shows, its accessible name and its stable id.
    pub shown: &'a str,
    pub label: &'a str,
    pub name: &'a str,
    /// The list's first row, which picks nothing, and whether a designation typed whole is offered ([`tree_pick`]).
    pub none: Option<&'a str>,
    pub add: bool,
    /// Open the list now.
    pub open: bool,
}

/// `b`'s box, whose chevron opens [`tree_pick`]'s list, `current` ticked in it.
pub(crate) fn tree_select(ui: &mut egui::Ui, a: Aspect, entries: &[Entry], current: &str, b: TreeBox<'_>) -> TreePicked {
    let r = ecad_widgets::control::ValueBox::new(b.shown, b.label).author_id(b.name).chevron(true).show(ui);
    let id = egui::Popup::default_response_id(&r);
    if b.open {
        egui::Popup::open_id(ui.ctx(), id);
    }
    let value = egui::Popup::menu(&r)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            let v = tree_pick(ui, a, entries, current, b.name, b.none, b.add);
            if v.is_some() {
                ui.close();
            }
            v
        })
        .and_then(|r| r.inner);
    TreePicked { open: value.is_none() && egui::Popup::is_id_open(ui.ctx(), id), value }
}
