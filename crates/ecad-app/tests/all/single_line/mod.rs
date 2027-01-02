//! A single-line page in the window (`docs/user/single-line.md`), on the demo project.

use ecad_app::commands::actions::find;
use ecad_app::shell::single_line_card::{
    CABLE_TAG, CURRENT, DEVICE, DEVICE_TAG, LENGTH, NAME, PICK_CONDUCTORS, POWER, SPARE, SUPPLY, SYMBOL, WHICH_CABLE, WHICH_DEVICE,
};
use ecad_model::geometry::units::{Amps, Watts};
use ecad_model::objects::single_line::Conductors;
use ecad_model::{DeviceId, PageId, SingleLine, SingleLineWay, Subject};
use eframe::egui::{Event, Key, Modifiers, pos2};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};

use crate::canvas::mouse::{Deltas, screen, shot};
use crate::common::{self, ById, click_page as click, pointer_to, press_id as press};
use crate::pages::project_panel::{doc, new_app};
use crate::shell::on_the_demo::H;

const MOTOR: &str = "slmotor";

fn window(deltas: Deltas) -> (tempfile::TempDir, H) {
    let tmp = tempfile::tempdir().unwrap();
    let path = crate::checks::ui::demo_file(tmp.path());
    let mut h = common::harness(common::Opts::new().size(1920.0, 1080.0).sixty().deltas(Some(deltas)).app(new_app()));
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(6);
    (tmp, h)
}

fn run(h: &mut H, id: &str, p: Value) -> Value {
    let r = h.state_mut().cad.run(id, p.clone()).unwrap_or_else(|e| panic!("{id} {p}: {e}"));
    h.run_steps(4);
    r
}

/// A single-line page, shown whole.
fn page(h: &mut H) -> PageId {
    let v = run(h, "newpage", json!({"type": "singleline", "title": "Distribution"}));
    let page = PageId::parse(v["page"].as_str().unwrap()).unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(6);
    run(h, "zoom", json!({"mode": "window", "p1": [0, 0], "p2": [420, 297]}));
    h.run_steps(20);
    page
}

fn start(h: &mut H, action: &str) {
    h.state_mut().start_tool(find(action).unwrap());
    h.run_steps(6);
}

fn typed(h: &mut H, id: &str, text: &str) {
    press(h, id);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.event(Event::Text(text.into()));
    h.run_steps(4);
    h.key_press(Key::Enter);
    h.run_steps(4);
}

fn pick(h: &mut H, id: &str, words: &str) {
    press(h, id);
    h.event(Event::Text(words.into()));
    h.run_steps(6);
    h.get_all_by_label_contains(words).last().unwrap().click();
    h.run_steps(6);
}

/// One of a row of choices, by its words.
fn choose(h: &mut H, row: &str, words: &str) {
    assert!(h.query_by_id(row).is_some() || h.query_all_by_label(words).next().is_some(), "{row}");
    h.get_all_by_label(words).last().unwrap().click();
    h.run_steps(6);
}

/// The page as an engineer draws it: the incoming supply with its fault level, its fuses, a transformer from 11 kV and its breaker, a
/// busbar, and six feeders under it, each in a cable that fits what protects it: two motors, a heater behind fuses, a large motor, one to
/// another building with a meter, and a spare one.
fn distribution(h: &mut H) {
    run(h, "setdefault", json!({"key": "wiring.incoming_supply", "level": "project", "value": "11000 V 3~ 50 Hz"}));
    run(h, "singlelinesupply", json!({"at": [210, 273], "name": "Site supply", "fault_level": "500 MVA"}));
    run(
        h,
        "singlelinebusbar",
        json!({"from": [30, 172.5], "to": [390, 172.5], "name": "Main busbar", "supply": "400/230 V 3~ 50 Hz", "rated_current": "400 A"}),
    );
    let place = |h: &mut H, symbol: &str, at: [f64; 2], tag: &str, what: &str, rating: &str| {
        let d = run(h, "singlelinesymbol", json!({"symbol": symbol, "at": at, "tag": tag}))["device"].clone();
        for (key, value) in [("description", what), ("rating", rating)].into_iter().filter(|(_, v)| !v.is_empty()) {
            run(h, "setprop", json!({"device": d, "key": key, "value": value}));
        }
    };
    let cable = |tag: &str, ty: &str| json!({"tag": tag, "cable_type": ty, "length": 25});
    place(h, "slfuse", [210., 245.], "-F100", "11 kV fuses", "25 A 50 kA");
    place(h, "sltrafo", [210., 217.5], "-T100", "Main transformer", "11 kV / 400 V 250 kVA uk 4% Dyn11");
    place(h, "slmccb", [210., 190.], "-Q100", "Incomer", "400 A 36 kA");
    for (from, to, conductors) in [(263., 255., "3+PE"), (235., 227.5, "3+PE"), (207.5, 200., "3+N+PE"), (180., 172.5, "3+N+PE")] {
        run(h, "singlelinefeed", json!({"from": [210, from], "to": [210, to], "conductors": conductors}));
    }
    let loads = [
        (45.0, "slmcb", "D16 10 kA", "slmotor", "Feed pump", "4 kW 400 V 8.1 A", "4G2.5"),
        (105.0, "slmpcb", "9-14 A 50 kA", "slmotor", "Agitator", "5.5 kW 400 V 11 A", "4G2.5"),
        (165.0, "slfuse", "63 A gG 80 kA", "slheater", "Tank heater", "30 kW 400 V AC 43 A", "4G16"),
        (225.0, "slmccb", "80 A 36 kA", "slmotor", "Extract fan", "37 kW 400 V 68 A", "4G25"),
    ];
    for (i, (x, protection, set, load, what, rated, cores)) in loads.into_iter().enumerate() {
        let n = 101 + i;
        place(h, protection, [x, 145.], &format!("-{}{n}", if protection == "slfuse" { "F" } else { "Q" }), "", set);
        place(h, load, [x, 72.5], &format!("-{}{n}", if load == "slheater" { "E" } else { "M" }), what, rated);
        run(h, "singlelinefeed", json!({"from": [x, 172.5], "to": [x, 155], "conductors": "3+PE"}));
        let ty = cable(&format!("-W{n}"), &format!("H07RN-F {cores}"));
        run(h, "singlelinefeed", json!({"from": [x, 135], "to": [x, 82.5], "new_cable": ty, "conductors": "3+PE"}));
    }
    for (x, tag, way) in
        [(285.0, "-Q105", json!({"name": "Workshop", "power": "22 kW", "current": "40 A"})), (345.0, "-Q106", json!({"spare": true}))]
    {
        place(h, "slmccb", [x, 145.], tag, "", "63 A 36 kA");
        let mut p = way;
        p["at"] = json!([x, 90]);
        run(h, "singlelineway", p);
        run(h, "singlelinefeed", json!({"from": [x, 172.5], "to": [x, 155], "conductors": "3+N+PE"}));
        if tag == "-Q106" {
            run(h, "singlelinefeed", json!({"from": [x, 135], "to": [x, 100], "conductors": "3+N+PE"}));
        }
    }
    // The workshop's feeder is metered, through a current transformer.
    let d = run(h, "singlelinesymbol", json!({"symbol": "slct", "at": [285, 117.5], "tag": "-B105", "mirror": true}))["device"].clone();
    run(h, "setprop", json!({"device": d, "key": "rating.ratio", "value": "50/5 A"}));
    place(h, "slmeter", [265., 100.], "-P105", "", "");
    for (from, to) in [([285., 135.], [285., 127.5]), ([285., 107.5], [285., 100.])] {
        run(h, "singlelinefeed", json!({"from": from, "to": to, "conductors": "3+N+PE"}));
    }
    run(h, "singlelinefeed", json!({"from": [280, 117.5], "via": [[265, 117.5]], "to": [265, 110]}));
}

#[test]
fn the_cards_say_what_each_tool_puts_down() {
    let (_tmp, mut h) = window(Deltas::default());
    let page = page(&mut h);
    start(&mut h, "singleline.busbar");
    typed(&mut h, NAME, "Main");
    typed(&mut h, SUPPLY, "24 V DC");
    click(&mut h, 60.0, 205.0);
    click(&mut h, 250.0, 205.0);
    // A new device, by the symbol picked.
    start(&mut h, "singleline.symbol");
    pick(&mut h, SYMBOL, "Motor, single-line");
    typed(&mut h, DEVICE_TAG, "-M201");
    click(&mut h, 120.0, 105.0);
    let d = doc(&mut h);
    let motor = d.components_tagged("-M201").into_iter().next().expect("a new device");
    assert_eq!((d.single_line_symbols_of(motor).len(), d.representations_of(Subject::Device(motor)).count()), (1, 0));
    // One the project has.
    pick(&mut h, SYMBOL, "MCB, single-line");
    choose(&mut h, WHICH_DEVICE, "Of the project");
    press(&mut h, DEVICE);
    h.event(Event::Text("-Q".into()));
    h.run_steps(6);
    let first = h.get_all_by_label_contains("-Q").last().unwrap().accesskit_node().label().unwrap_or_default();
    h.get_all_by_label_contains("-Q").last().unwrap().click();
    h.run_steps(6);
    let devices = doc(&mut h).devices().len();
    click(&mut h, 200.0, 155.0);
    let d = doc(&mut h);
    assert_eq!(d.devices().len(), devices, "no new one: {first}");
    assert_eq!(d.aids().values().filter(|a| a.as_single_line().is_some()).count(), 3);
    // A feed with no cable, as it starts, with the conductors picked; then a cable.
    start(&mut h, "singleline.feed");
    assert!(h.query_by_id(CABLE_TAG).is_none(), "no cable until it is asked for");
    pick(&mut h, PICK_CONDUCTORS, "3+PE");
    click(&mut h, 200.0, 205.0);
    click(&mut h, 200.0, 165.0);
    let cables = doc(&mut h).cables().len();
    choose(&mut h, WHICH_CABLE, "New");
    typed(&mut h, CABLE_TAG, "-W201");
    typed(&mut h, LENGTH, "12");
    // Clear of the card, with a bend over the motor.
    click(&mut h, 160.0, 205.0);
    click(&mut h, 120.0, 150.0);
    click(&mut h, 120.0, 115.0);
    let d = doc(&mut h);
    assert_eq!(d.cables().len(), cables + 1);
    let feeds: Vec<_> = ecad_electrical::single_line::lines_on(&d, page).collect();
    assert_eq!(feeds.len(), 2);
    let picked = Conductors { lines: 3, neutral: false, earth: true };
    assert!(feeds.iter().all(|f| f.line.conductors == Some(picked)) && feeds.iter().filter(|f| f.line.cable.is_some()).count() == 1);
}

#[test]
fn the_supply_and_a_way_are_put_down_from_their_cards() {
    let (_tmp, mut h) = window(Deltas::default());
    page(&mut h);
    let devices = doc(&mut h).devices().len();
    start(&mut h, "singleline.supply");
    typed(&mut h, NAME, "Site supply");
    click(&mut h, 250.0, 250.0);
    start(&mut h, "singleline.way");
    typed(&mut h, NAME, "Workshop");
    typed(&mut h, POWER, "15000");
    typed(&mut h, CURRENT, "32");
    click(&mut h, 200.0, 100.0);
    choose(&mut h, SPARE, "Spare");
    click(&mut h, 300.0, 100.0);
    let d = doc(&mut h);
    let all: Vec<&SingleLine> = d.aids().values().filter_map(|a| a.as_single_line()).collect();
    let supply = |s: &&&SingleLine| matches!(s, SingleLine::Supply(s) if s.name.as_ref().is_some_and(|n| n.as_str() == "Site supply"));
    let way = |s: &&&SingleLine| matches!(s, SingleLine::Way(w) if !w.spare && w.power == Some(Watts(15_000.0)) && w.current == Some(Amps(32.0)));
    let spare = |s: &&&SingleLine| matches!(s, SingleLine::Way(w) if *w == SingleLineWay { spare: true, ..SingleLineWay::default() });
    assert_eq!((all.iter().filter(supply).count(), all.iter().filter(way).count(), all.iter().filter(spare).count()), (1, 1, 1), "{all:?}");
    assert_eq!(d.devices().len(), devices, "none of them is a device");
}

/// Other picture, for what is picked.
fn other(h: &mut H) {
    let target = h.state_mut().target_from_selection();
    h.state_mut().run_action(find("singleline.other").unwrap(), target.as_ref(), None).unwrap();
}

#[test]
fn other_picture_goes_there_and_back() {
    let (_tmp, mut h) = window(Deltas::default());
    let page = page(&mut h);
    let d = doc(&mut h);
    let shown = |d: &ecad_model::Document, c: &DeviceId| d.representations_of(Subject::Device(*c)).count() == 1;
    let c = *d
        .devices()
        .iter()
        .find(|(c, _)| ecad_electrical::devices::tags::tag_words(&d, **c).starts_with("-M") && shown(&d, c))
        .expect("a motor on one page")
        .0;
    let schematic = d.representations_of(Subject::Device(c)).next().unwrap().1.page;
    run(&mut h, "singlelinesymbol", json!({"symbol": MOTOR, "at": [120, 105], "device": c.hex()}));
    click(&mut h, 120.0, 105.0);
    other(&mut h);
    h.run_steps(10);
    assert_eq!(h.state().panel.active, Some(schematic));
    other(&mut h);
    h.run_steps(10);
    assert_eq!(h.state().panel.active, Some(page), "and back");
}

/// Pictures of the page, its tools and its print in the folder `ECAD_SINGLE_LINE_SHOTS` names.
#[test]
#[ignore = "run by hand with ECAD_SINGLE_LINE_SHOTS set: writes pictures"]
fn child_pictures_of_a_single_line_page() {
    let Some(out) = std::env::var_os("ECAD_SINGLE_LINE_SHOTS").map(std::path::PathBuf::from) else { return };
    std::fs::create_dir_all(&out).unwrap();
    ecad_app::canvas::register_sheet_faces();
    let deltas = Deltas::default();
    let (_tmp, mut h) = window(deltas.clone());
    let page = page(&mut h);
    distribution(&mut h);
    // Clear of the ribbon and the panels.
    run(&mut h, "zoom", json!({"mode": "window", "p1": [-60, -40], "p2": [480, 340]}));
    h.run_steps(20);
    let scope = json!({"page": page.hex(), "sheet": 0});
    for colour in ["colour", "mono"] {
        run(&mut h, "printbook", json!({"path": out.join(format!("printed-{colour}.pdf")), "scope": scope, "colour": colour}));
    }
    for (name, theme) in [("light", ecad_widgets::Theme::LIGHT), ("dark", ecad_widgets::Theme::DARK)] {
        h.state_mut().shell.state.theme = ecad_app::shell::theme::Choice::One(theme);
        h.run_steps(6);
        let save = |h: &H, what: &str| _ = shot(h, &deltas, &out.join(format!("{what}-{name}.png")));
        let over = |h: &mut H, x: f64, y: f64| {
            let at = screen(h, x, y);
            pointer_to(h, at);
            h.run_steps(20);
        };
        save(&h, "1-page");
        start(&mut h, "singleline.symbol");
        pick(&mut h, SYMBOL, "Motor, single-line");
        over(&mut h, 375.0, 120.0);
        save(&h, "2-symbol");
        choose(&mut h, WHICH_DEVICE, "Of the project");
        press(&mut h, DEVICE);
        h.run_steps(20);
        save(&h, "3-symbol-of-the-project");
        h.state_mut().cad.session.cancel();
        h.run_steps(4);
        start(&mut h, "singleline.symbol");
        choose(&mut h, WHICH_DEVICE, "New");
        h.state_mut().cad.session.cancel();
        h.run_steps(4);
        start(&mut h, "singleline.feed");
        choose(&mut h, WHICH_CABLE, "New");
        click(&mut h, 375.0, 172.5);
        over(&mut h, 375.0, 120.0);
        save(&h, "4-feed");
        h.state_mut().cad.session.cancel();
        h.run_steps(4);
        start(&mut h, "singleline.way");
        over(&mut h, 375.0, 120.0);
        save(&h, "4-way");
        h.state_mut().cad.session.cancel();
        h.run_steps(4);
        start(&mut h, "singleline.busbar");
        over(&mut h, 60.0, 60.0);
        save(&h, "5-busbar");
        h.state_mut().cad.session.cancel();
        h.run_steps(4);
        for (what, x, y) in
            [("6-motor-picked", 225.0, 77.5), ("7-cable-picked", 225.0, 90.0), ("8-busbar-picked", 255.0, 172.5), ("9-way-picked", 285.0, 95.0)]
        {
            pointer_to(&mut h, pos2(1000.0, 1000.0));
            click(&mut h, x, y);
            h.run_steps(20);
            save(&h, what);
        }
        h.state_mut().cad.session.cancel();
        h.run_steps(4);
    }
}
