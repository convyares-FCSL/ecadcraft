//! Through `execute`, `setprop` location on one and on
//! several devices, `locationbox` and `newpage {generated}` record one transaction as the agent and
//! are refused with writes off; `bom`, `wirelist`, `cablelist` and `printbook` (no `path`) read
//! with writes off and record nothing; `devices` shows `location_from`; a `path` is refused. Each
//! report command's reply reads as its type, and `describe_command` shows them.

use ecad_model::Author;
use serde_json::json;

use crate::common::writer;
use crate::mcp_contracts::{AGENT, reader};

const WRITER_SEED: u64 = 0x24_0011;

#[test]
fn locations_boxes_and_generated_pages_record_as_the_agent_and_reports_read_with_writes_off() {
    let mut c = writer(WRITER_SEED);
    let k = c.exec("place", json!({"symbol": "coil", "at": [100, 100]}));
    let q = c.exec("place", json!({"symbol": "coil", "at": [150, 100]}));
    // Bought, each its own part number, so each has its BOM row.
    for (d, pn) in [(&k, "CT-1"), (&q, "CT-2")] {
        c.exec("partset", json!({"device": d["device"], "manufacturer_part_no": pn}));
    }
    let (k, q) = (k["device"].as_str().unwrap().to_string(), q["device"].as_str().unwrap().to_string());
    let steps = vec![
        ("setprop", json!({"device": k, "key": "location", "value": "+CP2"})),
        ("setprop", json!({"devices": [k, q], "key": "location", "value": "+CP3"})),
        ("locationbox", json!({"location": "+JB1", "corners": [[80, 80], [200, 130]]})),
        ("locationbox", json!({"location": "+JB2", "points": [[0, 200], [60, 200], [60, 260], [0, 260]]})),
        ("newpage", json!({"report": "Parts list"})),
    ];
    for (cmd, params) in steps {
        let before = c.log().len();
        c.exec(cmd, params);
        let log = c.log();
        assert_eq!(log.len(), before + 1, "{cmd}: one transaction");
        assert_eq!(log.last().unwrap().author, Author::Agent(AGENT.into()), "{cmd}");
    }
    let v = c.exec("devices", json!({}));
    assert!(v["devices"].as_array().unwrap().iter().all(|d| d["location_from"] == "device"), "{v}");
    // Reading records nothing.
    let before = c.log().len();
    let bom = c.exec("bom", json!({}));
    assert_eq!(bom["rows"].as_array().unwrap().len(), 2, "two coils of two parts: one row each: {bom}");
    c.exec("wirelist", json!({}));
    c.exec("cablelist", json!({}));
    let pdf = c.exec("printbook", json!({}));
    assert!(pdf["files"][0]["data"].as_str().unwrap().starts_with("JVBER"), "a PDF");
    assert_eq!(c.log().len(), before, "reports and printing record nothing");
    // A file path is refused in every mode.
    let m = c.refused("execute", json!({"command": "bom", "params": {"path": "x.csv"}}));
    assert!(m.contains("path"), "{m}");
    let m = c.refused("execute", json!({"command": "printbook", "params": {"path": "x.pdf"}}));
    assert!(m.contains("path"), "{m}");
}

#[test]
fn with_writes_off_location_writes_are_refused_and_reports_read() {
    let mut r = reader();
    let before = r.log();
    for (cmd, params) in [
        ("setprop", json!({"device": "00", "key": "location", "value": "+CP1"})),
        ("locationbox", json!({"location": "+JB1", "corners": [[0, 0], [50, 50]]})),
        ("newpage", json!({"generated": "cover"})),
    ] {
        r.refused("execute", json!({"command": cmd, "params": params}));
    }
    assert_eq!(r.log(), before);
    for cmd in ["bom", "wirelist", "wiretypes", "cablelist", "labels", "printbook"] {
        r.exec(cmd, json!({}));
    }
    assert_eq!(r.log(), before);
}

#[test]
fn describe_command_shows_the_report_commands() {
    crate::common::assert_described(&[
        "bom",
        "wirelist",
        "wiretypes",
        "cablelist",
        "labels",
        "partline",
        "partfield",
        "bomitem",
        "locationbox",
        "functionbox",
        "printbook",
        "reports",
    ]);
}

#[test]
fn the_report_commands_replies_read_as_their_types() {
    use crate::common::as_reply;
    use ecad_electrical::reports::commands::bom::{BomitemReply, PartfieldReply, PartlineReply};
    use ecad_electrical::reports::commands::boxes::BoxReply;
    use ecad_electrical::reports::commands::labels::LabelsReply;
    use ecad_electrical::reports::commands::lists::{BomEntry, BomRowIds, CableRowIds, ReportReply, WireRowIds, WireTypeRowIds};
    use ecad_electrical::reports::labels::LabelOf;
    use ecad_engine::reports::commands::{PrintbookReply, ReportsReply, Window};

    let mut c = writer(WRITER_SEED + 1);
    let k = c.exec("place", json!({"symbol": "coil", "at": [100, 100]}))["device"].as_str().unwrap().to_string();
    let q = c.exec("place", json!({"symbol": "coil", "at": [150, 100]}))["device"].as_str().unwrap().to_string();
    c.wire_pp(json!({"points": [[0, 0], [30, 0]]}));

    // One device changed: its row; several: the devices; nothing changed: changed false.
    let one: PartlineReply = as_reply(c.exec("partline", json!({"device": k, "add": {"manufacturer_part_no": "AB-1NO", "manufacturer": "Generic"}})));
    assert!(matches!(&one, PartlineReply::One { lines, changed: true, .. } if lines == &vec![1]), "{one:?}");
    let several: PartlineReply = as_reply(c.exec("partline", json!({"devices": [k, q], "add": {"manufacturer_part_no": "LBL-1"}})));
    assert!(matches!(&several, PartlineReply::Several { devices, changed: true, message: Some(_) } if devices.len() == 2), "{several:?}");
    let item: BomitemReply = as_reply(c.exec("bomitem", json!({"description": "DIN rail", "qty": 2, "unit": "m"})));
    assert!(item.changed && item.message.is_some());
    let same: BomitemReply = as_reply(c.exec("bomitem", json!({"item": item.item.hex(), "set": {"description": "DIN rail"}})));
    assert!(!same.changed && same.message.is_none(), "{same:?}");
    let article: PartfieldReply =
        as_reply(c.exec("partfield", json!({"manufacturer_part_no": "AB-1NO", "field": "supplier_part_no", "value": "A-0110"})));
    assert_eq!((article.changed, article.parts), (true, 1));

    // A page of rows, with each report's own ids.
    let bom: ReportReply<BomRowIds> = as_reply(c.exec("bom", json!({})));
    let ReportReply::Page { rows, total, .. } = &bom else { panic!("a page: {bom:?}") };
    assert_eq!(rows.len(), *total);
    assert!(rows.iter().any(|r| r.ids.entries.iter().any(|e| matches!(e, BomEntry::Item { item: i, .. } if *i == item.item))), "{bom:?}");
    let _: ReportReply<BomRowIds> = as_reply(c.exec("bom", json!({"group": "part", "columns": ["supplier_part_no"], "limit": 1})));
    let wires: ReportReply<WireRowIds> = as_reply(c.exec("wirelist", json!({})));
    assert!(matches!(&wires, ReportReply::Page { rows, .. } if rows.len() == 1), "{wires:?}");
    let types: ReportReply<WireTypeRowIds> = as_reply(c.exec("wiretypes", json!({})));
    assert!(matches!(&types, ReportReply::Page { rows, .. } if rows.len() == 1 && rows[0].ids.wire_ids.len() == 1), "{types:?}");
    let _: ReportReply<CableRowIds> = as_reply(c.exec("cablelist", json!({})));
    let labels: LabelsReply = as_reply(c.exec("labels", json!({"kind": "devices"})));
    assert!(labels.rows.iter().any(|r| r.ids == LabelOf::Device { device: ecad_model::DeviceId::parse(&k).unwrap() }), "{labels:?}");
    c.refused("execute", json!({"command": "labels", "params": {"location": "+NOWHERE"}}));
    c.refused("execute", json!({"command": "labels", "params": {"qty": 0}}));

    // A box: the proposal per aspect and its conflicts.
    let located: BoxReply = as_reply(c.exec("locationbox", json!({"location": "+JB1", "corners": [[80, 80], [200, 130]]})));
    assert_eq!((located.inside, located.proposal.location.set.len()), (2, 2), "{located:?}");
    let moved: BoxReply = as_reply(c.exec("locationbox", json!({"location": "+JB2", "corners": [[90, 90], [120, 120]]})));
    assert_eq!(moved.conflicts.len(), moved.proposal.location.conflicts.len(), "{moved:?}");
    let _: BoxReply = as_reply(c.exec("functionbox", json!({"function": "=F1", "corners": [[80, 80], [200, 130]]})));

    let pdf: PrintbookReply = as_reply(c.exec("printbook", json!({})));
    assert!(pdf.files.first().and_then(|f| f.data.as_deref()).is_some_and(|d| d.starts_with("JVBER")), "a PDF");
    let window: ReportsReply = as_reply(c.exec("reports", json!({})));
    assert_eq!(window.open, Window::Reports);
}
