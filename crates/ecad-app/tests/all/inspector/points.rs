//! The Symbol level's Connection points on the demo project (docs/user/wires.md, "How many wires a point takes";
//! docs/user/power.md): how many wires each point takes and which side of a power supply it is on, and
//! whether the device has a polarity, set there.

use ecad_app::inspector;
use ecad_app::shell::cards::Card;
use ecad_model::connectivity::derive::connection_point_positions;
use ecad_model::{ConnectionPoint, ConnectionPointId, DeviceId, PointRole, Polarity, Subject};
use eframe::egui::{Key, Modifiers, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

use crate::common::ById;
use crate::pages::project_panel::{doc, head};
use crate::shell::on_the_demo::{H, demo};

const POINTS: &str = "ecad.inspector.points";
const HEADINGS: &str = "ecad.inspector.points.heading";

/// The device tagged `tag` selected by the symbol that shows its point `label`, with that point's row of the Symbol card opened.
fn points_of(h: &mut H, tag: &str, label: &str) -> DeviceId {
    h.set_size(vec2(1920.0, 1400.0));
    let d = doc(h);
    let c = d.components_tagged(tag)[0];
    let t = d.connection_points_of(c).find(|(_, x)| x.label.as_deref() == Some(label)).unwrap().0;
    let shows = |page| connection_point_positions(&d, page).into_iter().find(|(p, _, _)| *p == t);
    let rep = d.representations_of(Subject::Device(c)).find_map(|(_, r)| shows(r.page)).unwrap().1;
    h.state_mut().goto_symbols(&[rep]).unwrap();
    h.state_mut().open_inspector();
    for x in Card::SELECTION {
        h.state_mut().shell.state.card_open.open[x.index()] = x == Card::Symbol;
    }
    // The ticks folded away: the points in view.
    h.state_mut().settings.inspector.folded.set_folded("texts", false, true);
    h.run_steps(5);
    // What is set on the point, under its row.
    if h.query_by_id(&format!("{POINTS}.{label}.wires")).is_none() {
        h.get_by_id(&format!("{POINTS}.{label}")).click();
        h.run_steps(3);
    }
    c
}

fn point(h: &mut H, c: DeviceId, label: &str) -> (ConnectionPointId, ConnectionPoint) {
    doc(h).connection_points_of(c).find(|(_, x)| x.label.as_deref() == Some(label)).map(|(t, x)| (t, x.clone())).unwrap()
}

fn shown(h: &H, id: &str) -> String {
    h.get_by_id(id).accesskit_node().value().unwrap_or_default()
}

/// Type `n` over the wires the point `label` takes, and leave the field with Enter.
fn takes(h: &mut H, label: &str, n: &str) {
    let id = format!("{POINTS}.{label}.wires");
    h.get_by_id(&id).focus();
    h.run_steps(1);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.get_by_id(&id).type_text(n);
    h.run_steps(1);
    h.key_press(Key::Enter);
    h.run_steps(4);
}

fn rows(h: &H) -> Vec<inspector::PointRow> {
    h.state().settings.inspector.device.as_ref().expect("a device").points.clone()
}

/// Each point is one row, whatever the number of its wires, with the devices at their other ends: all of them and none twice.
/// A click on one goes to it.
#[test]
fn each_point_is_one_row_that_names_what_it_goes_to() {
    let (_tmp, mut h, _) = demo("point-rows");
    let d = doc(&mut h);
    let ends = |t: ConnectionPointId| -> std::collections::BTreeSet<String> {
        let far = d.ends_at(t).into_iter().flat_map(|(w, _)| d.wires()[&w].ends).filter(|x| *x != t);
        far.filter_map(|x| ecad_electrical::devices::tags::tag_of(&d, d.connection_points()[&x].device()?).map(String::from)).collect()
    };
    // The demo's point with the most devices on it, each side of a terminal counted by itself.
    let reps = d.representations().iter().filter(|(_, r)| d.pages().contains_key(&r.page) && !r.connection_points.is_empty());
    let (rep, most) = reps
        .filter_map(|(id, r)| {
            let Subject::Device(c) = r.subject else { return None };
            ecad_electrical::devices::tags::tag_of(&d, c)?;
            Some((*id, r.connection_points.keys().map(|t| ends(*t)).max_by_key(|n| n.len())?))
        })
        .max_by_key(|(_, n)| n.len())
        .unwrap();
    assert!(most.len() > 1, "a point with several devices: {most:?}");
    h.set_size(vec2(1920.0, 1400.0));
    h.state_mut().goto_symbols(&[rep]).unwrap();
    h.state_mut().open_inspector();
    crate::inspector::tabs::only(&mut h, Card::Symbol);
    h.state_mut().settings.inspector.folded.set_folded("texts", false, true);
    h.run_steps(5);
    let all = rows(&h);
    let head = h.state().settings.inspector.device.as_ref().unwrap().symbol_words.clone();
    assert!(all.iter().all(|p| head.matches(p.name.as_str()).count() == 1), "read once in the header too: {head}");
    let names: std::collections::BTreeSet<_> = all.iter().map(|p| &p.name).collect();
    assert_eq!(names.len(), all.len(), "each point once");
    let tags = |p: &inspector::PointRow| p.goes_to.iter().map(|n| n.words.rsplit_once(':').unwrap().0.to_string()).collect::<Vec<_>>();
    let row = all.iter().find(|p| most.iter().all(|t| tags(p).contains(t))).unwrap_or_else(|| panic!("{most:?} in {all:?}"));
    let once: std::collections::BTreeSet<_> = tags(row).into_iter().collect();
    assert_eq!(once.len(), row.goes_to.len(), "none twice: {:?}", row.goes_to);
    for (n, to) in row.goes_to.iter().enumerate() {
        let link = h.get_by_id(&format!("{POINTS}.{}.to.{n}", row.name));
        assert_eq!(link.accesskit_node().label().as_deref(), Some(to.words.as_str()));
    }
    let to = row.goes_to.iter().position(|n| n.rep.is_some_and(|r| r != rep)).expect("one that is drawn");
    h.get_by_id(&format!("{POINTS}.{}.to.{to}", row.name)).click();
    h.run_steps(5);
    let tag = h.state().settings.inspector.device.as_ref().unwrap().component.and_then(|c| ecad_electrical::devices::tags::tag_of(&d, c));
    assert_eq!(tag, Some(tags(row)[to].as_str()));
}

/// A point's label is ticked and placed in its own row, nowhere else on the card.
#[test]
fn a_points_label_is_ticked_in_its_row() {
    let (_tmp, mut h, _) = demo("point-label");
    points_of(&mut h, "-K01", "A1");
    let texts = |h: &H| h.state().settings.inspector.texts.as_ref().unwrap().rows.clone();
    let i = texts(&h).iter().position(|r| r.connection_point.is_some() && r.name == "A1").expect("A1's label");
    assert!(texts(&h)[i].shown);
    assert!(h.query_by_id(&format!("{}.{i}", inspector::POSITION)).is_some(), "its place");
    let before = head(&mut h);
    let tick = h.get_by_id(&format!("{}.{i}.show", inspector::POSITION));
    assert!(tick.accesskit_node().label().is_some_and(|l| l.starts_with("A1")));
    tick.click();
    h.run_steps(4);
    assert_eq!((texts(&h)[i].shown, head(&mut h)), (false, before + 1), "hidden, in one step");
}

/// A contact's labels are its own: the second contact of a relay ticks and places its 23 and 24, not the first one's 13 and 14.
#[test]
fn a_contacts_labels_are_its_own() {
    let (_tmp, mut h, _) = demo("contact-labels");
    points_of(&mut h, "-K01", "23");
    let labels = |h: &H| h.state().settings.inspector.texts.as_ref().unwrap().rows[1..].iter().map(|r| (r.name.clone(), r.shown)).collect::<Vec<_>>();
    assert_eq!(labels(&h), [("23".to_string(), true), ("24".to_string(), true)]);
    h.get_by_id(&format!("{}.1.show", inspector::POSITION)).click();
    h.run_steps(4);
    assert_eq!(labels(&h), [("23".to_string(), false), ("24".to_string(), true)]);
    // What a point goes to can always be gone to when it is drawn.
    assert!(rows(&h).iter().flat_map(|p| &p.goes_to).all(|n| n.rep.is_some()), "{:?}", rows(&h));
}

fn over_count(h: &mut H) -> usize {
    let v = h.state_mut().cad.run("checks", json!({"kinds": ["over-count"], "limit": 500})).unwrap();
    v["checks"].as_array().unwrap().len()
}

/// The supply's `+`: the wires on it stay, with their numbers, whatever it takes; Checks counts against what was set;
/// one undo puts it back, and the field follows.
#[test]
fn how_many_wires_a_point_takes_is_set_in_properties() {
    let (_tmp, mut h, _) = demo("point-takes");
    let c = points_of(&mut h, "-G01", "+");
    let (t, was) = point(&mut h, c, "+");
    let field = format!("{POINTS}.+.wires");
    assert_eq!(shown(&h, &field), was.accepts.get().to_string());
    let wires = doc(&mut h).wires().clone();
    let (landed, faults, before) = (doc(&mut h).ends_at(t).len(), over_count(&mut h), head(&mut h));
    assert!(landed > 0, "the demo's supply is wired");
    takes(&mut h, "+", "4");
    assert_eq!(head(&mut h), before + 1, "one step");
    let now = point(&mut h, c, "+");
    assert_eq!((now.0, now.1.accepts.get()), (t, 4), "the same point takes four");
    assert_eq!((now.1.role, now.1.label), (was.role, was.label.clone()), "nothing else about it changes");
    assert_eq!(*doc(&mut h).wires(), wires, "every wire stays as it was");
    assert_eq!(over_count(&mut h), faults);
    // Fewer than are on it: kept, and Checks says so. A third wire's worth is put on by two more devices.
    let (x, y) = {
        let d = doc(&mut h);
        let mut shown = d.representations_of(Subject::Device(c)).flat_map(|(_, r)| connection_point_positions(&d, r.page));
        let at = shown.find(|(p, _, _)| *p == t).unwrap().2;
        (at.x, at.y)
    };
    crate::common::points_at(h.state_mut(), &[(x + 200.0, y), (x + 200.0, y + 10.0)]);
    for line in [json!([[x, y], [x + 200.0, y]]), json!([[x, y], [x, y + 10.0], [x + 200.0, y + 10.0]])] {
        h.state_mut().cad.run("wire", json!({"points": line})).unwrap();
    }
    h.run_steps(3);
    assert!(doc(&mut h).ends_at(t).len() > 2, "a line of its own to each is a wire of its own");
    assert_eq!(over_count(&mut h), faults, "within what it takes");
    h.state_mut().cad.run("undo", json!({"count": 4})).unwrap();
    h.run_steps(4);
    assert_eq!(point(&mut h, c, "+").1, was, "undone");
    assert_eq!(shown(&h, &field), was.accepts.get().to_string(), "the field follows");
}

/// A number no point can take is refused under the list, and nothing is recorded.
#[test]
fn a_point_that_takes_no_wire_is_refused_where_it_was_typed() {
    let (_tmp, mut h, _) = demo("point-refused");
    points_of(&mut h, "-K01", "A1");
    let before = head(&mut h);
    for wrong in ["0", "many"] {
        takes(&mut h, "A1", wrong);
        assert_eq!(head(&mut h), before, "{wrong}");
        let said = h.get_by_id(&format!("{POINTS}.refusal")).accesskit_node().value().unwrap_or_default();
        assert!(said.contains(wrong), "{said}");
    }
    takes(&mut h, "A1", "3");
    assert_eq!(head(&mut h), before + 1);
    assert!(h.query_by_id(&format!("{POINTS}.refusal")).is_none(), "gone once it is right");
}

/// Which side a power supply's point is on is picked beside it; a coil passes no power on, so it is offered none.
#[test]
fn a_supplys_point_is_put_on_its_other_side_in_properties() {
    let (_tmp, mut h, _) = demo("point-side");
    let c = points_of(&mut h, "-G01", "+");
    let side = format!("{POINTS}.+.side");
    assert_eq!(point(&mut h, c, "+").1.role, Some(PointRole::Output));
    assert_eq!(shown(&h, &side), "Output");
    let before = head(&mut h);
    h.get_by_id(&side).click();
    h.run_steps(3);
    h.get_by_label("Supply side").click();
    h.run_steps(4);
    assert_eq!(point(&mut h, c, "+").1.role, Some(PointRole::Supply));
    assert_eq!((head(&mut h), shown(&h, &side).as_str()), (before + 1, "Supply side"));
    assert_eq!(point(&mut h, c, "+").1.polarity, Some(Polarity::Plus), "its polarity stays");
    points_of(&mut h, "-K01", "A1");
    assert!(h.query_by_id(&format!("{POINTS}.A1.wires")).is_some() && h.query_by_id(&format!("{POINTS}.A1.side")).is_none());
}

/// A device has the polarity its symbol says until a person switches it; the signs beside the points are to read.
#[test]
fn has_polarity_is_switched_in_properties() {
    use eframe::egui::accesskit::Toggled;
    use inspector::points::{AS_SYMBOL, HAS_POLARITY};
    let (_tmp, mut h, _) = demo("has-polarity");
    let on = |h: &H| h.get_by_id(HAS_POLARITY).accesskit_node().toggled() == Some(Toggled::True);
    points_of(&mut h, "-G01", "+");
    assert!(on(&h), "a supply works one way round");
    let c = points_of(&mut h, "-K01", "A1");
    assert!(!on(&h), "a plain coil works either way");
    let before = head(&mut h);
    for (press, own, shows) in [(HAS_POLARITY, Some(true), true), (AS_SYMBOL, None, false)] {
        h.get_by_id(press).click();
        h.run_steps(4);
        assert_eq!((doc(&mut h).devices().get(&c).unwrap().has_polarity, on(&h)), (own, shows));
    }
    assert_eq!(head(&mut h), before + 2, "one step each");
}

/// A heading is given over the points from one to another, changed in its row, and emptied to take it off.
#[test]
fn a_heading_is_put_over_a_group_of_points() {
    let (_tmp, mut h, _) = demo("point-heading");
    let c = points_of(&mut h, "-G01", "+");
    let over =
        |h: &mut H| -> Vec<String> { doc(h).connection_points_of(c).filter_map(|(_, x)| x.heading.as_ref().map(ToString::to_string)).collect() };
    let words = |h: &mut H, id: &str, text: &str| {
        h.get_by_id(id).focus();
        h.run_steps(1);
        h.key_press_modifiers(Modifiers::COMMAND, Key::A);
        if text.is_empty() {
            h.key_press(Key::Backspace)
        } else {
            h.get_by_id(id).type_text(text)
        }
        h.run_steps(1);
        h.key_press(Key::Enter);
        h.run_steps(4);
    };
    let all = h.state().settings.inspector.device.as_ref().unwrap().points.clone();
    assert!(all.len() > 1);
    words(&mut h, &format!("{HEADINGS}.new"), "Encoder");
    h.get_by_id(&format!("{HEADINGS}.add")).click();
    h.run_steps(4);
    assert_eq!(over(&mut h), vec!["Encoder"; all.len()], "from the first point to the last at first");
    let row = format!("{HEADINGS}.{}", all[0].name);
    assert_eq!(shown(&h, &row), "Encoder");
    words(&mut h, &row, "Brake");
    assert_eq!(over(&mut h), vec!["Brake"; all.len()]);
    words(&mut h, &row, "");
    assert!(over(&mut h).is_empty());
    assert!(h.query_by_id(&row).is_none());
}

/// A box with a heading over five of its points, on the page and in its card, for a person to look at (written only when
/// `ECAD_TESTER_SHOTS` names a folder).
#[test]
fn a_picture_of_a_heading_over_points() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    let deltas: crate::canvas::mouse::Deltas = std::sync::Arc::default();
    let (_t, mut h) = crate::plc::counts_on_the_demo::demo(deltas.clone());
    let run = |h: &mut H, command: &str, params: serde_json::Value| {
        let v = h.state_mut().cad.run(command, params).unwrap_or_else(|e| panic!("{command}: {e}"));
        h.run_steps(3);
        v
    };
    let page = run(&mut h, "newpage", json!({"title": "Drive"}));
    h.state_mut().show_page(ecad_model::PageId::parse(page["page"].as_str().unwrap()).unwrap()).unwrap();
    h.run_steps(3);
    let points: Vec<_> = (0..9)
        .map(|i| json!({"key": format!("{}", i + 1), "label": format!("{}", i + 1), "at": [-20 + 5 * i, -20]}))
        .chain([json!({"key": "L", "label": "L", "at": [-30, 5]}), json!({"key": "N", "label": "N", "at": [-30, 0]})])
        .collect();
    let body = json!([{"kind": "polyline", "vertices": [[-25, -15], [25, -15], [25, 15], [-25, 15]], "closed": true}]);
    let mut graphics = body.as_array().unwrap().clone();
    graphics.extend((0..9).map(|i| json!({"kind": "line", "a": [-20 + 5 * i, -20], "b": [-20 + 5 * i, -15]})));
    graphics.extend([5, 0].map(|y| json!({"kind": "line", "a": [-30, y], "b": [-25, y]})));
    run(
        &mut h,
        "symbolnew",
        json!({"name": "Drive", "key": "drive_box", "defaults": {"prefix": "U"}, "slots": [{"text": "tag", "at": [-27, 12], "h": "right", "v": "middle"}], "graphics": graphics, "points": points}),
    );
    let c = run(&mut h, "place", json!({"symbol": "drive_box", "at": [100, 100]}))["device"].clone();
    for (over, heading) in [(vec!["1", "2", "3", "4", "5"], "Encoder"), (vec!["6", "7", "8", "9"], "Motor"), (vec!["L", "N"], "Supply")] {
        run(&mut h, "pointheading", json!({"device": c, "points": over, "heading": heading}));
    }
    run(&mut h, "setprop", json!({"device": c, "key": "tag", "value": "-U77"}));
    points_of(&mut h, "-U77", "1");
    run(&mut h, "zoom", json!({"mode": "window", "p1": [50, 70], "p2": [150, 125]}));
    h.run_steps(20);
    let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("pin-headings.png"));
    for id in ["placement", "texts"] {
        h.state_mut().settings.inspector.folded.set_folded(id, false, true);
    }
    h.state_mut().settings.inspector.folded.set_folded("points", true, false);
    h.run_steps(8);
    let _ = crate::canvas::mouse::shot(&h, &deltas, &out.join("pin-headings-card.png"));
}

/// A point's test pulse is picked where its own settings are (docs/user/wires.md, "Test pulses"); a terminal's point, which only
/// passes a wire on, has no such row.
#[test]
fn a_points_test_pulse_is_picked_in_its_row() {
    let (_tmp, mut h, _) = demo("point-pulse");
    let made = h.state_mut().cad.run("place", json!({"symbol": "coil", "tag": "K91", "at": [40.0, 40.0]})).unwrap();
    let other = DeviceId::parse(made["device"].as_str().unwrap()).unwrap();
    h.state_mut().cad.run("testpulse", json!({"device": "-K91", "point": "A1", "use": "gives", "name": "T7"})).unwrap();
    let c = points_of(&mut h, "-K01", "A1");
    let id = format!("{POINTS}.A1.test_pulse");
    let pick = |h: &mut H, value: &str| {
        h.get_by_id(&id).click();
        h.run_steps(6);
        h.get_by_id(&format!("{id}.{value}")).click();
        h.run_steps(6);
    };
    let said = |h: &mut H| point(h, c, "A1").1.test_pulse.map(|p| (ecad_model::Word::word(p.pulse_use).to_string(), p.name.to_string(), p.from));
    pick(&mut h, "gives T1");
    assert_eq!(said(&mut h), Some(("gives".into(), "T1".into(), None)), "its own device's");
    pick(&mut h, &format!("expects T7 of {}", other.hex()));
    assert_eq!(said(&mut h), Some(("expects".into(), "T7".into(), Some(other))));
    let before = head(&mut h);
    pick(&mut h, "");
    assert_eq!((said(&mut h), head(&mut h)), (None, before + 1), "None takes it off, in one step");
    let strip = doc(&mut h).components_tagged("-X1")[0];
    let label = doc(&mut h).connection_points_of(strip).find_map(|(_, x)| x.label.clone()).unwrap().to_string();
    points_of(&mut h, "-X1", &label);
    assert!(h.query_by_id(&format!("{POINTS}.{label}.test_pulse")).is_none());
}
