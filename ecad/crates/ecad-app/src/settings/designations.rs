//! Settings ▸ Project info ▸ **Functions and locations**:
//! the project's two lists with code, description and device count; add, rename,
//! describe, make default, merge into another, remove, and remove every unused entry.
//!
//! The card's edits are immediate commands, like the inspector's, not part of the popout's
//! Save/Cancel copy: a rename updates the drawing at once, and `u` undoes it.
//!
//! # Update map
//! The card reads the list and its counts (`Project::designation_rows`) when first shown, and again
//! only after a transaction that `ecad_electrical::locations::commands::designations::rows_changed_since` names: an op on the list,
//! on a function or location value, or a component or page made or deleted. Every other commit
//! leaves it as it is.

use ecad_electrical::locations::commands::designations::{
    AddParams, DesignationRow, Designationadd, Designationedit, Designationmerge, Designationremove, DesignationsReply, EditParams, MergeParams,
    RemoveParams,
};
use ecad_electrical::locations::designations::Aspect;
use ecad_electrical::pages::commands::props::{Projectprops, ProjectpropsParams};
use ecad_text_macros::tr;
use ecad_widgets::control;
use ecad_widgets::prim::{self, Tone};
use ecad_widgets::tokens::{space, ui_type};
use eframe::egui;

use crate::shell::app::App;

/// The card (element name).
pub const CARD: &str = "ecad.projectinfo.designations";
/// The merge picker (element name).
pub(crate) const MERGE_PICKER: &str = "ecad.designation.merge.picker";
/// The card's foot.
pub(crate) const FOOT: &str = "Changes here apply at once; undo with u.";

/// The kept rows: the log length read, and the `designations` answer.
#[derive(Clone, Default)]
struct Kept {
    seen: usize,
    rows: DesignationsReply,
}

fn kept_id() -> egui::Id {
    egui::Id::unique("settings.designations.kept")
}

/// The rows to show: the kept ones, read again only when a commit could have changed them.
pub fn rows(t: &mut App, ctx: &egui::Context) -> DesignationsReply {
    let kept: Option<Kept> = ctx.data(|d| d.get_temp(kept_id()));
    let Some(p) = t.project.clone() else { return DesignationsReply::default() };
    let seen = kept.as_ref().map(|k| k.seen);
    let fresh = p
        .configure(&mut t.cad.session, |p| {
            let n = p.ledger.log().len();
            match seen {
                Some(s) if !ecad_electrical::locations::commands::designations::rows_changed_since(&p.ledger, s) => (n, None),
                _ => (n, Some(p.designation_rows())),
            }
        })
        .ok();
    let out = match (fresh, kept) {
        (Some((n, Some(rows))), _) => Kept { seen: n, rows },
        (Some((n, None)), Some(k)) => Kept { seen: n, rows: k.rows },
        (_, Some(k)) => k,
        _ => Kept::default(),
    };
    let rows = out.rows.clone();
    ctx.data_mut(|d| d.insert_temp(kept_id(), out));
    rows
}

/// What a click asks for: a command line run after the card is drawn.
pub type Ask = Option<String>;

/// Command `C` with `params`, as a command line.
fn line<C: ecad_electrical::commands::run::Request>(params: &C::Params) -> Ask {
    ecad_engine::commands::line::<C>(params).ok()
}

/// A `designationedit` of entry `key`.
fn edit(a: Aspect, key: &str) -> EditParams {
    EditParams { aspect: a, key: Some(key.to_string()), code: None, to: None, new_code: None, description: None }
}

/// A `designationmerge` of `from` into `into` (keys or codes).
fn merge(a: Aspect, from: &str, into: &str) -> Ask {
    line::<Designationmerge>(&MergeParams { aspect: a, from: from.to_string(), into: into.to_string() })
}

/// The card's body (inside the Project info card frame): both lists, `ro` read-only.
pub fn body(ui: &mut egui::Ui, rows: &DesignationsReply, ro: bool) -> Ask {
    let mut ask = None;
    ui.scope(|ui| {
        for a in Aspect::ALL {
            if let Some(x) = aspect(ui, a, rows.entries(a), ro) {
                ask = Some(x);
            }
            ui.add_space(space::M);
        }
        ui.label(
            egui::RichText::new(tr!("settings.designations.the_project_default_proposed_where_no"))
                .small()
                .color(ecad_widgets::color(ecad_widgets::SHELL.text_3)),
        );
        ui.label(egui::RichText::new(crate::text::label(FOOT)).small().color(ecad_widgets::color(ecad_widgets::SHELL.text_3)));
    })
    .response
    .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Group, true, CARD));
    ask
}

fn small(ui: &egui::Ui, text: &str, faint: bool) -> egui::RichText {
    let _ = ui;
    let s = ecad_widgets::SHELL;
    egui::RichText::new(text).size(ui_type::SMALL.size).color(ecad_widgets::color(if faint { s.text_3 } else { s.text_2 }))
}

/// The ids of list `a`'s new row (its text while open) and of its one-time focus request.
fn adding_ids(a: Aspect) -> (egui::Id, egui::Id) {
    let letter = a.letter();
    (egui::Id::unique(("settings.designations.adding", letter)), egui::Id::unique(("settings.designations.adding.focus", letter)))
}

/// How many frames a new row keeps asking to be scrolled into view: a list opened in the same frame does not know
/// its height yet, so the first ask cannot reach it.
const SCROLL_FRAMES: u8 = 30;

/// How many frames in a row the new row must be seen in view before it stops asking: a first frame can lay it out
/// before the page knows where its visible part ends.
const SEEN_FRAMES: u8 = 2;

/// The id of list `a`'s request to scroll its new row into view: (frames left, frames seen in view in a row).
fn scroll_id(a: Aspect) -> egui::Id {
    egui::Id::unique(("settings.designations.adding.scroll", a.letter()))
}

/// Open list `a`'s new row, focused and scrolled into view: by its **+ Add**, or from elsewhere (+ Page ▸ Panel
/// layout ▸ **New location…**). The list may end at the bottom of the visible part, or below it.
pub fn start_adding(ctx: &egui::Context, a: Aspect) {
    let (adding_id, focus_id) = adding_ids(a);
    ctx.data_mut(|d| {
        d.insert_temp(adding_id, String::new());
        d.insert_temp(focus_id, true);
        d.insert_temp(scroll_id(a), (SCROLL_FRAMES, 0u8));
    });
}

/// One aspect's list.
fn aspect(ui: &mut egui::Ui, a: Aspect, entries: &[DesignationRow], ro: bool) -> Ask {
    let mut ask = None;
    let letter = a.letter();
    let unused = entries.iter().filter(|e| e.unused).count();
    // The focus request is set when the new row opens: it takes the focus once, so Enter (which ends the
    // editing) is seen.
    let (adding_id, focus_id) = adding_ids(a);
    let title = match a {
        Aspect::Function => tr!("settings.designations.functions"),
        Aspect::Location => tr!("settings.designations.locations"),
    };
    ui.horizontal(|ui| {
        // A wide row of the list above must not push Add out of view: the row ends inside what is shown.
        let room = ui.clip_rect().right() - ui.cursor().left() - 2.0 * space::L;
        ui.set_max_width(room.max(0.0).min(ui.available_width()));
        ui.label(egui::RichText::new(title).strong().color(ecad_widgets::color(ecad_widgets::SHELL.text)));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let r = ui.add_enabled(!ro, ecad_widgets::prim::Button::new(tr!("settings.designations.add")).small());
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !ro, format!("ecad.designation.{letter}.add")));
            if r.clicked() {
                start_adding(ui.ctx(), a);
            }
            if unused > 0 {
                let label = tr!("settings.designations.remove_unused_unused", unused = unused.to_string());
                let r = ui.add_enabled(!ro, ecad_widgets::prim::Button::new(&label).small());
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !ro, format!("ecad.designation.{letter}.remove_unused")));
                if r.clicked() {
                    ask = line::<Designationremove>(&RemoveParams { aspect: Some(a), unused: Some(true), ..RemoveParams::default() });
                }
            }
        });
    });
    if entries.is_empty() && ui.data(|d| d.get_temp::<String>(adding_id)).is_none() {
        let what = match a {
            Aspect::Function => tr!("settings.designations.no_functions_yet_add_one_or"),
            Aspect::Location => tr!("settings.designations.no_locations_yet_add_one_or"),
        };
        ui.label(small(ui, what, true));
    }
    egui::Grid::new(("settings.designations.grid", letter)).num_columns(4).spacing(egui::vec2(space::M, space::XS)).show(ui, |ui| {
        if !entries.is_empty() {
            for h in [tr!("settings.designations.code"), tr!("cables.editor.description"), tr!("devices.panel.devices"), ""] {
                ui.label(small(ui, h, true));
            }
            ui.end_row();
        }
        let codes: Vec<String> = entries.iter().map(|e| e.code.clone()).collect();
        for e in entries {
            if let Some(x) = entry_row(ui, a, e, &codes, entries, ro) {
                ask = Some(x);
            }
            ui.end_row();
        }
        // The new row: Enter adds, Esc drops it.
        if let Some(mut buf) = ui.data(|d| d.get_temp::<String>(adding_id)) {
            let name = format!("ecad.designation.{letter}.new");
            let r = control::TextEntry::new(&mut buf, &name).placeholder(ecad_electrical::locations::designations::example(a)).width(90.0).show(ui);
            if ui.data_mut(|d| d.remove_temp::<bool>(focus_id)).is_some() {
                r.request_focus();
            }
            // Asked again each frame until the row has been seen in view (inside the page's visible part and the
            // window, outside a sizing pass) for a few frames in a row, or the frames run out.
            if let Some((left, seen)) = ui.data_mut(|d| d.remove_temp::<(u8, u8)>(scroll_id(a)))
                && left > 0
            {
                let view = ui.clip_rect().intersect(ui.ctx().content_rect());
                let in_view = !ui.is_sizing_pass() && view.contains_rect(r.rect);
                if !in_view {
                    // At once, not animated: an animation started again each frame would never arrive.
                    r.scroll_to_me_animation(Some(egui::Align::Center), egui::style::ScrollAnimation::none());
                }
                let seen = if in_view { seen + 1 } else { 0 };
                if seen < SEEN_FRAMES {
                    ui.data_mut(|d| d.insert_temp(scroll_id(a), (left - 1, seen)));
                    ui.ctx().request_repaint();
                }
            }
            if crate::shell::keys::escape_pressed(ui.ctx()) {
                ui.data_mut(|d| d.remove::<String>(adding_id));
            } else if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !buf.trim().is_empty() {
                ask = line::<Designationadd>(&AddParams { aspect: a, code: buf.trim().to_string(), description: None });
                ui.data_mut(|d| d.remove::<String>(adding_id));
            } else {
                ui.data_mut(|d| d.insert_temp(adding_id, buf));
            }
            ui.end_row();
        }
    });
    ask
}

/// One entry's row: code and description cells (a rename and a description commit on Enter or on
/// leaving the cell), the count, the default marker and the row's actions.
fn entry_row(ui: &mut egui::Ui, a: Aspect, e: &DesignationRow, codes: &[String], entries: &[DesignationRow], ro: bool) -> Ask {
    let mut ask = None;
    let key = e.key.clone();
    let code = e.code.clone();
    let base = format!("ecad.designation.{}.{code}", a.letter());
    let unused = e.unused;
    let uses = e.uses.clone();
    // Code: a rename. A code another entry has is refused in the cell, with Merge offered.
    let code_id = egui::Id::unique((&base, "code"));
    let mut buf = ui.data(|d| d.get_temp::<String>(code_id)).unwrap_or_else(|| code.clone());
    let typed = buf.trim().to_string();
    let clash = (!typed.eq_ignore_ascii_case(&code)).then(|| codes.iter().find(|c| c.eq_ignore_ascii_case(&normal(a, &typed))).cloned()).flatten();
    let clash_words = clash.as_ref().map(|other| tr!("settings.designations.other_is_already_in_the_list", other = other.to_string()));
    let code_name = format!("{base}.code");
    let cell = ui
        .vertical(|ui| {
            let r = control::TextEntry::new(&mut buf, &code_name).width(90.0).read_only(ro).invalid(clash_words.as_deref()).show(ui);
            if r.has_focus() {
                ui.data_mut(|d| d.insert_temp(code_id, buf.clone()));
                match &clash_words {
                    Some(w) => {
                        let _ = prim::pill(ui, w, Tone::Error);
                    }
                    None => {
                        let _ = prim::read_value(ui, &tr!("settings.designations.renames_it_on_uses", uses = uses.to_string()));
                    }
                }
            } else if r.lost_focus() {
                ui.data_mut(|d| d.remove::<String>(code_id));
                if clash.is_none() && !typed.is_empty() && typed != code {
                    ask = line::<Designationedit>(&EditParams { code: Some(typed.clone()), ..edit(a, &key) });
                }
            }
            r
        })
        .inner;
    if let Some(other) = &clash
        && !ro
        && ui.add(prim::Button::new(&tr!("settings.designations.merge_into_other", other = other.to_string())).small()).clicked()
    {
        ask = merge(a, &key, other);
        ui.data_mut(|d| d.remove::<String>(code_id));
    }
    let _ = cell;
    // Description.
    let desc = e.description.clone().unwrap_or_default();
    let desc_id = egui::Id::unique((&base, "description"));
    let mut dbuf = ui.data(|d| d.get_temp::<String>(desc_id)).unwrap_or_else(|| desc.clone());
    let desc_name = format!("{base}.description");
    let r = control::TextEntry::new(&mut dbuf, &desc_name).width(160.0).read_only(ro).placeholder("—").show(ui);
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(desc_id, dbuf.clone()));
    } else if r.lost_focus() {
        ui.data_mut(|d| d.remove::<String>(desc_id));
        if dbuf.trim() != desc {
            let description = Some(Some(dbuf.trim().to_string()).filter(|d| !d.is_empty()));
            ask = line::<Designationedit>(&EditParams { description, ..edit(a, &key) });
        }
    }
    // Count, default marker and the row's actions.
    ui.horizontal(|ui| {
        let n = e.devices;
        let shown = n.to_string();
        let hint = if unused { tr!("settings.designations.unused") } else { "" };
        let d = control::Decor { hint, ..control::Decor::default() };
        let _ = control::read_text(ui, &shown, d, &format!("{base}.count")).on_hover_text(uses.as_str());
        if e.default {
            let r = prim::pill(ui, "\u{25cf} default", Tone::Neutral).on_hover_text(tr!("settings.designations.the_project_default"));
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{base}.default")));
        }
    });
    if ro {
        ui.label("");
        return ask;
    }
    ui.menu_button(egui::RichText::new("\u{22ef}").color(ecad_widgets::color(ecad_widgets::SHELL.text_2)), |ui| {
        if !e.default && ui.button(tr!("settings.designations.make_default")).clicked() {
            let mut p = ProjectpropsParams::default();
            p.set_field(a.word(), Some(code.to_string()));
            ask = ecad_engine::commands::line::<Projectprops>(&p).ok();
            ui.close();
        }
        ui.add_enabled(false, egui::Button::new(tr!("settings.designations.show_devices")))
            .on_disabled_hover_text(tr!("inspector.device.not_available_yet"));
        ui.menu_button(tr!("settings.designations.merge_into"), |ui| {
            ui.label(small(
                ui,
                &tr!("settings.designations.moves_uses_from_code_then_removes", uses = uses.to_string(), code = code.to_string()),
                true,
            ));
            for other in entries.iter().filter(|o| o.key != e.key) {
                let oc = other.code.as_str();
                let od = other.description.as_deref().unwrap_or_default();
                let label = if od.is_empty() { oc.to_string() } else { format!("{oc}   {od}") };
                if ui.button(label).clicked() {
                    ask = merge(a, &key, &other.key);
                    ui.close();
                }
            }
        })
        .response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::MenuItem, true, MERGE_PICKER));
        let refusal =
            tr!("settings.designations.code_is_used_by_uses_give", code = code.to_string(), uses = uses.to_string(), a = a.word().to_string());
        let r = ui.add_enabled(unused, egui::Button::new(tr!("cables.editor.remove"))).on_disabled_hover_text(refusal);
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, unused, format!("{base}.remove")));
        if r.clicked() {
            ask = line::<Designationremove>(&RemoveParams { aspect: Some(a), key: Some(key.clone()), ..RemoveParams::default() });
            ui.close();
        }
    });
    ask
}

/// A code as typed, with its sign, for comparing with the list (the command checks it again).
fn normal(a: Aspect, t: &str) -> String {
    let t = t.trim();
    if t.starts_with(a.sign()) { t.to_string() } else { format!("{}{t}", a.sign()) }
}
