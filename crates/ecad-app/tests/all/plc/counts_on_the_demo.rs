//! On the demo project, one count of slots and one of channels: the workspace, the printed pages, the lists and the
//! answers say the same, and a full node is full, never over.

use crate::canvas::mouse::{Deltas, doc, harness_with};
use crate::checks::ui::demo_file;
use ecad_app::plc::list::IoView;
use ecad_electrical::plc::{ChannelState, overview};
use ecad_model::DeviceId;
use serde_json::{Value, json};

use crate::pages::project_panel::take;

pub(crate) type H = egui_kittest::Harness<'static, ecad_app::shell::app::App>;

/// The demo project open, with a folder it lives in.
pub(crate) fn demo(deltas: Deltas) -> (tempfile::TempDir, H) {
    let tmp = tempfile::Builder::new().prefix("ecad-plc-counts-").tempdir().unwrap();
    let mut h = harness_with(Some(deltas));
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&demo_file(tmp.path())).unwrap();
    h.run_steps(3);
    (tmp, h)
}

pub(crate) fn run(h: &mut H, cmd: &str, p: Value) -> Result<Value, String> {
    let r = h.state_mut().cad.run(cmd, p).map_err(|e| e.to_string());
    h.run_steps(2);
    r
}

fn device(v: &Value) -> DeviceId {
    DeviceId::parse(v["device"].as_str().unwrap()).unwrap()
}

/// A node on no page started by a CPU or a bus coupler, with places for `slots` slots.
pub(crate) fn node(h: &mut H, symbol: &str, slots: u32) -> DeviceId {
    let v = run(h, "plcadd", json!({"symbol": symbol})).unwrap();
    let n = DeviceId::parse(v["node"].as_str().unwrap()).unwrap();
    run(h, "setprop", json!({"device": n.hex(), "key": "plc.slots", "value": slots.to_string()})).unwrap();
    n
}

/// The CPU or bus coupler of `node`: its first slot.
pub(crate) fn controller(h: &mut H, node: DeviceId) -> DeviceId {
    doc(h).plc_slots(node).next().unwrap()
}

/// A slot in the next free place of `node`.
pub(crate) fn slot(h: &mut H, node: &DeviceId, symbol: &str, channels: u32) -> DeviceId {
    device(&run(h, "plcadd", json!({"symbol": symbol, "node": node.hex(), "channels": channels})).unwrap())
}

pub(crate) fn view(h: &H) -> &IoView {
    &h.state().dialogs.reports.as_ref().expect("the PLC workspace").io
}

/// The I/O rows of slot `c`, as `iolist` answers them.
pub(crate) fn iolist(h: &mut H, c: DeviceId) -> Vec<Value> {
    run(h, "iolist", json!({"slot": c.hex()})).unwrap()["rows"].as_array().unwrap().clone()
}

/// The texts of a generated page of `kind`, made now.
fn printed(h: &mut H, kind: &str) -> Vec<String> {
    let what = if kind == "I/O list" { json!({"report": kind}) } else { json!({"generated": kind}) };
    let page = run(h, "newpage", what).unwrap()["page"].as_str().unwrap().to_string();
    h.state_mut().show_page(ecad_model::PageId::parse(&page).unwrap()).unwrap();
    h.run_steps(3);
    // Every sheet of it.
    let mut out = Vec::new();
    for sheet in 0..h.state().panel.sheets().numbers.len().max(1) {
        if sheet > 0 {
            h.state_mut().step_page(true);
            h.run_steps(3);
        }
        let d = h.state().cad.session.doc().unwrap();
        out.extend(d.model.iter().filter_map(|e| match &e.kind {
            ecad_canvas::doc::EntityKind::Text(t) => Some(t.value.clone()),
            _ => None,
        }));
    }
    out
}

/// The release's PLC list: its headings, and the row of device `tag` in it.
fn listed(h: &mut H, tag: &str) -> std::collections::BTreeMap<String, String> {
    let d = doc(h);
    let list = ecad_electrical::releases::release::LISTS.iter().find(|s| s.id == "plc-nodes").unwrap();
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    let table = p.read(&mut t.cad.session, |p, _| list.table(&d, p.reports())).unwrap().unwrap();
    let row = table.rows.iter().find(|r| r.iter().any(|c| c.text == tag)).unwrap();
    table.headers.iter().map(|x| (*x).to_string()).zip(row.iter().map(|c| c.text.clone())).collect()
}

fn tag(h: &mut H, c: DeviceId) -> String {
    ecad_electrical::devices::tags::tag_words(&doc(h), c)
}

/// The node `n` picked in the PLC workspace.
pub(crate) fn pick(h: &mut H, n: DeviceId) {
    h.state_mut().show_list(ecad_app::shell::ListsView::Plc);
    h.run_steps(4);
    let i = view(h).chips.iter().position(|c| matches!(c, overview::Chip::Node(r, _) if *r == n)).unwrap();
    let io = &mut h.state_mut().dialogs.reports.as_mut().unwrap().io;
    assert!(io.handle(ecad_app::workspace::ListAction::Chip(i)).is_none());
    h.run_steps(6);
}

#[test]
fn a_full_node_is_full_everywhere_and_its_cpu_has_one_place_of_its_own() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let n = node(&mut h, "plccpu", 4);
    // Numbered from 0, as some makers do: the CPU has one of the four places.
    run(&mut h, "setprop", json!({"device": n.hex(), "key": "plc.slot.first", "value": "0"})).unwrap();
    for (symbol, channels) in [("plcdi", 16), ("plcdq", 16), ("plcdq", 8)] {
        slot(&mut h, &n, symbol, channels);
    }
    pick(&mut h, n);
    take(&h, &deltas, "counts-full.png");

    let v = view(&h);
    assert!(v.slots_line.contains("03 / 3"), "three of three beside the CPU: {}", v.slots_line);
    let row = v.net.rows.iter().find(|r| r.slots.ends_with("/ 3")).unwrap();
    assert_eq!(row.slots, "03 / 3", "the Network tab");
    let heads: Vec<String> = v.strip.iter().map(|t| t.head.clone()).collect();
    assert_eq!(heads.iter().collect::<std::collections::BTreeSet<_>>().len(), heads.len(), "no two places share a name: {heads:?}");

    let page = printed(&mut h, "plcnodes");
    assert!(page.iter().any(|t| t.ends_with("3 slots, 3 used")), "{page:?}");
    assert!(page.contains(&heads[0]), "the page calls the CPU's place what the screen does: {page:?}");
    let cpu = controller(&mut h, n);
    let t = tag(&mut h, cpu);
    let row = listed(&mut h, &t);
    assert_eq!((row["Slot"].as_str(), row["PLC type"].as_str()), ("0", "CPU"), "and the CSV has its number");
}

#[test]
fn channels_used_reserved_and_spare_are_one_count_on_screen_page_and_csv() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let n = node(&mut h, "plccpu", 4);
    let di = slot(&mut h, &n, "plcdi", 8);
    // Channels 0 and 1 wired to lamps on a page of their own, 1 with a check; 2 described; 3 only given a PLC variable.
    run(&mut h, "newpage", json!({"title": "Inputs"})).unwrap();
    for x in [100, 120] {
        run(&mut h, "place", json!({"symbol": "lamp", "at": [x, 60]})).unwrap();
        run(&mut h, "wire", json!({"points": [[x, 220], [x, 65]]})).unwrap();
    }
    run(&mut h, "plcchannels", json!({"slot": di.hex(), "from": [95, 150], "to": [125, 150]})).unwrap();
    run(&mut h, "plcchannel", json!({"slot": di.hex(), "channel": 1, "address": "I0.0"})).unwrap();
    run(&mut h, "plcchannel", json!({"slot": di.hex(), "channel": 2, "text": "Door closed"})).unwrap();
    run(&mut h, "plcchannel", json!({"slot": di.hex(), "channel": 3, "plc_variable": "Door_Locked"})).unwrap();
    // Ticked not used: 2 is described, so it stays reserved; 4 has nothing, so it is neither spare nor any other.
    for i in [2, 4] {
        run(&mut h, "plcchannel", json!({"slot": di.hex(), "channel": i, "not_used": true})).unwrap();
    }
    pick(&mut h, n);
    take(&h, &deltas, "counts-channels.png");
    same_everywhere(&mut h, n, di, [2, 2, 3, 1]);

    // The part has fewer channels than were drawn: a count is of the channels there are.
    let before = doc(&mut h).devices()[&di].clone();
    let mut after = before.clone();
    let ecad_model::DeviceType::PlcSlot(m) = &mut after.device_type else { panic!("a slot") };
    m.groups[0].count = 1;
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.apply_ops(&mut t.cad.session, "a smaller part", vec![ecad_model::Op::ModifyDevice { id: di, before, after }]).unwrap();
    h.run_steps(4);
    same_everywhere(&mut h, n, di, [1, 0, 0, 0]);
}

#[test]
fn the_slots_csv_has_the_plc_type_and_the_description_each_in_its_own_column() {
    let (_tmp, mut h) = demo(std::sync::Arc::default());
    let n = node(&mut h, "plccpu", 4);
    let (plain, named) = (slot(&mut h, &n, "plcdq", 8), slot(&mut h, &n, "plcdq", 8));
    let cpu = controller(&mut h, n);
    for (d, words) in [(cpu, "Main PLC"), (named, "Pump outputs")] {
        run(&mut h, "setprop", json!({"device": d.hex(), "key": "description", "value": words})).unwrap();
    }
    for (d, ty, words) in [(cpu, "CPU", "Main PLC"), (plain, "DQ", ""), (named, "DQ", "Pump outputs")] {
        let t = tag(&mut h, d);
        let row = listed(&mut h, &t);
        assert_eq!((row["PLC type"].as_str(), row["Description"].as_str()), (ty, words), "{t}");
    }
}

/// Slot `c`, alone in node `n`, is counted `[used, reserved, spare, not used]` by everything that counts.
fn same_everywhere(h: &mut H, n: DeviceId, c: DeviceId, [used, reserved, spare, not_used]: [u64; 4]) {
    let words = format!("{used} used, {reserved} reserved, {spare} spare");
    let words = if not_used > 0 { format!("{words}, {not_used} not used") } else { words };
    assert!(view(h).totals.ends_with(&words), "the node's total: {}", view(h).totals);
    let squares = &view(h).tiles.iter().find(|t| t.slot() == Some(c)).unwrap().squares;
    let state = |s: ChannelState| squares.iter().filter(|q| **q == s).count() as u64;
    assert_eq!(
        [ChannelState::Used, ChannelState::Reserved, ChannelState::Spare, ChannelState::NotUsed].map(state),
        [used, reserved, spare, not_used],
        "the squares"
    );
    let of = |v: &Value| ["used", "reserved", "spare", "not_used"].map(|k| v[k].as_u64().unwrap());
    let list = run(h, "iolist", json!({"slot": c.hex()})).unwrap();
    assert_eq!(of(&list["slots"][0]), [used, reserved, spare, not_used], "iolist");
    let nodes = run(h, "plcnodes", json!({"node": n.hex()})).unwrap();
    let plan = nodes["nodes"][0]["slots"].as_array().unwrap().iter().find(|x| x["slot"] == c.hex().as_str()).unwrap().clone();
    assert_eq!(of(&plan), [used, reserved, spare, not_used], "plcnodes");
    let t = tag(h, c);
    let row = listed(h, &t);
    let csv = ["Used", "Reserved", "Spare", "Not used"].map(|k| row[k].clone());
    assert_eq!(csv, [used, reserved, spare, not_used].map(|n| n.to_string()), "the CSV");
    let page = printed(h, "plcnodes");
    assert!(page.contains(&format!("{used} of {} used", used + reserved + spare + not_used)), "the node on the page: {page:?}");
    let page = printed(h, "I/O list");
    assert!(page.iter().any(|x| x.contains(&t) && x.ends_with(&words)), "the I/O list's heading: {page:?}");
    pick(h, n);
}

/// On the printed node, each slot's tag is under its slot, as it is on the slot in the panel.
#[test]
fn the_printed_node_has_each_slots_tag_under_it() {
    use ecad_canvas::doc::EntityKind;
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let n = node(&mut h, "plccpu", 8);
    let slots = [slot(&mut h, &n, "plcdi", 16), slot(&mut h, &n, "plcdq", 16), slot(&mut h, &n, "plcai", 4)];
    printed(&mut h, "plcnodes");
    if let Ok(st) = h.state_mut().cad.session.state_mut() {
        let _ = st.set_view(ecad_canvas::View { center: ecad_canvas::geom::Vec2::new(122.0, 255.0), height: 75.0 });
    }
    h.run_steps(4);
    take(&h, &deltas, "printed-node.png");
    let cpu = controller(&mut h, n);
    let tags: Vec<String> = [cpu].into_iter().chain(slots).map(|c| tag(&mut h, c)).collect();
    let d = h.state().cad.session.doc().unwrap();
    let texts: Vec<(String, f64, f64)> = d
        .model
        .iter()
        .filter_map(|e| if let EntityKind::Text(t) = &e.kind { Some((t.value.clone(), t.insert.x, t.insert.y)) } else { None })
        .collect();
    // Every closed outline: left, right, bottom, top.
    let boxes: Vec<[f64; 4]> = d
        .model
        .iter()
        .filter_map(
            |e| if let EntityKind::LwPolyline(p) = &e.kind { Some(p.vertices.iter().map(|v| (v.p.x, v.p.y)).collect::<Vec<_>>()) } else { None },
        )
        .map(|v| v.iter().fold([f64::MAX, f64::MIN, f64::MAX, f64::MIN], |b, (x, y)| [b[0].min(*x), b[1].max(*x), b[2].min(*y), b[3].max(*y)]))
        .collect();
    let within = |b: &[f64; 4], x: f64, y: f64| b[0] < x && x < b[1] && b[2] < y && y < b[3];
    for (tag, head) in tags.iter().zip(["Slot 0", "Slot 1", "Slot 2", "Slot 3"]) {
        let at = |w: &str| texts.iter().find(|(t, ..)| t == w).map(|(_, x, y)| (*x, *y)).unwrap_or_else(|| panic!("{w} in {texts:?}"));
        let ((hx, hy), (tx, ty)) = (at(head), at(tag));
        // The smallest outline round `Slot 1`: the sheet's frame is round them all.
        let size = |b: &[f64; 4]| (b[1] - b[0]) * (b[3] - b[2]);
        let own = boxes.iter().filter(|b| within(b, hx, hy)).min_by(|a, b| size(a).total_cmp(&size(b))).unwrap();
        assert!(own[0] < tx && tx < own[1] && ty < own[2], "{tag} is under {head}: {ty} and {own:?}");
    }
}

/// A channel is red, and its slot counts a check, while Checks has an open row of it: not once the row is ignored, nor while the
/// check is off.
#[test]
fn a_channel_is_red_while_checks_has_an_open_row_of_it() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let n = node(&mut h, "plccpu", 4);
    let di = slot(&mut h, &n, "plcdi", 8);
    run(&mut h, "plcchannel", json!({"slot": di.hex(), "channel": 3, "address": "I0.0"})).unwrap();
    run(&mut h, "plcchannel", json!({"slot": di.hex(), "channel": 5, "plc_variable": "Pump_Run"})).unwrap();
    pick(&mut h, n);
    // The channels in red, and the checks of the slot in `plcnodes`; Checks holds the rows.
    let seen = |h: &mut H| {
        h.run_steps(6);
        let v = view(h);
        let at = v.tiles.iter().position(|t| t.slot() == Some(di)).unwrap();
        let marks = v.strip[at].marks.iter().enumerate();
        let red: Vec<usize> = marks.filter(|(_, m)| **m == ecad_widgets::table::strip::Mark::Alert).map(|(i, _)| i).collect();
        let nodes = run(h, "plcnodes", json!({"node": n.hex()})).unwrap();
        let plan = nodes["nodes"][0]["slots"].as_array().unwrap().iter().find(|x| x["slot"] == di.hex().as_str()).unwrap().clone();
        let d = doc(h);
        let shown = ecad_electrical::checks::shown::Shown::new(&d, [ecad_electrical::checks::About::Device(di)]);
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        let of = p.configure(&mut t.cad.session, |p| p.checks().rows().filter(|c| shown.has(&d, c)).count() as u64).unwrap();
        assert_eq!(plan["checks"], json!(of), "plcnodes counts what Checks has");
        let link = &view(h).strip[at].links[0][0].text;
        assert!(link.contains(&format!(" {of} check")), "and so does its tile: {link}");
        let rows = run(h, "checks", json!({"kinds": ["address-twice"]})).unwrap()["checks"].as_array().unwrap().clone();
        (red, of, rows.into_iter().next())
    };
    assert_eq!(seen(&mut h).0, [3, 5], "5 has a variable and no channel text, a row of Checks too");
    run(&mut h, "plcchannel", json!({"slot": di.hex(), "channel": 5, "text": "Pump runs"})).unwrap();
    let (red, all, twice) = seen(&mut h);
    assert_eq!(red, [3]);
    take(&h, &deltas, "channel-red.png");
    let finding = twice.expect("the address is there twice")["finding"].clone();
    run(&mut h, "ignorecheck", json!({"finding": finding, "reason": "Read twice on purpose"})).unwrap();
    let (red, left, _) = seen(&mut h);
    assert!(red.is_empty(), "ignored: {red:?}");
    assert_eq!(left, all - 1);
    run(&mut h, "ignorecheck", json!({"finding": finding, "back": true})).unwrap();
    assert_eq!(seen(&mut h).0, [3], "put back");
    run(&mut h, "checkrule", json!({"check": "address-twice", "on": "no"})).unwrap();
    let (red, off, _) = seen(&mut h);
    assert!(red.is_empty(), "off: {red:?}");
    assert_eq!(off, all - 1);
    // Put right, it is not red; a range that spans nothing is a check of its channel too.
    run(&mut h, "checkrule", json!({"check": "address-twice", "on": "inherit"})).unwrap();
    run(&mut h, "plcchannel", json!({"slot": di.hex(), "channel": 3, "address": null})).unwrap();
    assert!(seen(&mut h).0.is_empty(), "mended");
    run(&mut h, "plcchannel", json!({"slot": di.hex(), "channel": 6, "kind": "AI", "range": "5..5 bar"})).unwrap();
    assert_eq!(seen(&mut h).0, [6]);
}
