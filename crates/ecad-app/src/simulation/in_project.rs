//! The tests that are kept in the project, beside those kept on this computer, and the setup they share.
//!
//! # Semantics
//! - The list has both. A test that is in the project stands in it for whoever opens the project; one that is not is on this computer alone.
//! - **Add to project** puts the open test there, and saves a changed one again. In Settings it does that with the settings.
//! - **It follows the project.** When a test of the project changed there, by an undo, an agent or a merge, the list has it like that, but for one
//!   that was changed here too: that stays, as a changed one. Nothing that a person wrote is lost by it.
//! - **Take out** leaves the test on this computer. **Delete** takes it out of the project as well, and one undo brings it back.
//! - The settings of the project are taken by whoever has none. Where they differ a person is told, and chooses.

use ecad_engine::simulation::in_project::{Addtest, AddtestParams, Removetest, RemovetestParams};
use ecad_model::AttachmentId;
use ecad_model::objects::attachment::Attachment;
use ecad_simulation::script::{Given, Script, TestSet};
use ecad_simulation::setup::Setup;
use ecad_text_macros::tr;
use ecad_widgets::prim::{self, Button, Tone};
use ecad_widgets::tokens::{size, space};
use eframe::egui;
use serde::{Deserialize, Serialize};

use super::script::Entry;
use crate::shell::app::App;
use crate::workspace::panels::Stack;

/// The test of the project that one of the list is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InProject {
    pub id: AttachmentId,
    /// As the project had it when the two were last looked at together.
    pub kept: Attachment,
    /// It was changed here since.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub is_changed: bool,
}

/// How a test of the list stands with the project.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Stored {
    /// It is on this computer alone.
    #[default]
    Not,
    /// The project has it as it is here.
    AsItIs,
    /// The project has it otherwise.
    Changed,
}

impl Stored {
    /// In a word or two; empty for one that is on this computer alone.
    pub(super) fn words(self) -> &'static str {
        match self {
            Stored::Not => "",
            Stored::AsItIs => tr!("simulation.tests.in_project"),
            Stored::Changed => tr!("simulation.tests.changed_here"),
        }
    }
}

impl Entry {
    /// How it stands with the project.
    pub(super) fn stored(&self) -> Stored {
        match &self.kept.in_project {
            None => Stored::Not,
            Some(there) if there.is_changed => Stored::Changed,
            Some(_) => Stored::AsItIs,
        }
    }

    /// Whether it is somewhere else too as it is: in a file or in the project.
    pub(super) fn is_safe(&self) -> bool {
        self.kept.saved || self.stored() == Stored::AsItIs
    }

    /// Looks again whether it is as the project has it. Both have to be held against the drawing.
    pub(super) fn compare(&mut self) {
        if let (Some(there), Some(theirs)) = (&mut self.kept.in_project, &self.theirs) {
            there.is_changed = *theirs != self.script;
        }
    }
}

/// A test of the project as it was read: its place, its text, and the item it is.
struct Read {
    id: AttachmentId,
    script: Option<Script>,
    kept: Attachment,
}

/// The settings the project keeps.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Shared {
    pub(super) id: AttachmentId,
    pub(super) kept: Attachment,
    pub(super) setup: Setup,
}

impl App {
    /// Has the list be what the project and this computer have together. Only what is another than before is read.
    pub(super) fn follow_project_tests(&mut self) {
        let Some(project) = self.project.clone() else { return };
        let known: Vec<(AttachmentId, Attachment)> = self.simulation.script.tests.iter().filter_map(Entry::known).collect();
        let shared = self.simulation.manage.shared.take();
        let read = |p: &ecad_engine::Project| {
            let mut lost = Vec::new();
            let tests: Vec<Read> = p
                .kept_tests()
                .into_iter()
                .map(|(id, kept)| {
                    let is_known = known.iter().any(|(at, was)| *at == id && *was == kept);
                    let script = if is_known { None } else { p.read_test(&kept).map_err(|why| lost.push(why.to_string())).ok() };
                    Read { id, script, kept }
                })
                .collect();
            let is_known = |x: &Shared| p.kept_setup().is_some_and(|(id, kept)| id == x.id && kept == x.kept);
            let shared = match shared {
                Some(shared) if is_known(&shared) => Some((shared, false)),
                _ => p.kept_setup().and_then(|(id, kept)| {
                    let setup = p.read_shared_setup()?.map_err(|why| lost.push(why.to_string())).ok()?.1;
                    Some((Shared { id, kept, setup }, true))
                }),
            };
            (tests, shared, lost)
        };
        let Ok((tests, shared, lost)) = project.read(&mut self.cad.session, |p, _| read(p)) else { return };
        if !lost.is_empty() {
            self.simulation.script.failed = Some(lost.join(" "));
        }
        let is_usual = self.simulation_view().setup.is_usual();
        if let Some((shared, is_new)) = shared {
            if is_new && is_usual {
                let setup = shared.setup.clone();
                self.keep_simulation_view(|v| v.setup = setup);
            }
            self.simulation.manage.shared = Some(shared);
        }
        let editor = &mut self.simulation.script;
        for entry in &mut editor.tests {
            if entry.kept.in_project.as_ref().is_some_and(|there| !tests.iter().any(|t| t.id == there.id)) {
                (entry.kept.in_project, entry.theirs) = (None, None);
            }
        }
        for Read { id, script, kept } in tests {
            let Some(script) = script else { continue };
            let is_linked = |t: &Entry| t.kept.in_project.as_ref().is_some_and(|there| there.id == id);
            let there = InProject { id, kept, is_changed: false };
            if let Some(entry) = editor.tests.iter_mut().find(|t| is_linked(t)) {
                let was = entry.kept.in_project.as_ref();
                let is_other = was.is_some_and(|was| was.kept != there.kept);
                let is_changed = was.is_some_and(|was| was.is_changed);
                if is_other && !is_changed {
                    entry.put(script.clone(), false);
                }
                (entry.kept.in_project, entry.theirs) = (Some(InProject { is_changed, ..there }), Some(script));
                continue;
            }
            let is_of_name = |t: &Entry| t.kept.in_project.is_none() && t.script.test.trim().to_lowercase() == script.test.to_lowercase();
            if let Some(at) = editor.tests.iter().position(is_of_name) {
                let name = editor.free_name(&script.test);
                if let Some(entry) = editor.tests.get_mut(at) {
                    if entry.script.without_ids() == script.without_ids() {
                        (entry.kept.in_project, entry.theirs) = (Some(there), Some(script));
                        continue;
                    }
                    // Two of one name: the one of this computer gets a number.
                    let own = Script { test: name, ..entry.script.clone() };
                    entry.put(own, false);
                }
            }
            let none = editor.none.clone();
            editor.tests.retain(|t| t.script != none);
            let mut entry = Entry::new(script.clone(), false);
            (entry.kept.in_project, entry.theirs) = (Some(there), Some(script));
            editor.tests.push(entry);
        }
        editor.open = editor.open.min(editor.tests.len().saturating_sub(1));
    }

    /// Does `edit` to the project: while the circuit is tried that begins again after it, live with the PLC where it was.
    pub(super) fn edit_beside_trial<T>(&mut self, edit: impl FnOnce(&mut App) -> T) -> T {
        let (is_on, is_running) = (self.simulation.is_on, self.simulation.now.is_running);
        let was_live = self.is_plc_live();
        if is_on {
            self.stop_simulation();
        }
        let done = edit(self);
        if is_on {
            if was_live {
                self.want_plc();
            }
            self.start_simulation(is_running);
        }
        done
    }

    /// Why **Add to project** can do nothing now.
    pub(super) fn cannot_add_to_project(&self) -> Option<&'static str> {
        if self.settings_shown() {
            let of = self.simulation.script.of.as_ref();
            let setup = of.and_then(|key| self.shell.views.projects.get(key)).map(|v| &v.simulation.setup);
            let theirs = self.simulation.manage.shared.as_ref().map(|s| &s.setup);
            let is_there = setup.is_none_or(|own| theirs.map_or(own.is_usual(), |theirs| theirs == own));
            return is_there.then(|| tr!("simulation.tests.settings_are_in_project"));
        }
        let editor = &self.simulation.script;
        let entry = editor.tests.get(editor.open)?;
        let name = |t: &Entry| t.script.test.trim().to_lowercase();
        if entry.script.steps.is_empty() {
            Some(tr!("simulation.script.no_steps_to_run"))
        } else if entry.script.test.trim().is_empty() {
            Some(tr!("simulation.tests.name_first"))
        } else if editor.is_changed {
            Some(tr!("simulation.script.text_first"))
        } else if editor.tests.iter().filter(|t| name(t) == name(entry)).count() > 1 {
            Some(tr!("simulation.tests.twice"))
        } else {
            (entry.stored() == Stored::AsItIs).then(|| tr!("simulation.tests.is_in_project"))
        }
    }

    /// Why **Take out** can do nothing now.
    pub(super) fn cannot_take_out(&self) -> Option<&'static str> {
        let editor = &self.simulation.script;
        let is_there = if self.settings_shown() {
            self.simulation.manage.shared.is_some()
        } else {
            editor.tests.get(editor.open).is_some_and(|t| t.kept.in_project.is_some())
        };
        (!is_there).then(|| tr!("simulation.tests.not_in_project"))
    }

    /// Puts the open test in the project, or on Settings those.
    pub(super) fn add_to_project(&mut self) {
        let is_settings = self.settings_shown();
        let (given, replace) = if is_settings {
            (Given::of_set(&TestSet { setup: self.simulation_view().setup, tests: Vec::new() }), None)
        } else {
            let editor = &self.simulation.script;
            let Some(entry) = editor.tests.get(editor.open) else { return };
            (Given::of(&entry.script), entry.kept.in_project.as_ref().map(|x| x.id))
        };
        let Ok(test) = given else { return };
        let failed = self.edit_beside_trial(|app| app.run_typed::<Addtest>(&AddtestParams { test, replace }));
        let is_done = failed.is_none();
        let editor = &mut self.simulation.script;
        editor.failed = failed;
        if is_done
            && !is_settings
            && let Some(entry) = editor.tests.get_mut(editor.open)
        {
            // It is what the project has now, and is found there by its name if it was not there before.
            entry.script.test = entry.script.test.trim().to_string();
            if let Some(there) = &mut entry.kept.in_project {
                there.is_changed = false;
            }
        }
        self.hold_tests();
        self.keep_tests();
    }

    /// Takes the open test, or on Settings those, out of the project. They stay on this computer.
    pub(super) fn take_out_of_project(&mut self) {
        let editor = &self.simulation.script;
        let id = if self.settings_shown() {
            self.simulation.manage.shared.as_ref().map(|s| s.id)
        } else {
            editor.tests.get(editor.open).and_then(|t| t.kept.in_project.as_ref()).map(|x| x.id)
        };
        let Some(test) = id else { return };
        self.remove_from_project(test);
        self.hold_tests();
        self.keep_tests();
    }

    /// Takes what is at `test` out of the project. Whether it is out; else why not is said.
    pub(super) fn remove_from_project(&mut self, test: AttachmentId) -> bool {
        let failed = self.edit_beside_trial(|app| app.run_typed::<Removetest>(&RemovetestParams { test }));
        let is_done = failed.is_none();
        self.simulation.script.failed = failed;
        is_done
    }

    /// Over the settings: the project keeps others, and a button that takes them.
    pub(super) fn others_in_project(&mut self, ui: &mut egui::Ui, setup: &Setup) {
        let Some(shared) = self.simulation.manage.shared.as_ref().filter(|s| s.setup != *setup) else { return };
        let theirs = shared.setup.clone();
        let mut take = false;
        let inside = Stack::inside(ui);
        Stack::frame().show(ui, |ui| {
            ui.set_width(inside);
            ui.horizontal(|ui| {
                ui.set_min_height(size::CONTROL);
                take = ui.add(Button::new(tr!("simulation.tests.use_those")).small()).clicked();
                prim::note(ui, tr!("simulation.tests.project_has_others"), Tone::Neutral);
            });
        });
        ui.add_space(space::M);
        if take {
            self.use_settings(theirs);
        }
    }
}
