//! How a single-line page is drawn and edited (`docs/user/single-line.md`).

use ecad_model::objects::single_line::Conductors;
use ecad_model::{AidId, CableId, DeviceId, PageId, Pt, RepresentationId, Subject};
use serde_json::{Value, json};

use super::{BREAKER, MOTOR, busbar, feed, page, path, symbol, symbols, texts};
use crate::common::{H, id};
use ecad_canvas::Input;
use ecad_canvas::geom::Vec2;

/// A busbar, a breaker under it and its motor, with a cable between them.
struct Feeder {
    h: H,
    page: PageId,
    busbar: AidId,
    breaker: Value,
    motor: Value,
    supply: AidId,
    cabled: Value,
}

fn feeder(seed: u64) -> Feeder {
    let mut h = H::new(seed);
    symbols(&mut h);
    let page = page(&mut h);
    let busbar = busbar(&mut h);
    let breaker = symbol(&mut h, BREAKER, (100., 180.), None);
    let motor = symbol(&mut h, MOTOR, (100., 100.), None);
    let supply = id(&feed(&mut h, (100., 220.), (100., 190.), json!({"conductors": "3+PE"})), "aid");
    let cabled = feed(&mut h, (100., 170.), (100., 110.), json!({"new_cable": {"cable_type": "H07RN-F 4G1.5"}, "conductors": "3+PE"}));
    h.check();
    Feeder { h, page, busbar, breaker, motor, supply, cabled }
}

fn device(v: &Value) -> DeviceId {
    id(v, "device")
}

fn item(h: &mut H, page: PageId, v: &Value) -> String {
    h.handle_of(page, id(v, "item")).hex()
}

#[test]
fn a_new_device_is_still_to_draw_and_is_drawn_as_the_same_one() {
    let Feeder { mut h, motor, .. } = feeder(0x2411);
    assert_eq!((motor["created"].clone(), motor["tag"].as_str().unwrap().starts_with("-M")), (json!(true), true));
    assert!(motor["message"].as_str().unwrap().contains("still to draw"));
    let d = device(&motor);
    let doc = h.doc();
    assert!(doc.representations_of(Subject::Device(d)).next().is_none() && doc.connection_points_of(d).next().is_none());
    let schematic = h.first_page();
    h.activate(schematic);
    h.run("place", json!({"symbol": "motor3", "device": d.hex(), "at": [100, 150]})).unwrap();
    let doc = h.doc();
    assert_eq!(doc.representations_of(Subject::Device(d)).count(), 1);
    assert_eq!(doc.single_line_symbols_of(d).len(), 1, "the same device in both pictures");
    h.check();
}

#[test]
fn a_feed_follows_what_it_ends_on() {
    let Feeder { mut h, page, busbar, breaker, supply, cabled, .. } = feeder(0x2412);
    let (on, cabled) = (item(&mut h, page, &breaker), id::<AidId>(&cabled, "aid"));
    h.run("move", json!({"handles": [on], "delta": [20, 0]})).unwrap();
    h.check();
    // The feed above keeps its place on the busbar, and both end on the breaker.
    let (up, down) = (path(&mut h, page, supply), path(&mut h, page, cabled));
    assert_eq!((up[0], *up.last().unwrap()), (Pt::new(100., 220.), Pt::new(120., 190.)));
    assert_eq!((down[0], *down.last().unwrap()), (Pt::new(120., 170.), Pt::new(100., 110.)));
    assert!(up.windows(2).chain(down.windows(2)).all(|w| w[0].x == w[1].x || w[0].y == w[1].y), "level and upright: {up:?} {down:?}");
    h.run("u", json!({})).unwrap();
    assert_eq!(path(&mut h, page, supply), [Pt::new(100., 220.), Pt::new(100., 190.)]);
    // With the busbar too.
    let doc = h.doc();
    let bar = ecad_electrical::single_line::busbars_on(&doc, page).find(|b| b.aid == busbar).unwrap().item;
    let bar = h.handle_of(page, bar).hex();
    h.run("move", json!({"handles": [bar], "delta": [0, 10]})).unwrap();
    assert_eq!(path(&mut h, page, supply)[0], Pt::new(100., 230.));
    h.check();
}

#[test]
fn the_texts_are_the_device_s_and_the_cable_s() {
    let Feeder { mut h, page, motor, cabled, .. } = feeder(0x2413);
    let (m, k) = (device(&motor), id::<CableId>(&cabled, "cable"));
    h.run("setprop", json!({"device": m.hex(), "key": "description", "value": "Feed pump"})).unwrap();
    h.run("setprop", json!({"device": m.hex(), "key": "tag", "value": "-M77"})).unwrap();
    h.run("setprop", json!({"cable": k.hex(), "key": "tag", "value": "-W88"})).unwrap();
    let all = texts(&mut h, page);
    for want in ["-M77", "Feed pump", "-W88", "H07RN-F 4G1.5", "Main busbar", "400/230 V"] {
        assert!(all.iter().any(|t| t.contains(want)), "{want} in {all:?}");
    }
    h.check();
}

/// The mark is read from the cores where they say what they are, and picked where they do not; never guessed.
#[test]
fn the_conductors_are_read_from_the_cable_type_or_picked() {
    let Feeder { mut h, cabled, .. } = feeder(0x2414);
    assert_eq!(cabled["conductors"], json!("3+PE"));
    let k: CableId = id(&cabled, "cable");
    let cores = |h: &mut H, list: Value| h.run("cableedit", json!({"cable": k.hex(), "set": {"cores": list}})).unwrap();
    cores(&mut h, json!("L1, L2, L3, N, PE"));
    let read = ecad_electrical::single_line::cable_conductors(&h.doc(), k);
    assert_eq!(read, Some(Conductors { lines: 3, neutral: true, earth: true }));
    cores(&mut h, json!("1, 2"));
    assert_eq!(ecad_electrical::single_line::cable_conductors(&h.doc(), k), None);
    let bad = h.run("singlelinefeed", json!({"from": [200, 220], "to": [100, 190], "conductors": "4+X"})).unwrap_err();
    assert!(bad.contains("3+N+PE"), "{bad}");
    h.check();
}

#[test]
fn what_goes_takes_what_hangs_on_it() {
    let Feeder { mut h, page, breaker, motor, supply, cabled, .. } = feeder(0x2415);
    let (b, k) = (device(&breaker), id::<CableId>(&cabled, "cable"));
    let count = |h: &mut H| h.doc().aids().len();
    assert_eq!(count(&mut h), 5);
    // A symbol erased takes its feeds, and its device stays.
    let on = item(&mut h, page, &breaker);
    h.run("erase", json!({"handles": [on]})).unwrap();
    assert_eq!(count(&mut h), 2, "the busbar and the motor");
    assert!(h.doc().devices().contains_key(&b) && h.doc().cables().contains_key(&k));
    h.check();
    h.run("u", json!({})).unwrap();
    assert_eq!(count(&mut h), 5);
    // A device deleted takes its symbols.
    h.run("devicedelete", json!({"device": b.hex()})).unwrap();
    assert_eq!(count(&mut h), 2);
    h.check();
    h.run("u", json!({})).unwrap();
    // A cable removed leaves a feed with no cable.
    h.run("cableremove", json!({"cable": k.hex()})).unwrap();
    assert_eq!(count(&mut h), 5);
    assert!(h.doc().single_lines_of(k).is_empty());
    h.check();
    h.run("u", json!({})).unwrap();
    assert_eq!(h.doc().single_lines_of(k).len(), 1);
    // A feed erased leaves the rest.
    let line = h.doc().representations_of(Subject::Aid(supply)).next().unwrap().1.items[0];
    let line = h.handle_of(page, line).hex();
    h.run("erase", json!({"handles": [line]})).unwrap();
    assert_eq!(count(&mut h), 4);
    assert!(h.doc().devices().contains_key(&device(&motor)));
    h.check();
}

#[test]
fn a_busbar_and_a_feed_are_edited_in_properties() {
    let Feeder { mut h, page, busbar, supply, cabled, .. } = feeder(0x2416);
    let set = |h: &mut H, a: AidId, key: &str, value: Value| h.run("setprop", json!({"aids": [a.hex()], "key": key, "value": value}));
    set(&mut h, busbar, "name", json!("Essential")).unwrap();
    set(&mut h, busbar, "supply", json!("24 V DC")).unwrap();
    let all = texts(&mut h, page);
    assert!(all.iter().any(|t| t.contains("Essential") && t.contains("24 V")), "{all:?}");
    assert!(set(&mut h, busbar, "supply", json!("a lot")).is_err());
    assert!(set(&mut h, busbar, "cable", json!("-W1")).is_err(), "a busbar is no cable");
    let k: CableId = id(&cabled, "cable");
    set(&mut h, supply, "cable", json!(k.hex())).unwrap();
    assert_eq!(h.doc().single_lines_of(k).len(), 2);
    set(&mut h, supply, "cable", Value::Null).unwrap();
    set(&mut h, supply, "conductors", json!("1+N+PE")).unwrap();
    assert_eq!(h.doc().single_lines_of(k).len(), 1);
    h.check();
}

#[test]
fn go_to_runs_both_ways_between_the_two_pictures() {
    let Feeder { mut h, page, motor, busbar, .. } = feeder(0x2417);
    let single: RepresentationId = id(&motor, "representation");
    let e = h.run("refgoto", json!({"source": single.hex()})).unwrap_err();
    assert!(e.contains("one of the two"), "{e}");
    let schematic = h.first_page();
    h.activate(schematic);
    let drawn = h.run("place", json!({"symbol": "motor3", "device": device(&motor).hex(), "at": [100, 150]})).unwrap();
    let drawn: RepresentationId = id(&drawn, "representation");
    let there = h.run("refgoto", json!({"source": single.hex()})).unwrap();
    assert_eq!((id::<PageId>(&there, "page"), id::<RepresentationId>(&there, "target")), (schematic, drawn));
    let back = h.run("refgoto", json!({"source": drawn.hex(), "target": single.hex()})).unwrap();
    assert_eq!((id::<PageId>(&back, "page"), id::<RepresentationId>(&back, "target")), (page, single));
    let bar = h.doc().representations_of(Subject::Aid(busbar)).next().unwrap().0;
    assert!(h.run("refgoto", json!({"source": bar.hex()})).is_err());
}

#[test]
fn a_copied_page_has_devices_of_its_own() {
    let Feeder { mut h, page, motor, cabled, .. } = feeder(0x2418);
    let (devices, cables) = (h.doc().devices().len(), h.doc().cables().len());
    let v = h.run("duplicatepage", json!({"page": page.hex()})).unwrap();
    let copy: PageId = id(&v, "page");
    let doc = h.doc();
    assert_eq!((doc.devices().len(), doc.cables().len()), (devices + 2, cables));
    assert_eq!(doc.single_line_symbols_of(device(&motor)).len(), 1);
    assert_eq!(doc.single_lines_of(id(&cabled, "cable")).len(), 1, "a cable runs once");
    let lines: Vec<_> = ecad_electrical::single_line::lines_on(&doc, copy).map(|l| l.path).collect();
    assert_eq!(lines.len(), 2);
    assert_eq!(ecad_electrical::single_line::busbars_on(&doc, copy).count(), 1);
    h.check();
}

#[test]
fn only_a_single_line_page_takes_them_and_a_feed_needs_two_ends() {
    let Feeder { mut h, page, motor, .. } = feeder(0x2419);
    let e = h.run("singlelinefeed", json!({"from": [100, 220], "to": [20, 20]})).unwrap_err();
    assert!(e.contains("starts and ends on"), "{e}");
    let e = h.run("singlelinefeed", json!({"from": [100, 220], "to": [200, 220], "via": [[100, 250], [200, 250]]})).unwrap_err();
    assert!(e.contains("starts where it ends"), "{e}");
    let (d, k) = (device(&motor).hex(), json!({"from": [150, 220], "to": [100, 110], "cable": "-W99"}));
    assert!(h.run("singlelinefeed", k).is_err(), "no such cable");
    assert!(h.run("singlelinesymbol", json!({"symbol": "motor3", "at": [20, 20], "device": d})).is_err(), "a symbol of the schematic");
    let first = h.first_page();
    h.activate(first);
    for (command, params) in
        [("singlelinesymbol", json!({"symbol": MOTOR, "at": [50, 50]})), ("singlelinebusbar", json!({"from": [0, 0], "to": [50, 0]}))]
    {
        let e = h.run(command, params).unwrap_err();
        assert!(e.contains("Single-line page"), "{e}");
    }
    h.activate(page);
    h.check();
}

#[test]
fn a_new_symbol_takes_the_location_of_the_box_it_is_put_in() {
    let mut h = H::new(0x241A);
    symbols(&mut h);
    page(&mut h);
    h.run("locationbox", json!({"corners": [[50, 50], [200, 150]], "location": "+CP1"})).unwrap();
    let d = device(&symbol(&mut h, MOTOR, (100., 100.), None));
    assert_eq!(ecad_electrical::locations::resolve(&h.doc(), d).value.as_deref(), Some("+CP1"));
    h.check();
}

/// Clicked and typed as a person does it, and each click of two is one step back.
#[test]
fn the_tools_draw_what_their_choice_says() {
    let mut h = H::new(0x241B);
    symbols(&mut h);
    let page = page(&mut h);
    let say = |h: &mut H, words: &[&str]| words.iter().for_each(|w| h.s.input(Input::Text((*w).into())).unwrap());
    let option = |h: &mut H, word: &str| h.s.input(Input::Keyword(word.into())).unwrap();
    let click = |h: &mut H, x: f64, y: f64| h.s.input(Input::Point(Vec2::new(x, y))).unwrap();
    h.s.start("singlelinebusbar").unwrap();
    option(&mut h, "Name");
    say(&mut h, &["Main"]);
    click(&mut h, 40., 220.);
    click(&mut h, 300., 221.);
    h.s.input(Input::Enter).unwrap();
    h.s.start("singlelinesymbol").unwrap();
    option(&mut h, "Symbol");
    say(&mut h, &["Motor, single-line"]);
    option(&mut h, "NewDevice");
    say(&mut h, &["-M7"]);
    click(&mut h, 100., 100.);
    h.s.input(Input::Enter).unwrap();
    let head = h.head();
    h.s.start("singlelinefeed").unwrap();
    // Nothing to start from there, so the next click is the first.
    let _ = h.s.input(Input::Point(Vec2::new(200., 20.)));
    click(&mut h, 100., 220.);
    h.s.input(Input::Cancel).unwrap();
    assert_eq!(h.head(), head, "Esc draws nothing");
    if h.s.running.is_none() {
        h.s.start("singlelinefeed").unwrap();
    }
    option(&mut h, "NewCable");
    say(&mut h, &["-W7"]);
    option(&mut h, "Conductors");
    say(&mut h, &["3+PE"]);
    click(&mut h, 150., 220.);
    click(&mut h, 150., 160.);
    click(&mut h, 100., 110.);
    h.s.input(Input::Enter).unwrap();
    let doc = h.doc();
    let bar = ecad_electrical::single_line::busbars_on(&doc, page).next().unwrap();
    assert_eq!((bar.from, bar.to), (Pt::new(40., 220.), Pt::new(300., 220.)), "drawn level");
    let feeds: Vec<_> = ecad_electrical::single_line::lines_on(&doc, page).collect();
    assert_eq!(feeds.len(), 1);
    assert_eq!((feeds[0].path[0], *feeds[0].path.last().unwrap()), (Pt::new(150., 220.), Pt::new(100., 110.)));
    let all = texts(&mut h, page);
    assert!(["-M07", "-W07", "Main"].iter().all(|w| all.iter().any(|t| t.contains(w))), "{all:?}");
    h.check();
}

/// On paper and in a DXF as on the screen.
#[test]
fn the_page_is_in_a_dxf_with_its_texts() {
    let Feeder { mut h, page, .. } = feeder(0x241C);
    h.activate(page);
    let folder = tempfile::tempdir().unwrap();
    h.run("exportdxf", json!({"folder": folder.path()})).unwrap();
    let files = std::fs::read_dir(folder.path()).unwrap().flatten();
    let all: String = files.map(|f| String::from_utf8_lossy(&std::fs::read(f.path()).unwrap()).into_owned()).collect();
    for want in ["Main busbar", "H07RN-F 4G1.5", "-W01", "-M01"] {
        assert!(all.contains(want), "{want}");
    }
}
