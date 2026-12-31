//! The card **Script**: a small test step by step, with what adds and runs it, as text, and what came of it.
//!
//! # Semantics
//! - It is for tests of up to [`MOST`] steps. With so many no more can be added here, and Manage goes on. A larger one is only followed, with the
//!   step at work in sight.
//! - Manage ▸ Tests has the same steps, wide ([`App::step_list`]), and the same buttons for them.
//! - The steps are [`step_list`]'s, and what adds one is in [`super::pickers`].

use std::collections::BTreeSet;

use ecad_electrical::checks::Severity;
use ecad_simulation::names::PositionNames;
use ecad_simulation::script::{Action, Group, Noted, Outcome, Script};
use ecad_text_macros::tr;
use ecad_widgets::control::{TextArea, TextEntry, code_view, link};
use ecad_widgets::paging::{self, LongLists, Pager};
use ecad_widgets::prim::{self, Button, IconButton, Kind, Tone};
use ecad_widgets::tokens::{Icon, line, radius, size, space, ui_type};
use eframe::egui::{self, Rect, RichText, pos2, vec2};

use super::check;
use super::pickers::MOST;
use super::script::{Kept, Tab, Wrong};
use super::stands::Stands;
use super::step_list::{self, Did as Step, Look};
use super::words;
use crate::commands::ribbon::SimulationRun;
use crate::shell::Tab as ShellTab;
use crate::shell::app::App;
use crate::shell::pick::PickFor;

/// The least that is left for the steps, the text or the result. A long one scrolls or is in pages, so that what runs and stops the test
/// stays in sight.
const LEAST: f32 = 180.0;
/// What stands under the text and under the result.
const FOOT: f32 = 95.0;
/// About the height of what came of a step, for how many make a page.
const ROW_H: f32 = 34.0;
/// The most steps that are written out at once in the result.
const DRAWN: usize = 300;
/// The height of a line of the text, and the least of them.
const LINE_H: f32 = 14.0;
const LINES: usize = 10;
/// How high the bar is that says how far a large test is.
const PROGRESS_H: f32 = 3.0;
/// The most tests seen at once in the list under the name.
const TESTS_SEEN: usize = 10;
/// The stable ids of the text and of the name.
const TEXT: &str = "ecad.simulation.script.text";
const NAME: &str = "ecad.simulation.script.name";

/// What a person did in the card.
enum Did {
    Run,
    Stop,
    /// Time goes on, or stands still.
    Pause,
    Set(Script),
    Open(usize),
    New,
    Steps(Step),
    /// The blocks to add one from, beside the button that is there.
    Blocks(Rect),
    Remove,
    PutBack,
    Manage,
    UseText,
    /// The text is the test's again.
    KeepOld,
    Show(Tab),
    Load,
    Save(Kept),
}

/// The steps of `outcome` that were done.
fn done(outcome: &Outcome) -> usize {
    outcome.steps.iter().take_while(|s| s.ok.is_some()).count()
}

impl App {
    /// What the header of the card says: how the test stands, or its name.
    pub(super) fn script_says(&self) -> String {
        let editor = &self.simulation.script;
        let stands = self.open_stands();
        match stands {
            Stands::NotRun { .. } if editor.script().steps.len() > MOST => tr!("simulation.step.count", n = editor.script().steps.len()),
            Stands::NotRun { .. } => tr!("simulation.step.count_of", n = editor.script().steps.len(), most = MOST),
            Stands::Running { at } => tr!("simulation.script.at", step = at + 1, of = editor.script().steps.len()),
            Stands::Passed | Stands::Outdated { .. } => stands.word().to_string(),
            Stands::Failed { at } => tr!("simulation.script.failed_at", step = at + 1),
            Stands::Stopped { at } => tr!("simulation.script.stopped", step = at + 1),
        }
    }

    /// Draws the test in a card `tall` high.
    pub(super) fn script_body(&mut self, ui: &mut egui::Ui, tall: f32) {
        let is_testing = self.simulation.script.at.is_some();
        let mut did = self.name_row(ui, is_testing);
        ui.add_space(space::S);
        did = self.run_row(ui, is_testing).or(did);
        ui.add_space(space::S);
        self.verdict(ui);
        did = match self.simulation.script.tab {
            Tab::Steps => self.steps(ui, is_testing, tall),
            Tab::Json => self.test_text(ui, !is_testing, tall),
            Tab::Outcome => {
                self.result_list(ui, tall);
                None
            }
        }
        .or(did);
        did = self.file_row(ui, is_testing).or(did);
        self.do_in_card(ui, did);
    }

    fn do_in_card(&mut self, ui: &egui::Ui, did: Option<Did>) {
        match did {
            Some(Did::Run) => self.run_test(),
            Some(Did::Stop) => self.stop_test(),
            Some(Did::Pause) => {
                let run = if self.simulation.now.is_running { SimulationRun::Pause } else { SimulationRun::Run };
                self.simulation_run(run);
            }
            Some(Did::Set(script)) => self.set_script(script),
            Some(Did::Open(place)) => self.open_test(place),
            Some(Did::New) => self.run_of_tests(SimulationRun::NewTest),
            Some(Did::Steps(did)) => self.do_to_steps(did),
            Some(Did::Blocks(_)) if self.manage_shown() => {
                let blocks = &mut self.simulation.manage.tests.blocks;
                (blocks.is_closed, blocks.is_asked) = (false, true);
            }
            Some(Did::Blocks(button)) => self.open_blocks(button, ui.ctx()),
            Some(Did::Remove) => {
                let editor = &self.simulation.script;
                let which = step_list::with_checks(&editor.script().steps, &editor.list.picked);
                self.do_to_steps(Step::Remove(which));
            }
            Some(Did::PutBack) => {
                if let Some((steps, _)) = self.simulation.script.taken.take() {
                    let script = Script { steps, ..self.simulation.script.script().clone() };
                    self.set_script(script);
                }
            }
            Some(Did::Manage) => {
                self.simulation.manage.show_tests();
                self.shell.state.set_tab(ShellTab::Manage);
            }
            Some(Did::UseText) => {
                let text = self.simulation.script.text.clone();
                self.take_test(&text);
            }
            Some(Did::KeepOld) => {
                let script = self.simulation.script.script().clone();
                self.set_script(script);
            }
            Some(Did::Show(tab)) => self.simulation.script.tab = tab,
            Some(Did::Load) => self.choose_file(PickFor::Test),
            Some(Did::Save(kept)) => self.choose_file(PickFor::SaveTest(kept)),
            None => {}
        }
    }

    /// Does what was done to the steps of the test that is open.
    pub(super) fn do_to_steps(&mut self, did: Step) {
        match did {
            Step::Set(steps, picked) => {
                let script = Script { steps, ..self.simulation.script.script().clone() };
                self.set_script(script);
                self.simulation.script.list.picked = picked;
            }
            Step::Remove(which) => {
                let before = self.simulation.script.script().clone();
                let count = which.len();
                if count == 0 {
                    return;
                }
                let kept = before.steps.iter().enumerate().filter(|(i, _)| !which.contains(i)).map(|(_, step)| step.clone()).collect();
                self.set_script(Script { steps: kept, ..before.clone() });
                let editor = &mut self.simulation.script;
                (editor.taken, editor.list.picked) = (Some((before.steps, count)), BTreeSet::new());
            }
            Step::Slot(place) => self.open_slot(place),
            Step::Named(name) => {
                let thing = self.thing_named(&name);
                self.fill_slot(thing);
            }
            Step::NotNamed => self.fill_slot(None),
            Step::Expects(place) => {
                let what = self.simulation.script.script().steps.get(place).and_then(|noted| noted.step.what().cloned());
                let thing = what.and_then(|what| self.circuit(|_, t| t.thing_held(&what))).flatten();
                let mut fits = thing.map(|thing| self.blocks_that_fit(thing)).unwrap_or_default();
                fits.retain(|offer| offer.block.group() == Group::Expect);
                let fits = fits.into_iter().filter_map(|offer| Some((offer.block, offer.step.ok()?))).collect();
                self.simulation.script.list.expects = Some((place, fits));
            }
            Step::GoTo(place) => {
                if let Some(thing) = self.thing_at_step(place) {
                    if self.manage_shown() {
                        self.go_to_drawn_thing(thing);
                    } else {
                        self.go_to_thing(thing);
                    }
                }
            }
            Step::Why(place, at) => {
                if let Some(thing) = self.thing_at_step(place) {
                    self.ask_why_off(thing, at);
                }
            }
        }
    }

    /// Of each step of the test that is open, what the positions are called that it turns something to. Empty: none does.
    fn step_positions(&mut self) -> Vec<PositionNames> {
        let turns = |noted: &Noted| matches!(noted.step, ecad_simulation::script::Step::Do { action: Action::Turn { .. }, .. });
        let steps = &self.simulation.script.script().steps;
        if !steps.iter().any(turns) {
            return Vec::new();
        }
        let steps = steps.clone();
        self.circuit(|_, t| steps.iter().map(|noted| t.positions_of(&noted.step)).collect()).unwrap_or_default()
    }

    fn thing_at_step(&mut self, place: usize) -> Option<ecad_simulation::model::Thing> {
        let what = self.simulation.script.script().steps.get(place)?.step.what()?.clone();
        self.circuit(|_, t| t.thing_held(&what))?
    }

    /// The name of the test, and the list of all of them.
    fn name_row(&mut self, ui: &mut egui::Ui, is_testing: bool) -> Option<Did> {
        let mut did = None;
        let script = self.simulation.script.script();
        let mut name = script.test.clone();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = space::XS;
            let field = TextEntry::new(&mut name, tr!("simulation.script.name")).placeholder(tr!("simulation.script.name"));
            let width = ui.available_width() - size::ICON_BUTTON - space::XS;
            if field.author_id(NAME).bold(true).read_only(is_testing).width(width).show(ui).changed() {
                did = Some(Did::Set(Script { test: name, ..script.clone() }));
            }
            let all = IconButton::new(Icon::ChevronDown, tr!("simulation.step.other_test"));
            let all = ui.add(if is_testing { all.disabled(tr!("simulation.script.is_running")) } else { all });
            egui::Popup::menu(&all).show(|ui| {
                ui.set_min_width(width);
                let editor = &self.simulation.script;
                let high = size::ROW_LIST * editor.tests.len().min(TESTS_SEEN) as f32 + size::ROW_TABLE;
                ui.allocate_ui(vec2(width, high), |ui| {
                    ui.set_min_height(high);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    paging::list(ui, egui::Id::unique("ecad.simulation.script.tests"), editor.tests.len(), size::ROW_LIST, None, |ui, i| {
                        let Some(entry) = editor.tests.get(i) else { return };
                        if prim::ListRow::new(super::manage::named(&entry.script.test)).selected(i == editor.open).show(ui).clicked() {
                            did = Some(Did::Open(i));
                        }
                    });
                });
                ui.separator();
                if prim::ListRow::new(tr!("simulation.tests.new_name")).show(ui).clicked() {
                    did = Some(Did::New);
                }
            });
        });
        did
    }

    /// What runs the test, holds it and stops it.
    fn run_row(&mut self, ui: &mut egui::Ui, is_testing: bool) -> Option<Did> {
        let mut did = None;
        let steps = self.simulation.script.script().steps.len();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = space::S;
            if !is_testing {
                let run = Button::new(tr!("simulation.script.run")).kind(Kind::Primary).small();
                let why = self.test_cannot_run(self.simulation.script.open);
                if ui.add(if let Some(why) = why { run.disabled(why) } else { run }).clicked() {
                    did = Some(Did::Run);
                }
                return;
            }
            let hold = if self.simulation.now.is_running { tr!("agent.banner.pause") } else { tr!("simulation.step.go_on") };
            if ui.add(Button::new(hold).small()).clicked() {
                did = Some(Did::Pause);
            }
            if ui.add(Button::new(tr!("simulation.script.stop")).kind(Kind::Danger).small()).clicked() {
                did = Some(Did::Stop);
            }
            let time = seconds(self.simulation.now.ms);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| prim::body(ui, &time, true));
        });
        if let Some(at) = self.simulation.script.at.filter(|_| steps > MOST) {
            let s = ecad_widgets::SHELL;
            ui.add_space(space::XS);
            let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), PROGRESS_H), egui::Sense::hover());
            let done = Rect::from_min_size(all.min, vec2(all.width() * at as f32 / steps as f32, all.height()));
            ui.painter().rect_filled(all, 0.0, ecad_widgets::color(s.line));
            ui.painter().rect_filled(done, 0.0, ecad_widgets::color(s.accent));
        }
        did
    }

    /// How the test stands, in one line.
    pub(super) fn verdict(&self, ui: &mut egui::Ui) {
        let of = self.simulation.script.script().steps.len();
        let s = ecad_widgets::SHELL;
        let took = self.open_outcome().map(|o| seconds(o.took_ms));
        let stands = self.open_stands();
        let (icon, ink, words) = match &stands {
            Stands::NotRun { why: None } => return,
            Stands::NotRun { why: Some(why) } => (Icon::Close, s.text_2, tr!("simulation.tests.did_not_run", why = why.clone())),
            Stands::Outdated { .. } => (Icon::History, s.text_2, stands.why().unwrap_or_default()),
            Stands::Running { at } => (Icon::Play, s.accent_text, tr!("simulation.script.at", step = at + 1, of = of)),
            Stands::Passed => {
                (Icon::Checks, s.ok, took.map_or_else(|| stands.word().to_string(), |time| tr!("simulation.script.passed", time = time)))
            }
            Stands::Failed { at } => {
                let words = took.map(|time| tr!("simulation.script.failed", step = at + 1, time = time));
                (Icon::Close, s.error, words.or_else(|| stands.why()).unwrap_or_default())
            }
            Stands::Stopped { at } => (Icon::Stop, s.text_2, tr!("simulation.script.stopped", step = at + 1)),
        };
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = space::S;
            let (at, _) = ui.allocate_exact_size(vec2(size::ICON, size::ICON), egui::Sense::hover());
            ecad_widgets::icons::paint(ui.painter(), at, icon, ecad_widgets::color(ink));
            let font = ecad_widgets::fonts::font(ui.ctx(), ui_type::BODY_EMPHASIS);
            ui.add(egui::Label::new(RichText::new(&words).font(font).color(ecad_widgets::color(ink))).wrap());
        });
        ui.add_space(space::S);
    }

    /// The steps of the test that is open in a list `height` high that scrolls, and what is wrong with the whole of it.
    pub(super) fn step_list(&mut self, ui: &mut egui::Ui, height: f32, (can_change, is_wide): (bool, bool)) -> Option<Step> {
        let now_ms = self.simulation.now.ms;
        let positions = self.step_positions();
        let (outcome, has_page) = (self.open_outcome(), !self.manage_shown());
        let editor = &mut self.simulation.script;
        let mut list = std::mem::take(&mut editor.list);
        let done = outcome.as_deref().map_or(0, done);
        let since = done.checked_sub(1).and_then(|i| outcome.as_ref()?.steps.get(i)?.at_ms).unwrap_or(0);
        let look = Look {
            steps: &editor.script().steps,
            positions: &positions,
            wrong: &editor.wrong,
            outcome: outcome.as_deref(),
            done,
            at: editor.at,
            ran_ms: now_ms.saturating_sub(since),
            can_change,
            slot: editor.slot.as_ref().filter(|_| can_change),
            is_wide,
            has_page,
        };
        let mut did = None;
        if is_wide {
            step_list::heads(ui, ui.available_width() - space::S);
        }
        let area = egui::ScrollArea::vertical().id_salt("ecad.simulation.script.steps").max_height(height).auto_shrink([false, true]);
        area.show(ui, |ui| {
            ui.set_width(ui.available_width() - space::S);
            did = list.show(ui, &look);
        });
        editor.list = list;
        if let Some(slot) = &mut editor.slot {
            slot.is_open = true;
        }
        did
    }

    /// The steps, with what adds one and takes one off.
    fn steps(&mut self, ui: &mut egui::Ui, is_testing: bool, tall: f32) -> Option<Did> {
        let count = self.simulation.script.script().steps.len();
        let is_large = count > MOST;
        let height = room(ui, tall, self.simulation.script.foot);
        let mut did = self.step_list(ui, height, (!is_testing && !is_large, false)).map(Did::Steps);
        let foot = ui.cursor().top();
        if count == 0 {
            prim::body(ui, tr!("simulation.step.no_steps"), true);
        }
        self.wrong_whole(ui);
        ui.add_space(space::S);
        if is_large {
            ui.horizontal(|ui| {
                if link(ui, tr!("simulation.step.open_manage")).clicked() {
                    did = Some(Did::Manage);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| prim::body(ui, tr!("simulation.step.view_only"), true));
            });
        } else if !is_testing {
            did = self.step_buttons(ui).or(did);
            if count == MOST {
                ui.add_space(space::XS);
                prim::body(ui, &tr!("simulation.step.is_full", most = MOST), true);
                if link(ui, tr!("simulation.step.go_on_in_manage")).clicked() {
                    did = Some(Did::Manage);
                }
            }
        }
        // What stood under the steps in this picture is kept free for it in the next.
        self.simulation.script.foot = ui.cursor().top() - foot + FILES_H;
        did
    }

    /// That it is gone through several times, and what is wrong with the whole of it.
    pub(super) fn wrong_whole(&self, ui: &mut egui::Ui) {
        let editor = &self.simulation.script;
        if editor.script().repeat > 1 {
            prim::body(ui, &tr!("simulation.script.repeated", n = editor.script().repeat), true);
        }
        for w in editor.wrong.iter().filter(|w| w.step.is_none()) {
            prim::note(ui, &said(w), Tone::Error);
        }
    }

    /// [`App::step_buttons`] in Manage, where the blocks stand beside the steps.
    pub(super) fn step_tools(&mut self, ui: &mut egui::Ui) {
        let did = self.step_buttons(ui);
        self.do_in_card(ui, did);
    }

    /// **Add step** and **Remove step**, and what brings back what was taken off.
    fn step_buttons(&mut self, ui: &mut egui::Ui) -> Option<Did> {
        let is_manage = self.manage_shown();
        let mut did = None;
        let editor = &self.simulation.script;
        let picked = step_list::with_checks(&editor.script().steps, &editor.list.picked).len();
        let mut row = |ui: &mut egui::Ui| {
            ui.spacing_mut().item_spacing.x = space::S;
            let why = self.cannot_add();
            let add = Button::new(tr!("simulation.step.add")).kind(if is_manage { Kind::Primary } else { Kind::Secondary }).small();
            let add = ui.add(if let Some(why) = &why { add.disabled(why) } else { add });
            if add.clicked() {
                did = Some(Did::Blocks(add.rect));
            }
            let words = if picked > 1 { tr!("simulation.step.remove_n", n = picked) } else { tr!("simulation.step.remove").to_string() };
            let off = Button::new(&words).small();
            if ui.add(if picked == 0 { off.disabled(tr!("simulation.steps.pick_first")) } else { off }).clicked() {
                did = Some(Did::Remove);
            }
            if is_manage && picked > 0 {
                prim::body(ui, &tr!("simulation.step.n_picked", n = picked), true);
            }
            if is_manage {
                did = put_back(ui, editor.taken.as_ref().map(|(_, count)| *count)).or(did.take());
            }
        };
        // In Manage it is a part of a row that is there.
        if is_manage {
            row(ui)
        } else {
            _ = ui.horizontal(row)
        }
        if !is_manage && editor.taken.is_some() {
            ui.horizontal(|ui| did = put_back(ui, editor.taken.as_ref().map(|(_, count)| *count)).or(did.take()));
        }
        did
    }

    /// The test as text, to be changed.
    fn test_text(&mut self, ui: &mut egui::Ui, can_change: bool, tall: f32) -> Option<Did> {
        let mut did = None;
        let lines = ((room(ui, tall, FOOT) / LINE_H) as usize).max(LINES);
        let editor = &mut self.simulation.script;
        ui.add_enabled_ui(can_change, |ui| {
            if area(ui, TextArea::new(&mut editor.text, tr!("simulation.script.text")).author_id(TEXT).rows(lines)).changed() {
                editor.is_changed = true;
                editor.refused.clear();
            }
        });
        for w in &editor.refused {
            prim::note(ui, &said(w), Tone::Error);
        }
        if editor.is_changed {
            ui.add_space(space::S);
            ui.horizontal(|ui| {
                if ui.add(Button::new(tr!("simulation.script.use_text")).kind(Kind::Primary).small()).clicked() {
                    did = Some(Did::UseText);
                }
                if ui.add(Button::new(tr!("simulation.script.keep_old")).small()).clicked() {
                    did = Some(Did::KeepOld);
                }
            });
        }
        did
    }

    /// What came of each step, when, and what else went wrong meanwhile.
    fn result_list(&self, ui: &mut egui::Ui, tall: f32) {
        let editor = &self.simulation.script;
        // One that is outdated is still to be read here: the line over it says what it is worth.
        let own = editor.tests.get(editor.open).and_then(|t| t.outcome.as_ref());
        let Some(outcome) = editor.at.and(editor.outcome.as_ref()).or(own) else {
            prim::body(ui, tr!("simulation.script.no_result"), true);
            return;
        };
        let mut text = String::new();
        paged(ui, "ecad.simulation.script.result", outcome.steps.len(), room(ui, tall, FOOT), |ui, rows| {
            text.clear();
            for (i, step) in outcome.steps.iter().enumerate().take(rows.end).skip(rows.start) {
                let how = match step.ok {
                    Some(true) => tr!("simulation.script.ok"),
                    Some(false) => tr!("simulation.script.not_ok"),
                    None => tr!("simulation.script.not_run"),
                };
                let when = step.at_ms.map(|ms| format!("{}  ", seconds(ms))).unwrap_or_default();
                text.push_str(&format!("{}. {when}{how}\n   {}\n", i + 1, words::told(&step.step_said, &step.step)));
                if let Some(found) = step.found.as_ref().filter(|_| step.ok.is_some()) {
                    text.push_str(&format!("   {}\n", words::told(&step.found_said, found)));
                }
            }
            code_view(ui, text.trim_end(), tr!("simulation.script.result"), None);
        });
        if outcome.notices.is_empty() {
            return;
        }
        ui.add_space(space::S);
        prim::caption(ui, tr!("simulation.script.notices"));
        for told in outcome.notices.iter().take(DRAWN) {
            let said = check::Said {
                severity: Severity::Warning,
                name: told.about.clone(),
                says: words::told(&told.said, &told.what),
                from_ms: told.at_ms,
                to_ms: None,
                yours: false,
                place: None,
                page: None,
                help: None,
            };
            check::row(ui, &said, None);
        }
    }

    /// What loads and saves, and what shows the test otherwise.
    fn file_row(&self, ui: &mut egui::Ui, is_testing: bool) -> Option<Did> {
        let mut did = None;
        let editor = &self.simulation.script;
        ui.add_space(space::S);
        ui.separator();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = space::L;
            let no_dialog = self.typed_paths().then(|| tr!("simulation.script.no_dialog"));
            let running = is_testing.then(|| tr!("simulation.script.is_running"));
            let go = |ui: &mut egui::Ui, words: &str, why: Option<&'static str>| {
                ui.add_enabled_ui(why.is_none(), |ui| {
                    let r = link(ui, words);
                    let r = if let Some(why) = why { r.on_disabled_hover_text(why) } else { r };
                    r.clicked()
                })
                .inner
            };
            if go(ui, tr!("simulation.script.load"), running.or(no_dialog)) {
                did = Some(Did::Load);
            }
            if editor.tab == Tab::Outcome {
                let nothing = editor.tests.get(editor.open).is_none_or(|t| t.outcome.is_none()).then(|| tr!("simulation.script.no_result"));
                if go(ui, tr!("simulation.script.save_result"), running.or(nothing).or(no_dialog)) {
                    did = Some(Did::Save(Kept::Outcome));
                }
            } else {
                let unread = editor.is_changed.then(|| tr!("simulation.script.text_first"));
                let nothing = editor.script().steps.is_empty().then(|| tr!("simulation.script.no_steps_to_run"));
                if go(ui, tr!("simulation.script.save"), unread.or(nothing).or(no_dialog)) {
                    did = Some(Did::Save(Kept::Test));
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = space::L;
                let all = [
                    (Tab::Outcome, tr!("simulation.script.result")),
                    (Tab::Json, tr!("simulation.script.json")),
                    (Tab::Steps, tr!("simulation.script.steps")),
                ];
                for (tab, words) in all.into_iter().filter(|(tab, _)| *tab != editor.tab) {
                    if go(ui, words, None) {
                        did = Some(Did::Show(tab));
                    }
                }
            });
        });
        if let Some(why) = &editor.failed {
            prim::note(ui, why, Tone::Error);
        }
        did
    }
}

/// About the height of the row for files, with what stands round it.
const FILES_H: f32 = 48.0;

/// How many steps were `taken` off last, with the way to bring them back.
fn put_back(ui: &mut egui::Ui, taken: Option<usize>) -> Option<Did> {
    prim::body(ui, &tr!("simulation.step.taken_off", n = taken?), true);
    link(ui, tr!("simulation.step.put_back")).clicked().then_some(Did::PutBack)
}

/// What is wrong, with its step.
fn said(w: &Wrong) -> String {
    match w.step {
        Some(i) => tr!("simulation.script.step_wrong", step = i + 1, why = w.why.clone()),
        None => w.why.clone(),
    }
}

/// `1.25 s`.
fn seconds(ms: u64) -> String {
    format!("{:.2} s", ms as f64 / 1000.0)
}

/// The height left for what grows with the test, in a panel `tall` high with `foot` under it.
fn room(ui: &egui::Ui, tall: f32, foot: f32) -> f32 {
    let used = ui.cursor().top() - ui.min_rect().top();
    (tall - used - foot).max(LEAST)
}

/// `count` rows as the setting for long lists has it: the page that fits in `room` with the bar that turns it, or all of them one under
/// the other, which the panel scrolls.
fn paged(ui: &mut egui::Ui, id: &str, count: usize, room: f32, mut draw: impl FnMut(&mut egui::Ui, std::ops::Range<usize>)) {
    if LongLists::shown(ui.ctx()) == LongLists::Scroll {
        draw(ui, 0..count.min(DRAWN));
        if count > DRAWN {
            prim::body(ui, &tr!("simulation.script.more_steps", n = count - DRAWN), true);
        }
        return;
    }
    let id = egui::Id::unique(id);
    let pager = Pager::new(count, paging::rows_that_fit(room, ROW_H), paging::page(ui.ctx(), id));
    draw(ui, pager.rows(count));
    if pager.pages > 1 {
        paging::bar(ui, id, pager);
    }
}

/// `area` with a line round it, as every other field has one.
fn area(ui: &mut egui::Ui, area: TextArea<'_>) -> egui::Response {
    let top = ui.cursor().min;
    let width = ui.available_width();
    let r = area.show(ui);
    let all = Rect::from_min_max(top, pos2(top.x + width, ui.cursor().top()));
    if !r.has_focus() {
        let edge = egui::Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(ecad_widgets::SHELL.line_strong));
        ui.painter().rect_stroke(all, ecad_widgets::style::corner(radius::FIELD), edge, egui::StrokeKind::Inside);
    }
    r
}
