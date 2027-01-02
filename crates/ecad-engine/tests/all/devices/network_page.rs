//! The network page and the cables between network ports (docs/user/plc.md, "The network page").

use ecad_electrical::devices::network_page::{Shape, Sheet, networks, sheets};
use ecad_electrical::language::Language;
use ecad_model::{CableId, DeviceId};
use serde_json::{Value, json};

use crate::common::{H, id};
use crate::plc::visuals::texts;

/// `n` devices on PROFINET Line 1, `-M01` at 192.168.0.1 and so on, with the ports P1 to P3 each.
fn devices(h: &mut H, n: u32) -> Vec<DeviceId> {
    (1..=n)
        .map(|i| {
            let d: DeviceId = id(&h.run("place", json!({"symbol": "motor3", "at": [50 * i, 100], "tag": format!("M{i:02}")})).unwrap(), "device");
            let address = format!("192.168.0.{i}");
            let ports = ["P1", "P2", "P3"];
            h.run("networkconnection", json!({"device": d.hex(), "network": "profinet", "name": "Line 1", "address": address, "ports": ports}))
                .unwrap();
            d
        })
        .collect()
}

fn cable(h: &mut H, (a, p): (DeviceId, &str), (b, q): (DeviceId, &str)) -> CableId {
    let ends = json!({"from": {"device": a.hex(), "port": p}, "to": {"device": b.hex(), "port": q}, "length": 12});
    id(&h.run("networkcable", ends).unwrap(), "cable")
}

fn shapes(h: &mut H) -> Vec<Shape> {
    networks(&h.doc())[0].shapes()
}

/// The page's sheets on an A3 area.
fn laid(h: &mut H) -> Vec<Sheet> {
    sheets(&h.doc(), 390.0, 240.0)
}

/// Each box's tag by row, left to right.
fn rows(s: &Sheet) -> Vec<Vec<String>> {
    let mut rows: std::collections::BTreeMap<i64, Vec<(f64, String)>> = Default::default();
    for b in &s.boxes {
        rows.entry(b.at.1.round() as i64).or_default().push((b.at.0, b.node.tag.clone()));
    }
    rows.into_values()
        .map(|mut r| {
            r.sort_by(|a, b| a.0.total_cmp(&b.0));
            r.into_iter().map(|x| x.1).collect()
        })
        .collect()
}

fn refused(h: &mut H, command: &str, p: Value) -> String {
    h.run(command, p).unwrap_err().to_string()
}

fn twice(h: &mut H) -> Vec<String> {
    let v = h.run("checks", json!({"kinds": ["network-port-twice"]})).unwrap();
    v["checks"].as_array().unwrap().iter().map(|c| c["which"].as_str().unwrap().to_string()).collect()
}

#[test]
fn the_topology_is_read_from_the_cables_and_every_cable_is_on_the_page() {
    let mut h = H::new(1301);
    let d = devices(&mut h, 4);
    assert_eq!(shapes(&mut h), [], "no cable, no topology");
    assert_eq!(rows(&laid(&mut h)[0]), [["-M01", "-M02", "-M03", "-M04"]], "side by side");
    cable(&mut h, (d[1], "P1"), (d[0], "P2"));
    cable(&mut h, (d[1], "P2"), (d[2], "P1"));
    cable(&mut h, (d[2], "P2"), (d[3], "P1"));
    assert_eq!(shapes(&mut h), [Shape::Line]);
    let s = laid(&mut h).remove(0);
    assert_eq!(rows(&s), [["-M01", "-M02", "-M03", "-M04"]]);
    // A line has the ports as it runs, whichever way round the cable is stored.
    assert_eq!((s.lines[0].tag.as_str(), s.lines[0].ports.clone()), ("-W01", ["P2".to_string(), "P1".to_string()]));
    assert_eq!(s.lines[0].what, "12 m");
    assert_eq!(s.boxes[0].free, ["P1", "P3"]);

    let closing = cable(&mut h, (d[3], "P2"), (d[0], "P1"));
    assert_eq!(shapes(&mut h), [Shape::Ring]);
    let s = laid(&mut h).remove(0);
    assert_eq!(rows(&s), [["-M01", "-M02"], ["-M04", "-M03"]], "round");
    assert_eq!(s.lines.len(), 4);
    // A second way across it is a line of text.
    cable(&mut h, (d[0], "P3"), (d[2], "P3"));
    assert_eq!(shapes(&mut h), [Shape::Mesh]);
    let s = laid(&mut h).remove(0);
    let notes = s.texts.iter().filter(|(.., heading)| !heading).count();
    assert_eq!(s.lines.len() + notes, 5, "{:?}", s.texts);

    // Off the port, the cable is still the project's, and the page says it is open.
    h.run("networkcable", json!({"cable": closing.hex(), "to": null})).unwrap();
    let s = laid(&mut h).remove(0);
    assert!(s.texts.iter().any(|(_, t, _)| t.contains("-M04 P2 \u{2013} not joined")), "{:?}", s.texts);
}

#[test]
fn a_star_has_the_middle_beside_all_it_feeds_and_goes_on_over_sheets() {
    let mut h = H::new(1302);
    let d = devices(&mut h, 12);
    let hub = d[4];
    let ports: Vec<String> = (1..=12).map(|i| format!("X{i}")).collect();
    h.run("networkconnection", json!({"device": hub.hex(), "connection": 1, "ports": ports})).unwrap();
    for (i, x) in d.iter().enumerate().filter(|(i, _)| *i != 4) {
        cable(&mut h, (hub, &format!("X{}", i + 1)), (*x, "P1"));
    }
    assert_eq!(shapes(&mut h), [Shape::Star]);
    let s = laid(&mut h);
    assert_eq!(s.len(), 2);
    assert_eq!(s.iter().map(|s| s.lines.len()).sum::<usize>(), 11, "every cable is a line");
    for (i, s) in s.iter().enumerate() {
        let middle: Vec<_> = s.boxes.iter().filter(|b| b.node.device == hub).collect();
        assert_eq!(middle.len(), 1, "on each sheet");
        assert_eq!(middle[0].continued, i > 0);
        let end = middle[0].at.1 + middle[0].size.1;
        assert!(s.lines.iter().all(|l| l.from.1 < end && end <= 240.0), "its cables come out of its side");
    }
    // The page prints as many sheets as that, each with what is on it.
    let page = ecad_model::PageId(id(&h.run("newpage", json!({"generated": "network"})).unwrap(), "page"));
    let t = texts(&mut h, page);
    for want in ["-M05", "192.168.0.5", "X1", "-W01"] {
        assert!(t.iter().any(|x| x == want), "{want}: {t:?}");
    }
    assert!(t.iter().any(|x| x.starts_with("PROFINET Line 1") && x.contains("star") && x.contains("12 devices")), "{t:?}");
}

#[test]
fn a_network_cable_is_a_cable_of_the_project_and_keeps_to_its_ports() {
    let mut h = H::new(1303);
    let d = devices(&mut h, 2);
    let k = cable(&mut h, (d[0], "P1"), (d[1], "p2"));
    let doc = h.doc();
    let ends = ecad_electrical::cables::ends(&doc, k);
    assert_eq!(ends.devices(ecad_electrical::cables::Side::From).collect::<Vec<_>>(), [d[0]]);
    assert_eq!(ends.devices(ecad_electrical::cables::Side::To).collect::<Vec<_>>(), [d[1]]);
    let v = h.run("checks", json!({"kinds": ["cable-not-drawn"]})).unwrap();
    assert_eq!(v["checks"], json!([]), "it is on the network page");

    // On the BOM by its part and length, and in the cable schedule with the devices at its ends.
    h.run("cableedit", json!({"cable": k.hex(), "set": {"manufacturer": "Example Works", "manufacturer_part_no": "EX-PN-4"}})).unwrap();
    h.run("setdefault", json!({"key": "bom.cables", "value": "all"})).unwrap();
    let bom = h.run("bom", json!({"limit": 500})).unwrap();
    let row = bom["rows"].as_array().unwrap().iter().find(|r| r["manufacturer_part_no"] == "EX-PN-4").cloned();
    assert!(row.as_ref().is_some_and(|r| r.to_string().contains("12")), "{bom}");

    // An edit of its fields leaves it where it is; its ends swapped go with their ports.
    h.run("cableedit", json!({"cable": k.hex(), "set": {"length": 20}})).unwrap();
    h.run("cableedit", json!({"cable": k.hex(), "swap_ends": true})).unwrap();
    let port = |h: &mut H, k: CableId| {
        let ends = h.doc().cables()[&k].ends.clone();
        [ends.from.port, ends.to.port].map(|p| p.map(|p| (p.device, p.port.to_string())))
    };
    assert_eq!(port(&mut h, k), [Some((d[1], "P2".to_string())), Some((d[0], "P1".to_string()))]);
    // A port named anew takes its cable with it, in one step.
    h.run("networkconnection", json!({"device": d[0].hex(), "connection": 1, "ports": ["X1 P1", "P2", "P3"]})).unwrap();
    assert_eq!(port(&mut h, k)[1], Some((d[0], "X1 P1".to_string())));
    h.run("undo", json!({})).unwrap();
    assert_eq!(port(&mut h, k)[1], Some((d[0], "P1".to_string())));

    let to = |p: &str| json!({"from": {"device": d[0].hex(), "port": "P3"}, "to": {"device": d[1].hex(), "port": p}});
    assert!(refused(&mut h, "networkcable", to("P9")).contains("its ports are P1, P2, P3"));
    assert!(refused(&mut h, "networkcable", json!({"from": {"device": d[0].hex(), "port": "P3"}})).contains("joins two ports"));
    let same = json!({"cable": k.hex(), "from": {"device": d[0].hex(), "port": "P1"}});
    assert!(refused(&mut h, "networkcable", same).contains("one port"));
}

#[test]
fn a_port_with_two_cables_is_a_row_until_one_goes_elsewhere() {
    let mut h = H::new(1304);
    let d = devices(&mut h, 3);
    cable(&mut h, (d[0], "P1"), (d[1], "P1"));
    assert_eq!(twice(&mut h), [""; 0]);
    let k = cable(&mut h, (d[2], "P1"), (d[0], "P1"));
    assert_eq!(twice(&mut h), ["-M01 P1 has 2 cables: -W01, -W02"]);
    h.run("networkcable", json!({"cable": k.hex(), "to": {"device": d[0].hex(), "port": "P2"}})).unwrap();
    assert_eq!(twice(&mut h), [""; 0]);
}

#[test]
fn a_cable_that_names_a_port_its_device_has_no_more_is_a_row_until_it_goes_to_one_it_has() {
    fn gone(h: &mut H) -> Vec<String> {
        let v = h.run("checks", json!({"kinds": ["network-port-gone"]})).unwrap();
        v["checks"].as_array().unwrap().iter().map(|c| c["which"].as_str().unwrap().to_string()).collect()
    }
    let mut h = H::new(1305);
    let d = devices(&mut h, 2);
    let k = cable(&mut h, (d[0], "P1"), (d[1], "P2"));
    assert_eq!(gone(&mut h), [""; 0]);
    h.run("networkconnection", json!({"device": d[1].hex(), "connection": 1, "ports": ["P1"]})).unwrap();
    assert_eq!(gone(&mut h), ["-W01 is at port P2 of -M02, which has no such port"]);
    h.run("networkcable", json!({"cable": k.hex(), "to": {"device": d[1].hex(), "port": "p1"}})).unwrap();
    assert_eq!(gone(&mut h), [""; 0]);
    // Its connection removed, and put back by undo.
    h.run("networkconnection", json!({"device": d[0].hex(), "connection": 1, "remove": true})).unwrap();
    assert_eq!(gone(&mut h), ["-W01 is at port P1 of -M01, which has no such port"]);
    h.run("undo", json!({})).unwrap();
    assert_eq!(gone(&mut h), [""; 0]);
}

/// How a device is connected stands after its address, in the drawing language, and nothing where it is not said.
#[test]
fn a_box_says_how_its_device_is_connected() {
    let mut h = H::new(1307);
    let d = devices(&mut h, 3);
    h.run("networkconnection", json!({"device": d[0].hex(), "connection": 1, "connected_by": "rj45"})).unwrap();
    h.run("networkconnection", json!({"device": d[1].hex(), "connection": 1, "connected_by": "terminals", "address": null})).unwrap();
    let said = |h: &mut H, lang| {
        let mut all: Vec<_> = laid(h)[0].boxes.iter().map(|b| (b.node.tag.clone(), b.node.connected(lang))).collect();
        all.sort();
        all.into_iter().map(|(_, said)| said).collect::<Vec<_>>()
    };
    assert_eq!(said(&mut h, Language::English), ["192.168.0.1 \u{b7} RJ45", "Terminals", "192.168.0.3"]);
    assert_eq!(said(&mut h, Language::German), ["192.168.0.1 \u{b7} RJ45", "Klemmen", "192.168.0.3"]);
    let page = id(&h.run("newpage", json!({"generated": "network"})).unwrap(), "page");
    let drawn = texts(&mut h, page);
    assert!(drawn.iter().any(|t| t == "192.168.0.1 \u{b7} RJ45") && drawn.iter().any(|t| t == "192.168.0.3"), "{drawn:?}");
}
