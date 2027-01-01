//! The kept Checks list says what one made afresh says after a command, its undo and its redo, for what one object says of
//! another: each test is a row that is about something the command did not name.

use crate::common::{H, id};
use crate::history::restored_nets::live;
use crate::plc::contracts::placed;
use ecad_electrical::checks::Kind;
use ecad_model::{DefinitionId, DeviceId, Item, ItemKind, Op};
use serde_json::{Value, json};

/// Run `command`, undo it and redo it: after each, the kept list is what one made afresh is. The rows of `kind` before it and
/// after it, which differ: the command reaches one.
fn followed(h: &mut H, kind: Kind, command: &str, params: Value) -> [Vec<String>; 2] {
    let rows = |h: &mut H| -> Vec<String> {
        h.cfg(|p| p.checks().rows().filter(|c| c.kind == kind).map(|c| format!("{:?} {:?} {}", c.page, c.at, c.said.english())).collect())
    };
    h.checks_as_built("before it");
    let was = rows(h);
    h.run(command, params).unwrap_or_else(|e| panic!("{command}: {e}"));
    h.checks_as_built(command);
    let now = rows(h);
    assert_ne!(was, now, "{command} changes no row of this kind");
    for (step, rows_then) in [("u", &was), ("redo", &now)] {
        h.run(step, json!({})).unwrap();
        h.checks_as_built(step);
        assert_eq!(&rows(h), rows_then, "{step}");
    }
    [was, now]
}

#[test]
fn a_plc_common_with_a_line_to_it_has_a_wire() {
    let mut h = H::new(0x41_7301);
    placed(&mut h, "plccpu", 50.0, 400.0);
    let di = placed(&mut h, "plcdi", 100.0, 400.0);
    h.run("setprop", json!({"device": di.hex(), "key": "channels", "value": "2"})).unwrap();
    placed(&mut h, "lamp", 100.0, 260.0);
    h.wire_pp(&[(100.0, 255.0), (100.0, 150.0)]).unwrap();
    h.run("plcchannels", json!({"slot": di.hex(), "from": [95.0, 200.0], "to": [105.0, 200.0]})).unwrap();
    h.run("plcterminals", json!({"slot": di.hex(), "rows": "1;signal;0\n2;signal;1\n9;common;0-1"})).unwrap();
    h.run("place", json!({"symbol": "chterm", "at": [200, 195], "device": di.hex(), "pin": "9"})).unwrap();
    // An arrow is no device: the line makes no wire.
    h.run("place", json!({"symbol": "continuation", "at": [200, 230], "rotation": 180, "name": "0V"})).unwrap();
    let [was, now] = followed(&mut h, Kind::CommonUnwired, "wire", json!({"points": [[200, 230], [200, 200]]}));
    assert_eq!((was.len(), now.len()), (1, 0), "{was:?} {now:?}");
}

#[test]
fn a_part_with_no_number_is_on_the_layout_page_made_for_its_enclosure() {
    let mut h = H::new(0x41_7302);
    h.run("projectprops", json!({"location": "+CP1"})).unwrap();
    if h.doc().enclosures().is_empty() {
        h.run("enclosure", json!({"location": "+CP1"})).unwrap();
    }
    let [was, now] = followed(&mut h, Kind::NoPart, "newpage", json!({"location": "+CP1"}));
    assert_eq!((was.len(), now.len()), (1, 1), "{was:?} {now:?}");
}

/// A terminal block moved to an older version of its symbol, as a project saved before the symbol changed holds it, and
/// taken away again.
fn older_terminal(h: &mut H) -> DeviceId {
    let block = placed(h, "terminal_block", 100.0, 100.0);
    let d = h.doc();
    let current = d.devices()[&block].definition.expect("a symbol of its own");
    let mut older = d.definitions()[&current].clone();
    older.graphics.pop();
    let hash = ecad_file::definition_hash(&older).unwrap();
    older.origin.as_mut().expect("a built-in").content_hash = hash;
    let old = DefinitionId(0x0ED0);
    let mut ops = vec![Op::EmbedDefinition { id: old, definition: older }];
    for (id, item) in d.items() {
        if let ItemKind::Symbol(s) = &item.kind
            && s.definition == current
        {
            let mut s = s.clone();
            s.definition = old;
            ops.push(Op::ModifyItem { id: *id, before: item.clone(), after: Item { kind: ItemKind::Symbol(s), ..item.clone() } });
        }
    }
    ops.push(Op::SetDeviceDefinition { id: block, before: Some(current), after: Some(old) });
    h.project.apply_ops(&mut h.s, "An older terminal", ops).unwrap();
    block
}

#[test]
fn an_older_built_in_symbol_is_counted_while_a_symbol_uses_it() {
    let mut h = H::new(0x41_7303);
    let block = older_terminal(&mut h);
    let page = h.first_page();
    let handles = h.rep_handles(page, block);
    let [was, now] = followed(&mut h, Kind::StarterOutOfDate, "erase", json!({"handles": handles}));
    assert_eq!((was.len(), now.len()), (1, 0), "{was:?} {now:?}");
}

#[test]
fn a_field_set_to_print_may_run_over_the_frame() {
    let mut h = H::new(0x41_7304);
    h.run("designationadd", json!({"aspect": "location", "tag": "+CP1"})).unwrap();
    h.run("locationbox", json!({"location": "+CP1", "corners": [[350, 40], [400, 80]]})).unwrap();
    let room = "The pump room at the far end of the yard, behind the second gate and down the stairs";
    h.run("designationedit", json!({"aspect": "location", "tag": "+CP1", "user": {"1": room}})).unwrap();
    h.run("fieldrule", json!({"field": "location.user_1", "name": "Room"})).unwrap();
    followed(&mut h, Kind::TextOver, "fieldrule", json!({"field": "location.user_1", "prints": "yes"}));
}

/// The plug comes back joined to the socket: what was the socket's net is no net of its own any more.
#[test]
fn a_net_a_restore_joins_to_another_is_not_counted_apart() {
    let mut h = H::new(0x41_7305);
    let x: DeviceId = id(&h.run("place", json!({"symbol": "pins", "tag": "X90", "pin": "1", "at": [100.0, 200.0]})).unwrap(), "device");
    live(&mut h, x, ".s", "24V");
    h.run("place", json!({"symbol": "pinp", "device": x.hex(), "pin": "1", "at": [200.0, 200.0]})).unwrap();
    live(&mut h, x, ".p", "0V");
    let head = h.head();
    for _ in 0..3 {
        h.run("u", json!({})).unwrap();
    }
    // As many nets have no number as before, one of them another: the row about the two joined tells that they are.
    followed(&mut h, Kind::JoinsPotentials, "restore", json!({"seq": head}));
}

/// A layout page lists the cables once the project has one, which moves the panel beside them, and with it where its rows are.
#[test]
fn the_first_cable_moves_the_rows_of_a_layout_page() {
    let mut h = H::new(0x41_7306);
    let coil = placed(&mut h, "coil", 20.0, 20.0);
    h.run("setprop", json!({"device": coil.hex(), "key": "location", "value": "+CP1"})).unwrap();
    let page = h.run("newpage", json!({"location": "+CP1"})).unwrap()["page"].clone();
    h.run("placefootprint", json!({"device": coil.hex(), "page": page, "at": [100, 600]})).unwrap();
    followed(&mut h, Kind::NoSize, "cablenew", json!({"tag": "-W1"}));
}
