//! A wire's number, potential, type, colour and size set in Wiring ▸ Wires, on one row or on all that are picked, and in the
//! panel beside them (docs/user/wires.md, "Change wires in the table"), on a page added to the demo.

use ecad_app::shell::sure::{DIALOG, NO, YES};
use ecad_app::shell::theme::Choice;
use ecad_app::wires::list::{COLOUR, LENGTH, PAGE, POTENTIAL, SIZE, WIRE, WIRE_TYPE};
use ecad_app::wires::set::author;
use ecad_model::connectivity::wiring::wire_number;
use ecad_model::{PageId, WireId};
use ecad_widgets::Theme;
use ecad_widgets::table::{Cell, ColumnId, Dir, TableSource as _};
use eframe::egui::Key;
use egui_kittest::kittest::Queryable;
use serde_json::json;

use super::rating::H;
use super::volt_drop::{demo, run};
use super::ways_to_a_load::line;
use crate::canvas::mouse::{Deltas, doc, head};
use crate::common::{ById, has_key};

/// A new page with three wires of one net on S7, one on 24V, and two cores of the cable -W95.
struct Drawn {
    net: [WireId; 3],
    other: WireId,
    cores: [WireId; 2],
}

fn drawn(h: &mut H) -> Drawn {
    let page: PageId = serde_json::from_value(run(h, "newpage", json!({"title": "Rows"}))["page"].clone()).unwrap();
    run(h, "openpage", json!({"page": page.hex()}));
    let mut row = |y: f64, n: u32, potential: &str| -> Vec<WireId> {
        let at = |i: u32| [70.0 + 40.0 * f64::from(i), y];
        for i in 0..n {
            run(h, "place", json!({"symbol": "terminal_block", "at": at(i)}));
        }
        (1..n).map(|i| line(h, &[at(i - 1), at(i)], Some(potential)).unwrap()).collect()
    };
    let net = row(250.0, 4, "S7").try_into().unwrap();
    let other = row(220.0, 2, "24V")[0];
    let cores = [row(190.0, 2, "L1")[0], row(180.0, 2, "N")[0]];
    run(h, "cableslash", json!({"from": [90, 195], "to": [90, 175], "tag": "-W95"}));
    Drawn { net, other, cores }
}

/// Wiring ▸ Wires with the rows of `wires` picked, the first of them first.
fn rows(h: &mut H, wires: &[WireId]) -> Vec<usize> {
    super::rating::show(h, ecad_app::shell::ListsView::Wires);
    // The last page first: the wires drawn here stand together at the top.
    let v = &mut h.state_mut().dialogs.reports.as_mut().unwrap().wires;
    v.set_group(3);
    v.table.view.set_sort(&v.source, Some((PAGE, Dir::Desc)));
    h.run_steps(2);
    let v = &mut h.state_mut().dialogs.reports.as_mut().unwrap().wires;
    let keys: Vec<usize> = wires.iter().map(|w| v.source.ids.iter().position(|x| x == w).unwrap()).collect();
    v.table.go_to(&v.source, &keys);
    h.run_steps(4);
    keys
}

fn edit(h: &mut H, k: usize, col: ColumnId) -> bool {
    let v = &mut h.state_mut().dialogs.reports.as_mut().unwrap().wires;
    let started = v.table.start_edit(&v.source, k, col);
    h.run_steps(4);
    started
}

/// `text` typed over cell `col` of row `k`, and Enter.
fn typed(h: &mut H, k: usize, col: ColumnId, text: &str) {
    assert!(edit(h, k, col));
    h.state_mut().dialogs.reports.as_mut().unwrap().wires.table.edit.as_mut().unwrap().text = text.into();
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(4);
}

/// The item that says `words` picked in the list of cell `col` of row `k`.
fn pick(h: &mut H, k: usize, col: ColumnId, words: &str) {
    assert!(edit(h, k, col));
    h.get_by_label(words).click();
    h.run_steps(4);
}

fn cell(h: &mut H, w: WireId, col: ColumnId) -> Cell {
    let s = &h.state().dialogs.reports.as_ref().unwrap().wires.source;
    s.cell(s.ids.iter().position(|x| *x == w).unwrap(), col)
}

fn text(h: &mut H, w: WireId, col: ColumnId) -> String {
    match cell(h, w, col) {
        Cell::Input(t) | Cell::Colour(_, t) | Cell::Read { text: t, .. } => t,
        c => panic!("{c:?}"),
    }
}

fn numbers(h: &mut H, wires: &[WireId]) -> Vec<Option<String>> {
    let d = doc(h);
    wires.iter().map(|w| wire_number(&d, *w)).collect()
}

fn refusal(h: &H) -> Option<String> {
    h.state().dialogs.reports.as_ref().unwrap().wires.table.refusal.as_ref().map(|r| r.message.clone())
}

#[test]
fn a_type_colour_size_and_length_are_for_every_row_picked_and_one_undo() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let d = drawn(h);
    run(h, "setstyle", json!({"catalogue": "wire", "new": true, "name": "Control wire"}));
    let few = [d.net[0], d.other, d.cores[0]];
    for (col, words, shown) in [(COLOUR, "Orange", "OG (by hand)"), (WIRE_TYPE, "Control wire", "Control wire (by hand)")] {
        let (k, before) = (rows(h, &few), head(h));
        let core = text(h, d.cores[0], col);
        pick(h, k[0], col, words);
        assert_eq!(head(h), before + 1, "{words}: one step");
        assert_eq!([text(h, d.net[0], col), text(h, d.other, col)], [shown, shown]);
        assert_ne!(text(h, d.net[1], col), shown, "a row that is not picked");
        assert_eq!(text(h, d.cores[0], col), core, "a core keeps what its cable gives it");
        // Given back, for all of them.
        pick(h, k[0], col, "Take its potential's");
        assert_eq!(head(h), before + 2);
        assert!(text(h, d.other, col).ends_with("(from 24V)"));
    }
    let (k, before) = (rows(h, &few), head(h));
    typed(h, k[1], LENGTH, "1.5");
    let length = |h: &mut H, w: WireId| doc(h).wires()[&w].length.map(|l| l.to_string());
    assert_eq!((head(h), length(h, d.net[0]).is_some(), length(h, d.other).is_some()), (before + 1, true, true));
    run(h, "undo", json!({}));
    assert_eq!((length(h, d.net[0]), length(h, d.other)), (None, None), "one undo");
}

/// Another potential is the whole net's: which wires follow is said before anything is done, and what is by hand stays.
#[test]
fn a_potential_says_which_wires_follow_before_it_is_done() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let d = drawn(h);
    run(h, "setprop", json!({"wire": d.net[2], "key": "size", "value": "1"}));
    let before = head(h);
    for (answer, steps) in [(NO, 0), (YES, 1)] {
        let k = rows(h, &[d.net[0], d.other]);
        pick(h, k[0], POTENTIAL, "0V");
        assert!(has_key(h, DIALOG), "it asks");
        assert_eq!(head(h), before, "asking records nothing");
        assert!(h.query_all_by_label_contains("2 more wires on 1 page change potential too").next().is_some());
        assert!(h.query_all_by_label_contains("1 keeps what is set by hand.").next().is_some());
        h.get_by_id(answer).click();
        h.run_steps(6);
        assert_eq!(head(h), before + steps);
    }
    for w in d.net.into_iter().chain([d.other]) {
        assert_eq!(text(h, w, POTENTIAL), "0V");
    }
    assert_eq!(text(h, d.net[2], SIZE), "1 mm\u{b2} (by hand)");
    // All of the net picked: none follows, so nothing is asked.
    let k = rows(h, &d.net);
    pick(h, k[0], POTENTIAL, "24V");
    assert!(!has_key(h, DIALOG));
    assert_eq!((head(h), text(h, d.net[1], POTENTIAL).as_str()), (before + 2, "24V"));
    // The one the cell shows already, for the other row picked.
    let k = rows(h, &[d.net[0], d.other]);
    pick(h, k[0], POTENTIAL, "24V");
    assert_eq!((head(h), text(h, d.other, POTENTIAL).as_str()), (before + 3, "24V"));
}

/// Set potential on a wire's wheel asks what the list asks, and an agent's command answers with what follows and asks nothing
/// (docs/user/wires.md, "Change wires in the table").
#[test]
fn set_potential_on_the_wheel_asks_as_the_list_does() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let d = drawn(h);
    let before = head(h);
    let set = |h: &mut H, w: WireId, to: &str| {
        super::rewired::selected(h, w);
        let t = h.state_mut().target_from_selection().expect("the wire");
        let action = ecad_app::commands::actions::find("wire.potential").unwrap();
        let r = h.state_mut().run_action(action, Some(&t), Some(json!(to)));
        h.run_steps(4);
        r.map_err(|e| e.to_string())
    };
    for (answer, steps) in [(NO, 0), (YES, 1)] {
        set(h, d.net[0], "0V").unwrap();
        assert!(has_key(h, DIALOG), "it asks");
        assert_eq!(head(h), before, "asking records nothing");
        assert!(h.query_all_by_label_contains("2 more wires on 1 page change potential too").next().is_some());
        h.get_by_id(answer).click();
        h.run_steps(6);
        assert_eq!(head(h), before + steps);
    }
    // A wire alone on its net: none follows, so it is done at once.
    set(h, d.other, "0V").unwrap();
    assert!(!has_key(h, DIALOG));
    assert_eq!(head(h), before + 2);
    // What the command refuses is said, not asked about.
    let long = "x".repeat(10_000);
    assert!(set(h, d.net[0], &long).is_err());
    assert!(!has_key(h, DIALOG));
    let r = run(h, "potential", json!({"wire": d.net[0].hex(), "value": "24V"}));
    h.run_steps(4);
    assert_eq!((r["follow"]["wires"].as_u64(), has_key(h, DIALOG), head(h)), (Some(2), false, before + 3), "{r}");
}

/// One number for the wires that share one, and never the same number twice by chance.
#[test]
fn a_number_follows_the_projects_rule() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let d = drawn(h);
    run(h, "renumberwires", json!({"scope": "all"}));
    let k = rows(h, &d.net[..1]);
    assert!(h.query_all_by_label_contains("is on 3 wires: a new number is for all of them").next().is_some(), "it says so first");
    let before = head(h);
    typed(h, k[0], WIRE, "HAND-1");
    assert_eq!((head(h), numbers(h, &d.net)), (before + 1, vec![Some("HAND-1".to_string()); 3]));

    // The number of another net, and one for wires that have a number each, are refused under the cell.
    let taken = numbers(h, &[d.other]).remove(0).unwrap();
    let k = rows(h, &d.net[..1]);
    typed(h, k[0], WIRE, &taken);
    let now = numbers(h, &[d.net[0], d.other]);
    let why = refusal(h).unwrap_or_else(|| panic!("{taken}: {now:?}"));
    assert!(why.contains("is the number of another net already") && !why.contains("conflict"), "{why}");
    let k = rows(h, &[d.net[0], d.other]);
    typed(h, k[0], WIRE, "BOTH");
    assert!(refusal(h).unwrap().contains("one number cannot be for all of them"));
    assert_eq!((head(h), numbers(h, &d.net[..1])), (before + 1, vec![Some("HAND-1".to_string())]));

    // Emptied, it is the project's to give again.
    let k = rows(h, &d.net);
    typed(h, k[0], WIRE, "");
    assert_eq!(head(h), before + 2);
    assert!(!doc(h).wires()[&d.net[0]].number_fixed());
}

/// A core's cells say which core of which cable it is, take nothing, and lead to the cable.
#[test]
fn a_cores_cells_lead_to_its_cable() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let d = drawn(h);
    let k = rows(h, &d.cores[..1])[0];
    let kind = text(h, d.cores[0], WIRE_TYPE);
    assert!(kind.starts_with("Core ") && kind.ends_with("of -W95"), "{kind}");
    for col in [WIRE_TYPE, COLOUR, SIZE] {
        assert!(!edit(h, k, col), "{col:?}");
        assert!(text(h, d.cores[0], col).ends_with("(-W95)") || col == WIRE_TYPE);
    }
    h.query_all_by_label_contains(&kind).last().unwrap().click();
    h.run_steps(6);
    let r = h.state().dialogs.reports.as_ref().unwrap();
    let cable = r.cables.selected().map(|k| r.cables.ids[k]);
    assert_eq!(cable, doc(h).cables_of(d.cores[0]).first().copied());
}

/// The panel takes what the list takes, for the wire it names.
#[test]
fn the_panels_boxes_take_what_the_list_takes() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let d = drawn(h);
    rows(h, &d.net[..1]);
    let before = head(h);
    for (col, value, shown) in [(COLOUR, "OG", "OG (by hand)"), (COLOUR, "", ""), (WIRE_TYPE, "", "")] {
        h.get_by_id(&author(col)).click();
        h.run_steps(3);
        h.get_by_id(&format!("{}.{value}", author(col))).click();
        h.run_steps(4);
        assert!(shown.is_empty() || text(h, d.net[0], col) == shown);
    }
    assert_eq!(head(h), before + 2, "one step each, and none for what it has already");
    h.get_by_id(&author(POTENTIAL)).click();
    h.run_steps(3);
    h.get_by_id(&format!("{}.24V", author(POTENTIAL))).click();
    h.run_steps(4);
    h.get_by_id(YES).click();
    h.run_steps(6);
    assert_eq!(text(h, d.net[1], POTENTIAL), "24V");
    h.get_by_id(&author(WIRE)).click();
    h.run_steps(2);
    h.key_press_modifiers(eframe::egui::Modifiers::COMMAND, Key::A);
    h.get_by_id(&author(WIRE)).type_text("P-1");
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(4);
    assert_eq!(numbers(h, &d.net), vec![Some("P-1".to_string()); 3]);
    // A core has no box for what its cable gives it.
    rows(h, &d.cores[..1]);
    for col in [WIRE_TYPE, COLOUR, SIZE] {
        assert!(!has_key(h, &author(col)), "{col:?}");
    }
    assert!(has_key(h, &author(POTENTIAL)));
}

/// Pictures of several rows picked with a list open, the panel, a core and the question, to `$ECAD_TESTER_SHOTS` when it is set.
#[test]
fn pictures_of_wires_set_in_the_list() {
    let Some(out) = crate::pages::project_panel::shots() else { return };
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo(deltas.clone());
    let h = &mut h;
    let d = drawn(h);
    run(h, "renumberwires", json!({"scope": "all"}));
    for (w, tall, theme) in [(1366.0, 768.0, Theme::LIGHT), (1920.0, 1080.0, Theme::DARK), (1366.0, 768.0, Theme::DARK)] {
        h.state_mut().shell.state.theme = Choice::One(theme);
        let light = if theme == Theme::LIGHT { "-light" } else { "" };
        h.set_size(eframe::egui::vec2(w, tall));
        let take = |h: &mut H, name: &str| {
            h.run_steps(6);
            let _ = crate::canvas::mouse::shot(h, &deltas, &out.join(format!("{name}-{w}x{tall}{light}.png")));
        };
        rows(h, &d.net[..1]);
        take(h, "panel");
        rows(h, &d.cores[..1]);
        take(h, "core");
        let k = rows(h, &[d.net[0], d.net[1], d.other, d.cores[0]]);
        take(h, "rows");
        for (col, name) in [(WIRE_TYPE, "rows-type"), (COLOUR, "rows-colour"), (POTENTIAL, "rows-potential")] {
            assert!(edit(h, k[0], col));
            take(h, name);
            h.key_press(Key::Escape);
            h.run_steps(4);
        }
        let k = rows(h, &[d.net[0], d.other]);
        pick(h, k[0], POTENTIAL, "0V");
        take(h, "question");
        h.get_by_id(NO).click();
        h.run_steps(4);
    }
}
