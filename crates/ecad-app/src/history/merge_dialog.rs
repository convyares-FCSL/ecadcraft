//! The merge dialog and the question an undo of a merge stops at.
//! The dialog shows the `merge {preview: true}` reply; each choice asks for the preview
//! again with the choices so far (the prepared merge is kept, so nothing is read from the file
//! again), and Merge runs `merge {from, into, choices, close}`: one merge step.
//!
//! Nothing is preselected: Merge is enabled when every conflict has a choice;
//! Keep main for all / Keep branch for all fill every unanswered conflict that offers it.
//!
//! Update map: built from the preview when opened; changed only by its own choices (a new
//! preview); every other change does nothing while it is open (it is modal over the target).

use ecad_text_macros::tr;
use std::collections::BTreeMap;

use ecad_engine::history::merging::{ChoiceParam, MergeParams};
use ecad_engine::history::replies::{ChoiceWord, ConflictChoice, MergeConflict, MergePreview, TypedChoice};
use ecad_model::merge::state::ConflictKind;
use ecad_widgets::control::TextEntry;
use ecad_widgets::dialog::{Dialog, action};
use ecad_widgets::prim::{self, Button, Checkbox, Kind, Radio, Tone};
use ecad_widgets::tokens::{size, space};
use eframe::egui;

/// Changes listed before Show all.
pub(crate) const CHANGES_SHOWN: usize = 20;
/// The undo-merge question's window id.
pub(crate) const UNDO_MERGE_ID: &str = "ecad.undomerge";

/// The merge a dialog is for: a branch, and the branch it goes into (default its parent).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeTarget {
    /// The branch merged: its ID or name.
    pub from: String,
    /// The branch it goes into: its ID or name.
    pub into: Option<String>,
}

impl MergeTarget {
    /// `from` into `into` (default `from`'s parent).
    pub fn new(from: impl Into<String>, into: Option<String>) -> Self {
        Self { from: from.into(), into }
    }

    /// The merge's parameters with no choices.
    pub fn params(&self) -> MergeParams {
        MergeParams { from: self.from.clone(), into: self.into.clone(), ..MergeParams::default() }
    }
}

/// What the dialog asks the app to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Out {
    /// Ask for the preview again with these parameters (choices changed).
    Preview(MergeParams),
    /// Run the merge with these parameters.
    Merge(MergeParams),
    /// Close without writing.
    Cancel,
}

/// The footer's buttons.
enum Footer {
    /// Close branch, when the merge brings nothing.
    CloseBranch,
    /// Merge or Update.
    Merge,
    Cancel,
}

/// The dialog's state.
#[derive(Debug, Clone, PartialEq)]
pub struct MergeDialog {
    pub target: MergeTarget,
    /// The latest preview.
    pub preview: MergePreview,
    /// Choices so far, by conflict ID.
    pub choices: BTreeMap<String, ConflictChoice>,
    /// Text typed in Edit fields, by conflict ID.
    pub edits: BTreeMap<String, String>,
    pub close_branch: bool,
    pub show_all: bool,
    /// Said first when the merge switches branch (`This switches to main …`).
    pub switch_note: Option<String>,
    pub error: Option<String>,
}

impl MergeDialog {
    /// A dialog for `target` with its first preview.
    pub fn new(target: MergeTarget, preview: MergePreview, switch_note: Option<String>) -> Self {
        Self { target, preview, choices: BTreeMap::new(), edits: BTreeMap::new(), close_branch: true, show_all: false, switch_note, error: None }
    }

    /// The parameters of a preview or merge with the choices so far.
    pub fn params(&self, preview: bool) -> MergeParams {
        let choices = (!self.choices.is_empty()).then(|| self.choices.iter().map(|(id, c)| (id.clone(), ChoiceParam::from(c))).collect());
        let close = (!preview && !self.preview.update).then_some(self.close_branch);
        MergeParams { choices, preview: preview.then_some(true), close, ..self.target.params() }
    }

    /// Fill every unanswered conflict that offers `word` with it.
    fn all(&mut self, word: ChoiceWord) {
        let choice = ConflictChoice::Word(word);
        for c in &self.preview.conflicts {
            if !self.choices.contains_key(&c.id) && c.choices.contains(&choice) {
                self.choices.insert(c.id.clone(), choice.clone());
            }
        }
    }

    /// The dialog.
    pub fn show(&mut self, ctx: &egui::Context) -> Option<Out> {
        let p = self.preview.clone();
        let update = p.update;
        let unanswered = p.unanswered.len();
        let main_word = if update { p.from.clone() } else { p.into.clone() };
        let branch_word = if update { tr!("history.merge_dialog.this_branch") } else { "branch" };
        // Why Merge cannot be pressed yet, if it cannot.
        let blocked = if let Some(pr) = &p.problem {
            Some(pr.clone())
        } else if unanswered > 0 {
            Some(tr!(
                "history.merge_dialog.choose_for_unanswered_first_or_use",
                unanswered = tr!("history.merge_dialog.n_conflict", n = unanswered as u64),
                main_word = main_word.to_string(),
                branch_word = branch_word.to_string()
            ))
        } else {
            None
        };
        let shown = Dialog::new(egui::Id::unique("ecad.merge"), &p.title, "ecad.merge.dialog").medium().show(
            ctx,
            |ui| self.body(ui, &p),
            |ui| {
                // Laid right to left: the primary first.
                if p.nothing {
                    if !update && action(ui, tr!("history.merge_dialog.close_branch"), Kind::Primary, "ecad.merge.close", None).clicked() {
                        return Some(Footer::CloseBranch);
                    }
                    return action(ui, tr!("agent.undo_session.cancel"), Kind::Secondary, "ecad.merge.cancel", None)
                        .clicked()
                        .then_some(Footer::Cancel);
                }
                let label = if update { tr!("history.merge_dialog.update") } else { tr!("agent.busy.merge") };
                if action(ui, label, Kind::Primary, "ecad.merge.ok", blocked.as_deref()).clicked() {
                    return Some(Footer::Merge);
                }
                action(ui, tr!("agent.undo_session.cancel"), Kind::Secondary, "ecad.merge.cancel", None).clicked().then_some(Footer::Cancel)
            },
        );
        match shown.footer {
            Some(Footer::CloseBranch) => Some(Out::Merge(MergeParams { close: Some(true), ..self.target.params() })),
            // Its parameters are made after the body's choices of this frame.
            Some(Footer::Merge) => Some(Out::Merge(self.params(false))),
            Some(Footer::Cancel) => Some(Out::Cancel),
            None if shown.closed => Some(Out::Cancel),
            None => shown.body,
        }
    }

    /// The dialog's body: the header, the conflicts with their choices, the changes and what
    /// happens after. Returns a new preview when a choice changed.
    fn body(&mut self, ui: &mut egui::Ui, p: &MergePreview) -> Option<Out> {
        let mut out = None;
        let update = p.update;
        let from = p.from.clone();
        let (main_word, branch_word) =
            if update { (from.clone(), tr!("history.merge_dialog.this_branch").to_string()) } else { (p.into.clone(), "branch".to_string()) };
        ui.spacing_mut().item_spacing.y = space::XXS;
        if let Some(n) = &self.switch_note {
            prim::body(ui, n, true);
        }
        let head = prim::body(ui, &p.header, true);
        prim::author_id(&head, "ecad.merge");
        prim::body(ui, &p.counts, false);
        if p.nothing {
            let what = if update {
                tr!("history.merge_dialog.this_branch_already_has_from_s", from = from.to_string())
            } else {
                tr!("history.merge_dialog.from_has_no_changes_since_ancestor", from = from.to_string(), ancestor = p.ancestor.to_string())
            };
            prim::body(ui, &what, false);
            return None;
        }
        let conflicts = &p.conflicts;
        egui::ScrollArea::vertical().id_salt("ecad.merge.body").max_height(BODY_HEIGHT).show(ui, |ui| {
            if !conflicts.is_empty() {
                ui.add_space(space::S);
                ui.horizontal(|ui| {
                    prim::caption(ui, &tr!("history.merge_dialog.conflicts_count", count = conflicts.len().to_string()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let all_branch = tr!("history.merge_dialog.keep_branch_word_for_all", branch_word = branch_word.to_string());
                        let b = ui.add(Button::new(&all_branch).small());
                        prim::author_id(&b, "ecad.merge.allbranch");
                        if b.clicked() {
                            self.all(ChoiceWord::Branch);
                            out = Some(Out::Preview(self.params(true)));
                        }
                        let all_main = tr!("history.merge_dialog.keep_main_word_for_all", main_word = main_word.to_string());
                        let m = ui.add(Button::new(&all_main).small());
                        prim::author_id(&m, "ecad.merge.allmain");
                        if m.clicked() {
                            self.all(ChoiceWord::Main);
                            out = Some(Out::Preview(self.params(true)));
                        }
                    });
                });
            }
            for c in conflicts {
                let id = c.id.clone();
                ui.add_space(space::XS);
                let n = prim::note(ui, &format!("\u{25b2} {}", c.text), Tone::Warning);
                prim::author_id(&n, &format!("ecad.merge.conflict.{id}"));
                if matches!(c.kind, ConflictKind::Value | ConflictKind::Removed | ConflictKind::Order) {
                    // Half the width each, so that a long value leaves room for the other.
                    ui.columns(2, |sides| {
                        for (ui, (word, value)) in sides.iter_mut().zip([(main_word.as_str(), &c.main), (&branch_word, &c.branch)]) {
                            ui.horizontal_top(|ui| {
                                ui.add_space(space::L);
                                prim::body(ui, &format!("{word}: {value}"), true);
                            });
                        }
                    });
                }
                let chosen = self.choices.get(&id).cloned();
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(space::L);
                    for w in &c.choices {
                        let word = match w {
                            ConflictChoice::Word(word) => *word,
                            ConflictChoice::Value(_) => {
                                // Edit: a field prefilled with the branch's value.
                                let mut typed = self.edits.get(&id).cloned().unwrap_or_else(|| c.branch.clone());
                                let on = matches!(chosen, Some(ConflictChoice::Value(_)));
                                let edit = Radio::new(on, tr!("commands.actions.edit")).show(ui);
                                prim::author_id(&edit, &format!("ecad.merge.conflict.{id}.edit"));
                                let picked = edit.clicked();
                                let value_id = format!("ecad.merge.conflict.{id}.value");
                                let r = TextEntry::new(&mut typed, tr!("commands.actions.edit")).author_id(&value_id).width(EDIT_WIDTH).show(ui);
                                let typed_done = r.lost_focus() && on;
                                self.edits.insert(id.clone(), typed.clone());
                                if picked || typed_done {
                                    self.choices.insert(id.clone(), ConflictChoice::Value(TypedChoice { value: typed }));
                                    out = Some(Out::Preview(self.params(true)));
                                }
                                continue;
                            }
                        };
                        let (label, name) = match word {
                            ChoiceWord::Main => (tr!("history.merge_dialog.keep_main_word", main_word = main_word.to_string()), "main"),
                            ChoiceWord::Branch => (tr!("history.merge_dialog.keep_branch_word", branch_word = branch_word.to_string()), "branch"),
                            ChoiceWord::Bringback => (tr!("history.merge_dialog.bring_it_back").to_string(), "bringback"),
                            ChoiceWord::Loose => (
                                if c.drop_unconnects {
                                    tr!("history.merge_dialog.leave_unconnected").to_string()
                                } else {
                                    tr!("history.merge_dialog.leave_it_out").to_string()
                                },
                                "loose",
                            ),
                            ChoiceWord::RenumberMain => (cap(&c.main), "renumber"),
                            ChoiceWord::RenumberBranch => (cap(&c.branch), "renumber"),
                            // The third choice of a tag conflict.
                            ChoiceWord::One => (one_label(c).to_string(), "one"),
                        };
                        let on = chosen.as_ref() == Some(w);
                        let radio = Radio::new(on, &label).show(ui);
                        prim::author_id(&radio, &format!("ecad.merge.conflict.{id}.{name}"));
                        if radio.clicked() {
                            self.choices.insert(id.clone(), w.clone());
                            out = Some(Out::Preview(self.params(true)));
                        }
                    }
                    // Make them one, greyed with the reason when they cannot be one.
                    if let Some(u) = &c.unavailable {
                        let one = ui.add_enabled_ui(false, |ui| Radio::new(false, one_label(c)).show(ui)).inner;
                        prim::author_id(&one, &format!("ecad.merge.conflict.{id}.one"));
                        one.on_disabled_hover_text(&u.why);
                        prim::note(ui, &u.why, Tone::Neutral);
                    }
                });
            }
            let changes = &p.changes;
            ui.add_space(space::S);
            let whose = if update { from.to_uppercase() } else { tr!("history.merge_dialog.the_branch").to_string() };
            prim::caption(ui, &tr!("history.merge_dialog.changes_from_whose_count", whose = whose.to_string(), count = changes.len().to_string()));
            let shown = if self.show_all { changes.len() } else { changes.len().min(CHANGES_SHOWN) };
            for ch in changes.iter().take(shown) {
                let page = ch.page.as_ref().map(|p| tr!("history.merge_dialog.page_p", p = p.to_string())).unwrap_or_default();
                ui.horizontal(|ui| {
                    prim::body(ui, &format!("{} {}", ch.sign, ch.text), false);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        prim::body(ui, &page, true);
                    });
                });
            }
            if changes.len() > shown {
                ui.horizontal(|ui| {
                    prim::body(ui, &tr!("history.merge_dialog.shown_more", shown = (changes.len() - shown).to_string()), true);
                    let all = ui.add(Button::new(tr!("history.merge_dialog.show_all")).kind(Kind::Quiet).small());
                    prim::author_id(&all, "ecad.merge.showall");
                    if all.clicked() {
                        self.show_all = true;
                    }
                });
            }
        });
        ui.add_space(space::S);
        prim::caption(ui, tr!("history.merge_dialog.after_the_merge"));
        prim::body(ui, &p.after, true);
        if !update {
            let label = tr!("history.merge_dialog.close_branch_from_after_merging", from = from.to_string());
            let close = Checkbox::new(&mut self.close_branch, &label).show(ui);
            prim::author_id(&close, "ecad.merge.close");
        }
        if let Some(e) = &self.error {
            prim::note(ui, e, Tone::Error);
        }
        out
    }
}

/// The height of the scrolled part of the merge dialog: conflicts and changes.
const BODY_HEIGHT: f32 = size::DIALOG_S;
/// The width of an Edit choice's field.
const EDIT_WIDTH: f32 = size::LABEL_COLUMN + size::CONTROL;

/// Make them one's label: a cable or a device.
fn one_label(c: &MergeConflict) -> &'static str {
    if c.cable { tr!("history.merge_dialog.make_them_one_cable") } else { tr!("history.merge_dialog.make_them_one_device") }
}

fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or_else(String::new, |f| f.to_uppercase().collect::<String>() + c.as_str())
}

/// The question a plain undo of a merge stops at: `Some(true)` to undo it.
pub(crate) fn undo_merge(ctx: &egui::Context, question: &str) -> Option<bool> {
    let update = question.contains("Undo the update?");
    let title = if update { tr!("history.merge_dialog.undo_the_update") } else { tr!("history.merge_dialog.undo_the_merge") };
    let shown = Dialog::new(egui::Id::unique(UNDO_MERGE_ID), title, UNDO_MERGE_ID).small().show(
        ctx,
        |ui| prim::body(ui, question, false),
        |ui| {
            if action(
                ui,
                if update { tr!("history.merge_dialog.undo_update") } else { tr!("history.merge_dialog.undo_merge") },
                Kind::Danger,
                "ecad.undomerge.ok",
                None,
            )
            .clicked()
            {
                Some(true)
            } else if action(ui, tr!("agent.undo_session.cancel"), Kind::Secondary, "ecad.undomerge.cancel", None).clicked() {
                Some(false)
            } else {
                None
            }
        },
    );
    shown.footer.or(shown.closed.then_some(false))
}
