//! What a person is asked before a test is lost: where a file brings one whose name is there already, and before one is deleted that
//! neither a file nor the project has.
//!
//! # Semantics
//! - A test that comes in is put beside those there are, so nothing is lost without a word. One that is the same as one there, with the
//!   setup it runs with, is that one.
//! - **A file from another project** has ids that this one does not know. When it knows none of them a person is asked once whether the
//!   devices are to be found by their tags; when it knows some the others were deleted, which is said at their steps.
//! - The setup that several tests of a file share goes into each of them, so that each does here what it does there.

use ecad_engine::simulation::tests;
use ecad_simulation::script::{Given, Script, TestSet};
use ecad_simulation::setup::Setup;
use ecad_text_macros::tr;
use ecad_widgets::dialog::{Dialog, action};
use ecad_widgets::paging;
use ecad_widgets::prim::{self, Kind, Segmented, Tone};
use ecad_widgets::tokens::{size, space};
use eframe::egui::{self, vec2};

use super::script::{Entry, Tab};
use crate::shell::app::App;

/// The dialog's stable id.
const DIALOG: &str = "ecad.simulation.tests.ask";
/// The most names seen at once.
const SEEN: usize = 8;

/// What is to become of a test whose name is there already.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Choice {
    Replace,
    /// It takes another name.
    #[default]
    Both,
    /// The one that is there stays as it is.
    Leave,
}

const CHOICES: [Choice; 3] = [Choice::Replace, Choice::Both, Choice::Leave];

/// What is asked.
#[derive(Debug, Clone)]
pub(crate) enum Asking {
    /// The tests of a file, and of those whose name is there what is to become of each, by its place.
    Load { tests: Vec<Script>, met: Vec<(usize, Choice)> },
    /// The tests of a file from another project, none of whose devices are here: whether they are to be found by their names.
    Foreign(TestSet),
    /// The test at this place is to be deleted, and neither a file nor the project has it.
    Delete(usize),
}

impl App {
    /// Reads the test or the tests in the file at `path`.
    pub fn load_test(&mut self, path: &str) {
        self.simulation.script.failed = None;
        if self.simulation.script.at.is_some() {
            return;
        }
        match tests::read_file(path) {
            Ok(text) => self.take_file(&text),
            Err(why) => self.simulation.script.failed = Some(why.to_string()),
        }
    }

    fn take_file(&mut self, text: &str) {
        let is_set = serde_json::from_str::<Given>(text).is_ok_and(|g| g.is_set());
        let read =
            if is_set { TestSet::from_json(text) } else { Script::from_json(text).map(|t| TestSet { setup: Setup::default(), tests: vec![t] }) };
        match read {
            Ok(set) if self.is_foreign(&set) => self.simulation.script.asking = Some(Asking::Foreign(set)),
            Ok(set) => self.take_set(&set),
            // Its text can be put right in the Script panel.
            Err(_) if !is_set && !self.manage_shown() => _ = self.take_test(text),
            Err(refusal) => self.simulation.script.failed = Some(super::words::refusal(&refusal)),
        }
    }

    /// Whether `set` has ids of devices and wires, and this project not one of them.
    fn is_foreign(&mut self, set: &TestSet) -> bool {
        let Some(reading) = self.drawn() else { return false };
        let shared = Script { setup: set.setup.clone(), ..super::script::empty() };
        let ids = set.tests.iter().chain([&shared]).flat_map(Script::ids);
        let found: Vec<bool> = ids.filter_map(|id| reading.drawn.has(&id)).collect();
        !found.is_empty() && !found.contains(&true)
    }

    /// The tests of `set`, each with the setup they share.
    fn take_set(&mut self, set: &TestSet) {
        let drawn = self.drawn();
        let whole = |t: &Script| drawn.as_ref().map_or_else(|| t.clone(), |d| d.drawn.over(t, &set.setup));
        let tests = set.tests.iter().map(whole).collect();
        self.take_tests(tests);
    }

    /// Puts `tests` beside those there are, or asks first.
    fn take_tests(&mut self, tests: Vec<Script>) {
        // Those that are there are held already: a file with names alone is the same as they are.
        let tests = self.held_tests(tests);
        let settings = self.simulation_view().setup;
        let drawn = self.drawn();
        let as_run = |t: &Script| drawn.as_ref().map_or_else(|| t.clone(), |d| d.drawn.over(t, &settings));
        let editor = &self.simulation.script;
        let there = |t: &Script| editor.tests.iter().find(|e| e.script.test == t.test && e.script != super::script::empty());
        let is_met = |t: &Script| there(t).is_some_and(|e| as_run(&e.script) != as_run(t));
        let met: Vec<(usize, Choice)> = tests.iter().enumerate().filter(|(_, t)| is_met(t)).map(|(i, _)| (i, Choice::default())).collect();
        if met.is_empty() {
            self.put_tests(tests, &[]);
        } else {
            self.simulation.script.asking = Some(Asking::Load { tests, met });
        }
    }

    /// Puts each of `tests` where it goes, and opens the first.
    fn put_tests(&mut self, tests: Vec<Script>, met: &[(usize, Choice)]) {
        let mut first = None;
        let none = super::script::empty();
        self.simulation.manage.export.show_summary();
        self.simulation.script.tests.retain(|e| e.script != none);
        for (i, mut test) in tests.into_iter().enumerate() {
            let choice = met.iter().find(|(at, _)| *at == i).map(|(_, choice)| *choice);
            let editor = &mut self.simulation.script;
            let there = editor.tests.iter().position(|e| e.script.test == test.test);
            let place = match (there, choice) {
                (Some(place), Some(Choice::Replace)) => {
                    if let Some(entry) = editor.tests.get_mut(place) {
                        entry.put(test, true);
                    }
                    place
                }
                (Some(place), Some(Choice::Leave)) => place,
                // It is the same, with the settings under it: a file has it.
                (Some(place), None) => {
                    if let Some(entry) = editor.tests.get_mut(place) {
                        entry.kept.saved = true;
                    }
                    place
                }
                (Some(_), Some(Choice::Both)) | (None, _) => {
                    test.test = editor.free_name(&test.test);
                    let is_as_its_file = choice.is_none();
                    if !self.add_test(test, is_as_its_file) {
                        break;
                    }
                    self.simulation.script.open
                }
            };
            first.get_or_insert(place);
        }
        if self.simulation.script.tests.is_empty() {
            self.simulation.script.tests.push(Entry::new(none, false));
        }
        if let Some(place) = first {
            // What was said of the last one stays.
            let failed = self.simulation.script.failed.take();
            self.open_test(place);
            (self.simulation.script.failed, self.simulation.script.tab) = (failed, Tab::Steps);
        }
    }

    /// Deletes the test that is open, or asks first.
    pub(super) fn delete_test(&mut self) {
        let editor = &mut self.simulation.script;
        let place = editor.open;
        let is_safe = editor.tests.get(place).is_none_or(|t| t.is_safe() || t.script.steps.is_empty());
        if is_safe {
            self.delete_at(place);
        } else {
            editor.asking = Some(Asking::Delete(place));
        }
    }

    /// Deletes the test at `place`, from the project too where that has it.
    fn delete_at(&mut self, place: usize) {
        let there = self.simulation.script.tests.get(place).and_then(|t| t.kept.in_project.as_ref()).map(|there| there.id);
        if there.is_none_or(|id| self.remove_from_project(id)) {
            self.drop_test(place);
        }
    }

    /// Asks what is to be asked.
    pub(super) fn ask_about_tests(&mut self, ctx: &egui::Context) {
        match self.simulation.script.asking.take() {
            Some(Asking::Load { tests, met }) => self.ask_which(ctx, tests, met),
            Some(Asking::Foreign(set)) => self.ask_by_tag(ctx, set),
            Some(Asking::Delete(place)) => self.ask_delete(ctx, place),
            None => {}
        }
    }

    fn ask_which(&mut self, ctx: &egui::Context, tests: Vec<Script>, mut met: Vec<(usize, Choice)>) {
        let editor = &self.simulation.script;
        let is_saved = |name: &str| editor.tests.iter().find(|e| e.script.test == name).is_some_and(Entry::is_safe);
        let words = [tr!("history.release_dialog.replace"), tr!("history.release_dialog.keep_both"), tr!("simulation.tests.leave")];
        let id = egui::Id::unique(DIALOG);
        let shown = Dialog::new(id, tr!("simulation.tests.there_already"), DIALOG).medium().show(
            ctx,
            |ui| {
                prim::body(ui, &tr!("simulation.tests.there_already_n", n = met.len()), true);
                ui.add_space(space::M);
                let row_h = size::ROW_GROUP + size::CONTROL_SMALL;
                // The room of a page bar is kept, also where there is none.
                let high = row_h * met.len().min(SEEN) as f32 + size::ROW_TABLE;
                ui.allocate_ui(vec2(ui.available_width(), high), |ui| {
                    ui.set_min_height(high);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let count = met.len();
                    paging::list(ui, id.with("list"), count, row_h, None, |ui, i| {
                        let Some((place, choice)) = met.get_mut(i) else { return };
                        let name = tests.get(*place).map(|t| t.test.as_str()).unwrap_or_default();
                        ui.horizontal(|ui| {
                            ui.set_min_height(size::ROW_GROUP);
                            let mut at = CHOICES.iter().position(|c| c == choice).unwrap_or(1);
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                Segmented::new(&mut at, &words).name(name).show(ui);
                                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                    ui.add(egui::Label::new(name).truncate());
                                });
                            });
                            *choice = CHOICES.get(at).copied().unwrap_or_default();
                        });
                        if !is_saved(name) {
                            prim::note(ui, tr!("simulation.tests.not_saved"), Tone::Warning);
                        }
                    });
                });
            },
            |ui| {
                let load = action(ui, tr!("simulation.tests.take"), Kind::Primary, "ecad.simulation.tests.take", None).clicked();
                let cancel = action(ui, tr!("agent.undo_session.cancel"), Kind::Secondary, "ecad.simulation.tests.cancel", None).clicked();
                (load, cancel)
            },
        );
        match shown.footer {
            (true, _) => self.put_tests(tests, &met),
            (false, true) => {}
            (false, false) if shown.closed => {}
            (false, false) => self.simulation.script.asking = Some(Asking::Load { tests, met }),
        }
    }

    fn ask_by_tag(&mut self, ctx: &egui::Context, set: TestSet) {
        let shown = Dialog::new(egui::Id::unique(DIALOG), tr!("simulation.tests.foreign_title"), DIALOG).small().show(
            ctx,
            |ui| prim::body(ui, tr!("simulation.tests.foreign_asks"), false),
            |ui| {
                let find = action(ui, tr!("simulation.tests.find_by_tag"), Kind::Primary, "ecad.simulation.tests.by_tag", None).clicked();
                let cancel = action(ui, tr!("agent.undo_session.cancel"), Kind::Secondary, "ecad.simulation.tests.cancel", None).clicked();
                (find, cancel)
            },
        );
        match shown.footer {
            (true, _) => {
                let shared = Script { setup: set.setup, ..super::script::empty() }.without_ids().setup;
                self.take_set(&TestSet { setup: shared, tests: set.tests.iter().map(Script::without_ids).collect() });
            }
            (false, true) => {}
            (false, false) if shown.closed => {}
            (false, false) => self.simulation.script.asking = Some(Asking::Foreign(set)),
        }
    }

    fn ask_delete(&mut self, ctx: &egui::Context, place: usize) {
        let Some(name) = self.simulation.script.tests.get(place).map(|t| t.script.test.clone()) else { return };
        let shown = Dialog::new(egui::Id::unique(DIALOG), tr!("simulation.tests.delete_title"), DIALOG).small().show(
            ctx,
            |ui| prim::body(ui, &tr!("simulation.tests.delete_asks", name = name), false),
            |ui| {
                let delete = action(ui, tr!("commands.actions.delete"), Kind::Danger, "ecad.simulation.tests.delete", None).clicked();
                let cancel = action(ui, tr!("agent.undo_session.cancel"), Kind::Secondary, "ecad.simulation.tests.cancel", None).clicked();
                (delete, cancel)
            },
        );
        match shown.footer {
            (true, _) => self.delete_at(place),
            (false, true) => {}
            (false, false) if shown.closed => {}
            (false, false) => self.simulation.script.asking = Some(Asking::Delete(place)),
        }
    }
}
