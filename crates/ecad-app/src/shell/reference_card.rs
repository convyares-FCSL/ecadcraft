//! Add Reference's lines in the tool card: two ends joined or one alone, what the end is for, the first end once it is
//! chosen, and the ends that wait for their other one, found by name, description, place or page.
//!
//! The choices are the tool's ([`ecad_engine::references::next::Choice`], a session default of the project), and picking a
//! waiting end answers its prompt. Showing another page while the other end is chosen keeps the first
//! ([`App::keep_reference`]), and so does looking at the arrow's symbol in the Library, from where the tool goes on
//! ([`App::go_to_arrow_symbol`]).
//!
//! Update map: the waiting ends are read when the project's change count or the first end moved.

use ecad_canvas::{Input, Prompt};
use ecad_electrical::references::waiting::Waiting;
use ecad_engine::references::next::{Choice, First};
use ecad_model::objects::aid::ReferenceDirection;
use ecad_text_macros::tr;
use ecad_widgets::control::{TextEntry, row};
use ecad_widgets::prim::{self, ListRow, SearchField, Segmented};
use eframe::egui;

use crate::shell::app::App;
use crate::shell::arrow_tiles::{self, Asked};

/// The command whose choices these are.
const TOOL: &str = "addreference";
/// The stable ids of the lines.
pub const WHAT: &str = "ecad.reference.what";
pub const DESCRIPTION: &str = "ecad.reference.description";
pub const DIRECTION: &str = "ecad.reference.direction";
/// Starts the id of each symbol's picture (`ecad.reference.symbol.<key>`); `.library` opens the chosen one there.
pub const SYMBOL: &str = "ecad.reference.symbol";
/// The tool's option that writes the waiting ends out: the card lists them itself.
const LISTED: &[&str] = &["List"];
/// The most waiting ends the card lists; what is typed narrows them.
const MOST: usize = 8;

/// The card's own state.
#[derive(Debug, Clone, Default)]
pub(crate) struct Boxes {
    /// What is typed to find a waiting end.
    find: String,
    read: Option<Read>,
    /// The project whose Add Reference waits while its arrow's symbol is shown in the Library.
    away: Option<u64>,
}

/// The waiting ends as last read, and what they were read from.
#[derive(Debug, Clone)]
struct Read {
    at: (u64, Option<First>),
    ends: Vec<Waiting>,
    /// The project's arrow.
    projects: String,
}

impl App {
    pub(crate) fn reference_running(&self) -> bool {
        self.cad.session.running.as_ref().is_some_and(|r| r.id.eq_ignore_ascii_case(TOOL))
    }

    /// Whether Enter puts an end on what was selected when the tool started.
    pub(crate) fn reference_on_selected(&mut self) -> bool {
        self.reference_running() && self.reference_choice(|p| p.defaults.reference.selected) == Some(true)
    }

    fn reference_choice<R>(&mut self, f: impl FnOnce(&mut ecad_engine::Project) -> R) -> Option<R> {
        self.project.clone()?.configure(&mut self.cad.session, f).ok()
    }

    /// Before another page is shown: whether Add Reference has a first end, kept for when it is started again there.
    pub(crate) fn keep_reference(&mut self) -> bool {
        self.reference_running() && self.reference_choice(|p| p.defaults.reference.keep_first()) == Some(true)
    }

    /// Another page is shown: Add Reference goes on there with the first end `kept`.
    pub(crate) fn resume_reference(&mut self, kept: bool) {
        if kept && let Err(e) = self.cad.session.start(TOOL) {
            self.cad.session.echo(e.to_string());
        }
    }

    /// Shows the arrow's symbol `tile` in the Library. Add Reference, if it runs, goes on as it was when a page is shown again.
    pub(crate) fn go_to_arrow_symbol(&mut self, tile: crate::library::browser::Tile) {
        if self.reference_running() {
            self.keep_reference();
            self.shell.tools.reference.away = Some(self.seen.project_serial);
        }
        self.show_symbol_in_library(tile);
    }

    /// Whether Add Reference waits for its arrow's symbol to be seen in the Library.
    pub(crate) fn reference_away(&self) -> bool {
        self.shell.tools.reference.away == Some(self.seen.project_serial)
    }

    /// The Library is left. Whether Add Reference waited meanwhile.
    pub(crate) fn leave_arrow_symbol(&mut self) -> bool {
        let away = self.reference_away();
        self.shell.tools.reference.away = None;
        away
    }

    /// Starts Add Reference with the arrow drawn as `key` from now on; a first end chosen already stays.
    pub(crate) fn start_reference_with(&mut self, key: String) -> Result<(), crate::AppError> {
        self.keep_reference();
        self.reference_choice(|p| p.defaults.reference.symbol = Some(key));
        self.start_command(TOOL)
    }

    /// The lines.
    pub(crate) fn reference_lines(&mut self, ui: &mut egui::Ui, prompt: &Prompt) {
        let kept = self.shell.tools.reference.read.take();
        let read = self.reference_choice(|p| {
            let choice = p.defaults.reference.clone();
            let at = (p.change_count(), choice.first.clone());
            let read = kept.filter(|k| k.at == at).unwrap_or_else(|| {
                let doc = p.ledger.document();
                let ends = choice.first.as_ref().map_or_else(|| ecad_electrical::references::waiting::all(doc), |f| f.others(doc));
                Read { at, ends, projects: ecad_electrical::continuations::symbol_or_projects(doc, None) }
            });
            (choice, read)
        });
        let Some((was, read)) = read else { return };
        let arrows = self.arrow_symbols();
        let mut go_to = None;
        let mut choice = was.clone();
        // An end is clicked or picked now: the first, or the other one.
        let picking = prompt.accept.point && prompt.accept.text;
        match &was.first {
            Some(first) => first_end(ui, first),
            None if !picking => {}
            None => {
                let mut at = usize::from(!choice.one);
                let words = [tr!("shell.reference_card.one_end"), tr!("shell.reference_card.join_two_ends")];
                if Segmented::new(&mut at, &words).name(WHAT).fill_width().show(ui).response.changed() {
                    choice.one = at == 0;
                }
            }
        }
        row(ui, tr!("cables.editor.description"), |ui| {
            let entry = TextEntry::new(&mut choice.description, tr!("cables.editor.description")).author_id(DESCRIPTION);
            let r = entry.placeholder(tr!("shell.reference_card.such_as_to_psu")).width(ui.available_width()).show(ui);
            self.gives_the_keyboard_back(ui, &r);
        });
        if choice.one && picking {
            direction_line(ui, &mut choice);
        }
        // A cable's end has no arrow.
        if picking && was.first.as_ref().is_none_or(|f| f.cable.is_none()) {
            let chosen = was.symbol.as_ref().filter(|k| arrows.iter().any(|a| a.key.eq_ignore_ascii_case(k))).unwrap_or(&read.projects);
            match arrow_tiles::symbol_line(ui, SYMBOL, &arrows, Some(chosen)) {
                Some(Asked::Take(key)) => {
                    choice.symbol = Some(key);
                    self.command.focus_drawing = true;
                }
                Some(Asked::GoTo(tile)) => go_to = Some(tile),
                None => {}
            }
        }
        if choice != was {
            // What the tool holds of the first end stays.
            self.reference_choice(|p| p.defaults.reference = choice);
            ui.ctx().request_repaint();
        }
        if was.selected {
            prim::body(ui, tr!("shell.reference_card.enter_puts_it_on_selected"), false);
        }
        let picked = if picking { self.waiting_list(ui, &read.ends, was.first.is_some()) } else { None };
        if !picking {
            self.asked(ui, prompt, &[], true);
        } else if was.first.is_some() {
            // The ends offered are the list's rows.
            let rest = Prompt { choices: Vec::new(), ..prompt.clone() };
            self.asked(ui, &rest, LISTED, false);
        }
        self.shell.tools.reference.read = Some(read);
        if let Some(end) = picked {
            self.shell.tools.reference.find.clear();
            self.command.focus_drawing = true;
            self.take_option(Input::Text(end.hex()));
        }
        if let Some(tile) = go_to {
            self.go_to_arrow_symbol(tile);
        }
    }

    /// The ends that wait, narrowed by what is typed. The one picked.
    fn waiting_list(&mut self, ui: &mut egui::Ui, ends: &[Waiting], other: bool) -> Option<ecad_model::RepresentationId> {
        if ends.is_empty() {
            let none = if other { tr!("shell.reference_card.no_end_waits_click") } else { tr!("shell.reference_card.no_end_waits") };
            prim::body(ui, none, true);
            return None;
        }
        prim::body(ui, tr!("shell.reference_card.or_pick_one_that_waits"), true);
        let mut find = std::mem::take(&mut self.shell.tools.reference.find);
        let field = SearchField::new(&mut find, tr!("shell.reference_card.find_a_waiting_end"));
        let r = field.placeholder(tr!("shell.reference_card.name_description_or_page")).width(ui.available_width()).show(ui);
        let found: Vec<&Waiting> = ends.iter().filter(|w| w.matches(&find)).collect();
        let entered = r.lost_focus() && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
        self.shell.tools.reference.find = find;
        let mut picked = match found.as_slice() {
            [one] if entered => Some(one.reference),
            _ => None,
        };
        for w in found.iter().take(MOST) {
            let what = [w.name.as_str(), w.description.as_str()].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join("  ");
            let row = ListRow::new(&what).name(&w.words()).show_with(ui, |ui| {
                prim::body(ui, &w.place, true);
            });
            if row.on_hover_text(&w.page_words).clicked() {
                picked = Some(w.reference);
            }
        }
        if found.is_empty() {
            prim::body(ui, tr!("shell.reference_card.none_is_found_by_that"), true);
        } else if found.len() > MOST {
            let more = found.len() - MOST;
            prim::body(ui, &tr!("shell.reference_card.and_n_more", n = more), true);
        }
        picked
    }
}

/// Which way an end made alone goes: offered first when the tool asks it.
fn direction_line(ui: &mut egui::Ui, choice: &mut Choice) {
    row(ui, tr!("inspector.dimension.direction"), |ui| {
        let mut at = usize::from(choice.direction == ReferenceDirection::From);
        Segmented::new(&mut at, &[tr!("cables.list.to"), tr!("cables.list.from")]).name(DIRECTION).show(ui);
        choice.direction = if at == 1 { ReferenceDirection::From } else { ReferenceDirection::To };
    });
}

/// The first end: what it carries, its description and where it is.
fn first_end(ui: &mut egui::Ui, first: &First) {
    let carries = first.carries.as_deref().unwrap_or("?");
    let of = if first.cable.is_some() { tr!("shell.reference_card.cable") } else { tr!("shell.reference_card.number") };
    row(ui, of, |ui| {
        prim::body(ui, carries, false);
    });
    let place = [first.place.as_str(), first.description.as_str()].into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join("  ");
    row(ui, tr!("shell.reference_card.first_end"), |ui| {
        prim::body(ui, &place, false);
    });
}
