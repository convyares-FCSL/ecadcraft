//! PLC racks and cards through MCP: on a project saved at a path with spaces and non-ASCII letters, every
//! PLC write (`place` of a card body with rack and slot, `plcslot`, `setprop plc.*`, `setdefault
//! plc.*`, `place` of a cell with device and channel, `plcchannels`, `plcchannel`, `plcaddress`)
//! records one transaction by `Author::Agent(<client>)`; reopened with writes off each is refused
//! and records nothing, and `plcracks`, `checks` and `defaults {group: "PLC"}` read and record
//! nothing. The merge preview names a rack by its tag, never by its hex ID.

use ecad_engine::agent::policy;
use ecad_mcp::{EcadMcp, Options};
use ecad_model::Op;
use serde_json::{Value, json};

use crate::common::assert_one_by_agent;
use crate::mcp_contracts::{Client, TempDir};

fn hex(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or_else(|| panic!("no {key} in {v}")).to_string()
}

fn sets_key(ops: &[Op], key: &str) -> bool {
    // A module's station and slot are fields, set on the device it creates.
    let has = |d: &ecad_model::Device| {
        let ecad_model::DeviceType::PlcModule(m) = &d.device_type else { return false };
        match key {
            "plc.rack" => m.rack.is_some(),
            "plc.slot" => m.slot.is_some(),
            _ => key
                .strip_prefix("plc.ch.")
                .and_then(|r| r.split_once('.'))
                .and_then(|(i, what)| Some((m.channel(i.parse().ok()?)?, what)))
                .is_some_and(|(ch, what)| match what {
                    "text" => ch.text.is_some(),
                    "address" => ch.address.is_some(),
                    "tag" => ch.tag.is_some(),
                    _ => ch.safe.is_some(),
                }),
        }
    };
    ops.iter().any(|o| match o {
        Op::SetProperty { key: k, .. } => k == key,
        Op::CreateDevice { device, .. } | Op::ModifyDevice { after: device, .. } => has(device),
        _ => false,
    })
}

const KINDS_A: [&str; 4] = ["slot-twice", "rack-missing", "slot-range", "unracked"];
const KINDS_B: [&str; 7] = ["channel-twice", "channel-over", "channel-type", "address-overlap", "address-twice", "address-overflow", "no-address"];

/// The PLC reads; `b`: with the channel and address Checks kinds too.
fn reads(c: &mut Client, b: bool) -> Value {
    let mut kinds: Vec<&str> = KINDS_A.to_vec();
    if b {
        kinds.extend(KINDS_B);
    }
    json!({
        "plcracks": c.exec("plcracks", json!({})),
        "checks": c.exec("checks", json!({"kinds": kinds})),
        "defaults": c.exec("defaults", json!({"group": "PLC"})),
    })
}

/// The rack writes (cards placed in a rack, slots, channel count, the project's slot count), each
/// checked as one agent transaction. Returns the IDs used.
struct Ids {
    rack: String,
    di: String,
    ai: String,
}

fn writes_a(c: &mut Client) -> Ids {
    let n = c.log().len();
    let rack = c.exec("place", json!({"symbol": "plccpu", "at": [100, 200]}));
    assert_one_by_agent(c, n, "place plccpu");
    let rack = hex(&rack, "device");
    // The pack's 20 mm pitch.
    for x in [100, 120, 140, 160] {
        c.exec("wire", json!({"points": [[x, 450], [x, 350]]}));
    }
    let n = c.log().len();
    let di = c.exec("place", json!({"symbol": "plcdi", "at": [140, 200], "rack": rack, "slot": 2}));
    let ops = assert_one_by_agent(c, n, "place card body with rack and slot").ops;
    assert!(sets_key(&ops, "plc.rack") && sets_key(&ops, "plc.slot"), "{ops:?}");
    let di = hex(&di, "device");
    let n = c.log().len();
    let ai = hex(&c.exec("place", json!({"symbol": "plcai", "at": [180, 200]})), "device");
    assert_one_by_agent(c, n, "place card body, defaults");
    let n = c.log().len();
    let v = c.exec("plcslot", json!({"card": ai, "slot": 5}));
    assert_one_by_agent(c, n, "plcslot");
    assert!(v.to_string().contains("-N01"), "replies name the rack by tag: {v}");
    let n = c.log().len();
    c.exec("plcslot", json!({"card": ai, "slot": 2, "swap": true}));
    assert_one_by_agent(c, n, "plcslot swap");
    let n = c.log().len();
    c.exec("setprop", json!({"device": di, "key": "plc.channels", "value": "8"}));
    assert_one_by_agent(c, n, "setprop plc.channels");
    let n = c.log().len();
    c.exec("setdefault", json!({"key": "plc.slots", "level": "project", "value": 16}));
    assert_one_by_agent(c, n, "setdefault plc.slots");
    Ids { rack, di, ai }
}

/// The channel and address writes, each checked as one agent transaction.
fn writes_b(c: &mut Client, ids: &Ids) {
    let (rack, di, ai) = (&ids.rack, &ids.di, &ids.ai);
    let n = c.log().len();
    let v = c.exec("plcchannels", json!({"card": di, "from": [90, 400], "to": [170, 400]}));
    let ops = assert_one_by_agent(c, n, "plcchannels fence").ops;
    assert!(ops.iter().filter(|o| matches!(o, Op::AddConnectionPoint { .. })).count() >= 4, "{v}");
    let n = c.log().len();
    c.exec("plcchannels", json!({"card": di, "rest": true, "at": [300, 400]}));
    assert_one_by_agent(c, n, "plcchannels rest");
    let n = c.log().len();
    c.exec("place", json!({"symbol": "chai", "at": [100, 300], "device": ai, "channel": 2}));
    assert_one_by_agent(c, n, "place cell with device and channel");
    let n = c.log().len();
    c.exec("plcchannel", json!({"card": di, "channel": 1, "text": "Door closed", "address": "I9.9"}));
    let ops = assert_one_by_agent(c, n, "plcchannel").ops;
    assert!(sets_key(&ops, "plc.ch.1.text") && sets_key(&ops, "plc.ch.1.address"), "{ops:?}");
    let n = c.log().len();
    c.exec("plcchannel", json!({"card": ai, "channel": 2, "pins": {"U+": "21"}}));
    assert_one_by_agent(c, n, "plcchannel pins");
    for (what, p) in [
        ("plcaddress style", json!({"rack": rack, "style": "iec"})),
        ("plcaddress starts", json!({"rack": rack, "input_start": 10, "output_start": 20})),
        ("plcaddress fix", json!({"rack": rack, "fix": true})),
        ("plcaddress clear", json!({"rack": rack, "clear": true})),
        ("plcaddress card", json!({"card": ai, "input_start": 40, "size": 16})),
    ] {
        let n = c.log().len();
        c.exec("plcaddress", p);
        assert_one_by_agent(c, n, what);
    }
    let n = c.log().len();
    // The station's own address style is its field.
    c.exec("setprop", json!({"device": rack, "key": "plc.address.style", "value": "slot"}));
    assert_one_by_agent(c, n, "setprop plc.address.style");
}

/// The rack writes by the agent; reopened with writes off they are refused, and `plcracks`,
/// `checks` and `defaults {group: "PLC"}` read and record nothing.
#[test]
fn plc_rack_writes_by_the_agent_then_refused_with_writes_off() {
    let dir = TempDir::new("t045a Schaltpl\u{e4}ne mit Leerzeichen");
    let path = dir.file("SPS -N01 (Rack).ecad");
    let (ids, before) = {
        let mut c = Client::new(EcadMcp::create(&path, Options { write: true, agent: None }).unwrap());
        let ids = writes_a(&mut c);
        let r = reads(&mut c, false);
        assert_eq!(c.ok("save", json!({}))["saved"], json!(true));
        (ids, r)
    };
    let (s, _) = EcadMcp::open(&path, Options { write: false, agent: None }).unwrap();
    let mut r = Client::new(s);
    let log = r.log();
    assert_eq!(reads(&mut r, false), before, "the reads give what they gave before the save");
    let keys = r.exec("defaults", json!({"group": "PLC"}));
    for k in ["plc.slots", "plc.slot.first", "plc.card.caption"] {
        assert!(keys.to_string().contains(k), "{k}: {keys}");
    }
    for (cmd, p) in [
        ("place", json!({"symbol": "plcdq", "at": [220, 200], "rack": ids.rack, "slot": 3})),
        ("plcslot", json!({"card": ids.di, "slot": 7})),
        ("plcslot", json!({"card": ids.ai, "rack": null})),
        ("setprop", json!({"device": ids.di, "key": "plc.channels", "value": "16"})),
        ("setdefault", json!({"key": "plc.slots", "level": "project", "value": 8})),
    ] {
        let m = r.refused("execute", json!({"command": cmd, "params": p}));
        assert_eq!(m, policy::WRITES_OFF, "{cmd}");
    }
    assert_eq!(r.log(), log, "nothing recorded with writes off");
}

#[test]
fn plc_writes_by_the_agent_then_refused_with_writes_off() {
    let dir = TempDir::new("t045 Schaltpl\u{e4}ne mit Leerzeichen");
    let path = dir.file("SPS -N01 (Rack).ecad");
    let (ids, before) = {
        let mut c = Client::new(EcadMcp::create(&path, Options { write: true, agent: None }).unwrap());
        let ids = writes_a(&mut c);
        writes_b(&mut c, &ids);
        let r = reads(&mut c, true);
        assert_eq!(c.ok("save", json!({}))["saved"], json!(true));
        (ids, r)
    };
    let (s, _) = EcadMcp::open(&path, Options { write: false, agent: None }).unwrap();
    let mut r = Client::new(s);
    let log = r.log();
    assert_eq!(reads(&mut r, true), before, "the reads give what they gave before the save");
    let keys = r.exec("defaults", json!({"group": "PLC"}));
    for k in ["plc.slots", "plc.address.style", "plc.pins", "plc.spare.text"] {
        assert!(keys.to_string().contains(k), "{k}: {keys}");
    }
    for (cmd, p) in [
        ("place", json!({"symbol": "plcdq", "at": [220, 200], "rack": ids.rack, "slot": 3})),
        ("plcslot", json!({"card": ids.di, "slot": 7})),
        ("setprop", json!({"device": ids.di, "key": "plc.channels", "value": "16"})),
        ("setdefault", json!({"key": "plc.slots", "level": "project", "value": 8})),
        ("place", json!({"symbol": "chdi", "at": [300, 300], "device": ids.di, "channel": 7})),
        ("plcchannels", json!({"card": ids.di, "rest": true})),
        ("plcchannel", json!({"card": ids.di, "channel": 0, "text": "x"})),
        ("plcaddress", json!({"rack": ids.rack, "fix": true})),
        ("plcaddress", json!({"card": ids.ai, "input_start": null})),
    ] {
        let m = r.refused("execute", json!({"command": cmd, "params": p}));
        assert_eq!(m, policy::WRITES_OFF, "{cmd}");
    }
    assert_eq!(r.log(), log, "nothing recorded with writes off");
}

/// Hostile PLC params through MCP: a JSON-RPC result with `isError`, never a panic, nothing written.
#[test]
fn hostile_plc_params_are_refused_and_record_nothing() {
    let mut c = Client::new(EcadMcp::in_memory("mcp t045", 0x7045_0001, Options { write: true, agent: None }).unwrap());
    let rack = hex(&c.exec("place", json!({"symbol": "plccpu", "at": [0, 0]})), "device");
    let card = hex(&c.exec("place", json!({"symbol": "plcdi", "at": [40, 0]})), "device");
    let n = c.log().len();
    for (cmd, p) in [
        ("plcslot", json!({"card": card, "slot": -1})),
        ("plcslot", json!({"card": card, "slot": "99999999999999999999"})),
        ("plcslot", json!({"card": rack, "slot": 1})),
        ("plcslot", json!({"card": "not hex"})),
        ("plcchannel", json!({"card": card, "channel": 999, "text": "x"})),
        ("plcchannel", json!({"card": card, "channel": 0, "text": "x".repeat(10_000)})),
        ("plcaddress", json!({"card": card, "input_start": 70000})),
        ("plcaddress", json!({"rack": rack, "style": "vendor"})),
        ("plcchannels", json!({"card": card, "from": [0, 0]})),
        ("setprop", json!({"device": card, "key": "plc.slot", "value": "1000"})),
    ] {
        let r = c.call("execute", json!({"command": cmd, "params": p}));
        assert_eq!(r["isError"], json!(true), "{cmd} {p}: {r}");
    }
    assert_eq!(c.log().len(), n, "a refusal records nothing");
}

/// Two branches move one card to two different racks; the merge preview's changes and its conflict
/// name the racks by tag, never by hex ID; the merge records `plc.rack` as an ID and the card ends
/// in the chosen rack.
#[test]
fn merge_preview_names_racks_by_tag() {
    let dir = TempDir::new("t045 merge");
    let path = dir.file("merge plc.ecad");
    let mut c = Client::new(EcadMcp::create(&path, Options { write: true, agent: None }).unwrap());
    let a01 = hex(&c.exec("place", json!({"symbol": "plccpu", "at": [0, 0]})), "device");
    let a20 = hex(&c.exec("place", json!({"symbol": "plcim", "at": [200, 0], "tag": "-A20"})), "device");
    let a30 = hex(&c.exec("place", json!({"symbol": "plcim", "at": [400, 0], "tag": "-A30"})), "device");
    let card = hex(&c.exec("place", json!({"symbol": "plcdi", "at": [40, 0], "rack": a01, "slot": 1})), "device");
    let other = hex(&c.exec("place", json!({"symbol": "plcdq", "at": [80, 0], "rack": a01, "slot": 2})), "device");
    c.ok("save", json!({}));
    c.exec("branch", json!({"name": "Option R"}));
    c.exec("plcslot", json!({"card": card, "rack": a20, "slot": 1}));
    c.exec("plcslot", json!({"card": other, "rack": a30, "slot": 4}));
    c.ok("save", json!({}));
    c.exec("switchbranch", json!({"branch": "main"}));
    c.exec("plcslot", json!({"card": card, "rack": a30, "slot": 1}));
    let pv = c.exec("merge", json!({"from": "Option R", "preview": true}));
    let mut shown = pv.clone();
    if let Some(o) = shown.as_object_mut() {
        o.remove("ancestor_point");
    }
    let text = shown.to_string().to_lowercase();
    for (t, id) in [("-N01", &a01), ("-A20", &a20), ("-A30", &a30)] {
        assert!(!text.contains(&id.to_lowercase()), "the merge preview shows {t}'s hex ID: {pv}");
    }
    let conflicts = pv["conflicts"].as_array().cloned().unwrap_or_default();
    let k =
        conflicts.iter().find(|k| k["id"].as_str().is_some_and(|i| i.contains("plc.rack"))).unwrap_or_else(|| panic!("a plc.rack conflict: {pv}"));
    assert!(k["main"].as_str().is_some_and(|m| m.contains("-A30")), "{k}");
    assert!(k["branch"].as_str().is_some_and(|b| b.contains("-A20")), "{k}");
    let changes = pv["changes"].to_string();
    assert!(changes.contains("-A30") || changes.contains("-N01S01"), "the other card's move names its rack by tag: {changes}");
    // Choose the branch's rack: the stored value is the ID again.
    let id = hex(k, "id");
    c.exec("merge", json!({"from": "Option R", "choices": {id: "branch"}}));
    let d = c.doc();
    let cid = ecad_model::DeviceId::parse(&card).unwrap();
    let ecad_model::DeviceType::PlcModule(m) = &d.devices()[&cid].device_type else { panic!("a module") };
    assert_eq!(m.rack.map(|r| r.hex()), Some(a20.clone()));
}

/// Each PLC command describes its params and its reply, and its answer reads as its reply type.
#[test]
fn the_plc_commands_describe_and_answer_as_their_types() {
    use ecad_electrical::plc::commands::address::PlcaddressReply;
    use ecad_electrical::plc::commands::channel::PlcchannelReply;
    use ecad_electrical::plc::commands::exchange::{PlcexportReply, PlcimportReply};
    use ecad_electrical::plc::commands::iolist::IolistReply;
    use ecad_electrical::plc::commands::racks::{PlccardtypeReply, PlcracksReply, PlcslotReply, RackEntry};
    use ecad_electrical::plc::commands::tags::PlcmaketagsReply;
    use ecad_engine::plc::commands::channels::PlcchannelsReply;
    use ecad_engine::plc::commands::page::PlcpageReply;
    fn read<T: ecad_electrical::commands::run::Reply>(v: Value) -> T {
        serde_json::from_value(v.clone()).unwrap_or_else(|e| panic!("{e}: {v}"))
    }
    let dir = TempDir::new("plc typed");
    let mut c = Client::new(EcadMcp::create(&dir.file("plc.ecad"), Options { write: true, agent: None }).unwrap());
    for id in [
        "plcslot",
        "plcracks",
        "plccardtype",
        "plcchannel",
        "iolist",
        "plcaddress",
        "plcmaketags",
        "plcexport",
        "plcimport",
        "plcchannels",
        "plcpage",
    ] {
        let d = c.ok("describe_command", json!({"id": id}));
        assert!(d["params"].is_object() && d["reply"].is_object(), "{id}: {d}");
    }
    let ids = writes_a(&mut c);
    let slot: PlcslotReply = read(c.exec("plcslot", json!({"card": ids.ai, "slot": 6})));
    assert!(slot.changed && slot.slot == Some(6) && slot.rack.is_some_and(|r| r.hex() == ids.rack), "{slot:?}");
    let ty: PlccardtypeReply = read(c.exec("plccardtype", json!({"card": ids.ai, "type": "AO"})));
    assert!(ty.changed && ty.kind.as_deref() == Some("AO"), "{ty:?}");
    let drawn: PlcchannelsReply = read(c.exec("plcchannels", json!({"card": ids.di, "from": [90, 400], "to": [170, 400]})));
    assert_eq!(drawn.channels.len(), 4, "{drawn:?}");
    let ch: PlcchannelReply = read(c.exec("plcchannel", json!({"card": ids.di, "channel": 1, "text": "Door closed"})));
    assert!(ch.changed && ch.channel == 1, "{ch:?}");
    let address: PlcaddressReply = read(c.exec("plcaddress", json!({"card": ids.ai, "input_start": 40})));
    assert!(address.changed, "{address:?}");
    let tags: PlcmaketagsReply = read(c.exec("plcmaketags", json!({"card": ids.di})));
    assert!(tags.made >= 1 && tags.cards.len() == 1, "{tags:?}");
    let io: IolistReply = read(c.exec("iolist", json!({"card": ids.di})));
    assert!(io.rows.iter().any(|r| r.text.as_deref() == Some("Door closed")), "{io:?}");
    let racks: PlcracksReply = read(c.exec("plcracks", json!({})));
    let entries = &racks.racks[0].cards;
    assert!(entries.iter().any(|e| matches!(e, RackEntry::Free { .. })), "{entries:?}");
    assert!(entries.iter().any(|e| matches!(e, RackEntry::Card(card) if card.card.hex() == ids.di)), "{entries:?}");
    let PlcexportReply::Text { text, rows, .. } = read(c.exec("plcexport", json!({}))) else { panic!("no path: the text") };
    assert!(rows >= 1, "{text}");
    let import: PlcimportReply = read(c.exec("plcimport", json!({"text": text, "dry_run": true})));
    assert!(!import.written, "{import:?}");
    let page: PlcpageReply = read(c.exec("plcpage", json!({"card": ids.ai})));
    assert!(!page.channels.is_empty() && page.card.hex() == ids.ai, "{page:?}");
}

/// A card an agent grows is numbered as one made that long, in the step that grows it: by a channel beyond its count,
/// or by its count.
#[test]
fn a_card_grown_by_an_agent_is_renumbered_in_the_same_step() {
    let mut c = Client::new(EcadMcp::in_memory("mcp pins", 0x7045_0002, Options { write: true, agent: None }).unwrap());
    let pins = |c: &mut Client, card: &str| -> Vec<String> {
        let id = ecad_model::DeviceId(ecad_model::hex_id(card.rsplit('-').next().unwrap()).unwrap());
        c.doc()
            .connection_points_of(id)
            .filter(|(_, p)| p.key.as_ref().is_some_and(|k| k.channel().is_some()))
            .filter_map(|(_, p)| p.label.as_ref().map(ToString::to_string))
            .collect()
    };
    let sorted = |mut v: Vec<String>| {
        v.sort();
        v
    };
    let card = hex(&c.exec("place", json!({"symbol": "chtc", "at": [100, 300]})), "device");
    let n = c.log().len();
    let v = c.exec("place", json!({"symbol": "chtc", "at": [300, 300], "device": card, "channel": 7}));
    assert_one_by_agent(&mut c, n, "place a channel beyond the count");
    assert!(v["message"].as_str().unwrap().contains("renumbered"), "{v}");
    assert_eq!(sorted(pins(&mut c, &card)), ["1", "16", "8", "9"]);
    let n = c.log().len();
    c.exec("setprop", json!({"device": card, "key": "plc.channels", "value": "16"}));
    assert_one_by_agent(&mut c, n, "setprop plc.channels");
    assert_eq!(sorted(pins(&mut c, &card)), ["1", "17", "24", "8"]);
}
