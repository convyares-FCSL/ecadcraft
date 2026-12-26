//! Multi-wire's choices on the intent line, while the tool runs: which wires, how far apart, and how they turn a corner.
//!
//! The choices are the tool's ([`ecad_engine::wires::multi::Choice`], a session default of the project), so the drawing
//! under the pointer follows them at once; the window keeps the last ones for next time.

use ecad_canvas::Input;
use ecad_canvas::session::parse_distance;
use ecad_electrical::wires::multi::{MAX_WIRES, STEP_MM, Turn, Wires};
use ecad_engine::wires::multi::Choice;
use ecad_model::document::sheet::unit_scale;
use ecad_model::geometry::units::decimal_text;
use ecad_model::naming::words::Word;
use ecad_text_macros::tr;
use ecad_widgets::control::TextEntry;
use ecad_widgets::prim::{self, Segmented};
use ecad_widgets::tokens::{Icon, size, space};
use eframe::egui;

use crate::shell::app::App;

/// The command whose choices these are.
pub(crate) const TOOL: &str = "multiwire";
/// The spacings beside the box, in millimetres.
const SPACINGS_MM: [f64; 3] = [5.0, 10.0, 20.0];
/// The width of the number box and of the spacing box.
const NUMBER_W: f32 = 44.0;
const SPACING_W: f32 = 76.0;

/// The boxes' text, and whether the tool ran last frame.
#[derive(Debug, Clone, Default)]
pub(crate) struct Boxes {
    running: bool,
    count: String,
    spacing: String,
}

/// What the choices are shown with.
#[derive(Debug, Clone)]
struct Shown {
    choice: Choice,
    /// The spacing in the project's length unit: what the set begun starts on, or the one chosen.
    spacing: f64,
    /// What it starts on says how far apart the wires are.
    taken: bool,
    /// Millimetres in the project's length unit.
    unit: f64,
    /// The potentials picked where the project has several.
    picked: Vec<String>,
}

impl App {
    /// Whether Multi-wire runs.
    pub(crate) fn wire_set_running(&self) -> bool {
        self.cad.session.running.as_ref().is_some_and(|r| r.id.eq_ignore_ascii_case(TOOL))
    }

    /// The other way to turn, for the corners from here on.
    pub(crate) fn wire_set_turns(&mut self) {
        let _ = self.cad.session.input(Input::Keyword(ecad_engine::wires::multi::TURN.into()));
        self.after_logic();
    }

    /// Gives the tool the last choices as it starts, and keeps those it has.
    pub(crate) fn follow_wire_set(&mut self) {
        let running = self.wire_set_running();
        let was = std::mem::replace(&mut self.shell.tools.wire_set.running, running);
        let Some(project) = self.project.clone().filter(|_| running) else { return };
        let last = self.shell.state.wire_set;
        let now = project.configure(&mut self.cad.session, |p| {
            if !was {
                p.defaults.multi = last;
            }
            p.defaults.multi
        });
        if let Ok(now) = now {
            self.shell.state.wire_set = now;
        }
    }

    /// The choices, on the intent line's second row.
    pub(crate) fn wire_set_row(&mut self, ui: &mut egui::Ui) {
        let Some(project) = self.project.clone() else { return };
        let shown = project.configure(&mut self.cad.session, |p| {
            let doc = p.ledger.document();
            let (choice, taken) = (p.defaults.multi, p.defaults.multi_taken);
            Shown {
                choice,
                spacing: taken.unwrap_or_else(|| choice.spacing(doc)),
                taken: taken.is_some(),
                unit: unit_scale(doc.settings().length_unit),
                picked: choice.wires.picked(doc, &p.defaults.multi_chosen),
            }
        });
        let Ok(shown) = shown else { return };
        let mut choice = shown.choice;
        let unit = self.cad.session.read_in().unit;
        let boxes = &mut self.shell.tools.wire_set;
        let mut again = false;
        // The words level with the controls.
        ui.spacing_mut().interact_size.y = size::CONTROL;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = space::M;
            wires(ui, &mut choice, &mut boxes.count);
            if !shown.picked.is_empty() {
                let chip = prim::Chip::new(&shown.picked.join(", ")).selected(true).show(ui).response;
                again = chip.on_hover_text(tr!("shell.wire_set.pick_again")).clicked();
            }
            ui.separator();
            spacing(ui, &mut choice, &shown, unit, &mut boxes.spacing);
            ui.separator();
            turn(ui, &mut choice);
        });
        if again {
            let _ = project.configure(&mut self.cad.session, |p| p.defaults.multi_chosen.retain(|part, _| !choice.wires.parts().contains(part)));
        }
        if choice != shown.choice {
            let _ = project.configure(&mut self.cad.session, |p| p.defaults.multi = choice);
            self.shell.state.wire_set = choice;
            ui.ctx().request_repaint();
        }
    }
}

fn wires(ui: &mut egui::Ui, choice: &mut Choice, count: &mut String) {
    let title = tr!("shell.wire_set.wires");
    prim::body(ui, title, true);
    let words: Vec<&str> = Wires::ALL.iter().map(|w| if *w == Wires::Other { tr!("shell.wire_set.other") } else { w.word() }).collect();
    let mut at = Wires::ALL.iter().position(|w| *w == choice.wires).unwrap_or(0);
    Segmented::new(&mut at, &words).name("ecad.wireset.wires").show(ui);
    choice.wires = Wires::ALL.get(at).copied().unwrap_or_default();
    if choice.wires != Wires::Other {
        return;
    }
    let id = ui.scope_id().with("ecad.wireset.count");
    if !ui.memory(|m| m.has_focus(id)) {
        *count = choice.other.to_string();
    }
    let read = |t: &str| t.trim().parse::<usize>().ok().filter(|n| (2..=MAX_WIRES).contains(n));
    let wrong = read(count).is_none().then(|| tr!("shell.wire_set.two_to_64"));
    let entry = TextEntry::new(count, tr!("shell.wire_set.how_many")).id(id).author_id("ecad.wireset.count").char_limit(2);
    boxed(ui, |ui| entry.invalid(wrong).width(NUMBER_W).show(ui));
    choice.other = read(count).unwrap_or(choice.other);
}

/// A box that what follows it starts after, its unit included.
fn boxed(ui: &mut egui::Ui, show: impl FnOnce(&mut egui::Ui) -> egui::Response) -> egui::Response {
    ui.scope(show).inner
}

fn spacing(ui: &mut egui::Ui, choice: &mut Choice, shown: &Shown, unit: &str, text: &mut String) {
    let title = tr!("shell.wire_set.spacing");
    prim::body(ui, title, true);
    // Four decimals: 2.5 mm is 0.0984 in.
    let words = |v: f64| decimal_text(v, if shown.unit < 1.0 { 4 } else { 3 });
    if shown.taken {
        prim::body(ui, &format!("{} {unit}", words(shown.spacing)), false);
        prim::read_value(ui, tr!("shell.wire_set.as_they_start"));
        return;
    }
    let mut to: Option<f64> = None;
    let id = ui.scope_id().with("ecad.wireset.spacing");
    if !ui.memory(|m| m.has_focus(id)) {
        *text = words(shown.spacing);
    }
    let read = |t: &str| parse_distance(&t.replace(',', ".")).filter(|v| *v > 0.0);
    let wrong = read(text).is_none().then(|| tr!("shell.wire_set.a_distance"));
    let entry = TextEntry::new(text, title).id(id).author_id("ecad.wireset.spacing").hint(unit);
    let r = boxed(ui, |ui| entry.invalid(wrong).width(SPACING_W).show(ui));
    if r.changed() {
        to = read(text);
    }
    let step = STEP_MM * shown.unit;
    let down = ui.add(prim::IconButton::new(Icon::ChevronDown, tr!("shell.wire_set.closer"))).clicked();
    let up = ui.add(prim::IconButton::new(Icon::ChevronUp, tr!("shell.wire_set.further"))).clicked();
    if down || up {
        // To the next step, from a number between two as well.
        let steps = shown.spacing / step;
        let next = if up { (steps + 1e-6).floor() + 1.0 } else { (steps - 1e-6).ceil() - 1.0 };
        to = Some(next.max(1.0) * step);
    }
    for mm in SPACINGS_MM {
        let v = mm * shown.unit;
        if prim::Chip::new(&words(v)).selected((v - shown.spacing).abs() < 1e-6).show(ui).response.clicked() {
            to = Some(v);
        }
    }
    if let Some(v) = to {
        choice.spacing_mm = Some(v / shown.unit);
    }
}

fn turn(ui: &mut egui::Ui, choice: &mut Choice) {
    prim::body(ui, tr!("shell.wire_set.turn"), true);
    let words = [tr!("shell.wire_set.lanes"), tr!("shell.wire_set.first_stays")];
    let mut at = usize::from(choice.turn == Turn::FirstStays);
    let hovers = [tr!("shell.wire_set.lanes_hover"), tr!("shell.wire_set.first_stays_hover")];
    Segmented::new(&mut at, &words).name("ecad.wireset.turn").hover_texts(&hovers).show(ui);
    choice.turn = if at == 0 { Turn::Lanes } else { Turn::FirstStays };
    prim::keycap(ui, tr!("shell.wire_set.turn_key"));
}
