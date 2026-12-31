//! The tiles over the page and the rows under them, as "Over the page" in `docs/user/simulation.md` has it: what each state is called, what waits for the
//! person, that nothing is said twice, and what a screen reader is told.

use std::time::Duration;

use ecad_app::commands::ribbon::{PlcLinkRun, SimulationRun};
use ecad_app::shell::cards::Card;
use ecad_canvas::geom::Vec2;
use ecad_plc_link::plc::PlcState;
use ecad_plc_link::value::Value;
use ecad_simulation::run::Act;
use ecad_widgets::{Theme, live};
use eframe::egui::{Role, vec2};
use egui_kittest::kittest::{NodeT, Queryable};

use super::cards::SHORT;
use super::plc_link::Rig;
use super::stage::{Stage, WHOLE};
use crate::common::shots;

const PUT_AWAY: &str = "Do not say it again until the next Run";

impl Stage {
    /// How often the window says just this. What a screen reader was told last does not count.
    pub(super) fn count(&self, words: &str) -> usize {
        self.h.query_all_by_label(words).filter(|n| n.accesskit_node().live() == eframe::egui::accesskit::Live::Off).count()
    }

    fn put_away(&mut self) {
        self.h.get_all_by_label(PUT_AWAY).next().expect("a cross").click();
        self.wait(1);
    }

    fn told(&self) -> String {
        live::last(&self.h.ctx).unwrap_or_default()
    }

    /// Something else was told last.
    fn tell_other(&self) {
        live::announce(&self.h.ctx, "other");
    }

    fn at(&self, corner: [f64; 2]) -> eframe::egui::Pos2 {
        self.h.state().cad.canvas.xf.expect("a page is shown").to_screen(Vec2::new(corner[0], corner[1]))
    }
}

#[test]
fn the_tile_of_the_circuit_has_its_state_and_the_ribbon_alone_runs_it() {
    let mut s = Stage::new(Theme::DARK);
    s.page("Control");
    s.enter();
    assert_eq!((s.count("Not running"), s.count("Press Run to try it"), s.count("Run it"), s.count("PLC")), (1, 1, 0, 0), "no PLC is set up");
    s.press_ribbon(SimulationRun::Run);
    assert_eq!((s.count("Running"), s.count("Not running")), (1, 0));
    s.press_ribbon(SimulationRun::Pause);
    assert_eq!((s.count("Paused"), s.count("Running"), s.count("Press Run to go on")), (1, 0, 1));
    s.press_ribbon(SimulationRun::Cut);
    assert_eq!((s.count("Click a wire to cut it, or a cut to mend it"), s.count("Esc ends this")), (1, 1));
    s.press_ribbon(SimulationRun::Cut);
    s.press_ribbon(SimulationRun::Run);
    s.lag(Duration::ZERO);
    assert_eq!((s.count("Can't keep up"), s.count("×0.05 of ×1")), (1, 1));
    s.lag(WHOLE);
    s.h.state_mut().load_test(super::script::PUMP);
    s.wait(1);
    s.h.state_mut().run_test();
    s.wait(3);
    assert_eq!((s.count("Testing"), s.count("The test works the circuit until it ends")), (1, 1));
}

#[test]
fn what_tripped_is_in_the_tile_and_why_in_its_row() {
    let mut s = Stage::new(Theme::DARK);
    s.shorting_page();
    s.enter();
    s.run_fed();
    s.wait(1);
    s.click(SHORT);
    s.wait(1);
    assert_eq!((s.count("Short circuit"), s.count("Tripped")), (1, 0), "no breaker is in the way");
    assert!(s.h.query_all_by_label_contains("with no breaker in the way: shut down. Find the cause").next().is_some());
    s.click(SHORT);
    s.press_ribbon(SimulationRun::MendAll);
    s.wait(1);
    assert_eq!((s.count("Running"), s.count("Tripped"), s.count("Short circuit")), (1, 0, 0));
}

#[test]
fn three_rows_stand_there_and_the_rest_leads_to_check() {
    let mut s = Stage::new(Theme::DARK);
    s.says_no_supply();
    s.page("Control");
    s.enter();
    s.press_ribbon(SimulationRun::Run);
    let page = [s.at([0.0, 0.0]), s.at([100.0, 100.0])];
    assert_eq!(s.count("Fed with 400/230 V 3~ 50 Hz"), 1);
    for tag in ["-Q02", "-Q11", "-Q03", "-F11"] {
        s.act(tag, Act::Trip);
    }
    s.wait(1);
    // A row each for three of the four.
    let rows = s.count("tripped by hand. Click it to reset it");
    assert_eq!((rows, s.count("Tripped"), s.count("and 2 more")), (3, 1, 1));
    assert_eq!(s.count("Fed with 400/230 V 3~ 50 Hz"), 0, "the gravest are first");
    assert_eq!([s.at([0.0, 0.0]), s.at([100.0, 100.0])], page, "the page stays where it is");
    s.h.state_mut().set_card_on(Card::Check, false);
    s.wait(1);
    s.h.get_by_label("and 2 more").click();
    s.wait(1);
    assert!(s.h.state().shell.state.card_open.open[Card::Check.index()]);
    s.press_ribbon(SimulationRun::MendAll);
    s.wait(1);
    assert_eq!((s.count("Tripped"), s.count("Fed with 400/230 V 3~ 50 Hz")), (0, 1));

    // Another supply is typed in that row.
    s.h.get_by_role_and_label(Role::Button, "Change").click();
    s.wait(1);
    assert_eq!((s.count("Another supply"), s.count("Fed with 400/230 V 3~ 50 Hz")), (1, 0));
    s.put_away();
    assert_eq!((s.count("Another supply"), s.count("Fed with 400/230 V 3~ 50 Hz")), (0, 1));
    s.put_away();
    assert_eq!(s.count("Fed with 400/230 V 3~ 50 Hz"), 0);
}

#[test]
fn a_row_that_was_put_away_is_there_again_when_it_happens_again() {
    let mut s = Stage::new(Theme::DARK);
    s.page("Control");
    s.enter();
    s.run_fed();
    s.act("-Q11", Act::Trip);
    s.wait(1);
    let row = |s: &Stage| s.count("tripped by hand. Click it to reset it") == 1;
    assert!(row(&s));
    s.put_away();
    assert!(!row(&s));
    assert_eq!(s.count("Tripped"), 1, "the tile still has it");
    s.press_ribbon(SimulationRun::MendAll);
    s.wait(1);
    s.act("-Q11", Act::Trip);
    s.wait(1);
    assert!(row(&s));
}

#[test]
fn a_change_of_state_is_told_and_a_figure_is_not() {
    let mut s = Stage::new(Theme::DARK);
    s.page("Control");
    s.enter();
    s.press_ribbon(SimulationRun::Run);
    assert!(s.told().starts_with("Circuit: Running"), "{}", s.told());
    s.tell_other();
    s.wait(20);
    assert_eq!(s.told(), "other");
    s.act("-Q11", Act::Trip);
    s.wait(1);
    assert!(s.told().starts_with("Circuit: Tripped") && s.told().contains("tripped by hand"), "{}", s.told());

    let mut rig = Rig::whole(Theme::DARK);
    rig.s.tell_other();
    rig.turns(5);
    assert_eq!(rig.s.told(), "other");
    rig.plc.go_away_after(0);
    rig.turns(2);
    assert!(rig.s.told().starts_with("PLC: Lost"), "{}", rig.s.told());
    rig.s.tell_other();
    rig.s.wait(20);
    assert_eq!(rig.s.told(), "other", "not each second that it is lost longer");
}

#[test]
fn the_tile_of_the_plc_has_each_of_its_states_once() {
    let mut rig = Rig::new(Theme::DARK);
    assert_eq!(rig.s.count("PLC"), 0);
    rig.set_up();
    rig.allow();
    rig.close();
    let missing = "2 channels have no variable";
    assert_eq!([rig.s.count("PLC"), rig.s.count("Connected"), rig.s.count(missing), rig.s.count("Go live")], [1, 1, 1, 0]);
    // Both are named with their text, in that row alone.
    let named = rig.s.h.query_all_by_label_contains("Q0.1 ").filter(|n| n.accesskit_node().live() == eframe::egui::accesskit::Live::Off).count();
    assert_eq!(named, 1);
    rig.run(PlcLinkRun::Live);
    rig.turns(3);
    assert_eq!([rig.s.count("LIVE"), rig.s.count("9 of 11 channels"), rig.s.count(missing)], [1, 1, 1]);
    assert_eq!((rig.s.count("Match names"), rig.s.count("a round")), (0, 1), "live has to go off for it");
    rig.s.press_ribbon(SimulationRun::Pause);
    rig.s.wait(1);
    assert_eq!(rig.s.count("Paused"), 2, "both");
    rig.s.press_ribbon(SimulationRun::Run);
    rig.plc.set_state(PlcState::Stopped);
    rig.turns(3);
    assert_eq!([rig.s.count("Stopped"), rig.s.count("Its outputs are off")], [1, 1]);
    rig.plc.set_state(PlcState::Running);
    rig.turns(3);
    rig.cycles(60, 0.1);
    assert_eq!([rig.s.count("10 %"), rig.s.count("of real time"), rig.s.count("The PLC runs slowly")], [1, 1, 1]);
    rig.plc.go_away_after(0);
    rig.turns(3);
    assert_eq!(rig.s.count("Lost"), 1);
}

#[test]
fn an_end_that_left_something_in_the_plc_is_told_until_it_was_read() {
    let mut rig = Rig::whole(Theme::DARK);
    rig.plc.add("GVL_IO.diPumpRuns", Value::Bool(true));
    rig.plc.go_away_after(0);
    rig.turns(2);
    rig.run(PlcLinkRun::Disconnect);
    let title = "The PLC's inputs are NOT all back to 0";
    rig.until(title);
    assert_eq!([rig.s.count(title), rig.s.count("Not connected")], [1, 1]);
    rig.names_page();
    assert!(rig.says(title), "Manage has it too");
    rig.s.tab(ecad_app::shell::Tab::Live);
    rig.s.put_away();
    assert!(!rig.says(title));
}

/// Every state, to be looked at: `dark`, `light`, each at 1920 and at 1280 wide, and in German.
#[test]
#[ignore = "takes pictures to look at: set ECAD_TESTER_SHOTS to a folder"]
fn child_takes_the_pictures_of_the_tiles() {
    let Some(to) = shots() else { return };
    ecad_app::canvas::register_sheet_faces();
    for (theme, word) in [(Theme::DARK, "dark"), (Theme::LIGHT, "light")] {
        let take = |s: &mut Stage, name: &str| {
            for (size, wide) in [(vec2(1920.0, 1080.0), "1920"), (vec2(1280.0, 800.0), "1280")] {
                s.h.set_size(size);
                for language in ["en", "de"] {
                    if language == "de" && theme == Theme::LIGHT {
                        continue;
                    }
                    s.h.state_mut().language_command(&format!("ui.language {language}"));
                    s.h.run_steps(4);
                    s.take(&to, &format!("{name}-{word}-{wide}-{language}"));
                }
                s.h.state_mut().language_command("ui.language en");
            }
            s.h.set_size(vec2(1920.0, 1080.0));
            s.h.run_steps(4);
        };
        let mut s = Stage::new(theme);
        s.says_no_supply();
        s.page("Control");
        s.enter();
        take(&mut s, "01-not-running");
        s.press_ribbon(SimulationRun::Run);
        take(&mut s, "02-running-supply-assumed");
        s.h.get_by_role_and_label(Role::Button, "Change").click();
        s.wait(1);
        take(&mut s, "03-supply-changed");
        s.put_away();
        s.press_ribbon(SimulationRun::Pause);
        s.wait(1);
        take(&mut s, "04-paused");
        s.press_ribbon(SimulationRun::Run);
        s.press_ribbon(SimulationRun::Cut);
        take(&mut s, "05-cutting");
        s.press_ribbon(SimulationRun::Cut);
        s.press_ribbon(SimulationRun::AllOff);
        s.wait(1);
        take(&mut s, "06-all-off");
        s.press_ribbon(SimulationRun::AllOn);
        for tag in ["-Q02", "-Q11", "-Q03", "-F11"] {
            s.act(tag, Act::Trip);
        }
        s.wait(1);
        take(&mut s, "07-tripped-and-more");
        s.press_ribbon(SimulationRun::MendAll);
        s.h.state_mut().load_test(super::script::PUMP);
        s.wait(1);
        s.h.state_mut().run_test();
        s.wait(3);
        take(&mut s, "08-testing");

        let mut s = Stage::new(theme);
        s.shorting_page();
        s.enter();
        s.run_fed();
        s.click(SHORT);
        s.wait(1);
        take(&mut s, "09-short");
        let mut s = Stage::new(theme);
        let page = s.safety_page();
        s.enter();
        s.show(page);
        s.run_fed();
        take(&mut s, "10-dead");

        let mut rig = Rig::new(theme);
        rig.set_up();
        rig.allow();
        rig.close();
        take(&mut rig.s, "20-connected");
        rig.names_page();
        take(&mut rig.s, "21-manage-connected");
        rig.s.tab(ecad_app::shell::Tab::Live);
        rig.s.h.state_mut().choose_workspace(ecad_app::shell::Workspace::Plc);
        rig.s.wait(2);
        take(&mut rig.s, "22-plc-workspace");
        rig.s.enter();
        rig.run(PlcLinkRun::Live);
        rig.turns(3);
        take(&mut rig.s, "23-live-partly");
        rig.names_page();
        take(&mut rig.s, "24-manage-live");

        let mut rig = Rig::whole(theme);
        take(&mut rig.s, "25-live-whole");
        rig.cycles(20, 1.0);
        rig.s.h.set_size(vec2(1920.0, 1080.0));
        rig.s.lag(Duration::ZERO);
        rig.s.take(&to, &format!("26-lags-{word}-1920-en"));
        rig.s.lag(WHOLE);
        rig.cycles(60, 0.1);
        rig.s.act("-Q11", Act::Trip);
        rig.s.wait(1);
        take(&mut rig.s, "27-tripped-and-slow");
        rig.s.press_ribbon(SimulationRun::MendAll);
        rig.run(PlcLinkRun::MatchSpeed);
        rig.cycles(2, 0.1);
        take(&mut rig.s, "28-matched-speed");
        rig.s.press_ribbon(SimulationRun::Pause);
        rig.s.wait(1);
        take(&mut rig.s, "29-plc-paused");
        rig.s.press_ribbon(SimulationRun::Run);
        rig.plc.set_state(PlcState::Stopped);
        rig.turns(3);
        take(&mut rig.s, "30-plc-stopped");
        rig.plc.set_state(PlcState::Running);
        rig.turns(3);
        rig.plc.go_away_after(0);
        rig.turns(3);
        take(&mut rig.s, "31-plc-lost");
        rig.run(PlcLinkRun::Disconnect);
        rig.until("NOT all back to 0");
        take(&mut rig.s, "32-not-put-back");
        rig.s.put_away();
        take(&mut rig.s, "33-not-connected");
    }
}
