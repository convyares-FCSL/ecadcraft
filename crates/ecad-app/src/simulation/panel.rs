//! The right panel of a trial, in place of the properties: **Operate**, what a person works, **Watch**, what answers, and the test
//! ([`super::steps`]).

use ecad_electrical::circuits::simulation::model::Thing;
use ecad_electrical::circuits::simulation::run::{Act, State};
use ecad_electrical::circuits::simulation::signals::Span;
use ecad_engine::simulation::things::{Control, Reading};
use ecad_text_macros::tr;
use ecad_widgets::control::{TextEntry, Toggle};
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
/// Under the row of what has a value: its slider, between the two ends.
const SLIDER_H: f32 = 24.0;
/// The field a value is typed in.
const VALUE_W: f32 = 92.0;
/// The steps a slider has from end to end, at least.
const SLIDER_STEPS: f64 = 100.0;
/// The panel's stable id.
pub(crate) const PANEL: &str = "ecad.simulation.panel";

/// Which sections are folded, and what is typed.
#[derive(Debug, Default)]
pub(crate) struct Panel {
    folded: [bool; 3],
    typing: Option<Typing>,
}

/// A value being typed.
#[derive(Debug)]
struct Typing {
    thing: Thing,
    text: String,
    /// Why the circuit did not take it.
    refused: Option<String>,
}

/// What a person did in the panel.
enum Did {
    Act(Act),
    /// A value typed in its field.
    Typed(Thing, f64),
    /// What a click on it on the page does.
    Click(Thing),
    /// Held as long as the button of the mouse is, or only tapped.
    Hold(Thing, bool),
    Remove(List, usize),
    /// The list is to follow the page again.
    Follow(List),
    GoTo(Thing),
    /// The list a right-click on it on the page opens.
    Menu(Thing, egui::Pos2),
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
                let mut folded = self.simulation.panel.folded[2];
                self.script_section(ui, &mut folded, body.height());
                self.simulation.panel.folded[2] = folded;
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
            Some(Did::Typed(thing, to)) => {
                if let (Err(why), Some(typing)) = (self.try_act(set(thing, to)), &mut self.simulation.panel.typing) {
                    typing.refused = Some(why.to_string());
                } else {
                    self.simulation.panel.typing = None;
                }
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
            Some(Did::Menu(thing, at)) => self.open_offers_of(thing, at),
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
            if let (List::Operate, Some(Control::Value { at, takes })) = (list, &control) {
                did = match value_of(ui, title, row, (*at, takes), &mut self.simulation.panel.typing) {
                    Some(One::Did(d)) => Some(d),
                    Some(One::Removed) => Some(Did::Remove(list, i)),
                    None => did,
                };
                continue;
            }
            let one = line_of(ui, title, row, 0.0, |ui| match (list, control) {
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

/// What sets `thing` to a value.
pub(super) fn set(thing: Thing, to: f64) -> Act {
    if let Thing::Input(device, channel) = thing { Act::ForceValue { device, channel, to } } else { Act::Set { thing, to } }
}

/// A number as a person types it, with a comma or a point. `None`: it is none.
pub(super) fn read_number(text: &str) -> Option<f64> {
    text.trim().replace(',', ".").parse().ok().filter(|x: &f64| x.is_finite())
}

/// `value` of a slider over `takes`, on a round step; the ends are as they are.
fn on_step(value: f64, takes: &Span) -> f64 {
    let step = 10.0_f64.powf(((takes.high - takes.low).abs() / SLIDER_STEPS).log10().floor());
    if value == takes.low || value == takes.high || !(step.is_finite() && step > 0.0) {
        return value;
    }
    // By a whole number either way, so that it is the nearest to the round one.
    let round = if step < 1.0 { (value * (1.0 / step).round()).round() / (1.0 / step).round() } else { (value / step).round() * step };
    round.clamp(takes.low.min(takes.high), takes.low.max(takes.high))
}

/// The row of what is set to a value: the value in a field, and under it a slider from the one end to the other.
fn value_of(ui: &mut egui::Ui, salt: &str, row: &Row, (at, takes): (f64, &Span), typing: &mut Option<Typing>) -> Option<One> {
    let unit = takes.unit.as_ref().map(|u| u.label().to_string()).unwrap_or_default();
    let own = typing.as_ref().filter(|t| t.thing == row.thing);
    let refused = own.and_then(|t| t.refused.clone());
    let mut text = own.map_or_else(|| words::number(at), |t| t.text.clone());
    let top = ui.cursor().min;
    let mut out = line_of(ui, salt, row, SLIDER_H, |ui| {
        let id = egui::Id::unique(("ecad.simulation.value", &row.kept));
        let words = tr!("simulation.value_of", name = row.name.clone(), takes = takes.to_string());
        let field = TextEntry::new(&mut text, &words).number(&unit).id(id).width(VALUE_W).invalid(refused.as_deref()).show(ui);
        if field.changed() {
            *typing = Some(Typing { thing: row.thing, text: text.clone(), refused: None });
        }
        if !field.lost_focus() || typing.as_ref().is_none_or(|t| t.thing != row.thing) {
            return None;
        }
        match read_number(&text) {
            Some(to) if !ui.input(|i| i.key_pressed(egui::Key::Escape)) => Some(Did::Typed(row.thing, to)),
            _ => {
                *typing = None;
                None
            }
        }
    });
    let below = Rect::from_min_size(top + vec2(0.0, ROW_H - space::XS), vec2(ui.available_width(), SLIDER_H));
    let mut ui_ = ui.new_child(
        egui::UiBuilder::new().id_salt((salt, &row.kept, "slider")).max_rect(below).layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let ui_ = &mut ui_;
    ui_.spacing_mut().item_spacing.x = space::S;
    let end = |ui: &mut egui::Ui, value: f64| {
        let font = ecad_widgets::fonts::font(ui.ctx(), ui_type::SMALL);
        ui.add(egui::Label::new(egui::RichText::new(words::number(value)).font(font).color(ecad_widgets::color(ecad_widgets::SHELL.text_3))))
            .rect
            .width()
    };
    let first = end(ui_, takes.low);
    let last = crate::shell::bar::text_width(ui_, &words::number(takes.high), ui_type::SMALL);
    ui_.spacing_mut().slider_width = (below.width() - first - last - 2.0 * space::S - space::XS).max(size::ICON);
    // The way it can go is seen, and how far it went.
    let (rail, gone) = (ecad_widgets::SHELL.line_strong, ecad_widgets::SHELL.accent);
    ui_.visuals_mut().widgets.inactive.bg_fill = ecad_widgets::color(rail);
    ui_.visuals_mut().selection.bg_fill = ecad_widgets::color(gone);
    let mut to = at;
    let slider = ui_.add(egui::Slider::new(&mut to, takes.low..=takes.high).show_value(false).trailing_fill(true));
    slider.widget_info(|| egui::WidgetInfo::slider(true, at, &row.name));
    end(ui_, takes.high);
    if slider.changed() {
        let to = on_step(to, takes);
        *typing = None;
        if to != at {
            out = Some(One::Did(Did::Act(set(row.thing, to))));
        }
    }
    if let Some(why) = &refused {
        prim::note(ui, why, prim::Tone::Error);
    }
    out
}

/// One row: the name over what it does, `add` at the right, and the cross that takes it off. `below`: room under it for more.
fn line_of(ui: &mut egui::Ui, salt: &str, row: &Row, below: f32, add: impl FnOnce(&mut egui::Ui) -> Option<Did>) -> Option<One> {
    let s = ecad_widgets::SHELL;
    let c32 = ecad_widgets::color;
    let (all, whole) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_H + below), egui::Sense::hover());
    ui.painter().hline(all.x_range(), all.bottom(), egui::Stroke::new(line::HAIRLINE_PX, c32(s.line)));
    let rect = Rect::from_min_size(all.min, vec2(all.width(), ROW_H));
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
    if name.secondary_clicked()
        && let Some(at) = name.interact_pointer_pos()
    {
        out = Some(One::Did(Did::Menu(row.thing, at)));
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
        (Control::Breaker { .. } | Control::Turn { .. } | Control::Value { .. }, _) => None,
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
                Reading::Channel { .. } | Reading::Value { .. } | Reading::Wire { .. } | Reading::Mains { .. } => reading.clone(),
            };
            (words::reading(&without), on, amps)
        }
        Reading::Channel { on, .. } => (words::reading(reading), *on, None),
        // A value is neither on nor off.
        Reading::Value { .. } => (words::reading(reading), false, None),
        Reading::Wire { volts, cut, .. } => (words::reading(reading), *volts > 0.0 && !cut, None),
        Reading::Mains { there } => (words::reading(reading), *there, None),
    };
    // The ring the page has round it too.
    let is_forced = matches!(reading, Reading::Channel { forced: true, .. } | Reading::Value { forced: true, .. });
    let is_wrong = matches!(reading, Reading::Device { state: State::Tripped | State::Broken | State::Jammed, .. } | Reading::Wire { cut: true, .. });
    let c32 = ecad_widgets::color;
    let (ground, ink, edge) = match (is_wrong, on) {
        (true, _) => (s.error.at_percent(s.pill_percent).over(s.panel), s.error, s.error),
        (false, true) => (s.ok, s.panel, s.ok),
        (false, false) if matches!(reading, Reading::Value { value, .. } if value.is.is_some()) => (s.raised, s.text, s.line_strong),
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
    if is_forced {
        let ring = egui::Stroke::new(line::EMPHASIS_PX, c32(s.accent_text));
        ui.painter().rect_stroke(rect, ecad_widgets::style::corner(radius::CHIP), ring, StrokeKind::Outside);
    }
    ui.painter().galley(rect.center() - galley.size() / 2.0, galley, c32(ink));
    if let Some(figure) = figure {
        prim::read_value(ui, &figure);
    }
}
