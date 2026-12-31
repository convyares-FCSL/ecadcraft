//! The line over the page of a trial: that it runs and since when, how fast it really goes where the computer can't keep up, what went wrong and why, what nothing feeds with a field for the
//! supply, what is dead because nothing says what a device does, that every breaker is off, how a test goes, and what a click does. The supply that
//! the window gave is said there too, and how the link to a PLC stands ([`super::plc_link`]).

use ecad_electrical::checks::Severity;
use ecad_engine::Project;
use ecad_engine::simulation::Trial;
use ecad_engine::simulation::wrongs::Cause;
use ecad_model::{DeviceId, PageId, Pt};
use ecad_simulation::model::{Kind, Thing};
use ecad_simulation::read::Behind;
use ecad_simulation::run::{Fault, What};
use ecad_simulation::setup::kinds::can_be;
use ecad_text_macros::tr;
use ecad_widgets::control::{TextEntry, link};
use ecad_widgets::prim;
use ecad_widgets::tokens::{Icon, line, radius, size, space, ui_type};
use eframe::egui::{self, Rect, RichText, pos2, vec2};

use super::paint::is_strong;
use super::plc_link::LEAVES;
use super::stands::Stands;
use super::{check, words};
use crate::commands::ribbon::SimulationRun;
use crate::shell::app::App;
use crate::shell::cards::Card;

/// How high the line is, with the room round it.
pub(crate) const HEIGHT: f32 = 40.0;
/// The width of the field for the supply.
const SUPPLY_W: f32 = 190.0;
/// The width the time of the circuit keeps, so that nothing beside it moves.
const TIME_W: f32 = 58.0;
/// The line's stable id, and its field's.
pub(crate) const LINE: &str = "ecad.simulation.line";
const TEST: &str = "ecad.simulation.line.test";
pub(crate) const SUPPLY: &str = "ecad.simulation.supply";
/// Most of what else is wrong listed under the pointer.
const LISTED: usize = 20;
/// Most potentials, and most dead devices, named in the line.
const NAMED: usize = 5;

/// One thing that is wrong, as the line says it.
#[derive(Debug, Clone)]
pub(crate) struct Wrong {
    pub(crate) name: String,
    pub(crate) says: String,
    pub(crate) severity: Severity,
    pub(crate) place: Option<(PageId, Pt)>,
}

/// How a test goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TestSaid {
    /// The step it is at.
    Running(usize),
    Passed,
    /// The step that failed, counted on over its repeats.
    Failed(usize),
}

impl TestSaid {
    fn of(t: &Trial) -> Option<TestSaid> {
        if let Some(at) = t.test_step() {
            return Some(TestSaid::Running(at));
        }
        let outcome = t.outcome()?;
        if outcome.passed {
            return Some(TestSaid::Passed);
        }
        // One that a person stopped came to nothing.
        outcome.steps.iter().position(|s| s.ok == Some(false)).map(TestSaid::Failed)
    }

    /// The step it is at while it runs.
    pub(crate) fn at(&self) -> Option<usize> {
        if let TestSaid::Running(at) = self { Some(*at) } else { None }
    }
}

/// What the line and the ribbon's list say, read when something moved.
#[derive(Debug, Clone, Default)]
pub(crate) struct Said {
    /// What is wrong now, the worst first; what a person did only where something stopped by it.
    pub(crate) troubles: Vec<Wrong>,
    /// Every breaker and disconnect is off.
    pub(crate) is_all_off: bool,
    /// The potentials nothing feeds, by name.
    pub(crate) unfed: Vec<String>,
    /// Each supply, its name and whether it is there.
    pub(crate) sources: Vec<(Thing, String, bool)>,
    pub(crate) test: Option<TestSaid>,
}

impl Said {
    pub(crate) fn of(p: &Project, t: &Trial) -> Said {
        let is_all_off = t.is_all_off();
        // With every breaker off all else only follows from that, but for what opened or broke.
        let is_said = |cause: &Cause| is_for_line(cause) && (!is_all_off || stops(cause));
        let mut wrong: Vec<_> = t.wrongs().iter().rev().filter(|w| w.to_ms.is_none() && is_said(&w.cause)).collect();
        // What opened or broke comes before what follows from it.
        wrong.sort_by_key(|w| (!stops(&w.cause), w.cause.severity()));
        // Only the first has the way to it in the line.
        let wrong = wrong.into_iter().enumerate().map(|(i, w)| Wrong {
            name: t.name(w.thing),
            says: check::cause(&w.cause),
            severity: w.cause.severity(),
            place: if i == 0 { p.trial_place(t, w.thing, None) } else { None },
        });
        let wiring = &p.ledger.document().settings().wiring;
        let named = |thing: Thing| match thing {
            Thing::Mains(_) => p.trial_words(t, thing),
            Thing::Part(_) | Thing::Output(..) | Thing::Input(..) | Thing::Wire(_) => format!("{}  {}", t.name(thing), p.trial_words(t, thing)),
        };
        Said {
            troubles: wrong.collect(),
            is_all_off,
            unfed: t.read().unfed.iter().map(|p| wiring.potential_name(*p)).collect(),
            sources: t.sources().into_iter().map(|(thing, there)| (thing, named(thing), there)).collect(),
            test: TestSaid::of(t),
        }
    }
}

/// Whether the line says it.
fn is_for_line(cause: &Cause) -> bool {
    match cause {
        Cause::ByItself(_) | Cause::TooMuch { .. } | Cause::Tripped | Cause::Fault(Fault::BurntOut) => true,
        Cause::Cut | Cause::Lost | Cause::Fault(Fault::Welded | Fault::CoilStuck | Fault::Jammed | Fault::Under | Fault::Over) => false,
    }
}

/// Whether something opened, shut down or broke by it.
fn stops(cause: &Cause) -> bool {
    matches!(
        cause,
        Cause::ByItself(What::Tripped(_) | What::Overloaded { .. } | What::Shorted { .. } | What::Broken { .. }) | Cause::Tripped | Cause::Fault(_)
    )
}

/// A device that nothing is known of, with what is dead only because of it.
#[derive(Debug, Clone)]
pub(crate) struct Dead {
    pub(super) device: DeviceId,
    pub(super) name: String,
    pub(super) behind: Vec<String>,
    /// A kind can be given to it.
    pub(super) can_give: bool,
}

/// What of the drawing is dead because of devices that nothing is known of, from the supply on.
pub(crate) fn dead(p: &Project, t: &Trial) -> Vec<Dead> {
    let named = |b: &Behind| {
        let device = t.run().circuit().devices.get(b.device.0)?.id;
        Some(Dead {
            device,
            name: t.name(Thing::Part(b.device)),
            behind: b.dead.iter().map(|part| t.name(Thing::Part(*part))).collect(),
            can_give: !can_be(p.ledger.document(), device).is_empty(),
        })
    };
    t.read().behind.iter().filter_map(named).collect()
}

/// The line between frames.
#[derive(Debug, Default)]
pub(crate) struct Bar {
    pub(crate) said: Said,
    /// The supply being typed.
    pub(crate) supply: Option<String>,
    refused: Option<String>,
    /// The field is open though a supply is assumed: to give another.
    is_changing: bool,
    /// Nothing that is drawn can be tried.
    has_nothing: bool,
    /// What is dead since the trial began, until a person has read it.
    pub(crate) dead: Vec<Dead>,
}

impl Bar {
    /// Opens the field for the supply.
    pub(super) fn change_supply(&mut self) {
        self.is_changing = true;
    }
}

/// What a person asked of the line.
enum Asked {
    AllOn,
    /// All that is wrong.
    Check,
    Use,
    Change,
    GoTo(Option<(PageId, Pt)>),
    Run,
    Give(DeviceId),
    /// What is dead was read.
    Read,
}

impl App {
    /// Draws the line at the top of the page.
    pub(crate) fn simulation_line(&mut self, ui: &mut egui::Ui) {
        let (Some(page), Some(slots)) = (self.shell.page_rect, self.shell.slots) else { return };
        let clear = slots.clear_of_ribbon(page);
        let is_on = self.simulation.is_on;
        let view = self.simulation_view();
        self.simulation.bar.has_nothing =
            !is_on && self.drawn().is_some_and(|r| r.drawn.run().circuit().devices.iter().all(|d| matches!(d.kind, None | Some(Kind::Passthrough))));
        let assumed = self.simulation.supply.filter(|_| is_on).map(|s| s.to_string());
        let mut typed = self
            .simulation
            .bar
            .supply
            .take()
            .unwrap_or_else(|| view.setup.supply.map_or_else(|| self.shell.state.simulated_supply.clone(), |s| s.to_string()));
        let s = ecad_widgets::SHELL;
        let c32 = ecad_widgets::color;
        let wrong = self.simulation.bar.said.troubles.first().cloned().filter(|_| is_on);
        let strong = is_strong(ui.ctx().input(|i| i.time));
        let (ground, edge) = match (&wrong, is_on) {
            (Some(w), _) if w.severity == Severity::Warning => (s.warning.at_percent(if strong { STRONG } else { FAINT }).over(s.panel), s.warning),
            (Some(_), _) => (s.error.at_percent(if strong { STRONG } else { FAINT }).over(s.panel), s.error),
            (None, true) => (s.warning.at_percent(s.pill_percent).over(s.panel), s.warning),
            (None, false) => (s.panel, s.line_strong),
        };
        let place = Rect::from_min_size(
            pos2(clear.left() + space::XL, clear.top() - HEIGHT + space::XXS),
            vec2((clear.width() - 2.0 * space::XL).max(0.0), size::ROW_GROUP),
        );
        if self.is_slot_open() {
            self.simulation.bar.supply = Some(typed);
            self.slot_line(ui, place, clear);
            return;
        }
        let mut asked = None;
        egui::Area::new(egui::Id::unique(LINE)).order(egui::Order::Middle).fixed_pos(place.min).constrain(false).show(ui.ctx(), |ui| {
            ui.painter().add(ecad_widgets::style::shadow().as_shape(place, ecad_widgets::style::corner(radius::TILE)));
            ui.painter().rect(
                place,
                ecad_widgets::style::corner(radius::TILE),
                c32(ground),
                egui::Stroke::new(line::HAIRLINE_PX, c32(edge)),
                egui::StrokeKind::Inside,
            );
            let row = place.shrink2(vec2(space::L, space::XXS));
            ui.allocate_rect(place, egui::Sense::hover());
            let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(row).layout(egui::Layout::left_to_right(egui::Align::Center)));
            ui.set_clip_rect(place);
            ui.spacing_mut().item_spacing.x = space::M;
            asked = self.line_words(&mut ui, wrong.as_ref(), assumed.as_deref(), &mut typed);
        });
        self.plc_strips(ui.ctx(), place);
        self.simulation.bar.supply = Some(typed);
        match asked {
            Some(Asked::Run) => self.simulation_run(SimulationRun::Run),
            Some(Asked::AllOn) => self.simulation_run(SimulationRun::AllOn),
            Some(Asked::Check) => {
                // Beside what is open: only a person opening a card by its header folds the others.
                self.set_card_on(Card::Check, true);
                self.shell.state.card_open.open[Card::Check.index()] = true;
            }
            Some(Asked::Change) => self.simulation.bar.is_changing = true,
            Some(Asked::GoTo(place)) => self.go_to_simulated(place),
            Some(Asked::Use) => self.use_supply(),
            Some(Asked::Give(device)) => self.open_kind(device),
            Some(Asked::Read) => self.simulation.bar.dead.clear(),
            None => {}
        }
    }

    fn line_words(&mut self, ui: &mut egui::Ui, wrong: Option<&Wrong>, assumed: Option<&str>, typed: &mut String) -> Option<Asked> {
        let s = ecad_widgets::SHELL;
        let words = |ui: &mut egui::Ui, text: &str, style, ink| {
            let font = ecad_widgets::fonts::font(ui.ctx(), style);
            ui.add(egui::Label::new(RichText::new(text).font(font).color(ecad_widgets::color(ink))).truncate())
        };
        let mut asked = None;
        if !self.simulation.is_on {
            let most = (ui.available_width() - LEAVES).max(0.0);
            if self.plc_words(ui, most) {
                ui.separator();
            }
        }
        let bar = &self.simulation.bar;
        if !self.simulation.is_on {
            words(ui, tr!("simulation.line.not_running"), ui_type::BODY_EMPHASIS, s.text);
            if bar.has_nothing {
                words(ui, tr!("simulation.line.nothing_to_try"), ui_type::BODY, s.text_2);
                return asked;
            }
            words(ui, tr!("simulation.line.how_to_run"), ui_type::BODY, s.text_2);
            if ui.add(prim::Button::new(tr!("simulation.line.run")).kind(prim::Kind::Primary).small()).clicked() {
                asked = Some(Asked::Run);
            }
            return asked;
        }
        let running = self.simulation.now.is_running;
        words(ui, if running { tr!("simulation.line.simulating") } else { tr!("simulation.line.paused") }, ui_type::BODY_EMPHASIS, s.text);
        ui.allocate_ui_with_layout(vec2(TIME_W, size::CONTROL), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(TIME_W);
            words(ui, &format!("{:.1} s", self.simulation.now.ms as f64 / 1000.0), ui_type::BODY, s.text_2);
        });
        let speed = self.simulation.plc.matched_speed().map_or(self.simulation.speed, |speed| (speed * 100.0).round() / 100.0);
        if let Some(goes) = self.simulation.now.lags {
            let says = tr!("simulation.line.lags", goes = words::speed(rough(goes)), speed = words::speed(speed));
            words(ui, &says, ui_type::BODY_EMPHASIS, s.text).on_hover_text(tr!("simulation.line.lags_how"));
        } else if speed != 1.0 {
            words(ui, &words::speed(speed), ui_type::BODY_EMPHASIS, s.text);
        }
        ui.separator();
        let most = (ui.available_width() - LEAVES).max(0.0);
        if self.plc_words(ui, most) {
            ui.separator();
        }
        let bar = &self.simulation.bar;
        // What came of a test that was changed since, or of another than the one that is open, is not said.
        let is_so = |test: &TestSaid| match (test, self.open_stands()) {
            (TestSaid::Running(_), _) | (TestSaid::Passed, Stands::Passed) | (TestSaid::Failed(_), Stands::Failed { .. }) => true,
            (TestSaid::Passed | TestSaid::Failed(_), _) => false,
        };
        if let Some(test) = bar.said.test.filter(is_so) {
            let steps = self.simulation.script.script().steps.len();
            let (says, ink) = match test {
                TestSaid::Running(at) => (tr!("simulation.line.test_at", step = at + 1, of = steps), s.text),
                TestSaid::Passed => (tr!("simulation.line.test_passed").to_string(), s.ok),
                TestSaid::Failed(at) => (tr!("simulation.line.test_failed", step = at.checked_rem(steps).unwrap_or(at) + 1), s.error),
            };
            let said = words(ui, &says, ui_type::BODY_EMPHASIS, ink);
            if test.at().is_none() {
                ecad_widgets::live::announce_new(&said.ctx, TEST, &says);
            }
            ui.separator();
        }
        if let Some(w) = wrong.filter(|_| !bar.is_changing) {
            let place = w.place.filter(|(page, _)| Some(*page) != self.panel.active);
            // The rest at the right first, so that a long reason is cut and not they.
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if place.is_some() && ui.add(prim::Button::new(tr!("cables.manager.go_to")).small()).clicked() {
                    asked = Some(Asked::GoTo(place));
                }
                let more = bar.said.troubles.len().saturating_sub(1);
                if more > 0 {
                    let rest = bar.said.troubles.iter().skip(1).take(LISTED).map(|w| format!("{}  {}", w.name, w.says));
                    let list = rest.collect::<Vec<_>>().join("\n");
                    let rest = words(ui, &tr!("simulation.line.more", n = more), ui_type::BODY, s.text_2).interact(egui::Sense::click());
                    if rest.on_hover_text(format!("{list}\n{}", tr!("simulation.line.to_check"))).clicked() {
                        asked = Some(Asked::Check);
                    }
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    let says = format!("{}  {}", w.name, w.says);
                    let all = words(ui, &says, ui_type::BODY_EMPHASIS, s.text).interact(egui::Sense::click());
                    ecad_widgets::live::announce_new(&all.ctx, LINE, &says);
                    if all.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tr!("simulation.line.to_check")).clicked() {
                        asked = Some(Asked::Check);
                    }
                });
            });
            return asked;
        }
        let unfed = &bar.said.unfed;
        if (!unfed.is_empty() && assumed.is_none()) || bar.is_changing {
            if !unfed.is_empty() {
                words(ui, &tr!("simulation.line.unfed", lines = named(unfed)), ui_type::BODY_EMPHASIS, s.text);
            }
            words(ui, tr!("simulation.line.supply"), ui_type::BODY, s.text_2);
            let field =
                TextEntry::new(typed, tr!("simulation.line.supply")).author_id(SUPPLY).width(SUPPLY_W).invalid(bar.refused.as_deref()).show(ui);
            ui.add_space(space::XS);
            let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let used = ui.add(prim::Button::new(tr!("simulation.line.use")).kind(prim::Kind::Primary).small()).clicked();
            if let Some(why) = &bar.refused {
                words(ui, why, ui_type::BODY, s.error);
            }
            return (used || entered).then_some(Asked::Use);
        }
        let is_free = !self.simulation.is_cutting && !self.simulation.now.is_testing;
        let is_all_off = bar.said.is_all_off && is_free;
        if let Some(first) = bar.dead.first().filter(|_| is_free && !is_all_off) {
            return self.line_of_dead(ui, first);
        }
        if is_all_off {
            words(ui, tr!("simulation.line.all_off"), ui_type::BODY_EMPHASIS, s.text);
            if ui.add(prim::Button::new(tr!("simulation.ribbon.all_on")).kind(prim::Kind::Primary).small()).clicked() {
                asked = Some(Asked::AllOn);
            }
        } else if !unfed.is_empty() {
            words(ui, &tr!("simulation.line.unfed_still", lines = named(unfed)), ui_type::BODY, s.text);
        } else if self.simulation.is_cutting {
            words(ui, tr!("simulation.line.cutting"), ui_type::BODY_EMPHASIS, s.text);
        } else if self.simulation.now.is_testing {
            words(ui, tr!("simulation.line.test_works"), ui_type::BODY, s.text);
        } else {
            words(ui, tr!("simulation.line.how"), ui_type::BODY, s.text);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let Some(supply) = assumed else {
                words(ui, tr!("simulation.line.locked"), ui_type::BODY, s.text_2);
                return;
            };
            if link(ui, tr!("simulation.line.change")).on_hover_text(tr!("simulation.line.assumed_how")).clicked() {
                asked = Some(Asked::Change);
            }
            words(ui, &tr!("simulation.line.assumed", supply = supply.to_string()), ui_type::BODY, s.text_2);
        });
        asked
    }

    /// Says what is dead because of the `first` device that nothing is known of, with the way to say what it is.
    fn line_of_dead(&self, ui: &mut egui::Ui, first: &Dead) -> Option<Asked> {
        let s = ecad_widgets::SHELL;
        let all = &self.simulation.bar.dead;
        let says = |of: &Dead| tr!("simulation.line.dead", name = of.name.clone(), dead = named(&of.behind));
        let mut asked = None;
        // The buttons first, so that a long list is cut and not they.
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.add(prim::IconButton::new(Icon::Close, tr!("simulation.line.dead_read"))).clicked() {
                asked = Some(Asked::Read);
            }
            if first.can_give && ui.add(prim::Button::new(tr!("simulation.kind.give")).kind(prim::Kind::Primary).small()).clicked() {
                asked = Some(Asked::Give(first.device));
            }
            let font = |style| ecad_widgets::fonts::font(ui.ctx(), style);
            let (small, body) = (font(ui_type::BODY), font(ui_type::BODY_EMPHASIS));
            if all.len() > 1 {
                let rest = all.iter().skip(1).take(LISTED).map(says).collect::<Vec<_>>().join("\n");
                let more = tr!("simulation.line.more", n = all.len() - 1);
                ui.add(egui::Label::new(RichText::new(more).font(small).color(ecad_widgets::color(s.text_2)))).on_hover_text(rest);
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let shown = ui.add(egui::Label::new(RichText::new(says(first)).font(body).color(ecad_widgets::color(s.text))).truncate());
                ecad_widgets::live::announce_new(&shown.ctx, LINE, &says(first));
            });
        });
        asked
    }

    /// Begins again with `supply`, as typed in the line over the page.
    pub fn simulate_with(&mut self, supply: &str) {
        self.simulation.bar.supply = Some(supply.to_string());
        self.use_supply();
    }

    fn use_supply(&mut self) {
        let Some(typed) = self.simulation.bar.supply.clone() else { return };
        match ecad_electrical::devices::supply::read(&typed) {
            Ok(supply) => {
                // As every supply is written.
                self.shell.state.simulated_supply = supply.to_string();
                self.simulation.bar.supply = None;
                self.keep_simulation_view(|v| v.setup.supply = Some(supply));
                let is_running = self.simulation.now.is_running;
                self.start_simulation(is_running);
            }
            Err(why) => self.simulation.bar.refused = Some(why.to_string()),
        }
    }
}

/// How strongly the line is tinted while what went wrong is strong and faint, in percent.
const STRONG: u8 = 42;
const FAINT: u8 = 16;

/// A speed as it is said while it goes up and down: `3.7`, `0.4`, `0.03`.
fn rough(speed: f64) -> f64 {
    let digits = if speed >= 0.1 { 1 } else { 2 };
    let by = 10.0_f64.powi(digits);
    (speed * by).round() / by
}

/// `L1, L2, L3`, and how many more.
pub(super) fn named(potentials: &[String]) -> String {
    let some = potentials.iter().take(NAMED).cloned().collect::<Vec<_>>().join(", ");
    let more = potentials.len().saturating_sub(NAMED);
    if more == 0 { some } else { format!("{some} +{more}") }
}
