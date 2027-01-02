//! The app's modal questions: the close question, the file dialog, the issue question, Renumber,
//! merge, and the symbol search window.

use crate::commands::run::with_param;
use crate::shell;
use crate::shell::app::*;
use ecad_text_macros::tr;
use ecad_widgets::dialog::{Dialog, action};
use ecad_widgets::prim::{self, Kind, Tone};
use eframe::egui::{self};
use serde_json::json;

/// One project file in the Open list: a button and its gap.
const FILE_ROW_H: f32 = 32.0;
const FILE_LIST_H: f32 = 220.0;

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
        let shelf = self.library.libraries.shelf.clone();
        finder.libraries_at(shelf.serial());
        // Both are copies kept under the search's update map (search.rs): a frame reads nothing
        // from the project unless a change touched a device, a page or the settings.
        let read = project.as_ref().and_then(|p| {
            p.read(session, |p, _| {
                let at = Some((serial, p.change_count()));
                let unchanged = |since: u64| p.device_changes_since(since).is_some_and(|t| t.leaves_search());
                let rows = finder.rows_for(at, unchanged, || crate::library::search::rows(Some(p.ledger.document()), &shelf, &q));
                let choices = finder.choices_for(at, unchanged, |pick| crate::library::search::choices(p, pick));
                (rows, choices)
            })
            .ok()
        });
        let (rows, choices) = match read {
            Some(v) => v,
            None => {
                let rows = finder.rows_for(None, |_| true, || crate::library::search::rows(None, &shelf, &q));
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
        let title = tr!("shell.dialogs.issue_rev_rev", rev = rev.to_string());
        let shown = Dialog::new(egui::Id::unique("ecad.issue"), &title, "ecad.issue").small().show(
            ctx,
            |ui| prim::body(ui, &text, false),
            |ui| {
                if action(ui, tr!("history.release_dialog.finalise_numbering_now"), Kind::Primary, "ecad.issue.finalise", None).clicked() {
                    Some(1)
                } else if action(ui, tr!("shell.dialogs.issue_anyway"), Kind::Secondary, "ecad.issue.anyway", None).clicked() {
                    Some(2)
                } else if action(ui, tr!("agent.undo_session.cancel"), Kind::Secondary, "ecad.issue.cancel", None).clicked() {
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
                    let _ = st.set_view(ecad_canvas::View { center: ecad_canvas::geom::Vec2::new(at[0], at[1]), height });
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
                            d.error = Some(tr!("commands.run.the_merge_did_not_answer_with").to_string());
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
        self.take_window_picture(ctx);
        if self.files.leaving.is_some() || self.files.after_copy.is_some() {
            self.saving_dialog(ctx);
        } else if self.files.making.is_some() {
            self.making_dialog(ctx);
        } else if let Some(h) = &self.files.held {
            self.close_dialog(ctx, h.title.clone());
        } else if self.files.dialog.is_some() {
            self.file_dialog(ctx);
        } else if self.dialogs.report.as_ref().is_some_and(|r| !r.attached.aside()) {
            self.report_problem_window(ctx);
        } else if self.dialogs.name_box.is_some() {
            self.name_box_dialog(ctx);
        } else if self.dialogs.new_page.is_some() {
            self.new_page_window(ctx);
        } else if let Some(msg) = self.dialogs.notice.clone() {
            let shown = Dialog::new(egui::Id::unique("ecad_app_notice"), "ECAD", "ecad.notice").small().show(
                ctx,
                |ui| prim::body(ui, &msg, false),
                |ui| action(ui, "OK", Kind::Primary, "OK", None).clicked(),
            );
            let ok = shown.footer || shown.closed;
            if ok {
                self.dialogs.notice = None;
            }
        } else if let Some(offer) = self.files.offer.clone() {
            self.copies_dialog(ctx, &offer);
        } else {
            self.standard_dialog(ctx);
        }
    }

    /// A close, or another Save As, waits for the file: what it waits for, and a way back to the project.
    fn saving_dialog(&mut self, ctx: &egui::Context) {
        let heading = match self.status() {
            Some(crate::shell::app::Status { saving: ecad_engine::Saving::Copying(path), .. }) => {
                tr!("shell.status_bar.copying_to_name", name = crate::shell::status_bar::name_of(&path))
            }
            st => tr!("shell.dialogs.saving_name", name = st.map(|s| s.name).unwrap_or_default()),
        };
        let closes = self.files.leaving.is_some() || !matches!(self.files.after_copy, Some(crate::shell::app::AfterCopy::SaveAs(None)));
        let then =
            if closes { tr!("shell.dialogs.closes_once_the_file_has_everything") } else { tr!("shell.dialogs.save_as_opens_once_the_copy_is_made") };
        ecad_widgets::live::announce_new(ctx, "ecad.saving.said", &heading);
        let shown = Dialog::new(egui::Id::unique("ecad_app_saving"), &heading, "ecad.saving").small().show(
            ctx,
            |ui| prim::body(ui, then, false),
            |ui| {
                let stay = tr!("agent.undo_session.cancel");
                action(ui, stay, Kind::Secondary, "ecad.saving.cancel", None).clicked()
            },
        );
        if shown.footer || shown.closed {
            (self.files.leaving, self.files.after_copy) = (None, None);
            if closes {
                self.files.after_close = None;
                self.cad.session.echo(tr!("shell.files.close_cancelled_the_ecad_project_stays"));
                self.sync_keep_open();
            }
        }
    }

    /// The question of a close that would lose work: why, and Save As, Cancel or close without the changes.
    fn close_dialog(&mut self, ctx: &egui::Context, title: String) {
        let st = self.status();
        let name = st.as_ref().map_or(title, |s| s.name.clone());
        let heading = tr!("shell.dialogs.close_name_and_lose_changes", name = name);
        let why = match st.as_ref().map(|s| (&s.saving, &s.file)) {
            Some((ecad_engine::Saving::ReadOnly, f)) => {
                tr!("shell.dialogs.it_is_read_only_why", why = f.read_only.clone().unwrap_or_default())
            }
            Some((ecad_engine::Saving::NotWritten(why), _)) => tr!("shell.dialogs.its_file_cannot_be_written_why", why = why.clone()),
            _ => tr!("shell.dialogs.it_has_no_file").to_string(),
        };
        let shown = Dialog::new(egui::Id::unique("ecad_app_close"), &heading, "ecad.close").small().show(
            ctx,
            |ui| {
                prim::body(ui, &why, false);
                prim::note(ui, tr!("shell.dialogs.closing_now_loses_the_changes"), Tone::Warning);
            },
            |ui| {
                let (save, cancel, close) = (tr!("history.panel.save_as"), tr!("agent.undo_session.cancel"), tr!("shell.dialogs.close_without_them"));
                if action(ui, save, Kind::Primary, save, None).clicked() {
                    Some(Answer::SaveAs)
                } else if action(ui, cancel, Kind::Secondary, cancel, None).clicked() {
                    Some(Answer::Cancel)
                } else {
                    action(ui, close, Kind::Danger, close, None).clicked().then_some(Answer::Close)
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
        let example = self.in_default_folder(&format!("demo.{}", ecad_file::binding::ENDING));
        let projects = self.dialog_projects();
        let mut picked: Option<String> = None;
        let Some(d) = &mut self.files.dialog else { return };
        let (heading, verb) = match d.kind {
            DialogKind::Open => (tr!("shell.dialogs.open_project"), tr!("agent.busy.open")),
            DialogKind::FindProject => (tr!("shell.home.find_file"), tr!("shell.home.it_is_this")),
            DialogKind::SaveAs => (tr!("shell.dialogs.save_project_as"), tr!("reports.panel.save")),
            DialogKind::SaveOwnSettings => (tr!("settings.own.title"), tr!("reports.panel.save")),
            DialogKind::OpenOwnSettings => (tr!("settings.own.title"), tr!("agent.busy.open")),
        };
        let of_project = matches!(d.kind, DialogKind::Open | DialogKind::FindProject | DialogKind::SaveAs);
        let mut enter = false;
        let hint = tr!("shell.dialogs.a_ecad_project_file_the_extension", example = example.to_string());
        let shown = Dialog::new(egui::Id::unique("ecad_app_file"), heading, "ecad.file").medium().show(
            ctx,
            |ui| {
                if of_project {
                    prim::body(ui, &hint, true);
                }
                let field = ecad_widgets::control::TextEntry::new(&mut d.path, tr!("developer.debugger.file")).author_id("ecad.file.path").show(ui);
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
                        prim::note(ui, &tr!("shell.dialogs.no_ecad_files_in_folder", folder = folder.display().to_string()), Tone::Neutral);
                    } else {
                        ui.allocate_ui(egui::vec2(ui.available_width(), FILE_LIST_H), |ui| {
                            ecad_widgets::paging::list(ui, egui::Id::unique("ecad.file.pick"), names.len(), FILE_ROW_H, None, |ui, i| {
                                if let Some(name) = names.get(i)
                                    && action(ui, name, Kind::Quiet, &format!("ecad.file.pick.{name}"), None).clicked()
                                {
                                    picked = Some(name.clone());
                                }
                            });
                        });
                    }
                }
            },
            |ui| {
                let ok = action(ui, verb, Kind::Primary, verb, None).clicked();
                let cancel = action(ui, tr!("agent.undo_session.cancel"), Kind::Secondary, tr!("agent.undo_session.cancel"), None).clicked();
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
