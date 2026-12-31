//! How finely the circuit on the screen is worked out, set in Settings, as "When the computer can't keep up" in `docs/user/simulation.md` has it.

use ecad_app::commands::ribbon::SimulationRun;
use ecad_app::settings::{Section, drawing::CALCULATION_STEP, search};
use ecad_simulation::run::State;
use ecad_widgets::Theme;
use egui_kittest::kittest::Queryable;

use super::stage::{START, Stage};
use crate::common::by_id;

impl Stage {
    /// Picks `ms` in Settings, and goes back to the circuit.
    fn calculate_in(&mut self, ms: u32) {
        self.h.state_mut().open_settings(Section::Drawing);
        self.h.run_steps(4);
        self.h.get(by_id(&format!("{CALCULATION_STEP}.{ms} ms"))).click();
        self.h.run_steps(3);
        assert_eq!(self.h.state().shell.state.calculated_in_ms, ms);
        self.h.state_mut().close_settings();
        self.h.run_steps(4);
    }

    fn says_steps(&self) -> bool {
        self.h.query_all_by_label_contains("steps of").next().is_some()
    }
}

/// Picked while the circuit runs, it counts from the next step on, and nothing begins anew. A click on the start button is as long as before.
#[test]
fn a_click_starts_the_pump_in_the_longest_step_and_a_longer_one_than_usual_is_told() {
    let mut s = Stage::new(Theme::DARK);
    s.page("Control");
    s.enter();
    s.run_fed();
    // Those between are tried without a window, in `ecad-engine`.
    for ms in [50, 5] {
        s.calculate_in(ms);
        assert!(s.h.state().is_simulating());
        s.click(START);
        s.wait(5);
        assert_eq!(s.state("-K01"), Some(State::PulledIn), "steps of {ms} ms");
        assert_eq!(s.says_steps(), ms != 5, "steps of {ms} ms");
        s.press_ribbon(SimulationRun::AllOff);
        s.wait(5);
        assert_eq!(s.state("-K01"), Some(State::Off), "steps of {ms} ms");
        s.press_ribbon(SimulationRun::AllOn);
        s.wait(5);
    }
}

#[test]
fn it_is_found_by_what_a_person_would_look_for() {
    for words in ["simulation speed", "slow", "calculation step"] {
        let found = search::find(words);
        assert!(found.iter().any(|f| f.section == Section::Drawing && f.label == "Calculation step"), "{words}: {found:?}");
    }
}

#[test]
#[ignore = "slow: draws the window again and again, for a person to look at"]
fn pictures_of_the_calculation_step() {
    let Some(to) = std::env::var_os("ECAD_STEP_PICTURES").map(std::path::PathBuf::from) else { return };
    std::fs::create_dir_all(&to).unwrap();
    for (theme, name) in [(Theme::DARK, "dark"), (Theme::LIGHT, "light")] {
        let mut s = Stage::new(theme);
        s.page("Control");
        s.enter();
        s.run_fed();
        s.calculate_in(20);
        s.aside();
        s.wait(2);
        s.take(&to, &format!("2-tile-{name}"));
        s.h.state_mut().open_settings(Section::Drawing);
        s.h.run_steps(10);
        s.take(&to, &format!("1-setting-{name}"));
    }
}
