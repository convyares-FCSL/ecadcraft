//! MCP contract: a failed call says what sort of failure it is ([`ErrorKind`]) beside its sentence, one test for each kind;
//! and every command offered to agents has a typed reply, the canvas's own among them.

use std::io::{Read, Seek, SeekFrom, Write};

use ecad_engine::agent::canvas_replies as replies;
use ecad_engine::agent::{ErrorKind, Refused};
use ecad_mcp::{EcadMcp, Options};
use serde_json::{Value, json};

use crate::common::{as_reply, free_port, writer};
use crate::mcp_contracts::{Client, TempDir, reader};

/// The kind of the failed call `tool` with `args`. Its sentence is the same in the text and in the field.
fn kind(c: &mut Client, tool: &str, args: Value) -> ErrorKind {
    let r = c.call(tool, args.clone());
    assert_eq!(r["isError"], json!(true), "{tool} {args}: {r}");
    let said: Refused = serde_json::from_value(r["structuredContent"].clone()).unwrap_or_else(|e| panic!("{e}: {r}"));
    assert_eq!(json!(said.error), r["content"][0]["text"], "{r}");
    said.kind
}

/// The kind of the failed command `id`.
fn of(c: &mut Client, id: &str, params: Value) -> ErrorKind {
    kind(c, "execute", json!({"command": id, "params": params}))
}

/// A `--connect` server with writes on and no window; `project` is what it opens headless.
fn connected(port: u16, project: Option<String>) -> EcadMcp {
    EcadMcp::connect(port, false, ecad_mcp::opener(project, false, true, Default::default()), Options { write: true, ..Options::default() }).unwrap()
}

/// `tool` asked of `s`, as [`kind`]: for a server whose project does not open.
fn kind_of(s: &mut EcadMcp, tool: &str) -> ErrorKind {
    let ask = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": {}}});
    let r: Value = serde_json::from_str(&s.handle_line(&ask.to_string()).unwrap()).unwrap();
    let said: Refused = serde_json::from_value(r["result"]["structuredContent"].clone()).unwrap_or_else(|e| panic!("{e}: {r}"));
    said.kind
}

#[test]
fn what_is_not_there_is_not_found() {
    let mut c = writer(0x0A6_0001);
    let none = "f".repeat(32);
    assert_eq!(of(&mut c, "deviceprops", json!({"device": none})), ErrorKind::not_found("device"));
    assert_eq!(of(&mut c, "net", json!({"number": "99-99"})), ErrorKind::not_found("wire"));
    assert_eq!(of(&mut c, "nosuchcommand", json!({})), ErrorKind::not_found("command"));
    assert_eq!(kind(&mut c, "describe_command", json!({"id": "nosuchcommand"})), ErrorKind::not_found("command"));
}

#[test]
fn what_a_rule_or_the_gate_stands_against_is_not_allowed() {
    let mut c = writer(0x0A6_0002);
    let points = c.points_at(&[(0.0, 0.0), (60.0, 0.0)]);
    let same = json!({"from": points[0].hex(), "to": points[0].hex()});
    assert_eq!(of(&mut c, "connectpoints", same), ErrorKind::NotAllowed);
    assert_eq!(of(&mut c, "saveas", json!({})), ErrorKind::NotAllowed);
    assert_eq!(of(&mut c, "undo", json!({"count": 3})), ErrorKind::NotAllowed);
}

#[test]
fn a_parameter_that_does_not_read_needs_a_value() {
    let mut c = writer(0x0A6_0003);
    assert_eq!(of(&mut c, "setprop", json!({"key": 5})), ErrorKind::NeedsValue);
    assert_eq!(of(&mut c, "getvar", json!({})), ErrorKind::NeedsValue, "a command of the canvas");
}

#[test]
fn a_tag_another_device_has_is_in_use_by_it() {
    let mut c = writer(0x0A6_0004);
    let mut place = |x: f64, tag: &str| {
        let r = c.exec("place", json!({"symbol": "fuse", "at": [x, 50.0]}));
        let device = r["device"].clone();
        c.exec("setprop", json!({"device": device, "key": "tag", "value": tag}));
        device
    };
    place(50.0, "-F07");
    let other = place(100.0, "-F08");
    let ErrorKind::InUse { by } = of(&mut c, "setprop", json!({"device": other, "key": "tag", "value": "-F07"})) else { panic!("in use") };
    assert!(by.starts_with("-F07"), "{by}");
}

#[test]
fn a_change_with_writes_off_is_read_only() {
    let mut c = reader();
    assert_eq!(of(&mut c, "newpage", json!({})), ErrorKind::ReadOnly);
    assert_eq!(kind(&mut c, "save", json!({})), ErrorKind::ReadOnly);
}

/// The project is held elsewhere while the call comes: nothing runs, and the call can be sent again.
#[test]
fn a_project_held_by_another_is_busy() {
    let mut c = writer(0x0A6_0006);
    let owner = c.s.with_session(|s, _| s.ext.owner_of(s.state().unwrap().uid).unwrap()).unwrap();
    let held = owner.lock().unwrap();
    assert_eq!(of(&mut c, "project", json!({})), ErrorKind::Busy);
    drop(held);
    c.exec("project", json!({}));
}

#[test]
fn a_file_that_is_damaged_is_a_damaged_file() {
    let dir = TempDir::new("refusal-damaged");
    let path = dir.file("cabinet.ecadproj");
    drop(EcadMcp::create(&path, Options { write: true, ..Options::default() }).unwrap());
    // Every page after the first is spoilt.
    let mut f = std::fs::OpenOptions::new().read(true).write(true).open(&path).unwrap();
    let mut rest = Vec::new();
    f.seek(SeekFrom::Start(4096)).unwrap();
    f.read_to_end(&mut rest).unwrap();
    f.seek(SeekFrom::Start(4096)).unwrap();
    f.write_all(&vec![0xA5; rest.len()]).unwrap();
    drop(f);
    assert_eq!(kind_of(&mut connected(free_port(), Some(path)), "ecad_project"), ErrorKind::DamagedFile);
}

/// Something listens on the window's port and goes away: what became of the call is not known.
#[test]
fn a_window_that_goes_away_has_failed() {
    let window = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = window.local_addr().unwrap().port();
    let gone = std::thread::spawn(move || {
        // The probe, then the call.
        for _ in 0..2 {
            drop(window.accept().unwrap());
        }
    });
    assert_eq!(kind_of(&mut connected(port, None), "ecad_project"), ErrorKind::Failed);
    gone.join().unwrap();
}

/// Arguments that do not fit a tool are a protocol error, which has its kind in `data`.
#[test]
fn a_protocol_error_has_its_kind_too() {
    let mut c = reader();
    let r = c.request("tools/call", json!({"name": "ecad_history", "arguments": {"offset": "x"}}));
    assert_eq!(r["error"]["data"], json!({"kind": "needs_value"}), "{r}");
}

/// Every command offered has the schema of its reply, and one that changes the project has what the gate adds to it.
#[test]
fn every_command_offered_has_a_typed_reply() {
    let mut c = reader();
    let list = c.ok("list_commands", json!({}));
    let list = list.as_array().unwrap();
    assert!(list.len() > 100, "{}", list.len());
    for command in list {
        let d = c.ok("describe_command", json!({"id": command["id"]}));
        assert!(d["reply"].is_object(), "{}: no typed reply", command["id"]);
        assert_eq!(d["recorded"].is_object(), d["agent"] == json!("write"), "{}", command["id"]);
        assert!(d["refusal"]["properties"]["error"].is_object(), "{d}");
    }
}

/// What the canvas's commands answer is what their types say.
#[test]
fn the_canvas_commands_answer_as_their_types_say() {
    let mut c = writer(0x0A6_0010);
    let line = |x: f64| json!({"points": [[x, 0.0], [x, 40.0]]});
    let made: replies::Shapes = as_reply(c.exec("line", line(0.0)));
    let first = made.handles[0].clone();
    let one = |c: &mut Client, id: &str, params: Value| as_reply::<replies::OneShape>(c.exec(id, params)).handle;
    let circle = one(&mut c, "circle", json!({"center": [100.0, 100.0], "radius": 10.0}));
    one(&mut c, "arc", json!({"center": [150.0, 100.0], "radius": 10.0, "start": 0.0, "end": 90.0}));
    one(&mut c, "rectang", json!({"p1": [200.0, 100.0], "p2": [220.0, 120.0]}));
    let words = one(&mut c, "text", json!({"at": [10.0, 150.0], "text": "Pump", "height": 3.5}));
    one(&mut c, "textedit", json!({"handle": words, "text": "Pumps"}));
    let bent = one(&mut c, "pline", json!({"points": [[10.0, 60.0], [20.0, 60.0], [20.0, 70.0]]}));

    let rows: replies::ShapeRows = as_reply(c.exec("entities", json!({"limit": 3})));
    assert_eq!((rows.returned, rows.entities.len()), (3, 3));
    let texts: replies::TextRows = as_reply(c.exec("texts", json!({"contains": "pumps"})));
    assert_eq!(texts.texts[0].text, "Pumps");
    let shapes: replies::Outlines = as_reply(c.exec("shapes", json!({})));
    assert!(shapes.shapes.iter().any(|s| s.handle == circle), "{shapes:?}");
    as_reply::<replies::Loops>(c.exec("loops", json!({})));
    as_reply::<replies::Usage>(c.exec("usage", json!({})));
    let far: replies::Distance = as_reply(c.exec("dist", json!({"p1": [0, 0], "p2": [30, 40]})));
    assert_eq!((far.distance, far.horizontal, far.vertical), (50.0, 30.0, 40.0));
    as_reply::<replies::Area>(c.exec("area", json!({"points": [[0, 0], [30, 0], [30, 40]]})));
    let drawing: replies::Drawing = as_reply(c.exec("drawing.inspect", json!({"limit": 2})));
    assert_eq!(drawing.entities.map(|e| e.len()), Some(2));
    as_reply::<replies::Drawing>(c.exec("drawing.inspect", json!({"entities": false})));
    as_reply::<replies::Setting>(c.exec("getvar", json!({"name": "OSMODE"})));
    as_reply::<replies::Shown>(c.exec("document.switch", json!({"index": 0})));

    let handles = json!([first]);
    for id in ["move", "grab"] {
        as_reply::<replies::Moved>(c.exec(id, json!({"handles": handles, "from": [0.0, 0.0], "to": [5.0, 0.0]})));
    }
    as_reply::<replies::Shapes>(c.exec("copy", json!({"handles": handles, "from": [0.0, 0.0], "to": [30.0, 0.0]})));
    as_reply::<replies::Shapes>(c.exec("rotate", json!({"handles": handles, "base": [10.0, 0.0], "angle": 90.0})));
    as_reply::<replies::Shapes>(c.exec("scale", json!({"handles": handles, "base": [10.0, 0.0], "factor": 2.0})));
    as_reply::<replies::Shapes>(c.exec("mirror", json!({"handles": handles, "p1": [0.0, 0.0], "p2": [0.0, 10.0]})));
    as_reply::<replies::Stretched>(c.exec("stretch", json!({"window": [[15.0, 55.0], [25.0, 65.0]], "from": [0.0, 0.0], "to": [2.0, 0.0]})));
    as_reply::<replies::Created>(c.exec("array", json!({"handles": [circle], "rows": 1, "cols": 2, "dx": 40.0, "dy": 0.0})));
    as_reply::<replies::Shapes>(c.exec("explode", json!({"handles": [bent]})));

    // Two lines across each other: one is cut at the other, and one is made to reach it.
    let across: replies::Shapes = as_reply(c.exec("line", json!({"points": [[300.0, 0.0], [340.0, 0.0]]})));
    as_reply::<replies::Shapes>(c.exec("line", json!({"points": [[320.0, -20.0], [320.0, 20.0]]})));
    let cut: replies::Trimmed = as_reply(c.exec("trim", json!({"handle": across.handles[0], "pick": [335.0, 0.0]})));
    assert!(matches!(cut, replies::Trimmed::Left(_)), "{cut:?}");
    let short: replies::Shapes = as_reply(c.exec("line", json!({"points": [[300.0, 10.0], [310.0, 10.0]]})));
    let reached: replies::Extended = as_reply(c.exec("extend", json!({"handle": short.handles[0], "pick": [309.0, 10.0]})));
    assert_eq!(reached.extended, 1);
    let on: replies::Shapes = as_reply(c.exec("line", json!({"points": [[400.0, 0.0], [410.0, 0.0]]})));
    let after: replies::Shapes = as_reply(c.exec("line", json!({"points": [[410.0, 0.0], [420.0, 0.0]]})));
    one(&mut c, "join", json!({"handles": [on.handles[0], after.handles[0]]}));
    one(&mut c, "revcloud", json!({"p1": [500.0, 0.0], "p2": [560.0, 40.0]}));

    as_reply::<replies::Erased>(c.exec("erase", json!({"handles": [circle]})));
    as_reply::<replies::Restored>(c.exec("oops", json!({})));
    for id in ["u", "undo"] {
        as_reply::<replies::Undone>(c.exec(id, json!({})));
    }
    for id in ["redo", "mredo"] {
        as_reply::<replies::Redone>(c.exec(id, json!({})));
    }
}
