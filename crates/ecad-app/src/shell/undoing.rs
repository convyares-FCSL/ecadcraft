//! Undo and Redo ask first when the change was made on another screen: they say what it was and where, and the next press
//! does it.
//!
//! - Each change made while the project is open is kept with the screen it was made on ([`Screen`]), here and not in the
//!   project. An undo and a redo keep the screen of the change they are of.
//! - [`App::note_steps`] reads the new changes at the start of a frame, before its input does anything. A change belongs to the
//!   screen that the command making it leads to, so one that is followed by another screen in its frame or the next moves there. Where the
//!   person went there ([`App::walks`]), or wrote it by leaving Settings, it stays with the screen that was left.
//! - Undo and Redo go back and forth over the steps just taken without a question, until something else is done.
//! - While a symbol or a title block is drawn in the Library, the key and the button are of that draft
//!   ([`crate::shell::keys::steps_a_draft`]), which nothing of this page is about.
//! - The key, the button and a typed command all go through the engine's one undo, which asks [`Steps::ask`] while the person is
//!   at it ([`App::by_hand`]). What an agent undoes, and a dialog that undoes for itself, is not asked about.
//! - A question, and the answer that lets the steps after it go without one, lasts until something else is done
//!   ([`App::watch_actions`]).

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use ecad_file::schema::BranchId;
use ecad_model::{Author, Transaction, TxId, TxKind};
use ecad_text_macros::tr;
use ecad_widgets::tokens::{line, radius, space, ui_type};
use eframe::egui::{self, Event, Key, Rect, vec2};

use crate::shell::app::App;
use crate::shell::{Tab, Workspace, bar, keymap};

/// The question's stable id.
const QUESTION: &str = "ecad.undo.question";
/// The widest the question is before its words wrap.
const QUESTION_W: f32 = 420.0;

/// What is shown in the window: a change is undone at once where it was made.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Screen {
    #[default]
    Home,
    Settings,
    Shown(Workspace, Tab),
}

impl Screen {
    /// The screen shown now. Tabs that show the same page are one screen.
    fn of(t: &App) -> Screen {
        if t.shell.settings_open {
            return Screen::Settings;
        }
        if t.home_shown() {
            return Screen::Home;
        }
        let (w, tab) = (t.shell.state.workspace, t.shell.state.tab());
        Screen::Shown(w, if w.shows_page(tab) { w.first_tab() } else { tab })
    }

    /// Its name: the workspace's, and the tab's where that is another.
    fn name(self) -> String {
        match self {
            Screen::Home => tr!("shell.title_bar.home").to_string(),
            Screen::Settings => crate::text::label(crate::shell::SETTINGS).to_string(),
            Screen::Shown(Workspace::Draw, _) => Workspace::Draw.label().to_string(),
            Screen::Shown(w, tab) if w.label() == tab.label() => w.label().to_string(),
            Screen::Shown(w, tab) => format!("{} ▸ {}", w.label(), tab.label()),
        }
    }
}

/// Where a change comes from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
enum Origin {
    Screen(Screen),
    Agent(String),
    /// It was made before the project was opened.
    #[default]
    Unknown,
}

impl Origin {
    /// `what` was changed, with where or by whom when that is known.
    fn words(&self, what: String) -> String {
        match self {
            Origin::Screen(s) => tr!("shell.undoing.in", what = what, place = s.name()),
            Origin::Agent(name) => tr!("shell.undoing.by", what = what, name = name.clone()),
            Origin::Unknown => what,
        }
    }
}

/// What Undo or Redo asked about.
#[derive(Debug)]
struct Question {
    undo: bool,
    step: TxId,
    from: Origin,
    words: String,
    /// The press after it came: steps from the same place go without a question.
    answered: bool,
}

/// What is known of the changes, shared with the engine's undo.
#[derive(Debug, Default)]
struct Steps {
    /// The person presses or types now.
    by_hand: bool,
    here: Screen,
    made: HashMap<TxId, Origin>,
    question: Option<Question>,
    /// The undos and redos the person made with nothing else in between: taking one back needs no question.
    run: HashSet<TxId>,
    /// An undo or a redo was asked for since the last look: what it did is no action in between.
    stepped: bool,
}

impl Steps {
    /// Something else was done.
    fn forget(&mut self) {
        self.question = None;
        self.run.clear();
    }

    /// Where `t` comes from, for one that is new and was made on `screen`; `log` holds the step it takes back, if it is an undo or
    /// a redo.
    fn origin_of_new(&self, t: &Transaction, screen: Screen, log: &[Transaction]) -> Origin {
        if let Author::Agent(name) = &t.author {
            return Origin::Agent(name.clone());
        }
        let (TxKind::Undo { of } | TxKind::Redo { of }) = t.kind else { return Origin::Screen(screen) };
        self.made.get(&of).cloned().or_else(|| log.iter().rev().find(|x| x.id == of).map(|x| self.origin(x))).unwrap_or_default()
    }

    fn origin(&self, t: &Transaction) -> Origin {
        match (&t.author, self.made.get(&t.id)) {
            (_, Some(known)) => known.clone(),
            (Author::Agent(name), None) => Origin::Agent(name.clone()),
            (Author::User, None) => Origin::Unknown,
        }
    }

    /// The question about `step`, which is to be undone (`undo`) or done again; none lets it.
    fn ask(&mut self, step: &Transaction, undo: bool) -> Option<String> {
        if !self.by_hand {
            return None;
        }
        self.stepped = true;
        if self.run.contains(&step.id) {
            self.question = self.question.take().filter(|q| q.undo == undo && q.answered);
            return None;
        }
        let from = self.origin(step);
        if from == Origin::Screen(self.here) {
            self.question = self.question.take().filter(|q| q.undo == undo && q.answered);
            return None;
        }
        if let Some(q) = self.question.as_mut().filter(|q| q.undo == undo && q.from == from && (q.answered || q.step == step.id)) {
            q.answered = true;
            return None;
        }
        let change = from.words(crate::history::words::step(&step.label));
        let words = if undo { tr!("shell.undoing.ask_undo", change = change) } else { tr!("shell.undoing.ask_redo", change = change) };
        self.question = Some(Question { undo, step: step.id, from, words: words.clone(), answered: false });
        Some(words)
    }
}

/// What the program has done so far: another value is an action.
type Done = (Option<BranchId>, u64, u64, Screen);

/// The window's side of it.
#[derive(Debug, Default)]
pub(crate) struct Undoing {
    steps: Arc<Mutex<Steps>>,
    /// The branch the changes were read from, and the last of them.
    branch: Option<BranchId>,
    head: u64,
    done: Done,
    /// The screen at the start of the frame.
    began: Option<Screen>,
    /// The person went to another screen in this frame.
    walked: bool,
    /// The changes made since the start of this frame, and those of the frame before: the screen may still follow.
    fresh: [Vec<TxId>; 2],
    /// The names of the next undo and the next redo, without their places.
    next: [Option<(String, Origin)>; 2],
    /// The buttons that a press on is no action in between: Undo and Redo, and those that zoom.
    pub(crate) passive: [Option<Rect>; 2],
}

fn lock(steps: &Mutex<Steps>) -> MutexGuard<'_, Steps> {
    steps.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Undoing {
    /// What the button's tip adds: what it would undo or redo, and where when that is another screen.
    pub(crate) fn next_words(&self, undo: bool) -> Option<String> {
        let (what, from) = self.next[usize::from(!undo)].as_ref()?;
        let here = lock(&self.steps).here;
        Some(if *from == Origin::Screen(here) { what.clone() } else { from.words(what.clone()) })
    }

    /// The question that waits for the next press.
    fn question(&self) -> Option<String> {
        lock(&self.steps).question.as_ref().filter(|q| !q.answered).map(|q| q.words.clone())
    }
}

impl App {
    /// Read the changes made since the last look, and take the question back when something else was done since.
    pub(crate) fn note_steps(&mut self) {
        let here = Screen::of(self);
        let Some(p) = self.project.clone() else { return };
        let u = &mut self.shell.undoing;
        if u.branch.is_none() {
            let steps = u.steps.clone();
            let _ = p.configure(&mut self.cad.session, |p| {
                p.asks.before_step = Some(Box::new(move |step, undo| lock(&steps).ask(step, undo)));
            });
        }
        let counting = self.cad.session.running.as_ref().is_some_and(|r| matches!(r.id.as_str(), "undo" | "mredo"));
        let started = self.cad.session.commands_started;
        // What is written by leaving Settings was made there.
        let left = u.began.filter(|s| u.walked || *s == Screen::Settings);
        let _ = p.read(&mut self.cad.session, |p, _| {
            let mut steps = lock(&u.steps);
            let (branch, head) = (Some(ecad_engine::history::current(p)), p.ledger.head());
            let is_same = u.branch == branch;
            let done = (branch, head, started, here);
            if !std::mem::take(&mut steps.stepped) && !counting && done != u.done {
                steps.forget();
            }
            u.done = done;
            let is_followed = left.is_none() && here != steps.here && !u.fresh.iter().all(Vec::is_empty);
            if is_followed {
                for id in u.fresh.iter().flatten() {
                    steps.made.insert(*id, Origin::Screen(here));
                }
            }
            if is_same && head > u.head {
                let log = p.ledger.log();
                let new = log.len() - log.iter().rev().take_while(|t| t.seq > u.head).count();
                for t in &log[new..] {
                    let from = steps.origin_of_new(t, left.unwrap_or(here), log);
                    steps.made.insert(t.id, from);
                    if t.author == Author::User {
                        if matches!(t.kind, TxKind::Undo { .. } | TxKind::Redo { .. }) {
                            steps.run.insert(t.id);
                        } else {
                            u.fresh[0].push(t.id);
                        }
                    }
                }
            }
            if !is_same || head != u.head || is_followed {
                u.next = [true, false].map(|undo| p.next_step(undo).map(|t| (crate::history::words::step(&t.label), steps.origin(t))));
            }
            (u.branch, u.head) = (branch, head);
            steps.here = here;
        });
    }

    /// The person goes to another screen: what was changed before stays with the one that is left.
    pub(crate) fn walks(&mut self) {
        self.shell.undoing.walked = true;
    }

    /// Take the question back when this frame's input does something else. Typed text and what follows from a press show in
    /// what was done ([`App::note_steps`]); the pointer, the wheel and the keys that zoom do nothing.
    pub(crate) fn watch_actions(&mut self, ctx: &egui::Context) {
        let is_typed = crate::shell::keys::text_box_has_keyboard(ctx);
        let answers = self.cad.session.prompting();
        let here = Screen::of(self);
        let u = &mut self.shell.undoing;
        u.fresh[1] = std::mem::take(&mut u.fresh[0]);
        // From here on the person does something else.
        if ctx.input(|i| i.events.iter().any(|e| matches!(e, Event::PointerButton { pressed: true, .. } | Event::Key { pressed: true, .. }))) {
            u.fresh[1].clear();
        }
        (u.began, u.walked) = (Some(here), false);
        let passive = u.passive;
        let acts = |e: &Event| match e {
            Event::PointerButton { pos, button, pressed: true, .. } => {
                *button != egui::PointerButton::Middle && !passive.iter().flatten().any(|r| r.contains(*pos))
            }
            Event::Key { key, pressed: true, modifiers, .. } => {
                // An answer to a command that asks, and Enter, which starts the last command again, show in what they do.
                let writes = key.name().chars().count() == 1 || matches!(key, Key::Space | Key::Backspace);
                let is_written = is_typed || *key == Key::Enter || (answers && writes && !modifiers.command && !modifiers.alt);
                !is_written && !["action.undo", "action.redo", "fit", "zoom_selection", "zoom_ui"].iter().any(|id| keymap::is(e, id))
            }
            Event::Copy | Event::Cut | Event::Paste(_) => !is_typed,
            _ => false,
        };
        let mut steps = lock(&self.shell.undoing.steps);
        if steps.question.is_none() && steps.run.is_empty() {
            return;
        }
        if crate::shell::keys::escape_pressed(ctx) || ctx.input(|i| i.events.iter().any(acts)) {
            steps.forget();
        } else if steps.question.as_ref().is_some_and(|q| !q.answered) {
            // A key held down has not been pressed again.
            let held = |e: &Event| matches!(e, Event::Key { repeat: true, .. }) && ["action.undo", "action.redo"].iter().any(|id| keymap::is(e, id));
            ctx.input_mut(|i| i.events.retain(|e| !held(e)));
        }
    }

    /// Do `f`, which the person asked for: an undo or a redo in it asks first when it has to.
    pub(crate) fn by_hand<R>(&mut self, f: impl FnOnce(&mut App) -> R) -> R {
        self.note_steps();
        let steps = self.shell.undoing.steps.clone();
        lock(&steps).by_hand = true;
        let done = f(self);
        lock(&steps).by_hand = false;
        done
    }

    /// Undo, or redo, in the draft on the screen: the symbol in the builder, else the title block.
    fn step_draft(&mut self, undo: bool) {
        if self.symbol_shown().is_some()
            && let Some(b) = self.library.builder.as_mut()
        {
            b.step(undo);
        } else if let Some(d) = self.library.tb.draft.as_mut() {
            if undo {
                d.undo()
            } else {
                d.redo()
            };
        }
    }

    /// Undo, or redo, by its key or its button. A tool that takes back its own last step does that.
    pub(crate) fn press_step(&mut self, undo: bool) {
        if crate::shell::keys::steps_a_draft(self) {
            self.step_draft(undo);
            return;
        }
        let Some(action) = crate::commands::actions::find(if undo { "edit.undo" } else { "edit.redo" }) else { return };
        let is_tools_own = undo && self.cad.session.current_prompt().is_some_and(|p| p.keywords.iter().any(|k| k == "Undo"));
        self.by_hand(|t| {
            // Asked before the command starts, which would end a tool that runs.
            let asked =
                t.project.clone().filter(|_| !is_tools_own).and_then(|p| p.configure(&mut t.cad.session, |p| p.step_asked(undo)).ok()).flatten();
            match asked {
                Some(question) => t.cad.session.echo(question),
                None => t.cad.start(action.command),
            }
        });
        self.after_logic();
    }

    /// The question that waits, under the two buttons, over whatever is shown.
    pub(crate) fn show_undo_question(&mut self, ctx: &egui::Context) {
        let Some(words) = self.shell.undoing.question() else { return };
        let Some(buttons) = self.shell.undoing.passive[0] else { return };
        ecad_widgets::live::announce_new(ctx, QUESTION, &words);
        let s = ecad_widgets::SHELL;
        let at = buttons.left_bottom() + vec2(0.0, space::M);
        let area = egui::Area::new(egui::Id::unique(QUESTION)).order(egui::Order::Tooltip).fade_in(false).fixed_pos(at).interactable(false);
        area.show(ctx, |ui| {
            let ink = ecad_widgets::color(s.text);
            let line_of = ui.painter().layout(words.clone(), bar::font(ui, ui_type::BODY), ink, QUESTION_W);
            let (rect, r) = ui.allocate_exact_size(line_of.size() + vec2(2.0 * space::L, 2.0 * space::M), egui::Sense::hover());
            let round = ecad_widgets::style::corner(radius::TILE);
            ui.painter().add(ecad_widgets::style::shadow().as_shape(rect, round));
            let edge = egui::Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(s.accent));
            ui.painter().rect(rect, round, ecad_widgets::color(s.raised), edge, egui::StrokeKind::Inside);
            ui.painter().galley(rect.min + vec2(space::L, space::M), line_of, ink);
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &words));
            ecad_widgets::prim::author_id(&r, QUESTION);
        });
    }
}
