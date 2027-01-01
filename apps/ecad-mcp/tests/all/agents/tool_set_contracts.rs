//! The agent tool set through `execute`: the read commands an agent starts from (`project`,
//! `devices`, `nets`, `references`), `connectpoints`, and dry runs, which answer what a generic
//! command would record and record nothing.

use ecad_electrical::wires::commands::connect_points::SHORT_WAY_OUT;
use ecad_engine::agent::{gate, policy};
use serde_json::{Value, json};

use crate::common::{Client, assert_one_by_agent, writer};
use crate::mcp_contracts::{TempDir, reader};
use ecad_mcp::{EcadMcp, Options};

const SEED: u64 = 0x0E_CAD0_0255;

/// A coil placed at `at`: its device, its tag as drawn, and its connection points (ID, label).
struct Coil {
    device: String,
    tag: String,
    points: Vec<(String, String)>,
}

fn coil(c: &mut Client, at: [i64; 2]) -> Coil {
    let device = c.exec("place", json!({"symbol": "coil", "at": at}))["device"].as_str().unwrap().to_string();
    let row = c.exec("deviceprops", json!({"device": device}));
    let points = row["connection_points"]
        .as_array()
        .unwrap_or_else(|| panic!("connection points in {row}"))
        .iter()
        .map(|p| (p["connection_point"].as_str().unwrap().to_string(), p["label"].as_str().unwrap().to_string()))
        .collect();
    Coil { device, tag: row["tag_shown"].as_str().unwrap().to_string(), points }
}

fn connect(from: &Coil, to: &Coil) -> Value {
    json!({"from": from.points[0].0, "to": to.points[0].0})
}

fn dry(c: &mut Client, command: &str, params: Value) -> Value {
    c.ok("execute", json!({"command": command, "params": params, "dry_run": true}))
}

/// What an agent sees of the project's state: its history, head, unsaved count and wires.
fn state(c: &mut Client) -> (usize, Value, Value, Value) {
    let p = c.ok("ecad_project", json!({}));
    (c.log().len(), p["head"].clone(), p["unsavedTransactions"].clone(), c.exec("project", json!({}))["wires"].clone())
}

#[test]
fn the_read_commands_answer_with_writes_off_and_record_nothing() {
    let mut r = reader();
    let before = r.log();
    let project = r.exec("project", json!({}));
    assert_eq!(project["pages"].as_array().map(Vec::len), Some(1), "{project}");
    assert_eq!(project["devices"], json!(0));
    assert!(r.exec("devices", json!({}))["devices"].as_array().is_some_and(Vec::is_empty));
    assert!(r.exec("nets", json!({}))["nets"].is_array());
    assert!(r.exec("references", json!({}))["references"].is_array());
    assert_eq!(r.log(), before, "reads record nothing");
    for id in ["project", "devices", "nets", "net", "references"] {
        assert_eq!(policy::offered(id), Some(policy::Offered::Read), "{id} is offered as a read");
    }

    // With something in the project: each device lists its connection points with their IDs.
    let mut c = writer(SEED);
    let k1 = coil(&mut c, [30, 65]);
    let row = &c.exec("devices", json!({}))["devices"][0];
    assert_eq!(row["device"], json!(k1.device));
    let listed: Vec<&str> = row["connection_points"].as_array().unwrap().iter().map(|p| p["connection_point"].as_str().unwrap()).collect();
    assert_eq!(listed, k1.points.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>());
    let project = c.exec("project", json!({}));
    assert_eq!((project["devices"].clone(), project["wires"].clone()), (json!(1), json!(0)), "{project}");
    // `ecad_project` says only what no command reads.
    let session = c.ok("ecad_project", json!({}));
    assert!(session.get("devices").is_none() && session.get("nets").is_none(), "{session}");
    assert_eq!((session["writes"].clone(), session["agent"].clone()), (json!(true), json!(crate::common::AGENT)));
}

#[test]
fn connectpoints_records_one_wire_by_the_agent_and_is_refused_with_writes_off() {
    let mut c = writer(SEED);
    let (k1, k2) = (coil(&mut c, [30, 65]), coil(&mut c, [90, 65]));
    let before = c.log().len();
    let r = c.exec("connectpoints", connect(&k1, &k2));
    let t = assert_one_by_agent(&mut c, before, "connectpoints");
    assert_eq!(t.label.as_str(), format!("Connect {}:{} to {}:{}", k1.tag, k1.points[0].1, k2.tag, k2.points[0].1));
    let wire = r["wire"].as_str().unwrap_or_else(|| panic!("a wire in {r}"));
    let net = c.exec("net", json!({"wire": wire}));
    let on_net: Vec<&str> = net["points"].as_array().unwrap().iter().map(|p| p["connection_point"].as_str().unwrap()).collect();
    assert!(on_net.contains(&k1.points[0].0.as_str()) && on_net.contains(&k2.points[0].0.as_str()), "{net}");
    assert_eq!(r["net"], net, "the reply carries the net as `net` reads it");
    assert_eq!(r["number"], net["number"]);
    // Already joined: refused, nothing recorded.
    let before = c.log();
    let m = c.refused("execute", json!({"command": "connectpoints", "params": connect(&k2, &k1)}));
    assert!(m.ends_with("are already joined by a wire. Nothing was changed."), "{m}");
    assert_eq!(c.log(), before);

    let mut r = reader();
    let before = r.log();
    let m = r.refused("execute", json!({"command": "connectpoints", "params": {"from": "1", "to": "2"}}));
    assert_eq!(m, policy::WRITES_OFF);
    assert_eq!(r.log(), before);
}

#[test]
fn connectpoints_refuses_a_join_that_would_short_two_potentials() {
    let mut c = writer(SEED);
    let k: Vec<Coil> = [[30, 65], [90, 65], [30, 125], [90, 125]].into_iter().map(|at| coil(&mut c, at)).collect();
    for (a, b, potential) in [(0, 1, "L1"), (2, 3, "N")] {
        let wire = c.exec("connectpoints", connect(&k[a], &k[b]))["wire"].clone();
        c.exec("potential", json!({"wire": wire, "value": potential}));
    }
    let before = c.log();
    let m = c.refused("execute", json!({"command": "connectpoints", "params": connect(&k[0], &k[2])}));
    let (a, b) = (format!("{}:{}", k[0].tag, k[0].points[0].1), format!("{}:{}", k[2].tag, k[2].points[0].1));
    assert_eq!(m, format!("{a} carries L1 and {b} carries N; joining them would short them. {SHORT_WAY_OUT}"));
    assert_eq!(c.log(), before, "the refusal records nothing");
    // Its dry run refuses in the same words.
    assert_eq!(c.refused("execute", json!({"command": "connectpoints", "params": connect(&k[0], &k[2]), "dry_run": true})), m);
}

#[test]
fn a_dry_run_returns_the_ops_and_a_diff_and_the_commit_records_those_ops() {
    let mut c = writer(SEED);
    let (k1, k2) = (coil(&mut c, [30, 65]), coil(&mut c, [90, 65]));
    let before = state(&mut c);

    let d = dry(&mut c, "connectpoints", connect(&k1, &k2));
    assert_eq!(state(&mut c), before, "a dry run changes nothing: history, head, unsaved count, wires");
    assert_eq!(d["dry_run"], json!(true));
    assert_eq!(d["label"], json!(format!("Connect {}:{} to {}:{}", k1.tag, k1.points[0].1, k2.tag, k2.points[0].1)));
    let kinds: Vec<&str> = d["diff"]["added"].as_array().unwrap().iter().filter_map(|o| o["kind"].as_str()).collect();
    assert!(kinds.contains(&"route") && kinds.contains(&"wire"), "{d}");
    let joined = &d["diff"]["nets"]["joined"];
    assert_eq!(joined.as_array().map(Vec::len), Some(1), "{d}");
    assert_eq!(joined[0]["before"].as_array().map(Vec::len), Some(2), "{d}");
    assert!(d["reply"]["wire"].is_string(), "the reply as it would be: {d}");

    // The real command records exactly the ops the dry run showed, and answers as it said.
    let r = c.exec("connectpoints", connect(&k1, &k2));
    let t = c.log().last().cloned().unwrap();
    let recorded: Vec<Value> = t.ops.iter().map(|op| ecad_file::record::op_value(op).unwrap()).collect();
    assert_eq!(json!(recorded), d["ops"]);
    assert_eq!((r["route"].clone(), r["wire"].clone()), (d["reply"]["route"].clone(), d["reply"]["wire"].clone()));
}

#[test]
fn a_dry_run_runs_with_writes_off_and_records_nothing() {
    let dir = TempDir::new("dryrun");
    let path = dir.file("dry.ecadproj");
    let (from, to) = {
        let mut c = Client::new(EcadMcp::create(&path, Options { write: true, ..Options::default() }).unwrap());
        let (k1, k2) = (coil(&mut c, [30, 65]), coil(&mut c, [90, 65]));
        c.ok("save", json!({}));
        (k1.points[0].0.clone(), k2.points[0].0.clone())
    };
    let (s, _) = EcadMcp::open(&path, Options::default()).unwrap();
    let mut r = Client::new(s);
    let before = state(&mut r);
    let params = json!({"from": from, "to": to});
    let d = dry(&mut r, "connectpoints", params.clone());
    assert_eq!(d["dry_run"], json!(true));
    assert!(d["ops"].as_array().is_some_and(|o| !o.is_empty()), "{d}");
    assert_eq!(state(&mut r), before);
    assert_eq!(r.refused("execute", json!({"command": "connectpoints", "params": params})), policy::WRITES_OFF, "without dry_run: refused");
}

#[test]
fn dry_run_is_offered_for_generic_commands_only() {
    let mut r = reader();
    // A read: its reply, no ops.
    let d = dry(&mut r, "project", json!({}));
    assert_eq!((d["label"].clone(), d["ops"].clone()), (Value::Null, json!([])));
    assert_eq!(d["reply"]["pages"].as_array().map(Vec::len), Some(1), "{d}");
    // A session command draws on the page: refused, nothing recorded.
    let before = r.log();
    let m = r.refused("execute", json!({"command": "wire", "params": {"points": [[0, 0], [10, 0]]}, "dry_run": true}));
    assert_eq!(
        m,
        "Refused: `wire` needs the drawing session and cannot be dry-run; generic commands can (describe_command marks them `dry_run: true`). Nothing was changed."
    );
    assert_eq!(m, gate::dry_run_refused("wire"));
    let m = r.refused("execute", json!({"command": "project", "params": {}, "dry_run": "yes"}));
    assert_eq!(m, "`dry_run` must be true or false");
    assert_eq!(r.log(), before);
    // Files stay refused in a dry run too.
    let m = r.refused("execute", json!({"command": "bom", "params": {"path": "x.csv"}, "dry_run": true}));
    assert!(m.contains("names a file"), "{m}");
    // describe_command and list_commands say which commands can be dry-run.
    assert_eq!(r.ok("describe_command", json!({"id": "connectpoints"}))["dry_run"], json!(true));
    assert_eq!(r.ok("describe_command", json!({"id": "wire"}))["dry_run"], json!(false));
    let listed = r.ok("list_commands", json!({"filter": "connectpoints"}));
    assert_eq!(listed[0]["dry_run"], json!(true), "{listed}");
    let tools = r.request("tools/list", json!({}));
    let execute = tools["result"]["tools"].as_array().unwrap().iter().find(|t| t["name"] == "execute").unwrap().clone();
    assert_eq!(execute["inputSchema"]["properties"]["dry_run"], json!({"type": "boolean"}), "{execute}");
}

#[test]
fn a_dry_run_leaves_the_conflicts_waiting_and_the_next_tag_as_they_were() {
    let mut c = writer(SEED);
    let k1 = coil(&mut c, [30, 65]);
    let device: ecad_model::DeviceId = serde_json::from_value(json!(k1.device)).unwrap();
    let waiting = vec![ecad_electrical::symbols::proposals::Conflict {
        component: device,
        aspect: ecad_electrical::locations::designations::Aspect::Location,
        from: "?".into(),
        to: "+A1".into(),
        to_key: "A1".into(),
        all_symbols: true,
        half: None,
    }];
    let conflicts = |c: &mut Client| c.s.with_session(|s, p| p.read(s, |p, _| p.conflicts.clone()).unwrap()).unwrap();
    c.s.with_session(|s, p| p.configure(s, |p| p.conflicts = waiting.clone()).unwrap()).unwrap();

    // A dry run of a command that takes the next free tag: the real command then takes the same one.
    let d = dry(&mut c, "cablenew", json!({}));
    assert!(d["ops"].as_array().is_some_and(|o| !o.is_empty()), "{d}");
    assert_eq!(conflicts(&mut c), waiting, "a dry run leaves the conflicts waiting");
    let d2 = dry(&mut c, "cablenew", json!({}));
    assert_eq!(d2["reply"]["tag"], d["reply"]["tag"], "a second dry run is offered the same tag");
    let r = c.exec("cablenew", json!({}));
    assert_eq!(r["tag"], d["reply"]["tag"], "the command takes the tag its dry run showed: {r}");
    assert_eq!(r["cable"], d["reply"]["cable"]);
    assert!(conflicts(&mut c).is_empty(), "the real edit leaves the conflicts waiting, as any edit does");
}

#[test]
fn a_dry_run_flag_left_on_never_stops_a_real_write() {
    let mut c = writer(SEED);
    let (k1, k2) = (coil(&mut c, [30, 65]), coil(&mut c, [90, 65]));
    // As if a dry run could not reset it.
    c.s.with_session(|s, p| p.configure(s, |p| p.caller.dry_run = true).unwrap()).unwrap();
    let before = c.log().len();
    let r = c.exec("connectpoints", connect(&k1, &k2));
    assert!(r.get("dry_run").is_none(), "a real write answers for real: {r}");
    assert_one_by_agent(&mut c, before, "connectpoints");
    assert!(!c.s.with_session(|s, p| p.read(s, |p, _| p.caller.dry_run).unwrap()).unwrap());
}
