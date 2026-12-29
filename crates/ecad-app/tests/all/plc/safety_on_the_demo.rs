//! On the demo project, a node with an ordinary and a safety-rated output slot: the safe state is read as its word, what
//! the part fixes is not set, a safety-rated slot never reads as not safety, and Properties states it or says it is the part's.

use super::counts_on_the_demo::{H, demo, iolist, node, pick, run, slot, view};
use ecad_app::plc::list::{self, SAFE, SAFETY};
use ecad_model::{DeviceId, Op};
use ecad_widgets::table::{Cell, ColumnId, TableSource};
use egui_kittest::kittest::NodeT;
use serde_json::json;

use crate::canvas::mouse::{Deltas, doc};
use crate::common::ById;
use crate::pages::project_panel::take;

/// Channel `i` of slot `c` in the table, slot `c` being picked.
fn cell(h: &mut H, c: DeviceId, i: u32, col: ColumnId) -> Cell {
    let at = view(h).tiles.iter().position(|t| t.slot() == Some(c)).unwrap();
    h.state_mut().dialogs.reports.as_mut().unwrap().io.select(at);
    h.run_steps(4);
    view(h).source.cell((c, i), col)
}

fn words(c: &Cell) -> String {
    c.text(&ecad_widgets::table::Words::default()).into_owned()
}

#[test]
fn a_safe_state_is_its_word_and_a_safety_rated_slot_says_so_and_keeps_the_parts_own() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let n = node(&mut h, "plccpu", 4);
    let dq = slot(&mut h, &n, "plcdq", 4);
    let safe = slot(&mut h, &n, "plcdq", 4);
    let di = slot(&mut h, &n, "plcdi", 4);
    for (i, (text, state)) in [("Coolant pump", "off"), ("Cabinet fan", "on"), ("Pressure valve", "hold")].iter().enumerate() {
        run(&mut h, "plcchannel", json!({"slot": dq.hex(), "channel": i, "text": text, "safe": state})).unwrap();
    }
    for (i, text) in ["Main contactor 1", "Main contactor 2", "Guard lock"].iter().enumerate() {
        run(&mut h, "plcchannel", json!({"slot": safe.hex(), "channel": i, "text": text})).unwrap();
    }
    // Set before the slot was known to be safety-rated: the part switches off whatever was typed.
    run(&mut h, "plcchannel", json!({"slot": safe.hex(), "channel": 1, "safe": "on"})).unwrap();
    run(&mut h, "plcchannel", json!({"slot": di.hex(), "channel": 0, "text": "Start button"})).unwrap();
    h.state_mut().show_list(ecad_app::shell::ListsView::Plc);
    h.run_steps(6);
    pick(&mut h, n);
    // Stated with the workspace open: it follows.
    run(&mut h, "setprop", json!({"device": safe.hex(), "key": "plc.safety_rated", "value": "yes"})).unwrap();
    h.run_steps(4);

    for (c, shot) in [(dq, "safe-ordinary.png"), (safe, "safe-safety.png")] {
        cell(&mut h, c, 0, SAFE);
        take(&h, &deltas, shot);
    }

    // An ordinary slot: each safe state its own word, set here; nothing says whether it is safety.
    for (i, word) in ["Off", "On", "Hold"].iter().enumerate() {
        assert_eq!(cell(&mut h, dq, i as u32, SAFE), Cell::Input((*word).to_string()));
    }
    for c in [dq, di] {
        for i in 0..4 {
            assert_eq!(words(&cell(&mut h, c, i, SAFETY)), "", "not known is blank, never an empty tick");
        }
    }

    // The safety-rated slot: every channel says it is safety, spare ones too, and no output's safe state is an input.
    for i in 0..4 {
        assert_eq!(words(&cell(&mut h, safe, i, SAFETY)), "Safety", "channel {i}");
        let c = cell(&mut h, safe, i, SAFE);
        assert!(matches!(c, Cell::Read { .. }) && words(&c).starts_with("Off") && words(&c) != "Off", "read, and says it is fixed: {c:?}");
    }
    // A change is refused in words by every way in, and the project's own default does not reach it.
    let row = view(&h).source.row((safe, 0)).unwrap().clone();
    assert!(list::edit_line(&row, SAFE, "on").is_none_or(|l| h.state_mut().submit_command(&l).is_some()));
    for (cmd, p) in [
        ("plcchannel", json!({"slot": safe.hex(), "channel": 0, "safe": "on"})),
        ("setprop", json!({"device": safe.hex(), "key": "plc.ch.0.safe", "value": "hold"})),
    ] {
        let e = run(&mut h, cmd, p).unwrap_err();
        assert!(e.contains("safety-rated") && e.contains("Off"), "{cmd}: {e}");
    }
    run(&mut h, "setdefault", json!({"key": "plc.safe.dq", "value": "hold"})).unwrap();
    let rows = iolist(&mut h, safe);
    assert!(rows.iter().all(|r| r["safe"] == "off" && r["safe_fixed"] == true && r["safety"] == "safety"), "{rows:?}");
    assert_eq!(iolist(&mut h, dq)[3]["safe"], "hold", "an ordinary output follows the project");
    // What was typed can still be cleared.
    run(&mut h, "plcchannel", json!({"slot": safe.hex(), "channel": 1, "safe": null})).unwrap();
}

/// The slot's Safety-rated box in Properties (its stable id).
const SAFETY_ROW: &str = "ecad.plc.slot.editor.safety";

/// Slot `c`'s part, made from its own type, stating that it is safety-rated: as a maker's library symbol does.
fn with_a_safety_rated_part(h: &mut H, c: DeviceId) {
    let mut type_of = doc(h).devices()[&c].device_type.clone();
    let ecad_model::DeviceType::PlcSlot(m) = &mut type_of else { panic!("a slot") };
    m.attributes.safety_rated = true;
    let mut part = ecad_model::Definition::new(ecad_model::DefinitionName::new("Safety output").unwrap());
    part.device_type = type_of;
    let id = ecad_model::DefinitionId(0x5AFE);
    let before = doc(h).devices()[&c].definition;
    let ops = vec![Op::EmbedDefinition { id, definition: part }, Op::SetDeviceDefinition { id: c, before, after: Some(id) }];
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.apply_ops(&mut t.cad.session, "a slot with a safety-rated part", ops).unwrap();
    h.run_steps(4);
}

#[test]
fn a_slot_is_stated_safety_rated_in_its_properties_and_what_its_part_states_is_the_parts() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let n = node(&mut h, "plccpu", 4);
    let own = slot(&mut h, &n, "plcdq", 4);
    let part = slot(&mut h, &n, "plcdq", 4);
    pick(&mut h, n);
    // Properties shows the slot last picked.
    h.state_mut().dialogs.reports.as_mut().unwrap().io.focus = list::Focus::Slot;

    assert_eq!(words(&cell(&mut h, own, 0, SAFETY)), "");
    take(&h, &deltas, "safety-row-off.png");
    for want in ["yes", ""] {
        h.get_by_id(SAFETY_ROW).click();
        h.run_steps(6);
        let shown = if want == "yes" { "Safety" } else { "" };
        assert_eq!(words(&cell(&mut h, own, 0, SAFETY)), shown, "ticked, then not");
        assert_eq!(matches!(cell(&mut h, own, 0, SAFE), Cell::Read { .. }), want == "yes", "its safe state follows");
        if want == "yes" {
            take(&h, &deltas, "safety-row-on.png");
        }
    }

    // The slot itself says nothing: its part does, and that wins over the slot.
    with_a_safety_rated_part(&mut h, part);
    assert_eq!(words(&cell(&mut h, part, 0, SAFETY)), "Safety");
    take(&h, &deltas, "safety-row-part.png");
    let row = h.get_by_id(SAFETY_ROW);
    assert!(row.accesskit_node().role() != eframe::egui::accesskit::Role::CheckBox, "read, not set here");
    let node = row.accesskit_node();
    assert!(node.label().or(node.value()).is_some_and(|l| l.contains("from the part")), "and says whose it is");
    let e = run(&mut h, "setprop", json!({"device": part.hex(), "key": "plc.safety_rated", "value": "no"})).unwrap_err();
    assert!(e.contains("part"), "{e}");
    assert!(iolist(&mut h, part).iter().all(|r| r["safety"] == "safety" && r["safe"] == "off"));
}
