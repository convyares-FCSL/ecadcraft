//! Join in line on the demo, as docs/user/wires.md "Join in line" says: the wires a placed symbol will be given are dashed under
//! the pointer, the click draws them and the line at the top counts them; the bottom bar turns it off, Settings sets how far.
//! `ECAD_TESTER_SHOTS` takes the pictures.

use ecad_app::settings::Section;
use ecad_canvas::geom::Vec2;
use ecad_model::PageId;
use eframe::egui::{Event, Key, Modifiers, vec2};
use serde_json::{Value, json};

use crate::canvas::mouse::{Deltas, screen};
use crate::common::ById;
use crate::pages::project_panel::{doc, take};
use crate::shell::on_the_demo::H;

const DISTANCE: &str = "ecad.settings.join-in-line.distance";

fn run(h: &mut H, id: &str, p: Value) -> Value {
    let r = h.state_mut().cad.run(id, p.clone()).unwrap_or_else(|e| panic!("{id} {p}: {e}"));
    h.run_steps(3);
    r
}

fn new_page(h: &mut H) {
    let v = run(h, "newpage", json!({"type": "schematic", "title": "In line"}));
    h.state_mut().show_page(PageId::parse(v["page"].as_str().unwrap()).unwrap()).unwrap();
    h.run_steps(4);
}

/// Starts `tool`, looks at `(x, y)`, clicks there, and gives what was said before the click and the wires it drew.
fn placed(h: &mut H, deltas: &Deltas, tool: &str, (x, y): (f64, f64), shots: Option<[&str; 2]>) -> (Option<String>, usize) {
    let before = doc(h).wires().len();
    h.state_mut().cad.session.cmdline(tool).unwrap();
    if tool == "place no" {
        // Level, its 14 to the right.
        h.state_mut().cad.session.input(ecad_canvas::Input::Keyword("Rotate".into())).unwrap();
    }
    h.run_steps(3);
    let to = screen(h, x, y);
    h.hover_at(to);
    h.run_steps(6);
    let says = h.state().cad.session.says(Vec2::new(x, y)).map(|w| w.text);
    if let Some([look, _]) = shots {
        let _ = take(h, deltas, look);
    }
    crate::common::click(h, to);
    h.run_steps(3);
    if let Some([_, done]) = shots {
        let _ = take(h, deltas, done);
    }
    h.state_mut().cad.session.cancel();
    h.run_steps(3);
    (says, doc(h).wires().len() - before)
}

#[test]
fn a_symbol_placed_on_the_demo_is_joined_to_what_it_faces() {
    let deltas = Deltas::default();
    let (_dir, mut h, ..) = crate::panel::items_on_the_demo::layout(&deltas);
    h.set_size(vec2(1920.0, 1080.0));
    h.run_steps(3);
    new_page(&mut h);
    run(&mut h, "place", json!({"symbol": "mcb3", "at": [150.0, 170.0]}));
    run(&mut h, "place", json!({"symbol": "coil", "at": [260.0, 120.0], "rotation": 90.0}));
    run(&mut h, "zoom", json!({"mode": "window", "p1": [80.0, 70.0], "p2": [330.0, 210.0]}));
    let before = doc(&mut h);
    let shots = Some(["1-contactor-before-the-click.png", "2-contactor-joined.png"]);
    let (says, wires) = placed(&mut h, &deltas, "place power3", (150.0, 120.0), shots);
    assert_eq!((says.as_deref(), wires), (Some("joins 3 wires in line"), 3));
    assert!(h.state().cad.session.log.iter().any(|l| l.ends_with("3 wires joined in line.")), "{:?}", h.state().cad.session.log);
    run(&mut h, "u", json!({}));
    assert!(doc(&mut h) == before, "one undo");
    run(&mut h, "redo", json!({}));
    let shots = Some(["3-contact-before-the-click.png", "4-contact-joined.png"]);
    let (says, wires) = placed(&mut h, &deltas, "place no", (205.0, 120.0), shots);
    assert_eq!((says.as_deref(), wires), (Some("joins 1 wire in line"), 1), "the coil; the contactor's points face up and down");
    // Off in the bottom bar, and kept with the shell's state.
    run(&mut h, "u", json!({}));
    let id = eframe::egui::Id::unique(("ecad.status.toggle", "joininline"));
    let at = h.ctx.read_response(id).expect("the button in the bottom bar").rect.center();
    crate::common::click(&mut h, at);
    assert!(!h.state().shell.state.join_in_line);
    assert_eq!(placed(&mut h, &deltas, "place no", (205.0, 120.0), None), (None, 0));
    let (kept, _) = ecad_app::shell::state::ShellState::from_stored(Some(&h.state().shell.state.to_stored()));
    assert!(!kept.join_in_line && ecad_app::shell::state::ShellState::default().join_in_line, "on to start with, and as it was left");
}

fn type_distance(h: &mut H, text: &str) {
    h.get_by_id(DISTANCE).focus();
    h.run_steps(2);
    h.key_press_modifiers(Modifiers { ctrl: true, command: true, ..Modifiers::NONE }, Key::A);
    h.run_steps(1);
    h.event(Event::Text(text.into()));
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(3);
}

/// The distance is typed in the project's length unit, and read by the tool in millimetres.
#[test]
fn the_distance_is_set_in_settings_in_the_projects_unit() {
    let deltas = Deltas::default();
    let (_dir, mut h, ..) = crate::panel::items_on_the_demo::layout(&deltas);
    h.set_size(vec2(1920.0, 1080.0));
    h.state_mut().open_settings(Section::Display);
    h.run_steps(4);
    let shown = |h: &H| h.get_by_id(DISTANCE).value().unwrap_or_default();
    assert_eq!(shown(&h), "80 mm");
    let _ = take(&h, &deltas, "5-settings.png");
    type_distance(&mut h, "50");
    assert_eq!((h.state().shell.state.join_in_line_mm, shown(&h)), (50.0, "50 mm".into()));
    type_distance(&mut h, "900");
    assert_eq!((h.state().shell.state.join_in_line_mm, shown(&h)), (50.0, "50 mm".into()), "past the range nothing changes");
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    assert_eq!(p.read(&mut t.cad.session, |p, _| p.display.join_in_line).unwrap(), Some(50.0), "the open project has it");
    let before = p.read(&mut t.cad.session, |p, _| p.ledger.document().settings().clone()).unwrap();
    let after = ecad_model::ProjectSettings { length_unit: ecad_model::LengthUnit::Inch, ..before.clone() };
    p.apply_ops(&mut t.cad.session, "settings", vec![ecad_model::Op::SetProjectSettings { before, after }]).unwrap();
    h.run_steps(4);
    assert_eq!(shown(&h), "1.9685 in");
    type_distance(&mut h, "2");
    assert_eq!((h.state().shell.state.join_in_line_mm, shown(&h)), (50.8, "2 in".into()));
}
