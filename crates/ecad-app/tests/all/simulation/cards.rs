//! What is worked and looked at from any page, and what is wrong, on the cards at the right of the demo project's circuit.

use ecad_app::commands::ribbon::SimulationRun;
use ecad_app::shell::cards::{Card, Column};
use ecad_app::simulation::lists::View;
use ecad_model::PageId;
use ecad_simulation::run::{Act, State};
use ecad_widgets::Theme;
use eframe::egui::{Key, PointerButton};
use egui_kittest::kittest::Queryable;
use serde_json::json;

use super::stage::{BREAKER, COIL, Place, START, STOP, Stage, WIRE};
use crate::pages::project_panel::doc;

impl Stage {
    /// Whether a line on `page` is live.
    fn is_live(&mut self, page: PageId) -> bool {
        let project = self.h.state().project().unwrap().clone();
        let session = &mut self.h.state_mut().cad.session;
        let picture = project.configure(session, |p| p.trial_picture(page)).unwrap().expect("a trial");
        picture.conductors.lines.iter().any(|l| l.live && l.volts > 100.0)
    }

    fn has(&self, words: &str) -> bool {
        self.h.query_all_by_label(words).next().is_some()
    }

    fn list(&mut self, at: impl Place) {
        self.click_with(at, PointerButton::Secondary);
        self.wait(1);
    }

    fn close(&mut self) {
        self.h.key_press(Key::Escape);
        self.wait(1);
    }

    /// The item `words` of the card's own menu.
    fn choose(&mut self, card: Card, words: &str) {
        self.h.get_by_label(&format!("{} card menu", card.name())).click();
        self.wait(1);
        self.h.get_by_label(words).click();
        self.wait(1);
    }

    fn kept_view(&self) -> View {
        let views = &self.h.state().shell.views.projects;
        views.values().map(|p| p.simulation.clone()).find(|v| !v.is_empty()).unwrap_or_default()
    }

    /// A page where a switch joins 24V to 0V with nothing between.
    pub(super) fn shorting_page(&mut self) -> PageId {
        self.run("newpage", json!({"title": "Short"}));
        let page = *doc(&mut self.h).page_order().last().unwrap();
        self.show(page);
        self.run("place", json!({"symbol": "sel", "at": [100.0, 200.0], "tag": "S97"}));
        self.arrow_over(page, "24V", "S97", "13", 235.0);
        self.arrow_under(page, "0V", "S97", "14", 165.0);
        page
    }
}

/// Where the switch of [`Stage::shorting_page`] is.
pub(super) const SHORT: [f64; 2] = [100.0, 200.0];

/// Run alone has the incoming lines live, says what it feeds them with, and shows flow, potentials and figures.
#[test]
fn run_alone_feeds_what_the_drawing_leaves_open() {
    let mut s = Stage::new(Theme::DARK);
    s.says_no_supply();
    let page = s.page("Power distribution");
    s.enter();
    s.h.get_by_label("Run").click();
    s.wait(1);
    assert!(s.is_live(page), "live down to the main switch");
    s.h.get_by_label("Fed with 400/230 V 3~ 50 Hz: the drawing does not say it");
    let shows = s.h.state().simulation_shows();
    assert!(shows.flow && shows.potentials && shows.figures);
    s.press_ribbon(SimulationRun::AllOff);
    assert_eq!((s.state("-Q03"), s.state("-Q11")), (Some(State::Off), Some(State::Off)));
    assert!(s.is_live(page), "the incoming lines are ahead of every switch");
    s.h.get_all_by_label("All on").last().unwrap().click();
    s.wait(1);
    assert_eq!((s.state("-Q03"), s.state("-Q11")), (Some(State::On), Some(State::On)));
}

/// What is put on a list before Run is there on every page, with how it stands once the circuit runs, and Run adds nothing to it.
#[test]
fn a_thing_put_on_watch_before_run_is_read_from_another_page() {
    let mut s = Stage::new(Theme::DARK);
    s.page("Control");
    s.enter();
    s.list(COIL);
    s.tick("Watch");
    s.close();
    s.list(BREAKER);
    s.tick("Operate");
    s.close();
    assert_eq!((s.kept_view().operate.len(), s.kept_view().watch.len()), (1, 1));
    s.press_ribbon(SimulationRun::Run);
    s.press_ribbon(SimulationRun::AllOn);
    assert_eq!((s.kept_view().operate.len(), s.kept_view().watch.len()), (1, 1), "Run puts nothing on a list");
    s.click(START);
    s.wait(3);
    s.page("Field");
    s.h.get_by_label("-K01, Pump contactor");
    s.h.get_by_label("pulled in");
    // Worked from here, on the page Control.
    s.h.get_by_role_and_label(eframe::egui::Role::CheckBox, "-Q03").click();
    s.wait(3);
    assert_eq!((s.state("-Q03"), s.state("-K01")), (Some(State::Off), Some(State::Off)));
    s.h.get_by_label("out");

    s.restart();
    s.enter();
    assert!(s.has("-K01, Pump contactor") && s.has("-Q03, Control circuit breaker"), "there after a restart, before Run");
    s.choose(Card::Watch, "Clear");
    assert!(!s.has("-K01, Pump contactor") && s.has("-Q03, Control circuit breaker"));
}

#[test]
fn a_tick_puts_a_wire_on_watch_and_takes_it_off() {
    let mut s = Stage::new(Theme::DARK);
    s.page("Control");
    s.enter();
    s.run_fed();
    s.list(WIRE);
    s.tick("Watch");
    assert_eq!(s.kept_view().watch.len(), 1);
    s.tick("Watch");
    assert_eq!(s.kept_view().watch.len(), 0);
}

/// Drawn round the breaker, the stop button and the start button on Control.
#[test]
fn a_frame_round_three_devices_puts_them_on_watch() {
    let mut s = Stage::new(Theme::DARK);
    s.page("Control");
    s.enter();
    s.frame_the_buttons();
    s.tick("Watch");
    let things = s.kept_view().watch.len();
    assert!(things >= 3, "{things}");
    for name in ["-Q03, Control circuit breaker", "-S01, Stop", "-S02, Start"] {
        assert!(s.has(name), "{name}");
    }
}

/// A short trips what is ahead of it at once. It is on Check, still when it is over, until it is cleared.
#[test]
fn a_short_is_still_to_be_read_once_it_is_over() {
    let mut s = Stage::new(Theme::DARK);
    s.shorting_page();
    s.enter();
    s.run_fed();
    s.wait(1);
    let wrong = |s: &Stage| s.h.query_all_by_label_contains("short").count();
    assert_eq!(wrong(&s), 0);
    s.click(SHORT);
    s.wait(1);
    assert!(wrong(&s) > 0, "in Check and in the line over the page");
    s.click(SHORT);
    s.press_ribbon(SimulationRun::MendAll);
    s.wait(1);
    let says = |s: &Stage| s.h.query_all_by_label_contains("\u{2013} ").count();
    assert!(wrong(&s) > 0 && says(&s) > 0, "over, with from when to when");
    assert!(s.h.query_by_label("1 more").is_none(), "nothing in the line over the page");
    s.choose(Card::Check, "Clear");
    assert_eq!(says(&s), 0);
    s.h.get_by_label("Nothing is wrong, on any page.");
}

/// Simulation has its own four cards in place of those about what is selected, over the agent's, and folding them leaves those as they were.
#[test]
fn the_cards_of_a_trial_are_the_shells_own() {
    let mut s = Stage::new(Theme::DARK);
    s.page("Control");
    s.h.state_mut().open_card(Card::Page);
    s.enter();
    let heads = |s: &Stage| {
        let slots = s.h.state().shell.slots.expect("a frame was drawn");
        Card::ALL.into_iter().filter(|c| !c.is_navigation() && slots.card_heads[c.index()].is_positive()).collect::<Vec<Card>>()
    };
    let own = |c: &[Card]| [c, &[Card::Agent]].concat();
    assert_eq!(heads(&s), own(&Card::SIMULATION));
    s.act_none(Column::Right);
    assert!(Card::SIMULATION.into_iter().all(|c| !s.h.state().card_is_open(c)));
    assert!(s.h.state().card_is_open(Card::Page), "open in Draw still");
    s.h.state_mut().set_card_on(Card::Script, false);
    s.wait(1);
    assert_eq!(heads(&s), own(&[Card::Operate, Card::Watch, Card::Check]));
}

impl Stage {
    fn act_none(&mut self, side: Column) {
        self.h.state_mut().toggle_side(side);
        self.wait(1);
    }

    /// Drags a frame on the page.
    pub(super) fn frame(&mut self, from: [f64; 2], to: [f64; 2]) {
        let (from, to) = (self.screen(from), self.screen(to));
        self.hover(from);
        self.button(from, PointerButton::Primary, true);
        self.hover(from.lerp(to, 0.5));
        self.hover(to);
        self.button(to, PointerButton::Primary, false);
        self.wait(1);
    }

    /// Drags a frame round the breaker, the stop button and the start button of "Control", which stand in one line.
    pub(super) fn frame_the_buttons(&mut self) {
        let at = [BREAKER, STOP, START].map(|x| x.at(self));
        let edge = |of: fn(f64, f64) -> f64, i: usize| at.iter().map(|p| p[i]).reduce(of).unwrap();
        self.frame([edge(f64::min, 0) - 13.0, edge(f64::max, 1) + 12.0], [edge(f64::max, 0) + 13.0, edge(f64::min, 1) - 11.0]);
    }

    /// A breaker tripped by hand.
    pub(super) fn trip(&mut self, tag: &str) {
        self.act(tag, Act::Trip);
    }
}
