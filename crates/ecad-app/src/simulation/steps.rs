//! The card **Script**: the test step by step, as text, and what came of it.

use ecad_electrical::checks::Severity;
use ecad_electrical::circuits::simulation::script::{Outcome, Script, Step, StepResult};
use ecad_text_macros::tr;
use ecad_widgets::control::{TextArea, TextEntry, ValueBox, code_view};
use ecad_widgets::paging::{self, LongLists, Pager};
use ecad_widgets::prim::{self, Button, Kind, Segmented, Tone};
use ecad_widgets::tokens::{Icon, line, radius, size, space, ui_type};
use eframe::egui::{self, Rect, RichText, pos2, vec2};

use super::check;
use super::script::{Editor, Kept, Note, Tab, Wrong};
use super::sentence::{Piece, pieces, short, with};
use super::words;
use crate::shell::app::App;
use crate::shell::pick::PickFor;

/// The columns beside a sentence: its number, how it went, and what moves it and takes it off.
const NUMBER_W: f32 = 22.0;
const MARK_W: f32 = 18.0;
const TOOLS_W: f32 = 40.0;
/// What moves a step and takes it off, and the icon in it.
const TOOL: f32 = 18.0;
const TOOL_ICON: f32 = 10.0;
/// The width of a number's field round its digits, and its least.
const FIELD_PAD: f32 = 20.0;
const FIELD_LEAST: f32 = 42.0;
/// The height of a step with one line, and what each more line takes.
const STEP_H: f32 = 28.0;
const MORE_H: f32 = 26.0;
/// Between two words.
const WORD_GAP: f32 = 4.0;
/// The least that is left for the steps, the text or the result. A long one scrolls or is in pages, so that what runs and stops the test
/// stays in sight.
const LEAST: f32 = 180.0;
/// What stands under the text and under the result.
const FOOT: f32 = 95.0;
/// About the height of what came of a step, for how many make a page.
const ROW_H: f32 = 34.0;
/// The most steps that are drawn at once: more are read as text.
const DRAWN: usize = 300;
/// The height of a line of the text, and the least of them.
const LINE_H: f32 = 14.0;
const LINES: usize = 10;
/// About so many characters of a note stand on a line of it, and the lines it has while it is typed in: with less a field does not hold
/// what is in it.
const NOTE_LINE: usize = 38;
const NOTE_LINES: std::ops::RangeInclusive<usize> = 5..=7;
/// The stable ids of the text and of the name.
const TEXT: &str = "ecad.simulation.script.text";
const NAME: &str = "ecad.simulation.script.name";

/// What a person did in the card.
enum Did {
    Run,
    Stop,
    Set(Script),
    Wait,
    Add(Step),
    UseText,
    /// The text is the test's again.
    KeepOld,
    Load,
    Save(Kept),
}

/// How the test stands.
enum Stands {
    NotRun,
    Running { at: usize },
    Passed,
    Failed { at: usize },
    Stopped { at: usize },
}

/// The steps of `outcome` that were done, and where the first is that failed.
fn went(outcome: &Outcome) -> (usize, Option<usize>) {
    let done = outcome.steps.iter().take_while(|s| s.ok.is_some()).count();
    (done, outcome.steps.iter().position(|s| s.ok == Some(false)))
}

/// What came of the step at `i` of `steps`, in the round the test is in or was last in, with so many `done` over all rounds.
fn result(outcome: &Outcome, done: usize, steps: usize, at: Option<usize>, i: usize) -> Option<&StepResult> {
    // While it is at its first step of a round, that round has nothing yet.
    let last = if at.is_some() { done } else { done.saturating_sub(1) };
    let round = last.checked_div(steps)?;
    outcome.steps.get(round * steps + i).filter(|s| s.ok.is_some())
}

impl Editor {
    /// The step to have in sight: the one at work, else the one that failed, else the first with something wrong.
    fn looked_at(&self) -> Option<usize> {
        let failed = || went(self.outcome.as_ref()?).1?.checked_rem(self.script().steps.len());
        self.at.or_else(failed).or_else(|| self.wrong.iter().find_map(|w| w.step))
    }
}

impl App {
    fn test_stands(&self) -> Stands {
        let editor = &self.simulation.script;
        let steps = editor.script().steps.len().max(1);
        if let Some(at) = editor.at {
            return Stands::Running { at };
        }
        let Some(outcome) = &editor.outcome else { return Stands::NotRun };
        match went(outcome) {
            _ if outcome.passed => Stands::Passed,
            (_, Some(at)) => Stands::Failed { at: at % steps },
            (done, None) => Stands::Stopped { at: done % steps },
        }
    }

    /// What the header of the card says: how the test stands, or its name.
    pub(super) fn script_says(&self) -> String {
        let editor = &self.simulation.script;
        match self.test_stands() {
            Stands::NotRun => editor.script().test.clone(),
            Stands::Running { at } => tr!("simulation.script.at", step = at + 1, of = editor.script().steps.len()),
            Stands::Passed => tr!("simulation.results.passed").to_string(),
            Stands::Failed { at } => tr!("simulation.script.failed_at", step = at + 1),
            Stands::Stopped { at } => tr!("simulation.script.stopped", step = at + 1),
        }
    }

    /// Draws the test in a card `tall` high.
    pub(super) fn script_body(&mut self, ui: &mut egui::Ui, tall: f32) {
        let mut did = None;
        let is_testing = self.simulation.script.at.is_some();
        ui.horizontal(|ui| {
            let items = [tr!("simulation.script.steps"), tr!("simulation.script.json"), tr!("simulation.script.result")];
            let tabs = [Tab::Steps, Tab::Json, Tab::Outcome];
            let mut shown = tabs.iter().position(|t| *t == self.simulation.script.tab).unwrap_or(0);
            Segmented::new(&mut shown, &items).name("ecad.simulation.script").show(ui);
            self.simulation.script.tab = tabs.get(shown).copied().unwrap_or_default();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if is_testing {
                    if ui.add(Button::new(tr!("simulation.script.stop")).kind(Kind::Danger).small()).clicked() {
                        did = Some(Did::Stop);
                    }
                    return;
                }
                let run = Button::new(tr!("simulation.script.run")).kind(Kind::Primary).small();
                let why = self.test_cannot_run();
                if ui.add(if let Some(why) = why { run.disabled(why) } else { run }).clicked() {
                    did = Some(Did::Run);
                }
            });
        });
        ui.add_space(space::S);
        self.verdict(ui);
        did = match self.simulation.script.tab {
            Tab::Steps => self.steps(ui, !is_testing, tall),
            Tab::Json => self.test_text(ui, !is_testing, tall),
            Tab::Outcome => {
                self.result_list(ui, tall);
                None
            }
        }
        .or(did);
        did = self.file_buttons(ui, is_testing).or(did);
        // What stood under the steps in this picture is kept free for it in the next.
        let editor = &mut self.simulation.script;
        if editor.tab == Tab::Steps {
            editor.foot = ui.cursor().top() - editor.grown_to;
        }
        match did {
            Some(Did::Run) => self.run_test(),
            Some(Did::Stop) => self.stop_test(),
            Some(Did::Set(script)) => self.set_script(script),
            Some(Did::Wait) => self.add_wait(),
            Some(Did::Add(step)) => self.add_step(step),
            Some(Did::UseText) => {
                let text = self.simulation.script.text.clone();
                self.take_test(&text);
            }
            Some(Did::KeepOld) => {
                let script = self.simulation.script.script().clone();
                self.set_script(script);
            }
            Some(Did::Load) => self.choose_file(PickFor::Test),
            Some(Did::Save(kept)) => self.choose_file(PickFor::SaveTest(kept)),
            None => {}
        }
    }

    /// How the test stands, in one line.
    fn verdict(&self, ui: &mut egui::Ui) {
        let editor = &self.simulation.script;
        let of = editor.script().steps.len();
        let s = ecad_widgets::SHELL;
        let took = editor.outcome.as_ref().map(|o| seconds(o.took_ms)).unwrap_or_default();
        let (icon, ink, words) = match self.test_stands() {
            Stands::NotRun => return,
            Stands::Running { at } => (Icon::Play, s.accent_text, tr!("simulation.script.at", step = at + 1, of = of)),
            Stands::Passed => (Icon::Checks, s.ok, tr!("simulation.script.passed", time = took)),
            Stands::Failed { at } => (Icon::Close, s.error, tr!("simulation.script.failed", step = at + 1, time = took)),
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

    /// The name, the note and the steps, with what adds one.
    fn steps(&mut self, ui: &mut egui::Ui, can_change: bool, tall: f32) -> Option<Did> {
        let mut did = None;
        let script = self.simulation.script.script();
        let mut name = script.test.clone();
        if can_change || !name.is_empty() {
            let field = TextEntry::new(&mut name, tr!("simulation.script.name")).placeholder(tr!("simulation.script.name"));
            if field.author_id(NAME).bold(true).read_only(!can_change).show(ui).changed() {
                did = Some(Did::Set(Script { test: name, ..script.clone() }));
            }
        }
        let note = script.notes.clone().unwrap_or_default();
        if can_change {
            ui.add_space(space::XXS);
            if let Some(note) = self.note(ui, note) {
                let notes = Some(note).filter(|n| !n.trim().is_empty());
                did = Some(Did::Set(Script { notes, ..self.simulation.script.script().clone() }));
            }
        }
        ui.add_space(space::S);
        let count = self.simulation.script.script().steps.len();
        let height = room(ui, tall, self.simulation.script.foot);
        let list = egui::ScrollArea::vertical().id_salt("ecad.simulation.script.steps").max_height(height).auto_shrink([false, true]);
        let done = self.simulation.script.outcome.as_ref().map_or(0, |o| went(o).0);
        let looked_at = self.simulation.script.looked_at();
        list.show(ui, |ui| {
            ui.set_width(ui.available_width() - space::S);
            for i in 0..count.min(DRAWN) {
                did = self.step(ui, i, (done, looked_at == Some(i)), can_change).or(did.take());
            }
        });
        self.simulation.script.grown_to = ui.cursor().top();
        if count > DRAWN {
            prim::body(ui, &tr!("simulation.script.more_steps", n = count - DRAWN), true);
        }
        if count == 0 {
            prim::body(ui, tr!("simulation.script.no_steps"), true);
        }
        let editor = &self.simulation.script;
        if editor.script().repeat > 1 {
            prim::body(ui, &tr!("simulation.script.repeated", n = editor.script().repeat), true);
        }
        for w in editor.wrong.iter().filter(|w| w.step.is_none_or(|i| i >= DRAWN)) {
            prim::note(ui, &said(w), Tone::Error);
        }
        if !can_change {
            return did;
        }
        ui.add_space(space::S);
        if ui.add(Button::new(tr!("simulation.script.add_wait")).small()).clicked() {
            did = Some(Did::Wait);
        }
        ui.add_space(space::S);
        let last = self.simulation.last.and_then(|thing| self.circuit(|_, t| (t.name(thing), t.steps_for(thing))));
        match last {
            Some((name, steps)) => {
                prim::caption(ui, &tr!("simulation.script.add_for", name = name));
                if steps.is_empty() {
                    prim::body(ui, tr!("simulation.script.nothing_fits"), true);
                }
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(space::XS, space::XS);
                    for step in steps {
                        if ui.add(Button::new(&short(&step)).small()).on_hover_text(said_of(&step)).clicked() {
                            did = Some(Did::Add(step));
                        }
                    }
                });
            }
            None => _ = prim::body(ui, tr!("simulation.script.add_how"), true),
        }
        did
    }

    /// The note: one line, and a field of a few while it is typed in. What it is to be, once that changed.
    fn note(&mut self, ui: &mut egui::Ui, mut note: String) -> Option<String> {
        let name = tr!("simulation.script.note");
        let editor = &mut self.simulation.script;
        if editor.note == Note::Shown {
            let line = note.split_whitespace().collect::<Vec<_>>().join(" ");
            let hint = if line.is_empty() { name } else { "" };
            if ValueBox::new(&line, name).hint(hint).show(ui).on_hover_text(if note.is_empty() { name } else { &note }).clicked() {
                editor.note = Note::Opened;
            }
            return None;
        }
        let lines = (note.chars().count() / NOTE_LINE + 1).max(note.lines().count()).clamp(*NOTE_LINES.start(), *NOTE_LINES.end());
        let field = area(ui, TextArea::new(&mut note, name).rows(lines));
        if editor.note == Note::Opened {
            field.request_focus();
            editor.note = Note::Typed;
        } else if !field.has_focus() {
            editor.note = Note::Shown;
        }
        field.changed().then_some(note)
    }

    /// One step: its number, how it went, its sentence, and what moves it and takes it off. So many steps are `done` over all rounds.
    fn step(&mut self, ui: &mut egui::Ui, i: usize, (done, is_looked_at): (usize, bool), can_change: bool) -> Option<Did> {
        let editor = &mut self.simulation.script;
        let step = editor.script().steps.get(i)?.step.clone();
        let count = editor.script().steps.len();
        let at_work = editor.at == Some(i);
        let result = editor.outcome.as_ref().and_then(|o| result(o, done, count, editor.at, i)).cloned();
        let s = ecad_widgets::SHELL;
        let c32 = ecad_widgets::color;
        let mut changed = None;
        let behind = ui.painter().add(egui::Shape::Noop);
        let top = ui.cursor().min;
        let width = ui.available_width();
        let mut flow =
            Flow { left: top.x + NUMBER_W + MARK_W, right: top.x + width - TOOLS_W, at: pos2(top.x + NUMBER_W + MARK_W, top.y + STEP_H / 2.0) };
        let all = pieces(&step);
        for (n, piece) in all.iter().cloned().enumerate() {
            // The unit of a number stays with it.
            let unit = all.get(n + 1).and_then(|p| if let Piece::Words(words) = p { words.split(' ').next() } else { None });
            let beside = unit.map_or(0.0, |unit| crate::shell::bar::text_width(ui, unit, ui_type::BODY) + WORD_GAP);
            match piece {
                Piece::Words(words) => flow.words(ui, &words, ui_type::BODY, s.text_2, 0.0),
                Piece::Name(name) => flow.words(ui, &name, ui_type::BODY_EMPHASIS, s.text, 0.0),
                Piece::Number(_, value) if !can_change => flow.words(ui, &value.to_string(), ui_type::BODY_EMPHASIS, s.text, beside),
                Piece::Number(called, value) => {
                    if let Some(to) = number(ui, &mut flow, beside, (i, called), value, &mut editor.typing) {
                        changed = with(&step, called, to);
                    }
                }
            }
        }
        let low = pos2(flow.left, flow.at.y + STEP_H / 2.0);
        let mut child =
            ui.new_child(egui::UiBuilder::new().id_salt(("step", i)).max_rect(Rect::from_min_size(low, vec2(flow.right - flow.left, 0.0))));
        let mut below = 0.0;
        let found = result.as_ref().filter(|r| r.ok == Some(false)).and_then(|r| Some(words::told(&r.found_said, r.found.as_ref()?)));
        for why in found.iter().chain(editor.wrong.iter().filter(|w| w.step == Some(i)).map(|w| &w.why)) {
            prim::note(&mut child, why, Tone::Error);
            below = child.min_rect().bottom() - low.y + space::XS;
        }
        let (row, all) = ui.allocate_exact_size(vec2(width, low.y - top.y + below), egui::Sense::hover());
        all.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, said_of(&step)));
        all.on_hover_text(said_of(&step));
        if at_work {
            let lit = egui::epaint::RectShape::filled(row, ecad_widgets::style::corner(radius::CHIP), c32(s.accent_soft));
            ui.painter().set(behind, lit);
        }
        if is_looked_at && editor.seen != Some(i) {
            editor.seen = Some(i);
            ui.scroll_to_rect(row, None);
        }
        let middle = top.y + STEP_H / 2.0;
        let font = ecad_widgets::fonts::font(ui.ctx(), ui_type::SMALL);
        let right = pos2(top.x + NUMBER_W - space::XS, middle);
        ui.painter().text(right, egui::Align2::RIGHT_CENTER, (i + 1).to_string(), font, c32(s.text_3));
        let mark = Rect::from_center_size(pos2(top.x + NUMBER_W + MARK_W / 2.0 - space::XXS, middle), vec2(size::CHEVRON, size::CHEVRON) * MARK_PART);
        if let Some(ok) = result.and_then(|r| r.ok) {
            let (icon, ink) = if ok { (Icon::Checks, s.ok) } else { (Icon::Close, s.error) };
            ecad_widgets::icons::paint(ui.painter(), mark, icon, c32(ink));
        } else if at_work {
            ecad_widgets::icons::paint(ui.painter(), mark, Icon::Play, c32(s.accent_text));
        }
        let mut steps = None;
        if can_change {
            let left = row.right() - TOOLS_W + space::XXS;
            let place = |x: f32, y: f32| Rect::from_center_size(pos2(x, middle + y), vec2(TOOL, STEP_H / 2.0));
            let n = i + 1;
            if i > 0 && tool(ui, place(left + TOOL / 2.0, -STEP_H / 4.0), Icon::ChevronUp, &tr!("simulation.script.up", n = n)) {
                steps = Some(Moved::Up);
            }
            if n < count && tool(ui, place(left + TOOL / 2.0, STEP_H / 4.0), Icon::ChevronDown, &tr!("simulation.script.down", n = n)) {
                steps = Some(Moved::Down);
            }
            if tool(ui, place(left + TOOL * 1.5, 0.0), Icon::Close, &tr!("simulation.script.remove", n = n)) {
                steps = Some(Moved::Off);
            }
        }
        if changed.is_none() && steps.is_none() {
            return None;
        }
        let mut script = editor.script().clone();
        if let (Some(to), Some(at)) = (changed, script.steps.get_mut(i)) {
            at.step = to;
        }
        match steps {
            Some(Moved::Up) if i > 0 => script.steps.swap(i - 1, i),
            Some(Moved::Down) if i + 1 < count => script.steps.swap(i, i + 1),
            Some(Moved::Off) => _ = script.steps.remove(i),
            Some(Moved::Up | Moved::Down) | None => {}
        }
        Some(Did::Set(script))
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
        let Some(outcome) = &editor.outcome else {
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

    /// The buttons for files, and that nothing of it is in the project.
    fn file_buttons(&self, ui: &mut egui::Ui, is_testing: bool) -> Option<Did> {
        let mut did = None;
        let editor = &self.simulation.script;
        ui.add_space(space::S);
        ui.horizontal(|ui| {
            let no_dialog = self.typed_paths().then(|| tr!("simulation.script.no_dialog"));
            let running = is_testing.then(|| tr!("simulation.script.is_running"));
            let button = |ui: &mut egui::Ui, words: &str, why: Option<&'static str>| {
                let b = Button::new(words).small();
                ui.add(if let Some(why) = why { b.disabled(why) } else { b }).clicked()
            };
            if button(ui, tr!("simulation.script.load"), running.or(no_dialog)) {
                did = Some(Did::Load);
            }
            if editor.tab == Tab::Outcome {
                let nothing = editor.outcome.is_none().then(|| tr!("simulation.script.no_result"));
                if button(ui, tr!("simulation.script.save_result"), running.or(nothing).or(no_dialog)) {
                    did = Some(Did::Save(Kept::Outcome));
                }
            } else {
                let unread = editor.is_changed.then(|| tr!("simulation.script.text_first"));
                let nothing = editor.script().steps.is_empty().then(|| tr!("simulation.script.no_steps_to_run"));
                if button(ui, tr!("simulation.script.save"), unread.or(nothing).or(no_dialog)) {
                    did = Some(Did::Save(Kept::Test));
                }
            }
        });
        if let Some(why) = &editor.failed {
            prim::note(ui, why, Tone::Error);
        }
        prim::note(ui, tr!("simulation.script.where"), Tone::Neutral);
        did
    }
}

/// The part of an icon's square a mark takes.
const MARK_PART: f32 = 0.8;

enum Moved {
    Up,
    Down,
    Off,
}

/// A step in words.
fn said_of(step: &Step) -> String {
    crate::text::said(&step.sentence())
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

/// Words and fields one after the other, on a new line where one has no room.
struct Flow {
    left: f32,
    right: f32,
    /// The next place, at the middle of its line.
    at: egui::Pos2,
}

impl Flow {
    /// The place for something `width` wide, on one line with the next that is `with` wide.
    fn place(&mut self, width: f32, with: f32) -> egui::Pos2 {
        if self.at.x > self.left && self.at.x + width + with > self.right {
            self.at = pos2(self.left, self.at.y + MORE_H);
        }
        let from = self.at;
        self.at.x += width + WORD_GAP;
        from
    }

    fn words(&mut self, ui: &egui::Ui, words: &str, style: ui_type::TypeStyle, ink: ecad_model::palette::Color, with: f32) {
        let ink = ecad_widgets::color(ink);
        for word in words.split(' ') {
            // One longer than a line is shown to the end of it, and whole under the pointer.
            let galley = ecad_widgets::table::cells::fitted(ui, word, style, ink, self.right - self.left);
            let from = self.place(galley.size().x, with);
            ui.painter().galley(from - vec2(0.0, galley.size().y / 2.0), galley, ink);
        }
    }
}

/// A number typed over in its place. What it is to be, once it was typed.
fn number(
    ui: &mut egui::Ui, flow: &mut Flow, with: f32, at: (usize, &'static str), value: f64, typing: &mut Option<(usize, &'static str, String)>,
) -> Option<f64> {
    let own = typing.as_ref().filter(|(i, n, _)| (*i, *n) == at).map(|(.., text)| text.clone());
    let mut text = own.unwrap_or_else(|| value.to_string());
    let width = (crate::shell::bar::text_width(ui, &text, ui_type::BODY) + FIELD_PAD).max(FIELD_LEAST);
    let from = flow.place(width, with);
    let name = tr!("simulation.script.number", n = at.0 + 1);
    let id = egui::Id::unique(("ecad.simulation.script.number", at));
    let place = Rect::from_min_size(from - vec2(0.0, size::CONTROL / 2.0), vec2(width, size::CONTROL));
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt(at).max_rect(place));
    let field = TextEntry::new(&mut text, &name).number("").id(id).width(width).show(&mut child);
    if field.changed() {
        *typing = Some((at.0, at.1, text));
        return None;
    }
    if !field.lost_focus() {
        return None;
    }
    let (.., text) = typing.take_if(|(i, n, _)| (*i, *n) == at)?;
    let is_left = ui.input(|i| i.key_pressed(egui::Key::Escape));
    super::panel::read_number(&text).filter(|to| !is_left && *to != value)
}

/// A small button with an icon.
fn tool(ui: &mut egui::Ui, at: Rect, icon: Icon, name: &str) -> bool {
    let s = ecad_widgets::SHELL;
    let r = ui.interact(at, ui.scope_id().with(("tool", name)), egui::Sense::click());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    if r.hovered() {
        ui.painter().rect_filled(at, ecad_widgets::style::corner(radius::CHIP), ecad_widgets::color(s.hover));
    }
    let ink = if r.hovered() { s.text } else { s.text_3 };
    ecad_widgets::icons::paint(ui.painter(), Rect::from_center_size(at.center(), vec2(TOOL_ICON, TOOL_ICON)), icon, ecad_widgets::color(ink));
    r.on_hover_text(name).clicked()
}
