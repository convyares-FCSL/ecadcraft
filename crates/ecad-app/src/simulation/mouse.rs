//! The mouse over a circuit being tried: what is under it and what a click does, the click itself, pressing and holding, cutting a
//! wire, and the list a right-click opens with why something is off.

use ecad_electrical::circuits::simulation::model::{Kind, Thing};
use ecad_electrical::circuits::simulation::page::{Box2, Offer};
use ecad_electrical::circuits::simulation::record::Shown;
use ecad_electrical::circuits::simulation::run::{Act, Open, Why};
use ecad_electrical::circuits::simulation::setup::kinds::can_be;
use ecad_electrical::circuits::simulation::signals::Span;
use ecad_engine::simulation::Picture;
use ecad_engine::simulation::graph::GraphRow;
use ecad_model::{DeviceId, PageId, Pt};
use ecad_text_macros::tr;
use ecad_widgets::control::{TextEntry, link};
use ecad_widgets::prim::{self, Button};
use ecad_widgets::tokens::{size, space, ui_type};
use eframe::egui::{self, Pos2, Rect, RichText, vec2};

use super::lists::List;
use super::paint::own_channels;
use super::panel::{read_number, set};
use super::words;
use crate::shell::app::App;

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
    /// A right-click offers something.
    has_more: bool,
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
    under: Under,
    offers: Vec<Offer>,
    can_operate: bool,
    can_watch: bool,
    /// What of it can be put on the graph and is not there.
    graph: Vec<Shown>,
    is_off: bool,
    /// The device whose kind can be given, and whether one is given already.
    give: Option<(DeviceId, bool)>,
    why: Option<Reason>,
    /// The values it takes, the one being typed, and why it was refused.
    takes: Option<Span>,
    typed: String,
    refused: Option<String>,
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
}

impl Mouse {
    /// Closes what is open. Whether there was something.
    pub(crate) fn close(&mut self) -> bool {
        self.menu.take().is_some()
    }

    /// The symbol under the pointer that a click works, or whose list is open.
    pub(crate) fn on_symbol(&self, picture: &Picture) -> Option<Box2> {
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
    Offer(Offer),
    /// The value typed.
    Value(f64),
    Add(List),
    Graph(Shown),
    Why,
    GoTo(Option<(PageId, Pt)>),
    Give(DeviceId),
}

impl App {
    /// The mouse in this frame, over the page of the trial.
    pub(crate) fn simulation_mouse(&mut self, ui: &egui::Ui, page_rect: Option<Rect>) {
        let ctx = ui.ctx().clone();
        let (at, pressed, second) = ctx.input(|i| {
            let pressed = i.pointer.button_pressed(egui::PointerButton::Primary);
            (i.pointer.interact_pos(), pressed, i.pointer.button_pressed(egui::PointerButton::Secondary))
        });
        let over = at.filter(|at| page_rect.is_some_and(|r| r.contains(*at)) && self.over_shown_page(&ctx, *at));
        if over.is_some() && (pressed || second) {
            self.simulation.mouse.menu = None;
        }
        self.read_under(&ctx, over);
        if let Some(at) = over {
            if self.simulation.is_cutting {
                ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
            } else if self.simulation.mouse.under.as_ref().is_some_and(|u| u.click.is_some()) {
                ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
            } else {
                ctx.set_cursor_icon(egui::CursorIcon::Default);
            }
            if pressed {
                self.simulation_click();
            } else if second {
                self.open_offers(at);
            }
        }
        self.show_tip(&ctx, over);
        self.show_offers(&ctx);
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
        let near = if is_cutting { NEAR_WIRE } else { NEAR } / xf.scale;
        let at_page = Pt::new(world.x, world.y);
        let thing = self.trial_mut(|p| {
            let picture = p.trial_picture(page)?;
            // The point of a channel is the channel, though its wire ends there.
            let on_point = channel_at(&picture, at_page).filter(|_| !is_cutting);
            on_point.or_else(|| p.trial_thing_at(page, at_page, near).map(|thing| by_its_point(&picture, thing, at_page)))
        });
        let thing = thing.flatten();
        let thing = thing.filter(|t| !is_cutting || matches!(t, Thing::Wire(_)));
        let under = thing.and_then(|t| self.under(t, at_page));
        let mouse = &mut self.simulation.mouse;
        if mouse.under.as_ref().map(|u| u.thing) != under.as_ref().map(|u| u.thing) {
            mouse.since = ctx.input(|i| i.time);
        }
        (mouse.read_at, mouse.under) = (Some(key), under);
    }

    fn under(&mut self, thing: Thing, at: Pt) -> Option<Under> {
        let is_cutting = self.simulation.is_cutting;
        self.trial(|p, t| {
            let offers = t.offers(thing);
            let click = if is_cutting { offers.first() } else { offers.first().filter(|o| o.on_click) };
            let unknown = if let Thing::Part(part) = thing {
                let of = t.run().circuit().devices.get(part.0);
                of.map(|d| d.unknown.iter().map(ToString::to_string).collect()).unwrap_or_default()
            } else {
                Vec::new()
            };
            let joins = |thing: Thing| {
                let Thing::Part(part) = thing else { return false };
                matches!(t.run().circuit().devices.get(part.0).and_then(|d| d.kind.as_ref()), Some(Kind::Passthrough))
            };
            let of = if let Thing::Part(part) = thing { t.run().circuit().devices.get(part.0) } else { None };
            let is_grey = of.is_some_and(|d| d.kind.is_none());
            Under {
                thing,
                at,
                device: of.map(|d| d.id),
                is_grey,
                name: t.name(thing),
                words: p.trial_words(thing),
                reading: t.reading(thing).filter(|_| !joins(thing)).map(|r| words::reading(&r)),
                click: click.map(|o| words::offer(o, t.takes(thing).as_ref())),
                has_more: offers.len() > usize::from(click.is_some()) || t.answers(thing) || is_grey,
                unknown,
            }
        })
    }

    /// A click on what is under the pointer.
    fn simulation_click(&mut self) {
        let Some(thing) = self.simulation.mouse.under.as_ref().map(|u| u.thing) else { return };
        self.simulation.last = Some(thing);
        self.click_simulated(thing);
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
            self.open_list(under, at);
        }
    }

    /// The list of `thing`, for a right-click on its row in the panel.
    pub(crate) fn open_offers_of(&mut self, thing: Thing, at: Pos2) {
        let near = self.panel.active;
        let place = self.trial(|p, _| p.trial_place(thing, near)).flatten().map_or(Pt::new(0.0, 0.0), |(_, at)| at);
        if let Some(under) = self.under(thing, place) {
            self.open_list(under, at);
        }
    }

    fn open_list(&mut self, under: Under, at: Pos2) {
        let thing = under.thing;
        let view = self.simulation_view();
        let read = self.trial(|_, t| {
            let kept = t.kept(thing);
            let is_free = |list: List| match (view.own(list), &kept) {
                (Some(own), Some(kept)) => !own.contains(kept),
                (None, Some(_)) => true,
                (_, None) => false,
            };
            let is_off = if let Thing::Part(part) = thing { t.run().why_off(part).is_some() } else { false };
            let run = t.run();
            let now = if let Thing::Input(part, channel) = thing { run.forced_to(part, channel) } else { run.set_to(thing) };
            let typed = now.or_else(|| run.value(thing)?.is).map(words::number).unwrap_or_default();
            let is_new = |shown: &Shown| kept.as_ref().is_some_and(|kept| !view.graph.contains(&GraphRow::new(kept.clone(), *shown)));
            let graph: Vec<Shown> = t.can_show(thing).into_iter().filter(is_new).collect();
            let lists = [t.control(thing).is_some() && is_free(List::Operate), is_free(List::Watch)];
            (t.offers(thing), lists, graph, is_off, t.takes(thing), typed)
        });
        let Some((offers, [can_operate, can_watch], graph, is_off, takes, typed)) = read else { return };
        self.simulation.last = Some(thing);
        let on_list = |list: List| view.own(list).is_none() && self.simulation.lists.of(list).iter().any(|r| r.thing == thing);
        let (can_operate, can_watch) = (can_operate && !on_list(List::Operate), can_watch && !on_list(List::Watch));
        let of = under.device.filter(|device| self.can_give(*device));
        let kinds = self.simulation.kinds.clone();
        let mut is_given = |device| self.drawn().is_some_and(|reading| reading.drawn.given_to(device, &kinds).is_some());
        let give = of.map(|device| (device, is_given(device))).filter(|(_, is_given)| under.is_grey || *is_given);
        let menu = Menu { at, under, offers, can_operate, can_watch, graph, is_off, give, why: None, takes, typed, refused: None };
        self.simulation.mouse.menu = Some(menu);
    }

    /// Puts `thing` on a list, which is a person's own from then on.
    pub(crate) fn add_to_list(&mut self, thing: Thing, list: List) {
        let Some(kept) = self.trial(|_, t| t.kept(thing)).flatten() else { return };
        let shown: Vec<_> = self.simulation.lists.of(list).iter().map(|r| r.kept.clone()).collect();
        self.keep_simulation_view(|v| {
            let own = v.own_mut(list).get_or_insert(shown);
            if !own.contains(&kept) {
                own.push(kept);
            }
        });
        self.read_simulation();
    }

    /// Why the device `thing` has no voltage.
    fn why_off(&mut self, thing: Thing) -> Option<Reason> {
        let near = self.panel.active;
        let Thing::Part(part) = thing else { return None };
        self.trial(|p, t| {
            let (says, open) = match t.run().why_off(part)? {
                Why::NoSupply => (tr!("simulation.why.no_supply"), Vec::new()),
                Why::FeedOpen { open } => (tr!("simulation.why.feed_open"), open),
                Why::ReturnOpen { open } if open.is_empty() => (tr!("simulation.why.no_return"), open),
                Why::ReturnOpen { open } => (tr!("simulation.why.return_open"), open),
            };
            let named = |o: Open| {
                let name = match o {
                    Open::Wire(wire) => tr!("simulation.why.cut", name = t.name(Thing::Wire(wire))),
                    Open::NotKnown(device) => tr!("simulation.why.not_known", name = t.name(Thing::Part(device))),
                    Open::Way { device, .. } => {
                        let thing = Thing::Part(device);
                        let words = p.trial_words(thing);
                        let name = p.trial_open_name(o);
                        if words.is_empty() { name } else { format!("{name}  {words}") }
                    }
                };
                let part = if let Open::NotKnown(part) = o { Some(part) } else { None };
                let device = part.and_then(|part| t.run().circuit().devices.get(part.0)).map(|d| d.id);
                let give = device.filter(|device| !can_be(p.ledger.document(), *device).is_empty());
                Between { name, place: p.trial_open_place(o, near), give }
            };
            Some(Reason { says: says.to_string(), open: open.into_iter().map(named).collect() })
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
        let line = |ui: &mut egui::Ui, text: &str, style, ink| {
            let font = ecad_widgets::fonts::font(ui.ctx(), style);
            ui.add(egui::Label::new(RichText::new(text).font(font).color(ecad_widgets::color(ink))).wrap());
        };
        egui::Area::new(egui::Id::unique(TIP))
            .order(egui::Order::Tooltip)
            .fixed_pos(at + vec2(space::XL, space::XL))
            .constrain(true)
            .interactable(false)
            .show(ctx, |ui| {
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
                    for unknown in &under.unknown {
                        line(ui, unknown, ui_type::SMALL, s.warning);
                    }
                    if let Some(click) = &under.click {
                        line(ui, &tr!("simulation.tip.click", what = click.clone()), ui_type::BODY, s.accent_text);
                    }
                    if under.has_more {
                        line(ui, tr!("simulation.tip.more"), ui_type::SMALL, s.text_3);
                    }
                });
            });
    }

    /// The list of a right-click, or why something is off.
    fn show_offers(&mut self, ctx: &egui::Context) {
        let Some(mut menu) = self.simulation.mouse.menu.clone() else { return };
        let mut chosen = None;
        let shown = egui::Area::new(egui::Id::unique(MENU))
            .order(egui::Order::Foreground)
            .fixed_pos(menu.at + vec2(ASIDE, -ASIDE))
            .constrain(true)
            .show(ctx, |ui| {
                let s = ecad_widgets::SHELL;
                egui::Frame::popup(ui.style()).fill(ecad_widgets::color(s.panel)).show(ui, |ui| {
                    ui.set_width(MENU_W);
                    ui.spacing_mut().item_spacing.y = space::XXS;
                    prim::heading(ui, &menu.under.name);
                    if !menu.under.words.is_empty() {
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
        let out =
            ctx.input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten()).is_some_and(|at| !shown.response.rect.contains(at));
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
                        menu.refused = Some(why.to_string());
                    }
                }
            },
            Some(Chosen::Offer(offer)) => {
                self.simulation.mouse.menu = None;
                self.do_offer(thing, offer, true);
            }
            Some(Chosen::Add(list)) => {
                self.simulation.mouse.menu = None;
                self.add_to_list(thing, list);
            }
            Some(Chosen::Graph(shown)) => {
                self.simulation.mouse.menu = None;
                self.add_to_graph(thing, shown);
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
            None => {}
        }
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

/// The offers, what works the thing first and the faults after a rule, then the lists and the question.
fn rows(ui: &mut egui::Ui, menu: &mut Menu) -> Option<Chosen> {
    let mut chosen = None;
    let is_fault = |o: &Offer| matches!(o.act, Act::Fail { .. } | Act::Cut(_) | Act::Lose(_));
    let (works, faults): (Vec<Offer>, Vec<Offer>) = menu.offers.iter().partition(|o| !is_fault(o));
    let lists = [(menu.can_operate, List::Operate, tr!("simulation.add_operate")), (menu.can_watch, List::Watch, tr!("simulation.add_watch"))];
    let mut is_first = true;
    let mut rule = |ui: &mut egui::Ui, wanted: bool| {
        if wanted && !std::mem::take(&mut is_first) {
            ui.separator();
        }
    };
    // A device that lets nothing through is of no use until it has a kind: that comes first.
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
        rule(ui, !group.is_empty() || field.is_some());
        for offer in group {
            if row(ui, &words::offer(&offer, takes.as_ref())) {
                chosen = Some(Chosen::Offer(offer));
            }
        }
        if let Some(takes) = field {
            chosen = value_field(ui, menu, takes).map(Chosen::Value).or(chosen);
        }
    }
    rule(ui, lists.iter().any(|(can, ..)| *can) || !menu.graph.is_empty());
    for (_, list, words) in lists.into_iter().filter(|(can, ..)| *can) {
        if row(ui, words) {
            chosen = Some(Chosen::Add(list));
        }
    }
    for shown in &menu.graph {
        // A thing with one measure needs no word for it.
        let words = if menu.graph.len() == 1 {
            tr!("simulation.graph.add").to_string()
        } else {
            tr!("simulation.graph.add_what", what = words::shown(*shown))
        };
        if row(ui, &words) {
            chosen = Some(Chosen::Graph(*shown));
        }
    }
    let change = menu.give.filter(|_| !menu.under.is_grey);
    rule(ui, change.is_some());
    if let Some((device, _)) = change.filter(|_| row(ui, tr!("simulation.kind.change"))) {
        chosen = Some(Chosen::Give(device));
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
