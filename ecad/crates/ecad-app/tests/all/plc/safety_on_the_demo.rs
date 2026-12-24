//! On the demo project, a node with an ordinary and a safety-rated output slot: the safe state is read as its word, what
//! the part fixes is not set, and a safety-rated slot never reads as not safety.

use super::counts_on_the_demo::{H, demo, iolist, node, run, slot, view};
use ecad_app::plc::list::{self, SAFE, SAFETY};
use ecad_model::DeviceId;
use ecad_widgets::table::{Cell, ColumnId, TableSource};
use serde_json::json;

use crate::canvas::mouse::Deltas;
use crate::pages::project_panel::take;

/// Channel `i` of slot `c` in the table, slot `c` being picked.
fn cell(h: &mut H, c: DeviceId, i: u32, col: ColumnId) -> Cell {
    let at = view(h).tiles.iter().position(|t| t.card() == Some(c)).unwrap();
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
        run(&mut h, "plcchannel", json!({"card": dq.hex(), "channel": i, "text": text, "safe": state})).unwrap();
    }
    for (i, text) in ["Main contactor 1", "Main contactor 2", "Guard lock"].iter().enumerate() {
        run(&mut h, "plcchannel", json!({"card": safe.hex(), "channel": i, "text": text})).unwrap();
    }
    // Set before the slot was known to be safety-rated: the part switches off whatever was typed.
    run(&mut h, "plcchannel", json!({"card": safe.hex(), "channel": 1, "safe": "on"})).unwrap();
    run(&mut h, "plcchannel", json!({"card": di.hex(), "channel": 0, "text": "Start button"})).unwrap();
    h.state_mut().show_list(ecad_app::shell::ListsView::Plc);
    h.run_steps(6);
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
        assert_eq!(words(&cell(&mut h, safe, i, SAFETY)), "yes", "channel {i}");
        let c = cell(&mut h, safe, i, SAFE);
        assert!(matches!(c, Cell::Read { .. }) && words(&c).starts_with("Off") && words(&c) != "Off", "read, and says it is fixed: {c:?}");
    }
    // A change is refused in words by every way in, and the project's own default does not reach it.
    let row = view(&h).source.row((safe, 0)).unwrap().clone();
    assert!(list::edit_line(&row, SAFE, "on").is_none_or(|l| h.state_mut().submit_command(&l).is_some()));
    for (cmd, p) in [
        ("plcchannel", json!({"card": safe.hex(), "channel": 0, "safe": "on"})),
        ("setprop", json!({"device": safe.hex(), "key": "plc.ch.0.safe", "value": "hold"})),
    ] {
        let e = run(&mut h, cmd, p).unwrap_err();
        assert!(e.contains("safety-rated") && e.contains("Off"), "{cmd}: {e}");
    }
    run(&mut h, "setdefault", json!({"key": "plc.safe.dq", "value": "hold"})).unwrap();
    let rows = iolist(&mut h, safe);
    assert!(rows.iter().all(|r| r["safe"] == "off" && r["safe_fixed"] == true && r["safety"] == true), "{rows:?}");
    assert_eq!(iolist(&mut h, dq)[3]["safe"], "hold", "an ordinary output follows the project");
    // What was typed can still be cleared.
    run(&mut h, "plcchannel", json!({"card": safe.hex(), "channel": 1, "safe": null})).unwrap();
}
