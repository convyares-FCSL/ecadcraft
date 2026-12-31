//! The cards of a trial at the right, in place of those about what is selected: **Operate**, what a person works from any page,
//! **Watch**, what they look at, the test ([`super::steps`]) and what is wrong ([`super::check`]).

use ecad_engine::simulation::things::{Control, Positions, Reading};
use ecad_simulation::model::{Part, Thing};
use ecad_simulation::run::{Act, State};
use ecad_simulation::signals::Span;
use ecad_text_macros::tr;
use ecad_widgets::control::{TextEntry, Toggle};
use ecad_widgets::prim::{self, Button, IconButton, Kind, Segmented};
use ecad_widgets::tokens::{Icon, line, radius, size, space, ui_type};
use eframe::egui::{self, Rect, Response, StrokeKind, vec2};

use super::lists::{List, Row};
use super::words;
use crate::shell::Slots;
use crate::shell::app::App;
use crate::shell::cards::Card;
use crate::shell::left::{SlotHead, card_layer};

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
/// What is typed, and the row that is dragged.
#[derive(Debug, Default)]
pub(crate) struct Panel {
    typing: Option<Typing>,
    dragged: Option<(List, usize)>,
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
    /// Done and held as long as the button of the mouse is, or only for a moment.
    Hold(Part, Act, bool),
    Remove(List, usize),
    /// The row at one place goes to another.
    Move(List, usize, usize),
    GoTo(Thing),
    /// The list a right-click on it on the page opens.
    Menu(Thing, egui::Pos2),
}

impl App {
    /// Draws the four cards, and the agent's, where each sits.
    pub(crate) fn simulation_cards(&mut self, ui: &mut egui::Ui, slots: &Slots) {
        for card in Card::SIMULATION {
            let summary = self.card_says(card);
            let hint = (card == Card::Check).then(|| tr!("simulation.check.not_checks"));
            let head = SlotHead { card, name: card.name(), summary: &summary, label: None, hint, items: self.card_items(card) };
            if card_layer(self, ui, slots, head, slots.bodies[card.index()], |t, ui, rect| t.simulation_card(ui, rect, card)) {
                self.toggle_card(card);
            }
        }
        // The Text panel stands over what is selected.
        if self.shell.state.text_panel {
            crate::inspector::show(self, ui, slots);
        } else {
            crate::inspector::agent_card(self, ui, slots);
        }
    }

    /// What the header of a card says of what is in it.
    fn card_says(&mut self, card: Card) -> String {
        match list_of(card) {
            Some(list) => {
                let things: Vec<Thing> = self.simulation.lists.of(list).iter().map(|r| r.thing).collect();
                if things.is_empty() {
                    return String::new();
                }
                let is_on = |t: &ecad_engine::simulation::Trial| things.iter().filter(|x| t.reading(**x).is_some_and(|r| is_lit(&r))).count();
                match self.trial(|_, t| is_on(t)).filter(|on| *on > 0 && list == List::Watch) {
                    Some(on) => tr!("simulation.n_on", n = things.len().to_string(), on = on.to_string()),
                    None => things.len().to_string(),
                }
            }
            None if card == Card::Script => self.script_says(),
            None => self.check_says(),
        }
    }

    /// The card's own items at the top of its "…" menu.
    fn card_items(&self, card: Card) -> Vec<(String, Option<&'static str>)> {
        let clear = |is_empty: bool| (tr!("simulation.clear").to_string(), is_empty.then(|| tr!("simulation.nothing_to_clear")));
        match list_of(card) {
            Some(list) => vec![(tr!("simulation.add_page").to_string(), None), clear(self.simulation.lists.of(list).is_empty())],
            None if card == Card::Check => vec![clear(self.simulation.check.rows.is_empty())],
            None => Vec::new(),
        }
    }

    /// Does the item at this place of the card's own.
    pub(crate) fn simulation_card_item(&mut self, card: Card, item: usize) {
        match (list_of(card), item) {
            (Some(list), 0) => self.put_page_on_list(list),
            (Some(list), _) => {
                self.keep_simulation_view(|v| v.of_mut(list).clear());
                self.read_lists();
            }
            (None, _) if card == Card::Check => self.clear_check(),
            (None, _) => {}
        }
    }

    /// The body of a card in `rect`.
    fn simulation_card(&mut self, ui: &mut egui::Ui, rect: Rect, card: Card) {
        let body = Rect::from_min_max(rect.min + vec2(space::L, space::S), rect.max - vec2(space::S, space::M));
        let (mut did, mut long) = (None, 0.0);
        crate::inspector::in_scroll(ui, body, &format!("ecad.simulation.card.{}", card.word()), |ui| {
            ui.set_width(body.width() - space::S);
            ui.spacing_mut().item_spacing.y = 0.0;
            match list_of(card) {
                Some(list) => did = self.list_rows(ui, list, card.name()),
                None if card == Card::Script => self.script_body(ui, body.height()),
                None => self.check_body(ui),
            }
            long = ui.min_rect().height();
        });
        // The test takes the height that is left; the others are as tall as what is in them.
        self.shell.state.card_want[card.index()] = if card == Card::Script { 0.0 } else { long + rect.height() - body.height() };
        self.do_on_card(did);
    }

    fn do_on_card(&mut self, did: Option<Did>) {
        match did {
            Some(Did::Act(act)) => {
                self.simulate_act(act);
                self.read_simulation();
            }
            Some(Did::Typed(thing, to)) => {
                if let (Err(why), Some(typing)) = (self.try_act(set(thing, to)), &mut self.simulation.panel.typing) {
                    typing.refused = Some(words::not_done(&why));
                } else {
                    self.simulation.panel.typing = None;
                }
                self.read_simulation();
            }
            Some(Did::Click(thing)) => self.click_simulated(thing),
            Some(Did::Hold(part, act, tap)) => {
                self.simulate_hold(Thing::Part(part), act, Act::LetGo(part), tap);
                self.read_simulation();
            }
            Some(Did::Remove(list, i)) => {
                if let Some(thing) = self.simulation.lists.of(list).get(i).map(|r| r.thing) {
                    self.put_on_list(&[thing], list, false);
                }
            }
            Some(Did::Move(list, from, to)) => {
                let rows = self.simulation.lists.of(list);
                if let (Some(row), Some(onto)) = (rows.get(from).map(|r| r.kept.clone()), rows.get(to).map(|r| r.kept.clone())) {
                    self.keep_simulation_view(|v| {
                        let own = v.of_mut(list);
                        // Among what is kept there may be things the drawing has no more.
                        if let (Some(a), Some(b)) = (own.iter().position(|k| *k == row), own.iter().position(|k| *k == onto)) {
                            own.remove(a);
                            own.insert(b, row);
                        }
                    });
                    self.read_lists();
                }
            }
            Some(Did::GoTo(thing)) => self.go_to_thing(thing),
            Some(Did::Menu(thing, at)) => self.open_offers_of(thing, at),
            None => {}
        }
    }

    /// The rows of a list. `title` tells them from those of the other one.
    fn list_rows(&mut self, ui: &mut egui::Ui, list: List, title: &str) -> Option<Did> {
        let mut did = None;
        let rows = self.simulation.lists.of(list).to_vec();
        if rows.is_empty() {
            let words = match list {
                List::Operate => tr!("simulation.empty_operate"),
                List::Watch => tr!("simulation.empty_watch"),
            };
            prim::body(ui, words, true);
        } else if !self.simulation.is_on {
            prim::body(ui, tr!("simulation.line.not_running"), true);
        }
        let mut drawn: Vec<Rect> = Vec::new();
        let mut dragged = self.simulation.panel.dragged;
        let now = self.trial(|p, t| {
            let of = |r: &Row| ((t.control(r.thing), p.trial_positions(t, r.thing)), t.reading(r.thing), t.is_worked_by_plc(r.thing));
            rows.iter().map(of).collect::<Vec<_>>()
        });
        // While nothing runs a row is its name alone.
        let now = now.unwrap_or_else(|| vec![((None, None), None, false); rows.len()]);
        for (i, (row, ((control, positions), reading, is_plcs))) in rows.iter().zip(now).enumerate() {
            let held = self.is_held(row.thing);
            let top = ui.cursor().min;
            if let (List::Operate, Some(Control::Value { at, takes }), false) = (list, &control, is_plcs) {
                did = match value_of(ui, title, row, (*at, takes), &mut self.simulation.panel.typing) {
                    Some(One::Dragged) => {
                        dragged = Some((list, i));
                        did
                    }
                    Some(One::Did(d)) => Some(d),
                    Some(One::Removed) => Some(Did::Remove(list, i)),
                    None => did,
                };
                drawn.push(Rect::from_min_max(top, egui::pos2(ui.max_rect().right(), ui.cursor().top())));
                continue;
            }
            let one = line_of(ui, title, row, 0.0, |ui| match (list, control) {
                _ if is_plcs => {
                    prim::note(ui, tr!("shell.workspace.plc_tab"), prim::Tone::Neutral).on_hover_text(tr!("simulation.plc_works"));
                    // On Operate it is grey, as it can't be worked.
                    ui.add_enabled_ui(list == List::Watch, |ui| reading.as_ref().map(|reading| shows(ui, reading)));
                    None
                }
                (List::Operate, Some(control)) => works(ui, row, control, positions, held),
                (List::Operate, None) => None,
                (List::Watch, _) => {
                    if let Some(reading) = &reading {
                        shows(ui, reading);
                    }
                    None
                }
            });
            drawn.push(Rect::from_min_max(top, egui::pos2(ui.max_rect().right(), ui.cursor().top())));
            did = match one {
                Some(One::Dragged) => {
                    dragged = Some((list, i));
                    did
                }
                Some(One::Did(d)) => Some(d),
                Some(One::Removed) => Some(Did::Remove(list, i)),
                None => did,
            };
        }
        // Let go over another row, a name takes its place.
        if let Some((_, from)) = dragged.filter(|(of, _)| *of == list) {
            let at = ui.input(|i| i.pointer.interact_pos());
            let onto = at.and_then(|at| drawn.iter().position(|r| r.y_range().contains(at.y)));
            if let Some((to, r)) = onto.and_then(|to| Some((to, drawn.get(to)?))) {
                let y = if to > from { r.bottom() } else { r.top() };
                ui.painter().hline(r.x_range(), y, egui::Stroke::new(line::EMPHASIS_PX, ecad_widgets::color(ecad_widgets::SHELL.accent)));
            }
            if !ui.input(|i| i.pointer.primary_down()) {
                dragged = None;
                did = onto.filter(|to| *to != from).map(|to| Did::Move(list, from, to)).or(did);
            }
        }
        self.simulation.panel.dragged = dragged;
        did
    }
}

/// The list a card shows.
fn list_of(card: Card) -> Option<List> {
    match card {
        Card::Operate => Some(List::Operate),
        Card::Watch => Some(List::Watch),
        Card::Script
        | Card::Check
        | Card::Browser
        | Card::Devices
        | Card::History
        | Card::Page
        | Card::Device
        | Card::Symbol
        | Card::Checks
        | Card::SymbolLibrary
        | Card::Agent => None,
    }
}

/// Whether what a thing shows is lit.
fn is_lit(reading: &Reading) -> bool {
    match reading {
        Reading::Device { state, .. } => words::is_on(*state),
        Reading::Channel { on, .. } => *on,
        // A value is neither on nor off.
        Reading::Value { .. } => false,
        Reading::Wire { volts, cut, .. } => *volts > 0.0 && !cut,
        Reading::Mains { there } => *there,
    }
}

enum One {
    Did(Did),
    /// Its name was taken hold of.
    Dragged,
    Removed,
}

/// What sets `thing` to a value.
pub(super) fn set(thing: Thing, to: f64) -> Act {
    if let Thing::Input(device, channel) = thing { Act::ForceValue { device, channel, to } } else { Act::Set { thing, to } }
}

/// A number as a person types it, with a comma or a point. `None`: it is none.
pub(crate) fn read_number(text: &str) -> Option<f64> {
    text.trim().replace(',', ".").parse().ok().filter(|x: &f64| x.is_finite())
}

/// The round step a slider over `takes` goes by: 0.1 mA of 4 to 20 mA.
pub(super) fn step_of(takes: &Span) -> f64 {
    10.0_f64.powf(((takes.high - takes.low).abs() / SLIDER_STEPS).log10().floor())
}

/// `value` of a slider over `takes`, on a round step; the ends are as they are.
pub(super) fn on_step(value: f64, takes: &Span) -> f64 {
    let step = step_of(takes);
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
    let name = ui.interact(room, whole.id.with("name"), egui::Sense::click_and_drag());
    let label = if row.words.is_empty() { row.name.clone() } else { format!("{}, {}", row.name, row.words) };
    let page = row.page.as_ref().map(|page| tr!("simulation.page", page = page.clone()));
    name.widget_info(|| egui::WidgetInfo { current_text_value: page.clone(), ..egui::WidgetInfo::labeled(egui::Role::Link, true, &label) });
    let ink = if name.hovered() { s.accent_text } else { s.text };
    let page = page.map(|page| ecad_widgets::table::cells::fitted(ui, &page, ui_type::SMALL, c32(s.text_3), room.width() / 2.0));
    let page_w = page.as_ref().map_or(0.0, |g| g.size().x + space::S);
    let title = ecad_widgets::table::cells::fitted(ui, &row.name, ui_type::BODY_EMPHASIS, c32(ink), room.width() - page_w);
    let words = ecad_widgets::table::cells::fitted(ui, &row.words, ui_type::SMALL, c32(s.text_3), room.width());
    let lines = if row.words.is_empty() { title.size().y } else { title.size().y + words.size().y };
    let top = egui::pos2(room.left(), room.center().y - lines / 2.0);
    let under = top + vec2(0.0, title.size().y);
    if let Some(page) = page {
        let beside = top + vec2(title.size().x + space::S, title.size().y - page.size().y - 1.0);
        ui.painter().galley(beside, page, c32(s.text_3));
    }
    ui.painter().galley(top, title, c32(ink));
    if !row.words.is_empty() {
        ui.painter().galley(under, words, c32(s.text_3));
    }
    let name = name.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(format!("{label}\n{}", tr!("simulation.row_goes")));
    if name.drag_started_by(egui::PointerButton::Primary) {
        out = Some(One::Dragged);
    }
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
fn works(ui: &mut egui::Ui, row: &Row, control: Control, positions: Option<Positions>, held: bool) -> Option<Did> {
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
        (Control::Hold { held: is_down }, Thing::Part(part)) => {
            let kind = if is_down { Kind::Primary } else { Kind::Secondary };
            let button: Response = ui.add(Button::new(tr!("simulation.offer.press")).kind(kind).small()).on_hover_text(tr!("simulation.press_how"));
            if button.is_pointer_button_down_on() {
                return (!held && !is_down).then_some(Did::Hold(part, Act::Press(part), false));
            }
            // With the keyboard, or a click shorter than a frame.
            (button.clicked() && !held).then_some(Did::Hold(part, Act::Press(part), true))
        }
        (Control::Turn { at, .. }, Thing::Part(part)) => {
            let of = positions?;
            let names: Vec<String> = (0..of.count).map(|p| of.called(p)).collect();
            let hovers: Vec<String> = (0..of.count).map(|p| words::goes_back(&of, p)).collect();
            let icons: Vec<Option<Icon>> = (0..of.count).map(|p| of.springs.back_from(p).map(|_| Icon::Undo)).collect();
            let [items, hovers] = [&names, &hovers].map(|all| all.iter().map(String::as_str).collect::<Vec<_>>());
            let mut set = at as usize;
            let shown = Segmented::new(&mut set, &items).name(&row.name).icons(&icons).hover_texts(&hovers).show(ui);
            let hold = |position: u32, tap: bool| Did::Hold(part, Act::Turn { device: part, position }, tap);
            let springs = |position: &u32| of.springs.back_from(*position).is_some();
            if let Some(position) = shown.pressed.and_then(|p| u32::try_from(p).ok()).filter(springs) {
                return (!held && position != at).then(|| hold(position, false));
            }
            let position = u32::try_from(set).ok().filter(|p| *p != at)?;
            // With the keyboard, or a click shorter than a frame.
            if springs(&position) { (!held).then(|| hold(position, true)) } else { Some(Did::Act(Act::Turn { device: part, position })) }
        }
        (Control::Hold { .. } | Control::Breaker { .. } | Control::Turn { .. } | Control::Value { .. }, _) => None,
    }
}

/// What a thing shows: a box that is lit while it is on, with its figure beside it.
fn shows(ui: &mut egui::Ui, reading: &Reading) {
    let s = ecad_widgets::SHELL;
    let on = is_lit(reading);
    let (text, figure) = match reading {
        Reading::Device { state, drawn, .. } => {
            let turns = matches!(state, State::Turning { .. } | State::Jammed);
            let amps = drawn.filter(|d| turns && d.amps > 0.0 && words::is_known(d.amps, d.complete)).map(|d| words::amps(d.amps, d.complete));
            let without = match reading {
                Reading::Device { state, coil, time, positions, .. } => {
                    Reading::Device { state: *state, coil: *coil, drawn: None, time: *time, positions: positions.clone() }
                }
                Reading::Channel { .. } | Reading::Value { .. } | Reading::Wire { .. } | Reading::Mains { .. } => reading.clone(),
            };
            (words::reading(&without), amps)
        }
        Reading::Channel { .. } | Reading::Value { .. } | Reading::Wire { .. } | Reading::Mains { .. } => (words::reading(reading), None),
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
