//! The mouse over the page: what is under it and what a click does, the click itself, pressing and holding, cutting a wire, the list a
//! right-click opens with why something is off, and the frame round several things, that opens the same list for all of them.
//!
//! # Semantics
//! - While nothing runs the list has what is kept for the next Run: **Operate**, **Watch**, **Graph** and the kind of a device. A click
//!   works nothing then.
//! - A frame begins where a click does nothing. It takes the devices and the channels whose middle is in it, and for **Watch** the wires that
//!   lie in it with all of them the page has.
//! - Of a symbol that draws several functions, as a push button with a lamp in it, the one nearest to the pointer is meant. A click where
//!   there is nothing to work, on the lamp, works the other.
//! - A slider has the mouse before all of this ([`super::slider`]).

use std::collections::BTreeMap;

use ecad_engine::Project;
use ecad_engine::simulation::Picture;
use ecad_engine::simulation::graph::GraphRow;
use ecad_engine::simulation::things::Positions;
use ecad_model::{DeviceId, PageId, Pt, WireId};
use ecad_simulation::model::{Kind, Thing};
use ecad_simulation::page::{Box2, Offer};
use ecad_simulation::record::Shown;
use ecad_simulation::run::{Act, Open, Why};
use ecad_simulation::setup::kinds::can_be;
use ecad_simulation::signals::{Side, Span};
use ecad_text_macros::tr;
use ecad_widgets::control::{TextEntry, link};
use ecad_widgets::prim::{self, Button, Checkbox};
use ecad_widgets::tokens::{size, space, ui_type};
use eframe::egui::{self, Pos2, Rect, RichText, vec2};

use super::blocks::Offered;
use super::lists::{List, things_of};
use super::paint::own_channels;
use super::panel::{read_number, set};
use super::slider::Hands;
use super::words;
use crate::plc_link::Controlled;
use crate::shell::app::App;
use crate::text::said;

/// The stable ids of the words under the pointer and of the list.
const TIP: &str = "ecad.simulation.tip";
pub(crate) const MENU: &str = "ecad.simulation.menu";
/// The widths of the two, at most and at least.
const TIP_W: f32 = 300.0;
const MENU_W: f32 = 230.0;
/// The field for a value in the list.
const VALUE_W: f32 = 84.0;
/// How long the pointer rests before the words show, in seconds.
const REST_S: f64 = 0.25;
/// How near a click has to be, in points of the screen, and to a wire that is to be cut.
const NEAR: f64 = 5.0;
const NEAR_WIRE: f64 = 9.0;
/// How far from its point a channel of a PLC card is still meant, in millimetres.
const CHANNEL_MM: f64 = 7.0;
/// The same on its dot, where its wire ends too.
const DOT_MM: f64 = 2.0;
/// How large a frame is at least: a smaller one is a click that slipped.
const FRAME_LEAST: f32 = 6.0;
/// From the pointer to its list, so that what it is about stays in sight.
const ASIDE: f32 = 14.0;

/// What is under the pointer.
#[derive(Debug, Clone)]
struct Under {
    thing: Thing,
    /// Where on the page.
    at: Pt,
    name: String,
    words: String,
    reading: Option<String>,
    /// What a click does.
    click: Option<String>,
    /// What it does that to, where that is not the thing itself.
    works: Option<Thing>,
    /// A click will do something once the circuit runs.
    waits: bool,
    /// Its variable in the PLC the trial is joined to, or why it has none there.
    plc: Option<String>,
    /// The PLC works it, and a click does not.
    plc_works: bool,
    /// What the drawing does not say of it, and what follows.
    unknown: Vec<String>,
    /// The device it is, and whether nothing says what that does.
    device: Option<DeviceId>,
    is_grey: bool,
}

/// The list a right-click opened.
#[derive(Debug, Clone)]
struct Menu {
    at: Pos2,
    /// What it is about; of several the first.
    under: Under,
    /// All it is about, and of several their names.
    things: Vec<Thing>,
    /// The wires that are in the frame with them: they are for Watch.
    wires: Vec<Thing>,
    names: String,
    /// What can be done now, each with the things it is done to.
    offers: Vec<Vec<(Thing, Offer)>>,
    /// Those of a selector.
    positions: Option<Positions>,
    /// Whether the PLC works or reads it, where one is set up.
    plc: Option<Controlled>,
    /// Those of the things that a person can work, and whether all of them are on Operate.
    operate: (Vec<Thing>, bool),
    /// Whether all of them are on Watch.
    watch: bool,
    /// What can be put on the graph, and whether it is there.
    graph: Vec<(Vec<(Thing, Shown)>, bool)>,
    is_off: bool,
    /// The device whose kind can be given, and whether one is given already.
    give: Option<(DeviceId, bool)>,
    why: Option<Reason>,
    /// Why no step can be added for it now, and the blocks that fit it while the box with them is open.
    no_step: Option<String>,
    blocks: Option<Vec<Offered>>,
    /// The values it takes, the one being typed, and why it was refused.
    takes: Option<Span>,
    /// Why it cannot fail under its range, though it is of a signal.
    no_under: Option<&'static str>,
    typed: String,
    refused: Option<String>,
}

impl Menu {
    /// Whether it is about a single thing.
    fn is_one(&self) -> bool {
        self.things.len() == 1 && self.wires.is_empty()
    }

    /// All that can be watched.
    fn watched(&self) -> Vec<Thing> {
        self.things.iter().chain(&self.wires).copied().collect()
    }
}

/// Why something is off, in words, and where to look.
#[derive(Debug, Clone)]
struct Reason {
    says: String,
    open: Vec<Between>,
}

/// One thing that is open on the way.
#[derive(Debug, Clone)]
struct Between {
    name: String,
    place: Option<(PageId, Pt)>,
    /// It is a device that nothing is known of, and that a kind can be given to.
    give: Option<DeviceId>,
}

/// What the mouse does between frames.
#[derive(Debug, Default)]
pub(crate) struct Mouse {
    /// Where the pointer was when what is under it was read, with the count of what moved.
    read_at: Option<(Pos2, u64, u64)>,
    under: Option<Under>,
    /// Since when it is under the pointer, in seconds.
    since: f64,
    menu: Option<Menu>,
    /// Where a frame round several things began, while the button is down.
    frame: Option<Pos2>,
    pub(super) hands: Hands,
}

impl Mouse {
    /// Closes what is open. Whether there was something.
    pub(crate) fn close(&mut self) -> bool {
        self.frame.take().is_some() | self.menu.take().is_some()
    }

    /// Closes the box beside the list. Whether it was open.
    pub(super) fn close_box(&mut self) -> bool {
        self.menu.as_mut().is_some_and(|menu| menu.blocks.take().is_some())
    }

    /// The symbol under the pointer that a click works, or whose list is open.
    pub(crate) fn on_symbol(&self, picture: &Picture) -> Option<Box2> {
        // On a slider it is that which is worked, and not the symbol.
        if self.menu.as_ref().is_some_and(|m| !m.is_one()) || (self.menu.is_none() && self.hands.pointed.is_some()) {
            return None;
        }
        let of = self.menu.as_ref().map(|m| &m.under).or(self.under.as_ref().filter(|u| u.click.is_some()))?;
        let part = match of.thing {
            Thing::Part(part) => part,
            Thing::Output(..) | Thing::Input(..) | Thing::Wire(_) | Thing::Mains(_) => return None,
        };
        // Of a device drawn at several places, the one pointed at.
        let off = |b: &Box2| (of.at.x - of.at.x.clamp(b.lo.x, b.hi.x)).hypot(of.at.y - of.at.y.clamp(b.lo.y, b.hi.y));
        picture.symbols.iter().filter(|s| s.part == part).map(|s| s.at).min_by(|a, b| off(a).total_cmp(&off(b)))
    }
}

/// What a person chose in the list.
enum Chosen {
    Offer(Vec<(Thing, Offer)>),
    /// The value typed.
    Value(f64),
    /// Puts these on a list, or takes them off.
    Put(Vec<Thing>, List, bool),
    Graph(Vec<(Thing, Shown)>, bool),
    Why,
    /// The blocks for the thing, or no more.
    Blocks,
    GoTo(Option<(PageId, Pt)>),
    Give(DeviceId),
    /// **PLC control** of the channel, on or off.
    Control(bool),
    /// The variable of the channel.
    Match,
}

impl App {
    /// The mouse in this frame, over the page of the trial. `is_slider`: a press is for a slider, and does nothing else.
    pub(crate) fn simulation_mouse(&mut self, ui: &egui::Ui, page_rect: Option<Rect>, is_slider: bool) {
        let ctx = ui.ctx().clone();
        let (at, pressed, second) = ctx.input(|i| {
            let pressed = i.pointer.button_pressed(egui::PointerButton::Primary) && !is_slider;
            (i.pointer.interact_pos(), pressed, i.pointer.button_pressed(egui::PointerButton::Secondary))
        });
        let is_dragging = self.simulation.mouse.hands.is_dragging();
        let over = at.filter(|at| !is_dragging && page_rect.is_some_and(|r| r.contains(*at)) && self.over_shown_page(&ctx, *at));
        if over.is_some() && (pressed || second) {
            self.simulation.mouse.menu = None;
        }
        self.read_under(&ctx, over);
        if let Some(at) = over {
            if self.simulation.mouse.hands.pointed.is_some() {
                // It has a pointer of its own.
            } else if self.simulation.is_cutting {
                ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
            } else if self.simulation.mouse.under.as_ref().is_some_and(|u| u.click.is_some()) {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            } else {
                ctx.set_cursor_icon(egui::CursorIcon::Default);
            }
            if (pressed || second) && self.is_slot_open() {
                let thing = self.simulation.mouse.under.as_ref().map(|u| u.thing);
                self.fill_slot(thing);
            } else if pressed {
                let mouse = &mut self.simulation.mouse;
                if !self.simulation.is_cutting && mouse.under.as_ref().is_none_or(|u| u.click.is_none()) {
                    mouse.frame = Some(at);
                }
                self.simulation_click();
            } else if second {
                self.open_offers(at);
            }
        }
        self.frame_things(ui);
        self.show_tip(&ctx, over);
        self.show_offers(&ctx);
    }

    /// Draws the frame that is being drawn round things, and opens the list for what is in it once the button is up.
    fn frame_things(&mut self, ui: &egui::Ui) {
        let Some(from) = self.simulation.mouse.frame else { return };
        let (to, is_down) = ui.ctx().input(|i| (i.pointer.interact_pos(), i.pointer.primary_down()));
        let Some(to) = to else {
            self.simulation.mouse.frame = None;
            return;
        };
        let frame = Rect::from_two_pos(from, to);
        let is_one = frame.size().max_elem() >= FRAME_LEAST;
        if is_down {
            if is_one {
                let ink = ecad_widgets::color(ecad_widgets::SHELL.accent);
                let ground = ink.gamma_multiply(ecad_widgets::tokens::fade::SOFT);
                let edge = egui::Stroke::new(ecad_widgets::tokens::line::HAIRLINE_PX, ink);
                ui.painter().rect(frame, 0.0, ground, edge, egui::StrokeKind::Inside);
            }
            return;
        }
        self.simulation.mouse.frame = None;
        let (true, Some(page), Some(xf)) = (is_one, self.panel.active, self.cad.canvas.xf) else { return };
        let Some(picture) = self.circuit_picture(page) else { return };
        let is_in = |at: Pt| frame.contains(xf.to_screen(ecad_canvas::geom::Vec2::new(at.x, at.y)));
        let mut symbols = picture.symbols.clone();
        symbols.retain(|s| is_in(Pt::new((s.at.lo.x + s.at.hi.x) / 2.0, (s.at.lo.y + s.at.hi.y) / 2.0)));
        let all = things_of(&symbols);
        // What only joins its points, and a card beside its channels, have nothing to work or to watch.
        let things = self.circuit(|_, t| all.into_iter().filter(|x| t.control(*x).is_some() || t.answers(*x)).collect::<Vec<Thing>>());
        let things = things.unwrap_or_default();
        let mut wires: BTreeMap<WireId, bool> = BTreeMap::new();
        for line in &picture.conductors.lines {
            let is_whole = line.points.iter().all(|p| is_in(*p));
            line.wires.iter().for_each(|wire| *wires.entry(*wire).or_insert(true) &= is_whole);
        }
        let wires: Vec<Thing> = wires.into_iter().filter(|(_, is_whole)| *is_whole).map(|(wire, _)| Thing::Wire(wire)).collect();
        let Some(under) = things.first().or(wires.first()).and_then(|first| self.under(*first, Pt::new(0.0, 0.0), None)) else { return };
        self.open_list(under, things, wires, to);
    }

    /// Reads what is under the pointer, where that can have changed.
    fn read_under(&mut self, ctx: &egui::Context, over: Option<Pos2>) {
        let (Some(at), Some(page), Some(xf)) = (over, self.panel.active, self.cad.canvas.xf) else {
            (self.simulation.mouse.under, self.simulation.mouse.read_at) = (None, None);
            return;
        };
        let moved = self.simulation.now.moved.unwrap_or_default();
        let key = (at, moved.0, moved.1);
        if self.simulation.mouse.read_at == Some(key) {
            return;
        }
        let world = xf.to_world(at);
        let is_cutting = self.simulation.is_cutting;
        let on_slider = self.simulation.mouse.hands.pointed;
        let near = if is_cutting { NEAR_WIRE } else { NEAR } / xf.scale;
        let at_page = Pt::new(world.x, world.y);
        let at_rest = if self.simulation.is_on { None } else { self.page_at_rest(page) };
        // On the mark of the PLC link its channel is meant.
        let marks = self.simulation.scene.as_ref().filter(|scene| at_rest.is_none() && scene.page() == page).map(|scene| &scene.plc);
        let on_mark = marks.and_then(|marks| marks.iter().find(|mark| mark.at.holds(at_page, 0.0))).map(|mark| mark.thing);
        let thing = self.trial_mut(|p| {
            let picture = at_rest.as_ref().map_or_else(|| p.trial_picture(page), |(_, on)| Some(on.picture.clone()))?;
            // The point of a channel is the channel, though its wire ends there.
            let on_point = channel_at(&picture, at_page).or(on_mark).filter(|_| !is_cutting);
            let meant = |p: &mut Project| match &at_rest {
                Some((reading, on)) => p.drawn_thing_at(&reading.drawn, on, at_page, near),
                None => p.trial_thing_at(page, at_page, near),
            };
            on_slider.or(on_point).or_else(|| meant(p).map(|thing| by_its_point(&picture, thing, at_page)))
        });
        let thing = thing.flatten();
        let thing = thing.filter(|t| !is_cutting || matches!(t, Thing::Wire(_)));
        let works = thing.filter(|_| !is_cutting).and_then(|t| self.worked_beside(t, page));
        let mut under = thing.and_then(|t| self.under(t, at_page, works));
        if let Some(under) = under.as_mut().filter(|_| on_slider.is_some()) {
            under.click = Some(tr!("simulation.slider.drag").to_string());
        }
        let mouse = &mut self.simulation.mouse;
        if mouse.under.as_ref().map(|u| u.thing) != under.as_ref().map(|u| u.thing) {
            mouse.since = ctx.input(|i| i.time);
        }
        (mouse.read_at, mouse.under) = (Some(key), under);
    }

    /// Another part that the symbol of `thing` draws too and that a click works, where one on `thing` does nothing.
    fn worked_beside(&mut self, thing: Thing, page: PageId) -> Option<Thing> {
        let Thing::Part(part) = thing else { return None };
        let picture = self.circuit_picture(page)?;
        let reps: Vec<_> = picture.symbols.iter().filter(|s| s.part == part).map(|s| s.rep).collect();
        let others: Vec<Thing> = picture.symbols.iter().filter(|s| s.part != part && reps.contains(&s.rep)).map(|s| Thing::Part(s.part)).collect();
        if others.is_empty() {
            return None;
        }
        self.circuit(|_, t| {
            let is_worked = |x: &Thing| t.offers(*x).first().is_some_and(|o| o.on_click);
            others.into_iter().find(is_worked).filter(|_| !is_worked(&thing))
        })?
    }

    /// What is told of `thing` at `at`; a click is for `works` where that is another.
    fn under(&mut self, thing: Thing, at: Pt, works: Option<Thing>) -> Option<Under> {
        let (is_on, is_cutting) = (self.simulation.is_on, self.simulation.is_cutting);
        let plc = self.plc_says_of(thing);
        self.circuit(|p, t| {
            let offers = t.offers(works.unwrap_or(thing));
            let click = if is_cutting { offers.first() } else { offers.first().filter(|o| o.on_click) };
            // What the PLC works has nothing to be clicked.
            let click = click.filter(|_| !t.is_worked_by_plc(thing));
            let (click, waits) = if is_on { (click, false) } else { (None, click.is_some()) };
            let unknown = if let Thing::Part(part) = thing {
                let of = t.run().circuit().devices.get(part.0);
                of.map(|d| d.unknown.iter().map(|unknown| said(&unknown.sentence())).collect()).unwrap_or_default()
            } else {
                Vec::new()
            };
            let joins = |thing: Thing| {
                let Thing::Part(part) = thing else { return false };
                matches!(t.run().circuit().devices.get(part.0).and_then(|d| d.kind.as_ref()), Some(Kind::Passthrough))
            };
            let of = if let Thing::Part(part) = thing { t.run().circuit().devices.get(part.0) } else { None };
            let positions = p.trial_positions(t, works.unwrap_or(thing));
            let turned = |o: &Offer| positions.as_ref().and_then(|positions| words::turned_by(o, positions));
            let stands = positions.as_ref().filter(|_| is_on && works.is_none()).map(words::at_position);
            let is_grey = of.is_some_and(|d| d.kind.is_none());
            Under {
                thing,
                at,
                device: of.map(|d| d.id),
                is_grey,
                name: t.name(thing),
                words: p.trial_words(t, thing),
                reading: stands.or_else(|| t.reading(thing).filter(|_| is_on && !joins(thing)).map(|r| words::reading(&r))),
                click: click.map(|o| match works {
                    Some(works) => format!("{}  {}", t.name(works), turned(o).unwrap_or_else(|| words::offer(o, None))),
                    None => turned(o).unwrap_or_else(|| words::offer(o, t.takes(thing).as_ref())),
                }),
                works,
                waits,
                plc,
                plc_works: t.is_worked_by_plc(thing),
                unknown,
            }
        })
    }

    /// A click on what is under the pointer.
    fn simulation_click(&mut self) {
        let Some(thing) = self.simulation.mouse.under.as_ref().map(|u| u.works.unwrap_or(u.thing)) else { return };
        self.simulation.last = Some(thing);
        if self.simulation.is_on {
            self.click_simulated(thing);
        }
    }

    /// Does what a click on `thing` does: while wires are cut, that to a wire.
    pub(crate) fn click_simulated(&mut self, thing: Thing) {
        let is_cutting = self.simulation.is_cutting && matches!(thing, Thing::Wire(_));
        let first = self.trial(|_, t| t.offers(thing).first().copied()).flatten();
        if let Some(offer) = first.filter(|o| o.on_click || is_cutting) {
            self.do_offer(thing, offer, false);
        }
    }

    /// Does what an offer says; `tap`: something to hold is let go by itself.
    fn do_offer(&mut self, thing: Thing, offer: Offer, tap: bool) {
        match offer.let_go {
            Some(let_go) => self.simulate_hold(thing, offer.act, let_go, tap),
            None => self.simulate_act(offer.act),
        }
        self.read_simulation();
    }

    fn open_offers(&mut self, at: Pos2) {
        if let Some(under) = self.simulation.mouse.under.clone() {
            let thing = under.thing;
            self.open_list(under, vec![thing], Vec::new(), at);
        }
    }

    /// The list of `thing`, for a right-click on its row in a card.
    pub(crate) fn open_offers_of(&mut self, thing: Thing, at: Pos2) {
        let near = self.panel.active;
        let place = self.circuit(|p, t| p.trial_place(t, thing, near)).flatten().map_or(Pt::new(0.0, 0.0), |(_, at)| at);
        if let Some(under) = self.under(thing, place, None) {
            self.open_list(under, vec![thing], Vec::new(), at);
        }
    }

    /// Opens the list of `thing` at why it is off.
    pub(super) fn ask_why_off(&mut self, thing: Thing, at: Pos2) {
        self.open_offers_of(thing, at);
        let why = self.why_off(thing);
        if let Some(menu) = &mut self.simulation.mouse.menu {
            menu.why = why;
        }
    }

    /// Opens the list of `things`, and of `wires` that a frame has with them.
    fn open_list(&mut self, under: Under, things: Vec<Thing>, wires: Vec<Thing>, at: Pos2) {
        let thing = under.thing;
        let (is_on, is_one) = (self.simulation.is_on, things.len() == 1 && wires.is_empty());
        let read = self.circuit(|p, t| {
            let run = t.run();
            let has_no_supply = |thing| matches!(thing, Thing::Part(part) if run.why_off(part).is_some());
            let is_off = is_on && is_one && (has_no_supply(thing) || !run.wrong_pulses(thing).is_empty());
            let now = if let Thing::Input(part, channel) = thing { run.forced_to(part, channel) } else { run.set_to(thing) };
            let typed = now.or_else(|| run.value(thing)?.is).map(words::number).unwrap_or_default();
            let mut offers: Vec<Vec<(Thing, Offer)>> = Vec::new();
            for thing in things.iter().filter(|_| is_on) {
                // Of several, what is held or takes a value of its own is done to each by itself.
                let is_for_all = |o: &Offer| o.let_go.is_none() && !matches!(o.act, Act::Turn { .. } | Act::Set { .. } | Act::ForceValue { .. });
                for offer in t.offers(*thing).into_iter().filter(|o| is_one || is_for_all(o)) {
                    let same = offers.iter_mut().filter(|_| !is_one).find(|of| of.first().is_some_and(|(_, o)| o.to_string() == offer.to_string()));
                    match same {
                        Some(of) => of.push((*thing, offer)),
                        None => offers.push(vec![(*thing, offer)]),
                    }
                }
            }
            let takes = t.takes(thing).filter(|_| is_on && is_one);
            let wires = (!wires.is_empty()).then(|| tr!("workspace.rows.n_wires", n = wires.len()));
            let names = things.iter().map(|x| t.name(*x)).chain(wires).collect::<Vec<_>>().join(", ");
            let circuit = run.circuit();
            let is_source = takes.is_some() && !matches!(thing, Thing::Input(..));
            let no_under = (is_source && !circuit.has_side(thing, Side::Under)).then(|| tr!("simulation.offer.nothing_under"));
            (offers, is_off, (takes, no_under), typed, names, p.trial_positions(t, thing))
        });
        let Some((offers, is_off, (takes, no_under), typed, names, positions)) = read else { return };
        self.simulation.last = Some(thing);
        let of = under.device.filter(|device| is_one && self.can_give(*device));
        let kinds = if is_on { self.simulation.kinds.clone() } else { self.simulation_view().setup.kinds };
        let mut is_given = |device| self.drawn().is_some_and(|reading| reading.drawn.given_to(device, &kinds).is_some());
        // How one goes back is said there, also where a built-in symbol says the rest.
        let turns = positions.as_ref().is_some_and(|of| of.count > 2 || !of.springs.back().is_empty());
        let give = of.map(|device| (device, is_given(device))).filter(|(_, is_given)| under.is_grey || *is_given || turns);
        let (operate, watch, graph) = ((Vec::new(), false), false, Vec::new());
        let no_step = self.cannot_add();
        let plc = if is_one { self.plc_control_of(thing) } else { None };
        let menu = Menu {
            plc,
            at,
            under,
            things,
            wires,
            names,
            offers,
            positions,
            operate,
            watch,
            graph,
            is_off,
            give,
            no_step,
            blocks: None,
            why: None,
            takes,
            no_under,
            typed,
            refused: None,
        };
        self.simulation.mouse.menu = Some(menu);
        self.tick_menu();
    }

    /// Reads which lists the things of the open list are on.
    fn tick_menu(&mut self) {
        let Some((things, watched)) = self.simulation.mouse.menu.as_ref().map(|m| (m.things.clone(), m.watched())) else { return };
        let view = self.simulation_view();
        let read = self.circuit(|_, t| {
            let all_on = |of: &[Thing], list: List| !of.is_empty() && of.iter().all(|x| t.kept(*x).is_some_and(|k| view.of(list).contains(&k)));
            let worked: Vec<Thing> = things.iter().copied().filter(|x| t.control(*x).is_some()).collect();
            let is_drawn = |(x, shown): &(Thing, Shown)| t.kept(*x).is_some_and(|k| view.graph.contains(&GraphRow::new(k, *shown)));
            // Of one thing each measure, of several the first of each.
            let shown: Vec<Vec<(Thing, Shown)>> = match things.as_slice() {
                [one] => t.can_show(*one).into_iter().map(|shown| vec![(*one, shown)]).collect(),
                all => vec![all.iter().filter_map(|x| Some((*x, *t.can_show(*x).first()?))).collect()],
            };
            let graph = shown.into_iter().filter(|of| !of.is_empty()).map(|of| {
                let is_on = of.iter().all(is_drawn);
                (of, is_on)
            });
            let is_worked = all_on(&worked, List::Operate);
            ((worked, is_worked), all_on(&watched, List::Watch), graph.collect::<Vec<_>>())
        });
        if let (Some(menu), Some((operate, watch, graph))) = (&mut self.simulation.mouse.menu, read) {
            (menu.operate, menu.watch, menu.graph) = (operate, watch, graph);
        }
    }

    /// Why the device `thing` has no voltage, or which wrong test pulse keeps it or an input of it off.
    fn why_off(&mut self, thing: Thing) -> Option<Reason> {
        let near = self.panel.active;
        self.trial(|p, t| {
            let has_none = if let Thing::Part(part) = thing { t.run().why_off(part).map(|why| (part, why)) } else { None };
            let Some((part, why)) = has_none else {
                let wrong = t.run().wrong_pulses(thing).iter().map(|what| said(&what.sentence())).collect::<Vec<_>>().join("\n");
                return (!wrong.is_empty()).then_some(Reason { says: wrong, open: Vec::new() });
            };
            let (says, open) = match why {
                Why::NoSupply => (tr!("simulation.why.no_supply"), Vec::new()),
                Why::FeedOpen { open } => (tr!("simulation.why.feed_open"), open),
                Why::ReturnOpen { open } if open.is_empty() => (tr!("simulation.why.no_return"), open),
                Why::ReturnOpen { open } => (tr!("simulation.why.return_open"), open),
            };
            // Where no supply comes at all it is a breaker further up that says why.
            let further = t.run().first_breaker_off(part).filter(|_| open.is_empty());
            let says = if further.is_some() { tr!("simulation.why.breaker") } else { says };
            let with_words = |name: String, thing: Thing| {
                let words = p.trial_words(t, thing);
                if words.is_empty() { name } else { format!("{name}  {words}") }
            };
            let breaker = further.map(Thing::Part);
            let breaker = breaker.map(|b| Between { name: with_words(t.name(b), b), place: p.trial_place(t, b, near), give: None });
            let named = |o: Open| {
                let name = match o {
                    Open::Wire(wire) => tr!("simulation.why.cut", name = t.name(Thing::Wire(wire))),
                    Open::NotKnown(device) => tr!("simulation.why.not_known", name = t.name(Thing::Part(device))),
                    Open::Way { device, .. } => with_words(p.trial_open_name(o), Thing::Part(device)),
                };
                let part = if let Open::NotKnown(part) = o { Some(part) } else { None };
                let device = part.and_then(|part| t.run().circuit().devices.get(part.0)).map(|d| d.id);
                let give = device.filter(|device| !can_be(p.ledger.document(), *device).is_empty());
                Between { name, place: p.trial_open_place(o, near), give }
            };
            Some(Reason { says: says.to_string(), open: breaker.into_iter().chain(open.into_iter().map(named)).collect() })
        })
        .flatten()
    }

    /// The name of what is under the pointer, how it stands and what a click does.
    fn show_tip(&mut self, ctx: &egui::Context, over: Option<Pos2>) {
        let mouse = &self.simulation.mouse;
        let (Some(at), Some(under), None) = (over, &mouse.under, &mouse.menu) else { return };
        let rested = ctx.input(|i| i.time) - mouse.since;
        if rested < REST_S {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64((REST_S - rested).clamp(0.01, REST_S)));
            return;
        }
        let s = ecad_widgets::SHELL;
        // Under a slider and its value, which are what is looked at.
        let hands = &mouse.hands;
        let below = if hands.pointed.is_some() { (hands.under + space::S).max(at.y + space::XL) } else { at.y + space::XL };
        let tip_at = egui::pos2(at.x + space::XL, below);
        let line = |ui: &mut egui::Ui, text: &str, style, ink| {
            let font = ecad_widgets::fonts::font(ui.ctx(), style);
            ui.add(egui::Label::new(RichText::new(text).font(font).color(ecad_widgets::color(ink))).wrap());
        };
        egui::Area::new(egui::Id::unique(TIP)).order(egui::Order::Tooltip).fixed_pos(tip_at).constrain(true).interactable(false).show(ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_max_width(TIP_W);
                ui.spacing_mut().item_spacing.y = space::XXS;
                line(ui, &under.name, ui_type::BODY_EMPHASIS, s.text);
                if !under.words.is_empty() {
                    line(ui, &under.words, ui_type::SMALL, s.text_2);
                }
                if let Some(reading) = &under.reading {
                    line(ui, reading, ui_type::BODY, s.text);
                }
                if let Some(plc) = &under.plc {
                    line(ui, plc, ui_type::BODY, s.text);
                }
                for unknown in &under.unknown {
                    line(ui, unknown, ui_type::SMALL, s.warning);
                }
                if under.plc_works {
                    line(ui, tr!("simulation.plc_works"), ui_type::SMALL, s.text_2);
                } else if let Some(click) = &under.click {
                    let words = if hands.pointed.is_some() { click.clone() } else { tr!("simulation.tip.click", what = click.clone()) };
                    line(ui, &words, ui_type::BODY, s.accent_text);
                }
                if under.waits {
                    line(ui, tr!("simulation.tip.waits"), ui_type::BODY, s.text_2);
                }
                line(ui, tr!("simulation.tip.more"), ui_type::SMALL, s.text_3);
            });
        });
    }

    /// The list of a right-click, or why something is off.
    fn show_offers(&mut self, ctx: &egui::Context) {
        let Some(mut menu) = self.simulation.mouse.menu.clone() else { return };
        // It can begin and end while the list is open.
        menu.under.plc_works = self.trial(|_, t| t.is_worked_by_plc(menu.under.thing)).unwrap_or(false);
        let mut chosen = None;
        // Over the page alone, and beside a card where its row was clicked.
        let room = self.shell.slots.map_or(ctx.content_rect(), |slots| slots.clear()).union(Rect::from_center_size(menu.at, vec2(ASIDE, ASIDE)));
        let shown = egui::Area::new(egui::Id::unique(MENU))
            .order(egui::Order::Foreground)
            .fixed_pos(menu.at + vec2(ASIDE, -ASIDE))
            .constrain_to(room)
            .fade_in(false)
            .show(ctx, |ui| {
                let s = ecad_widgets::SHELL;
                egui::Frame::popup(ui.style()).fill(ecad_widgets::color(s.panel)).show(ui, |ui| {
                    ui.set_width(MENU_W);
                    ui.spacing_mut().item_spacing.y = space::XXS;
                    let is_one = menu.is_one();
                    if is_one {
                        prim::heading(ui, &menu.under.name);
                    } else {
                        prim::heading(ui, &tr!("simulation.n_things", n = menu.things.len() + menu.wires.len()));
                        prim::body(ui, &menu.names, true);
                    }
                    if is_one && !menu.under.words.is_empty() {
                        prim::body(ui, &menu.under.words, true);
                    }
                    ui.separator();
                    match &menu.why {
                        Some(why) => {
                            prim::body(ui, &why.says, false);
                            for Between { name, place, give } in &why.open {
                                let go = |ui: &mut egui::Ui| place.is_some() && link(ui, tr!("cables.manager.go_to")).clicked();
                                let Some(device) = give else {
                                    ui.horizontal(|ui| {
                                        ui.set_min_height(size::CONTROL);
                                        if go(ui) {
                                            chosen = Some(Chosen::GoTo(*place));
                                        }
                                        prim::body(ui, name, false);
                                    });
                                    continue;
                                };
                                // What is done about it stands under its name.
                                ui.add_space(space::S);
                                ui.add(egui::Label::new(name.as_str()).wrap());
                                ui.horizontal(|ui| {
                                    ui.set_min_height(size::CONTROL);
                                    ui.spacing_mut().item_spacing.x = space::L;
                                    if go(ui) {
                                        chosen = Some(Chosen::GoTo(*place));
                                    }
                                    if link(ui, tr!("simulation.kind.give")).clicked() {
                                        chosen = Some(Chosen::Give(*device));
                                    }
                                });
                            }
                        }
                        None => chosen = rows(ui, &mut menu),
                    }
                });
            });
        let beside = menu.blocks.as_ref().map(|offered| {
            let of = self.on_screen(menu.under.at, menu.at);
            self.show_box(ctx, (menu.under.thing, &menu.under.name), offered, shown.response.rect, of)
        });
        let is_in = |at: Pos2| shown.response.rect.contains(at) || beside.is_some_and(|(rect, _)| rect.contains(at));
        let out = ctx.input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten()).is_some_and(|at| !is_in(at))
            || beside.is_some_and(|(_, is_done)| is_done);
        // The press that opened it is on the page, beside it.
        if out && !ctx.input(|i| i.pointer.button_pressed(egui::PointerButton::Secondary)) {
            self.simulation.mouse.menu = None;
        }
        let thing = menu.under.thing;
        if let Some(open) = &mut self.simulation.mouse.menu {
            (open.typed, open.refused) = (menu.typed, menu.refused);
        }
        match chosen {
            Some(Chosen::Value(to)) => match self.try_act(set(thing, to)) {
                Ok(()) => {
                    self.simulation.mouse.menu = None;
                    self.read_simulation();
                }
                Err(why) => {
                    if let Some(menu) = &mut self.simulation.mouse.menu {
                        menu.refused = Some(words::not_done(&why));
                    }
                }
            },
            Some(Chosen::Offer(offers)) => {
                self.simulation.mouse.menu = None;
                for (thing, offer) in offers {
                    self.do_offer(thing, offer, true);
                }
            }
            // The list stays, so that the tick is seen and the next can be given.
            Some(Chosen::Put(things, list, is_on)) => {
                self.put_on_list(&things, list, is_on);
                self.tick_menu();
            }
            Some(Chosen::Graph(what, is_on)) => {
                self.put_on_graph(&what, is_on);
                self.tick_menu();
            }
            Some(Chosen::Blocks) => {
                let blocks = if menu.blocks.is_some() { None } else { Some(self.blocks_that_fit(thing)) };
                if let Some(menu) = &mut self.simulation.mouse.menu {
                    menu.blocks = blocks;
                }
            }
            Some(Chosen::Why) => {
                let why = self.why_off(thing);
                if let Some(menu) = &mut self.simulation.mouse.menu {
                    menu.why = why;
                }
            }
            Some(Chosen::GoTo(place)) => {
                self.simulation.mouse.menu = None;
                self.go_to_simulated(place);
            }
            Some(Chosen::Give(device)) => {
                self.simulation.mouse.menu = None;
                self.open_kind(device);
            }
            // The list stays, with what can be done to it now.
            Some(Chosen::Control(is_on)) => {
                if let Some(of) = &menu.plc {
                    self.control_by_plc(of, is_on);
                    if let Some(under) = self.under(thing, menu.under.at, None) {
                        self.open_list(under, vec![thing], Vec::new(), menu.at);
                    }
                }
            }
            Some(Chosen::Match) => {
                self.simulation.mouse.menu = None;
                if let Some(of) = &menu.plc {
                    self.match_controlled(of);
                }
            }
            None => {}
        }
    }
}

impl App {
    /// The symbol at `at` on the page as it is on the screen, else `or`.
    fn on_screen(&mut self, at: Pt, or: Pos2) -> Rect {
        let around = Rect::from_center_size(or, vec2(0.0, 0.0));
        let (Some(page), Some(xf)) = (self.panel.active, self.cad.canvas.xf) else { return around };
        let Some(picture) = self.circuit_picture(page) else { return around };
        let Some(symbol) = picture.symbols.iter().find(|s| s.at.holds(at, 0.0)) else { return around };
        let to = |p: Pt| xf.to_screen(ecad_canvas::geom::Vec2::new(p.x, p.y));
        Rect::from_two_pos(to(symbol.at.lo), to(symbol.at.hi)).union(around)
    }
}

/// The channel whose dot is at `at`.
fn channel_at(picture: &Picture, at: Pt) -> Option<Thing> {
    let mut all = picture.symbols.iter().flat_map(|s| own_channels(s).map(move |c| (s.part, c)));
    let (part, c) = all.find(|(_, c)| c.at.dist(at) <= DOT_MM)?;
    Some(if c.output { Thing::Output(part, c.number) } else { Thing::Input(part, c.number) })
}

/// A channel only near its own point: elsewhere on the card, the card.
fn by_its_point(picture: &Picture, thing: Thing, at: Pt) -> Thing {
    let (part, number, output) = match thing {
        Thing::Output(part, number) => (part, number, true),
        Thing::Input(part, number) => (part, number, false),
        Thing::Part(_) | Thing::Wire(_) | Thing::Mains(_) => return thing,
    };
    let symbols = picture.symbols.iter().filter(|s| s.part == part);
    let mut own = symbols.flat_map(own_channels).filter(|c| (c.number, c.output) == (number, output));
    if own.any(|c| c.at.dist(at) <= CHANNEL_MM) { thing } else { Thing::Part(part) }
}

/// The lists it can be on, then what can be done to it, what works it first and the faults after a rule.
fn rows(ui: &mut egui::Ui, menu: &mut Menu) -> Option<Chosen> {
    let mut chosen = lists(ui, menu);
    chosen = plc_rows(ui, menu).or(chosen);
    let is_plcs = menu.under.plc_works;
    let is_fault = |of: &Vec<(Thing, Offer)>| of.iter().any(|(_, o)| matches!(o.act, Act::Fail { .. } | Act::Cut(_) | Act::Lose(_)));
    let (faults, works): (Vec<_>, Vec<_>) = menu.offers.iter().cloned().partition(is_fault);
    let rule = |ui: &mut egui::Ui, wanted: bool| {
        if wanted {
            ui.separator();
        }
    };
    if menu.is_one() {
        rule(ui, true);
        let r = ui
            .add_enabled_ui(menu.no_step.is_none(), |ui| {
                prim::ListRow::new(tr!("simulation.step.add_to_script")).selected(menu.blocks.is_some()).show(ui)
            })
            .inner;
        if r.clicked() {
            chosen = Some(Chosen::Blocks);
        }
        if let Some(why) = &menu.no_step {
            prim::note(ui, why, prim::Tone::Neutral);
        }
    }
    // A device that lets nothing through is of no use until it has a kind: that comes before the rest.
    let give = menu.give.filter(|_| menu.under.is_grey);
    rule(ui, give.is_some());
    if let Some((device, _)) = give.filter(|_| row(ui, tr!("simulation.kind.give"))) {
        chosen = Some(Chosen::Give(device));
    }
    rule(ui, menu.is_off);
    if menu.is_off && row(ui, tr!("simulation.why_off")) {
        chosen = Some(Chosen::Why);
    }
    let takes = menu.takes.clone();
    for (group, field) in [(works, takes.as_ref()), (faults, None)] {
        let no_under = menu.no_under.filter(|_| field.is_none());
        rule(ui, !group.is_empty() || field.is_some() || no_under.is_some());
        if let Some(why) = no_under {
            ui.add_enabled_ui(false, |ui| prim::ListRow::new(tr!("simulation.offer.under")).show(ui)).inner.on_disabled_hover_text(why);
        }
        for offers in group {
            let turned = |o: &Offer| menu.positions.as_ref().and_then(|of| words::turned_by(o, of)).map(|words| crate::text::capital(&words));
            let words = offers.first().map(|(_, o)| turned(o).unwrap_or_else(|| words::offer(o, takes.as_ref()))).unwrap_or_default();
            // What was broken by hand is mended by hand.
            if is_plcs && !offers.iter().all(|(_, o)| matches!(o.act, Act::Mend(_))) {
                ui.add_enabled_ui(false, |ui| prim::ListRow::new(&words).show(ui)).inner.on_disabled_hover_text(tr!("simulation.plc_works"));
                continue;
            }
            if row(ui, &words) {
                chosen = Some(Chosen::Offer(offers));
            }
        }
        if let Some(takes) = field.filter(|_| !is_plcs) {
            chosen = value_field(ui, menu, takes).map(Chosen::Value).or(chosen);
        }
    }
    let change = menu.give.filter(|_| !menu.under.is_grey);
    rule(ui, change.is_some());
    if let Some((device, _)) = change.filter(|_| row(ui, tr!("simulation.kind.change"))) {
        chosen = Some(Chosen::Give(device));
    }
    chosen
}

/// **PLC control** with its tick, why that keeps the rest from being done, and **Match…**.
fn plc_rows(ui: &mut egui::Ui, menu: &Menu) -> Option<Chosen> {
    let of = menu.plc.as_ref()?;
    let mut chosen = None;
    ui.separator();
    let words = tr!("simulation.plc.control");
    let mut is_on = of.is_on;
    if Checkbox::new(&mut is_on, words).name(&format!("{words}: {}", menu.under.name)).show(ui).changed() {
        chosen = Some(Chosen::Control(is_on));
    }
    if menu.under.plc_works {
        ui.add(egui::Label::new(RichText::new(tr!("simulation.plc_works")).color(ecad_widgets::color(ecad_widgets::SHELL.text_2))).wrap());
    }
    if of.can_match && row(ui, tr!("simulation.plc.match")) {
        chosen = Some(Chosen::Match);
    }
    chosen
}

/// **Operate**, **Watch** and **Graph**, each with a tick while the thing is there; one that is not for it is grey and says why.
fn lists(ui: &mut egui::Ui, menu: &Menu) -> Option<Chosen> {
    let name = if menu.is_one() { &menu.under.name } else { &menu.names };
    let tick = |ui: &mut egui::Ui, words: &str, is_on: bool, why_not: Option<&str>| {
        let mut set = is_on;
        let spoken = format!("{words}: {name}");
        ui.add_enabled_ui(why_not.is_none(), |ui| {
            let r = Checkbox::new(&mut set, words).name(&spoken).show(ui);
            let is_changed = r.changed();
            if let Some(why) = why_not {
                r.on_disabled_hover_text(why);
            }
            is_changed.then_some(set)
        })
        .inner
    };
    let mut chosen = None;
    let (worked, is_worked) = &menu.operate;
    let not_worked = worked.is_empty().then(|| tr!("simulation.not_worked"));
    if let Some(on) = tick(ui, tr!("simulation.operate"), *is_worked, not_worked) {
        chosen = Some(Chosen::Put(worked.clone(), List::Operate, on));
    }
    if let Some(why) = not_worked {
        prim::note(ui, why, prim::Tone::Neutral);
    }
    if let Some(on) = tick(ui, tr!("simulation.watch"), menu.watch, None) {
        chosen = Some(Chosen::Put(menu.watched(), List::Watch, on));
    }
    if menu.graph.is_empty() {
        tick(ui, tr!("simulation.graph.title"), false, Some(tr!("simulation.graph.not_drawn")));
    }
    for (what, is_on) in &menu.graph {
        // A thing with one measure needs no word for it.
        let words = match what.as_slice() {
            [(_, shown)] if menu.graph.len() > 1 => tr!("simulation.graph.of", what = words::shown(*shown)),
            _ => tr!("simulation.graph.title").to_string(),
        };
        if let Some(on) = tick(ui, &words, *is_on, None) {
            chosen = Some(Chosen::Graph(what.clone(), on));
        }
    }
    chosen
}

/// **Set to…** or **Force to…** with a field. The value, once it was given.
fn value_field(ui: &mut egui::Ui, menu: &mut Menu, takes: &Span) -> Option<f64> {
    let is_input = matches!(menu.under.thing, Thing::Input(..));
    let words = if is_input { tr!("simulation.offer.force_field") } else { tr!("simulation.offer.set_field") };
    let unit = takes.unit.as_ref().map(|u| u.label().to_string()).unwrap_or_default();
    let mut given = false;
    ui.horizontal(|ui| {
        ui.add_space(space::M);
        ui.set_min_height(size::ROW_LIST);
        prim::body(ui, words, false);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            given = ui.add(Button::new(tr!("connectors.builder.ok")).small()).clicked();
            let field = TextEntry::new(&mut menu.typed, words).number(&unit).width(VALUE_W).invalid(menu.refused.as_deref()).show(ui);
            if field.changed() {
                menu.refused = None;
            }
            given |= field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        });
    });
    match &menu.refused {
        Some(why) => prim::note(ui, why, prim::Tone::Error),
        None => prim::note(ui, &takes.to_string(), prim::Tone::Neutral),
    };
    read_number(&menu.typed).filter(|_| given)
}

fn row(ui: &mut egui::Ui, text: &str) -> bool {
    prim::ListRow::new(text).show(ui).clicked()
}
