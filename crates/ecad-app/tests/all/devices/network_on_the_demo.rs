//! Network connections on the demo (docs/user/devices.md, "Network connections"): a drive's two are added and typed in
//! Properties, and PLC > Network lists them beside a CPU's.

use ecad_app::shell::cards::Card;
use ecad_model::objects::network::NetworkConnection;
use ecad_model::{DeviceId, RepresentationId, Subject};
use eframe::egui;
use serde_json::json;

use crate::canvas::mouse::Deltas;
use crate::common::{ById, get_by_key};
use crate::pages::project_panel::{doc, take};
use crate::plc::counts_on_the_demo::{H, controller, demo, node, pick, run, view};

const ID: &str = "ecad.inspector.network";

fn press(h: &mut H, id: &str) {
    h.get_by_id(id).scroll_to_me();
    h.run_steps(20);
    h.get_by_id(id).click();
    h.run_steps(4);
}

fn typed(h: &mut H, id: &str, text: &str) {
    h.get_by_id(id).scroll_to_me();
    h.run_steps(20);
    h.get_by_id(id).focus();
    h.run_steps(2);
    h.get_by_id(id).type_text(text);
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(4);
}

fn list(h: &mut H, c: DeviceId) -> Vec<NetworkConnection> {
    doc(h).devices()[&c].network_connections.clone()
}

#[test]
fn a_drives_two_connections_are_typed_in_properties_and_listed_with_the_cpus() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let made = run(&mut h, "place", json!({"symbol": "motor3", "at": [300, 60], "tag": "T01"})).unwrap();
    let drive = DeviceId::parse(made["device"].as_str().unwrap()).unwrap();
    run(&mut h, "setprop", json!({"device": drive.hex(), "key": "description", "value": "Pump drive"})).unwrap();
    let rep: RepresentationId = doc(&mut h).representations_of(Subject::Device(drive)).next().unwrap().0;
    h.state_mut().choose_workspace(ecad_app::shell::Workspace::Draw);
    h.state_mut().goto_symbol(rep).unwrap();
    h.state_mut().open_inspector(ecad_app::shell::RightTab::Device);
    h.run_steps(5);
    press(&mut h, &ecad_app::inspector::section_name("network"));
    press(&mut h, &format!("{ID}.add"));
    for (n, network, name, address, ports) in [(1, "PROFINET", "Line 1", "192.168.0.20", "X1 P1, X1 P2"), (2, "PROFIBUS", "Plant", "12", "X2")] {
        press(&mut h, &format!("{ID}.{n}.network"));
        get_by_key(&h, network).click();
        h.run_steps(4);
        typed(&mut h, &format!("{ID}.{n}.name"), name);
        typed(&mut h, &format!("{ID}.{n}.address"), address);
        typed(&mut h, &format!("{ID}.{n}.ports"), ports);
        if n == 1 {
            press(&mut h, &format!("{ID}.add"));
        }
    }
    let now = list(&mut h, drive);
    let said: Vec<_> = now.iter().map(|x| (x.network_words(), x.address.unwrap().to_string(), x.ports.len())).collect();
    assert_eq!(said, [("PROFINET Line 1".into(), "192.168.0.20".into(), 2), ("PROFIBUS Plant".to_string(), "12".to_string(), 1)]);
    // Both at once, with the other cards out of the way.
    for card in [Card::Page, Card::Symbol, Card::Checks] {
        h.state_mut().close_card(card);
    }
    h.run_steps(20);
    h.get_by_id(&format!("{ID}.add")).scroll_to_me();
    h.run_steps(20);
    take(&h, &deltas, "drive-with-two-network-connections.png");

    // PLC > Network: the drive's two and the CPU's, and two nodes on no network: this one and the demo's.
    let n = node(&mut h, "plccpu", 4);
    let cpu = controller(&mut h, n);
    run(&mut h, "networkconnection", json!({"device": cpu.hex(), "network": "profinet", "name": "Line 1", "address": "192.168.0.10"})).unwrap();
    node(&mut h, "plcim", 4);
    pick(&mut h, n);
    h.state_mut().shell.state.set_tab(ecad_app::shell::Tab::Network);
    h.run_steps(8);
    take(&h, &deltas, "networks-of-the-project.png");
    let rows: Vec<_> = view(&h).net.rows.iter().map(|r| (r.network.clone(), r.address.clone(), r.connection)).collect();
    let line = |n: &str, a: &str, c: bool| (n.to_string(), a.to_string(), c);
    assert_eq!(
        rows,
        [
            line("PROFINET Line 1", "192.168.0.10", true),
            line("PROFINET Line 1", "192.168.0.20", true),
            line("PROFIBUS Plant", "12", true),
            line("", "", false),
            line("", "", false)
        ]
    );

    // Removed in Properties, the second is gone and the first stays.
    h.state_mut().choose_workspace(ecad_app::shell::Workspace::Draw);
    h.state_mut().goto_symbol(rep).unwrap();
    h.run_steps(5);
    press(&mut h, &format!("{ID}.2.remove"));
    assert_eq!(list(&mut h, drive), now[..1]);
}
