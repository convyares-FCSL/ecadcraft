//! The question before a potential's wire changes (docs/user/wires.md, "The wire a potential takes"), on a page added to the
//! demo: it counts the wires that do change, past a contact too, No changes nothing, Yes is one step, and a command asks
//! nothing.

use std::collections::{BTreeMap, BTreeSet};

use ecad_app::settings::potentials::{MERGE, NAME, SMALLEST_SIZE};
use ecad_app::shell::sure::{DIALOG, NO, YES};
use ecad_electrical::styles::wire::{WireDraw, WireDraws};
use ecad_model::{PageId, WireId};
use ecad_widgets::table::ColumnId;
use eframe::egui::Key;
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};

use super::protected_incoming::{potential, with_potentials};
use super::rating::H;
use super::volt_drop::{demo, run};
use super::ways_to_a_load::{contact, lamp, line};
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
