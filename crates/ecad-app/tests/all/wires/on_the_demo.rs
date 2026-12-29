//! Wires drawn by the UI on the demo project (`ecad-demo` writes it): the Wire tool's Potential keyword, then
//! clicks; the wire carries the potential into the wire list, the Wires table and the label on the sheet. The tool
//! stays on after each wire until Esc, and a double-click ends a line with an open end.

use crate::common::ById;
use ecad_app::shell::ListsView;
use ecad_model::WireId;
use eframe::egui::Key;
use serde_json::json;

use crate::canvas::mouse::{button, prompt, screen, type_enter};
use crate::common::click;
use crate::pages::project_panel::{doc, ok};
use crate::shell::on_the_demo::{H, demo};

/// Page 1 of the demo with two coils placed clear of its drawing, -K09 at (150, 140) and -K10 at (180, 140) (A1 5
/// above, A2 5 below), and the view round them.
fn coils_on_page_one(h: &mut H) {
    ok(h, r#"place {"symbol":"coil","at":[150,140],"tag":"K09"}"#);
    ok(h, r#"place {"symbol":"coil","at":[180,140],"tag":"K10"}"#);
    h.state_mut().cad.run("zoom", json!({"mode": "window", "p1": [100, 110], "p2": [200, 190]})).unwrap();
    h.run_steps(3);
}

/// The Wire tool started from the strip, with potential `L1` chosen by its keyword.
fn wire_tool_with_l1(h: &mut H) {
    button(h, "Wire (W)");
    assert_eq!(h.state().cad.session.running.as_ref().map(|r| r.id.to_lowercase()), Some("wire".into()), "the Wire tool runs");
    type_enter(h, "P");
    assert!(prompt(h).starts_with("Potential for new wires"), "{}", prompt(h));
    type_enter(h, "L1");
}

/// Clicks at each model point in turn.
fn clicks(h: &mut H, at: &[(f64, f64)]) {
    for (x, y) in at {
        let p = screen(h, *x, *y);
        click(h, p);
    }
}

/// The wires not in `before`.
fn new_wires(h: &mut H, before: &std::collections::BTreeSet<WireId>) -> Vec<WireId> {
    doc(h).wires().keys().filter(|w| !before.contains(w)).copied().collect()
}

/// `wire` is in the wire list with potential L1 and the L1 wire type's colour and size, Wiring ▸ Wires groups it
/// under L1, and its label on the sheet shows L1.
fn carries_l1(h: &mut H, wire: WireId) {
    let row = h.state_mut().cad.run("wirelist", json!({})).unwrap();
    let rows = row["rows"].as_array().cloned().unwrap_or_default();
    let r = rows.iter().find(|r| r.to_string().contains(&wire.hex())).unwrap_or_else(|| panic!("the wire is listed: {row}"));
    assert_eq!(r["potential"].as_str(), Some("L1"), "{r}");
    assert_eq!(r["colour"].as_str(), Some("BN"), "the L1 type's colour: {r}");
    assert!(r["cross_section"].as_str().is_some_and(|s| s.starts_with("2.5")), "the L1 type's size: {r}");
    h.state_mut().show_project_tab(ListsView::Wires);
    h.run_steps(6);
    let w = &h.state().dialogs.reports.as_ref().unwrap().wires;
    assert_eq!(w.table.view.group_by(), Some(ecad_app::wires::list::POTENTIAL));
    let k = w.source.ids.iter().position(|c| *c == wire).expect("the Wires table lists it");
    assert_eq!(w.source.rows.text(k, "Potential"), "L1");
    let d = doc(h);
    let label = ecad_model::connectivity::wiring::label_with(&d, wire, None, None, true).map(|l| l.text).unwrap_or_default();
    assert!(label.contains("L1"), "the sheet label shows the potential: {label:?}");
}

/// Wire tool, Potential, `L1`, then -K09:A2 and -K10:A2: the wire carries L1 everywhere it is shown.
#[test]
fn a_potential_chosen_in_the_wire_tool_reaches_the_lists_and_the_sheet() {
    let (_tmp, mut h, _) = demo("m1");
    coils_on_page_one(&mut h);
    let before = doc(&mut h).wires().keys().copied().collect();
    wire_tool_with_l1(&mut h);
    clicks(&mut h, &[(150.0, 135.0), (180.0, 135.0)]);
    let new = new_wires(&mut h, &before);
    assert_eq!(new.len(), 1, "one wire drawn: {:?}", h.state().cad.session.log.iter().rev().take(3).collect::<Vec<_>>());
    carries_l1(&mut h, new[0]);
}

/// Wire tool, Potential, `L1`, a free point then -K09:A1 (a line with a free end, no wire yet), then from that free
/// end on to -K10:A1: the wire that forms carries L1.
#[test]
fn a_potential_chosen_for_a_free_line_reaches_the_wire_it_becomes() {
    let (_tmp, mut h, _) = demo("m1f");
    coils_on_page_one(&mut h);
    let before = doc(&mut h).wires().keys().copied().collect();
    wire_tool_with_l1(&mut h);
    clicks(&mut h, &[(120.0, 170.0), (150.0, 145.0)]);
    assert!(new_wires(&mut h, &before).is_empty(), "a line with a free end carries no wire");
    // Back to auto, so only the line can give the wire its potential.
    button(&mut h, "Wire (W)");
    type_enter(&mut h, "P");
    type_enter(&mut h, "auto");
    clicks(&mut h, &[(120.0, 170.0), (180.0, 145.0)]);
    let new = new_wires(&mut h, &before);
    assert_eq!(new.len(), 1, "the wire forms: {:?}", h.state().cad.session.log.iter().rev().take(3).collect::<Vec<_>>());
    carries_l1(&mut h, new[0]);
}

/// Wire tool: -K09:A2 to -K10:A2 (the next wire starts at -K10:A2; a double-click there drops that start), then
/// -K09:A1 to -K10:A1 in the same run (the tool stays on after each wire), then a double-click on a free point ends a
/// line there with an open end, and leaving the tool with a line begun says it was dropped.
#[test]
fn the_wire_tool_stays_on_until_esc_and_a_double_click_ends_a_free_line() {
    let (_tmp, mut h, _) = demo("b1");
    coils_on_page_one(&mut h);
    let before = doc(&mut h).wires().keys().copied().collect();
    let routes = doc(&mut h).routes().len();
    button(&mut h, "Wire (W)");
    clicks(&mut h, &[(150.0, 135.0), (180.0, 135.0)]);
    assert!(prompt(&h).starts_with("Specify next point"), "the next wire starts on -K10:A2: {}", prompt(&h));
    clicks(&mut h, &[(180.0, 135.0)]);
    assert!(prompt(&h).starts_with("Specify first point of wire"), "a double-click there drops that start: {}", prompt(&h));
    clicks(&mut h, &[(150.0, 145.0), (165.0, 170.0), (180.0, 145.0), (180.0, 145.0)]);
    assert_eq!(new_wires(&mut h, &before).len(), 2, "two wires in one run");
    // A double-click on a free point: the line ends there.
    clicks(&mut h, &[(105.0, 155.0), (105.0, 125.0), (105.0, 125.0)]);
    assert!(prompt(&h).starts_with("Specify first point of wire"), "the double-click ended the line: {}", prompt(&h));
    assert_eq!(doc(&mut h).routes().len(), routes + 3, "the free line is kept");
    // Another tool with a line begun: the line is dropped, and that is said.
    clicks(&mut h, &[(110.0, 120.0), (130.0, 120.0)]);
    h.state_mut().cad.session.cancel();
    h.run_steps(2);
    assert!(h.state().cad.session.running.is_none(), "the tool is left");
    let said = h.state().cad.session.log.iter().rev().take(3).cloned().collect::<Vec<_>>();
    assert!(said.iter().any(|l| l.starts_with("The line not finished was dropped")), "{said:?}");
    assert_eq!(doc(&mut h).routes().len(), routes + 3, "nothing drawn for the dropped line");
}

/// While a line is being drawn, Potential offers the project's potentials in the tool card's list; picking
/// `24V` there gives the wire being drawn 24V.
#[test]
fn a_potential_is_picked_from_the_list_while_drawing() {
    use egui_kittest::kittest::{NodeT, Queryable};
    let (_tmp, mut h, _) = demo("b2chips");
    coils_on_page_one(&mut h);
    let before = doc(&mut h).wires().keys().copied().collect();
    button(&mut h, "Wire (W)");
    clicks(&mut h, &[(150.0, 135.0)]);
    // The Potential chip stays where it was when the pointer moves onto it from the page.
    let potential_chip =
        |h: &H| h.query_all_by_label("Potential").rfind(|n| n.accesskit_node().role() == eframe::egui::accesskit::Role::Button).unwrap().rect();
    let still = potential_chip(&h);
    crate::common::pointer_to(&mut h, still.center());
    assert_eq!(potential_chip(&h), still, "the chip stays under the mouse");
    // The intent line's chips: its keywords, shown in its text, and the last buttons of their name (the ribbon,
    // above it, may have a button of the same name).
    let chip = |h: &H, label: &str| h.state().intent_text().split_whitespace().any(|w| w == label);
    let click_chip = |h: &mut H, label: &str| {
        let at = h.query_all_by_label(label).rfind(|n| n.accesskit_node().role() == eframe::egui::accesskit::Role::Button).unwrap().rect();
        crate::common::click(h, at.center());
    };
    assert!(chip(&h, "Potential"), "Potential is offered while drawing: {}", h.state().intent_text());
    click_chip(&mut h, "Potential");
    assert!(prompt(&h).starts_with("Potential for new wires"), "{}", prompt(&h));
    for p in ["auto", "24V", "0V", "L1"] {
        assert!(chip(&h, p), "{p} is offered: {}", h.state().intent_text());
    }
    h.get_by_id("ecad.tool_card.options").click();
    h.run_steps(4);
    h.get_by_label("24V").click();
    h.run_steps(4);
    clicks(&mut h, &[(180.0, 135.0)]);
    let new = new_wires(&mut h, &before);
    assert_eq!(new.len(), 1);
    assert_eq!(
        {
            let d = doc(&mut h);
            d.wires()[&new[0]].potential.map(|p| d.settings().wiring.potential_name(p))
        }
        .as_deref(),
        Some("24V")
    );
}

/// Power on the demo: the power supply -G01 feeds the 24 V side, so the coil -K01 and the lamp -H01 on page 2,
/// reached over the demo's 24V and 0V continuations, are among its loads (through the branches it feeds).
#[test]
fn power_finds_the_loads_on_the_24v_side_of_the_demos_power_supply() {
    let (_tmp, mut h, _) = demo("m2");
    let (mut loads, mut todo, mut seen) = (Vec::new(), vec!["-G01".to_string()], Vec::new());
    while let Some(s) = todo.pop() {
        let r = h.state_mut().cad.run("power", json!({ "source": s })).unwrap();
        for l in r["loads"].as_array().into_iter().flatten() {
            let d = l["device"].as_str().unwrap_or_default().to_string();
            if l["branch"].as_bool() == Some(true) {
                todo.push(d);
            } else {
                loads.push(d);
            }
        }
        seen.push(r);
    }
    for want in ["-K01", "-H01"] {
        assert!(loads.iter().any(|l| l.starts_with(want)), "{want} under -G01: {seen:?}");
    }
}

/// A line with a free end, drawn on page 2 of the demo with L1, is shown in Properties as a line: its potential, its two ends, and how it becomes a wire. Typing another
/// potential there changes the line, in one step.
#[test]
fn a_free_line_shows_its_potential_in_properties_and_takes_another() {
    use eframe::egui::{self, Key};
    let (_tmp, mut h, _) = demo("b3line");
    let page2 = doc(&mut h).page_order()[1];
    h.state_mut().show_page(page2).unwrap();
    h.run_steps(3);
    // A line in free space on page 2, with L1.
    let r = h.state_mut().cad.run("wire", json!({"points": [[160, 100], [180, 100]], "potential": "L1"})).unwrap();
    let r = ecad_model::RouteId::parse(r["route"].as_str().unwrap()).unwrap();
    assert_eq!(
        {
            let d = doc(&mut h);
            d.routes()[&r].potential.map(|p| d.settings().wiring.potential_name(p))
        }
        .as_deref(),
        Some("L1")
    );
    let handle = {
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        p.read(&mut t.cad.session, |p, _| {
            let (_, item, _) = ecad_electrical::wires::routes::route_item(p.ledger.document(), r).unwrap();
            p.pages[&page2].map.item(item).unwrap()
        })
        .unwrap()
    };
    h.state_mut().cad.session.set_selection(vec![handle]);
    h.run_steps(4);
    let view = h.state().props.lock().unwrap().view.clone();
    let s = view.sections.first().expect("a section, not nothing to show");
    assert_eq!(s.title, "ECAD · LINE");
    let row = |k: &str| s.rows.iter().find(|x| x.key == k).map(|x| x.value.clone()).unwrap_or_default();
    assert_eq!(row("potential"), "L1");
    assert_eq!((row("from").as_str(), row("to").as_str()), ("open end", "open end"), "{:?}", s.rows);
    let before = crate::pages::project_panel::head(&mut h);
    h.get_by_id("ecad.props.line.potential").focus();
    h.run_steps(1);
    h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
    h.get_by_id("ecad.props.line.potential").type_text("L2");
    h.run_steps(1);
    h.key_press(Key::Enter);
    h.run_steps(4);
    assert_eq!(crate::pages::project_panel::head(&mut h), before + 1, "one step");
    assert_eq!(
        {
            let d = doc(&mut h);
            d.routes()[&r].potential.map(|p| d.settings().wiring.potential_name(p))
        }
        .as_deref(),
        Some("L2")
    );
}

/// The Wire tool draws square: from -K09:A2 (under the coil) to a point further across than up, the line leaves A2
/// straight down first, as across first would run along the coil's edge; to a point further up than across the
/// vertical leg comes first; Undo takes back a click and the corner it put in.
#[test]
fn wires_are_drawn_orthogonally_with_the_corner_picked_by_the_mouse() {
    use ecad_model::Pt;
    let (_tmp, mut h, _) = demo("b1ortho");
    coils_on_page_one(&mut h);
    button(&mut h, "Wire (W)");
    clicks(&mut h, &[(150.0, 135.0)]);
    // The preview before the click: two legs, not one slanted line.
    let to = screen(&h, 185.0, 120.0);
    crate::common::pointer_to(&mut h, to);
    let cursor = h.state().cad.canvas.cursor.unwrap();
    let legs = h.state().cad.session.preview(cursor).iter().filter(|e| matches!(e.kind, ecad_canvas::doc::EntityKind::Line(_))).count();
    assert_eq!(legs, 2, "the preview shows the corner");
    clicks(&mut h, &[(185.0, 120.0), (185.0, 120.0)]);
    let line = |h: &mut H, from: Pt| doc(h).routes().values().find(|r| r.points.first() == Some(&from)).map(|r| r.points.clone());
    assert_eq!(line(&mut h, Pt::new(150.0, 135.0)), Some(vec![Pt::new(150.0, 135.0), Pt::new(150.0, 120.0), Pt::new(185.0, 120.0)]));
    // Further up than across: the vertical leg first; Undo takes the click and its corner.
    clicks(&mut h, &[(150.0, 145.0), (140.0, 170.0)]);
    assert!(prompt(&h).contains("Enter: end the line here"), "two points or more: {}", prompt(&h));
    type_enter(&mut h, "U");
    assert!(prompt(&h).starts_with("Specify next point or"), "back to the first point alone: {}", prompt(&h));
    clicks(&mut h, &[(140.0, 170.0), (140.0, 170.0)]);
    assert_eq!(line(&mut h, Pt::new(150.0, 145.0)), Some(vec![Pt::new(150.0, 145.0), Pt::new(150.0, 170.0), Pt::new(140.0, 170.0)]));
}

/// One label rule on the demo's page 1: number, potential, size, colour; the potential left out when the number came
/// from its sequence (its kind says so); the number never dropped. A wire with no potential shows its number alone;
/// set to 24V it is renumbered in 24V's sequence and says so; a fixed 11 on 24V shows `11 24V`.
#[test]
fn the_label_rule_combines_number_potential_size_and_colour_the_same_way() {
    use ecad_model::objects::wire::NumberKind;
    let (_tmp, mut h, _) = demo("b3label");
    coils_on_page_one(&mut h);
    let page = doc(&mut h).page_order()[0];
    let label = |h: &mut H, w: WireId| {
        let d = doc(h);
        ecad_engine::wires::draw::labels_on_page(&d, page).into_iter().find(|l| l.conductor == w).map(|l| l.text).unwrap_or_default()
    };
    let wire = |h: &mut H, from: (f64, f64), to: (f64, f64)| {
        let r = h.state_mut().cad.run("wire", json!({"points": [[from.0, from.1], [to.0, to.1]]})).unwrap();
        WireId::parse(r["wire"].as_str().unwrap()).unwrap()
    };
    // No potential: the number alone.
    let a = wire(&mut h, (150.0, 135.0), (180.0, 135.0));
    let number = doc(&mut h).wires()[&a].number_text().unwrap().to_string();
    assert_eq!(label(&mut h, a), number, "no potential, no size or colour: the number alone");
    // Set to 24V: renumbered in 24V's sequence, said in words; the label does not repeat 24V.
    let r = h.state_mut().cad.run("potential", json!({"wire": a.hex(), "value": "24V"})).unwrap();
    let now = doc(&mut h).wires()[&a].number.clone().unwrap();
    assert_eq!(now.kind, NumberKind::AutoFrom(ecad_model::naming::text::Text::new("24V").unwrap()), "the kind is stored with the number");
    assert!(now.text.as_str().starts_with("24V-"), "{}", now.text);
    assert_eq!(r["message"].as_str(), Some(format!("Wire {number} is now {}: 24V wires are numbered in 24V's own sequence.", now.text).as_str()));
    assert_eq!(label(&mut h, a), format!("{}  0.5  BU", now.text));
    // A fixed 11 on 24V: the number kept, the potential said.
    let b = wire(&mut h, (150.0, 145.0), (180.0, 145.0));
    ok(&mut h, &format!(r#"wirenumber {{"wire":"{}","value":"11"}}"#, b.hex()));
    ok(&mut h, &format!(r#"potential {{"wire":"{}","value":"24V"}}"#, b.hex()));
    assert_eq!(doc(&mut h).wires()[&b].number.as_ref().map(|n| n.kind.clone()), Some(NumberKind::Fixed));
    assert_eq!(label(&mut h, b), "11 24V  0.5  BU");
}

/// Wire tool on the demo's page 1: a free point below and left of the power supply -G01, then its L point on top of its
/// body. The wire goes round -G01, never through it, and the next wire starts at L; Enter ends the tool.
#[test]
fn a_wire_to_a_point_on_the_far_side_of_a_body_goes_round_it_and_the_next_starts_there() {
    let (_tmp, mut h, _) = demo("round");
    let d = doc(&mut h);
    let page = d.page_order()[0];
    let g01 = d.components_tagged("-G01")[0];
    let (l, at) = d
        .connection_points_of(g01)
        .find(|(_, x)| x.label.as_ref().is_some_and(|n| n == "L"))
        .and_then(|(t, _)| {
            let at = ecad_model::connectivity::derive::connection_point_positions(&d, page).into_iter().find(|(x, _, _)| *x == t)?.2;
            Some((t, at))
        })
        .expect("-G01:L on page 1");
    let (lo, hi) = ecad_electrical::wires::placing::body_of(&d, page, l).expect("-G01's body");
    assert!((at.y - hi.y).abs() < 1e-6, "L is on top of the body");
    h.state_mut().cad.run("zoom", json!({"mode": "window", "p1": [lo.x - 60.0, lo.y - 60.0], "p2": [hi.x + 30.0, hi.y + 30.0]})).unwrap();
    h.run_steps(3);
    let before = doc(&mut h).routes().keys().copied().collect::<std::collections::BTreeSet<_>>();
    button(&mut h, "Wire (W)");
    clicks(&mut h, &[(lo.x - 40.0, lo.y - 40.0), (at.x, at.y)]);
    let d = doc(&mut h);
    let new: Vec<_> = d.routes().iter().filter(|(r, _)| !before.contains(r)).map(|(_, r)| r.points.clone()).collect();
    assert_eq!(new.len(), 1, "one line drawn: {:?}", h.state().cad.session.log.iter().rev().take(3).collect::<Vec<_>>());
    // No run passes through the body: every point of every run strictly inside it would be.
    let inside = |p: ecad_model::Pt| p.x > lo.x + 0.1 && p.x < hi.x - 0.1 && p.y > lo.y + 0.1 && p.y < hi.y - 0.1;
    for w in new[0].windows(2) {
        for k in 1..20 {
            let t = f64::from(k) / 20.0;
            let p = ecad_model::Pt::new(w[0].x + (w[1].x - w[0].x) * t, w[0].y + (w[1].y - w[0].y) * t);
            assert!(!inside(p), "the run {:?}–{:?} passes through -G01: {:?}", w[0], w[1], new[0]);
        }
    }
    assert!(prompt(&h).starts_with("Specify next point"), "the next wire starts at -G01:L: {}", prompt(&h));
    type_enter(&mut h, "");
    assert!(h.state().cad.session.running.is_none(), "Enter there ends the tool");
}

/// A terminal whose wire ends in a continuation names it as its destination in the terminal plan; a continuation
/// with a counterpart shows the counterpart's reference instead.
#[test]
fn a_strip_terminal_wired_to_a_continuation_shows_its_name_as_the_destination() {
    let (_tmp, mut h, _) = demo("strip-cont");
    let page2 = doc(&mut h).page_order()[1];
    h.state_mut().show_page(page2).unwrap();
    h.run_steps(3);
    let run = |h: &mut H, id: &str, p: serde_json::Value| h.state_mut().cad.run(id, p).unwrap();
    run(&mut h, "place", json!({"symbol": "coil", "at": [170, 120], "tag": "K09"}));
    run(&mut h, "wire", json!({"points": [[170, 115], [170, 85]]}));
    run(&mut h, "place", json!({"symbol": "continuation", "at": [170, 85], "name": "K06"}));
    h.run_steps(3);
    let r = run(&mut h, "terminalblocks", json!({"type": "x2", "level": "1", "from": [160, 100], "to": [180, 100]}));
    let strip = r["strip"].as_str().unwrap().to_string();
    let targets = |h: &mut H| -> Vec<Option<String>> {
        let plan = run(h, "stripplan", json!({"strip": strip}));
        let row = plan["strips"][0]["rows"].as_array().unwrap().iter().find(|r| r["level"] == 1).cloned().unwrap();
        row["clamps"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|c| c.as_array().cloned().unwrap_or_default())
            .map(|c| c["target"].as_str().map(str::to_string))
            .collect()
    };
    let t = targets(&mut h);
    assert!(t.iter().flatten().any(|x| x.contains("K06")), "the continuation's name is a destination: {t:?}");
    // The same name on another page, at a coil: the wire now runs to that coil, whose reference wins.
    let page3 = doc(&mut h).page_order()[2];
    h.state_mut().show_page(page3).unwrap();
    h.run_steps(3);
    run(&mut h, "place", json!({"symbol": "coil", "at": [170, 80], "tag": "K11"}));
    run(&mut h, "wire", json!({"points": [[170, 85], [170, 95]]}));
    run(&mut h, "place", json!({"symbol": "continuation", "at": [170, 95], "name": "K06"}));
    h.run_steps(3);
    let t = targets(&mut h);
    assert!(
        t.iter().flatten().any(|x| x.starts_with("-K11")) && !t.iter().flatten().any(|x| x.contains("K06")),
        "a counterpart's reference wins: {t:?}"
    );
}

/// Turning core numbering on and off: the kept wire rows (updated commit by commit) say at once whether each cable
/// core takes a wire number, as a fresh build does, with no wire edit in between.
#[test]
fn the_kept_wire_rows_follow_core_numbering_as_a_fresh_build_does() {
    let (_tmp, mut h, _) = demo("number-cores");
    let rows = |h: &mut H| {
        let p = h.state().project().cloned().unwrap();
        let kept = p.configure(&mut h.state_mut().cad.session, |p| p.reports().wires().into_iter().cloned().collect::<Vec<_>>()).unwrap();
        let d = doc(h);
        let fresh: Vec<_> =
            ecad_electrical::reports::kept::ReportModels::build_with(&d, &ecad_engine::styles::draw::LOOK).wires().into_iter().cloned().collect();
        let cores = kept.iter().filter(|r| ecad_model::connectivity::wiring::is_core(&d, r.conductor)).map(|r| r.takes_number).collect::<Vec<_>>();
        (kept, fresh, cores)
    };
    let (kept, fresh, cores) = rows(&mut h);
    assert_eq!(kept, fresh);
    assert!(!cores.is_empty() && cores.iter().all(|t| !t), "the demo's cores take no number: {cores:?}");
    for (value, takes) in [("yes", true), ("no", false)] {
        ok(&mut h, &format!(r#"setdefault {{"key":"wiring.number_cores","value":"{value}"}}"#));
        let (kept, fresh, cores) = rows(&mut h);
        assert_eq!(kept, fresh, "number_cores {value}");
        assert!(cores.iter().all(|t| *t == takes), "number_cores {value}: {cores:?}");
    }
}

/// A label shows its net's potential after the number only when the number does not already begin with it: a
/// hand-set `24V-00` reads as it is typed, as a generated one does; a plain `11` still shows the potential.
#[test]
fn a_fixed_number_that_begins_with_its_potential_does_not_print_it_twice() {
    let (_tmp, mut h, _) = demo("fixed-label");
    let d = doc(&mut h);
    let w = d
        .wires()
        .iter()
        .find(|(id, _)| {
            let conn = d.connectivity();
            conn.net_of_conductor(**id)
                .and_then(|n| conn.net(n))
                .is_some_and(|n| ecad_model::connectivity::wiring::net_potential(&d, n).name.as_deref() == Some("24V"))
        })
        .map(|(id, _)| *id)
        .expect("a 24V wire in the demo");
    let label = |h: &mut H, v: &str| {
        h.state_mut().cad.run("wirenumber", json!({"wire": w.hex(), "value": v})).unwrap();
        let d = doc(h);
        ecad_model::connectivity::wiring::label(&d, w).expect("a label").number
    };
    assert_eq!(label(&mut h, "24V-00"), "24V-00", "a number that begins with the potential stands alone");
    assert!(label(&mut h, "900").ends_with("24V"), "a number that does not still shows its potential");
}

/// Two nets of the demo given one number: `merge` joins them with a continuation pair, which needs a free wire end
/// on each net. Nets whose wires all run between two connection points have none, so the choice is not offered and
/// the reason is the real one, not "draw a continuation there".
#[test]
fn merging_two_nets_is_only_offered_where_an_arrow_can_land() {
    let (_tmp, mut h, _) = demo("merge-reason");
    let d = doc(&mut h);
    let conn = d.connectivity();
    let mut seen = std::collections::BTreeSet::new();
    let mut picks = Vec::new();
    for id in d.wires().keys() {
        if let Some(n) = conn.net_of_conductor(*id)
            && let Some(net) = conn.net(n)
            && ecad_model::connectivity::wiring::net_potential(&d, net).name.as_deref() == Some("24V")
            && seen.insert(n)
        {
            picks.push(*id);
        }
    }
    let run = |h: &mut H, w: ecad_model::WireId, merge: bool| {
        let mut p = json!({"wire": w.hex(), "value": "24V-77"});
        if merge {
            p["conflict"] = json!("merge");
        }
        h.state_mut().cad.run("wirenumber", p).map_err(|e| e.to_string())
    };
    run(&mut h, picks[0], false).unwrap();
    let asked = run(&mut h, picks[1], false).unwrap_err();
    assert!(asked.contains("not \"merge\"") && asked.contains("free wire end"), "the offer says why merge is out: {asked}");
    let merged = run(&mut h, picks[1], true).unwrap_err();
    assert!(merged.contains("free wire end") && !merged.contains("draw a continuation"), "{merged}");
}

/// A wire's label can be placed along its own wire (`textplace` kind `wire_label`, `at` a page point): it stays on the
/// wire, moves along it, and `reset` gives it back to the automatic place.
#[test]
fn a_wire_label_is_moved_along_its_wire_and_stays_on_it() {
    use ecad_model::Pt;
    let (_tmp, mut h, _) = demo("label-along");
    let d = doc(&mut h);
    let page = d.page_order()[0];
    let mut labels = ecad_engine::wires::draw::labels_on_page(&d, page);
    labels.sort_by_key(|l| (l.conductor, l.rep));
    // A label on a wire long enough to move along.
    let (l, route) = labels
        .iter()
        .find_map(|l| {
            let r = d.routes_on(page).find(|r| d.representations_of(ecad_model::Subject::Route(*r)).any(|(rid, _)| rid == l.rep))?;
            let route = d.routes().get(&r)?.clone();
            let len = route.along(l.at)?.1;
            (len > 40.0).then(|| (l.clone(), (r, route)))
        })
        .expect("a wire label on a long wire");
    let (rid, route) = route;
    let dist = |route: &ecad_model::Route, p: Pt| -> f64 {
        route
            .points
            .windows(2)
            .map(|w| {
                let (a, b) = (w[0], w[1]);
                let len2 = (b.x - a.x).powi(2) + (b.y - a.y).powi(2);
                let t = if len2 > 0.0 { (((p.x - a.x) * (b.x - a.x) + (p.y - a.y) * (b.y - a.y)) / len2).clamp(0.0, 1.0) } else { 0.0 };
                Pt::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t).dist(p)
            })
            .fold(f64::INFINITY, f64::min)
    };
    let before_s = route.along(l.at).unwrap().0;
    let len = route.along(l.at).unwrap().1;
    // Ask for a place a third of the wire further on (or back).
    let target_s = if before_s + len / 3.0 < len { before_s + len / 3.0 } else { before_s - len / 3.0 };
    let (_, _, want) = route.point_at(target_s).expect("a point on the wire");
    h.state_mut().cad.run("textplace", json!({"representation": l.rep.hex(), "kind": "wire_label", "at": [want.x, want.y]})).unwrap();
    let d = doc(&mut h);
    let moved =
        ecad_engine::wires::draw::labels_on_page(&d, page).into_iter().find(|x| x.conductor == l.conductor && x.rep == l.rep).expect("the label");
    let r2 = d.routes().get(&rid).unwrap();
    let s = r2.along(moved.at).unwrap().0;
    assert!((s - target_s).abs() < 3.0, "the label moved to {target_s:.1} mm along the wire, it is at {s:.1}");
    assert!((s - before_s).abs() > len / 6.0, "it moved along the wire");
    assert!((dist(r2, moved.at) - dist(&route, l.at)).abs() < 3.0, "it stays as close to the wire as before");
    // Reset: back to the automatic place.
    h.state_mut().cad.run("textplace", json!({"representation": l.rep.hex(), "kind": "wire_label", "reset": true})).unwrap();
    let d = doc(&mut h);
    assert!(d.routes().get(&rid).unwrap().label_at.is_empty(), "reset clears the stored place");
    let back = ecad_engine::wires::draw::labels_on_page(&d, page).into_iter().find(|x| x.conductor == l.conductor && x.rep == l.rep).unwrap();
    assert!(back.at.dist(l.at) < 1e-6, "the automatic place is back");
}

/// A wire label picked and dragged along the canvas lands on its wire at the place it was dropped: one step, and it
/// stays on the wire.
#[test]
fn dragging_a_wire_label_moves_it_along_its_wire() {
    use crate::canvas::mouse::screen;
    use crate::common::click;
    let (_tmp, mut h, _) = demo("label-drag");
    let d = doc(&mut h);
    let page = d.page_order()[0];
    let mut labels = ecad_engine::wires::draw::labels_on_page(&d, page);
    labels.sort_by_key(|l| (l.conductor, l.rep));
    let (l, route, rid) = labels
        .iter()
        .find_map(|l| {
            let r = d.routes_on(page).find(|r| d.representations_of(ecad_model::Subject::Route(*r)).any(|(rid, _)| rid == l.rep))?;
            let route = d.routes().get(&r)?.clone();
            (route.along(l.at)?.1 > 40.0).then(|| (l.clone(), route, r))
        })
        .expect("a wire label on a long wire");
    h.state_mut().cad.run("zoom", json!({"mode": "window", "p1": [l.at.x - 40.0, l.at.y - 30.0], "p2": [l.at.x + 40.0, l.at.y + 30.0]})).unwrap();
    h.run_steps(3);
    let s0 = route.along(l.at).unwrap();
    let to_s = if s0.0 + 15.0 < s0.1 { s0.0 + 15.0 } else { s0.0 - 15.0 };
    let (_, _, want) = route.point_at(to_s).unwrap();
    // Pick the label (a click on its text), then move it as a drag does: by the distance to the place on the wire.
    let on = screen(&h, l.at.x, l.at.y + l.height / 2.0);
    click(&mut h, on);
    let picked: Vec<u64> = h.state().cad.session.selection().iter().map(|x| x.0).collect();
    assert!(!picked.is_empty(), "the click picks the label");
    let before = crate::canvas::mouse::head(&mut h);
    ok(&mut h, &format!("move {{\"handles\":{},\"delta\":[{},{}]}}", serde_json::to_string(&picked).unwrap(), want.x - l.at.x, want.y - l.at.y));
    assert_eq!(crate::canvas::mouse::head(&mut h), before + 1, "one change: the label's place");
    h.run_steps(2);
    let d = doc(&mut h);
    let s = d.routes().get(&rid).and_then(|r| r.label_at.first().copied());
    assert!(s.is_some_and(|s| (s - to_s).abs() < 4.0), "the label was dropped near {to_s:.1} mm along its wire: {s:?}");
}

/// How far beside a wire on x = 170 or 200 text `at` stands.
fn beside_the_wire(at: ecad_model::Pt) -> f64 {
    (at.x - 170.0).abs().min((at.x - 200.0).abs())
}

/// The page-2 coil with an arrow named `name` above it, the wire running down from the arrow's tip to the coil;
/// returns the route's id.
fn wire_from_an_arrows_tip(h: &mut H, page: ecad_model::PageId, tag: &str, name: &str) -> ecad_model::RouteId {
    let run = |h: &mut H, id: &str, p: serde_json::Value| h.state_mut().cad.run(id, p).unwrap();
    run(h, "place", json!({"symbol": "coil", "at": [170, 100], "tag": tag}));
    run(h, "place", json!({"symbol": "continuation", "at": [170, 130], "name": name}));
    run(h, "wire", json!({"points": [[170, 125], [170, 105]]}));
    h.run_steps(3);
    let d = doc(h);
    d.routes_on(page)
        .find(|r| d.routes()[r].points.first().is_some_and(|p| (p.x - 170.0).abs() < 0.01 && (p.y - 125.0).abs() < 0.01))
        .expect("the wire's route")
}

/// An arrow at the top of a wire that runs down points down onto the wire: the wire lands on the arrow's tip, the arrow
/// is not turned about, and the net reads as one with its partner on another page.
#[test]
fn a_wire_landed_on_an_arrows_tip_is_one_net_with_its_partner() {
    let (_tmp, mut h, _) = demo("arrow-tip");
    let (page2, page3) = (doc(&mut h).page_order()[1], doc(&mut h).page_order()[2]);
    h.state_mut().show_page(page3).unwrap();
    h.run_steps(3);
    let other = wire_from_an_arrows_tip(&mut h, page3, "K11", "K06");
    h.state_mut().show_page(page2).unwrap();
    h.run_steps(3);
    let route = wire_from_an_arrows_tip(&mut h, page2, "K09", "K06");
    let d = doc(&mut h);
    let r = &d.routes()[&route];
    let t = r.ends[0].point().expect("the wire lands on a connection point");
    assert!(d.connection_points()[&t].owner.aid().is_some(), "the point is the arrow's");
    let (rid, _) = d.representations_of(ecad_model::Subject::Aid(d.connection_points()[&t].owner.aid().unwrap())).next().unwrap();
    let item = d.representations()[&rid].items[0];
    let ecad_model::ItemKind::Symbol(inst) = &d.items()[&item].kind else { panic!("a symbol") };
    assert_eq!(inst.placement.rotation.0, 0.0, "the arrow was not turned");
    // Its other end's text stands behind the arrow: it ends where the wire meets the arrow, beside the wire and not on it.
    let a = ecad_electrical::continuations::arrow(&d, rid).unwrap();
    assert_eq!(a.direction, ecad_electrical::continuations::Direction::Up);
    let mut places = ecad_electrical::references::devices::places::Places::new(&d);
    let parts = ecad_electrical::continuations::parts_on_page_measured(&d, &mut places, page2, &ecad_engine::styles::draw::LOOK);
    let text = parts
        .iter()
        .filter(|p| p.rep == rid)
        .find_map(|p| match &p.shape {
            ecad_electrical::references::devices::table::Shape::Text { at, halign, .. } => Some((*at, *halign)),
            _ => None,
        })
        .expect("the arrow's reference text");
    let (text, side) = text;
    let wire_top = r.points.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max);
    assert!((text.y - wire_top).abs() < 1e-6, "the text ends where the wire meets the arrow: {text:?} vs the wire's top {wire_top}");
    assert_eq!(side, ecad_electrical::references::devices::table::HAlign::Right, "it reads up to the arrow, not over it");
    assert!(beside_the_wire(text) > 0.5, "beside the wire: {text:?}");
    assert!(ecad_model::connectivity::wire_order::wire_of_route(&d, route).is_some(), "the wire runs through the arrow to its partner's coil");
    let _ = other;
}

/// An arrow placed with `tip` at a wire's start points into the wire: its head, not its tail, is at `at`, so a wire
/// drawn from `at` lands on the tip and the arrow is not turned away; without `tip` the tail is at `at`.
#[test]
fn an_arrow_placed_by_its_tip_points_into_the_wire_that_starts_there() {
    use ecad_electrical::continuations::Direction;
    let (_tmp, mut h, _) = demo("arrow-by-tip");
    let page2 = doc(&mut h).page_order()[1];
    h.state_mut().show_page(page2).unwrap();
    h.run_steps(3);
    let run = |h: &mut H, id: &str, p: serde_json::Value| h.state_mut().cad.run(id, p).unwrap();
    run(&mut h, "place", json!({"symbol": "coil", "at": [170, 100], "tag": "K09"}));
    // The arrow first, then the wire from the place the arrow points at.
    run(&mut h, "place", json!({"symbol": "continuation", "at": [170, 125], "tip": true, "name": "K06"}));
    run(&mut h, "wire", json!({"points": [[170, 125], [170, 105]]}));
    h.run_steps(3);
    let d = doc(&mut h);
    let route = d.routes_on(page2).find(|r| d.routes()[r].points.first().is_some_and(|p| (p.y - 125.0).abs() < 0.01)).expect("the wire");
    let t = d.routes()[&route].ends[0].point().expect("the wire lands on a point");
    let owner = d.connection_points()[&t].owner.aid().expect("the arrow's point");
    assert_eq!(d.connection_points()[&t].key.as_ref(), Some(&ecad_model::PointKey::def("2")), "on its tip");
    let (rid, _) = d.representations_of(ecad_model::Subject::Aid(owner)).next().unwrap();
    let a = ecad_electrical::continuations::arrow(&d, rid).unwrap();
    assert_eq!(a.placement.rotation.0, 0.0, "pointing down into the wire (rotation 0), not turned away");
    assert_eq!(a.direction, Direction::Up, "its text goes up, past its tail, off the wire");
    assert!(a.placement.origin.y > 125.0 + 1.0, "its tail is above the wire's start: {:?}", a.placement.origin);
}

/// A wire lands on the tail or the tip of an arrow, never both: a second wire on the other place is refused in words,
/// and the arrow keeps its one wire.
#[test]
fn a_second_wire_on_the_other_place_of_an_arrow_is_refused() {
    let (_tmp, mut h, _) = demo("arrow-twice");
    let page2 = doc(&mut h).page_order()[1];
    h.state_mut().show_page(page2).unwrap();
    h.run_steps(3);
    wire_from_an_arrows_tip(&mut h, page2, "K09", "K06");
    let before = doc(&mut h).routes_on(page2).count();
    let err = h.state_mut().cad.run("wire", json!({"points": [[170, 130], [170, 150]]})).expect_err("the tail has the tip's wire already");
    let said = err.to_string();
    assert!(said.contains("already has a wire") && said.contains("tip"), "{said}");
    h.run_steps(2);
    assert_eq!(doc(&mut h).routes_on(page2).count(), before, "nothing was drawn");
}

/// A file that holds wires on both places of an arrow (written past the commands) is told by Checks, and the row goes
/// when the second wire is lifted off.
#[test]
fn checks_list_an_arrow_with_wires_on_both_its_places() {
    let (_tmp, mut h, _) = demo("arrow-checks");
    let page2 = doc(&mut h).page_order()[1];
    h.state_mut().show_page(page2).unwrap();
    h.run_steps(3);
    let first = wire_from_an_arrows_tip(&mut h, page2, "K09", "K06");
    let d = doc(&mut h);
    let tip = d.routes()[&first].ends[0].point().unwrap();
    let aid = d.connection_points()[&tip].owner.aid().unwrap();
    let tail = d.connection_points_of(aid).map(|(t, _)| t).find(|t| *t != tip).unwrap();
    let rows = |h: &mut H| h.state_mut().cad.run("checks", json!({"kinds": ["arrow-landed-twice"]})).unwrap()["total"].as_u64().unwrap();
    assert_eq!(rows(&mut h), 0);
    // A second line, then its end set onto the tail by hand.
    let v = h.state_mut().cad.run("wire", json!({"points": [[190, 130], [190, 150]]})).unwrap();
    let id = v["route"].as_str().unwrap().to_string();
    let rid = ecad_model::RouteId(u128::from_str_radix(id.rsplit('-').next().unwrap_or(&id), 16).unwrap());
    let cfg = |h: &mut H, to: Option<ecad_model::ConnectionPointId>| {
        let p = h.state().project().cloned().unwrap();
        p.configure(&mut h.state_mut().cad.session, |p| {
            let before = p.ledger.document().routes()[&rid].clone();
            let mut after = before.clone();
            after.ends[0] = to.map_or(ecad_model::RouteEnd::Free, ecad_model::RouteEnd::Point);
            p.ledger.commit(ecad_model::Author::User, "by hand", vec![ecad_model::Op::ModifyRoute { id: rid, before, after }]).unwrap();
            // Past the commands, what is kept is built from the document, as an open does.
            let now = p.ledger.document().clone();
            p.views_mut().rebuild(&now);
        })
        .unwrap();
        h.run_steps(2);
    };
    cfg(&mut h, Some(tail));
    assert_eq!(rows(&mut h), 1, "wires on the tip and the tail");
    cfg(&mut h, None);
    assert_eq!(rows(&mut h), 0, "lifted off again");
}

/// A wire's label is placed through the JSON form alone, naming the wire or its line (no representation id needed), and
/// a call that names none or two of them is refused in words.
#[test]
fn a_wire_label_is_placed_by_the_wires_or_the_lines_id() {
    let (_tmp, mut h, _) = demo("label-by-id");
    let page2 = doc(&mut h).page_order()[1];
    h.state_mut().show_page(page2).unwrap();
    h.run_steps(3);
    let run = |h: &mut H, id: &str, p: serde_json::Value| h.state_mut().cad.run(id, p);
    run(&mut h, "place", json!({"symbol": "coil", "at": [240, 130], "tag": "K21"})).unwrap();
    run(&mut h, "place", json!({"symbol": "coil", "at": [240, 60], "tag": "K22"})).unwrap();
    let w = run(&mut h, "wire", json!({"points": [[240, 125], [240, 65]]})).unwrap();
    let (route, wire) = (w["route"].as_str().unwrap().to_string(), w["wire"].as_str().expect("the line carries a wire").to_string());
    let y_of = |v: &serde_json::Value| v["at"][1].as_f64().unwrap();
    let by_route = run(&mut h, "textplace", json!({"kind": "wire_label", "route": route, "at": [240, 90]})).unwrap();
    assert!(by_route["stored"] == json!(true) && (y_of(&by_route) - 90.0).abs() < 3.0, "{by_route}");
    let by_wire = run(&mut h, "textplace", json!({"kind": "wire_label", "wire": wire, "at": [240, 110]})).unwrap();
    assert!((y_of(&by_wire) - 110.0).abs() < 3.0 && y_of(&by_wire) > y_of(&by_route), "the wire's label moved along: {by_wire}");
    let reset = run(&mut h, "textplace", json!({"kind": "wire_label", "wire": wire, "reset": true})).unwrap();
    assert_eq!(reset["stored"], json!(false), "{reset}");
    for bad in [json!({"kind": "wire_label", "at": [240, 90]}), json!({"kind": "wire_label", "wire": wire, "route": route, "at": [240, 90]})] {
        let e = run(&mut h, "textplace", bad).expect_err("one of representation, route and wire only").to_string();
        assert!(e.contains("one of"), "{e}");
    }
}

/// An arrow placed on the free end of a wire that runs on the way the arrow points lies along its wire: its other end's
/// text stands behind the arrow beside the wire, and its group's caption goes past the tail (the free end).
#[test]
fn an_arrow_lying_along_its_wire_puts_its_caption_past_the_free_end() {
    let (_tmp, mut h, _) = demo("arrow-along");
    let page2 = doc(&mut h).page_order()[1];
    h.state_mut().show_page(page2).unwrap();
    h.run_steps(3);
    let run = |h: &mut H, id: &str, p: serde_json::Value| h.state_mut().cad.run(id, p).unwrap();
    run(&mut h, "place", json!({"symbol": "coil", "at": [170, 100], "tag": "K09"}));
    run(&mut h, "place", json!({"symbol": "coil", "at": [200, 100], "tag": "K10"}));
    // Each wire first, with a free end at the top; the arrow is placed on that end, pointing down along the wire.
    run(&mut h, "wire", json!({"points": [[170, 105], [170, 130]]}));
    run(&mut h, "wire", json!({"points": [[200, 105], [200, 130]]}));
    for x in [170, 200] {
        run(&mut h, "place", json!({"symbol": "continuation", "at": [x, 130], "name": "K06", "caption": "230Vac"}));
    }
    h.run_steps(3);
    let d = doc(&mut h);
    let mut places = ecad_electrical::references::devices::places::Places::new(&d);
    let parts = ecad_electrical::continuations::parts_on_page_measured(&d, &mut places, page2, &ecad_engine::styles::draw::LOOK);
    let texts = |place: bool| -> Vec<ecad_model::Pt> {
        let of = parts.iter().filter(|p| (p.index == ecad_electrical::continuations::REF_INDEX) == place);
        of.filter_map(|p| match &p.shape {
            ecad_electrical::references::devices::table::Shape::Text { at, .. } if (at.x - 170.0).abs() < 40.0 && at.y > 100.0 => Some(*at),
            _ => None,
        })
        .collect()
    };
    let (places, captions) = (texts(true), texts(false));
    assert_eq!(places.len(), 2, "each arrow has its place: {places:?}");
    assert!(places.iter().all(|p| (p.y - 125.0).abs() < 1e-6 && beside_the_wire(*p) > 0.5), "behind the arrow, beside its wire: {places:?}");
    assert!(!captions.is_empty() && captions.iter().all(|p| p.y >= 130.0), "past the wires' free ends: {captions:?}");
}

/// An arrow's reference text is placed like a device's tag: `textplace` kind tag with an anchor puts it beside the
/// arrow, `shown: false` hides it, `reset` gives the automatic place back.
#[test]
fn an_arrows_reference_text_is_placed_like_a_tag() {
    let (_tmp, mut h, _) = demo("arrow-text");
    let page2 = doc(&mut h).page_order()[1];
    h.state_mut().show_page(page2).unwrap();
    h.run_steps(3);
    let run = |h: &mut H, id: &str, p: serde_json::Value| h.state_mut().cad.run(id, p);
    run(&mut h, "place", json!({"symbol": "coil", "at": [170, 100], "tag": "K09"})).unwrap();
    run(&mut h, "wire", json!({"points": [[170, 105], [170, 130]]})).unwrap();
    let placed = run(&mut h, "place", json!({"symbol": "continuation", "at": [170, 130], "name": "K06"})).unwrap();
    // Its other end, on page 3, so there is a reference to show.
    let page3 = doc(&mut h).page_order()[2];
    h.state_mut().show_page(page3).unwrap();
    run(&mut h, "place", json!({"symbol": "coil", "at": [170, 100], "tag": "K11"})).unwrap();
    run(&mut h, "wire", json!({"points": [[170, 105], [170, 130]]})).unwrap();
    run(&mut h, "place", json!({"symbol": "continuation", "at": [170, 130], "name": "K06"})).unwrap();
    h.state_mut().show_page(page2).unwrap();
    h.run_steps(3);
    let rep = placed["representation"].as_str().unwrap().to_string();
    let rid = ecad_model::RepresentationId(u128::from_str_radix(rep.rsplit('-').next().unwrap_or(&rep), 16).unwrap());
    let text = |h: &mut H| {
        let d = doc(h);
        let mut places = ecad_electrical::references::devices::places::Places::new(&d);
        ecad_electrical::continuations::parts_on_page_measured(&d, &mut places, page2, &ecad_engine::styles::draw::LOOK)
            .into_iter()
            .filter(|p| p.rep == rid)
            .find_map(|p| match p.shape {
                ecad_electrical::references::devices::table::Shape::Text { at, .. } => Some(at),
                _ => None,
            })
    };
    let auto = text(&mut h).expect("the automatic reference text");
    assert!((auto.y - 125.0).abs() < 1e-6 && beside_the_wire(auto) > 0.5, "automatic: behind the arrow, beside the wire: {auto:?}");
    run(&mut h, "textplace", json!({"representation": rep, "kind": "tag", "anchor": "e"})).unwrap();
    let beside = text(&mut h).expect("placed");
    assert!(beside.x > 170.0 && beside.y > 125.0 && beside.y < 130.0, "an east anchor puts it beside the arrow itself: {beside:?}");
    run(&mut h, "textplace", json!({"representation": rep, "kind": "tag", "shown": false})).unwrap();
    assert!(text(&mut h).is_none(), "hidden");
    run(&mut h, "textplace", json!({"representation": rep, "kind": "tag", "reset": true})).unwrap();
    run(&mut h, "textplace", json!({"representation": rep, "kind": "tag", "shown": true})).unwrap();
    let back = text(&mut h).expect("shown again");
    assert!((back.y - auto.y).abs() < 1e-6, "reset gives the automatic place back: {back:?} vs {auto:?}");
}

/// Switching an arrow's symbol (`setprop` key `symbol`) keeps its aid, its points, its landing, its name and so its
/// partner and its net.
#[test]
fn switching_an_arrows_symbol_keeps_its_partner_and_its_net() {
    let (_tmp, mut h, _) = demo("arrow-switch");
    let (page2, page3) = (doc(&mut h).page_order()[1], doc(&mut h).page_order()[2]);
    h.state_mut().show_page(page3).unwrap();
    h.run_steps(3);
    wire_from_an_arrows_tip(&mut h, page3, "K11", "K06");
    h.state_mut().show_page(page2).unwrap();
    h.run_steps(3);
    let route = wire_from_an_arrows_tip(&mut h, page2, "K09", "K06");
    let d = doc(&mut h);
    let tip = d.routes()[&route].ends[0].point().unwrap();
    let aid = d.connection_points()[&tip].owner.aid().unwrap();
    let points: Vec<_> = d.connection_points_of(aid).map(|(t, _)| t).collect();
    let (rid, r) = d.representations_of(ecad_model::Subject::Aid(aid)).next().unwrap();
    let item = r.items[0];
    let def_of = |d: &ecad_model::Document| match &d.items()[&item].kind {
        ecad_model::ItemKind::Symbol(i) => i.definition,
        _ => panic!("a symbol"),
    };
    let before = def_of(&d);
    h.state_mut().cad.run("setprop", json!({"aids": [aid.hex()], "key": "symbol", "value": "continuation_filled"})).unwrap();
    let d = doc(&mut h);
    assert_ne!(def_of(&d), before, "the arrow is drawn with the other symbol");
    assert_eq!(d.connection_points_of(aid).map(|(t, _)| t).collect::<Vec<_>>(), points, "same points");
    assert_eq!(d.routes()[&route].ends[0].point(), Some(tip), "still landed where it was");
    assert_eq!(d.continuations_named("K06").len(), 2, "still paired by name");
    assert!(ecad_model::connectivity::wire_order::wire_of_route(&d, route).is_some(), "the wire still runs through to the partner");
    assert!(ecad_electrical::continuations::arrow(&d, rid).is_some());
    // And back.
    h.state_mut().cad.run("setprop", json!({"aids": [aid.hex()], "key": "symbol", "value": "continuation"})).unwrap();
    assert_eq!(def_of(&doc(&mut h)), before);
}

/// The definition an arrow is drawn with.
fn arrow_definition(h: &mut H, placed: &serde_json::Value) -> ecad_model::DefinitionId {
    let d = doc(h);
    let rep = placed["representation"].as_str().unwrap();
    let rid = ecad_model::RepresentationId(u128::from_str_radix(rep.rsplit('-').next().unwrap_or(rep), 16).unwrap());
    match &d.items()[&d.representations()[&rid].items[0]].kind {
        ecad_model::ItemKind::Symbol(i) => i.definition,
        _ => panic!("a symbol"),
    }
}

/// `place {symbol: continuation}` draws the project's choice of arrow (`continuation.symbol`), `continuation_open` and
/// `continuation_filled` name the built-in heads, and a project symbol made as a continuation is chosen by its key too.
#[test]
fn the_project_chooses_the_arrow_symbol_and_a_place_can_override_it() {
    let (_tmp, mut h, _) = demo("arrow-symbols");
    let page2 = doc(&mut h).page_order()[1];
    h.state_mut().show_page(page2).unwrap();
    h.run_steps(3);
    let run = |h: &mut H, id: &str, p: serde_json::Value| h.state_mut().cad.run(id, p);
    let open = run(&mut h, "place", json!({"symbol": "continuation", "at": [100, 100], "name": "A1"})).unwrap();
    let open_def = arrow_definition(&mut h, &open);
    let filled = run(&mut h, "place", json!({"symbol": "continuation_filled", "at": [110, 100], "name": "A1"})).unwrap();
    let filled_def = arrow_definition(&mut h, &filled);
    assert_ne!(open_def, filled_def, "two heads, two symbols");
    run(&mut h, "setdefault", json!({"key": "continuation.symbol", "value": "continuation_filled"})).unwrap();
    let chosen = run(&mut h, "place", json!({"symbol": "continuation", "at": [120, 100], "name": "A1"})).unwrap();
    assert_eq!(arrow_definition(&mut h, &chosen), filled_def, "the project's choice");
    let forced = run(&mut h, "place", json!({"symbol": "continuation_open", "at": [130, 100], "name": "A1"})).unwrap();
    assert_eq!(arrow_definition(&mut h, &forced), open_def, "a place can override the choice");
    // A project symbol made as a continuation can be chosen too; one without the arrow's two points cannot.
    run(
        &mut h,
        "symbolnew",
        json!({
            "name": "My arrow", "key": "myarrow",
            "graphics": [{"kind": "line", "a": [0, 0], "b": [0, -5]}, {"kind": "polyline", "vertices": [[-2, -2], [0, -5], [2, -2]], "closed": false}],
            "points": [{"key": "1", "label": "1", "at": [0, 0]}, {"key": "2", "label": "2", "at": [0, -5]}], "slots": [{"text": "tag", "at": [3, -2]}], "defaults": {"prefix": "X"},
        }),
    )
    .unwrap();
    let mine = run(&mut h, "place", json!({"symbol": "myarrow", "at": [140, 100], "name": "A1"})).unwrap();
    let mine_def = arrow_definition(&mut h, &mine);
    assert!(![open_def, filled_def].contains(&mine_def), "drawn with the project's own symbol");
    run(&mut h, "symbolnew", json!({"name": "Not an arrow", "key": "notarrow", "graphics": [{"kind": "line", "a": [0, 0], "b": [0, -5]}], "points": [{"key": "1", "label": "1", "at": [0, 0]}], "slots": [{"text": "tag", "at": [3, -2]}], "defaults": {"prefix": "X"}}))
        .unwrap();
    // Placed, it is an ordinary device symbol, not an arrow.
    let plain = run(&mut h, "place", json!({"symbol": "notarrow", "at": [150, 100]})).unwrap();
    assert_eq!(plain["placed"], json!("project_symbol"));
    let aid = open["aid"].as_str().unwrap();
    run(&mut h, "setprop", json!({"aids": [aid], "key": "symbol", "value": "myarrow"})).unwrap();
    assert_eq!(arrow_definition(&mut h, &open), mine_def, "switched to the project's symbol");
    let e = run(&mut h, "setprop", json!({"aids": [aid], "key": "symbol", "value": "notarrow"})).expect_err("refused").to_string();
    assert!(e.contains("no reference arrow's symbol") || e.contains("two connection points"), "{e}");
}

/// A group caption with a line break (`\n`, typed or real) prints as separate lines, one under the other.
#[test]
fn a_caption_with_a_line_break_prints_as_separate_lines() {
    use ecad_electrical::references::devices::table::Shape;
    use ecad_engine::references::draw::devices::parts_on_page;
    let (_tmp, mut h, _) = demo("caption-lines");
    let page = doc(&mut h).page_order()[1];
    h.state_mut().show_page(page).unwrap();
    h.run_steps(3);
    let run = |h: &mut H, p: serde_json::Value| h.state_mut().cad.run("place", p).unwrap();
    // Typed as backslash-n, as on the command line, and as a real break.
    run(&mut h, json!({"symbol": "continuation", "at": [100, 100], "name": "RF1", "caption": "To RF GEN\\n[PROFIBUS]"}));
    run(&mut h, json!({"symbol": "continuation", "at": [105, 100], "name": "RF2", "caption": "To RF GEN\n[PROFIBUS]"}));
    let d = doc(&mut h);
    let lines: Vec<(String, f64)> = parts_on_page(&d, page)
        .into_iter()
        .filter(|p| p.index >= 4)
        .filter_map(|p| match p.shape {
            Shape::Text { value, at, .. } => Some((value, at.y)),
            _ => None,
        })
        .collect();
    let find = |t: &str| lines.iter().filter(|(v, _)| v == t).map(|(_, y)| *y).collect::<Vec<_>>();
    // Different captions' runs: each caption string is its own run, so each prints its two lines.
    assert!(!find("To RF GEN").is_empty() && !find("[PROFIBUS]").is_empty(), "two separate lines: {lines:?}");
    assert!(find("To RF GEN")[0] > find("[PROFIBUS]")[0], "the second line is under the first (pointing down): {lines:?}");
}

/// A caption on two arrows on one line, one pointing each way (in and out of a box), prints once, turned to run along
/// the line, beside it and between the arrows; arrows side by side keep their one flat caption under the run.
#[test]
fn a_caption_on_a_pair_of_arrows_on_one_line_prints_once_along_the_line() {
    use ecad_electrical::references::devices::table::Shape;
    use ecad_engine::references::draw::devices::parts_on_page;
    let (_tmp, mut h, _) = demo("caption-pair");
    let page = doc(&mut h).page_order()[1];
    h.state_mut().show_page(page).unwrap();
    h.run_steps(3);
    let run = |h: &mut H, p: serde_json::Value| h.state_mut().cad.run("place", p).unwrap();
    let a = run(&mut h, json!({"symbol": "continuation", "at": [100, 150], "name": "ISO", "caption": "Isolation Valve"}));
    let b = run(&mut h, json!({"symbol": "continuation", "at": [100, 110], "rotation": 180, "name": "ISO", "caption": "Isolation Valve"}));
    let _ = (a, b);
    let d = doc(&mut h);
    let texts: Vec<(String, f64, f64, f64)> = parts_on_page(&d, page)
        .into_iter()
        .filter(|p| p.index >= 4)
        .filter_map(|p| match p.shape {
            Shape::Text { value, at, rotation, .. } => Some((value, at.x, at.y, rotation)),
            _ => None,
        })
        .collect();
    let caps: Vec<_> = texts.iter().filter(|t| t.0.contains("Isolation")).collect();
    assert_eq!(caps.len(), 1, "one caption for the pair: {texts:?}");
    let c = caps[0];
    assert!(c.3 != 0.0, "turned to follow the arrows: {c:?}");
    assert!(c.1 > 100.0, "beside the line, not on it: {c:?}");
    assert!(c.2 > 110.0 && c.2 < 150.0, "between the two arrows: {c:?}");
}

/// An arrow's tip is where its symbol's pin `2` is, not a fixed distance: a longer project arrow ends further on.
#[test]
fn an_arrows_tip_is_where_its_symbols_second_pin_is() {
    let (_tmp, mut h, _) = demo("arrow-tip-pin");
    let page = doc(&mut h).page_order()[1];
    h.state_mut().show_page(page).unwrap();
    h.run_steps(3);
    let run = |h: &mut H, id: &str, p: serde_json::Value| h.state_mut().cad.run(id, p).unwrap();
    run(
        &mut h,
        "symbolnew",
        json!({
            "name": "Long arrow", "key": "longarrow",
            "graphics": [{"kind": "line", "a": [0, 0], "b": [0, -10]}],
            "points": [{"key": "1", "label": "1", "at": [0, 0]}, {"key": "2", "label": "2", "at": [0, -10]}],
            "slots": [{"text": "tag", "at": [3, -2]}], "defaults": {"prefix": "X"},
        }),
    );
    let short = run(&mut h, "place", json!({"symbol": "continuation", "at": [100, 100], "name": "T1"}));
    let long = run(&mut h, "place", json!({"symbol": "longarrow", "at": [120, 100], "name": "T1"}));
    let tip_y = |h: &mut H, placed: &serde_json::Value| {
        let d = doc(h);
        let rid = ecad_model::RepresentationId(u128::from_str_radix(placed["representation"].as_str().unwrap(), 16).unwrap());
        ecad_electrical::continuations::arrow(&d, rid).unwrap().tip.y
    };
    let (s, l) = (tip_y(&mut h, &short), tip_y(&mut h, &long));
    assert!(l < s - 1.0 || l > s + 1.0, "the longer symbol's tip is further from its tail: {s} vs {l}");
    assert!(((s - 100.0).abs() - (l - 100.0).abs()).abs() > 2.0, "{s} {l}");
}

/// Two arrows one stem apart stand tip to tail (the first one's tip is the second one's tail). A line to the second
/// arrow's tail lands on that arrow's tail every time, never on the first arrow's tip, whatever order the document's
/// ids happen to have.
#[test]
fn a_line_to_an_arrow_standing_tip_to_tail_with_another_always_lands_on_its_own_tail() {
    let (_tmp, mut h, _) = demo("arrows-in-a-row");
    let run = |h: &mut H, id: &str, p: serde_json::Value| h.state_mut().cad.run(id, p);
    for round in 0..60 {
        run(&mut h, "newpage", json!({"title": format!("Arrows {round}")})).unwrap();
        let page = *doc(&mut h).page_order().last().unwrap();
        h.state_mut().show_page(page).unwrap();
        h.run_steps(1);
        let first = run(&mut h, "place", json!({"symbol": "continuation", "at": [120, 230], "name": "A"})).unwrap();
        let second = run(&mut h, "place", json!({"symbol": "continuation", "at": [120, 225], "name": "B"})).unwrap();
        run(&mut h, "wire", json!({"points": [[95, 230], [120, 230]]})).unwrap();
        let wire = run(&mut h, "wire", json!({"points": [[95, 225], [120, 225]]})).unwrap_or_else(|e| panic!("round {round}: {e}"));
        let landed = wire["attached"].as_array().unwrap().iter().find(|a| a["end"] == "B").map(|a| a["connection_point"].clone());
        assert_eq!(
            landed,
            Some(second["connection_point"].clone()),
            "round {round}: the line lands on the second arrow's tail, not on {:?}",
            first["connection_point"]
        );
    }
}

/// Wire tool: -K10:A2 to -K09:A2, then -K09:A1, the coil's other point: no wire is drawn across the coil, a new one
/// starts at A1 and goes on to -K10:A1. A wire begun on a point of its own still links two points of one device.
#[test]
fn the_wire_tool_does_not_carry_on_across_the_symbol_it_reached() {
    let (_tmp, mut h, _) = demo("across");
    coils_on_page_one(&mut h);
    let before = doc(&mut h).wires().keys().copied().collect();
    button(&mut h, "Wire (W)");
    clicks(&mut h, &[(180.0, 135.0), (150.0, 135.0)]);
    assert_eq!(new_wires(&mut h, &before).len(), 1);
    let over = ecad_canvas::geom::Vec2::new(150.0, 145.0);
    use ecad_canvas::doc::EntityKind::{Circle, Text};
    let marks = |e: &ecad_canvas::doc::Entity| matches!(e.kind, Circle(_) | Text(_));
    let session = &h.state().cad.session;
    assert!(session.running.is_some() && session.preview(over).iter().all(marks), "the point is marked, no run is shown");
    clicks(&mut h, &[(150.0, 145.0)]);
    assert_eq!(new_wires(&mut h, &before).len(), 1, "nothing drawn across the coil");
    assert!(prompt(&h).starts_with("Specify next point"), "a new wire starts there: {}", prompt(&h));
    clicks(&mut h, &[(180.0, 145.0)]);
    let new = new_wires(&mut h, &before);
    assert_eq!(new.len(), 2, "-K09:A1 to -K10:A1");
    let d = doc(&mut h);
    let devices = |w: &WireId| -> std::collections::BTreeSet<_> {
        d.routes()
            .iter()
            .filter(|(r, _)| ecad_electrical::wires::routes::wire_of_route(&d, **r) == Some(*w))
            .flat_map(|(_, r)| r.points_landed())
            .filter_map(|p| d.connection_points().get(&p).map(|p| p.owner))
            .collect()
    };
    assert!(new.iter().all(|w| devices(w).len() == 2), "each wire joins the two coils");
    // A link: the start left on -K10:A1 is dropped (a double-click), then a wire of its own from A1 to A2.
    clicks(&mut h, &[(180.0, 145.0), (180.0, 145.0), (180.0, 135.0)]);
    assert_eq!(new_wires(&mut h, &before).len(), 3, "a wire between two points of one device");
}

/// Two numbered wires joined on the demo: the net keeps the lower automatic number, or the one fixed by hand, and the
/// reply and the command line say which was kept and which dropped.
#[test]
fn joining_two_numbered_wires_says_which_number_is_kept() {
    // The 914 wire is drawn first, so neither age nor order decides.
    for (fixed, kept, dropped) in [(None, "912", "914"), (Some("914"), "914", "912")] {
        joined_on_the_demo(fixed, kept, dropped);
    }
}

fn joined_on_the_demo(fixed: Option<&str>, kept: &str, dropped: &str) {
    let (_tmp, mut h, _) = demo("wire-join");
    coils_on_page_one(&mut h);
    let point = |h: &mut H, tag: &str, label: &str| {
        let d = doc(h);
        let dev = d.components_tagged(tag)[0];
        d.connection_points_of(dev).find(|(_, x)| x.label.as_ref().is_some_and(|l| l.as_str() == label)).unwrap().0
    };
    for (tag, x) in [("K11", 200), ("K12", 230)] {
        ok(&mut h, &format!(r#"place {{"symbol":"coil","at":[{x},140],"tag":"{tag}"}}"#));
    }
    for (a, b, number) in [("-K09", "-K10", "914"), ("-K11", "-K12", "912")] {
        let (from, to) = (point(&mut h, a, "A2"), point(&mut h, b, "A2"));
        let r = h.state_mut().cad.run("connectpoints", json!({"from": from.hex(), "to": to.hex()})).unwrap();
        assert!(r.get("kept_number").is_none(), "{r}");
        h.state_mut().cad.run("wirenumber", json!({"wire": r["wire"], "value": number})).unwrap();
        if fixed != Some(number) {
            // Released: it stays as an automatic number.
            h.state_mut().cad.run("wirenumber", json!({"wire": r["wire"], "value": null})).unwrap();
        }
    }
    let (from, to) = (point(&mut h, "-K10", "A2"), point(&mut h, "-K11", "A2"));
    let r = h.state_mut().cad.run("connectpoints", json!({"from": from.hex(), "to": to.hex()})).unwrap();
    assert_eq!(r["number"], json!(kept), "{r}");
    assert_eq!(r["kept_number"]["dropped"], json!([dropped]), "{r}");
    let said = r["kept_number"]["message"].as_str().unwrap().to_string();
    assert!(said.contains(&format!("keeps wire number {kept}")) && said.contains(dropped), "{said}");
    assert!(h.state().cad.session.log.contains(&said), "said on the command line");
}

/// How many arrows of the project have each name.
fn arrow_names(h: &mut H) -> std::collections::BTreeMap<String, usize> {
    let mut out = std::collections::BTreeMap::new();
    for name in doc(h).aids().values().filter_map(|a| a.continuation_name()) {
        *out.entry(name.to_string()).or_default() += 1;
    }
    out
}

/// On pages 2 and 3 of the demo, an arrow of each of `names` (page 2 first) on a wire between two coils' A1; the two
/// wires.
fn arrows_on_two_pages(h: &mut H, names: [&str; 2]) -> [WireId; 2] {
    let pages = doc(h).page_order().to_vec();
    [(1, "K11", "K13"), (2, "K12", "K14")].map(|(i, coil, beside)| {
        h.state_mut().show_page(pages[i]).unwrap();
        h.run_steps(3);
        wire_from_an_arrows_tip(h, pages[i], coil, names[i - 1]);
        ok(h, &format!(r#"place {{"symbol":"coil","at":[200,100],"tag":"{beside}"}}"#));
        let r = h.state_mut().cad.run("wire", json!({"points": [[170, 105], [200, 105]]})).unwrap();
        WireId::parse(r["wire"].as_str().unwrap()).unwrap()
    })
}

fn same_net(h: &mut H, [a, b]: [WireId; 2]) -> bool {
    let d = doc(h);
    d.connectivity().net_of_conductor(a) == d.connectivity().net_of_conductor(b)
}

/// Renaming a potential renames the arrows that carry its name, on every page, in the same undo step; an arrow with a
/// signal name keeps it.
#[test]
fn renaming_a_potential_renames_its_arrows_on_every_page() {
    let (_tmp, mut h, _) = demo("arrows-renamed");
    let wires = arrows_on_two_pages(&mut h, ["24V", "24v"]);
    ok(&mut h, r#"place {"symbol":"continuation","at":[200,130],"name":"K06"}"#);
    let (was, before) = (arrow_names(&mut h), crate::canvas::mouse::head(&mut h));
    let r = h.state_mut().cad.run("renamepotential", json!({"from": "24V", "to": "24VDC"})).unwrap();
    h.run_steps(3);
    let renamed = was["24V"] + was["24v"];
    assert!(was["24V"] > 1, "the demo has 24V arrows of its own");
    assert_eq!(r["arrows"], json!(renamed), "{r}");
    assert_eq!(crate::canvas::mouse::head(&mut h), before + 1, "one undo step");
    let now = arrow_names(&mut h);
    let mut want = was.clone();
    want.retain(|name, _| !name.eq_ignore_ascii_case("24V"));
    want.insert("24VDC".into(), renamed);
    assert_eq!(now, want, "the 24V arrows, and no other");
    assert!(same_net(&mut h, wires), "the two pages are still one net");
    let d = doc(&mut h);
    let net = d.connectivity().net_of_conductor(wires[0]).and_then(|k| d.connectivity().net(k)).unwrap();
    assert_eq!(ecad_model::connectivity::wiring::net_potential(&d, net).name.as_deref(), Some("24VDC"));
    h.state_mut().cad.run("undo", json!({})).unwrap();
    assert_eq!(arrow_names(&mut h), was, "one undo gives the names back");
    assert!(doc(&mut h).settings().wiring.potential("24V").is_some());
}

/// A new name that another net's arrows have already would join the two nets: refused, and nothing changes. Merging two
/// potentials, asked for, joins their arrows and says so, unless the two nets have different numbers fixed by hand.
#[test]
fn renaming_a_potential_never_joins_two_nets_silently() {
    let (_tmp, mut h, _) = demo("arrows-taken");
    let wires = arrows_on_two_pages(&mut h, ["48V", "48VDC"]);
    h.state_mut().cad.run("potential", json!({"wire": wires[0].hex(), "value": "48V"})).unwrap();
    let (was, before) = (arrow_names(&mut h), crate::canvas::mouse::head(&mut h));
    let e = h.state_mut().cad.run("renamepotential", json!({"from": "48V", "to": "48VDC"})).unwrap_err().to_string();
    assert!(e.contains("48VDC") && e.contains("join"), "{e}");
    assert_eq!((arrow_names(&mut h), crate::canvas::mouse::head(&mut h)), (was, before), "nothing changed");

    // The other net's potential, in the table under its own name.
    h.state_mut().cad.run("potential", json!({"wire": wires[1].hex(), "value": "48VDC"})).unwrap();
    let merge = json!({"from": "48V", "to": "48VDC", "merge": true});
    for (w, number) in wires.iter().zip(["901", "902"]) {
        h.state_mut().cad.run("wirenumber", json!({"wire": w.hex(), "value": number})).unwrap();
    }
    let e = h.state_mut().cad.run("renamepotential", merge.clone()).unwrap_err().to_string();
    assert!(e.contains("901") && e.contains("902"), "{e}");
    assert!(!same_net(&mut h, wires));
    h.state_mut().cad.run("wirenumber", json!({"wire": wires[1].hex(), "value": null})).unwrap();
    h.state_mut().cad.run("renamepotential", merge).unwrap();
    assert!(same_net(&mut h, wires), "one potential, one net");
    assert_eq!(arrow_names(&mut h).get("48V"), None);
    assert!(h.state().cad.session.log.iter().any(|l| l.contains("48VDC") && l.contains("joined")), "said on the command line");
}

/// The wires on the rows picked in the Wires table.
fn picked_wires(h: &H) -> std::collections::BTreeSet<WireId> {
    let w = &h.state().dialogs.reports.as_ref().unwrap().wires;
    w.table.selection.keys().iter().map(|k| w.source.ids[*k]).collect()
}

/// A click on the ribbon's Renumber over the Wires table.
fn renumber_from_the_table(h: &mut H) {
    use egui_kittest::kittest::{NodeT, Queryable};
    h.query_all_by_label("Renumber").find(|n| n.accesskit_node().role() == eframe::egui::accesskit::Role::Button).expect("the button").click();
    h.run_steps(6);
}

/// Whether the radio button `id` is the chosen one.
fn chosen(h: &H, id: &str) -> bool {
    use egui_kittest::kittest::NodeT;
    h.get_by_id(id).accesskit_node().toggled() == Some(eframe::egui::accesskit::Toggled::True)
}

/// Wiring ▸ Wires ▸ Renumber opens the Renumber dialog on the picked rows' wires: Apply numbers those alone, keeps the
/// one fixed by hand and says so, in one undo step, and the same wires stay picked though the rows move. With no row
/// picked it opens on every wire, as from the page.
#[test]
fn renumber_in_the_wires_table_takes_the_picked_rows() {
    use ecad_model::connectivity::wiring::wire_number;
    let (_tmp, mut h, _) = demo("wire-table-renumber");
    let d = doc(&mut h);
    let mut nets = std::collections::BTreeMap::new();
    for w in d.wires().keys() {
        if let Some(n) = wire_number(&d, *w) {
            nets.entry(n).or_insert(*w);
        }
    }
    let wires: Vec<WireId> = nets.into_values().take(3).collect();
    let [auto, fixed, other] = wires[..] else { panic!("three numbered nets") };
    for (w, number) in [(auto, "914"), (fixed, "915"), (other, "916")] {
        h.state_mut().cad.run("wirenumber", json!({"wire": w.hex(), "value": number})).unwrap();
        if w != fixed {
            // Released: it stays as an automatic number.
            h.state_mut().cad.run("wirenumber", json!({"wire": w.hex(), "value": null})).unwrap();
        }
    }
    h.state_mut().show_project_tab(ListsView::Wires);
    h.run_steps(6);

    renumber_from_the_table(&mut h);
    assert!(h.state().dialogs.renumber.is_some(), "the Renumber dialog opens");
    assert!(chosen(&h, "ecad.renumber.scope.all"), "nothing picked: every wire");
    h.state_mut().dialogs.renumber = None;
    h.run_steps(2);

    let table = &mut h.state_mut().dialogs.reports.as_mut().unwrap().wires;
    let rows: Vec<usize> = (0..table.source.ids.len()).filter(|k| [auto, fixed].contains(&table.source.ids[*k])).collect();
    table.table.selection.set(rows);
    h.run_steps(4);
    let picked = picked_wires(&h);
    assert_eq!(picked, [auto, fixed].into());
    let numbers = |h: &mut H| -> std::collections::BTreeMap<WireId, Option<String>> {
        let d = doc(h);
        d.wires().keys().map(|w| (*w, wire_number(&d, *w))).collect()
    };
    let before = numbers(&mut h);
    renumber_from_the_table(&mut h);
    assert!(chosen(&h, "ecad.renumber.scope.selection"), "the picked rows");
    let d = h.state().dialogs.renumber.as_ref().expect("the Renumber dialog opens");
    assert_eq!((d.preview.changes, d.preview.fixed), (1, 1), "{}", d.preview.summary);
    h.get_by_id("ecad.renumber.apply").click();
    h.run_steps(6);
    assert!(h.state().dialogs.renumber.is_none(), "applied");

    let after = numbers(&mut h);
    assert_ne!(after[&auto], before[&auto], "the picked wire has a new number");
    for (w, n) in &before {
        // The net of the picked wire shares its number.
        if *n != before[&auto] {
            assert_eq!(after[w], *n, "a wire that was not picked, or is fixed, keeps its number");
        }
    }
    let log = &h.state().cad.session.log;
    assert!(log.iter().any(|l| l.contains("1 fixed kept")), "said on the command line: {:?}", log.iter().rev().take(3).collect::<Vec<_>>());
    assert_eq!(picked_wires(&h), picked, "the same wires stay picked");

    h.state_mut().cad.run("undo", json!({})).unwrap();
    h.run_steps(4);
    assert_eq!(numbers(&mut h), before, "one undo step");
    assert_eq!(picked_wires(&h), picked);
}

/// **Copy number**: the wire clicked shows its number there too, and keeps the one it has.
#[test]
fn a_wires_number_is_shown_at_another_place_by_a_click() {
    let deltas = crate::canvas::mouse::Deltas::default();
    let (_tmp, mut h) = crate::wires::volt_drop::demo(deltas.clone());
    let run = |h: &mut H, id: &str, p: serde_json::Value| h.state_mut().cad.run(id, p).unwrap_or_else(|e| panic!("{id}: {e}"));
    run(&mut h, "zoom", json!({"mode": "window", "p1": [310, 50], "p2": [420, 130]}));
    for (tag, x, y) in [("K90", 325.0, 115.0), ("K91", 405.0, 60.0)] {
        run(&mut h, "place", json!({"symbol": "coil", "at": [x, y], "tag": tag}));
    }
    let drawn = run(&mut h, "wire", json!({"points": [[325.0, 110.0], [325.0, 95.0], [405.0, 95.0], [405.0, 65.0]]}));
    let wire: WireId = serde_json::from_value(drawn["wire"].clone()).unwrap();
    run(&mut h, "wirenumber", json!({"wire": wire.hex(), "value": "907"}));
    let shown = |h: &mut H| {
        let d = doc(h);
        let page = d.page_order()[0];
        ecad_engine::wires::draw::labels_on_page(&d, page).into_iter().filter(|l| l.conductor == wire).map(|l| l.at.x).collect::<Vec<_>>()
    };
    run(&mut h, "textplace", json!({"kind": "wire_label", "wire": wire.hex(), "at": [340.0, 95.0]}));
    h.run_steps(4);
    let one = shown(&mut h);
    let action = ecad_app::commands::actions::find("wire.numberagain").unwrap();
    h.state_mut().run_action(action, None, None).unwrap();
    let at = screen(&h, 380.0, 95.0);
    crate::common::pointer_to(&mut h, at);
    click(&mut h, at);
    let two = shown(&mut h);
    assert!(one.len() == 1 && two.len() == 2 && two.contains(&one[0]), "{one:?} and then {two:?}");
    assert!(two.iter().any(|x| (x - 380.0).abs() < 5.0), "where it was clicked: {two:?}");
    if let Some(dir) = crate::pages::project_panel::shots() {
        h.run_steps(3);
        let _ = crate::canvas::mouse::shot(&h, &deltas, &dir.join("wires-number-again.png"));
    }
}

fn esc(h: &mut H) {
    h.key_press(Key::Escape);
    h.run_steps(3);
}

/// A click on another wire finishes the wire there, and the second click of a double-click starts nothing. Esc takes back one
/// corner at a time, then the start, then leaves the tool ("Draw a wire" in docs/user/wires.md).
#[test]
fn a_wire_is_finished_where_it_meets_another_and_esc_takes_back_one_corner() {
    let (_tmp, mut h, _) = demo("wire-ends");
    coils_on_page_one(&mut h);
    ok(&mut h, r#"wire {"points":[[105,120],[145,120]]}"#);
    let routes = |h: &mut H| doc(h).routes().len();
    let before = routes(&mut h);
    button(&mut h, "Wire (W)");
    clicks(&mut h, &[(115.0, 170.0), (115.0, 120.0)]);
    assert_eq!(routes(&mut h), before + 1, "finished on the wire: {}", prompt(&h));
    assert!(prompt(&h).starts_with("Specify first point of wire"), "{}", prompt(&h));
    clicks(&mut h, &[(115.0, 120.0)]);
    assert!(prompt(&h).starts_with("Specify first point of wire"), "the second click of a double-click: {}", prompt(&h));

    clicks(&mut h, &[(130.0, 170.0), (130.0, 150.0), (120.0, 150.0)]);
    esc(&mut h);
    assert!(prompt(&h).starts_with("Specify next point"), "the wire goes on: {}", prompt(&h));
    let known: Vec<_> = doc(&mut h).routes().keys().copied().collect();
    type_enter(&mut h, "");
    let d = doc(&mut h);
    let drawn = d.routes().iter().find(|(r, _)| !known.contains(r)).expect("the rest is kept").1;
    let ends: Vec<(f64, f64)> = drawn.points.iter().map(|p| (p.x, p.y)).collect();
    assert_eq!(ends, [(130.0, 170.0), (130.0, 150.0)], "only the last corner went");

    let last = routes(&mut h);
    clicks(&mut h, &[(165.0, 170.0), (165.0, 160.0)]);
    esc(&mut h);
    assert!(prompt(&h).starts_with("Specify next point"), "{}", prompt(&h));
    esc(&mut h);
    assert!(prompt(&h).starts_with("Specify first point of wire"), "the wire is left: {}", prompt(&h));
    esc(&mut h);
    assert!(h.state().cad.session.running.is_none(), "the tool is left");
    assert_eq!(routes(&mut h), last, "nothing drawn");
}

/// Draw > Check > Show > Potential says what it does, and is greyed with why until a wire of a potential is picked.
#[test]
fn show_potential_says_what_it_does_and_waits_for_a_wire() {
    use eframe::egui::accesskit::Role;
    use egui_kittest::kittest::{NodeT, Queryable};
    let (_tmp, mut h, _) = demo("show-potential");
    coils_on_page_one(&mut h);
    ok(&mut h, r#"wire {"points":[[150,135],[180,135]],"potential":"L1"}"#);
    ok(&mut h, r#"wire {"points":[[105,120],[145,120]]}"#);
    h.state_mut().shell.state.set_tab(ecad_app::shell::Tab::Check);
    h.run_steps(4);
    // Whether it can be pressed, and whether its tip says each of `words`.
    let look = |h: &mut H, words: &[&str]| {
        let tool = |h: &H| h.query_all_by_label("Potential").find(|n| n.accesskit_node().role() == Role::Button).expect("in the ribbon").rect();
        let at = tool(h).center();
        crate::common::pointer_to(h, at);
        h.run_steps(40);
        let node = h.query_all_by_label("Potential").find(|n| n.accesskit_node().role() == Role::Button).unwrap();
        let can = !node.accesskit_node().is_disabled();
        let said: Vec<bool> = words.iter().map(|w| h.query_all_by_label_contains(w).next().is_some()).collect();
        (can, said)
    };
    let what = "Lights every line of the picked wire's potential";
    let (none, blank) = ("Pick a wire first", "carries no potential");
    assert_eq!(look(&mut h, &[what, none, blank]), (false, vec![true, true, false]), "nothing picked");
    clicks(&mut h, &[(125.0, 120.0)]);
    assert_eq!(look(&mut h, &[what, none, blank]), (false, vec![true, false, true]), "a line of no potential");
    clicks(&mut h, &[(165.0, 135.0)]);
    assert_eq!(look(&mut h, &[what, none, blank]), (true, vec![true, false, false]), "a wire of L1");
}
