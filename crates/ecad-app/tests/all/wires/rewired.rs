//! The question before a potential's wire changes (docs/user/wires.md, "The wire a potential takes"), on a page added to the
//! demo: it counts the wires that do change, past a contact too, No changes nothing, Yes is one step, and a command asks
//! nothing.

use std::collections::{BTreeMap, BTreeSet};

use ecad_app::inspector::give_back_id;
use ecad_app::settings::potential_wire::{LABELS, LINE_COLOUR, TEST_PULSE, THICKNESS, author};
use ecad_app::settings::potentials::{COLOUR, KIND, LINE, MERGE, NAME, SMALLEST_SIZE, WIRE_TYPE};
use ecad_app::shell::sure::{DIALOG, NO, YES};
use ecad_electrical::styles::wire::{WireDraw, WireDraws};
use ecad_model::connectivity::wiring::PotentialDef;
use ecad_model::geometry::units::Mm;
use ecad_model::{PageId, WireId, Word};
use ecad_widgets::table::{Cell, ColumnId, TableSource as _};
use eframe::egui::Key;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};

use super::protected_incoming::{potential, with_potentials};
use super::rating::H;
use super::volt_drop::{demo, run};
use super::ways_to_a_load::{contact, lamp, line};
use crate::cables::worst_line::pin;
use crate::canvas::mouse::{Deltas, doc, head};
use crate::common::{ById, has_key};

/// A wire's type, colour, size and look, wherever each comes from.
type Shown = (Option<String>, Option<String>, Option<String>, String);

fn shown(x: &WireDraw) -> Shown {
    let look = format!("{:?} {} {} {} {:?}", x.line_colour, x.line_type, x.line_weight, x.label_rule, x.label_form);
    (x.wire_type.as_ref().map(ToString::to_string), x.colour_text(), x.cross_section.map(|(s, _)| s.to_string()), look)
}

/// Every wire as it is drawn.
fn drawn(h: &mut H) -> BTreeMap<WireId, Shown> {
    let d = doc(h);
    let draws = WireDraws::new(&d);
    d.wires().keys().map(|w| (*w, shown(&draws.draw(&d, *w)))).collect()
}

/// How many wires are drawn otherwise than in `was`, and on how many pages.
fn changed(h: &mut H, was: &BTreeMap<WireId, Shown>) -> (usize, usize) {
    let now = drawn(h);
    let d = doc(h);
    let changed: Vec<WireId> = now.iter().filter(|(w, x)| was[*w] != **x).map(|(w, _)| *w).collect();
    let pages: BTreeSet<PageId> = changed.iter().flat_map(|w| ecad_electrical::wires::routes::wire_pages(&d, *w)).collect();
    (changed.len(), pages.len())
}

/// A new page with, on 24V, a terminal and past the contact -K95 the lamp -H95, and a wire with its size by hand.
fn circuit(h: &mut H) -> (WireId, WireId) {
    let page: PageId = serde_json::from_value(run(h, "newpage", json!({"title": "Sizes"}))["page"].clone()).unwrap();
    run(h, "openpage", json!({"page": page.hex()}));
    let up = [70.0, 250.0];
    run(h, "place", json!({"symbol": "terminal_block", "at": up}));
    let k = contact(h, page, "K95", [70.0, 200.0]);
    let x1 = lamp(h, page, "H95", [70.0, 140.0], "1");
    line(h, &[up, k[0]], Some("24V")).unwrap();
    let past = line(h, &[k[1], x1], None).unwrap();
    for x in [120.0, 160.0] {
        run(h, "place", json!({"symbol": "terminal_block", "at": [x, 250.0]}));
    }
    let by_hand = line(h, &[[120.0, 250.0], [160.0, 250.0]], Some("24V")).unwrap();
    run(h, "setprop", json!({"wire": by_hand.hex(), "key": "size", "value": "1"}));
    (past, by_hand)
}

/// `text` typed in cell `col` of potential `name`'s row in Wiring ▸ Potentials, and Enter.
fn typed(h: &mut H, name: &str, col: ColumnId, text: &str) {
    h.state_mut().open_potentials();
    h.run_steps(6);
    let p = &mut h.state_mut().settings.potentials;
    let k = p.source.rows.iter().position(|r| r.name.as_str() == name).unwrap();
    assert!(p.table.start_edit(&p.source, k, col));
    p.table.edit.as_mut().unwrap().text = text.into();
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(4);
}

/// What the question says of 24V.
fn asked(h: &H) -> Vec<String> {
    h.query_all_by_label_contains("24V: ").filter_map(|n| n.accesskit_node().value().or_else(|| n.accesskit_node().label())).collect()
}

fn answer(h: &mut H, id: &str) {
    h.get_by_id(id).click();
    h.run_steps(4);
}

fn size(h: &mut H, name: &str) -> Option<String> {
    doc(h).settings().wiring.potential(name).and_then(|p| p.smallest_size).map(|s| s.to_string())
}

#[test]
fn a_potentials_size_changed_in_the_table_asks_first_with_the_numbers_of_what_happens() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let h = &mut h;
    let (past, by_hand) = circuit(h);
    let (before, was) = (head(h), drawn(h));

    for no in [NO, "Esc"] {
        typed(h, "24V", SMALLEST_SIZE, "0.75");
        assert!(has_key(h, DIALOG) && h.query_all_by_label("Are you sure?").next().is_some(), "it asks");
        assert_eq!(head(h), before, "asking records nothing");
        if no == NO {
            answer(h, NO);
        } else {
            h.key_press(Key::Escape);
            h.run_steps(4);
        }
        assert!(!has_key(h, DIALOG));
        assert_eq!((head(h), size(h, "24V").as_deref(), changed(h, &was)), (before, Some("0.5"), (0, 0)), "{no}");
    }

    typed(h, "24V", SMALLEST_SIZE, "0.75");
    if let Some(out) = crate::pages::project_panel::shots() {
        for (w, tall) in [(1920.0, 1080.0), (1366.0, 768.0)] {
            h.set_size(eframe::egui::vec2(w, tall));
            h.run_steps(6);
            let _ = crate::canvas::mouse::shot(h, &deltas, &out.join(format!("question-{w}x{tall}.png")));
        }
    }
    let said = asked(h);
    answer(h, YES);
    assert_eq!((head(h), size(h, "24V").as_deref()), (before + 1, Some("0.75")), "one step");
    let (wires, pages) = changed(h, &was);
    assert!(wires > 2 && pages > 1, "{wires} on {pages}");
    let words = format!("24V: {wires} wires on {pages} pages change from 0.5 to 0.75 mm\u{b2}. 1 set by hand stays.");
    assert!(said.contains(&words), "{said:?}: {words}");
    let now = drawn(h);
    let of = |w: WireId| now[&w].2.clone();
    assert_eq!((of(past).as_deref(), of(by_hand).as_deref()), (Some("0.75"), Some("1")), "past the contact too");
    run(h, "undo", json!({}));
    assert_eq!((changed(h, &was), size(h, "24V").as_deref()), ((0, 0), Some("0.5")), "one undo");
}

#[test]
fn nothing_is_asked_where_no_wire_changes() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    with_potentials(h, "", &json!({}), &[json!({"name": "SPARE"})]).unwrap();
    let before = head(h);
    typed(h, "SPARE", SMALLEST_SIZE, "4");
    assert!(!has_key(h, DIALOG), "no wire of it is drawn");
    assert_eq!((head(h), size(h, "SPARE").as_deref()), (before + 1, Some("4")));
    // Another cell of a potential that has wires.
    typed(h, "24V", ecad_app::settings::potentials::DESCRIPTION, "Control");
    assert!(!has_key(h, DIALOG));
    assert_eq!(head(h), before + 2);
    // A size that is none is refused under its cell, not asked about.
    typed(h, "24V", SMALLEST_SIZE, "thick");
    assert!(!has_key(h, DIALOG) && h.state().settings.potentials.table.refusal.is_some());
}

/// A potential merged into one with another size: its own wires change, and are counted.
#[test]
fn a_merge_that_changes_wires_asks_with_their_number() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    circuit(h);
    with_potentials(h, "", &json!({}), &[json!({"name": "24V-S", "smallest_size": 1.5})]).unwrap();
    let (before, was) = (head(h), drawn(h));
    typed(h, "24V", NAME, "24V-S");
    h.get_by_id(MERGE).click();
    h.run_steps(4);
    assert!(has_key(h, DIALOG));
    let said = asked(h);
    answer(h, YES);
    assert_eq!(head(h), before + 1);
    let (wires, _) = changed(h, &was);
    assert!(said.iter().any(|s| s.starts_with(&format!("24V: {wires} wires on ")) && s.contains("from 0.5 to 1.5 mm")), "{wires}: {said:?}");
}

/// An agent's command is run at once and answers with the numbers. What it did while the question was open is not undone by
/// Yes, which would write the table as it was.
#[test]
fn a_command_asks_nothing_and_a_question_overtaken_by_one_does_nothing() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    circuit(h);
    let was = drawn(h);
    typed(h, "24V", SMALLEST_SIZE, "0.75");
    let before = head(h);
    let v = potential(h, "24V", &json!({"smallest_size": 1.5})).unwrap();
    assert_eq!(head(h), before + 1, "run at once");
    let (wires, pages) = changed(h, &was);
    let row = json!([{"potential": "24V", "wires": wires, "pages": pages, "by_hand": 1,
        "changes": [{"part": "size", "from": "0.5 mm\u{b2}", "to": "1.5 mm\u{b2}"}]}]);
    assert_eq!(v["rewired"], row);
    assert_eq!(run(h, "wiresettings", json!({}))["rewired"], Value::Null, "reading changes nothing");
    answer(h, YES);
    assert_eq!((head(h), size(h, "24V").as_deref()), (before + 1, Some("1.5")));
    assert!(h.state().notice().is_some_and(|n| n.contains("changed while the question was open")), "it says so");
}

/// The question and the command read the wires of the potential alone, and an edit of a wire reads none for it.
#[test]
fn counting_reads_the_potentials_own_wires() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    circuit(h);
    let counted = |h: &mut H| {
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        p.configure(&mut t.cad.session, |p| p.views_mut().work().counted).unwrap()
    };
    let takes = |h: &mut H, name: &str| {
        let d = doc(h);
        let id = d.settings().wiring.potential(name).unwrap().id;
        let draws = WireDraws::new(&d);
        let of = |w: &&WireId| draws.given(&d, **w).is_some_and(|f| f.potential() == Some(id));
        d.wires().keys().filter(of).count() as u64
    };
    let (own, all) = (takes(h, "24V"), doc(h).wires().len() as u64);
    assert!(own > 3 && own < all);
    let before = counted(h);
    typed(h, "24V", SMALLEST_SIZE, "0.75");
    assert_eq!(counted(h) - before, own, "to ask");
    answer(h, YES);
    assert_eq!(counted(h) - before, 2 * own, "to do it");
    for x in [200.0, 240.0] {
        run(h, "place", json!({"symbol": "terminal_block", "at": [x, 250.0]}));
    }
    line(h, &[[200.0, 250.0], [240.0, 250.0]], Some("24V")).unwrap();
    potential(h, "24V", &json!({"description": "Control"})).unwrap();
    assert_eq!(counted(h) - before, 2 * own, "a wire drawn, and another field");
}

/// The potential `name` picked in Wiring ▸ Potentials, with Properties beside the table.
fn picked(h: &mut H, name: &str) {
    h.state_mut().open_potentials();
    h.run_steps(6);
    let p = &mut h.state_mut().settings.potentials;
    let k = p.source.rows.iter().position(|r| r.name.as_str() == name).unwrap();
    p.table.selection.click(k);
    h.run_steps(4);
}

/// `value` picked for part `col` in the panel of the potential picked.
fn pick(h: &mut H, col: ColumnId, value: &str) {
    h.get_by_id(&author(col)).click();
    h.run_steps(3);
    h.get_by_id(&format!("{}.{value}", author(col))).click();
    h.run_steps(4);
}

/// A value of the person's own typed for part `col`.
fn own(h: &mut H, col: ColumnId, value: &str) {
    h.get_by_id(&author(col)).click();
    h.run_steps(3);
    h.get_by_id(&format!("{}.find", author(col))).type_text(value);
    h.run_steps(2);
    h.get_by_id(&format!("{}.own", author(col))).click();
    h.run_steps(4);
}

fn row(h: &mut H, name: &str) -> PotentialDef {
    doc(h).settings().wiring.potential(name).unwrap().clone()
}

/// The panel's picks (docs/user/wires.md, "The wire a potential takes"): its type, its colour and its look each ask first,
/// and Yes is one step.
#[test]
fn the_type_colour_and_look_picked_in_the_panel_ask_first() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    circuit(h);
    let id = run(h, "setstyle", json!({"catalogue": "wire", "new": true, "name": "Control wire"}))["id"].as_str().unwrap().to_string();
    picked(h, "24V");
    for (col, value) in [(WIRE_TYPE, id.as_str()), (COLOUR, "OG"), (LINE, "dashed"), (THICKNESS, "0.7 mm"), (LINE_COLOUR, "ink"), (LABELS, "none")] {
        let (before, was) = (head(h), drawn(h));
        pick(h, col, value);
        assert!(has_key(h, DIALOG), "{value}: it asks");
        assert_eq!(head(h), before, "{value}: asking records nothing");
        answer(h, NO);
        assert_eq!((head(h), changed(h, &was)), (before, (0, 0)), "{value}: No");
        pick(h, col, value);
        answer(h, YES);
        assert_eq!(head(h), before + 1, "{value}: one step");
        assert!(changed(h, &was).0 > 2, "{value}: its wires follow");
    }
    let r = row(h, "24V");
    assert_eq!(r.wire_type.as_ref().map(ecad_model::StyleRef::text), Some(id));
    assert_eq!(r.colours.as_ref().map(ToString::to_string).as_deref(), Some("OG"));
    let look = (r.look.line_type.map(Word::word), r.look.line_weight, r.look.line_colour.map(|c| c.word()), r.look.label_rule.map(Word::word));
    assert_eq!(look, (Some("dashed"), Some(Mm(0.7)), Some("ink"), Some("none")));
    // The one that holds already changes nothing.
    let before = head(h);
    pick(h, COLOUR, "OG");
    assert!(!has_key(h, DIALOG) && head(h) == before);
    // Blank again, and the table says where the pattern comes from.
    pick(h, LINE, "");
    answer(h, YES);
    assert_eq!(row(h, "24V").look.line_type, None);
    let s = &h.state().settings.potentials.source;
    let k = s.rows.iter().position(|r| r.name.as_str() == "24V").unwrap();
    assert_eq!(s.cell(k, LINE), Cell::Input("continuous (from Control wire)".into()), "where a blank one comes from");
}

/// A colour and a size the wire type does not have stay possible, and a value that is none is said beside the picks.
#[test]
fn a_value_of_ones_own_is_typed_in_the_panel() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    with_potentials(h, "", &json!({}), &[json!({"name": "SPARE"})]).unwrap();
    picked(h, "SPARE");
    own(h, COLOUR, "BU/WH");
    own(h, SMALLEST_SIZE, "4");
    own(h, THICKNESS, "0,6");
    let r = row(h, "SPARE");
    let own_values = (r.colours.map(|c| c.to_string()), r.smallest_size.map(|s| s.to_string()), r.look.line_weight);
    assert_eq!(own_values, (Some("BU/WH".into()), Some("4".into()), Some(Mm(0.6))));
    let before = head(h);
    own(h, THICKNESS, "thick");
    assert_eq!(head(h), before);
    assert!(h.query_all_by_label_contains("thick is not a thickness in mm").next().is_some());
}

/// A safety potential's test pulse: none, one said in the project, or one typed. No other kind has one, and a potential
/// that is safety no more keeps none.
#[test]
fn a_safety_potentials_test_pulse_is_picked_in_the_panel() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let of = |name: &str| json!({"name": name, "kind": "safety"});
    let known = json!({"name": "T1"});
    with_potentials(h, "", &json!({}), &[of("S1"), json!({"name": "S2", "kind": "safety", "test_pulse": known}), json!({"name": "PLAIN"})]).unwrap();
    picked(h, "PLAIN");
    assert!(!has_key(h, &author(TEST_PULSE)));
    picked(h, "S1");
    pick(h, TEST_PULSE, "T1");
    assert_eq!(row(h, "S1").test_pulse.map(|p| p.name.to_string()).as_deref(), Some("T1"));
    pick(h, TEST_PULSE, "");
    assert_eq!(row(h, "S1").test_pulse, None);
    own(h, TEST_PULSE, "T7");
    assert_eq!(row(h, "S1").test_pulse.map(|p| p.name.to_string()).as_deref(), Some("T7"));
    typed(h, "S1", KIND, "Control");
    assert_eq!(row(h, "S1").test_pulse, None);
}

/// Where an output drawn on the potential gives its pulse, the panel shows that one, offers no pick and stores nothing.
#[test]
fn a_test_pulse_an_output_gives_is_shown_and_not_stored() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    with_potentials(h, "", &json!({}), &[json!({"name": "S1", "kind": "safety"})]).unwrap();
    let page: PageId = serde_json::from_value(run(h, "newpage", json!({"title": "Safety"}))["page"].clone()).unwrap();
    run(h, "openpage", json!({"page": page.hex()}));
    let k = contact(h, page, "K96", [70.0, 200.0]);
    let x1 = lamp(h, page, "H96", [70.0, 140.0], "1");
    line(h, &[k[1], x1], Some("S1")).unwrap();
    run(h, "testpulse", json!({"device": "-K96", "point": "14", "use": "gives", "name": "T9"}));
    picked(h, "S1");
    assert!(h.query_all_by_label_contains("T9 of -K96").next().is_some() || h.query_all_by_value("T9 of -K96").next().is_some());
    assert!(!has_key(h, &author(TEST_PULSE)));
    assert_eq!(row(h, "S1").test_pulse, None);
}

/// The wire selected on its page, with Properties beside it.
pub(crate) fn selected(h: &mut H, w: WireId) {
    let page = *ecad_electrical::wires::routes::wire_pages(&doc(h), w).iter().next().unwrap();
    h.state_mut().set_workspace(ecad_app::shell::Workspace::Draw);
    h.state_mut().show_page(page).unwrap();
    h.state_mut().open_card(ecad_app::shell::cards::Card::Device);
    h.run_steps(4);
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    let item = p
        .read(&mut t.cad.session, |p, _| {
            let (item, _) = ecad_model::connectivity::derive::route_on_page(p.ledger.document(), w, page).unwrap();
            p.pages[&page].map.item(item).unwrap()
        })
        .unwrap();
    t.cad.session.set_selection(vec![item]);
    h.run_steps(6);
}

/// Cell `col` of wire `w` in Wiring ▸ Wires.
fn cell(h: &mut H, w: WireId, col: ColumnId) -> String {
    super::rating::show(h, ecad_app::shell::ListsView::Wires);
    let s = &h.state().dialogs.reports.as_ref().unwrap().wires.source;
    let k = s.ids.iter().position(|x| *x == w).unwrap();
    match s.cell(k, col) {
        Cell::Input(t) | Cell::Text(t) | Cell::Colour(_, t) => t,
        c => panic!("{c:?}"),
    }
}

/// `value` picked in cell `col` of wire `w` by the words of its row in the list.
pub(crate) fn pick_in_wires(h: &mut H, w: WireId, col: ColumnId, words: &str) {
    super::rating::show(h, ecad_app::shell::ListsView::Wires);
    let v = &mut h.state_mut().dialogs.reports.as_mut().unwrap().wires;
    let k = v.source.ids.iter().position(|x| *x == w).unwrap();
    v.table.go_to(&v.source, &[k]);
    assert!(v.table.start_edit(&v.source, k, col));
    h.run_steps(4);
    h.get_by_label(words).click();
    h.run_steps(4);
}

/// Each of a wire's type, colour and size says where it comes from, in Wiring ▸ Wires and in Properties
/// (docs/user/wires.md, "The wire a potential takes"); one by hand is given back by mouse and by command.
#[test]
fn a_wire_says_where_each_value_comes_from_and_gives_one_back() {
    use ecad_app::wires::list::{COLOUR, SIZE, WIRE_TYPE};
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let (past, by_hand) = circuit(h);
    let of = |h: &mut H, w: WireId| [WIRE_TYPE, COLOUR, SIZE].map(|c| cell(h, w, c));
    assert_eq!(of(h, by_hand), ["Panel wire (from 24V)", "BU (from 24V)", "1 mm\u{b2} (by hand)"]);
    let fed = ["Panel wire (from 24V, which feeds it)", "BU (from 24V, which feeds it)", "0.5 mm\u{b2} (from 24V, which feeds it)"];
    assert_eq!(of(h, past), fed);

    // In the table: given back, then another by hand.
    let back = "Take its potential's";
    let before = head(h);
    pick_in_wires(h, by_hand, SIZE, back);
    assert_eq!((head(h), cell(h, by_hand, SIZE).as_str()), (before + 1, "0.5 mm\u{b2} (from 24V)"));
    let id = run(h, "setstyle", json!({"catalogue": "wire", "new": true, "name": "Control wire"}))["id"].as_str().unwrap().to_string();
    pick_in_wires(h, by_hand, WIRE_TYPE, "Control wire");
    assert_eq!(cell(h, by_hand, WIRE_TYPE), "Control wire (by hand)");
    pick_in_wires(h, by_hand, COLOUR, "Orange");
    assert_eq!(cell(h, by_hand, COLOUR), "OG (by hand)");

    // In Properties: a link under each value by hand, and none under one that is its potential's.
    selected(h, by_hand);
    assert!(!has_key(h, &give_back_id("size")));
    let shown = |h: &H| h.state().settings.inspector.rows.iter().find(|r| r.key == "wire.type").map(|r| r.value.clone());
    assert_eq!(shown(h).as_deref(), Some("Control wire (by hand)"));
    for key in ["colours", "wire.type"] {
        h.get_by_id(&give_back_id(key)).scroll_to_me();
        h.run_steps(6);
        h.get_by_id(&give_back_id(key)).click();
        h.run_steps(6);
        assert!(!has_key(h, &give_back_id(key)), "{key}");
    }
    assert_eq!(shown(h).as_deref(), Some("Panel wire (from 24V)"));
    let given = ["Panel wire (from 24V)", "BU (from 24V)", "0.5 mm\u{b2} (from 24V)"];
    assert_eq!(of(h, by_hand), given);

    // By command.
    run(h, "wiretype", json!({"wire": by_hand.hex(), "value": id}));
    run(h, "setprop", json!({"wire": by_hand.hex(), "key": "colours", "value": "OG"}));
    assert_eq!(of(h, by_hand)[..2], ["Control wire (by hand)", "OG (by hand)"]);
    run(h, "wiretype", json!({"wire": by_hand.hex(), "value": null}));
    run(h, "setprop", json!({"wire": by_hand.hex(), "key": "colours", "value": null}));
    assert_eq!(of(h, by_hand), given);
}

/// Pictures of the potential's panel and of three wires, to `$ECAD_TESTER_SHOTS` when it is set.
#[test]
fn pictures_of_a_potentials_wire_and_where_a_wires_values_come_from() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let h = &mut h;
    let (_, by_hand) = circuit(h);
    // Past the breaker -Q96, which L1 feeds.
    let page = *doc(h).page_order().last().unwrap();
    run(h, "place", json!({"symbol": "mcb1", "at": [230.0, 200.0], "tag": "Q96"}));
    let q = ["1", "2"].map(|l| pin(h, page, "Q96", l));
    let ends = [[q[0][0], 250.0], [q[1][0], 140.0]];
    for at in ends {
        run(h, "place", json!({"symbol": "terminal_block", "at": at}));
    }
    line(h, &[ends[0], q[0]], Some("L1")).unwrap();
    let fed = line(h, &[q[1], ends[1]], None).unwrap();
    let safety = json!({"name": "S1", "kind": "safety", "test_pulse": {"name": "T1"}});
    with_potentials(h, "", &json!({}), &[safety]).unwrap();
    for (w, tall) in [(1920.0, 1080.0), (1366.0, 768.0)] {
        h.set_size(eframe::egui::vec2(w, tall));
        let take = |h: &mut H, name: &str| {
            h.run_steps(6);
            let _ = crate::canvas::mouse::shot(h, &deltas, &out.join(format!("{name}-{w}x{tall}.png")));
        };
        for name in ["24V", "S1"] {
            picked(h, name);
            take(h, &format!("potential-{name}"));
        }
        picked(h, "24V");
        h.get_by_id(&author(COLOUR)).click();
        take(h, "potential-24V-colour");
        h.key_press(Key::Escape);
        selected(h, by_hand);
        take(h, "wire-by-hand");
        selected(h, fed);
        take(h, "wire-past-a-breaker");
        h.get_by_id("ecad.inspector.style.wire.type").scroll_to_me();
        take(h, "wire-past-a-breaker-type");
        let _ = cell(h, by_hand, ecad_app::wires::list::SIZE);
        let v = &mut h.state_mut().dialogs.reports.as_mut().unwrap().wires;
        let k = v.source.ids.iter().position(|x| *x == by_hand).unwrap();
        v.table.go_to(&v.source, &[k]);
        take(h, "wires");
    }
}
