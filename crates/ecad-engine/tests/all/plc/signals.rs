//! The PLC signal list (no live sync with a PLC tool: export and a one-way import): tags and safe
//! states, Drives, Make PLC variables, the generic CSV tag table, Import PLC variables, Export PLC variables, the slot
//! type, the node page in the book, Checks, and hostile files.

use ecad_electrical::plc::tagtable::{self, Caps, TagFormat};
use ecad_electrical::reports::kept::ReportModels;
use ecad_model::DeviceId;
use serde_json::{Value, json};

use crate::common::H;
use crate::plc::contracts::by_tag;

/// The generic tag table of fixture P56: `%Q2.2` is `Valve_In`, `%Q3.0` is missing, `%Q3.4` is
/// `Spare_Out4`, `%I8.0` is `Door_Sw`, and 300 memory tags.
pub(crate) const P56_TAGS: &str = include_str!("../../../../../tests/fixtures/plc/P56-tags.csv");
/// The same as a spreadsheet saves it: `;`, a BOM, capitalised headers.
pub(crate) const P56_TAGS_B: &str = include_str!("../../../../../tests/fixtures/plc/P56-tags-b.csv");

/// -N01S02's channels 0–8: (tag, description).
pub(crate) const A03: [(&str, &str); 9] = [
    ("Fan_On", "Fan contactor on"),
    ("Heater_On", "Heater relay on"),
    ("Valve_Inlet", "Inlet valve open"),
    ("Valve_Drain", "Drain valve open"),
    ("Lamp_Fault", "Fault lamp"),
    ("Lamp_Auto", "Automatic mode lamp"),
    ("Horn", "Alarm horn"),
    ("Pump2_Run", "Standby pump contactor"),
    ("Dosing_On", "Dosing pump on"),
];

/// Fixture P56's command lines: a CPU `-N01` with a DI slot `-N01S01` in slot 1, the DQ slot `-N01S02` in
/// slot 2 with channels 0–8 wired to lamps (channel 2 through terminal `-X01`), an AI, an AO and an
/// RTD slot; the node in the `percent` style with outputs from byte 2, so `-N01S02` is `%Q2.0–%Q3.7`;
/// -N01S02's tags and descriptions as the board.
pub(crate) fn p56_lines() -> Vec<String> {
    let mut v = vec![r#"place {"symbol":"plccpu","at":[30,250]}"#.to_string()];
    for (i, key) in ["plcdi", "plcdq", "plcai", "plcao", "plcrtd"].iter().enumerate() {
        v.push(format!(r#"place {{"symbol":"{key}","at":[{},250]}}"#, 70 + 40 * i));
    }
    v.push(r#"plcaddress {"node":"-N01","style":"percent","output_start":2}"#.into());
    for i in 0..9 {
        let x = 60 + 20 * i;
        v.push(format!(r#"place {{"symbol":"lamp","at":[{x},160]}}"#));
        v.push(format!(r#"wire {{"points":[[{x},155],[{x},60]]}}"#));
    }
    v.push(r#"place {"symbol":"terminal_block","at":[100,130]}"#.into());
    v.push(r#"plcchannels {"slot":"-N01S02","from":[55,100],"to":[225,100]}"#.into());
    for (ch, (tag, text)) in A03.iter().enumerate() {
        v.push(format!(r#"plcchannel {{"slot":"-N01S02","channel":{ch},"plc_variable":"{tag}","text":"{text}"}}"#));
    }
    v
}

/// Run a `cmd {json}` line.
fn line(h: &mut H, l: &str) -> Result<Value, String> {
    let (cmd, p) = l.split_once(' ').unwrap_or((l, "{}"));
    h.run(cmd, serde_json::from_str(p).unwrap_or(json!({})))
}

struct F {
    h: H,
    a03: DeviceId,
}

fn p56(seed: u64) -> F {
    let mut h = H::new(seed);
    for l in p56_lines() {
        line(&mut h, &l).unwrap_or_else(|e| panic!("{l}: {e}"));
    }
    let a03 = by_tag(&h.doc(), "-N01S02");
    F { h, a03 }
}

fn rows(h: &mut H, slot: &str) -> Vec<Value> {
    h.run("iolist", json!({"slot": slot, "limit": 2000})).unwrap()["rows"].as_array().cloned().unwrap()
}

fn same_as_built(h: &mut H) {
    let (kept, built) =
        h.cfg(|p| (p.reports().plc.clone(), ReportModels::build_with(p.ledger.document(), &ecad_engine::styles::draw::LOOK).plc.clone()));
    assert!(kept == built, "the kept PLC model differs from a rebuild");
}

fn import(h: &mut H, text: &str, extra: Value) -> Result<Value, String> {
    let mut p = json!({"text": text, "name": "P56-tags.csv"});
    if let (Some(o), Some(e)) = (p.as_object_mut(), extra.as_object()) {
        o.extend(e.clone());
    }
    h.run("plcimport", p)
}

// ---------------------------------------------------------------- the rows

#[test]
fn a_b_rows_carry_tag_safe_drives_and_test() {
    let F { mut h, .. } = p56(5601);
    let r = rows(&mut h, "-N01S02");
    assert_eq!(r.len(), 16);
    assert_eq!(r[0]["address"], "%Q2.0", "the percent style");
    assert_eq!(r[8]["address"], "%Q3.0");
    assert_eq!(r[2]["plc_variable"], "Valve_Inlet");
    assert_eq!(r[2]["safe"], "off");
    assert_eq!(r[2]["safe_default"], true);
    assert_eq!(r[2]["test"], Value::Null);
    assert_eq!(r[9]["plc_variable"], Value::Null);
    assert_eq!(r[9]["state"], "spare");
    let di = rows(&mut h, "-N01S01");
    assert_eq!(di[0]["safe"], Value::Null, "inputs have no safe state");
    let nodes = h.run("plcnodes", json!({})).unwrap();
    let a03 = nodes["nodes"][0]["slots"].as_array().unwrap().iter().find(|c| c["tag"] == "-N01S02").cloned().unwrap();
    assert_eq!(a03["kind_words"], "16 outputs, 24 V", "the signal");
    assert_eq!(a03["used"].as_u64().unwrap() + a03["reserved"].as_u64().unwrap(), 9);
}

// ---------------------------------------------------------------- tags

#[test]
fn a_tag_is_one_transaction_and_a_duplicate_is_refused_in_words() {
    let F { mut h, a03 } = p56(5602);
    let head = h.head();
    h.run("plcchannel", json!({"slot": "-N01S02", "channel": 9, "plc_variable": "Spare_9"})).unwrap();
    assert_eq!(h.head(), head + 1);
    let e = h.run("plcchannel", json!({"slot": "-N01S02", "channel": 10, "plc_variable": "valve_INLET"})).unwrap_err();
    assert_eq!(e, "PLC variable \"valve_INLET\" is already -N01S02 channel 2 (%Q2.2).");
    assert_eq!(h.head(), head + 1, "refused: nothing recorded");
    // The same tag on another PLC's slot is fine: none here, so another node is not needed; the
    // same channel keeping its own tag is not a duplicate.
    h.run("plcchannel", json!({"slot": "-N01S02", "channel": 2, "plc_variable": "Valve_Inlet"})).unwrap();
    h.cmdline("u");
    assert!(!crate::common::plc_view(&h.doc(), a03).contains_key("plc.ch.9.plc_variable"), "u undoes the tag");
    let e = h.run("plcchannel", json!({"slot": "-N01S02", "channel": 9, "plc_variable": "x".repeat(129)})).unwrap_err();
    assert!(e.contains("1 to 128 characters"), "{e}");
    let e = h.run("plcchannel", json!({"slot": "-N01S02", "channel": 9, "plc_variable": "bad\u{7}tag"})).unwrap_err();
    assert!(e.contains("control"), "{e}");
    same_as_built(&mut h);
}

// ---------------------------------------------------------------- safe states

#[test]
fn safe_states_default_and_follow_setdefault() {
    let F { mut h, .. } = p56(5603);
    h.run("plcchannel", json!({"slot": "-N01S02", "channel": 4, "safe": "On"})).unwrap();
    let r = rows(&mut h, "-N01S02");
    assert_eq!((r[4]["safe"].clone(), r[4]["safe_default"].clone()), (json!("on"), json!(false)));
    assert_eq!((r[1]["safe"].clone(), r[1]["safe_default"].clone()), (json!("off"), json!(true)));
    h.run("setdefault", json!({"key": "plc.safe.dq", "level": "project", "value": "on"})).unwrap();
    let r = rows(&mut h, "-N01S02");
    assert_eq!(r[1]["safe"], "on", "an unset channel follows the default");
    h.run("setdefault", json!({"key": "plc.safe.dq", "level": "project", "value": "hold"})).unwrap();
    let r = rows(&mut h, "-N01S02");
    assert_eq!(r[4]["safe"], "on", "a set channel keeps its own");
    assert_eq!(r[1]["safe"], "hold");
    let e = h.run("plcchannel", json!({"slot": "-N01S02", "channel": 4, "safe": "4 mA"})).unwrap_err();
    assert!(e.contains("Off, On or Hold"), "{e}");
    let e = h.run("plcchannel", json!({"slot": "-N01S01", "channel": 0, "safe": "off"})).unwrap_err();
    assert!(e.contains("only outputs"), "{e}");
    h.run("plcchannel", json!({"slot": "-N01S04", "channel": 0, "safe": " 4 mA "})).unwrap();
    assert_eq!(rows(&mut h, "-N01S04")[0]["safe"], "4 mA");
    let e = h.run("plcchannel", json!({"slot": "-N01S04", "channel": 0, "safe": "9999 mA and more"})).unwrap();
    assert_eq!(e["changed"], true, "16 characters is the limit: {e}");
    let e = h.run("plcchannel", json!({"slot": "-N01S04", "channel": 0, "safe": "9999 mA and more!"})).unwrap_err();
    assert!(e.contains("1 to 16"), "{e}");
    same_as_built(&mut h);
}

// ---------------------------------------------------------------- Drives

#[test]
fn drives_reaches_the_end_device_through_a_connection_point() {
    let F { mut h, .. } = p56(5604);
    let r = rows(&mut h, "-N01S02");
    let d = r[2]["drives"].as_array().unwrap();
    assert_eq!(d.len(), 1, "the terminal is left out: {d:?}");
    assert_eq!(d[0]["device"], "-P03");
    let t = r[2]["targets"].as_array().unwrap();
    assert!(t.iter().any(|x| x["device"] == "-X01"), "the terminal is still a target: {t:?}");
    assert_eq!(r[0]["drives"][0]["device"], "-P01");
}

// ---------------------------------------------------------------- import

#[test]
fn export_then_import_round_trips_and_counts_untagged() {
    let F { mut h, a03 } = p56(5608);
    h.run("plcchannel", json!({"slot": "-N01S02", "channel": 10, "text": "Reserved, no tag"})).unwrap();
    let head = h.head();
    let v = h.run("plcexport", json!({"cpu": "-N01"})).unwrap();
    assert_eq!(h.head(), head, "export records nothing");
    assert_eq!(v["rows"], 9);
    assert_eq!(v["left_out"]["no_plc_variable"], 1, "{v}");
    assert!(v["message"].as_str().unwrap().contains("left out 1 without a PLC variable"), "{v}");
    let text = v["text"].as_str().unwrap().to_string();
    assert!(text.starts_with("name,address,type,comment,slot,channel,safe,drives,page,range,safety\r\n"), "{text}");
    // Device tags start with `-`, which a spreadsheet reads as a formula: written as text.
    assert!(text.contains("Valve_Inlet,%Q2.2,Bool,Inlet valve open,'-N01S02,2,Off,'-P03:X2,"), "{text}");
    // Importing the project's own export changes nothing.
    let v = import(&mut h, &text, json!({})).unwrap();
    assert_eq!(v["written"], false, "{v}");
    assert_eq!(h.head(), head, "nothing to change: no transaction");
    // Clear two tags and a description; the export brings them back in one transaction.
    h.run("plcchannel", json!({"slot": "-N01S02", "channel": 2, "plc_variable": null, "text": null})).unwrap();
    h.run("plcchannel", json!({"slot": "-N01S02", "channel": 3, "plc_variable": null})).unwrap();
    let head = h.head();
    let v = import(&mut h, &text, json!({})).unwrap();
    assert_eq!(h.head(), head + 1);
    assert_eq!((v["plc_variables"].clone(), v["descriptions"].clone()), (json!(2), json!(1)), "{v}");
    let p = crate::common::plc_view(&h.doc(), a03);
    assert_eq!(p.get("plc.ch.2.plc_variable").map(String::as_str), Some("Valve_Inlet"));
    assert_eq!(p.get("plc.ch.2.text").map(String::as_str), Some("Inlet valve open"));
    same_as_built(&mut h);
}

#[test]
fn import_an_io_list_fills_tags_and_descriptions_one_way() {
    let F { mut h, a03 } = p56(5605);
    let head = h.head();
    let v = import(&mut h, P56_TAGS, json!({"dry_run": true})).unwrap();
    assert_eq!(h.head(), head, "a dry run records nothing");
    assert_eq!((v["read"].clone(), v["io"].clone()), (json!(310), json!(10)), "{v}");
    assert_eq!(v["skipped"]["not_io"], 300);
    assert_eq!(v["plc_variables"], 2, "Valve_In at %Q2.2 and Spare_Out4 at %Q3.4: {v}");
    assert_eq!(v["no_slot"], json!(["%I8.0"]));
    let m = v["message"].as_str().unwrap();
    assert!(m.starts_with("P56-tags.csv would set: 2 PLC variables and 2 descriptions on -N01S02"), "{m}");

    let v = import(&mut h, P56_TAGS, json!({})).unwrap();
    assert_eq!(h.head(), head + 1, "one transaction");
    assert_eq!(v["written"], true);
    let label = h.p(|p| p.ledger.log().last().map(|t| t.label.clone()));
    assert_eq!(label.as_deref(), Some("Import PLC variables: -A03"));
    let p = crate::common::plc_view(&h.doc(), a03);
    assert_eq!(p.get("plc.ch.2.plc_variable").map(String::as_str), Some("Valve_In"));
    assert_eq!(p.get("plc.ch.2.text").map(String::as_str), Some("Inlet valve"));
    assert_eq!(p.get("plc.ch.12.plc_variable").map(String::as_str), Some("Spare_Out4"));
    assert_eq!(p.get("plc.ch.8.plc_variable").map(String::as_str), Some("Dosing_On"), "a channel not in the list keeps its tag");
    assert!(!h.doc().display().keys().any(|k| k.starts_with("plc.sync.")), "nothing of the table is kept");
    same_as_built(&mut h);
    h.cmdline("u");
    let p = crate::common::plc_view(&h.doc(), a03);
    assert_eq!(p.get("plc.ch.2.plc_variable").map(String::as_str), Some("Valve_Inlet"), "u undoes the import whole");
    assert!(!p.contains_key("plc.ch.12.plc_variable"));
    // `what: tags` leaves descriptions alone; the `;` variant reads the same.
    let v = import(&mut h, P56_TAGS_B, json!({"what": "plc_variables"})).unwrap();
    assert_eq!((v["plc_variables"].clone(), v["descriptions"].clone()), (json!(2), json!(0)), "{v}");
}

#[test]
fn an_import_that_would_give_two_channels_one_tag_is_refused_whole() {
    let F { mut h, .. } = p56(5609);
    let head = h.head();
    // Two names that differ only in case, at two addresses.
    let e = import(&mut h, "name,address\nPump,%Q3.1\nPUMP,%Q3.2\n", json!({})).unwrap_err();
    assert!(
        e.starts_with("The import would give two channels the PLC variable \"PUMP\": -N01S02 channel 9 (%Q3.1) and -N01S02 channel 10 (%Q3.2)."),
        "{e}"
    );
    // A name a channel outside the list already holds.
    let e = import(&mut h, "name,address\nHorn,%Q3.1\n", json!({})).unwrap_err();
    assert!(e.contains("\"Horn\"") && e.contains("-N01S02 channel 6") && e.ends_with("Nothing was imported."), "{e}");
    assert_eq!(h.head(), head, "nothing recorded");
    // A swap of two tags in one list is fine.
    import(&mut h, "name,address\nHorn,%Q2.0\nFan_On,%Q2.6\n", json!({})).unwrap();
    assert_eq!(h.head(), head + 1);
}

#[test]
fn other_files_and_a_missing_column_are_refused_in_words() {
    let F { mut h, .. } = p56(5618);
    let head = h.head();
    let e = import(&mut h, "PK\u{3}\u{4}\u{14}\u{0}\u{6}\u{0}[Content_Types].xml", json!({})).unwrap_err();
    assert_eq!(e, tagtable::UNKNOWN);
    let e = import(&mut h, "Tag,Logical Address,Data Type\nA,%Q0.0,Bool\n", json!({})).unwrap_err();
    assert_eq!(e, tagtable::UNKNOWN);
    let e = import(&mut h, "name,type,comment\nA,Bool,x\n", json!({})).unwrap_err();
    assert_eq!(e, "The file has no \"address\" column.", "tester 056, F2");
    let e = h.run("plcimport", json!({"text": "name,address\n", "format": "tia"})).unwrap_err();
    assert!(e.contains("No tag table format \"tia\""), "{e}");
    // `name` is bounded.
    let e = h.run("plcimport", json!({"text": P56_TAGS, "name": "x".repeat(256)})).unwrap_err();
    assert!(e.contains("1 to 255 characters"), "{e}");
    let e = h.run("plcimport", json!({"text": P56_TAGS, "name": "a\u{7}b"})).unwrap_err();
    assert!(e.contains("control"), "{e}");
    let e = h.run("plcimport", json!({"text": P56_TAGS, "what": "everything"})).unwrap_err();
    assert!(e.contains("one of \"both\", \"plc_variables\", \"descriptions\""), "{e}");
    assert_eq!(h.head(), head, "refusals record nothing");
}

#[test]
fn exported_fields_never_run_as_formulas_and_read_back() {
    let F { mut h, a03 } = p56(5619);
    h.run("plcchannel", json!({"slot": "-N01S02", "channel": 0, "text": "=HYPERLINK(\"http://x\")"})).unwrap();
    h.run("plcchannel", json!({"slot": "-N01S02", "channel": 1, "text": "@SUM(A1)"})).unwrap();
    let text = h.run("plcexport", json!({})).unwrap()["text"].as_str().unwrap().to_string();
    assert!(text.contains("\"'=HYPERLINK(\"\"http://x\"\")\""), "{text}");
    assert!(text.contains(",'@SUM(A1),"), "{text}");
    h.run("plcchannel", json!({"slot": "-N01S02", "channel": 0, "text": null})).unwrap();
    import(&mut h, &text, json!({})).unwrap();
    let p = crate::common::plc_view(&h.doc(), a03);
    assert_eq!(p.get("plc.ch.0.text").map(String::as_str), Some("=HYPERLINK(\"http://x\")"), "read back as written");
}

#[test]
fn the_first_node_adds_no_page_and_says_where_to_add_it() {
    let mut h = H::new(5620);
    let nodes = |h: &mut H| {
        let d = h.doc();
        d.page_order().iter().filter(|p| ecad_electrical::pages::generated::kind_of(&d, **p) == Some(ecad_model::GenKind::PlcNodes)).count()
    };
    let pages = h.doc().page_order().len();
    let v = line(&mut h, r#"place {"symbol":"plccpu","at":[30,250]}"#).unwrap();
    assert_eq!(h.doc().page_order().len(), pages, "no page is added by itself");
    assert_eq!(nodes(&mut h), 0);
    assert!(v["message"].as_str().is_some_and(|m| m.ends_with(ecad_electrical::plc::sheets::ADD_NODES_PAGE)), "{v}");
    // Added by the person, with the number they chose: a Report page, with no `page.type` written
    // (only a type that differs from the kind's is stored).
    let r = h.run("newpage", serde_json::json!({"generated": "plcnodes", "number": "900"})).unwrap();
    assert_eq!(r["number"], serde_json::json!("900"));
    assert_eq!(nodes(&mut h), 1);
    let first = h.first_page();
    h.activate(first);
    {
        let d = h.doc();
        let pg = d.page_order().iter().copied().find(|p| ecad_electrical::pages::generated::kind_of(&d, *p) == Some(ecad_model::GenKind::PlcNodes));
        let page = &d.pages()[&pg.unwrap()];
        assert!(page.page_type.is_none());
        assert_eq!(ecad_model::document::sheet::page_type_of(&d, page), ecad_model::StyleRef::Builtin("report".into()));
    }
    // A second node while the page is in the book: no hint, no page.
    let v = line(&mut h, r#"place {"symbol":"plccpu","at":[30,350]}"#).unwrap();
    assert!(!v.to_string().contains(ecad_electrical::plc::sheets::ADD_NODES_PAGE), "{v}");
    assert_eq!(nodes(&mut h), 1);
}

#[test]
fn a_channel_count_below_the_channels_in_use_is_refused_in_words() {
    let F { mut h, a03 } = p56(5621);
    let set = |h: &mut H, n: &str| h.run("setprop", json!({"device": a03.hex(), "key": "plc.channels", "value": n}));
    // A described but unwired channel is kept too.
    h.run("plcchannel", json!({"slot": "-N01S02", "channel": 12, "text": "Spare valve"})).unwrap();
    let head = h.head();
    // -N01S02 (DQ, 16 channels) has channels 0-8 in use.
    let e = set(&mut h, "8").unwrap_err();
    assert!(e.contains("from 16 to 8") && e.contains("8 (") && e.contains("12 (description)"), "{e}");
    let e = set(&mut h, "9").unwrap_err();
    assert!(e.contains("channel 12 (description)"), "{e}");
    assert_eq!(h.head(), head, "refused: nothing recorded");
    set(&mut h, "13").unwrap();
    assert_eq!(h.cfg(|p| ecad_electrical::plc::node::channel_count(p.ledger.document(), a03)), 13);
}

#[test]
fn a_type_change_keeps_tags_and_descriptions_and_changes_the_signal_type() {
    let F { mut h, a03 } = p56(5622);
    h.run("plcchannel", json!({"slot": "-N01S02", "channel": 4, "safe": "on"})).unwrap();
    let head = h.head();
    // DQ to DI: 16 channels each, so every signal fits.
    let v = h.run("plctype", json!({"slot": "-N01S02", "plc_type": "DI"})).unwrap();
    assert_eq!(h.head(), head + 1, "{v}");
    assert_eq!(
        v["message"],
        "-N01S02 is now a DI slot. Its channels become digital inputs (they were digital outputs); PLC variables and descriptions stay. It keeps its 16 channels."
    );
    let ty = h.cfg(|p| ecad_electrical::plc::slot_kind_of(p.ledger.document(), a03));
    assert_eq!(ty, Some(ecad_electrical::plc::node::SlotKind::Di));
    let p = crate::common::plc_view(&h.doc(), a03);
    assert_eq!(p.get("plc.ch.2.plc_variable").map(String::as_str), Some("Valve_Inlet"), "tags stay");
    assert_eq!(p.get("plc.ch.2.text").map(String::as_str), Some("Inlet valve open"), "descriptions stay");
    assert!(!p.contains_key("plc.ch.4.safe"), "an input has no safe state");
    let rows = rows(&mut h, "-N01S02");
    assert_eq!(rows.len(), 16, "no channel beyond the slot's");
    assert_eq!(rows[2]["plc_type"], "DI");
    same_as_built(&mut h);
    h.cmdline("u");
    let ty = h.cfg(|p| ecad_electrical::plc::slot_kind_of(p.ledger.document(), a03));
    assert_eq!(ty, Some(ecad_electrical::plc::node::SlotKind::Dq), "u undoes it");
    assert_eq!(crate::common::plc_view(&h.doc(), a03).get("plc.ch.4.safe").map(String::as_str), Some("on"));
    // An AO slot with room: -N01S04 (AO, 4 channels) to DQ.
    h.run("plcchannel", json!({"slot": "-N01S04", "channel": 0, "plc_variable": "Damper_Pos", "text": "Damper position"})).unwrap();
    let v = h.run("plctype", json!({"slot": "-N01S04", "plc_type": "DQ"})).unwrap();
    assert!(v["message"].as_str().unwrap().contains("Its channels become digital outputs (they were analogue outputs)"), "{v}");
    let e = h.run("plctype", json!({"slot": "-N01S02", "plc_type": "RACK"})).unwrap_err();
    assert!(e.contains(r#"`plc_type` must be one of "CPU", "IM", "DI", "DQ", "AI", "AO", "MIXED", "IOL", "POSITION", "MEASUREMENT", "STEPPER DRIVE", "SERVO DRIVE", "DC MOTOR DRIVE", "PS", "PM", "POTENTIAL", "FUSING", "CM", "SAFETY LOGIC", "custom: <name>""#), "{e}");
    let e = h.run("plctype", json!({"slot": "-N01", "plc_type": "DI"})).unwrap_err();
    assert!(e.contains("not one of its slots"), "{e}");
    let v = h.run("plctype", json!({"slot": "-N01S02", "plc_type": "dq"})).unwrap();
    assert_eq!(v["changed"], false);
}

#[test]
fn checks_a_tag_twice_names_the_other_channel() {
    let F { mut h, a03 } = p56(5613);
    // Only a raw setprop or a merge can do this; plcchannel refuses it.
    h.run("setprop", json!({"device": a03.hex(), "key": "plc.ch.3.plc_variable", "value": "VALVE_INLET"})).unwrap();
    let rows = h.run("checks", json!({"kinds": ["plc-variable-twice"]})).unwrap()["checks"].as_array().cloned().unwrap();
    assert_eq!(rows.len(), 2, "one row per channel: {rows:?}");
    let which: Vec<String> = rows.iter().map(|r| r["which"].as_str().unwrap_or_default().to_string()).collect();
    assert_ne!(which[0], which[1], "each row names its own channel: {which:?}");
}

#[test]
fn make_tags_fills_empty_tags_from_descriptions_uniquely() {
    let F { mut h, a03 } = p56(5612);
    h.run("plcchannel", json!({"slot": "-N01S02", "channel": 9, "text": "Inlet valve open"})).unwrap();
    h.run("plcchannel", json!({"slot": "-N01S02", "channel": 10, "text": "7-segment display!"})).unwrap();
    h.run("plcchannel", json!({"slot": "-N01S02", "channel": 11, "text": "Fan_On"})).unwrap();
    let head = h.head();
    let v = h.run("plcmakevariables", json!({"slot": "-N01S02"})).unwrap();
    assert_eq!(h.head(), head + 1);
    assert_eq!(v["made"], 3, "{v}");
    assert_eq!(v["message"], "Made 3 PLC variables on -N01S02.");
    let p = crate::common::plc_view(&h.doc(), a03);
    assert_eq!(p.get("plc.ch.9.plc_variable").map(String::as_str), Some("Inlet_valve_open"));
    assert_eq!(p.get("plc.ch.10.plc_variable").map(String::as_str), Some("_7_segment_display"));
    assert_eq!(p.get("plc.ch.11.plc_variable").map(String::as_str), Some("Fan_On_2"), "unique in the PLC");
    let v = h.run("plcmakevariables", json!({"node": "-N01"})).unwrap();
    assert_eq!(v["changed"], false, "{v}");
}

// ---------------------------------------------------------------- Checks

#[test]
fn the_percent_style_writes_percent_addresses() {
    let F { mut h, .. } = p56(5614);
    let r = rows(&mut h, "-N01S01");
    assert_eq!(r[0]["address"], "%I0.0");
    let ai = rows(&mut h, "-N01S03");
    assert!(ai[0]["address"].as_str().unwrap().starts_with("%IW"), "{}", ai[0]);
    assert_eq!(tagtable::key_of("%IX0.0"), tagtable::key_of("I0.0"), "every style matches");
}

// ---------------------------------------------------------------- hostile input

#[test]
fn hostile_files_are_refused_skipped_or_counted_never_a_panic() {
    let F { mut h, .. } = p56(5615);
    let head = h.head();
    let mut many = String::from("name,address\n");
    for k in 0..30_000u32 {
        many.push_str(&format!("T{k},%Q{}.{}\n", k / 8, k % 8));
    }
    let e = import(&mut h, &many, json!({})).unwrap_err();
    assert_eq!(e, "The file has 30000 I/O PLC variables; at most 20000 are read.");
    let long =
        format!("name,address\n{},%Q2.2\nOk,%Q2.9\nOk2,%Q-1.0\nOk3,%Q99999.0\nA,%Q2.3\nA,%Q2.3\nB\u{1},%Q2.4\n\"open,%Q2.5\n", "n".repeat(300));
    let v = import(&mut h, &long, json!({"dry_run": true})).unwrap();
    let p = &v;
    assert_eq!(p["io"], 1, "{p}");
    assert_eq!(p["skipped"]["bad_name"], 2, "{p}");
    assert_eq!(p["skipped"]["bad_address"], 4, "three bad addresses and the unbalanced quote: {p}");
    assert_eq!(p["skipped"]["twice"], 1, "{p}");
    for bad in ["", "\u{0}\u{1}\u{2}garbage", &"x".repeat(1 << 16)] {
        let _ = import(&mut h, bad, json!({}));
    }
    let big = "a".repeat(tagtable::MAX_BYTES + 1);
    let e = import(&mut h, &big, json!({})).unwrap_err();
    assert!(e.contains("at most 16 MB"), "{e}");
    assert_eq!(h.head(), head, "nothing recorded");
    let r = tagtable::GenericCsv.read(b"name,address\r\n\"a\"\"b\",%Q0.0", &Caps::default()).unwrap();
    assert_eq!(r.rows[0].name, "a\"b");
}
