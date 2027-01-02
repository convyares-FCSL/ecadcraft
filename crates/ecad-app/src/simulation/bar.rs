//! What stands over the page of a trial: a tile that says how the circuit goes, one that says how the PLC stands where one is set up
//! ([`crate::plc_link`]), and under them a row for each thing that waits for the person.
//!
//! # Semantics
//! - A tile has the state, large, two lines of words and a figure. What it says no row says again.
//! - The gravest row is first. Up to [`MOST_ROWS`] stand there, and then how many more, which opens **Check**.
//! - A row goes when its cause does, or with its cross. One put away with the cross comes back with the next Run, or when its cause does.
//! - What a button in sight does a row only names: **All on**, **PLC live**. **Match PLC speed** is the one that has both.

use std::collections::BTreeSet;

use ecad_electrical::checks::Severity;
use ecad_engine::Project;
use ecad_engine::simulation::graph::clock;
use ecad_engine::simulation::wrongs::Cause;
use ecad_engine::simulation::{CALCULATED_IN_MS, Trial};
use ecad_model::{DeviceId, PageId, Pt};
use ecad_simulation::model::{Kind, Thing};
use ecad_simulation::read::Behind;
use ecad_simulation::run::{Fault, Trip, What};
use ecad_simulation::setup::kinds::can_be;
use ecad_text_macros::tr;
use ecad_widgets::prim::{Button, Tone};
use ecad_widgets::tokens::{size, space};
use eframe::egui::{self, Rect, pos2, vec2};

use super::stands::Stands;
use super::tile::{self, About, Figure, Need, TILE_H, Tile, Typed};
use super::{check, words};
use crate::plc_link::PlcDoes;
use crate::shell::app::App;
use crate::shell::cards::Card;

/// How high the tiles are, with the room round them.
pub(crate) const HEIGHT: f32 = TILE_H + space::S;
/// The stable ids of the tiles, and of the rows under them.
pub(crate) const LINE: &str = "ecad.simulation.line";
const NEEDS: &str = "ecad.simulation.line.needs";
/// The most rows that stand under the tiles.
const MOST_ROWS: usize = 3;
/// The width of the tile of the circuit beside that of the PLC: this part of both, and at least so much, up to half.
const CIRCUIT_PART: f32 = 0.27;
const CIRCUIT_W: f32 = 390.0;
/// Most of what else is wrong listed under the pointer.
const LISTED: usize = 20;
/// Most potentials, and most dead devices, named in a row.
const NAMED: usize = 5;

/// One thing that is wrong, as a row says it.
#[derive(Debug, Clone)]
pub(crate) struct Wrong {
    name: String,
    /// What the drawing says that it is.
    called: String,
    says: String,
    severity: Severity,
    sort: Sort,
    place: Option<(PageId, Pt)>,
}

/// What a cause is called, and what to do about it.
#[derive(Debug, Clone, Copy, Default)]
struct Sort {
    /// The state of the circuit where something stopped by it.
    stopped: Option<&'static str>,
    /// `None`: what is wrong says it.
    title: Option<&'static str>,
    help: Option<&'static str>,
}

impl Sort {
    fn of(cause: &Cause) -> Sort {
        let sort = |stopped, title, help| Sort { stopped, title: Some(title), help: Some(help) };
        let (tripped, short) = (Some(tr!("simulation.stands.tripped")), tr!("simulation.tile.short"));
        let (too_much, mend) = (tr!("simulation.need.too_much"), tr!("simulation.need.mend"));
        let broken = tr!("simulation.tile.broken");
        match cause {
            Cause::ByItself(What::Shorted { .. }) => Sort { stopped: Some(short), title: None, help: Some(mend) },
            Cause::ByItself(What::Tripped(Trip::Short { .. })) => sort(tripped, short, tr!("simulation.need.short_how")),
            Cause::ByItself(What::Tripped(Trip::AfterItsTime { .. } | Trip::AtOnce { .. })) => {
                sort(tripped, too_much, tr!("simulation.need.too_much_how"))
            }
            Cause::ByItself(What::Overloaded { .. }) => sort(tripped, too_much, mend),
            Cause::ByItself(What::Tripped(Trip::ByRelease)) | Cause::Tripped => {
                Sort { stopped: tripped, title: None, help: Some(tr!("simulation.need.reset")) }
            }
            Cause::ByItself(What::Broken { .. }) | Cause::Fault(Fault::BurntOut) => Sort { stopped: Some(broken), title: None, help: Some(mend) },
            Cause::TooMuch { .. } => sort(None, too_much, tr!("simulation.need.trips_soon")),
            Cause::ByItself(
                What::TooHigh { .. }
                | What::TooLow { .. }
                | What::WrongSort { .. }
                | What::Reversed
                | What::PhaseMissing
                | What::WindingsWrong
                | What::Chatters
                | What::BothCoils
                | What::Mixed { .. }
                | What::InputUnclear { .. }
                | What::ChannelsJoined
                | What::WrongPulse { .. }
                | What::InFault { .. }
                | What::ChannelStayed { .. }
                | What::FeedbackOpen
                | What::OutputSwapped
                | What::GoesNowhere { .. }
                | What::SignalShorted { .. }
                | What::NotDriven { .. }
                | What::LoopBroken { .. }
                | What::NoSignal { .. }
                | What::Beyond { .. }
                | What::InputReversed { .. }
                | What::OtherSignal { .. }
                | What::TwoSensors { .. }
                | What::WaitsForEnable
                | What::SpeedLost
                | What::OtherPoint { .. },
            )
            | Cause::Cut
            | Cause::Lost
            | Cause::Fault(Fault::Welded | Fault::CoilStuck | Fault::Jammed | Fault::Under | Fault::Over) => Sort::default(),
        }
    }
}

impl Wrong {
    fn tone(&self) -> Tone {
        match self.severity {
            Severity::Error => Tone::Error,
            Severity::Warning => Tone::Warning,
            Severity::Note if self.sort.stopped.is_some() => Tone::Error,
            Severity::Note => Tone::Neutral,
        }
    }

    /// `here`: the page that is shown.
    fn need(&self, here: Option<PageId>) -> Need<Does> {
        let title = self.sort.title.map_or_else(|| self.name.clone(), str::to_owned);
        let says = if self.sort.title.is_some() { format!("{} {}", self.name, self.says) } else { self.says.clone() };
        let says = self.sort.help.map_or_else(|| says.clone(), |help| format!("{says}. {help}"));
        // The same with other figures is not another.
        let key = format!("{} {}", self.name, self.says).chars().filter(|c| !c.is_ascii_digit()).collect::<String>();
        let go_to = self.place.filter(|(page, _)| Some(*page) != here).map(|(page, at)| (tr!("cables.manager.go_to"), Does::GoTo(page, at)));
        Need { buttons: go_to.into_iter().collect(), leads: Some(Does::Check), ..Need::new(About::Trouble(key), self.tone(), title, says) }
    }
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

/// What the tile, the rows and the ribbon's list say, read when something moved.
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
        let is_said = |cause: &Cause| is_for_line(cause) && (!is_all_off || Sort::of(cause).stopped.is_some());
        let mut wrong: Vec<_> = t.wrongs().iter().rev().filter(|w| w.to_ms.is_none() && is_said(&w.cause)).collect();
        // What opened or broke comes before what follows from it.
        wrong.sort_by_key(|w| (Sort::of(&w.cause).stopped.is_none(), w.cause.severity()));
        // Only those that have a row have the way there in it.
        let wrong = wrong.into_iter().enumerate().map(|(i, w)| Wrong {
            name: t.name(w.thing),
            called: if i == 0 { p.trial_words(t, w.thing) } else { String::new() },
            says: check::cause(&w.cause),
            severity: w.cause.severity(),
            sort: Sort::of(&w.cause),
            place: if i < MOST_ROWS { p.trial_place(t, w.thing, None) } else { None },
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

/// Whether a row says it.
fn is_for_line(cause: &Cause) -> bool {
    match cause {
        Cause::ByItself(_) | Cause::TooMuch { .. } | Cause::Tripped | Cause::Fault(Fault::BurntOut) => true,
        Cause::Cut | Cause::Lost | Cause::Fault(Fault::Welded | Fault::CoilStuck | Fault::Jammed | Fault::Under | Fault::Over) => false,
    }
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

/// The tile of the circuit and the rows between frames.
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
    /// What is dead since the trial began.
    pub(crate) dead: Vec<Dead>,
    /// The rows that a person put away, as long as their cause is there.
    read: BTreeSet<About>,
}

impl Bar {
    /// Opens the field for the supply.
    pub(super) fn change_supply(&mut self) {
        self.is_changing = true;
    }
}

/// What a person asked of a row.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Does {
    /// All that is wrong.
    Check,
    /// Begin again with the supply that is typed.
    Use,
    /// Open the field for another supply, or close it.
    Change(bool),
    GoTo(PageId, Pt),
    Give(DeviceId),
    /// Put the row about this away.
    Read(About),
    Plc(PlcDoes),
}

/// The places of the two tiles in `place`. `None`: there is no PLC to speak of, and the circuit has all of it.
fn split(place: Rect, has_plc: bool) -> (Rect, Option<Rect>) {
    if !has_plc {
        return (place, None);
    }
    let circuit = place.with_max_x(place.left() + (place.width() * CIRCUIT_PART).max(CIRCUIT_W).min((place.width() - space::M) / 2.0));
    (circuit, Some(place.with_min_x(circuit.right() + space::M)))
}

impl App {
    /// Draws what stands over the page: the tiles, and the rows under them.
    pub(crate) fn simulation_line(&mut self, ui: &mut egui::Ui) {
        let (Some(page), Some(slots)) = (self.shell.page_rect, self.shell.slots) else { return };
        let clear = slots.clear_of_ribbon(page);
        let place = Rect::from_min_size(
            pos2(clear.left() + space::XL, clear.top() - HEIGHT + space::XXS),
            vec2((clear.width() - 2.0 * space::XL).max(0.0), TILE_H),
        );
        if self.is_slot_open() {
            self.slot_line(ui, place, clear);
            return;
        }
        self.simulation.bar.has_nothing = !self.simulation.is_on
            && self.drawn().is_some_and(|r| r.drawn.run().circuit().devices.iter().all(|d| matches!(d.kind, None | Some(Kind::Passthrough))));
        let (circuit, plc) = (self.circuit_tile(), self.plc_tile());
        let (at, beside) = split(place, plc.is_some());
        let tiles = [(Some(circuit), Some(at)), (plc, beside)].into_iter().filter_map(|(tile, at)| tile.zip(at)).collect::<Vec<_>>();
        egui::Area::new(egui::Id::unique(LINE)).order(egui::Order::Middle).fixed_pos(place.min).constrain(false).fade_in(false).show(
            ui.ctx(),
            |ui| {
                for (tile, at) in &tiles {
                    tile.show(ui, *at);
                }
            },
        );
        let needs = self.needs();
        let news = tiles.iter().map(|(tile, _)| tile.news());
        let news = news.chain(needs.iter().map(|need| (format!("{:?}", need.about), format!("{}. {}", need.title, need.says)))).collect::<Vec<_>>();
        tile::tell(ui.ctx(), LINE, news);
        if let Some(does) = self.show_needs(ui.ctx(), place, &needs) {
            self.do_need(does);
        }
    }

    /// What waits for the person, the gravest first, without what was put away.
    fn needs(&mut self) -> Vec<Need<Does>> {
        let mut needs = if self.simulation.is_on { self.circuit_needs() } else { Vec::new() };
        needs.extend(self.plc_needs());
        for need in &mut needs {
            need.cross.get_or_insert_with(|| Does::Read(need.about.clone()));
        }
        let is_testing = self.simulation.now.is_testing;
        let read = &mut self.simulation.bar.read;
        read.retain(|about| needs.iter().any(|need| need.about == *about));
        // A test switches them on itself.
        needs.retain(|need| !read.contains(&need.about) && !(is_testing && need.about == About::AllOff));
        // What the person is at comes before all.
        needs.sort_by_key(|need| (!matches!(need.cross, Some(Does::Change(_))), rank(need.tone)));
        needs
    }

    /// Draws the rows under the tiles at `line`. What was pressed.
    fn show_needs(&mut self, ctx: &egui::Context, line: Rect, needs: &[Need<Does>]) -> Option<Does> {
        if needs.is_empty() {
            return None;
        }
        let mut place = tile::below(line).with_max_y(line.bottom() + space::XS + size::ROW_GROUP);
        let rows = needs.len().min(MOST_ROWS);
        let high = rows as f32 * (size::ROW_GROUP + space::XS);
        // What was refused stands there first.
        let refused = ctx.memory(|m| m.area_rect(egui::Id::unique("ecad.shell.intent")));
        if let Some(refused) = refused.filter(|refused| self.shell.tools.intent.refusal.is_some() && refused.top() < place.top() + high) {
            place = place.translate(vec2(0.0, (refused.bottom() + space::S - place.top()).max(0.0)));
        }
        let kept = self.simulation_view().setup.supply;
        let last = &self.shell.state.simulated_supply;
        let bar = &mut self.simulation.bar;
        let mut supply = bar.supply.take().unwrap_or_else(|| kept.map_or_else(|| last.clone(), |s| s.to_string()));
        let refused = bar.refused.clone();
        let mut pressed = None;
        egui::Area::new(egui::Id::unique(NEEDS)).order(egui::Order::Middle).fixed_pos(place.min).constrain(false).fade_in(false).show(ctx, |ui| {
            for need in needs.iter().take(MOST_ROWS) {
                let typed = need.field.is_some().then_some(Typed { supply: &mut supply, refused: refused.as_deref() });
                pressed = ui.push_id(format!("{:?}", need.about), |ui| need.show(ui, place, typed)).inner.or(pressed.take());
                place = tile::below(place);
            }
            let rest = needs.get(rows..).unwrap_or_default();
            if !rest.is_empty() {
                let list = rest.iter().take(LISTED).map(|need| format!("{}  {}", need.title, need.says)).collect::<Vec<_>>().join("\n");
                let more = tr!("simulation.need.more", n = rest.len());
                let place = Rect::from_min_size(place.min, vec2(place.width(), size::CONTROL));
                let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(place).layout(egui::Layout::left_to_right(egui::Align::Center)));
                if ui.add(Button::new(&more).small()).on_hover_text(format!("{list}\n{}", tr!("simulation.line.to_check"))).clicked() {
                    pressed = Some(Does::Check);
                }
            }
        });
        self.simulation.bar.supply = Some(supply);
        pressed
    }

    fn do_need(&mut self, does: Does) {
        match does {
            Does::Check => {
                // Beside what is open: only a person opening a card by its header folds the others.
                self.set_card_on(Card::Check, true);
                self.shell.state.card_open.open[Card::Check.index()] = true;
            }
            Does::Use => self.use_supply(),
            Does::Change(is) => (self.simulation.bar.is_changing, self.simulation.bar.refused) = (is, None),
            Does::GoTo(page, at) => self.go_to_simulated(Some((page, at))),
            Does::Give(device) => self.open_kind(device),
            Does::Read(about) => _ = self.simulation.bar.read.insert(about),
            Does::Plc(does) => self.do_to_plc(does),
        }
    }

    /// How the circuit goes.
    fn circuit_tile(&self) -> Tile {
        let (now, bar) = (&self.simulation.now, &self.simulation.bar);
        let tile =
            |word, tone, first: &str, second: &str| Tile::new(tr!("simulation.tile.circuit"), word, tone, [first.to_owned(), second.to_owned()]);
        if !self.simulation.is_on {
            let not_running = tr!("simulation.line.not_running");
            return if bar.has_nothing {
                tile(not_running, Tone::Neutral, tr!("simulation.tile.nothing_to_try"), tr!("simulation.tile.nothing_how"))
            } else {
                tile(not_running, Tone::Neutral, tr!("simulation.tile.press_run"), tr!("simulation.tile.not_kept"))
            };
        }
        let speed = self.plc_link.matched_speed().map_or(self.simulation.speed, |speed| (speed * 100.0).round() / 100.0);
        let lags = now.lags.map(|goes| tr!("simulation.tile.lags", goes = words::speed(rough(goes)), speed = words::speed(speed)));
        let step_ms = self.shell.state.calculated_in_ms;
        // A test has the usual step whatever is set.
        let is_coarse = step_ms != CALCULATED_IN_MS[0] && CALCULATED_IN_MS.contains(&step_ms) && !now.is_testing;
        let steps_of = is_coarse.then(|| tr!("simulation.tile.steps_of", ms = step_ms));
        let own_speed = (lags.is_none() && speed != 1.0).then(|| words::speed(speed));
        let small = own_speed.into_iter().chain(steps_of).collect::<Vec<_>>().join(", ");
        let room = if now.ms < 60_000 { "00.0 s" } else { "0:00:00" };
        let figure = Some(Figure { strong: time_of(now.ms), small, room });
        let steps = self.simulation.script.script().steps.len();
        let step = bar.said.test.and_then(|test| test.at()).map(|at| tr!("simulation.script.at", step = at + 1, of = steps));
        let cutting = self.simulation.is_cutting.then(|| (tr!("simulation.tile.cutting"), tr!("simulation.tile.cutting_ends")));
        let paused = (!now.is_running).then(|| tr!("simulation.tile.press_run_on"));

        let stopped = bar.said.troubles.iter().filter_map(|w| Some((w, w.sort.stopped?))).collect::<Vec<_>>();
        if let Some((worst, word)) = stopped.first() {
            let names = stopped.iter().map(|(w, _)| w.name.clone()).collect::<Vec<_>>();
            let which = if names.len() > 1 { named(&names) } else { format!("{} {}", worst.name, worst.called).trim_end().to_owned() };
            let goes_on = cutting.map(|(how, _)| how).or(step.as_deref()).or(lags.as_deref()).or(paused).unwrap_or(tr!("simulation.tile.how"));
            return Tile { figure, ..tile(word, Tone::Error, &which, goes_on) };
        }
        let tone = if bar.said.troubles.is_empty() && bar.said.unfed.is_empty() && !bar.said.is_all_off { Tone::Ok } else { Tone::Warning };
        let (word, tone) = match () {
            () if !now.is_running => (tr!("simulation.tile.paused"), Tone::Neutral),
            () if now.is_testing => (tr!("simulation.tile.testing"), tone),
            () if lags.is_some() => (tr!("simulation.tile.cannot_keep_up"), Tone::Warning),
            () => (tr!("simulation.tile.running"), tone),
        };
        if let Some(step) = step.filter(|_| now.is_testing) {
            return Tile { figure, ..tile(word, tone, &step, lags.as_deref().unwrap_or(tr!("simulation.line.test_works"))) };
        }
        if let Some((how, ends)) = cutting {
            return Tile { figure, ..tile(word, tone, how, ends) };
        }
        let how = paused.unwrap_or(tr!("simulation.tile.how"));
        if let Some((result, first)) = self.test_result(steps) {
            return Tile { figure, first, ..tile(word, tone, &result, how) };
        }
        if let Some(lags) = lags {
            return Tile { figure, ..tile(word, tone, &lags, tr!("simulation.tile.lags_how")) };
        }
        let more = if paused.is_some() { tr!("simulation.tile.how_paused") } else { tr!("simulation.tip.more") };
        Tile { figure, ..tile(word, tone, how, more) }
    }

    /// What came of the test that is open. Of one that was changed since, or of another, nothing is said.
    fn test_result(&self, steps: usize) -> Option<(String, Tone)> {
        match (self.simulation.bar.said.test?, self.open_stands()) {
            (TestSaid::Passed, Stands::Passed) => Some((tr!("simulation.line.test_passed").to_owned(), Tone::Ok)),
            (TestSaid::Failed(at), Stands::Failed { .. }) => {
                Some((tr!("simulation.line.test_failed", step = at.checked_rem(steps).unwrap_or(at) + 1), Tone::Error))
            }
            (TestSaid::Running(_) | TestSaid::Passed | TestSaid::Failed(_), _) => None,
        }
    }

    /// What of the circuit waits for the person.
    fn circuit_needs(&self) -> Vec<Need<Does>> {
        let bar = &self.simulation.bar;
        let here = self.panel.active;
        let mut needs: Vec<Need<Does>> = bar.said.troubles.iter().map(|w| w.need(here)).collect();
        let unfed = &bar.said.unfed;
        let assumed = self.simulation.supply.map(|s| s.to_string());
        let nothing_feeds = tr!("simulation.need.unfed", lines = named(unfed));
        if bar.is_changing || (!unfed.is_empty() && assumed.is_none()) {
            let title = if unfed.is_empty() { tr!("simulation.need.other_supply").to_owned() } else { nothing_feeds };
            let cross = bar.is_changing.then_some(Does::Change(false));
            let tone = if unfed.is_empty() { Tone::Neutral } else { Tone::Warning };
            needs.push(Need { cross, field: Some(Does::Use), ..Need::new(About::Supply, tone, title, "") });
        } else {
            if !unfed.is_empty() {
                needs.push(Need::new(About::Unfed, Tone::Warning, nothing_feeds, tr!("simulation.need.unfed_how")));
            }
            if let Some(supply) = assumed {
                let buttons = vec![(tr!("simulation.line.change"), Does::Change(true))];
                let title = tr!("simulation.need.assumed", supply = supply);
                needs.push(Need { buttons, ..Need::new(About::Assumed, Tone::Neutral, title, tr!("simulation.need.assumed_how")) });
            }
        }
        if bar.said.is_all_off {
            needs.push(Need::new(About::AllOff, Tone::Warning, tr!("simulation.need.all_off"), tr!("simulation.need.all_off_how")));
        }
        needs.extend(bar.dead.iter().map(|dead| {
            let title = tr!("simulation.why.not_known", name = dead.name.clone());
            let says = tr!("simulation.need.dead_behind", dead = named(&dead.behind));
            let can_give = dead.can_give && !self.simulation.now.is_testing;
            let buttons = can_give.then(|| (tr!("simulation.kind.give"), Does::Give(dead.device))).into_iter().collect();
            Need { buttons, ..Need::new(About::Dead(dead.device), Tone::Warning, title, says) }
        }));
        needs
    }

    /// Begins again with `supply`, as typed in the row that asks for it.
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

/// The time of the circuit, as the graph says one: `42.1 s`, `1:30`, `1:07:32`.
fn time_of(ms: u64) -> String {
    let step = if ms < 60_000 { 100 } else { 1_000 };
    clock(ms - ms % step, step)
}

/// How grave a row is: the least first.
fn rank(tone: Tone) -> u8 {
    match tone {
        Tone::Error => 0,
        Tone::Warning => 1,
        Tone::Neutral | Tone::Ok | Tone::Provisional | Tone::Agent => 2,
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_of_the_circuit_reads_as_a_clock_and_never_runs_ahead() {
        for (ms, says) in [
            (0, "0.0 s"),
            (42_199, "42.1 s"),
            (59_999, "59.9 s"),
            (60_000, "1:00"),
            (90_999, "1:30"),
            (4_052_600, "1:07:32"),
            (36_000_000, "10:00:00"),
        ] {
            assert_eq!(time_of(ms), says, "{ms}");
        }
    }
}
