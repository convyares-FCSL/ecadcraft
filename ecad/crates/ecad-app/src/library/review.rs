//! "Before saving": the drawer's body after Save of an edit.
//! One row per placed copy (`symbolimpact`'s rows): its tag, page, what changes there and the
//! outcome, a tick per row (a clashing row cannot be ticked), and the choice Update all · Update
//! selected · Save as a new symbol. Update selected is pre-selected when any row clashes.
//! Save writes `symboledit` with the choice, one transaction.
//!
//! Compare is the same body for one copy, with no Save.

use ecad_electrical::symbols::builder::ImpactReply;
use ecad_text_macros::tr;
use eframe::egui::{self, Color32, RichText};
use serde_json::{Value, json};

/// Element names.
pub const BODY: &str = "drawer.symbol-review";
pub const HEADER: &str = "drawer.symbol-review.header";
pub const SAVE: &str = "drawer.symbol-review.save";
pub const BACK: &str = "drawer.symbol-review.back";
pub const BUILTINS: &str = "drawer.symbol-review.builtins";
pub const CLOSE: &str = "drawer.symbol-review.close";
pub const UPDATE: &str = "drawer.symbol-review.update";
pub const REFUSAL: &str = "drawer.symbol-review.refusal";
/// The drawer's tab while the review shows.
pub const TAB: &str = "Before saving";
pub(crate) const COMPARE_TAB: &str = "Compare";

/// The three choices.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    All,
    Selected,
    New,
}

impl Choice {
    pub fn word(self) -> &'static str {
        match self {
            Choice::All => "all",
            Choice::Selected => "selected",
            Choice::New => "new",
        }
    }
}

/// One placed copy's row.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub rep: ecad_model::RepresentationId,
    pub tag: String,
    pub page_number: String,
    pub changes: Vec<String>,
    pub clash: Option<String>,
    pub builtin: bool,
    pub checked: bool,
    /// The device's description, read from the project after the review is made.
    pub description: String,
}

impl Row {
    /// The line on what changes there (`Point 3 added · A2 moves 2.5 mm, wire 24V-05 follows`).
    pub fn line(&self) -> String {
        match &self.clash {
            Some(c) => c.clone(),
            None if self.changes.is_empty() => tr!("library.review.nothing_changes_there").into(),
            None => self.changes.join(" · "),
        }
    }
}

/// The review's state.
#[derive(Debug, Clone, PartialEq)]
pub struct Review {
    pub name: String,
    pub version: u64,
    pub pages: u64,
    pub rows: Vec<Row>,
    pub choice: Choice,
    /// An edited built-in: "Also update the N placed built-in copies".
    pub builtins: bool,
    pub builtin_edit: bool,
    /// The content and `definition` the edit saves.
    params: Value,
    /// Save's refusal.
    pub refusal: Option<String>,
    /// Compare: one copy, no Save.
    pub compare: bool,
}

impl Review {
    /// The review of `symbolimpact`'s answer `v` for the edit `params`.
    pub fn of(v: &ImpactReply, params: Value, builtin_edit: bool, name: &str) -> Self {
        let rows: Vec<Row> = v
            .rows
            .iter()
            .map(|r| Row {
                rep: r.rep,
                tag: r.tag.clone(),
                // The copy's place (page and zone) when it can be located, else its page.
                page_number: Some(r.place.clone()).filter(|p| !p.is_empty() && !p.contains('?')).unwrap_or_else(|| r.page_number.clone()),
                changes: r.changes.clone(),
                checked: r.clash.is_none() && !r.builtin,
                description: String::new(),
                clash: r.clash.clone(),
                builtin: r.builtin,
            })
            .collect();
        let clashes = rows.iter().any(|r| r.clash.is_some());
        Review {
            name: name.to_string(),
            version: v.version,
            pages: u64::try_from(v.pages).unwrap_or(u64::MAX),
            rows,
            choice: if clashes { Choice::Selected } else { Choice::All },
            builtins: false,
            builtin_edit,
            params,
            refusal: None,
            compare: false,
        }
    }

    /// Fill each row's device description from `doc`.
    pub fn describe(&mut self, doc: &ecad_model::Document) {
        for r in &mut self.rows {
            if let Some(ecad_model::Subject::Device(c)) = doc.representations().get(&r.rep).map(|x| x.subject) {
                r.description = ecad_electrical::devices::tags::description(doc, c);
            }
        }
    }

    /// Keep only copy `rep`'s row (Compare).
    pub fn only(&mut self, rep: ecad_model::RepresentationId) {
        self.rows.retain(|r| r.rep == rep);
    }

    pub fn clashes(&self) -> usize {
        self.rows.iter().filter(|r| r.clash.is_some()).count()
    }

    fn builtin_rows(&self) -> usize {
        self.rows.iter().filter(|r| r.builtin).count()
    }

    /// The header: `Coil v3 → v4 · 12 placed copies on 7 pages · 2 would clash`.
    pub fn header(&self) -> String {
        let from = self.version.saturating_sub(1);
        let n = self.rows.len();
        let mut h = if self.builtin_edit {
            tr!("library.review.name_built_in_project_copy_v", name = self.name.to_string(), version = self.version.to_string())
        } else {
            tr!("library.review.name_v_from_v_version", name = self.name.to_string(), from = from.to_string(), version = self.version.to_string())
        };
        h.push_str(&tr!(
            "library.review.copies_on_pages",
            copies = tr!("library.review.n_placed_copy", n = n as u64),
            pages = tr!("library.review.n_page", n = self.pages)
        ));
        let c = self.clashes();
        if c > 0 {
            h.push_str(&tr!("library.review.c_would_clash", c = c.to_string()));
        }
        h
    }

    /// The outcome of a row under the choice: `Updated`, or keeps its version.
    pub fn outcome(&self, r: &Row) -> (String, bool) {
        let updated = match self.choice {
            Choice::All => r.clash.is_none() && (!r.builtin || self.builtins),
            Choice::Selected => r.checked && r.clash.is_none(),
            Choice::New => false,
        };
        if updated {
            (tr!("library.review.updated").into(), true)
        } else if self.choice == Choice::New {
            (tr!("library.review.unchanged").into(), false)
        } else {
            (tr!("library.review.keeps_v_version_update_available", version = (self.version.saturating_sub(1).max(1)).to_string()), false)
        }
    }

    /// Why Save cannot be pressed, if it cannot.
    pub fn save_refusal(&self) -> Option<String> {
        if self.choice == Choice::All && self.clashes() > 0 {
            return Some(tr!("library.review.update_all_is_off_while_a").into());
        }
        None
    }

    /// `symboledit`'s parameters for the choice.
    pub fn edit_params(&self) -> Value {
        let mut p = self.params.clone();
        p["update"] = json!(self.choice.word());
        if self.choice == Choice::Selected {
            p["copies"] = json!(self.rows.iter().filter(|r| r.checked && r.clash.is_none()).map(|r| r.rep.hex()).collect::<Vec<_>>());
        }
        p["builtins"] = json!(self.builtins);
        p
    }
}

/// What the drawer's review asks of the window.
#[derive(Debug, Clone, PartialEq)]
pub enum Act {
    Save,
    /// Back to the drawing (the review closes, the draft stays).
    Back,
    /// Go to that copy (Back returns).
    GoTo(ecad_model::RepresentationId),
    /// Compare: update this copy.
    Update(ecad_model::RepresentationId),
    Close,
}

fn c32(c: ecad_model::palette::Color) -> Color32 {
    ecad_widgets::color(c)
}

/// The review's body in the drawer.
pub fn show(ui: &mut egui::Ui, r: &mut Review, writable: bool) -> Vec<Act> {
    let shell = ecad_widgets::SHELL;
    let mut acts = Vec::new();
    // "Before saving", what the edit reaches, and the choice with Save at
    // the right of the same line.
    ui.horizontal(|ui| {
        let title = if r.compare { tr!("history.panel.compare") } else { tr!("library.review.before_saving") };
        ui.label(RichText::new(title).font(ecad_widgets::fonts::font(ui.ctx(), ecad_widgets::tokens::ui_type::TITLE)).color(c32(shell.text)));
        ui.label(RichText::new(r.header()).color(c32(shell.text_2))).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, HEADER));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if r.compare {
                let c = ui.add(ecad_widgets::prim::Button::new(tr!("developer.debugger.close")).kind(ecad_widgets::prim::Kind::Quiet).small());
                c.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crate::text::label(CLOSE)));
                if c.clicked() {
                    acts.push(Act::Close);
                }
            } else {
                choice_row(ui, r, writable, &mut acts);
            }
        });
    });
    ui.add_space(ecad_widgets::tokens::space::S);
    if let Some(e) = &r.refusal {
        ui.label(RichText::new(e).color(c32(shell.error)).small()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, REFUSAL));
    }
    if r.builtin_edit && !r.compare && r.builtin_rows() > 0 {
        let label = tr!("library.review.also_update_the_r_placed_built", r = r.builtin_rows().to_string());
        let resp = ui.checkbox(&mut r.builtins, label);
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, r.builtins, BUILTINS));
    }
    let weak = c32(shell.text_2);
    let ok = c32(shell.ok);
    let warn = c32(shell.warning);
    let error = c32(shell.error);
    let choice = r.choice;
    let rows: Vec<(usize, Row)> = r.rows.iter().cloned().enumerate().collect();
    let table_h = (ui.available_height() - if r.compare { 0.0 } else { 26.0 }).max(40.0);
    egui::ScrollArea::vertical().id_salt("drawer.symbol-review.scroll").max_height(table_h).auto_shrink([false, true]).show(ui, |ui| {
        egui::Grid::new("drawer.symbol-review.grid").num_columns(5).striped(true).spacing([16.0, 4.0]).show(ui, |ui| {
            ui.label("");
            for h in
                [tr!("commands.actions.device"), tr!("cables.detail.page"), tr!("library.review.what_changes_there"), tr!("library.review.outcome")]
            {
                ui.label(RichText::new(h).small().color(weak));
            }
            ui.end_row();
            for (i, row) in rows {
                let name = format!("{BODY}.row.{}", row.rep.hex());
                if r.compare {
                    ui.label("");
                } else {
                    let can = row.clash.is_none() && choice == Choice::Selected;
                    let mut checked = row.checked && row.clash.is_none();
                    let tip = row.clash.as_ref().map(|_| tr!("library.review.move_or_remove_the_wire_first").to_string());
                    let cb = ui.add_enabled(can, egui::Checkbox::without_text(&mut checked));
                    let cb = match tip {
                        Some(t) => cb.on_disabled_hover_text(t),
                        None => cb,
                    };
                    cb.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, can, checked, format!("{name}.check")));
                    if let Some(x) = r.rows.get_mut(i) {
                        x.checked = checked;
                    }
                }
                let shown = if row.description.is_empty() { row.tag.clone() } else { format!("{} {}", row.tag, row.description) };
                let tag = ui.add(egui::Label::new(RichText::new(shown).strong()).sense(egui::Sense::click()));
                tag.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, &name));
                if tag.clicked() {
                    acts.push(Act::GoTo(row.rep));
                }
                ui.label(RichText::new(&row.page_number).small());
                ui.horizontal(|ui| {
                    if row.clash.is_some() {
                        let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(ecad_widgets::tokens::space::M), egui::Sense::hover());
                        ui.painter().circle_filled(rect.center(), 4.0, error);
                    }
                    ui.label(RichText::new(row.line()).small().color(if row.clash.is_some() { error } else { c32(shell.text) }));
                });
                let (text, updated) = if r.compare {
                    (
                        if row.clash.is_some() {
                            tr!("library.review.would_clash").to_string()
                        } else {
                            tr!("library.review.can_be_updated").to_string()
                        },
                        row.clash.is_none(),
                    )
                } else {
                    r.outcome(&row)
                };
                ui.label(RichText::new(text).small().color(if updated { ok } else { warn }));
                if r.compare && row.clash.is_none() && writable {
                    let u = ui.add(ecad_widgets::prim::Button::new(tr!("history.merge_dialog.update")).small());
                    u.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, UPDATE));
                    if u.clicked() {
                        acts.push(Act::Update(row.rep));
                    }
                }
                ui.end_row();
            }
        });
    });
    if !r.compare {
        let note =
            if r.choice == Choice::New { tr!("library.review.a_new_symbol_needs_a_key") } else { tr!("library.review.a_placed_symbol_that_is_not") };
        ui.label(RichText::new(note).small().color(c32(ecad_widgets::SHELL.text_3)));
    }
    acts
}

/// The choice as one pill of three, then Back and Save, laid out right to left.
fn choice_row(ui: &mut egui::Ui, r: &mut Review, writable: bool, acts: &mut Vec<Act>) {
    let why = if writable { r.save_refusal() } else { Some(tr!("library.details.writes_are_off_for_this_project").to_string()) };
    let n = r.rows.len();
    let picked = r.rows.iter().filter(|x| x.checked && x.clash.is_none()).count();
    let words = match r.choice {
        Choice::All => tr!("library.review.save_and_update_n", n = n.to_string()),
        Choice::Selected => tr!("library.review.save_and_update_picked", picked = picked.to_string()),
        Choice::New => tr!("library.review.save_as_a_new_symbol").to_string(),
    };
    let mut save = ecad_widgets::prim::Button::new(&words).kind(ecad_widgets::prim::Kind::Primary).small();
    if let Some(w) = &why {
        save = save.disabled(w);
    }
    let sv = ui.add(save);
    sv.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, why.is_none(), crate::text::label(SAVE)));
    if sv.clicked() && why.is_none() {
        acts.push(Act::Save);
    }
    let back = ui.add(ecad_widgets::prim::Button::new(tr!("library.review.back_to_the_drawing")).kind(ecad_widgets::prim::Kind::Quiet).small());
    back.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, BACK));
    if back.clicked() {
        acts.push(Act::Back);
    }
    ui.add_space(ecad_widgets::tokens::space::M);
    for (c, label) in [
        (Choice::New, tr!("library.review.save_as_a_new_symbol").to_string()),
        (Choice::Selected, tr!("library.review.update_selected_picked", picked = picked.to_string())),
        (Choice::All, tr!("library.review.update_all_n", n = n.to_string())),
    ] {
        let off = c == Choice::All && r.clashes() > 0;
        let resp = ui.add_enabled_ui(!off, |ui| ecad_widgets::prim::Chip::new(&label).selected(r.choice == c).show(ui).response).inner;
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, !off, r.choice == c, format!("{BODY}.choice.{}", c.word())));
        if resp.clicked() && !off {
            r.choice = c;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(n: u128, tag: &str, page_number: &str, changes: &[&str], clash: Option<&str>) -> ecad_electrical::symbols::commands::ImpactRow {
        ecad_electrical::symbols::commands::ImpactRow {
            rep: ecad_model::RepresentationId::from(n),
            item: ecad_model::ItemId::from(n),
            page: ecad_model::PageId::from(1),
            page_number: page_number.into(),
            place: String::new(),
            device: ecad_model::DeviceId::from(n),
            tag: tag.into(),
            from: ecad_model::DefinitionId::from(9),
            changes: changes.iter().map(|c| c.to_string()).collect(),
            clash: clash.map(str::to_string),
            builtin: false,
        }
    }

    fn impact() -> ImpactReply {
        ImpactReply {
            name: "Coil".into(),
            version: 4,
            builtin: false,
            copies: 3,
            pages: 2,
            clashes: 1,
            rows: vec![
                row(1, "-K01", "2", &["Point 3 added"], None),
                row(2, "-K02", "2", &[], None),
                row(3, "-K03", "4", &[], Some("Point 2 is removed; wire 105 is attached to it.")),
            ],
            problems: Vec::new(),
        }
    }

    #[test]
    fn a_clash_preselects_update_selected_with_the_clashing_row_unticked() {
        let r = Review::of(&impact(), json!({"definition": "d"}), false, "Coil");
        assert_eq!(r.choice, Choice::Selected);
        assert_eq!(r.header(), "Coil v3 → v4 · 3 placed copies on 2 pages · 1 would clash");
        assert!(r.save_refusal().is_none());
        let p = r.edit_params();
        assert_eq!(p["update"], "selected");
        assert_eq!(p["copies"], json!(["00000000000000000000000000000001", "00000000000000000000000000000002"]));
        let mut all = r.clone();
        all.choice = Choice::All;
        assert!(all.save_refusal().is_some(), "Update all is off while a row clashes");
    }

    #[test]
    fn no_clash_preselects_update_all() {
        let mut v = impact();
        v.rows.pop();
        let r = Review::of(&v, json!({}), false, "Coil");
        assert_eq!(r.choice, Choice::All);
        assert_eq!(r.outcome(&r.rows[0]).0, "Updated");
    }
}
