//! The Location Box tool's lines in the tool card, once the box is drawn: whether it is for a location or a function, which
//! one of the project's or a new one, and where its name goes. The page shows the name there before Enter.
//!
//! The choices are the tool's ([`ecad_engine::locations::next::Choice`], a session default of the project). The list is
//! the one every location and function is picked from ([`crate::inspector::fields::tree_within`]).
//!
//! Update map: the list and what it says of the one chosen are read when the project's change count or the choice moved.

use ecad_electrical::locations::designations::{self, Aspect, Entry};
use ecad_electrical::locations::name_place::CORNERS;
use ecad_engine::locations::next::Choice;
use ecad_model::TextTurn;
use ecad_text_macros::tr;
use ecad_widgets::control::{TextEntry, row};
use ecad_widgets::prim::{self, Segmented, Tone};
use ecad_widgets::tokens::space;
use eframe::egui;

use crate::shell::app::App;

/// The command whose choices these are.
const TOOL: &str = "locationbox";
/// The actions that start it, for a location and for a function.
const LOCATION: &str = "box.location";
const FUNCTION: &str = "box.function";
/// The stable ids of the lines.
pub const BOX_FOR: &str = "ecad.box.for";
pub const LIST: &str = "ecad.box.list";
pub const DESCRIPTION: &str = "ecad.box.description";
pub const CORNER: &str = "ecad.box.corner";
pub const SIDE: &str = "ecad.box.side";
pub const DIRECTION: &str = "ecad.box.direction";

/// What the lines were last read from, and what they say.
#[derive(Debug, Clone)]
pub(crate) struct Read {
    at: (u64, Aspect, Option<String>),
    entries: Vec<Entry>,
    /// The one chosen is not in the project yet, and why it can't be, if it can't.
    new: bool,
    refused: Option<String>,
}

impl Read {
    fn of(p: &ecad_engine::Project, at: (u64, Aspect, Option<String>)) -> Read {
        let doc = p.ledger.document();
        let (_, a, chosen) = &at;
        let new = chosen.as_deref().is_some_and(|d| designations::find(doc, *a, d).is_none());
        let refused = chosen.as_deref().filter(|_| new).and_then(|d| designations::normalise(doc, *a, d).err()).map(|e| e.to_string());
        Read { entries: designations::entries(doc, *a), new, refused, at }
    }
}

impl App {
    /// Whether a box is drawn and asks what it is for.
    pub(crate) fn box_asks(&self) -> bool {
        self.box_running() && self.cad.session.current_prompt().is_some_and(|p| !p.accept.point)
    }

    fn box_running(&self) -> bool {
        self.cad.session.running.as_ref().is_some_and(|r| r.id.eq_ignore_ascii_case(TOOL))
    }

    /// The action the running box tool goes by: what the box is for.
    pub(crate) fn box_action(&self) -> Option<&'static str> {
        self.box_running().then_some(if self.shell.tools.box_function { FUNCTION } else { LOCATION })
    }

    fn box_choice<R>(&mut self, f: impl FnOnce(&mut ecad_engine::Project) -> R) -> Option<R> {
        self.project.clone()?.configure(&mut self.cad.session, f).ok()
    }

    /// Keeps whether the tool that runs draws for a function, which the card and the line at the top name it by.
    pub(crate) fn follow_box(&mut self) {
        let function = self.box_running() && self.box_choice(|p| p.defaults.location_box.aspect == Aspect::Function) == Some(true);
        self.shell.tools.box_function = function;
    }

    /// Action `id` started the tool: for a location or a function.
    pub(crate) fn box_started(&mut self, id: &str) {
        if self.box_running() {
            let aspect = if id == FUNCTION { Aspect::Function } else { Aspect::Location };
            self.box_choice(|p| p.defaults.location_box.ask(aspect));
        }
    }

    /// The lines.
    pub(crate) fn box_lines(&mut self, ui: &mut egui::Ui) {
        let kept = self.shell.tools.box_read.take();
        let read = self.box_choice(|p| {
            let choice = p.defaults.location_box.clone();
            let at = (p.change_count(), choice.aspect, choice.designation.clone());
            let read = kept.filter(|k| k.at == at).unwrap_or_else(|| Read::of(p, at));
            (choice, read)
        });
        let Some((was, read)) = read else { return };
        let mut choice = was.clone();
        row(ui, tr!("shell.box_card.box_for"), |ui| {
            let mut at = usize::from(choice.aspect == Aspect::Function);
            let words = [tr!("cables.editor.location"), tr!("cables.editor.function")];
            if Segmented::new(&mut at, &words).name(BOX_FOR).show(ui).response.changed() {
                choice.ask(if at == 1 { Aspect::Function } else { Aspect::Location });
            }
        });
        let current = was.designation.as_deref().unwrap_or_default();
        if let Some(picked) = crate::inspector::fields::tree_within(ui, was.aspect, &read.entries, current, LIST) {
            choice.choose(picked);
            self.command.focus_drawing = true;
        }
        if read.new {
            self.new_lines(ui, &read, &mut choice);
        }
        prim::body(ui, tr!("shell.box_card.where_the_name_goes"), true);
        name_place(ui, &mut choice);
        self.shell.tools.box_read = Some(read);
        if choice != was {
            self.box_choice(|p| p.defaults.location_box = choice);
            ui.ctx().request_repaint();
        }
    }

    /// What is said of a location or function the project does not have yet, and its description.
    fn new_lines(&mut self, ui: &mut egui::Ui, read: &Read, choice: &mut Choice) {
        let tag = choice.designation.clone().unwrap_or_default();
        if let Some(why) = &read.refused {
            prim::note(ui, why, Tone::Error);
            return;
        }
        let made = match choice.aspect {
            Aspect::Location => tr!("shell.box_card.new_location_made_with_the_box", tag = tag),
            Aspect::Function => tr!("shell.box_card.new_function_made_with_the_box", tag = tag),
        };
        prim::note(ui, &made, Tone::Ok);
        row(ui, tr!("cables.editor.description"), |ui| {
            let entry = TextEntry::new(&mut choice.description, tr!("cables.editor.description")).author_id(DESCRIPTION);
            let r = entry.width(ui.available_width()).show(ui);
            self.gives_the_keyboard_back(ui, &r);
        });
    }
}

/// Where the name goes: the four corners in a block, then inside or outside over horizontal or vertical.
fn name_place(ui: &mut egui::Ui, choice: &mut Choice) {
    let label = &mut choice.label;
    let half = (ui.available_width() - space::L) / 2.0;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = space::L;
        ui.vertical(|ui| {
            ui.set_width(half);
            for pair in CORNERS.chunks(2) {
                let words: Vec<&str> = pair.iter().map(|(_, w)| crate::text::label(w)).collect();
                // The corner chosen may be in the other row: none is lit here then.
                let mut at = pair.iter().position(|(c, _)| *c == label.anchor).unwrap_or(usize::MAX);
                Segmented::new(&mut at, &words).name(CORNER).fill_width().show(ui);
                if let Some((c, _)) = pair.get(at) {
                    label.anchor = *c;
                }
            }
        });
        ui.vertical(|ui| {
            ui.set_width(half);
            let mut side = usize::from(label.outside);
            Segmented::new(&mut side, &[tr!("panels.views.inside"), tr!("panels.views.outside")]).name(SIDE).fill_width().show(ui);
            label.outside = side == 1;
            let mut turn = usize::from(!label.rotation.is_upright());
            let words = [tr!("commands.actions.horizontal"), tr!("commands.actions.vertical")];
            Segmented::new(&mut turn, &words).name(DIRECTION).fill_width().show(ui);
            label.rotation = if turn == 1 { TextTurn::Quarter } else { TextTurn::Upright };
        });
    });
}
