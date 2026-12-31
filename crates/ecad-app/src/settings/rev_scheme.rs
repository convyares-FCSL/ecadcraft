//! Settings ▸ Lists and release ▸ Revisions: the project's revision scheme, built from one to four stages (numbers or
//! letters, each with a prefix), with a line that shows how the revisions will run. Edited before the first issue;
//! once a revision is issued it is shown, not edited. Save writes it with the other Project info fields, as one
//! `projectprops {"rev_scheme": …}`.
//!
//! This module excludes what a scheme means (`ecad_model::RevScheme`) and the rest of the card.

use crate::AppError;
use ecad_model::{LetterSet, RevKind, RevPrefix, RevScheme, RevStage, StageKindWord, StageWords};
use ecad_text_macros::tr;
use ecad_widgets::control::{TextEntry, Toggle};
use ecad_widgets::prim::{Button, Segmented, Tone};
use ecad_widgets::tokens::space;
use eframe::egui;

/// The stable id of the stages' controls: `<it>.<stage>.<control>` (`ecad.projectprops.scheme.1.prefix`).
pub const SCHEME: &str = "ecad.projectprops.scheme";
/// The stable id of the line that shows how the revisions run.
pub const RUN: &str = "ecad.projectprops.scheme.run";
/// The stable id of the button that adds a stage.
pub const ADD: &str = "ecad.projectprops.scheme.add";

/// One stage as typed.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct StageEdit {
    /// Letters (1) or numbers (0), as the segments are.
    pub(crate) kind: usize,
    pub(crate) prefix: String,
    /// Numbers: the digits, at least.
    pub(crate) digits: String,
    /// Numbers: from 0 (0) or from 1 (1), as the segments are.
    pub(crate) first: usize,
    /// Letters: `–` before `A`.
    pub(crate) dash_first: bool,
    /// Letters: the letters never used, written together.
    pub(crate) skip: String,
}

impl StageEdit {
    /// A new stage: numbers when it is the first, else letters skipping I and O.
    fn new(first_stage: bool) -> Self {
        StageEdit::of(&if first_stage { RevStage::numbers(1, 1) } else { RevStage::letters(false) })
    }

    fn of(s: &RevStage) -> Self {
        let prefix = s.prefix.as_ref().map(|p| p.as_str().to_string()).unwrap_or_default();
        match &s.kind {
            RevKind::Numbers { width, start } => {
                StageEdit { kind: 0, prefix, digits: width.to_string(), first: usize::from(*start != 0), dash_first: false, skip: "IO".into() }
            }
            RevKind::Letters { dash_first, skip } => {
                StageEdit { kind: 1, prefix, digits: "1".into(), first: 1, dash_first: *dash_first, skip: skip.to_string() }
            }
        }
    }

    /// The stage, or why it is not one.
    fn stage(&self) -> Result<RevStage, AppError> {
        let prefix = match self.prefix.trim() {
            "" => None,
            p => Some(RevPrefix::new(p).map_err(|e| AppError::refused(format!("\"{p}\": {e}")))?),
        };
        let words = if self.kind == 0 {
            let width = self.digits.trim().parse::<u8>().map_err(|_| AppError::refused(tr!("settings.rev_scheme.digits_whole")))?;
            StageWords {
                kind: StageKindWord::Numbers,
                prefix,
                width: Some(width),
                start: Some(u32::from(self.first == 1)),
                dash_first: None,
                skip: None,
            }
        } else {
            let skip = LetterSet::parse(&self.skip.to_uppercase()).map_err(|e| AppError::refused(e.to_string()))?;
            StageWords { kind: StageKindWord::Letters, prefix, width: None, start: None, dash_first: Some(self.dash_first), skip: Some(skip) }
        };
        RevStage::try_from(words).map_err(|e| AppError::refused(e.to_string()))
    }
}

/// The scheme as typed in the card.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SchemeEdit {
    pub(crate) stages: Vec<StageEdit>,
}

impl SchemeEdit {
    /// The card's copy of `scheme`.
    pub(crate) fn of(scheme: &RevScheme) -> Self {
        SchemeEdit { stages: scheme.stages.iter().map(StageEdit::of).collect() }
    }

    /// The scheme typed, or why it is not one, in words.
    pub(crate) fn scheme(&self) -> Result<RevScheme, AppError> {
        let stages = self.stages.iter().map(StageEdit::stage).collect::<Result<Vec<_>, _>>()?;
        RevScheme::new(stages).map_err(|e| AppError::refused(e.to_string()))
    }
}

/// The card's scheme rows: each stage's controls, + Stage, and the line that shows how the revisions run.
/// `fixed` is the issued rev that fixes the scheme (shown, not edited); `read_only` a project opened read-only.
pub(crate) fn show(ui: &mut egui::Ui, edit: &mut SchemeEdit, fixed: Option<&str>, read_only: bool) {
    if let Some(rev) = fixed {
        let run = edit.scheme().map(|s| s.example()).unwrap_or_default();
        crate::settings::row(ui, tr!("settings.rev_scheme.scheme"), |ui| ecad_widgets::prim::read_value(ui, &run));
        ecad_widgets::prim::note(ui, &tr!("settings.rev_scheme.fixed", rev = rev.to_string()), Tone::Neutral);
        return;
    }
    let kinds = [tr!("settings.rev_scheme.numbers"), tr!("settings.rev_scheme.letters")];
    let firsts = ["0", "1"];
    let mut remove = None;
    let many = edit.stages.len() > 1;
    for (i, s) in edit.stages.iter_mut().enumerate() {
        let n = i + 1;
        let id = |c: &str| format!("{SCHEME}.{n}.{c}");
        let label = if i == 0 { tr!("settings.rev_scheme.scheme").to_string() } else { String::new() };
        crate::settings::row(ui, &label, |ui| {
            ui.add_enabled_ui(!read_only, |ui| {
                // A column of its own (a wrapped line inside the row's own line would start at the label).
                ui.vertical(|ui| {
                    // One line: a wrapped one puts each control lower than the one before it.
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = space::S;
                        word(ui, &n.to_string());
                        Segmented::new(&mut s.kind, &kinds).name(&id("kind")).show(ui);
                        let prefix = tr!("settings.rev_scheme.prefix");
                        word(ui, prefix);
                        TextEntry::new(&mut s.prefix, prefix).author_id(&id("prefix")).width(44.0).char_limit(4).show(ui);
                        ui.add_space(space::S);
                        if s.kind == 0 {
                            let digits = tr!("settings.rev_scheme.digits");
                            word(ui, digits);
                            TextEntry::new(&mut s.digits, digits).author_id(&id("digits")).width(34.0).char_limit(1).show(ui);
                            ui.add_space(space::S);
                            word(ui, tr!("settings.rev_scheme.first"));
                            Segmented::new(&mut s.first, &firsts).name(&id("first")).show(ui);
                        } else {
                            let dash = tr!("settings.rev_scheme.dash_first");
                            Toggle::new(&mut s.dash_first, dash).author_id(&id("dash")).show(ui);
                            word(ui, dash);
                            let skip = tr!("settings.rev_scheme.skip");
                            word(ui, skip);
                            TextEntry::new(&mut s.skip, skip).author_id(&id("skip")).width(64.0).show(ui);
                            ui.add_space(space::S);
                        }
                        if many {
                            let x = ui.add(Button::new("\u{d7}").small()).on_hover_text(tr!("settings.rev_scheme.remove", n = n.to_string()));
                            ecad_widgets::prim::author_id(&x, &id("remove"));
                            if x.clicked() {
                                remove = Some(i);
                            }
                        }
                    });
                });
            });
        });
    }
    if let Some(i) = remove {
        edit.stages.remove(i);
    }
    if edit.stages.len() < ecad_model::document::rev::MAX_STAGES && !read_only {
        crate::settings::row(ui, "", |ui| {
            let add = ui.add(Button::new(tr!("settings.rev_scheme.add_stage")).small());
            ecad_widgets::prim::author_id(&add, ADD);
            if add.clicked() {
                edit.stages.push(StageEdit::new(edit.stages.is_empty()));
            }
        });
    }
    match edit.scheme() {
        Ok(s) => {
            let run = s.example();
            crate::settings::row(ui, tr!("settings.rev_scheme.revisions_run"), |ui| {
                let r = ecad_widgets::prim::read_value(ui, &run);
                ecad_widgets::prim::author_id(&r, RUN);
            });
        }
        Err(why) => {
            crate::settings::row(ui, tr!("settings.rev_scheme.revisions_run"), |ui| {
                let r = ecad_widgets::prim::note(ui, &why.to_string(), Tone::Warning);
                ecad_widgets::prim::author_id(&r, RUN);
            });
        }
    }
    ecad_widgets::prim::note(ui, tr!("settings.rev_scheme.note"), Tone::Neutral);
}

/// A word in a stage's line, which wraps between its controls: one line of its own (a wrapping label would take the
/// rest of the line and push the controls under it).
fn word(ui: &mut egui::Ui, words: &str) {
    let font = ecad_widgets::fonts::font(ui.ctx(), ecad_widgets::tokens::ui_type::BODY);
    let ink = ecad_widgets::color(ecad_widgets::SHELL.text_2);
    ui.add(egui::Label::new(egui::RichText::new(words).font(font).color(ink)).extend());
}
