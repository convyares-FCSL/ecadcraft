//! The network page on the demo (docs/user/plc.md, "The network page"): a CPU, a remote node and three drives joined by
//! cables, one of them made in Properties, drawn on a page and listed in PLC ▸ Network.

use ecad_app::shell::cards::Card;
use ecad_model::{DeviceId, PageId, RepresentationId, Subject};
use ecad_widgets::table::{TableSource as _, Words};
use serde_json::json;

use crate::canvas::mouse::Deltas;
use crate::common::{ById, get_by_key};
use crate::pages::project_panel::{doc, take};
use crate::plc::counts_on_the_demo::{controller, demo, node, pick, run, view};

#[test]
fn a_ring_is_joined_in_properties_and_drawn_on_the_network_page() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let n = node(&mut h, "plccpu", 4);
    let cpu = controller(&mut h, n);
    let remote = node(&mut h, "plcim", 4);
    let coupler = controller(&mut h, remote);
    let mut all = vec![cpu, coupler];
    for (i, what) in [(1, "Infeed pump drive"), (2, "Booster pump drive"), (3, "Fan drive")] {
        let made = run(&mut h, "place", json!({"symbol": "motor3", "at": [300, 40 + 40 * i], "tag": format!("T{i:02}")})).unwrap();
        let d = DeviceId::parse(made["device"].as_str().unwrap()).unwrap();
        run(&mut h, "setprop", json!({"device": d.hex(), "key": "description", "value": what})).unwrap();
        all.push(d);
    }
    for (i, d) in all.iter().enumerate() {
        let address = format!("192.168.0.{}", 10 * (i + 1));
        let mut p = json!({"device": d.hex(), "network": "profinet", "name": "Line 1", "address": address, "ports": ["X1 P1", "X1 P2"]});
        // The CPU and the coupler came with theirs.
        if i < 2 {
            p["connection"] = json!(1);
        }
        // The last does not say how it is connected.
        if let Some(by) = ["rj45", "fibre", "m12", "terminals"].get(i) {
            p["connected_by"] = json!(by);
        }
        run(&mut h, "networkconnection", p).unwrap();
    }
    let end = |d: DeviceId, port: &str| json!({"device": d.hex(), "port": port});
    for w in all.windows(2) {
        run(&mut h, "networkcable", json!({"from": end(w[0], "X1 P2"), "to": end(w[1], "X1 P1"), "length": 15})).unwrap();
    }

    // The cable that closes the ring is made at the last drive's free port in Properties.
    let last = all[4];
    let rep: RepresentationId = doc(&mut h).representations_of(Subject::Device(last)).next().unwrap().0;
    h.state_mut().choose_workspace(ecad_app::shell::Workspace::Draw);
    h.state_mut().goto_symbol(rep).unwrap();
    h.state_mut().open_inspector();
    h.run_steps(5);
    let at_port = "ecad.inspector.network.1.cable.2".to_string();
    // The section is open already when the device has connections.
    let section = h.query_by_id(&at_port).is_none().then(|| ecad_app::inspector::section_name("network"));
    for id in section.into_iter().chain([at_port]) {
        h.get_by_id(&id).scroll_to_me();
        h.run_steps(20);
        h.get_by_id(&id).click();
        h.run_steps(4);
    }
    let first = ecad_electrical::devices::tags::tag_words(&doc(&mut h), cpu);
    get_by_key(&h, &format!("{first} X1 P1")).click();
    h.run_steps(4);
    let nets = ecad_electrical::devices::network_page::networks(&doc(&mut h));
    // The demo's own coupler has a connection whose network is not said yet: it comes last.
    assert_eq!((nets.len(), nets[0].cables.len(), nets[1].cables.len()), (2, 5, 0));
    assert_eq!(nets[0].shapes(), [ecad_electrical::devices::network_page::Shape::Ring]);
    take(&h, &deltas, "cable-at-a-port.png");

    pick(&mut h, n);
    h.state_mut().shell.state.set_tab(ecad_app::shell::Tab::Network);
    h.run_steps(8);
    let cables: Vec<&str> = view(&h).net.rows.iter().map(|r| r.cables.as_str()).collect();
    assert_eq!(
        cables,
        ["-W06, -W02", "-W02, -W03", "-W03, -W04", "-W04, -W05", "-W05, -W06", ""],
        "the demo's own coupler, with no network said yet, comes last"
    );
    // The page each is drawn on, as the book numbers it; a slot that is not drawn is on its node's.
    let d = doc(&mut h);
    let place = |c: DeviceId| ecad_electrical::symbols::reps::goto_place(&d, c);
    let node_of = |c: DeviceId| ecad_electrical::plc::edit::slot_of(&d, c).and_then(|s| s.node);
    let number = |c: DeviceId| {
        let on = place(c).or_else(|| place(node_of(c)?));
        on.map(|(page, _)| ecad_electrical::references::cables::page_number(&d, page)).unwrap_or_default()
    };
    let pages: Vec<String> = view(&h).net.rows.iter().map(|r| r.page.clone()).collect();
    let own = d.plc_slots(d.components_tagged("-N11")[0]).next().unwrap();
    assert_eq!(pages, all.iter().chain([&own]).map(|c| number(*c)).collect::<Vec<_>>());
    assert!(pages[2..all.len()].iter().all(|p| !p.is_empty()), "the drives are drawn: {pages:?}");
    let net = &view(&h).net;
    let column = net.columns().iter().find(|c| c.title == "Connected by").unwrap().id;
    let said: Vec<_> = (0..all.len()).map(|k| net.cell(k, column).text(&Words::default()).to_string()).collect();
    assert_eq!(said, ["RJ45", "Fibre", "M12", "Terminals", "\u{2014}"]);
    take(&h, &deltas, "network-tab.png");

    // A switch with two panels on another network, and a node on no cable.
    let mut star = Vec::new();
    for (i, what) in [(1, "Ethernet switch"), (2, "Operator panel"), (3, "Panel PC"), (4, "Power meter")] {
        let made = run(&mut h, "place", json!({"symbol": "motor1", "at": [340, 20 + 40 * i], "tag": format!("A{:02}", 10 + i)})).unwrap();
        let d = DeviceId::parse(made["device"].as_str().unwrap()).unwrap();
        run(&mut h, "setprop", json!({"device": d.hex(), "key": "description", "value": what})).unwrap();
        let ports = if i == 1 { json!(["1", "2", "3", "4"]) } else { json!(["LAN"]) };
        let p = json!({"device": d.hex(), "network": "modbus_tcp", "address": format!("10.0.0.{i}"), "ports": ports});
        run(&mut h, "networkconnection", p).unwrap();
        star.push(d);
    }
    for (i, d) in star.iter().enumerate().skip(1) {
        run(&mut h, "networkcable", json!({"from": end(star[0], &i.to_string()), "to": end(*d, "LAN"), "length": 5 * i})).unwrap();
    }
    let page = PageId::parse(run(&mut h, "newpage", json!({"generated": "network"})).unwrap()["page"].as_str().unwrap()).unwrap();
    h.state_mut().choose_workspace(ecad_app::shell::Workspace::Draw);
    h.state_mut().show_page(page).unwrap();
    for card in [Card::Browser, Card::Page, Card::Device, Card::Symbol, Card::Checks] {
        h.state_mut().close_card(card);
    }
    h.run_steps(4);
    run(&mut h, "zoom", json!({"mode": "window", "p1": [-70, -10], "p2": [490, 340]})).unwrap();
    h.run_steps(4);
    take(&h, &deltas, "network-page.png");

    // In the PDF a device's box goes to its symbol.
    let d = doc(&mut h);
    let reports = ecad_electrical::pages::laid_out::ReportPages::build(&d);
    let (_, sheets) = ecad_engine::export::printbook::build(&d, &[page], &Default::default(), 0.01, Some(&reports)).unwrap();
    let (at_page, at) = ecad_electrical::symbols::reps::goto_place(&d, last).unwrap();
    let goes = ecad_electrical::pages::generated::Goes::spot((at_page, at.unwrap()));
    assert!(sheets[0].links.iter().any(|l| l.goes == goes), "{} links", sheets[0].links.len());
}
