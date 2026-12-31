//! A test pulse at a PLC input on the demo project: Check and the input's own list say why it is off (docs/user/simulation.md, "Test pulses").

use ecad_app::commands::ribbon::SimulationRun;
use ecad_widgets::Theme;
use eframe::egui::PointerButton;
use egui_kittest::kittest::Queryable;
use serde_json::json;

use super::stage::Stage;

/// How many places on the screen say `words`.
fn says(s: &Stage, words: &str) -> usize {
    s.h.query_all_by_label_contains(words).count()
}

#[test]
fn an_input_says_which_pulse_it_waits_for() {
    let mut s = Stage::new(Theme::DARK);
    let page = s.plc_page();
    s.run("testpulse", json!({"device": "-A92", "channel": 1, "use": "expects", "name": "T1"}));
    s.enter();
    s.show(page);
    s.press_ribbon(SimulationRun::Run);
    s.press_ribbon(SimulationRun::AllOn);
    s.wait(2);
    let nobody = "input 1 expects T1, and nothing on the drawing says that it gives it";
    let before = says(&s, nobody);
    assert!(before > 0, "in Check");
    let at = s.pin(page, "A92", "2");
    s.click_with(at, PointerButton::Secondary);
    s.wait(1);
    s.h.get_by_label("Why is it off?").click();
    s.wait(1);
    assert_eq!(says(&s, nobody), before + 1, "in the list of the input too");
}
