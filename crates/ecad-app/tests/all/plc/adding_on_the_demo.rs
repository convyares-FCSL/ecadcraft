//! On the demo project, a node and its slots added by what they are: by its CPU or bus coupler and by PLC type, changed
//! while they are drawn nowhere, and drawn by Make its page; on screen and by command.

use super::counts_on_the_demo::{H, demo, iolist, node, pick, run, slot, view};
use crate::canvas::mouse::{Deltas, doc};
use crate::common::ById;
use crate::pages::project_panel::take;
use ecad_app::workspace::ListAction;
use ecad_electrical::plc::node::{SlotKind, channel_count};
use ecad_electrical::plc::slot_kind_of;
use ecad_model::{DeviceId, PageId, Subject};
use ecad_widgets::table::TableSource;
use egui_kittest::kittest::Queryable;
use serde_json::json;

fn click(h: &mut H, id: &str) {
    h.get_by_id(id).click();
    h.run_steps(8);
}

/// Every PLC node and slot of the project.
fn plc_devices(h: &mut H) -> Vec<DeviceId> {
    let d = doc(h);
    d.devices().keys().copied().filter(|c| slot_kind_of(&d, *c).is_some()).collect()
}

/// The one node or slot not in `before`, and what it is.
fn added(h: &mut H, before: &[DeviceId]) -> (DeviceId, SlotKind) {
    let new: Vec<DeviceId> = plc_devices(h).into_iter().filter(|c| !before.contains(c)).collect();
    let [c] = new[..] else { panic!("one more, not {new:?}") };
    (c, slot_kind_of(&doc(h), c).unwrap())
}

fn drawn_on(h: &mut H, c: DeviceId) -> Vec<PageId> {
    doc(h).representations_of(Subject::Device(c)).map(|(_, r)| r.page).collect()
}

fn ribbon(h: &mut H, a: ListAction) {
    let rest = h.state_mut().dialogs.reports.as_mut().unwrap().io.handle(a);
    if let Some(ListAction::Run(line)) = rest {
        h.state_mut().submit_command(&line);
    }
    h.run_steps(6);
}

#[test]
fn a_node_is_added_by_its_cpu_or_coupler_and_a_slot_by_its_plc_type_on_screen() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let first = node(&mut h, "plccpu", 8);
    pick(&mut h, first);

    // Asked first: nothing is added until it is said what it is, and Cancel adds nothing.
    let before = plc_devices(&mut h);
    ribbon(&mut h, ListAction::AddNode);
    assert_eq!(plc_devices(&mut h), before);
    take(&h, &deltas, "add-node.png");
    h.get_by_label("Cancel").click();
    h.run_steps(4);
    assert!(h.query_by_id("ecad.plc.add.IM").is_none());
    assert_eq!(plc_devices(&mut h), before);

    ribbon(&mut h, ListAction::AddNode);
    click(&mut h, "ecad.plc.add.IM");
    let (coupler, ty) = added(&mut h, &before);
    assert_eq!(ty, SlotKind::Im);

    // The new node is the one shown, so the next slot goes in it.
    let before = plc_devices(&mut h);
    ribbon(&mut h, ListAction::AddSlot);
    take(&h, &deltas, "add-slot.png");
    click(&mut h, "ecad.plc.add.DQ");
    let (dq, ty) = added(&mut h, &before);
    assert_eq!(ty, SlotKind::Dq);
    let ecad_model::DeviceType::PlcSlot(m) = doc(&mut h).devices()[&dq].device_type.clone() else { panic!("a slot") };
    let ecad_model::DeviceType::PlcSlot(first) = doc(&mut h).devices()[&coupler].device_type.clone() else { panic!("a slot") };
    assert_eq!((first.slot_number, m.node, m.slot_number), (Some(0), first.node, Some(1)));
    // And it is picked: Properties and the channels show it.
    let shown: Vec<DeviceId> = view(&h).source.keys().iter().map(|k| k.0).collect();
    assert!(!shown.is_empty() && shown.iter().all(|c| *c == dq), "{shown:?}");
    take(&h, &deltas, "added-slot.png");
}

/// A CPU picked for a slot of a node that has one is asked about once more, and Cancel adds nothing.
#[test]
fn a_second_cpu_is_asked_about_before_it_is_added_on_screen() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let n = node(&mut h, "plccpu", 8);
    pick(&mut h, n);
    let before = plc_devices(&mut h);
    let ask = |h: &mut H| {
        ribbon(h, ListAction::AddSlot);
        click(h, "ecad.plc.add.CPU");
        assert!(h.query_by_id("ecad.plc.add.second_cpu").is_some());
        assert_eq!(plc_devices(h), before, "asked first");
    };
    ask(&mut h);
    take(&h, &deltas, "second-cpu.png");
    h.get_by_label("Cancel").click();
    h.run_steps(4);
    assert_eq!(plc_devices(&mut h), before);
    ask(&mut h);
    click(&mut h, "ecad.plc.add.second_cpu");
    assert_eq!(added(&mut h, &before).1, SlotKind::Cpu);
}

#[test]
fn a_node_and_a_slot_are_added_by_type_by_command() {
    let (_tmp, mut h) = demo(std::sync::Arc::default());
    let id = |v: serde_json::Value| DeviceId::parse(v["device"].as_str().unwrap()).unwrap();
    let made = run(&mut h, "plcadd", json!({"plc_type": "coupler"})).unwrap();
    let n = DeviceId::parse(made["node"].as_str().unwrap()).unwrap();
    let im = id(made);
    let ai = id(run(&mut h, "plcadd", json!({"plc_type": "ai", "node": n.hex(), "channels": 8})).unwrap());
    let ps = id(run(&mut h, "plcadd", json!({"plc_type": "PS", "node": n.hex()})).unwrap());
    let d = doc(&mut h);
    assert_eq!([im, ai, ps].map(|c| slot_kind_of(&d, c).unwrap()), [SlotKind::Im, SlotKind::Ai, SlotKind::Ps]);
    assert_eq!(channel_count(&d, ai), 8);
    let before = plc_devices(&mut h);
    for p in [json!({}), json!({"plc_type": "DI", "symbol": "plcdi"}), json!({"plc_type": "CPU", "node": "-Z99"}), json!({"plc_type": "lamp"})] {
        assert!(run(&mut h, "plcadd", p.clone()).is_err(), "{p}");
    }
    assert_eq!(plc_devices(&mut h), before, "a refusal adds nothing");
}

#[test]
fn a_slot_not_drawn_yet_changes_type_and_keeps_its_channels_where_the_new_type_has_any() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let n = node(&mut h, "plccpu", 8);
    let c = slot(&mut h, &n, "plcdi", 8);
    run(&mut h, "plcchannel", json!({"slot": c.hex(), "channel": 7, "text": "Pump run", "plc_variable": "Pump_Run"})).unwrap();
    let to = |h: &mut H, ty: &str| run(h, "plctype", json!({"slot": c.hex(), "plc_type": ty}));
    let is = |h: &mut H| (slot_kind_of(&doc(h), c).unwrap(), channel_count(&doc(h), c));

    // Eight inputs become eight analogue outputs, where a new slot of that type would have four; what was typed stays.
    let v = to(&mut h, "AO").unwrap();
    assert!(v["message"].as_str().unwrap().contains("keeps its 8 channels"), "{v}");
    assert_eq!(is(&mut h), (SlotKind::Ao, 8));
    let r = iolist(&mut h, c)[7].clone();
    assert_eq!((&r["text"], &r["plc_variable"]), (&json!("Pump run"), &json!("Pump_Run")));
    // A type without channels: never a description lost in silence, and with none it says the channels go.
    let e = to(&mut h, "PS").unwrap_err();
    assert!(e.contains("1 signal"), "{e}");
    assert_eq!(is(&mut h), (SlotKind::Ao, 8));
    run(&mut h, "plcchannel", json!({"slot": c.hex(), "channel": 7, "text": null, "plc_variable": null})).unwrap();
    let v = to(&mut h, "PS").unwrap();
    assert!(v["message"].as_str().unwrap().contains("cannot keep its 8 channels"), "{v}");
    assert_eq!(is(&mut h), (SlotKind::Ps, 0));
    to(&mut h, "DQ").unwrap();
    assert!(is(&mut h).1 > 0);

    // What Make its page draws is the type it is now, and then it changes only as a drawn slot does.
    pick(&mut h, n);
    take(&h, &deltas, "type-changed.png");
    run(&mut h, "plcpage", json!({"slot": c.hex()})).unwrap();
    assert!(iolist(&mut h, c).iter().all(|r| r["drawn"] == true && r["plc_type"] == "DQ"));
    let kinds = run(&mut h, "checks", json!({"kinds": ["channel-type"]})).unwrap();
    assert_eq!(kinds["checks"].as_array().map(Vec::len), Some(0), "{kinds}");
    let e = to(&mut h, "PS").unwrap_err();
    assert!(e.contains("is drawn"), "{e}");
}

#[test]
fn make_its_page_draws_a_cpu_or_a_coupler_and_says_where_it_is_when_it_is_drawn() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    for head in ["CPU", "IM"] {
        let before = plc_devices(&mut h);
        run(&mut h, "plcadd", json!({"plc_type": head})).unwrap();
        let (n, _) = added(&mut h, &before);
        assert!(drawn_on(&mut h, n).is_empty());
        let node = ecad_electrical::plc::edit::slot_of(&doc(&mut h), n).unwrap().node.unwrap();
        super::set_in_properties_on_the_demo::show_slot(&mut h, node, n);
        take(&h, &deltas, &format!("node-undrawn-{head}.png"));
        // From the ribbon with the slot picked, as from Properties.
        ribbon(&mut h, ListAction::MakePage);
        let pages = drawn_on(&mut h, n);
        assert_eq!(pages.len(), 1, "{head}");
        let d = doc(&mut h);
        let number = ecad_electrical::references::cables::page_number(&d, pages[0]);
        let title = d.pages()[&pages[0]].title.to_string();
        assert!(title.contains(&ecad_electrical::devices::tags::tag_words(&d, n)), "{title}");
        let e = run(&mut h, "plcpage", json!({"slot": n.hex()})).unwrap_err();
        assert!(e.contains("is drawn") && e.contains(&number), "{e}");
        take(&h, &deltas, &format!("node-page-{head}.png"));
        if let Some(dir) = crate::pages::project_panel::shots() {
            let path = dir.join(format!("node-{head}.pdf"));
            run(&mut h, "printbook", json!({"scope": {"pages": number}, "path": path.to_string_lossy()})).unwrap();
        }
    }
}

/// The CPU of a compact PLC, one box with inputs and outputs of its own: a slot like any other, in a node that is only its slots.
#[test]
fn a_cpu_has_its_own_number_part_terminals_and_channels_and_its_node_has_none() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let made = run(&mut h, "plcadd", json!({"plc_type": "CPU", "channels": "4 DI, 2 DQ"})).unwrap();
    let cpu = DeviceId::parse(made["device"].as_str().unwrap()).unwrap();
    let node = DeviceId::parse(made["node"].as_str().unwrap()).unwrap();
    slot(&mut h, &node, "plcdi", 8);
    let part = json!({"device": cpu.hex(), "manufacturer": "Acme", "manufacturer_part_no": "CPU-15"});
    run(&mut h, "partset", part).unwrap();
    run(&mut h, "plcpage", json!({"slot": cpu.hex()})).unwrap();

    let d = doc(&mut h);
    let of = |c: DeviceId| {
        let x = &d.devices()[&c];
        (x.definition.is_some(), x.manufacturer_part_no().is_some(), d.connection_points_of(c).count() > 0, channel_count(&d, c))
    };
    assert_eq!((of(cpu), of(node)), ((true, true, true, 6), (false, false, false, 0)));
    let ecad_model::DeviceType::PlcSlot(s) = &d.devices()[&cpu].device_type else { panic!("a slot") };
    assert_eq!((s.node, s.slot_number), (Some(node), Some(0)));
    super::set_in_properties_on_the_demo::show_slot(&mut h, node, cpu);
    take(&h, &deltas, "node-with-a-cpu-slot.png");
}
