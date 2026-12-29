//! Adding a step to the test that is open: the blocks under **Add step**, those that fit one device beside the list of its right-click, and the
//! device a step still waits for, typed or clicked on the page.
//!
//! # Semantics
//! - A block that is picked under **Add step** has nothing it is about: its step waits for that ([`Slot`]). While it does a click on the page
//!   gives it the device and works nothing, and Escape ends it. The step stays as it is then.
//! - One picked for a device is whole at once.
//! - A new step lands as [`step_list::lands`] has it. The card opens for it.
//! - The card has at most [`MOST`] steps. A test with more is changed in Manage, where every block stands beside the steps ([`App::blocks_beside`]) and
//!   a device is found by its tag alone.

use std::collections::BTreeSet;

use ecad_electrical::circuits::simulation::model::Thing;
use ecad_electrical::circuits::simulation::script::{Block, Script, Step};
use ecad_engine::simulation::Trial;
use ecad_text_macros::tr;
use ecad_widgets::control::{TextEntry, link};
use ecad_widgets::pick::{PickItem, PickList};
use ecad_widgets::prim::{self, IconButton};
use ecad_widgets::tokens::{Icon, line, radius, size, space};
use eframe::egui::{self, Align2, Pos2, Rect, vec2};

use super::blocks::{self, Offered};
use super::step_list::{self, Slot};
use crate::shell::app::App;
use crate::shell::cards::Card;
use crate::text::said;

/// The most steps the card has.
pub(super) const MOST: usize = 15;
/// The stable ids of the blocks to add one from and of the box beside a list.
const PICKER: &str = "ecad.simulation.add_step";
const BOX: &str = "ecad.simulation.add_to_script";
const FIND: &str = "ecad.simulation.add_step.find";
/// Their widths, and the least height of the page they need.
const PICKER_W: f32 = 330.0;
pub(super) const BOX_W: f32 = 236.0;
const EDGE: f32 = space::M;

/// The blocks to add a step from, while they are open.
#[derive(Debug)]
pub(super) struct Picker {
    /// Where a corner of it stands, and which.
    at: Pos2,
    corner: Align2,
    /// The device they are for.
    name: Option<String>,
    offered: Vec<Offered>,
    find: String,
    is_new: bool,
}

/// The blocks that stand beside the steps in Manage.
#[derive(Debug)]
pub(super) struct Beside {
    offered: Vec<Offered>,
    find: String,
    pub(super) is_closed: bool,
    /// A person asked for them just now: the field has the keys.
    pub(super) is_asked: bool,
}

impl Default for Beside {
    fn default() -> Beside {
        Beside { offered: Offered::all(), find: String::new(), is_closed: false, is_asked: false }
    }
}

/// The field that finds a block, and those `offered` that it finds. The step of the one that was picked. `is_new`: the field gets the keys.
fn finder(ui: &mut egui::Ui, offered: &[Offered], find: &mut String, is_new: bool) -> Option<Step> {
    let words = tr!("simulation.block.find");
    let field = TextEntry::new(find, words).placeholder(words).author_id(FIND).show(ui);
    if is_new {
        field.request_focus();
    }
    let clicked = blocks::groups(ui, offered, find).and_then(|i| offered.get(i));
    // Enter takes the first that is found.
    let is_entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !find.trim().is_empty();
    let found = || offered.iter().find(|o| is_entered && o.step.is_ok() && blocks::is_meant(o.block, find));
    clicked.or_else(found)?.step.clone().ok()
}

/// What a picker did in this frame.
#[derive(Default)]
struct Did {
    picked: Option<Step>,
    all: bool,
    close: bool,
    is_outside: bool,
}

/// A box of blocks over everything, with a corner at `at`.
fn floating(ctx: &egui::Context, id: &str, at: Pos2, corner: Align2, width: f32, body: impl FnOnce(&mut egui::Ui)) -> Rect {
    let s = ecad_widgets::SHELL;
    let area = egui::Area::new(egui::Id::unique(id)).order(egui::Order::Foreground).pivot(corner).fixed_pos(at).constrain(true).fade_in(false);
    let frame = egui::Frame::new()
        .fill(ecad_widgets::color(s.panel))
        .stroke(egui::Stroke::new(line::HAIRLINE_PX, ecad_widgets::color(s.line_strong)))
        .corner_radius(ecad_widgets::style::corner(radius::POPOVER))
        .shadow(ecad_widgets::style::shadow())
        .inner_margin(egui::Margin::same(EDGE as i8));
    let shown = area.show(ctx, |ui| {
        frame.show(ui, |ui| {
            ui.set_width(width);
            body(ui);
        })
    });
    shown.response.rect
}

impl App {
    /// Why a step cannot be added now, from the card or the page or in Manage, which has no bound.
    pub(super) fn cannot_add(&self) -> Option<String> {
        let editor = &self.simulation.script;
        let count = if self.manage_shown() { 0 } else { editor.script().steps.len() };
        if editor.at.is_some() {
            Some(tr!("simulation.script.is_running").to_string())
        } else if editor.is_changed {
            Some(tr!("simulation.script.text_first").to_string())
        } else if count > MOST {
            Some(tr!("simulation.step.large", most = MOST))
        } else {
            (count == MOST).then(|| tr!("simulation.step.full", most = MOST))
        }
    }

    /// Opens every block beside the card, whose button to add a step is at `button`.
    pub(super) fn open_blocks(&mut self, button: Rect, ctx: &egui::Context) {
        let card = self.shell.slots.map_or(button, |slots| slots.card_heads[Card::Script.index()]);
        let is_right = card.center().x > ctx.content_rect().center().x;
        let (x, corner) = if is_right { (card.left() - space::M, Align2::RIGHT_BOTTOM) } else { (card.right() + space::M, Align2::LEFT_BOTTOM) };
        let at = egui::pos2(x, button.bottom());
        self.simulation.script.slot = None;
        self.simulation.script.picker = Some(Picker { at, corner, name: None, offered: Offered::all(), find: String::new(), is_new: true });
    }

    /// Every block for `thing`, those too that do not fit it.
    fn blocks_of(&mut self, thing: Thing) -> Vec<Offered> {
        let of = |t: &Trial| t.blocks_for(thing).into_iter().map(|(block, step)| Offered { block, step }).collect();
        self.circuit(|_, t| of(t)).unwrap_or_default()
    }

    /// The blocks that fit `thing`.
    pub(super) fn blocks_that_fit(&mut self, thing: Thing) -> Vec<Offered> {
        let mut all = self.blocks_of(thing);
        all.retain(|offer| offer.step.is_ok());
        all
    }

    /// Where a new step lands.
    fn lands_words(&self) -> String {
        let editor = &self.simulation.script;
        let last = editor.list.picked.last().filter(|i| **i < editor.script().steps.len());
        last.map_or_else(|| tr!("simulation.step.lands_last").to_string(), |i| tr!("simulation.step.lands_after", n = i + 1))
    }

    /// Every block, in Manage beside the steps, until a person closes them.
    pub(super) fn blocks_beside(&mut self, ui: &mut egui::Ui) {
        let mut beside = std::mem::take(&mut self.simulation.manage.tests.blocks);
        ui.horizontal(|ui| {
            ui.set_min_height(size::CONTROL);
            prim::heading(ui, tr!("simulation.step.add_one"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                beside.is_closed |= ui.add(IconButton::new(Icon::Close, tr!("simulation.step.close_blocks"))).clicked();
            });
        });
        let why = self.cannot_add();
        if let Some(why) = &why {
            prim::note(ui, why, prim::Tone::Neutral);
        }
        let mut picked = None;
        let place = self.lands_words();
        let room = ui.available_rect_before_wrap();
        crate::inspector::in_scroll(ui, room, "ecad.simulation.blocks_beside", |ui| {
            ui.set_width(ui.available_width() - space::S);
            ui.spacing_mut().item_spacing.y = space::XXS;
            ui.add_enabled_ui(why.is_none(), |ui| picked = finder(ui, &beside.offered, &mut beside.find, std::mem::take(&mut beside.is_asked)));
            ui.add_space(space::S);
            prim::body(ui, &place, true);
        });
        self.simulation.manage.tests.blocks = beside;
        if let Some(step) = picked {
            self.add_step(step);
        }
    }

    /// Draws the blocks to add a step from.
    pub(super) fn show_blocks(&mut self, ctx: &egui::Context) {
        let Some(mut picker) = self.simulation.script.picker.take() else { return };
        let mut did = Did::default();
        let place = self.lands_words();
        let rect = floating(ctx, PICKER, picker.at, picker.corner, PICKER_W, |ui| {
            ui.spacing_mut().item_spacing.y = space::XXS;
            if let Some(name) = &picker.name {
                prim::heading(ui, &tr!("simulation.step.step_for", name = name.clone()));
            }
            did.picked = finder(ui, &picker.offered, &mut picker.find, std::mem::take(&mut picker.is_new));
            ui.separator();
            ui.horizontal(|ui| {
                prim::body(ui, &place, true);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    did.close |= ui.add(IconButton::new(Icon::Close, tr!("simulation.step.close_blocks"))).clicked();
                });
            });
        });
        let pressed = ctx.input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten());
        did.is_outside = pressed.is_some_and(|at| !rect.contains(at));
        did.close |= crate::shell::keys::escape_pressed(ctx);
        match did.picked {
            Some(step) => self.add_step(step),
            // One that was opened just now has the press that opened it beside it.
            None if did.close || did.is_outside => {}
            None => self.simulation.script.picker = Some(picker),
        }
    }

    /// The box beside the open list of `thing`: the blocks that fit it. `menu`: where that list is, `of`: where the device is on the screen. Where
    /// the box stands, and whether the list is to close.
    pub(super) fn show_box(&mut self, ctx: &egui::Context, (thing, name): (Thing, &str), offered: &[Offered], menu: Rect, of: Rect) -> (Rect, bool) {
        let room = self.shell.slots.map_or(ctx.content_rect(), |slots| slots.clear()).union(menu);
        let whole = BOX_W + 2.0 * EDGE;
        let id = egui::Id::unique(BOX);
        let high = ctx.data(|d| d.get_temp::<f32>(id)).unwrap_or(menu.height());
        let top = menu.top().min(room.bottom() - high).max(room.top());
        let (at, corner) = if menu.right() + space::S + whole <= room.right() {
            (egui::pos2(menu.right() + space::S, top), Align2::LEFT_TOP)
        } else if of.left().min(menu.left()) - space::S - whole >= room.left() {
            (egui::pos2(of.left().min(menu.left()) - space::S, top), Align2::RIGHT_TOP)
        } else if menu.bottom() + space::S + high <= room.bottom() {
            (egui::pos2(menu.left(), menu.bottom() + space::S), Align2::LEFT_TOP)
        } else {
            (egui::pos2(menu.left(), menu.top() - space::S), Align2::LEFT_BOTTOM)
        };
        let mut did = Did::default();
        let rect = floating(ctx, BOX, at, corner, BOX_W, |ui| {
            ui.spacing_mut().item_spacing.y = space::XXS;
            prim::heading(ui, &tr!("simulation.step.step_for", name = name.to_string()));
            if let Some(offer) = blocks::groups(ui, offered, "").and_then(|i| offered.get(i)) {
                did.picked = offer.step.clone().ok();
            }
            ui.add_space(space::XS);
            ui.separator();
            did.all = link(ui, tr!("simulation.step.all_blocks")).clicked();
        });
        ctx.data_mut(|d| d.insert_temp(id, rect.height()));
        if let Some(step) = did.picked {
            self.add_step(step);
            return (rect, true);
        }
        if did.all {
            let offered = self.blocks_of(thing);
            let at = rect.left_top();
            let picker = Picker { at, corner: Align2::LEFT_TOP, name: Some(name.to_string()), offered, find: String::new(), is_new: true };
            self.simulation.script.picker = Some(picker);
        }
        (rect, did.all)
    }

    /// Adds `step` to the test that is open, after what is picked. One with nothing it is about waits for that.
    pub(super) fn add_step(&mut self, step: Step) {
        if self.cannot_add().is_some() {
            return;
        }
        let mut script = self.simulation.script.script().clone();
        let at = step_list::lands(&script.steps, &self.simulation.script.list.picked, &step);
        let is_open = step.what().is_some_and(|what| what.is_none());
        script.steps.insert(at, step.into());
        self.set_script(script);
        let list = &mut self.simulation.script.list;
        (list.picked, list.fresh) = (BTreeSet::from([at]), Some(at));
        self.simulation.script.tab = super::script::Tab::Steps;
        if self.manage_shown() {
            self.simulation.manage.tests.show_steps();
        } else {
            self.set_card_on(Card::Script, true);
            self.shell.state.card_open.open[Card::Script.index()] = true;
        }
        if is_open {
            self.open_slot(at);
        }
    }

    /// Has the step at `place` wait for what it is about.
    pub(super) fn open_slot(&mut self, place: usize) {
        let Some(step) = self.simulation.script.script().steps.get(place).map(|noted| noted.step.clone()) else { return };
        let block = Block::of(&step);
        let group = |thing: Thing| match thing {
            Thing::Part(_) => (0, tr!("devices.panel.devices")),
            Thing::Output(..) | Thing::Input(..) => (1, tr!("simulation.names.channels")),
            Thing::Mains(_) => (2, tr!("simulation.names.mains")),
            Thing::Wire(_) => (3, tr!("devices.renumber_dialog.wires")),
        };
        let items = self.circuit(|p, t| {
            let fits = |thing: &Thing| t.give(&block.step(), *thing).err();
            let mut out: Vec<((usize, bool), PickItem)> = Vec::new();
            for thing in t.things() {
                let why = fits(&thing);
                // Of what does not fit only the devices are shown: a person looks for those, and asks why not.
                if why.is_some() && !matches!(thing, Thing::Part(_)) {
                    continue;
                }
                let (name, words) = (t.name(thing), p.trial_words(t, thing));
                let (at, title) = group(thing);
                let off = why.map(|why| said(&why.sentence()));
                let title = if off.is_some() { tr!("simulation.step.do_not_fit") } else { title };
                let text = if words.is_empty() { name.clone() } else { format!("{name}  {words}") };
                out.push(((at, off.is_some()), PickItem { group: title.to_string(), text, value: name, swatch: None, off }));
            }
            out
        });
        let Some(mut items) = items else { return };
        // What fits first, and each group together.
        items.sort_by_key(|((group, is_off), _)| (*is_off, *group));
        let list = PickList {
            items: items.into_iter().map(|(_, item)| item).collect(),
            find: if self.manage_shown() { tr!("simulation.step.type_tag") } else { tr!("simulation.step.type_or_click") }.to_string(),
            ..PickList::default()
        };
        let editor = &mut self.simulation.script;
        editor.list.picked = BTreeSet::from([place]);
        editor.slot = Some(Slot { step: place, list, is_open: false, refused: None });
        self.simulation.mouse.close();
    }

    /// Whether a step waits for its device, so that a click on the page gives it one.
    pub(super) fn is_slot_open(&self) -> bool {
        self.simulation.script.slot.is_some()
    }

    /// Gives the step that waits `thing`, or ends that where nothing was clicked. What does not fit is said, and it waits on.
    pub(super) fn fill_slot(&mut self, thing: Option<Thing>) {
        let Some(place) = self.simulation.script.slot.as_ref().map(|slot| slot.step) else { return };
        let Some(thing) = thing else {
            self.simulation.script.slot = None;
            return;
        };
        let mut script: Script = self.simulation.script.script().clone();
        let Some(noted) = script.steps.get_mut(place) else {
            self.simulation.script.slot = None;
            return;
        };
        let step = noted.step.clone();
        match self.circuit(|_, t| t.give(&step, thing)) {
            Some(Ok(step)) => {
                noted.step = step;
                self.set_script(script);
                self.simulation.script.slot = None;
            }
            Some(Err(why)) => {
                if let Some(slot) = &mut self.simulation.script.slot {
                    slot.refused = Some(said(&why.sentence()));
                }
            }
            None => {}
        }
    }

    /// The thing the circuit calls `name`.
    pub(super) fn thing_named(&mut self, name: &str) -> Option<Thing> {
        self.circuit(|_, t| t.thing_held(&name.into())).flatten()
    }

    /// The line over the page while a step waits, and the frame round that.
    pub(super) fn slot_line(&mut self, ui: &mut egui::Ui, place: Rect, page: Rect) {
        let Some(slot) = &self.simulation.script.slot else { return };
        let s = ecad_widgets::SHELL;
        let c32 = ecad_widgets::color;
        let frame = egui::Stroke::new(line::CURRENT_BAR_PX, c32(s.accent));
        ui.painter().rect_stroke(page, ecad_widgets::style::corner(radius::CHIP), frame, egui::StrokeKind::Inside);
        let (words, refused) = (tr!("simulation.step.pick_for", n = slot.step + 1), slot.refused.clone());
        egui::Area::new(egui::Id::unique("ecad.simulation.step.waits"))
            .order(egui::Order::Middle)
            .fixed_pos(place.min)
            .constrain(false)
            .fade_in(false)
            .show(ui.ctx(), |ui| {
                ui.allocate_rect(place, egui::Sense::hover());
                ui.painter().rect_filled(place, ecad_widgets::style::corner(radius::TILE), c32(s.accent));
                let row = place.shrink2(vec2(space::L, space::XXS));
                let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)));
                let font = |style| ecad_widgets::fonts::font(ui.ctx(), style);
                let (strong, plain) = (font(ecad_widgets::tokens::ui_type::BODY_EMPHASIS), font(ecad_widgets::tokens::ui_type::BODY));
                let text = |words: &str, font| egui::RichText::new(words).font(font).color(c32(s.on_accent));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add(egui::Label::new(text(tr!("simulation.step.escape_ends"), plain.clone())));
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.set_min_height(size::CONTROL);
                        let said = ui.add(egui::Label::new(text(&words, strong)));
                        ecad_widgets::live::announce_new(&said.ctx, "ecad.simulation.step.waits", &words);
                        if let Some(why) = refused {
                            ui.add(egui::Label::new(text(&why, plain)).truncate());
                        }
                    });
                });
            });
    }
}
