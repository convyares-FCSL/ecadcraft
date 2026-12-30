//! Multi-wire's choices in the tool card, while the tool runs: which wires, how far apart, how they turn a corner, the potential
//! of each, and their type, colour and size ([`super::wire_given`]).
//!
//! The choices are the tool's ([`ecad_engine::wires::multi::Choice`] and [`ecad_engine::wires::multi::Given`], session defaults
//! of the project), so the drawing under the pointer follows them at once; the window keeps the last wires, spacing and turn for
//! the next session.
//!
//! Update map: what the lines say is read from the project when its change count or a choice moved.

use ecad_canvas::Input;
use ecad_electrical::wires::multi::takes::Takes;
use ecad_electrical::wires::multi::{Conductor, MAX_WIRES, STEP_MM, Turn, Wires};
use ecad_engine::wires::multi::{Choice, Given};
use ecad_model::LengthUnit;
use ecad_model::document::sheet::unit_scale;
use ecad_model::naming::words::Word;
use ecad_text_macros::tr;
use ecad_widgets::control::{Decor, TextEntry, read_text};
use ecad_widgets::prim::{self, Segmented};
use ecad_widgets::tokens::{size, space};
use eframe::egui;

use crate::shell::app::App;
use crate::shell::spacing::{self, Offered, Spacing};
use crate::shell::wire_given::{Table, Wire, in_width, name_wrong};

/// The command whose choices these are.
pub(crate) const TOOL: &str = "multiwire";
/// The stable ids of the lines; a tick's ends in its wire's word.
pub const KIND: &str = "ecad.wireset.wires";
pub const TICK: &str = "ecad.wireset.tick";
pub const COUNT: &str = "ecad.wireset.count";
/// The slider's steps beside the box.
const SPACINGS: Offered = Offered { step: STEP_MM, most: 30.0, picks: &[] };
/// The width of the number box.
const NUMBER_W: f32 = 56.0;

/// The box's text, whether the tool ran last frame, and what the lines were last read from.
#[derive(Debug, Clone, Default)]
pub(crate) struct Boxes {
    running: bool,
    count: String,
    read: Option<Read>,
}

/// What the lines say of the project, and what it was read from.
#[derive(Debug, Clone)]
struct Read {
    at: (u64, Choice, Given, Option<f64>),
    /// The spacing in the project's length unit: what the set begun starts on, or the one chosen.
    spacing: f64,
    unit: LengthUnit,
    table: Table,
    wires: Vec<(Conductor, Wire)>,
    /// What cannot be so of the names typed, by wire.
    wrong: Vec<Option<String>>,
}

impl Read {
    fn of(p: &ecad_engine::Project, at: (u64, Choice, Given, Option<f64>)) -> Read {
        let doc = p.ledger.document();
        let (_, choice, given, taken) = &at;
        let wire = |(c, takes): (Conductor, Takes)| (c, Wire::of_set(doc, c, takes, &given.by_hand));
        let wires: Vec<_> = given.takes(doc, choice).into_iter().map(wire).collect();
        Read {
            spacing: taken.unwrap_or_else(|| choice.spacing(doc)),
            unit: doc.settings().length_unit,
            table: Table::of(doc),
            wrong: wires.iter().map(|(c, _)| name_wrong(doc, given.picks.get(c))).collect(),
            wires,
            at,
        }
    }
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

    /// Gives the tool the window's last choices as it first starts in this session of the project, and keeps those it has.
    pub(crate) fn follow_wire_set(&mut self) {
        let running = self.wire_set_running();
        let was = std::mem::replace(&mut self.shell.tools.wire_set.running, running);
        let Some(project) = self.project.clone().filter(|_| running) else { return };
        let last = &self.shell.state.wire_set;
        let now = project.configure(&mut self.cad.session, |p| {
            if !was && !p.defaults.multi.begun {
                p.defaults.multi = Choice { begun: true, ..last.clone() };
            }
            (p.defaults.multi != *last).then(|| p.defaults.multi.clone())
        });
        if let Ok(Some(now)) = now {
            self.shell.state.wire_set = now;
        }
    }

    /// The choices, a line for each.
    pub(crate) fn wire_set_lines(&mut self, ui: &mut egui::Ui) {
        let Some(project) = self.project.clone() else { return };
        let kept = self.shell.tools.wire_set.read.take();
        let read = project.configure(&mut self.cad.session, |p| {
            let at = (p.change_count(), p.defaults.multi.clone(), p.defaults.multi_given.clone(), p.defaults.multi_taken);
            kept.filter(|k| k.at == at).unwrap_or_else(|| Read::of(p, at))
        });
        let Ok(read) = read else { return };
        let (_, was, was_given, taken) = &read.at;
        let (mut choice, mut given) = (was.clone(), was_given.clone());
        line(ui, tr!("shell.wire_set.wires"), |ui| kind(ui, &mut choice));
        line(ui, "", |ui| wires(ui, &mut choice, &mut self.shell.tools.wire_set.count));
        line(ui, tr!("shell.wire_set.spacing"), |ui| spacing(ui, &mut choice, &read, taken.is_some()));
        line(ui, tr!("shell.wire_set.turn"), |ui| turn(ui, &mut choice));
        ui.add_space(space::S);
        let label = tr!("wires.detail.potential");
        if read.wires.is_empty() {
            let words = tr!("shell.wire_card.that_of_what_they_meet");
            ecad_widgets::control::row(ui, label, |ui| read_text(ui, words, Decor::default(), words));
        }
        let mut open = false;
        for (i, (c, wire)) in read.wires.iter().enumerate() {
            let label = if i == 0 { label } else { "" };
            let (pick, wrong) = (was_given.picks.get(c), read.wrong.get(i).and_then(Option::as_deref));
            if let Some(to) = self.potential_line(ui, label, tr!("cables.editor.none"), &read.table, wire, pick, wrong) {
                given.picks.insert(*c, to);
            }
            open |= match &wire.takes {
                Takes::Several | Takes::Missing => true,
                Takes::New(name) => name.is_empty(),
                Takes::Is(_) | Takes::Without => false,
            };
        }
        if open {
            ecad_widgets::control::row(ui, "", |ui| prim::body(ui, tr!("shell.wire_card.drawn_without_until_picked"), true));
        }
        ui.add_space(space::S);
        let all: Vec<Wire> = read.wires.iter().map(|(_, w)| w.clone()).collect();
        self.by_hand_lines(ui, &read.table, &all, &mut given.by_hand);
        if choice != *was || given != *was_given {
            let _ = project.configure(&mut self.cad.session, |p| (p.defaults.multi, p.defaults.multi_given) = (choice, given));
            ui.ctx().request_repaint();
        }
        self.shell.tools.wire_set.read = Some(read);
    }
}

/// A line: its words in the label column, then its controls.
fn line(ui: &mut egui::Ui, words: &str, controls: impl FnOnce(&mut egui::Ui)) {
    ecad_widgets::control::row(ui, words, |ui| {
        ui.spacing_mut().interact_size.y = size::CONTROL;
        controls(ui);
    });
}

fn kind(ui: &mut egui::Ui, choice: &mut Choice) {
    let words = Wires::ALL.iter().map(|w| match w {
        Wires::ThreePhase => tr!("shell.wire_set.three_phase"),
        Wires::OnePhase => tr!("shell.wire_set.one_phase"),
        Wires::Dc => tr!("wires.rating.system_dc"),
        Wires::Control => tr!("inspector.rating.control"),
    });
    let words: Vec<&str> = words.collect();
    let mut at = Wires::ALL.iter().position(|w| *w == choice.kind).unwrap_or(0);
    Segmented::new(&mut at, &words).name(KIND).show(ui);
    choice.kind = Wires::ALL.get(at).copied().unwrap_or_default();
}

/// A tick for each wire of the kind, or how many.
fn wires(ui: &mut egui::Ui, choice: &mut Choice, count: &mut String) {
    if choice.kind != Wires::Control {
        let ticked = choice.conductors();
        ui.spacing_mut().item_spacing.x = space::L;
        for c in choice.kind.conductors() {
            let mut on = ticked.contains(c);
            let r = prim::Checkbox::new(&mut on, c.word()).show(ui);
            if r.changed() {
                choice.tick(*c, on);
            }
            prim::author_id(&r.on_hover_text(tr!("shell.wire_set.two_at_least")), &format!("{TICK}.{}", c.word()));
        }
        return;
    }
    let id = egui::Id::unique(COUNT);
    if !ui.memory(|m| m.has_focus(id)) {
        *count = choice.control.to_string();
    }
    let read = |t: &str| t.trim().parse::<usize>().ok().filter(|n| (2..=MAX_WIRES).contains(n));
    let wrong = read(count).is_none().then(|| tr!("shell.wire_set.two_to_64"));
    let entry = TextEntry::new(count, tr!("shell.wire_set.how_many")).id(id).author_id(COUNT).char_limit(2);
    in_width(ui, NUMBER_W, |ui| entry.invalid(wrong).width(NUMBER_W).show(ui));
    prim::body(ui, tr!("shell.wire_set.two_to_64"), true);
    choice.control = read(count).unwrap_or(choice.control);
}

fn spacing(ui: &mut egui::Ui, choice: &mut Choice, read: &Read, taken: bool) {
    if taken {
        prim::body(ui, &format!("{} {}", spacing::words(read.spacing, read.unit), read.unit.sign()), false);
        prim::read_value(ui, tr!("shell.wire_set.as_they_start"));
        return;
    }
    let asked = Spacing { id: "ecad.wireset.spacing", now: read.spacing, unit: read.unit, offered: SPACINGS };
    if let Some(v) = asked.show(ui).to {
        choice.spacing_mm = Some(v / unit_scale(read.unit));
    }
}

fn turn(ui: &mut egui::Ui, choice: &mut Choice) {
    let words = [tr!("shell.wire_set.lanes"), tr!("shell.wire_set.first_stays")];
    let mut at = usize::from(choice.turn == Turn::FirstStays);
    let hovers = [tr!("shell.wire_set.lanes_hover"), tr!("shell.wire_set.first_stays_hover")];
    Segmented::new(&mut at, &words).name("ecad.wireset.turn").hover_texts(&hovers).show(ui);
    choice.turn = if at == 0 { Turn::Lanes } else { Turn::FirstStays };
    prim::keycap(ui, tr!("shell.wire_set.turn_key"));
}
