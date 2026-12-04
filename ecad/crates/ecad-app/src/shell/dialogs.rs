//! The app's modal questions: the close question, the file dialog, the issue question, Renumber,
//! merge, and the symbol search window.

use crate::commands::run::with_param;
use crate::shell;
use crate::shell::app::*;
use cadcraft_ui_egui::i18n;
use ecad_widgets::dialog::{Dialog, action};
use ecad_widgets::prim::{self, Kind, Tone};
use eframe::egui::{self};
use serde_json::json;

impl App {
    /// The symbol search window: its rows and second step are read from the project
    /// only when the query, the pick or a device, page or setting changed (search.rs's update
    /// map); a chosen row starts Place Symbol with it.
    pub(crate) fn symbol_search(&mut self, ctx: &egui::Context) {
        if !self.search.open {
            return;
        }
        let (project, session, finder, serial) = (&self.project, &mut self.cad.session, &mut self.search, self.seen.project_serial);
        let q = finder.query.clone();
        // Both are copies kept under the search's update map (search.rs): a frame reads nothing
        // from the project unless a change touched a device, a page or the settings.
        let read = project.as_ref().and_then(|p| {
            p.read(session, |p, _| {
                let at = Some((serial, p.change_count()));
                let unchanged = |since: u64| p.device_changes_since(since).is_some_and(|t| t.leaves_search());
                let rows = finder.rows_for(at, unchanged, || crate::library::search::rows(Some(p.ledger.document()), &q));
                let choices = finder.choices_for(at, unchanged, |pick| crate::library::search::choices(p, pick));
                (rows, choices)
            })
            .ok()
        });
        let (rows, choices) = match read {
            Some(v) => v,
            None => {
                let rows = finder.rows_for(None, |_| true, || crate::library::search::rows(None, &q));
                (rows, Vec::new())
            }
        };
        if let Some(choice) = finder.show(ctx, &rows, &choices) {
            // Placing happens on the page: from Library, back to Draw.
            self.set_workspace(shell::Workspace::Draw);
            let _ = self.start_choice(&choice);
        }
    }

    /// The provisional question's window: Finalise numbering now, Issue anyway or Cancel.
    pub(crate) fn issue_prompt_window(&mut self, ctx: &egui::Context) {
        let Some((line, text)) = self.dialogs.issue_prompt.clone() else { return };
        let rev = self.dialogs.revisions.as_ref().and_then(|d| d.pending.first().cloned()).unwrap_or_default();
        let title = i18n::format("Issue Rev {rev}", &[("rev", rev.to_string())]);
        let shown = Dialog::new(egui::Id::unique("ecad.issue"), &title, "ecad.issue").small().show(
            ctx,
            |ui| prim::body(ui, &text, false),
            |ui| {
                if action(ui, i18n::t("Finalise numbering now"), Kind::Primary, "ecad.issue.finalise", None).clicked() {
                    Some(1)
                } else if action(ui, i18n::t("Issue anyway"), Kind::Secondary, "ecad.issue.anyway", None).clicked() {
                    Some(2)
                } else if action(ui, i18n::t("Cancel"), Kind::Secondary, "ecad.issue.cancel", None).clicked() {
                    Some(0)
                } else {
                    None
                }
            },
        );
        let chosen = shown.footer.or(shown.closed.then_some(0));
        match chosen {
            Some(1) => {
                self.dialogs.issue_prompt = None;
                self.dialogs.issue_after_finalise = Some(line);
                self.open_renumber(true, false, None);
            }
            Some(2) => {
                self.dialogs.issue_prompt = None;
                let line = with_param(&line, "provisional", json!("issue"));
                let r = self.run_line(&line);
                if let Some(d) = &mut self.dialogs.revisions {
                    d.error = r.clone();
                }
                if r.is_none() {
                    self.open_revisions();
                }
            }
            Some(_) => self.dialogs.issue_prompt = None,
            None => {}
        }
    }

    /// The Renumber dialog per frame: previews on option changes, Apply, go to a row.
    pub(crate) fn renumber_window(&mut self, ctx: &egui::Context) {
        let Some(d) = &mut self.dialogs.renumber else { return };
        match d.show(ctx) {
            Some(crate::devices::renumber_dialog::Out::Preview(a)) => {
                let r = self.renumber_call(a);
                if let Some(d) = &mut self.dialogs.renumber {
                    match r {
                        Ok(r) => {
                            d.preview = r.preview().unwrap_or_default();
                            d.error = None;
                        }
                        Err(e) => d.error = Some(e.to_string()),
                    }
                }
            }
            Some(crate::devices::renumber_dialog::Out::Apply(a)) => match self.renumber_call(a) {
                Ok(_) => {
                    self.dialogs.renumber = None;
                    // Finalise numbering now: the issue follows, its own step.
                    if let Some(line) = self.dialogs.issue_after_finalise.take() {
                        let _ = self.run_line(&line);
                        self.open_revisions();
                    }
                }
                Err(e) => {
                    // A stale preview is computed again.
                    let again = self.dialogs.renumber.as_ref().and_then(|d| d.params(true).ok());
                    let fresh = again.map(|a| self.renumber_call(a));
                    if let Some(d) = &mut self.dialogs.renumber {
                        d.error = Some(e.to_string());
                        if let Some(Ok(r)) = fresh {
                            d.preview = r.preview().unwrap_or_default();
                        }
                    }
                }
            },
            Some(crate::devices::renumber_dialog::Out::Goto(page, at)) => {
                if self.show_page(page).is_ok()
                    && let Ok(st) = self.cad.session.state_mut()
                {
                    let height = st.view().height.clamp(GOTO_MIN_HEIGHT, GOTO_MAX_HEIGHT);
                    let _ = st.set_view(ecad_engine::cad::View { center: ecad_engine::cad::Vec2::new(at[0], at[1]), height, twist: 0.0 });
                }
            }
            Some(crate::devices::renumber_dialog::Out::Cancel) => {
                self.dialogs.renumber = None;
                self.dialogs.issue_after_finalise = None;
            }
            None => {}
        }
    }

    /// The merge dialog and the question an undo of a merge stops at.
    pub(crate) fn merge_windows(&mut self, ctx: &egui::Context) {
        if let Some(d) = &mut self.dialogs.merge {
            match d.show(ctx) {
                Some(crate::history::merge_dialog::Out::Preview(params)) => match self.click::<ecad_engine::history::merging::Merge>(&params) {
                    Ok(ecad_engine::history::replies::MergeReply::Preview(v)) => {
                        if let Some(d) = &mut self.dialogs.merge {
                            d.preview = *v;
                            d.error = None;
                        }
                    }
                    Ok(_) => {
                        if let Some(d) = &mut self.dialogs.merge {
                            d.error = Some(i18n::t("The merge did not answer with its preview.").to_string());
                        }
                    }
                    Err(e) => {
                        if let Some(d) = &mut self.dialogs.merge {
                            d.error = Some(e.to_string());
                        }
                    }
                },
                Some(crate::history::merge_dialog::Out::Merge(params)) => match self.click::<ecad_engine::history::merging::Merge>(&params) {
                    Ok(_) => {
                        self.dialogs.merge = None;
                        self.panel.history.done();
                        self.sync_branch();
                    }
                    Err(e) => {
                        if let Some(d) = &mut self.dialogs.merge {
                            d.error = Some(e.to_string());
                        }
                        self.sync_branch();
                    }
                },
                Some(crate::history::merge_dialog::Out::Cancel) => {
                    // The prepared states are dropped with the dialog.
                    self.dialogs.merge = None;
                    if let Some(p) = self.project.clone() {
                        let _ = p.configure(&mut self.cad.session, ecad_engine::Project::forget_merge);
                    }
                }
                None => {}
            }
        }
        let question = self.project.clone().and_then(|p| p.read(&mut self.cad.session, |p, _| p.asks.merge_undo_question.clone()).ok().flatten());
        if let Some(q) = question {
            match crate::history::merge_dialog::undo_merge(ctx, &q) {
                Some(true) => {
                    let _ = self.run_line("undomerge {}");
                    self.panel.history.invalidate();
                }
                Some(false) => {
                    if let Some(p) = self.project.clone() {
                        let _ = p.configure(&mut self.cad.session, |p| p.asks.merge_undo_question = None);
                    }
                }
                None => {}
            }
        }
    }

    pub(crate) fn dialogs(&mut self, ctx: &egui::Context) {
        if self.dialogs.recovery.is_some() {
            self.recovery_dialog(ctx);
        } else if let Some(h) = &self.files.held {
            self.close_dialog(ctx, h.title.clone(), h.changes);
        } else if self.files.dialog.is_some() {
            self.file_dialog(ctx);
        } else if self.dialogs.name_box.is_some() {
            self.name_box_dialog(ctx);
        } else if let Some(msg) = self.dialogs.notice.clone() {
            let shown = Dialog::new(egui::Id::unique("ecad_app_notice"), "ECADCraft", "ecad.notice").small().show(
                ctx,
                |ui| prim::body(ui, &msg, false),
                |ui| action(ui, "OK", Kind::Primary, "OK", None).clicked(),
            );
            let ok = shown.footer || shown.closed;
            if ok {
                self.dialogs.notice = None;
            }
        }
    }

    fn recovery_dialog(&mut self, ctx: &egui::Context) {
        let Some(ask) = &self.dialogs.recovery else { return };
        let (changes, last, cut) = ask.summary();
        let lead = if ask.untitled() {
            i18n::count(
                changes as u64,
                "A project that had no file yet has {n} unsaved change from a session that ended without saving.",
                "A project that had no file yet has {n} unsaved changes from a session that ended without saving.",
            )
        } else {
            i18n::count(
                changes as u64,
                "This project has {n} unsaved change from a session that ended without saving.",
                "This project has {n} unsaved changes from a session that ended without saving.",
            )
        };
        let last = last.map(|l| i18n::format("The last: {label}", &[("label", l.to_string())]));
        let cut = cut.map(|c| i18n::format("Only the changes before the damage can be recovered ({cut}).", &[("cut", c.to_string())]));
        let shown = Dialog::new(egui::Id::unique("ecad_app_recovery"), i18n::t("Recover unsaved work?"), "ecad.recovery").small().show(
            ctx,
            |ui| {
                prim::body(ui, &lead, false);
                if let Some(l) = &last {
                    prim::body(ui, l, true);
                }
                if let Some(c) = &cut {
                    prim::note(ui, c, Tone::Warning);
                }
                prim::body(
                    ui,
                    i18n::t("Recover applies them and leaves the project unsaved. Discard keeps the journal, renamed, and changes nothing."),
                    true,
                );
            },
            |ui| {
                if action(ui, i18n::t("Recover"), Kind::Primary, i18n::t("Recover"), None).clicked() {
                    Some(true)
                } else {
                    action(ui, i18n::t("Discard"), Kind::Danger, i18n::t("Discard"), None).clicked().then_some(false)
                }
            },
        );
        // Closing the dialog decides nothing: it stays until one is chosen.
        if let Some(recover) = shown.footer {
            self.answer_recovery(recover);
            ctx.request_repaint();
        }
    }

    fn close_dialog(&mut self, ctx: &egui::Context, title: String, changes: u64) {
        let file = self.status().map(|s| s.file).unwrap_or_default();
        let name = self.status().map_or_else(|| i18n::t(PROJECT_NAME).to_string(), |s| s.name);
        let _ = title;
        let heading = i18n::format("Save changes to project \"{name}\"?", &[("name", name.to_string())]);
        let snapshots = self.files.snapshots.is_some();
        let shown = Dialog::new(egui::Id::unique("ecad_app_close"), &heading, "ecad.close").small().show(
            ctx,
            |ui| {
                prim::body(
                    ui,
                    &i18n::count(changes, "Closing the project. It has {n} unsaved change.", "Closing the project. It has {n} unsaved changes."),
                    false,
                );
                prim::body(
                    ui,
                    &match (&file.path, &file.read_only) {
                        (Some(_), Some(r)) => {
                            i18n::format("The project is read-only ({r}); Save asks for another file name.", &[("r", r.to_string())])
                        }
                        (Some(p), None) => i18n::format("Save writes them to {p}.", &[("p", p.to_string())]),
                        (None, _) => i18n::t("The project has no file yet; Save asks for a file name.").to_string(),
                    },
                    true,
                );
                prim::note(ui, i18n::t("Discard closes it and loses the unsaved changes."), Tone::Warning);
                if snapshots {
                    prim::body(ui, &i18n::format("Discard exports a snapshot first. {note}", &[("note", i18n::t(SNAPSHOT_NOTE).to_string())]), true);
                }
            },
            |ui| {
                if action(ui, i18n::t("Save"), Kind::Primary, i18n::t("Save"), None).clicked() {
                    Some(Answer::Save)
                } else if action(ui, i18n::t("Cancel"), Kind::Secondary, i18n::t("Cancel"), None).clicked() {
                    Some(Answer::Cancel)
                } else {
                    action(ui, i18n::t("Discard"), Kind::Danger, i18n::t("Discard"), None).clicked().then_some(Answer::Discard)
                }
            },
        );
        let answer = shown.footer.or(shown.closed.then_some(Answer::Cancel));
        if let Some(a) = answer {
            self.answer(a);
            ctx.request_repaint();
        }
    }

    fn file_dialog(&mut self, ctx: &egui::Context) {
        let example = self.in_default_folder("demo.ecad");
        let projects = self.dialog_projects();
        let mut picked: Option<String> = None;
        let Some(d) = &mut self.files.dialog else { return };
        let (heading, verb) = match d.kind {
            DialogKind::Open => (i18n::t("Open project"), i18n::t("Open")),
            DialogKind::SaveAs => (i18n::t("Save project as"), i18n::t("Save")),
        };
        let mut enter = false;
        let hint = i18n::format(
            "A .ecad project file (the extension is added if missing). Keep projects in a local folder, for example {example}; other \
             locations are unverified.",
            &[("example", example.to_string())],
        );
        let shown = Dialog::new(egui::Id::unique("ecad_app_file"), heading, "ecad.file").medium().show(
            ctx,
            |ui| {
                prim::body(ui, &hint, true);
                let field = ecad_widgets::control::TextEntry::new(&mut d.path, "ecad.file.path").show(ui);
                // Enter ends the text field's input (it gives up focus): checked before focus is
                // requested, which would otherwise cancel that.
                if field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    enter = true;
                } else if !d.focused {
                    field.request_focus();
                    d.focused = true;
                }
                if let Some(e) = &d.error {
                    prim::note(ui, e, Tone::Error);
                }
                // Open: the project files in the typed folder, one click to open.
                if let Some((folder, names)) = &projects {
                    if names.is_empty() {
                        prim::note(ui, &i18n::format("No .ecad files in {folder}.", &[("folder", folder.display().to_string())]), Tone::Neutral);
                    } else {
                        egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                            for name in names {
                                if action(ui, name, Kind::Quiet, &format!("ecad.file.pick.{name}"), None).clicked() {
                                    picked = Some(name.clone());
                                }
                            }
                        });
                    }
                }
            },
            |ui| {
                let ok = action(ui, verb, Kind::Primary, verb, None).clicked();
                let cancel = action(ui, i18n::t("Cancel"), Kind::Secondary, i18n::t("Cancel"), None).clicked();
                (ok, cancel)
            },
        );
        if let Some(name) = picked {
            self.pick_project(&name);
            ctx.request_repaint();
            return;
        }
        let confirm = enter || shown.footer.0;
        let cancel = shown.footer.1 || shown.closed;
        if cancel {
            self.cancel_dialog();
        } else if confirm {
            self.confirm_dialog();
        }
        if cancel || confirm {
            ctx.request_repaint();
        }
    }
}
