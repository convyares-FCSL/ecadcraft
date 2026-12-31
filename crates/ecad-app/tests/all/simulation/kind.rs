//! A kind given to devices with symbols of a person's own, by the form alone, as "Tell it what your own symbols are" in
//! `docs/user/simulation.md` has it.

use ecad_app::commands::ribbon::SimulationRun;
use ecad_app::shell::Tab;
use ecad_app::simulation::graph::GraphFile;
use ecad_app::simulation::script::Kept;
use ecad_model::PageId;
use ecad_simulation::run::State;
use ecad_simulation::script::Script;
use ecad_simulation::setup::kinds::{FunctionKind, Of};
use ecad_widgets::Theme;
use eframe::egui::{Key, PointerButton, Role};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};

use super::stage::Stage;
use crate::pages::project_panel::{doc, head};

/// On the page "Safety", the middle of the safety relay, of the two emergency stops and of the reset button.
pub(super) const RELAY: [f64; 2] = [205.0, 170.0];
pub(super) const STOP: [f64; 2] = [190.0, 217.5];
const RESET: [f64; 2] = [95.0, 200.0];

/// What the safety relay is, when all of it is said.
pub(super) const RELAY_KIND: &str = r#"{ "symbol": "safety_relay_31", "is": "safety_relay", "supply": ["A1", "A2"],
    "channels": [["S11", "S12"], ["S21", "S22"]], "reset": ["S34", "S12"],
    "ways": [{ "pole": "no", "points": ["13", "14"] }, { "pole": "no", "points": ["23", "24"] }, { "pole": "nc", "points": ["41", "42"] }] }"#;
pub(super) const STOP_KIND: &str =
    r#"{ "symbol": "estop_2nc", "is": "switch", "ways": [{ "pole": "nc", "points": ["11", "12"] }, { "pole": "nc", "points": ["21", "22"] }] }"#;

pub(super) fn line(a: [f64; 2], b: [f64; 2]) -> Value {
    json!({"kind": "line", "a": a, "b": b})
}

pub(super) fn outline(corners: [[f64; 2]; 4]) -> Value {
    json!({"kind": "polyline", "vertices": corners, "closed": true})
}

impl Stage {
    pub(super) fn own_symbol(&mut self, name: &str, key: &str, prefix: &str, graphics: &[Value], points: &[(&str, f64, f64)], tag: [f64; 2]) {
        let points: Vec<Value> = points.iter().map(|(label, x, y)| json!({"key": label, "label": label, "at": [x, y]})).collect();
        self.run(
            "symbolnew",
            json!({"name": name, "key": key, "graphics": graphics, "points": points, "defaults": {"prefix": prefix, "description": name},
                "slots": [{"text": "tag", "at": tag, "h": "right", "v": "middle", "rotation": 0}]}),
        );
    }

    /// A page with a safety relay and an emergency stop, both with symbols of a person's own, before two contactors in line. The reset goes
    /// through a contact of each contactor that is closed while it is out. A second emergency stop is drawn and not wired.
    pub(super) fn safety_page(&mut self) -> PageId {
        self.run("newpage", json!({"title": "Safety"}));
        let page = *doc(&mut self.h).page_order().last().unwrap();
        self.show(page);
        let over = [("A1", -45.0), ("S11", -30.0), ("S12", -20.0), ("S21", -10.0), ("S22", 0.0), ("13", 15.0), ("23", 35.0), ("41", 50.0)];
        let under = [("A2", -45.0), ("S34", -20.0), ("14", 15.0), ("24", 35.0), ("42", 50.0)];
        let points: Vec<_> = over.iter().map(|(l, x)| (*l, *x, 20.0)).chain(under.iter().map(|(l, x)| (*l, *x, -20.0))).collect();
        let mut graphics = vec![outline([[-50.0, -15.0], [55.0, -15.0], [55.0, 15.0], [-50.0, 15.0]])];
        graphics.extend(points.iter().map(|(_, x, y)| line([*x, *y], [*x, y - 5.0 * y.signum()])));
        self.own_symbol("Safety relay", "safety_relay_31", "K", &graphics, &points, [-52.0, 0.0]);
        let stop = [("11", -15.0), ("12", -5.0), ("21", 5.0), ("22", 15.0)].map(|(l, x)| (l, x, -10.0));
        let mut graphics = vec![outline([[-20.0, -5.0], [20.0, -5.0], [20.0, 5.0], [-20.0, 5.0]])];
        graphics.extend(stop.iter().map(|(_, x, y)| line([*x, *y], [*x, 0.0])));
        graphics.extend([
            line([-16.0, 0.0], [-5.0, 0.0]),
            line([4.0, 0.0], [15.0, 0.0]),
            line([0.0, 5.0], [0.0, 9.0]),
            line([-6.0, 9.0], [6.0, 9.0]),
        ]);
        self.own_symbol("Emergency stop", "estop_2nc", "S", &graphics, &stop, [-22.0, 0.0]);

        self.run("place", json!({"symbol": "safety_relay_31", "at": [200.0, 170.0], "tag": "K94"}));
        self.run("place", json!({"symbol": "estop_2nc", "at": [185.0, 217.5], "tag": "S94"}));
        self.run("place", json!({"symbol": "estop_2nc", "at": [330.0, 217.5], "tag": "S95"}));
        for (relay, stop) in [("S11", "11"), ("S12", "12"), ("S21", "21"), ("S22", "22")] {
            let (from, to) = (self.pin(page, "K94", relay), self.pin(page, "S94", stop));
            self.run("wire", json!({"points": [from, to]}));
        }
        for label in ["A1", "13", "23"] {
            self.arrow_over(page, "24V", "K94", label, 240.0);
        }
        self.arrow_under(page, "0V", "K94", "A2", 95.0);
        for (tag, output) in [("K95", "14"), ("K96", "24")] {
            let from = self.pin(page, "K94", output);
            self.run("place", json!({"symbol": "coil", "at": [from[0], 125.0], "tag": tag}));
            let to = self.pin(page, tag, "A1");
            self.run("wire", json!({"points": [from, to]}));
            self.arrow_under(page, "0V", tag, "A2", 95.0);
        }
        // The reset: from S12 through its button and the two contacts to S34.
        self.run("place", json!({"symbol": "pbno", "at": RESET, "tag": "S96"}));
        let mut last = self.pin(page, "S96", "14");
        for (tag, y) in [("K95", 170.0), ("K96", 140.0)] {
            self.run("place", json!({"symbol": "nc", "at": [RESET[0], y], "tag": tag}));
            let [over, under] = [self.low_or_high(page, tag, y, true), self.low_or_high(page, tag, y, false)];
            self.run("wire", json!({"points": [last, over]}));
            last = under;
        }
        let s34 = self.pin(page, "K94", "S34");
        self.run("wire", json!({"points": [last, [last[0], 115.0], [s34[0], 115.0], s34]}));
        let (over, s12) = (self.pin(page, "S96", "13"), self.pin(page, "K94", "S12"));
        self.run("wire", json!({"points": [over, [over[0], 225.0], [140.0, 225.0], [140.0, 200.0], [s12[0], 200.0]]}));
        page
    }

    /// Where the contact of `tag` that is drawn round `y` has its upper or its lower point.
    fn low_or_high(&mut self, page: PageId, tag: &str, y: f64, is_high: bool) -> [f64; 2] {
        let d = doc(&mut self.h);
        let shown = |c| ecad_electrical::devices::tags::tag_shown_of(&d, c).is_some_and(|t| t.trim_start_matches('-') == tag);
        let device = *d.devices().keys().find(|c| shown(**c)).unwrap();
        let all = d.connection_points_of(device).filter_map(|(t, _)| ecad_model::connectivity::derive::connection_point_position(&d, page, t));
        let near = all.filter(|p| (p.x - RESET[0]).abs() < 1.0 && (p.y - y).abs() < 15.0);
        let at = near.max_by(|a, b| if is_high { a.y.total_cmp(&b.y) } else { b.y.total_cmp(&a.y) }).unwrap();
        [at.x, at.y]
    }

    /// Opens the form for what is drawn at `at`, by the first line of its right-click list.
    pub(super) fn open_form(&mut self, at: impl super::stage::Place) {
        self.click_with(at, PointerButton::Secondary);
        self.wait(1);
        self.h.get_by_role_and_label(Role::Row, "Give it a kind\u{2026}").click();
        self.wait(1);
    }

    /// Picks `option` in the field called `field`.
    pub(super) fn pick(&mut self, field: &str, option: &str) {
        self.h.get_by_label(field).click();
        self.wait(1);
        self.h.get_all_by_role_and_label(Role::Button, option).last().expect("it is in the list").click();
        self.wait(1);
    }

    /// Whether **Use** can be pressed.
    fn can_use(&self) -> bool {
        !self.h.get_by_role_and_label(Role::Button, "Use").accesskit_node().is_disabled()
    }

    fn use_it(&mut self) {
        assert!(self.can_use());
        self.h.get_by_role_and_label(Role::Button, "Use").click();
        self.wait(1);
        // The trial began again.
        self.press_ribbon(SimulationRun::AllOn);
        self.wait(1);
    }

    fn says(&self, words: &str) -> bool {
        self.h.query_all_by_label_contains(words).next().is_some()
    }

    /// What the project's symbol called `name` says it is.
    fn stored(&mut self, name: &str) -> Option<FunctionKind> {
        let d = doc(&mut self.h);
        d.definitions().values().filter(|d| d.name.as_str() == name).find_map(|d| d.behaviour.main.kind)
    }

    /// The kinds of the settings: what each is for, and what it is.
    fn kinds(&mut self) -> Vec<(Of, FunctionKind)> {
        let mut kinds = Vec::new();
        self.keep(|v| kinds = v.setup.kinds.iter().map(|k| (k.of.clone(), k.is)).collect());
        kinds
    }
}

impl Stage {
    /// A page with a selector of two contacts and a valve, both with symbols of a person's own.
    pub(super) fn own_page(&mut self) -> PageId {
        self.run("newpage", json!({"title": "Own symbols"}));
        let page = *doc(&mut self.h).page_order().last().unwrap();
        self.show(page);
        let points = [("13", -10.0, 15.0), ("14", -10.0, -15.0), ("23", 10.0, 15.0), ("24", 10.0, -15.0)];
        let mut graphics = vec![outline([[-15.0, -10.0], [15.0, -10.0], [15.0, 10.0], [-15.0, 10.0]])];
        graphics.extend(points.iter().map(|(_, x, y)| line([*x, *y], [*x, y / 3.0])));
        self.own_symbol("Pump selector", "sel_own", "S", &graphics, &points, [-17.0, 0.0]);
        let points = [("A1", 0.0, 10.0), ("A2", 0.0, -10.0)];
        let mut graphics = vec![outline([[-7.5, -5.0], [7.5, -5.0], [7.5, 5.0], [-7.5, 5.0]])];
        graphics.extend([line([0.0, 10.0], [0.0, 5.0]), line([0.0, -10.0], [0.0, -5.0]), line([-7.5, -5.0], [7.5, 5.0])]);
        self.own_symbol("Water valve", "valve_own", "Y", &graphics, &points, [-9.0, 0.0]);
        self.run("place", json!({"symbol": "sel_own", "at": [100.0, 170.0], "tag": "S97"}));
        self.run("place", json!({"symbol": "valve_own", "at": [200.0, 170.0], "tag": "Y97"}));
        page
    }
}

#[test]
fn a_grey_safety_relay_works_once_its_kind_is_given_by_the_form_alone() {
    let mut s = Stage::new(Theme::DARK);
    let page = s.safety_page();
    let before = doc(&mut s.h);
    s.enter();
    s.show(page);
    s.run_fed();
    assert!(s.says("-K94: nothing says what it does") && s.says("Behind it is dead: -K95, -K96"));
    // Why a contactor is off leads to the form too.
    s.click_with([215.0, 125.0], PointerButton::Secondary);
    s.wait(1);
    s.h.get_by_label("Why is it off?").click();
    s.wait(1);
    s.h.get_by_role_and_label(Role::Link, "Give it a kind\u{2026}").click();
    s.wait(1);
    assert!(s.says("What is -K94?"));
    s.h.key_press(Key::Escape);
    s.wait(1);

    s.open_form(RELAY);
    assert!(s.says("Filled in from the marks of its points. Check it."));
    // Its marks say one point of the reset, and its wires the other.
    assert!(s.can_use() && s.says("Joined: 41-42"));
    s.h.get_by_label("Alternative").click();
    s.wait(1);
    assert!(s.says("Joined: 13-14, 23-24") && s.says("Apart: 41-42"));
    s.use_it();
    s.open_form(STOP);
    s.use_it();
    assert_eq!([s.stored("Safety relay"), s.stored("Emergency stop")], [Some(FunctionKind::SafetyRelay), Some(FunctionKind::Switch)]);
    assert!(s.kinds().is_empty(), "the settings hold none of it");
    let after = head(&mut s.h);

    let contactors = |s: &mut Stage| ["-K95", "-K96"].map(|k| s.state(k));
    assert_eq!((s.state("-K94"), contactors(&mut s)), (Some(State::WaitsForReset), [Some(State::Off); 2]));
    s.click(RESET);
    s.wait(3);
    assert_eq!((s.state("-K94"), contactors(&mut s)), (Some(State::On), [Some(State::PulledIn); 2]));
    s.click(STOP);
    s.wait(3);
    assert_eq!(contactors(&mut s), [Some(State::Off); 2]);

    assert_eq!(head(&mut s.h), after, "trying it is no step");

    s.restart();
    s.enter();
    s.show(page);
    s.press_ribbon(SimulationRun::Run);
    s.press_ribbon(SimulationRun::AllOn);
    s.wait(1);
    assert_eq!(s.state("-K94"), Some(State::WaitsForReset), "it is there next time");
    s.press_ribbon(SimulationRun::Stop);
    for _ in 0..2 {
        s.run("undo", json!({}));
    }
    assert_eq!(doc(&mut s.h), before, "one step each");
}

#[test]
fn a_wrong_point_is_refused_at_its_field() {
    let mut s = Stage::new(Theme::LIGHT);
    let page = s.safety_page();
    s.enter();
    s.show(page);
    s.run_fed();
    s.open_form(RELAY);
    // A reset is two points that a button joins, or one that a voltage comes to; a feedback loop is always two.
    s.pick("Reset, 1", "\u{2014}");
    assert!(s.can_use() && !s.says("Pick both points."));
    s.pick("Reset, 1", "S12");
    s.pick("Feedback loop, 1", "S11");
    assert!(!s.can_use() && s.says("Pick both points."));
    s.pick("Feedback loop, 1", "\u{2014}");
    s.pick("Contact 1, point 2", "13");
    assert!(s.says("13 is picked twice.") && !s.can_use());
    s.pick("Contact 1, point 2", "14");
    // The points of a channel are not the feedback loop's as well.
    s.pick("Feedback loop, 1", "S11");
    s.pick("Feedback loop, 2", "S12");
    assert!(!s.can_use());
    s.pick("Feedback loop, 1", "\u{2014}");
    s.pick("Feedback loop, 2", "\u{2014}");
    assert!(s.can_use());
    s.h.get_by_label("Cancel").click();
    s.wait(1);
    assert!(s.kinds().is_empty());
}

#[test]
fn a_kind_is_for_every_device_with_the_symbol_or_for_one() {
    let mut s = Stage::new(Theme::DARK);
    let page = s.safety_page();
    s.enter();
    s.show(page);
    s.run_fed();
    s.open_form(STOP);
    assert!(s.says("Stored with the symbol, in the project"));
    s.h.get_by_label("Only -S94").click();
    s.wait(1);
    assert!(s.says("not in the project"));
    let before = head(&mut s.h);
    s.use_it();
    assert_eq!([s.state("-S94"), s.state("-S95")], [Some(State::Off), Some(State::Unknown)]);
    assert_eq!((s.kinds().len(), head(&mut s.h)), (1, before));
    s.tab(Tab::Manage);
    s.part("Settings");
    assert!(s.says("Switch or emergency stop"));
    s.tab(Tab::Live);
    s.show(page);
    s.click_with(STOP, PointerButton::Secondary);
    s.wait(1);
    s.h.get_by_label("Change its kind\u{2026}").click();
    s.wait(1);
    s.h.get_by_label("Every device with this symbol (2)").click();
    s.wait(1);
    s.use_it();
    assert_eq!([s.state("-S94"), s.state("-S95")], [Some(State::Off); 2]);
    assert!(s.kinds().is_empty() && s.stored("Emergency stop") == Some(FunctionKind::Switch));
}

#[test]
fn a_kind_that_a_test_brings_is_taken_over() {
    let mut s = Stage::new(Theme::DARK);
    let page = s.safety_page();
    s.enter();
    s.show(page);
    let test = format!(
        r#"{{ "format": "ecad-test/1", "test": "Safety", "setup": {{ "kinds": [{RELAY_KIND}, {STOP_KIND}] }}, "steps": [{{ "wait_ms": 10 }}] }}"#
    );
    assert!(s.h.state_mut().take_test(&test));
    s.run_fed();
    assert_eq!(s.state("-K94"), Some(State::WaitsForReset));
    s.click_with(RELAY, PointerButton::Secondary);
    s.wait(1);
    s.h.get_by_label("Change its kind\u{2026}").click();
    s.wait(1);
    assert!(s.says("The test \"Safety\" says this."));
    s.h.get_by_label("Take it over").click();
    s.wait(1);
    assert!(s.kinds().is_empty() && s.stored("Safety relay") == Some(FunctionKind::SafetyRelay));
    s.press_ribbon(SimulationRun::DeleteTest);
}

#[test]
fn one_test_goes_out_with_the_settings_it_needs() {
    let mut s = Stage::new(Theme::DARK);
    let page = s.safety_page();
    s.enter();
    s.show(page);
    s.setup(&format!(r#"{{ "supply": "400/230 V 3~ 50 Hz", "kinds": [{RELAY_KIND}, {STOP_KIND}] }}"#));
    let steps = r#"{ "do": "press", "what": "-S96" }, { "wait_ms": 100 }, { "do": "let_go", "what": "-S96" },
        { "check": "-K95", "is": "on", "within_ms": 200 }"#;
    let test = format!(r#"{{ "format": "ecad-test/1", "test": "It starts", "steps": [{steps}] }}"#);
    assert!(s.h.state_mut().take_test(&test));
    let path = s.file("starts.json");
    s.h.state_mut().save_test(Kept::Test, &path);
    let saved = Script::from_json(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!((saved.setup.kinds.len(), saved.setup.supply.is_some()), (2, true));

    // Loaded where it came from it is the same test, and nothing is asked.
    s.h.state_mut().load_test(&path);
    s.wait(1);
    assert!(!s.says("Tests that are there already"));
    let names = |s: &Stage| s.h.state().shell.views.projects.values().map(|v| v.simulated_tests.tests.len()).sum::<usize>();
    assert_eq!(names(&s), 1);

    // Where there are no settings it does the same.
    s.press_ribbon(SimulationRun::DeleteTest);
    s.setup("{}");
    s.h.state_mut().load_test(&path);
    s.wait(1);
    s.h.state_mut().run_test();
    s.wait(1);
    s.run_out();
    assert!(s.outcome().passed);
}

#[test]
fn the_graph_stays_after_stop_until_the_next_run_with_its_columns_as_shown() {
    let mut s = Stage::new(Theme::DARK);
    s.page("Control");
    s.enter();
    s.run_fed();
    s.add_to_graph(super::stage::START, "Graph: on or off");
    s.add_to_graph(super::stage::COIL, "Graph: on or off");
    s.click(super::stage::START);
    s.wait(5);
    let csv = |s: &mut Stage| {
        let path = s.file("graph.csv");
        s.h.state_mut().save_graph(GraphFile::Csv, &path);
        std::fs::read_to_string(path).expect("a file was written")
    };
    s.press_ribbon(SimulationRun::Pause);
    let running = csv(&mut s);
    s.press_ribbon(SimulationRun::Stop);
    assert!(!s.h.state().is_simulating() && s.says("The circuit is not running"));
    assert_eq!(csv(&mut s), running);

    // The other way round on the graph, and so in the table: each line has the same figures.
    s.keep(|v| v.graph.reverse());
    s.wait(1);
    let turned = |text: &str| -> Vec<String> {
        let cells = |l: &str| l.split(',').map(str::to_string).collect::<Vec<_>>();
        text.trim_start_matches('\u{feff}').lines().map(cells).map(|c| [&c[0], &c[2], &c[1]].map(String::as_str).join(",")).collect()
    };
    let now = csv(&mut s);
    assert!(now.contains("'-K01 (0/1),'-S02 (0/1)"), "{now}");
    assert_eq!(turned(&now), running.trim_start_matches('\u{feff}').lines().collect::<Vec<_>>());

    s.press_ribbon(SimulationRun::Run);
    assert!(!s.says("The circuit is not running"));
    assert!(csv(&mut s).lines().count() < running.lines().count(), "it begins anew");
}
