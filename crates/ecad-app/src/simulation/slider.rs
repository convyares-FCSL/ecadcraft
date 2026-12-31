//! The slider on the page: what sets an analogue output at its terminal, and a sensor with a value beside its symbol.
//!
//! # Semantics
//! - It is centred on the dot of its terminal and [`LONG_MM`] long at most, as terminals stand 20 mm apart. It goes from one end of the range to the
//!   other and stops there; under and over it are faults, that a right-click makes. Dragging it ends one.
//! - **The value stands over it or under it** ([`place_label`]), where it covers nothing of the drawing. The place is chosen for the longest it can
//!   be, so that it stays while the value changes.
//! - Where the page is so far out that it could not be taken hold of, it is not there, and the dot is ([`fits`]).
//! - **A drag** sets round steps, and only where the value is another: it moves no page, picks nothing and works no device. A click beside the knob
//!   brings that there. After it the slider is picked, and the arrow keys move it a step.
//! - An output that the PLC works has none: only its value is there.
//! - While a test runs it shows the value, and a drag is refused as every other act is.

use ecad_canvas::geom::Vec2;
use ecad_canvas::view::canvas::Xf;
use ecad_engine::simulation::things::Control;
use ecad_engine::simulation::{NotDone, Trial};
use ecad_model::{Pt, RepresentationId};
use ecad_simulation::model::Thing;
use ecad_simulation::page::{Box2, Symbol};
use ecad_simulation::signals::{Side, Span, Value};
use ecad_text_macros::tr;
use eframe::egui::{self, Key, Modifiers, Pos2, Rect, Sense, vec2};

use super::paint::own_channels;
use super::panel::{on_step, set, step_of};
use super::scene::{Room, boxed};
use super::words;
use crate::shell::app::App;

/// Its length and its height on the page, in millimetres.
pub(super) const LONG_MM: f64 = 10.0;
pub(super) const HIGH_MM: f64 = 2.2;
/// The least length on the screen it can be taken hold of at, and the least height of what takes a press.
const LEAST_PX: f64 = 26.0;
const HIT_PX: f32 = 14.0;
/// From it to its value, from its wire to that, and from a symbol to it, in millimetres.
const TO_VALUE: f64 = 0.6;
const TO_WIRE: f64 = 0.8;
const TO_SYMBOL: f64 = 3.0;
/// How many places further out are tried for the value.
const FURTHER: i32 = 6;

/// Something that a slider sets, as it stands now.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Handle {
    pub(super) thing: Thing,
    pub(super) name: String,
    pub(super) place: Place,
    pub(super) value: f64,
    pub(super) takes: Span,
    /// The fault that is on.
    pub(super) beyond: Option<Side>,
}

/// Where a slider belongs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Place {
    /// On the dot of a terminal.
    Dot(Pt),
    /// Beside this symbol.
    Beside(RepresentationId),
}

/// A slider where it stands on the page.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Slider {
    pub(super) of: Handle,
    /// Its middle.
    pub(super) at: Pt,
    /// Its value in words, and the box that has.
    pub(super) label: Option<(String, Box2)>,
}

/// What sets a value among `symbols`, each once.
pub(super) fn handles(t: &Trial, symbols: &[Symbol]) -> Vec<Handle> {
    let mut out: Vec<Handle> = Vec::new();
    let mut add = |thing: Thing, place: Place| {
        if t.is_worked_by_plc(thing) {
            return;
        }
        if let Some(Control::Value { at, takes }) = t.control(thing).filter(|_| out.iter().all(|h| h.thing != thing)) {
            let beyond = t.run().failed_beyond(thing);
            out.push(Handle { thing, name: t.name(thing), place, value: at, takes, beyond });
        }
    };
    for s in symbols {
        for c in own_channels(s).filter(|c| c.output) {
            add(Thing::Output(s.part, c.number), Place::Dot(c.at));
        }
        add(Thing::Part(s.part), Place::Beside(s.rep));
    }
    out
}

/// Whether a slider can be taken hold of with `scale` points of the screen to a millimetre.
pub(super) fn fits(scale: f64) -> bool {
    LONG_MM * scale >= LEAST_PX
}

/// The box of a slider with its middle at `at`.
pub(super) fn track(at: Pt) -> Box2 {
    boxed(at, [LONG_MM, HIGH_MM])
}

/// Where a slider can stand beside a symbol in `b`, the best first.
pub(super) fn beside_symbol(b: &Box2) -> [Pt; 8] {
    let (cx, cy) = (f64::midpoint(b.lo.x, b.hi.x), f64::midpoint(b.lo.y, b.hi.y));
    let (aside, off) = (TO_SYMBOL + LONG_MM / 2.0, TO_SYMBOL + HIGH_MM / 2.0);
    let (right, left, over, under) = (b.hi.x + aside, b.lo.x - aside, b.hi.y + off, b.lo.y - off);
    [(right, cy), (left, cy), (right, b.hi.y), (right, b.lo.y), (left, b.hi.y), (left, b.lo.y), (cx, over), (cx, under)].map(|(x, y)| Pt::new(x, y))
}

/// Where the value of a slider stands.
#[derive(Debug, Clone, Copy)]
pub(super) struct Label {
    /// Its edge that is nearest to the slider, and whether it goes up from there.
    near: f64,
    is_over: bool,
    /// Where it begins, ends or has its middle, by `align`.
    x: f64,
    align: Align,
    /// It is on two lines, where it has two parts ([`in_two`]).
    is_high: bool,
}

#[derive(Debug, Clone, Copy)]
enum Align {
    Middle,
    Begins,
    Ends,
}

impl Label {
    /// The box in it for something of `size`.
    fn holds(&self, [w, h]: [f64; 2]) -> Box2 {
        let x = match self.align {
            Align::Middle => self.x,
            Align::Begins => self.x + w / 2.0,
            Align::Ends => self.x - w / 2.0,
        };
        let y = if self.is_over { self.near + h / 2.0 } else { self.near - h / 2.0 };
        boxed(Pt::new(x, y), [w, h])
    }

    /// The words `text` as they stand there, and their box.
    pub(super) fn of(&self, text: &str, measure: &dyn Fn(&str) -> [f64; 2]) -> (String, Box2) {
        let text = if self.is_high { in_two(text) } else { text.to_string() };
        let size = measure(&text);
        (text, self.holds(size))
    }
}

/// `text` on two lines: a fault under its value, and `no value` between its words. A value stays as it is.
fn in_two(text: &str) -> String {
    let no_value = tr!("simulation.state.no_value");
    match (text.split_once(", "), no_value.rsplit_once(' ')) {
        (Some((value, fault)), _) => format!("{value},\n{fault}"),
        (None, Some((first, last))) if text == no_value => format!("{first}\n{last}"),
        (None, _) => text.to_string(),
    }
}

/// The place for the value of the slider at `at` that `takes` these, taken in `room`: over it or under it, in its middle as far as the wire lets it.
/// `None`: there is none.
pub(super) fn place_label(at: Pt, takes: &Span, room: &mut Room, measure: &dyn Fn(&str) -> [f64; 2]) -> Option<Label> {
    let step = step_of(takes);
    let value = |is: f64| words::value(&Value { is: Some(is), unit: takes.unit.clone() });
    let values = [takes.low, takes.high, takes.low + step, takes.high - step].map(value);
    let faults = values.iter().flat_map(|text| [tr!("simulation.state.under", value = text), tr!("simulation.state.over", value = text)]);
    let all: Vec<String> = values.iter().cloned().chain(faults).chain([tr!("simulation.state.no_value").to_string()]).collect();
    let largest = |sizes: &mut dyn Iterator<Item = [f64; 2]>| sizes.fold([0.0_f64; 2], |[w, h], [x, y]| [w.max(x), h.max(y)]);
    let (whole, high) = (largest(&mut all.iter().map(|text| measure(text))), largest(&mut all.iter().map(|text| measure(&in_two(text)))));
    // As near as it goes: on one line, else on two.
    for further in 0..FURTHER {
        for (size, is_high) in [(whole, false), (high, true)] {
            let off = HIGH_MM / 2.0 + TO_VALUE + f64::from(further) * size[1] / 2.0;
            for is_over in [false, true] {
                let near = if is_over { at.y + off } else { at.y - off };
                let half = LONG_MM / 2.0;
                for (x, align) in [
                    (at.x, Align::Middle),
                    (at.x + TO_WIRE, Align::Begins),
                    (at.x - TO_WIRE, Align::Ends),
                    // Flush with the slider, where no wire goes through it.
                    (at.x - half, Align::Begins),
                    (at.x + half, Align::Ends),
                ] {
                    let label = Label { near, is_over, x, align, is_high };
                    if room.is_free(&label.holds(size)) {
                        room.taken.push(label.holds(size));
                        return Some(label);
                    }
                }
            }
        }
    }
    None
}

impl Slider {
    /// Its box on the screen.
    pub(super) fn rect(&self, xf: &Xf) -> Rect {
        on_screen(&track(self.at), xf)
    }

    /// Where its knob stands in `rect`, by the middle of that.
    pub(super) fn knob(&self, rect: Rect) -> Pos2 {
        let r = rect.height() / 2.0;
        let part = match self.of.beyond {
            Some(Side::Under) => 0.0,
            Some(Side::Over) => 1.0,
            None => ((self.of.value - self.of.takes.low) / (self.of.takes.high - self.of.takes.low)).clamp(0.0, 1.0),
        };
        egui::pos2(egui::lerp(rect.left() + r..=rect.right() - r, part as f32), rect.center().y)
    }

    /// The value with the knob at `x` in `rect`, on a round step.
    fn value_at(&self, rect: Rect, x: f32) -> f64 {
        let r = rect.height() / 2.0;
        let part = f64::from(((x - rect.left() - r) / (rect.width() - 2.0 * r)).clamp(0.0, 1.0));
        on_step(self.of.takes.low + part * (self.of.takes.high - self.of.takes.low), &self.of.takes)
    }
}

/// `b` as it is on the screen.
pub(crate) fn on_screen(b: &Box2, xf: &Xf) -> Rect {
    Rect::from_two_pos(xf.to_screen(Vec2::new(b.lo.x, b.lo.y)), xf.to_screen(Vec2::new(b.hi.x, b.hi.y)))
}

/// What the mouse and the keys have to do with the sliders of the page.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Hands {
    /// The one under the pointer.
    pub(super) pointed: Option<Thing>,
    /// The one that is dragged, and how far its knob is from the pointer.
    dragged: Option<(Thing, f32)>,
    /// The one that has the keys.
    pub(super) picked: Option<Thing>,
    /// Where the words about the one that is pointed at begin, under its value.
    pub(super) under: f32,
}

impl Hands {
    pub(super) fn is_dragging(&self) -> bool {
        self.dragged.is_some()
    }

    /// Whether the ends of the range of `thing` are shown.
    pub(super) fn has_ends(&self, thing: Thing) -> bool {
        self.pointed == Some(thing) || self.dragged.is_some_and(|(of, _)| of == thing)
    }
}

impl App {
    /// The sliders of the page in this frame, before anything else has the mouse there. Whether a press was for one of them.
    pub(super) fn slide(&mut self, ui: &mut egui::Ui, page_rect: Option<Rect>) -> bool {
        let (Some(page_rect), Some(rect), Some(xf), true) = (page_rect, self.cad.canvas.rect, self.cad.canvas.xf, self.simulation.is_on) else {
            self.simulation.mouse.hands = Hands::default();
            return false;
        };
        let page = self.panel.active;
        let sliders: Vec<Slider> = self.simulation.scene.as_ref().filter(|s| Some(s.page()) == page).map(|s| s.sliders.clone()).unwrap_or_default();
        let clip = rect.intersect(page_rect);
        let primary = egui::PointerButton::Primary;
        let (at, is_pressed, is_down, is_let_go) = ui.input(|i| {
            (i.pointer.interact_pos(), i.pointer.button_pressed(primary), i.pointer.primary_down() && i.focused, i.pointer.button_released(primary))
        });
        // While a wire is cut or a step waits for its device, a click is for that.
        let is_free = !self.simulation.is_cutting && !self.is_slot_open();
        let over = at.filter(|at| is_free && clip.contains(*at) && self.over_shown_page(ui.ctx(), *at));
        let mut hands = Hands { dragged: self.simulation.mouse.hands.dragged.filter(|_| is_down || is_let_go), ..Hands::default() };
        let is_testing = self.simulation.now.is_testing;
        let (mut to, mut is_mine) = (None, false);
        for slider in &sliders {
            let (thing, rect) = (slider.of.thing, slider.rect(&xf));
            let id = egui::Id::unique(("ecad.simulation.slider", format!("{thing:?}")));
            if !clip.intersects(rect) {
                continue;
            }
            let r = ui.interact(rect.intersect(clip), id, Sense::focusable_noninteractive());
            let name = tr!("simulation.slider.name", name = slider.of.name.clone());
            r.widget_info(|| egui::WidgetInfo::slider(!is_testing, slider.of.value, &name));
            ecad_widgets::prim::author_id(&r, "ecad.simulation.slider");
            if let Some((text, label)) = &slider.label {
                let r = ui.interact(on_screen(label, &xf), id.with("value"), Sense::hover());
                r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{name}: {}", text.replace('\n', " "))));
                ecad_widgets::prim::author_id(&r, "ecad.simulation.slider.value");
            }
            let hit = Rect::from_center_size(rect.center(), vec2(rect.width(), rect.height().max(HIT_PX)));
            if hands.dragged.is_none() && over.is_some_and(|at| hit.contains(at)) {
                hands.pointed = Some(thing);
                let label = slider.label.as_ref().map(|(_, b)| on_screen(b, &xf).bottom());
                hands.under = label.unwrap_or_default().max(hit.bottom());
            }
            if let Some(at) = at.filter(|_| hands.pointed == Some(thing) && is_pressed) {
                is_mine = true;
                r.request_focus();
                self.simulation.last = Some(thing);
                self.simulation.mouse.close();
                if is_testing {
                    self.refuse(crate::text::label(super::NAME), words::not_done(&NotDone::TestRuns), None);
                } else {
                    // Taken by its knob it does not jump; beside that the knob comes to the pointer.
                    let off = slider.knob(rect).x - at.x;
                    let is_on_knob = off.abs() <= rect.height().max(HIT_PX) / 2.0;
                    hands.dragged = Some((thing, if is_on_knob { off } else { 0.0 }));
                    to = (!is_on_knob).then(|| (slider, slider.value_at(rect, at.x)));
                }
            } else if let Some((_, off)) = hands.dragged.filter(|(of, _)| *of == thing) {
                is_mine = true;
                // One that failed is dragged once the mouse moved, not by being held.
                let has_moved = ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO);
                to = at.filter(|_| has_moved).map(|at| (slider, slider.value_at(rect, at.x + off)));
            }
            if ui.memory(|m| m.has_focus(id)) {
                hands.picked = Some(thing);
                let filter = egui::EventFilter { horizontal_arrows: true, vertical_arrows: true, ..egui::EventFilter::default() };
                ui.memory_mut(|m| m.set_focus_lock_filter(id, filter));
                let pressed = |key: Key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
                let up = pressed(Key::ArrowRight) | pressed(Key::ArrowUp);
                let by = f64::from(i8::from(up) - i8::from(pressed(Key::ArrowLeft) | pressed(Key::ArrowDown)));
                if by != 0.0 && !is_testing {
                    let takes = &slider.of.takes;
                    let by = by * step_of(takes) * (takes.high - takes.low).signum();
                    let next = (slider.of.value + by).clamp(takes.low.min(takes.high), takes.low.max(takes.high));
                    to = Some((slider, on_step(next, takes)));
                }
            }
        }
        hands.dragged.take_if(|_| !is_down);
        if hands.pointed.is_some() || hands.dragged.is_some() {
            ui.ctx().set_cursor_icon(if is_testing { egui::CursorIcon::NotAllowed } else { egui::CursorIcon::ResizeHorizontal });
        }
        self.simulation.mouse.hands = hands;
        if let Some((slider, to)) = to.filter(|(slider, to)| *to != slider.of.value || slider.of.beyond.is_some()) {
            self.simulate_act(set(slider.of.thing, to));
            self.read_simulation();
        }
        is_mine
    }
}
