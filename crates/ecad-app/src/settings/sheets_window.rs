//! Project Properties, Revisions and the ECAD section of the Properties palette.

use crate::shell::app::*;
use crate::{settings, shell};
use ecad_electrical::pages::commands::props::{Projectprops, ProjectpropsParams};
use ecad_electrical::properties::Button;
use eframe::egui::{self};

impl App {
    /// Open the Project info or Project settings popout: Settings ▸ Project at
    /// that tab, filled from `projectprops {}` (reads only).
    pub fn open_project_popout(&mut self, popout: crate::settings::sheets::Popout) {
        self.fill_project_props(popout);
        if self.dialogs.project_props.is_some() {
            // Project info, or Sheet and frame for the project's settings.
            let section = match popout {
                crate::settings::sheets::Popout::Info => settings::Section::Project,
                crate::settings::sheets::Popout::Settings => settings::Section::Sheets,
            };
            self.open_settings(section);
        }
    }

    /// Open the Revisions dialog, filled from `projectprops {}` (reads only).
    pub fn open_revisions(&mut self) {
        let read_only = self.header().read_only;
        let off_main = self.branch_info().filter(|b| !b.release_line).map(|b| b.name);
        match self.call::<Projectprops>(ProjectpropsParams::default()) {
            Ok(v) => {
                let mut r = crate::settings::sheets::Revisions::from_reply(&v, read_only || off_main.is_some());
                r.off_main = off_main;
                self.fill_folders(&mut r);
                self.dialogs.revisions = Some(r);
                self.branch.revisions_seen = self.change_count();
            }
            Err(e) => self.cad.session.echo(e.to_string()),
        }
    }

    /// The project's change count (0 without a project).
    pub(crate) fn change_count(&mut self) -> u64 {
        let Some(p) = self.project.clone() else { return 0 };
        p.read(&mut self.cad.session, |p, _| p.change_count()).unwrap_or(0)
    }

    /// Bring the open Revisions dialog up to date after a change of its update map (the project's
    /// properties, issuing, undo and redo of them), keeping unsent typing. One integer compared
    /// per frame otherwise.
    fn refresh_revisions(&mut self) {
        if self.dialogs.revisions.is_none() {
            return;
        }
        let Some(p) = self.project.clone() else { return };
        let seen = self.branch.revisions_seen;
        let Ok((count, touched)) = p.read(&mut self.cad.session, |p, _| {
            let count = p.change_count();
            (count, if count == seen { Some(Default::default()) } else { p.props_changes_since(seen) })
        }) else {
            return;
        };
        self.branch.revisions_seen = count;
        let hit = touched.is_none_or(|t: std::collections::BTreeSet<ecad_model::ObjectRef>| t.contains(&ecad_model::ObjectRef::Project));
        if !hit {
            return;
        }
        let read_only = self.header().read_only;
        if let Ok(v) = self.call::<Projectprops>(ProjectpropsParams::default()) {
            let mut fresh = crate::settings::sheets::Revisions::from_reply(&v, read_only);
            self.fill_folders(&mut fresh);
            if let Some(d) = &mut self.dialogs.revisions {
                d.refresh(fresh);
            }
        }
    }

    /// Bring the Properties section's copy up to date: rebuilt on a new selection,
    /// page or device picked in a list, or after a change that touched what it shows; otherwise kept.
    pub fn sync_props(&mut self) {
        let Some(p) = self.project.clone().filter(|p| p.is_attached(&self.cad.session)) else {
            if let Ok(mut sh) = self.props.lock() {
                sh.view = ecad_electrical::properties::PropsView::default();
                sh.page_view = ecad_electrical::properties::PropsView::default();
            }
            self.seen.props_seen = None;
            return;
        };
        let owned = self.cad.session.state().is_ok_and(|st| self.cad.session.ext.owner_of(st.uid).is_some());
        let selection = if owned { self.cad.session.selection() } else { Vec::new() };
        let serial = self.seen.project_serial;
        let device = self.listed_device();
        let same_device = self.seen.props_device == device;
        let seen = &self.seen.props_seen;
        let read = p.read(&mut self.cad.session, |p, _| {
            let page = p.active_page();
            let same = same_device && seen.as_ref().is_some_and(|(s, _, pg, sel)| *s == serial && *pg == page && *sel == selection);
            // Nothing changed since the copy was built: nothing to look at (the usual frame).
            let since = seen.as_ref().map(|(_, n, _, _)| *n);
            let touched = match since {
                Some(n) if n == p.change_count() => Some(Default::default()),
                Some(n) => p.props_changes_since(n),
                None => None,
            };
            (page, p.change_count(), same, touched)
        });
        let Ok((page, count, same, touched)) = read else { return };
        let stale = !same
            || touched.is_none_or(|t: std::collections::BTreeSet<ecad_model::ObjectRef>| {
                self.props.lock().map_or(true, |sh| t.iter().any(|o| sh.view.deps.contains(o) || sh.page_view.deps.contains(o)))
            });
        if !stale {
            if let Some(seen) = &mut self.seen.props_seen {
                seen.1 = count;
            }
            return;
        }
        // The selection's view, and the open page's own for the Page level (the same with nothing selected).
        let views = p.read(&mut self.cad.session, |p, _| {
            use ecad_engine::properties::props;
            let view = device.map_or_else(|| props::view(p, page, &selection), |c| props::device_view(p, c));
            let page_view = if selection.is_empty() && device.is_none() { view.clone() } else { props::view(p, page, &[]) };
            (view, page_view)
        });
        if let Ok((view, page_view)) = views {
            let writable = !self.header().read_only;
            if let Ok(mut sh) = self.props.lock() {
                // A refusal stays under its field until what the section shows changes.
                if sh.view != view {
                    sh.errors.clear();
                }
                // A note stays while the same object is shown.
                let targets = |v: &ecad_electrical::properties::PropsView| v.sections.iter().map(|s| s.target.clone()).collect::<Vec<_>>();
                if targets(&sh.view) != targets(&view) {
                    sh.notes.clear();
                }
                // Text typed into a field of an object no longer shown (the selection moved before the field
                // committed) is written to the object it was typed for, never dropped.
                if let Some((t, k, v)) = sh.typing.take_if(|(t, _, _)| !view.sections.iter().any(|s| s.target.as_ref() == Some(t))) {
                    let value = if v.trim().is_empty() { None } else { Some(v) };
                    sh.edits.push((t, k, value));
                }
                sh.view = view;
                sh.page_view = page_view;
                sh.writable = writable;
            }
            self.seen.props_rebuilds += 1;
            self.seen.props_seen = Some((serial, count, page, selection));
            self.seen.props_device = device;
        }
    }

    /// Run what the Properties section asked for: each edit through its command's JSON form, a
    /// refusal kept under its field.
    pub(crate) fn take_props(&mut self) {
        let (edits, buttons) = match self.props.lock() {
            Ok(mut sh) => (std::mem::take(&mut sh.edits), std::mem::take(&mut sh.buttons)),
            Err(_) => return,
        };
        // A command waiting at a prompt is cancelled first (nothing written), as a page click does.
        if (!edits.is_empty() || !buttons.is_empty()) && self.cad.session.running.is_some() {
            self.cad.session.cancel();
        }
        for (target, key, value) in edits {
            let line = ecad_electrical::properties::edit_line(&target, &key, value.as_deref());
            // A wire's number before a potential is set, to say a renumbering under the field.
            let wire = match &target {
                ecad_electrical::properties::Target::Wire(w) if key == ecad_model::connectivity::wiring::POTENTIAL_KEY => Some(*w),
                _ => None,
            };
            let number_of = |t: &mut Self, w| {
                let p = t.project.clone()?;
                p.read(&mut t.cad.session, |p, _| ecad_model::connectivity::wiring::wire_number(p.ledger.document(), w)).ok().flatten()
            };
            let before = wire.and_then(|w| number_of(self, w));
            let r = self.run_line_refusal(&line);
            let renumbered = wire.filter(|_| r.is_none()).and_then(|w| {
                ecad_electrical::wires::commands::wires::renumber_words(before.as_deref(), number_of(self, w).as_deref(), value.as_deref())
            });
            // A short tag written with the project's digits: the rule, in words, under the field.
            let note = (r.is_none() && key == ecad_model::naming::tag::TAG_KEY)
                .then(|| {
                    let p = self.project.clone()?;
                    let style = p.read(&mut self.cad.session, |p, _| ecad_model::naming::tag::Style::of(p.ledger.document())).ok()?;
                    ecad_model::naming::tag::padding_note(value.as_deref()?, style)
                })
                .flatten()
                .or(renumbered)
                .or_else(|| self.terminals_note(&target, &key, value.as_deref()).filter(|_| r.is_none()));
            // A clash box's choice (`tag#swap`) answers the Tag field's refusal.
            let key = key.split('#').next().unwrap_or_default().to_string();
            if let Ok(mut sh) = self.props.lock() {
                match r {
                    Some(e) => {
                        sh.errors.insert(key, e);
                    }
                    None => {
                        sh.errors.remove(&key);
                        match note {
                            Some(n) => sh.notes.insert(key, n),
                            None => sh.notes.remove(&key),
                        };
                    }
                }
            }
        }
        for b in buttons {
            match b {
                Button::GoTo(r) => {
                    let params = ecad_engine::references::commands::cables::CablegotoParams { reference: r };
                    let _ = self.call::<ecad_engine::references::commands::cables::Cablegoto>(params);
                }
                // Reports ▸ Terminal blocks on this strip.
                Button::ShowPlan(c) => self.show_plan(Some(c)),
                Button::ShowCores(k) => self.show_cores(k),
                // A device reference's Go to.
                Button::RefGoto { source, target, .. } => {
                    let params = ecad_engine::references::commands::devices::RefgotoParams { source, target };
                    let _ = self.call::<ecad_engine::references::commands::devices::Refgoto>(params);
                }
            }
        }
    }

    /// What of a line of terminals typed for `target` was not stored, in words.
    fn terminals_note(&mut self, target: &ecad_electrical::properties::Target, key: &str, typed: Option<&str>) -> Option<String> {
        use ecad_electrical::panel::terminals;
        let ecad_electrical::properties::Target::Devices(devices) = target else { return None };
        let typed = typed.filter(|_| terminals::edge_of(key).is_some())?;
        let p = self.project.clone()?;
        let left = p.read(&mut self.cad.session, |p, _| terminals::left_out(p.ledger.document(), devices, typed)).ok()?;
        left.map(|s| crate::text::said(&s))
    }

    /// The issued rows' release folders, read from disk now.
    pub(crate) fn fill_folders(&mut self, r: &mut crate::settings::sheets::Revisions) {
        if let Some(p) = self.project.clone() {
            let _ = p.read(&mut self.cad.session, |p, _| crate::history::release_dialog::fill_folders(&mut r.issued, p));
        }
    }

    /// The Revisions window and the question a plain undo across an issue
    /// stops at.
    pub(crate) fn sheet_windows(&mut self, ctx: &egui::Context) {
        // The project popouts are Settings sections (`settings::project`).
        self.refresh_revisions();
        if let Some(d) = &mut self.dialogs.revisions {
            match d.show(ctx) {
                Some(crate::settings::sheets::Out::Run(line)) => {
                    let issuing = line.starts_with("issuerevision");
                    let r = self.run_line_refusal(&line);
                    // Provisional items ask first.
                    let provisional =
                        issuing && r.as_ref().and_then(crate::AppError::cmd).is_some_and(|e| matches!(e, ecad_electrical::CmdError::Provisional(_)));
                    let r = r.map(|e| e.to_string());
                    if provisional {
                        self.ask_issue_provisional(line);
                    } else {
                        if let Some(d) = &mut self.dialogs.revisions {
                            d.error = r.clone();
                        }
                        if r.is_none() && issuing {
                            self.open_revisions();
                        }
                    }
                }
                Some(crate::settings::sheets::Out::Open(rev)) => {
                    match self.run_typed::<ecad_engine::pages::commands::sheets::Openrevision>(
                        &ecad_engine::pages::commands::sheets::OpenrevisionParams { rev },
                    ) {
                        Some(e) => {
                            if let Some(d) = &mut self.dialogs.revisions {
                                d.error = Some(e);
                            }
                        }
                        None => self.show_opened_revision(),
                    }
                    self.refresh_panel();
                }
                Some(crate::settings::sheets::Out::Close) => self.dialogs.revisions = None,
                Some(crate::settings::sheets::Out::SwitchToMain) => self.switch_branch("main"),
                Some(crate::settings::sheets::Out::MergeIntoMain) => {
                    self.dialogs.revisions = None;
                    let shown = self.branch_info().map(|b| b.name).unwrap_or_default();
                    self.ask_merge(crate::history::merge_dialog::MergeTarget::new(shown, Some("main".to_string())));
                }
                Some(crate::settings::sheets::Out::Release(rev)) => {
                    self.open_release(rev);
                    self.release_view(shell::ReleaseTab::Revisions);
                }
                Some(crate::settings::sheets::Out::OpenFolder(f)) => {
                    if let Err(e) = crate::history::release_dialog::open_folder(&f)
                        && let Some(d) = &mut self.dialogs.revisions
                    {
                        d.error = Some(e.to_string());
                    }
                }
                Some(crate::settings::sheets::Out::OpenRevisions) | None => {}
            }
        }
        let question = self.project.clone().and_then(|p| p.read(&mut self.cad.session, |p, _| p.asks.issue_undo_question.clone()).ok().flatten());
        if let Some(q) = question {
            match crate::settings::sheets::issue_undo(ctx, &q) {
                Some(true) => {
                    let _ = self.run_line("undoissue {}");
                }
                Some(false) => {
                    if let Some(p) = self.project.clone() {
                        let _ = p.configure(&mut self.cad.session, |p| p.asks.issue_undo_question = None);
                    }
                }
                None => {}
            }
        }
    }
}
