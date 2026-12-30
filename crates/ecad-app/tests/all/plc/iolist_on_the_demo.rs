//! On the demo project, the printed I/O list as the technician who wires from it reads it: read off the page itself.

use super::counts_on_the_demo::{H, controller, demo, node, run, slot};
use crate::canvas::mouse::{Deltas, doc};
use ecad_model::{DeviceId, PageId};
use serde_json::json;
use std::collections::BTreeMap;

/// A description as long as people write them (80 characters is the most a channel takes).
const LONG: &str = "Coolant pump 1 running, from the auxiliary contact of its contactor in the MCC";

/// Two nodes: a CPU with a wired input slot, a safety-rated output slot, an analogue and an IO-Link slot; and a bus
/// coupler with one output slot.
pub(crate) struct Nodes {
    cpu: DeviceId,
    coupler: DeviceId,
    di: DeviceId,
    dq: DeviceId,
    ai: DeviceId,
    iol: DeviceId,
    remote: DeviceId,
    /// The page the input slot is drawn on.
    drawn: String,
}

fn set(h: &mut H, d: DeviceId, key: &str, value: &str) {
    run(h, "setprop", json!({"device": d.hex(), "key": key, "value": value})).unwrap_or_else(|e| panic!("{key} {value}: {e}"));
}

fn part(h: &mut H, d: DeviceId, manufacturer: &str, number: &str) {
    run(h, "partset", json!({"device": d.hex(), "manufacturer": manufacturer, "manufacturer_part_no": number})).unwrap();
}

pub(crate) fn nodes(h: &mut H) -> Nodes {
    let place = doc(h).project().locations[0].tag.to_string();
    let cpu = node(h, "plccpu", 8);
    let coupler = node(h, "plcim", 4);
    for (n, address, manufacturer, number) in [(cpu, "192.168.0.10", "Acme", "CPU-15"), (coupler, "192.168.0.11", "Acme", "IM-2")] {
        set(h, n, "location", &place);
        let own = controller(h, n);
        run(h, "networkconnection", json!({"device": own.hex(), "connection": 1, "network": "profinet", "name": "Line 1", "address": address}))
            .unwrap();
        part(h, own, manufacturer, number);
    }
    let own = controller(h, cpu);
    set(h, own, "plc.cpu.family", "S15");
    let di = slot(h, &cpu, "plcdi", 8);
    let dq = slot(h, &cpu, "plcdq", 4);
    let ai = slot(h, &cpu, "plcai", 4);
    let iol = slot(h, &cpu, "plciol", 4);
    let remote = slot(h, &coupler, "plcdq", 16);
    for (c, number) in [(di, "DI8-24"), (dq, "FDQ4-24"), (ai, "AI4-I"), (iol, "IOL4"), (remote, "DQ16-R")] {
        part(h, c, "Acme", number);
    }
    set(h, dq, "plc.safety_rated", "yes");
    let drawn = run(h, "newpage", json!({"title": "Inputs"})).unwrap()["page"].as_str().unwrap().to_string();
    for x in [100, 120, 140] {
        run(h, "place", json!({"symbol": "lamp", "at": [x, 60]})).unwrap();
        run(h, "wire", json!({"points": [[x, 220], [x, 65]]})).unwrap();
    }
    run(h, "plcchannels", json!({"slot": di.hex(), "from": [95, 150], "to": [145, 150]})).unwrap();
    for (c, i, text, tag) in [
        (di, 0, "Emergency stop released", "EStop_Released"),
        (di, 1, LONG, "Coolant_Pump_1_Running"),
        (di, 2, "Guard door closed", "Guard_Door_Closed"),
        (di, 3, "Oil level low", "Oil_Level_Low"),
        (dq, 0, "Main contactor 1", "Main_Contactor_1"),
        (dq, 1, "Main contactor 2", "Main_Contactor_2"),
        (ai, 0, "Hydraulic pressure", "Hydraulic_Pressure"),
        (ai, 1, "Tank level", "Tank_Level"),
        (iol, 0, "Valve block 1", "Valve_Block_1"),
        (remote, 0, "Conveyor forward", "Conveyor_Forward"),
        (remote, 1, "Conveyor reverse", "Conveyor_Reverse"),
        (remote, 2, "Cabinet fan", "Cabinet_Fan"),
    ] {
        run(h, "plcchannel", json!({"slot": c.hex(), "channel": i, "text": text, "plc_variable": tag})).unwrap();
    }
    run(h, "plcchannel", json!({"slot": remote.hex(), "channel": 2, "safe": "on"})).unwrap();
    run(h, "plcchannels", json!({"slot": ai.hex(), "rest": true, "at": [200, 150]})).unwrap();
    Nodes { cpu, coupler, di, dq, ai, iol, remote, drawn }
}

/// The I/O list page, and the book's PDF of it when screenshots are asked for.
pub(super) fn page_of(h: &mut H, pdf: &str) -> PageId {
    added(h, json!({"report": "I/O list"}), pdf)
}

/// The generated page of `kind`, and the book's PDF of it when screenshots are asked for.
pub(super) fn generated(h: &mut H, kind: &str, pdf: &str) -> PageId {
    added(h, json!({"generated": kind}), pdf)
}

fn added(h: &mut H, what: serde_json::Value, pdf: &str) -> PageId {
    let page = run(h, "newpage", what).unwrap()["page"].as_str().unwrap().to_string();
    if let Some(dir) = crate::pages::project_panel::shots() {
        let page = PageId::parse(&page).unwrap();
        let first = ecad_electrical::references::cables::page_number(&doc(h), page);
        let d = doc(h);
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        let sheets = p.read(&mut t.cad.session, |p, _| ecad_electrical::pages::generated::sheets_of(&d, page, Some(p.reports()))).unwrap();
        let last = ecad_electrical::pages::generated::sheet_number(&first, sheets - 1);
        let number = if sheets > 1 { format!("{first}-{last}") } else { first };
        let path = dir.join(pdf);
        run(h, "printbook", json!({"scope": {"pages": number}, "path": path.to_string_lossy()})).unwrap();
    }
    PageId::parse(&page).unwrap()
}

/// The texts printed on `page`, every sheet of it.
pub(super) fn printed(h: &mut H, page: PageId) -> Vec<String> {
    placed(h, page).into_iter().map(|t| t.0).collect()
}

/// The same with how high each stands on its sheet.
pub(super) fn placed(h: &mut H, page: PageId) -> Vec<(String, f64)> {
    use ecad_canvas::doc::EntityKind;
    let d = doc(h);
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| ecad_engine::pages::generated::parts_of(&d, page, Some(p.reports())))
        .unwrap()
        .into_iter()
        .filter_map(|x| match x.kind {
            EntityKind::Text(t) => Some((t.value, t.insert.y)),
            _ => None,
        })
        .collect()
}

/// The release's I/O list as rows by heading.
pub(super) fn csv(h: &mut H) -> Vec<BTreeMap<String, String>> {
    let d = doc(h);
    let list = ecad_electrical::releases::release::LISTS.iter().find(|s| s.id == "io-list").unwrap();
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    let table = p.read(&mut t.cad.session, |p, _| list.table(&d, p.reports())).unwrap().unwrap();
    table.rows.iter().map(|r| table.headers.iter().map(|x| (*x).to_string()).zip(r.iter().map(|c| c.text.clone())).collect()).collect()
}

fn tag(h: &mut H, c: DeviceId) -> String {
    ecad_electrical::devices::tags::tag_words(&doc(h), c)
}

/// The one printed text holding every one of `parts`.
fn line<'t>(page: &'t [String], parts: &[&str]) -> &'t str {
    page.iter().find(|t| parts.iter().all(|p| t.contains(p))).unwrap_or_else(|| panic!("nothing printed says {parts:?}: {page:?}"))
}

#[test]
fn the_page_and_the_csv_say_what_a_technician_wires_and_tests_from() {
    let (_tmp, mut h) = demo(Deltas::default());
    let n = nodes(&mut h);
    let id = page_of(&mut h, "iolist.pdf");
    let page = printed(&mut h, id);
    let rows = csv(&mut h);
    let place = doc(&mut h).project().locations[0].tag.to_string();
    let tags: BTreeMap<DeviceId, String> = [n.cpu, n.coupler, n.di, n.dq, n.ai, n.iol, n.remote].map(|d| (d, tag(&mut h, d))).into();
    let row = |c: DeviceId, i: usize| rows.iter().filter(|r| r["Slot tag"] == tags[&c]).nth(i).unwrap();

    // Each slot is headed by its node and where that is, then by what it is and whose it is.
    line(&page, &[&tags[&n.cpu], &place, "PROFINET Line 1", "192.168.0.10", "Slot 1", &tags[&n.di], "DI", "Acme", "DI8-24"]);
    line(&page, &[&tags[&n.coupler], &place, "PROFINET Line 1", "192.168.0.11", "Slot 1", &tags[&n.remote]]);
    line(&page, &[&tags[&n.di], "3 used, 1 reserved, 4 spare"]);
    // The CSV says the same on every row.
    let listed: Vec<_> = rows.iter().filter(|r| tags.values().any(|t| *t == r["Slot tag"])).collect();
    assert!(!listed.is_empty() && listed.iter().all(|r| !r["Node"].is_empty() && r["Location"] == place && r["Network"] == "PROFINET Line 1"));
    let r = row(n.remote, 0);
    assert_eq!([&r["Node"], &r["Network address"]], [&tags[&n.coupler], "192.168.0.11"]);
    assert_eq!([&r["Slot"], &r["PLC type"], &r["Manufacturer"], &r["Manufacturer Part No"]], ["1", "DQ", "Acme", "DQ16-R"]);
    let states = |c: DeviceId, s: &str| rows.iter().filter(|r| r["Slot tag"] == tags[&c] && r["State"] == s).count();
    assert_eq!(["used", "reserved", "spare"].map(|s| states(n.remote, s)), [0, 3, 13]);

    // A wired input: its variable, its terminal and where the wire goes; a safe state does not apply to an input.
    let r = row(n.di, 0);
    assert_eq!([&r["PLC variable"], &r["Description"], &r["Signal"]], ["EStop_Released", "Emergency stop released", "24 V"]);
    assert!(!r["Wire"].is_empty() && !r["Terminal"].is_empty() && r["Goes to"].contains(':') && !r["Page"].is_empty(), "{r:?}");
    assert_eq!(r["Safe state"], ecad_model::objects::report::NOT_APPLICABLE);
    // An output's safe state: its own, and the one its part fixes.
    assert_eq!(row(n.remote, 2)["Safe state"], "On");
    assert!(row(n.dq, 0)["Safe state"].contains("fixed"));
    // A port with both addresses has each on its own; the others have one.
    let r = row(n.iol, 0);
    assert!(!r["Address"].is_empty() && !r["Output address"].is_empty() && r["Address"] != r["Output address"], "{r:?}");
    assert!(row(n.di, 0)["Output address"].is_empty() && row(n.dq, 0)["Output address"].is_empty());

    // Everything the CSV says of a channel is on the page, whole: a long text goes on in the next line.
    assert!(page.iter().all(|t| !t.contains('\u{2026}')), "something is cut: {page:?}");
    let all: String = page.join(" ");
    for r in &rows {
        for column in
            ["Channel", "Address", "Output address", "PLC variable", "Description", "Signal", "Safe state", "Terminal", "Wire", "Goes to", "Page"]
        {
            assert!(page.iter().any(|t| t == column), "{column} heads a column");
            // Terminals of several kinds stand under each other on the page, with a comma between them in the CSV.
            assert!(r[column].split(' ').all(|w| all.contains(w.trim_end_matches(','))), "{column} {:?} is not on the page", r[column]);
        }
    }
}

#[test]
fn a_channel_on_several_wires_says_which_terminal_each_wire_is_on_and_where_it_goes() {
    let (_tmp, mut h) = demo(Deltas::default());
    let cpu = node(&mut h, "plccpu", 8);
    let ai = slot(&mut h, &cpu, "plcai", 4);
    run(&mut h, "newpage", json!({"title": "Analogue"})).unwrap();
    for (i, x) in [100, 120, 140, 160].into_iter().enumerate() {
        let y = if i % 2 == 0 { 60 } else { 30 };
        let lamp = run(&mut h, "place", json!({"symbol": "lamp", "at": [x, y]})).unwrap()["device"].as_str().unwrap().to_string();
        run(&mut h, "setprop", json!({"device": lamp, "key": "tag", "value": format!("-P8{i}")})).unwrap();
        run(&mut h, "wire", json!({"points": [[x, 220], [x, y + 5]]})).unwrap();
    }
    run(&mut h, "plcchannels", json!({"slot": ai.hex(), "from": [95, 150], "to": [165, 150]})).unwrap();
    // The third wire goes on to six more, more than one line of the list holds.
    for (i, x) in [180, 200, 220, 240, 260, 280].into_iter().enumerate() {
        let lamp = run(&mut h, "place", json!({"symbol": "lamp", "at": [x, 60]})).unwrap()["device"].as_str().unwrap().to_string();
        run(&mut h, "setprop", json!({"device": lamp, "key": "tag", "value": format!("-P9{i}")})).unwrap();
        run(&mut h, "wire", json!({"points": [[x, 65], [x, 90], [x - if i == 0 { 40 } else { 20 }, 90]]})).unwrap();
    }

    let id = page_of(&mut h, "several.pdf");
    let r = csv(&mut h).into_iter().find(|r| r["Goes to"].contains("-P80")).unwrap();
    // What is joined to what, read off the drawing: the terminal, its wire's number and the lamp on it.
    let d = doc(&mut h);
    let conn = d.connectivity();
    let joined: Vec<(String, String, String)> = d
        .connection_points_of(ai)
        .filter_map(|(id, p)| Some((p.label.as_ref()?.to_string(), conn.net(conn.net_of_connection_point(id)?)?)))
        .filter_map(|(pin, net)| {
            let lamps = net.connection_points.iter().filter_map(|o| d.connection_points().get(o)?.device()).filter(|c| *c != ai);
            let lamp = lamps.map(|c| ecad_electrical::devices::tags::tag_words(&d, c)).find(|t| t.starts_with("-P8"))?;
            Some((pin, ecad_model::connectivity::wiring::net_number(&d, net)?, lamp))
        })
        .collect();
    assert_eq!(joined.len(), 4, "{joined:?}");
    assert!(joined.iter().all(|(_, wire, _)| r["Wire"].split(", ").any(|w| w == wire)), "every wire's number: {r:?}");
    // Read across the page: a terminal, its wire and where that goes are on one line.
    let page = placed(&mut h, id);
    let across = |text: &str| -> Vec<&str> {
        let y = page.iter().find(|(t, _)| t.contains(text)).unwrap_or_else(|| panic!("{text} is not printed: {page:?}")).1;
        page.iter().filter(|(_, at)| (at - y).abs() < 1e-6).map(|(t, _)| t.as_str()).collect()
    };
    for (pin, wire, lamp) in &joined {
        let line = across(&format!("{lamp}:"));
        assert!(line.iter().any(|t| t.ends_with(&format!(":{pin}"))) && line.contains(&wire.as_str()), "{pin} {wire} {lamp}: {line:?}");
    }
    // No place is broken over two lines.
    for place in r["Goes to"].split(", ") {
        assert!(page.iter().any(|(t, _)| t.contains(place)), "{place} is in one piece");
    }
}

#[test]
fn a_change_anywhere_a_channel_reaches_is_on_the_page_at_once_and_its_sheets_still_count_right() {
    let (_tmp, mut h) = demo(Deltas::default());
    let n = nodes(&mut h);
    let id = page_of(&mut h, "before.pdf");
    let sheets = |h: &mut H| {
        let d = doc(h);
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        p.read(&mut t.cad.session, |p, _| {
            let fresh = ecad_electrical::reports::kept::ReportModels::build_with(&d, &ecad_engine::styles::draw::LOOK);
            let count = |o| ecad_electrical::pages::generated::sheets_of(&d, id, Some(o));
            (count(p.reports()), count(&fresh))
        })
        .unwrap()
    };
    run(&mut h, "openpage", json!({"page": n.drawn})).unwrap();
    // A second lamp on a wire that already has one: the channel was used before and still is.
    let lamp = run(&mut h, "place", json!({"symbol": "lamp", "at": [160, 60]})).unwrap()["device"].as_str().unwrap().to_string();
    run(&mut h, "setprop", json!({"device": lamp, "key": "tag", "value": "-P77"})).unwrap();
    assert!(!printed(&mut h, id).iter().any(|t| t.contains("-P77")));
    run(&mut h, "wire", json!({"points": [[160, 65], [160, 90], [140, 90]]})).unwrap();
    assert!(csv(&mut h).iter().any(|r| r["Goes to"].contains("-P77")), "the wire joined them");
    assert!(printed(&mut h, id).iter().any(|t| t.contains("-P77")));
    // Descriptions long enough to go on in a second line, one after another, until the list needs another sheet.
    let (before, _) = sheets(&mut h);
    for c in [n.di, n.remote] {
        for i in 0..8 {
            run(&mut h, "plcchannel", json!({"slot": c.hex(), "channel": i, "text": LONG})).unwrap();
            let (kept, fresh) = sheets(&mut h);
            assert_eq!(kept, fresh, "channel {i}");
        }
    }
    assert!(sheets(&mut h).0 >= before);
    // A slot taken out goes from the page.
    let gone = tag(&mut h, n.remote);
    run(&mut h, "devicedelete", json!({"device": n.remote.hex()})).unwrap();
    assert!(!printed(&mut h, id).iter().any(|t| t.contains(&gone)));
}
