//! The slider on the page, on the demo project and on a page of its own, as "Values" in `docs/user/simulation.md` has it.

use ecad_app::commands::ribbon::SimulationRun;
use ecad_canvas::doc::entity_bounds;
use ecad_canvas::geom::Vec2;
use ecad_widgets::Theme;
use eframe::egui::{Key, PointerButton, Pos2, Rect, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

use super::stage::Stage;

impl Stage {
    /// What has this stable id on the page: its name and where it is.
    fn with_id(&self, id: &str) -> Vec<(String, Rect)> {
        let all = self.h.query_all_by(|_| true).filter(|n| n.accesskit_node().author_id() == Some(id));
        // A label has its words as its value.
        all.map(|n| (n.accesskit_node().label().or(n.accesskit_node().value()).unwrap_or_default(), n.rect())).collect()
    }

    pub(super) fn sliders(&self) -> Vec<(String, Rect)> {
        self.with_id("ecad.simulation.slider")
    }

    /// Where the slider of `name` is.
    pub(super) fn slider(&self, name: &str) -> Rect {
        let of = format!("{name} on the page");
        self.sliders().into_iter().find(|(n, _)| *n == of).unwrap_or_else(|| panic!("no {of} in {:?}", self.sliders())).1
    }

    /// The box and the words of its value.
    fn slider_value(&self, name: &str) -> (String, Rect) {
        let of = format!("{name} on the page: ");
        let all = self.with_id("ecad.simulation.slider.value");
        all.into_iter().find_map(|(n, r)| Some((n.strip_prefix(&of)?.to_string(), r))).unwrap_or_else(|| panic!("no value of {name}"))
    }

    /// Takes hold of the slider of `name` at this part of its length and lets go at that one.
    pub(super) fn drag_slider(&mut self, name: &str, from: f32, to: f32) {
        let rect = self.slider(name);
        let at = |part: f32| Pos2::new(rect.left() + rect.width() * part, rect.center().y);
        self.hover(at(from));
        self.button(at(from), PointerButton::Primary, true);
        for i in 1..=4 {
            self.hover(at(from + (to - from) * i as f32 / 4.0));
        }
        self.button(at(to), PointerButton::Primary, false);
        self.h.run_steps(2);
    }

    /// The texts of the page, where they are on the screen.
    fn texts(&self) -> Vec<(String, Rect)> {
        let cad = &self.h.state().cad;
        let (doc, xf) = (cad.session.doc().unwrap(), cad.canvas.xf.unwrap());
        let all = doc.model.iter().filter(|e| e.kind.text().is_some());
        let of = all.map(|e| (format!("{:?}", e.kind.text().unwrap()), entity_bounds(doc, e, 0)));
        of.filter(|(_, b)| !b.is_empty()).map(|(words, b)| (words, Rect::from_two_pos(xf.to_screen(b.min), xf.to_screen(b.max)))).collect()
    }
}

/// How far two boxes are in one another: at most as much as rounding.
fn meets(a: Rect, b: Rect) -> bool {
    let both = a.intersect(b);
    both.width() > 0.1 && both.height() > 0.1
}

/// Terminals stand 20 mm apart, and there is no slider, and no value of one, on another or on a text of the drawing.
#[test]
fn no_slider_meets_another_or_a_text_on_the_plc_pages_of_the_demo() {
    let mut s = Stage::new(Theme::DARK);
    s.enter();
    s.press_ribbon(SimulationRun::Run);
    let mut seen = 0;
    for title in ["PLC digital", "PLC analogue"] {
        s.page(title);
        s.wait(2);
        // With the fault that has the longest words too.
        for is_over in [false, true] {
            if is_over {
                for (name, _) in s.sliders() {
                    let at = s.slider(name.strip_suffix(" on the page").unwrap()).center();
                    s.hover(at);
                    s.button(at, PointerButton::Secondary, true);
                    s.button(at, PointerButton::Secondary, false);
                    s.wait(1);
                    s.press_label("Over range");
                }
            }
            let (sliders, values, texts) = (s.sliders(), s.with_id("ecad.simulation.slider.value"), s.texts());
            assert_eq!(sliders.len(), values.len(), "each says its value");
            let scale = s.h.state().cad.canvas.xf.unwrap().scale as f32;
            seen += sliders.len();
            for (i, (name, own)) in sliders.iter().chain(&values).enumerate() {
                assert!(i >= sliders.len() || own.width() <= 10.0 * scale + 0.1, "{name} is {} mm", own.width() / scale);
                for (other, rect) in sliders.iter().chain(&values).skip(i + 1).chain(&texts) {
                    assert!(!meets(*own, *rect), "{title}: {name} {own} on {other} {rect}");
                }
            }
        }
        // Zoomed in, where the letters have another size on the page.
        s.h.state_mut().cad.session.zoom_about(2.0, Vec2::new(210.0, 150.0)).unwrap();
        s.wait(1);
        for (name, own) in s.sliders().iter().chain(&s.with_id("ecad.simulation.slider.value")) {
            for (text, rect) in s.texts() {
                assert!(!meets(*own, rect), "{title}, near: {name} {own} on {text} {rect}");
            }
        }
        s.press_ribbon(SimulationRun::MendAll);
    }
    assert!(seen >= 4, "an output and a transmitter, whole and with a fault");
}

#[test]
fn a_drag_sets_the_output_and_the_input_at_the_other_end_and_nothing_else() {
    let mut s = Stage::new(Theme::LIGHT);
    let page = s.analogue_page();
    s.enter();
    s.show(page);
    s.run_fed();
    s.wait(2);
    let view = |s: &Stage| s.h.state().cad.canvas.xf.map(|xf| (xf.to_world(Pos2::new(700.0, 500.0)).x, xf.scale));
    let before = (view(&s), crate::pages::project_panel::head(&mut s.h));
    // While the button is down the value follows, on round steps.
    let rect = s.slider("-A93:AO0");
    let at = |part: f32| Pos2::new(rect.left() + rect.width() * part, rect.center().y);
    let knob = Pos2::new(rect.left() + rect.height() / 2.0, rect.center().y);
    s.hover(knob);
    s.button(knob, PointerButton::Primary, true);
    s.hover(at(0.5));
    assert_eq!((s.value("-A93:AO0").as_deref(), s.value("-A94:AI1").as_deref()), (Some("12 mA"), Some("12 mA")));
    s.hover(at(0.5) + vec2(0.0, 60.0));
    assert_eq!(s.value("-A94:AI1").as_deref(), Some("12 mA"), "beside the slider it is dragged still");
    // Past its end it stops at the end: that is no fault.
    s.hover(at(3.0));
    assert_eq!(s.value("-A94:AI1").as_deref(), Some("20 mA"));
    s.button(at(3.0), PointerButton::Primary, false);
    s.hover(at(0.5));
    assert_eq!(s.value("-A94:AI1").as_deref(), Some("20 mA"), "let go it stays");
    assert_eq!((view(&s), crate::pages::project_panel::head(&mut s.h)), before, "the page stays where it is");
    assert!(s.h.state().cad.session.selection().is_empty());
    assert!(s.h.query_by_label_contains(" things").is_none(), "and there is no frame round several");

    // It is picked, and the keys move it a step.
    s.h.key_press(Key::ArrowLeft);
    s.h.run_steps(2);
    assert_eq!(s.value("-A94:AI1").as_deref(), Some("19.9 mA"));
    s.h.key_press(Key::ArrowUp);
    s.h.run_steps(2);
    s.h.key_press(Key::ArrowUp);
    s.h.run_steps(2);
    assert_eq!(s.value("-A94:AI1").as_deref(), Some("20 mA"));

    // The transmitter has the same beside its symbol.
    s.drag_slider("-B91", 0.11, 0.5);
    assert_eq!((s.value("-B91").as_deref(), s.value("-A94:AI0").as_deref()), (Some("5 bar"), Some("12 mA")));
}

#[test]
fn a_drag_ends_a_fault_and_the_value_keeps_its_side() {
    let mut s = Stage::new(Theme::DARK);
    let page = s.analogue_page();
    s.enter();
    s.show(page);
    s.run_fed();
    s.wait(2);
    let side = |s: &Stage, name: &str| {
        (s.slider_value(name).1.center().y > s.slider(name).center().y, s.slider_value(name).1.left() > s.slider(name).center().x)
    };
    for name in ["-A93:AO0", "-B91"] {
        let first = side(&s, name);
        for fault in ["Under range", "Over range"] {
            let at = s.slider(name).center();
            s.hover(at);
            s.button(at, PointerButton::Secondary, true);
            s.button(at, PointerButton::Secondary, false);
            s.wait(1);
            s.press_label(fault);
            let (says, _) = s.slider_value(name);
            assert!(says.ends_with(if fault.starts_with('U') { "under" } else { "over" }), "{name}: {says}");
            assert_eq!(side(&s, name), first, "{name}, {fault}");
            s.drag_slider(name, 0.3, 0.5);
            let (says, _) = s.slider_value(name);
            assert!(!says.contains("under") && !says.contains("over"), "{name}: {says}");
            assert_eq!(side(&s, name), first, "{name}, {says}");
        }
    }
    assert_eq!(s.value("-A94:AI1").as_deref(), Some("12 mA"));
}

/// Too small to be taken hold of, it is the dot, and while a test runs it is only looked at.
#[test]
fn far_out_there_is_no_slider_and_a_test_that_runs_is_not_interfered_with() {
    let mut s = Stage::new(Theme::DARK);
    let page = s.analogue_page();
    s.enter();
    s.show(page);
    s.run_fed();
    s.wait(2);
    assert_eq!(s.sliders().len(), 2);
    s.h.state_mut().cad.session.zoom_about(0.4, Vec2::new(200.0, 150.0)).unwrap();
    s.wait(1);
    assert_eq!(s.sliders().len(), 0);
    s.show(page);
    assert!(s.h.state_mut().take_test(&super::blocks::test_of(&json!([{"do": "set", "what": "-A93:AO0", "to": 8}, {"wait_ms": 5000}]))));
    s.press_label("Run test");
    s.wait(2);
    s.drag_slider("-A93:AO0", 0.2, 0.9);
    assert_eq!(s.value("-A94:AI1").as_deref(), Some("8 mA"));
    let refusal = s.h.state().shell.tools.intent.refusal.clone().expect("it is said");
    assert_eq!(refusal.why, "A test is running. Stop it to work the circuit by hand.");
}
