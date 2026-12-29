//! The right panel of a trial, in place of the properties: **Operate**, what a person works, and **Watch**, what answers.

use ecad_electrical::circuits::simulation::model::Thing;
use ecad_electrical::circuits::simulation::run::{Act, State};
use ecad_engine::simulation::things::{Control, Reading};
use ecad_text_macros::tr;
use ecad_widgets::control::Toggle;
use ecad_widgets::prim::{self, Button, IconButton, Kind, SectionHeader, Segmented};
use ecad_widgets::tokens::{Icon, line, radius, size, space, ui_type};
use eframe::egui::{self, Rect, Response, StrokeKind, vec2};

use super::lists::{List, Row};
use super::words;
use crate::shell::app::App;

/// How high a row is.
const ROW_H: f32 = 42.0;
/// The box of what is on or off, and of a figure.
const LAMP_W: f32 = 46.0;
/// The panel's stable id.
pub(crate) const PANEL: &str = "ecad.simulation.panel";

/// Which sections are folded.
#[derive(Debug, Default)]
pub(crate) struct Panel {
    folded: [bool; 2],
}

/// What a person did in the panel.
enum Did {
    Act(Act),
    /// What a click on it on the page does.
    Click(Thing),
    /// Held as long as the button of the mouse is, or only tapped.
    Hold(Thing, bool),
    Remove(List, usize),
    /// The list is to follow the page again.
    Follow(List),
    GoTo(Thing),
}

impl App {
    /// Draws the panel in `rect`.
    pub(crate) fn simulation_panel(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let mut did = None;
        egui::Area::new(egui::Id::unique(PANEL)).order(egui::Order::Middle).fixed_pos(rect.min).constrain(false).show(&ui.ctx().clone(), |ui| {
            let s = ecad_widgets::SHELL;
            let tall = ui.ctx().data(|d| d.get_temp::<f32>(egui::Id::unique(PANEL))).unwrap_or(rect.height()).min(rect.height());
            let card = Rect::from_min_size(rect.min, vec2(rect.width(), tall));
            ui.painter().add(ecad_widgets::style::shadow().as_shape(card, ecad_widgets::style::corner(radius::CARD)));
            ui.painter().rect(
                card,
                ecad_widgets::style::corner(radius::CARD),
                ecad_widgets::color(s.panel),
                egui::Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(s.line)),
                StrokeKind::Inside,
            );
            ui.allocate_rect(card, egui::Sense::hover());
            let body = Rect::from_min_max(rect.min + vec2(space::L, space::S), rect.max - vec2(space::S, space::S));
            let mut long = 0.0;
            crate::inspector::in_scroll(ui, body.intersect(card), PANEL, |ui| {
                ui.set_width(body.width() - space::S);
                ui.spacing_mut().item_spacing.y = 0.0;
                for list in [List::Operate, List::Watch] {
                    did = self.section(ui, list).or(did.take());
                    ui.add_space(space::M);
                }
                long = ui.min_rect().height();
            });
            // As tall as what is in it.
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(PANEL), long + 2.0 * space::S));
        });
        match did {
            Some(Did::Act(act)) => {
                self.simulate_act(act);
                self.read_simulation();
            }
            Some(Did::Click(thing)) => self.click_simulated(thing),
            Some(Did::Hold(thing, tap)) => {
                if let Thing::Part(part) = thing {
                    self.simulate_hold(thing, Act::Press(part), Act::LetGo(part), tap);
                    self.read_simulation();
                }
            }
            Some(Did::Remove(list, i)) => {
                let mut kept: Vec<_> = self.simulation.lists.of(list).iter().map(|r| r.kept.clone()).collect();
                if i < kept.len() {
                    kept.remove(i);
                }
                self.keep_simulation_view(|v| *v.own_mut(list) = Some(kept));
                self.read_simulation();
            }
            Some(Did::Follow(list)) => {
                self.keep_simulation_view(|v| *v.own_mut(list) = None);
                self.read_simulation();
            }
            Some(Did::GoTo(thing)) => self.go_to_thing(thing),
            None => {}
        }
    }

    fn section(&mut self, ui: &mut egui::Ui, list: List) -> Option<Did> {
        let (i, title) = match list {
            List::Operate => (0, tr!("simulation.operate")),
            List::Watch => (1, tr!("simulation.watch")),
        };
        let is_own = self.simulation_view().own(list).is_some();
        let mut is_open = !self.simulation.panel.folded[i];
        let count = self.simulation.lists.of(list).len().to_string();
        let header = SectionHeader::new(&mut is_open, title);
        // A list of a person's own can follow the page again.
        let header = if is_own { header.action(tr!("simulation.follow_page"), true) } else { header.summary(&count) };
        let asked = header.show_with_action(ui);
        self.simulation.panel.folded[i] = !is_open;
        let mut did = asked.action.then_some(Did::Follow(list));
        if !is_open {
            return did;
        }
        if !self.simulation.is_on {
            prim::body(ui, tr!("simulation.panel_at_rest"), true);
            return did;
        }
        let rows = self.simulation.lists.of(list).to_vec();
        if rows.is_empty() {
            let words = match (is_own, list) {
                (true, _) => tr!("simulation.empty_own"),
                (false, List::Operate) => tr!("simulation.empty_operate"),
                (false, List::Watch) => tr!("simulation.empty_watch"),
            };
            prim::body(ui, words, true);
        }
        let now = self.trial(|_, t| rows.iter().map(|r| (t.control(r.thing), t.reading(r.thing))).collect::<Vec<_>>()).unwrap_or_default();
        for (i, (row, (control, reading))) in rows.iter().zip(now).enumerate() {
            let held = self.is_held(row.thing);
            let one = line_of(ui, title, row, |ui| match (list, control) {
                (List::Operate, Some(control)) => works(ui, row, control, held),
                (List::Operate, None) => None,
                (List::Watch, _) => {
                    if let Some(reading) = &reading {
                        shows(ui, reading);
                    }
                    None
                }
            });
            did = match one {
                Some(One::Did(d)) => Some(d),
                Some(One::Removed) => Some(Did::Remove(list, i)),
                None => did,
            };
        }
        did
    }
}

enum One {
    Did(Did),
    Removed,
}

/// One row: the name over what it does, `add` at the right, and the cross that takes it off.
fn line_of(ui: &mut egui::Ui, salt: &str, row: &Row, add: impl FnOnce(&mut egui::Ui) -> Option<Did>) -> Option<One> {
    let s = ecad_widgets::SHELL;
    let c32 = ecad_widgets::color;
    let (rect, whole) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H), egui::Sense::hover());
    ui.painter().hline(rect.x_range(), rect.bottom(), egui::Stroke::new(line::HAIRLINE_PX, c32(s.line)));
    let mut out = None;
    let mut right =
        ui.new_child(egui::UiBuilder::new().id_salt((salt, &row.kept)).max_rect(rect).layout(egui::Layout::right_to_left(egui::Align::Center)));
    right.spacing_mut().item_spacing.x = space::S;
    let off = tr!("simulation.take_off", name = row.name.clone());
    if right.add(IconButton::new(Icon::Close, &off)).clicked() {
        out = Some(One::Removed);
    }
    if let Some(did) = add(&mut right) {
        out = Some(One::Did(did));
    }
    let room = Rect::from_min_max(rect.min, egui::pos2(right.min_rect().left().max(rect.left()) - space::S, rect.bottom()));
    let name = ui.interact(room, whole.id.with("name"), egui::Sense::click());
    let label = if row.words.is_empty() { row.name.clone() } else { format!("{}, {}", row.name, row.words) };
    name.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, true, &label));
    let ink = if name.hovered() { s.accent_text } else { s.text };
    let title = ecad_widgets::table::cells::fitted(ui, &row.name, ui_type::BODY_EMPHASIS, c32(ink), room.width());
    let words = ecad_widgets::table::cells::fitted(ui, &row.words, ui_type::SMALL, c32(s.text_3), room.width());
    let lines = if row.words.is_empty() { title.size().y } else { title.size().y + words.size().y };
    let top = egui::pos2(room.left(), room.center().y - lines / 2.0);
    let under = top + vec2(0.0, title.size().y);
    ui.painter().galley(top, title, c32(ink));
    if !row.words.is_empty() {
        ui.painter().galley(under, words, c32(s.text_3));
    }
    let name = name.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(format!("{label}\n{}", tr!("simulation.row_goes")));
    if name.clicked() {
        out = Some(One::Did(Did::GoTo(row.thing)));
    }
    out
}

/// What works a thing.
fn works(ui: &mut egui::Ui, row: &Row, control: Control, held: bool) -> Option<Did> {
    let toggle = |ui: &mut egui::Ui, on: bool| {
        let mut set = on;
        Toggle::new(&mut set, &row.name).show(ui).changed().then_some(set)
    };
    match (control, row.thing) {
        (Control::Toggle { on }, thing) => toggle(ui, on).map(|_| Did::Click(thing)),
        (Control::Breaker { on, tripped }, Thing::Part(part)) => {
            let mut did = None;
            let button = if tripped {
                Button::new(tr!("simulation.state.tripped")).kind(Kind::Danger).small()
            } else {
                Button::new(tr!("simulation.offer.trip")).small()
            };
            // One that is off cannot trip.
            let button = if on == Some(false) && !tripped { button.disabled(tr!("simulation.is_off")) } else { button };
            if ui.add(button).clicked() {
                did = Some(Did::Act(if tripped { Act::Reset(part) } else { Act::Trip(part) }));
            }
            if let Some(on) = on.and_then(|on| toggle(ui, on)) {
                did = Some(Did::Act(Act::Switch { device: part, on }));
            }
            did
        }
        (Control::Hold { held: is_down }, thing) => {
            let kind = if is_down { Kind::Primary } else { Kind::Secondary };
            let button: Response = ui.add(Button::new(tr!("simulation.offer.press")).kind(kind).small()).on_hover_text(tr!("simulation.press_how"));
            if button.is_pointer_button_down_on() {
                return (!held && !is_down).then_some(Did::Hold(thing, false));
            }
            // With the keyboard, or a click shorter than a frame.
            (button.clicked() && !held).then_some(Did::Hold(thing, true))
        }
        (Control::Turn { at, positions }, Thing::Part(part)) => {
            let names: Vec<String> = (0..positions).map(|p| p.to_string()).collect();
            let items: Vec<&str> = names.iter().map(String::as_str).collect();
            let mut set = at as usize;
            Segmented::new(&mut set, &items).name(&row.name).show(ui);
            let position = u32::try_from(set).unwrap_or(at);
            (position != at).then_some(Did::Act(Act::Turn { device: part, position }))
        }
        (Control::Breaker { .. } | Control::Turn { .. }, _) => None,
    }
}

/// What a thing shows: a box that is lit while it is on, with its figure beside it.
fn shows(ui: &mut egui::Ui, reading: &Reading) {
    let s = ecad_widgets::SHELL;
    let (text, on, figure) = match reading {
        Reading::Device { state, drawn, .. } => {
            let on = words::is_on(*state);
            let turns = matches!(state, State::Turning { .. } | State::Jammed);
            let amps = drawn.filter(|d| turns && d.amps > 0.0 && words::is_known(d.amps, d.complete)).map(|d| words::amps(d.amps, d.complete));
            let without = match reading {
                Reading::Device { state, coil, time, .. } => Reading::Device { state: *state, coil: *coil, drawn: None, time: *time },
                Reading::Channel { .. } | Reading::Wire { .. } | Reading::Mains { .. } => *reading,
            };
            (words::reading(&without), on, amps)
        }
        Reading::Channel { on, .. } => (words::reading(reading), *on, None),
        Reading::Wire { volts, cut, .. } => (words::reading(reading), *volts > 0.0 && !cut, None),
        Reading::Mains { there } => (words::reading(reading), *there, None),
    };
    let is_wrong = matches!(reading, Reading::Device { state: State::Tripped | State::Broken | State::Jammed, .. } | Reading::Wire { cut: true, .. });
    let c32 = ecad_widgets::color;
    let (ground, ink, edge) = match (is_wrong, on) {
        (true, _) => (s.error.at_percent(s.pill_percent).over(s.panel), s.error, s.error),
        (false, true) => (s.ok, s.panel, s.ok),
        (false, false) => (s.raised, s.text_2, s.line_strong),
    };
    let font = ecad_widgets::fonts::font(ui.ctx(), ui_type::BODY_EMPHASIS);
    let galley = ui.painter().layout_no_wrap(text.clone(), font, c32(ink));
    let (rect, r) = ui.allocate_exact_size(vec2((galley.size().x + 2.0 * space::M).max(LAMP_W), size::CONTROL_SMALL), egui::Sense::hover());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &text));
    ui.painter().rect(
        rect,
        ecad_widgets::style::corner(radius::CHIP),
        c32(ground),
        egui::Stroke::new(line::HAIRLINE_PX, c32(edge)),
        StrokeKind::Inside,
    );
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, c32(ink));
    if let Some(figure) = figure {
        prim::read_value(ui, &figure);
    }
}
