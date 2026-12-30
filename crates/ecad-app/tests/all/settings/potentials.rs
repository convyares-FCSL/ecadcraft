//! Wiring ▸ Potentials: the table shows the project's potentials; the ribbon's Add potential adds a row at once
//! and its name is typed in its cell; a cell asks for its own line (`wiresettings` with the whole table, `renamepotential` for a name),
//! each one transaction; a bad kind is refused under its cell; a rename onto an existing name asks before it
//! merges; Open potentials (a Checks fix) goes there, out of Settings.

use crate::common::ById;
use ecad_app::settings::potentials::{Ask, DESCRIPTION, KIND, KIND_BLANK, MERGE, NAME, Potentials, SMALLEST_SIZE, SUPPLY};

/// The ribbon's button.
const ADD: &str = "Add potential";
use ecad_electrical::wires::commands::nets::PotentialSetting;
use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use crate::canvas::mouse::{Deltas, doc, harness_with, head, ok};

/// The table alone, with what it asked for.
struct Bare {
    p: Potentials,
    asks: Vec<Ask>,
}

fn bare(rows: Vec<PotentialSetting>) -> Harness<'static, Bare> {
    let mut p = Potentials::default();
    p.refresh(1, || Some(rows));
    let mut h =
        Harness::builder().with_context_setup(ecad_app::shell::runtime::install_headless).with_size(egui::vec2(1200.0, 800.0)).build_ui_state(
            |ui, s: &mut Bare| {
                let asks = s.p.show(ui, true);
                s.asks.extend(asks);
            },
            Bare { p, asks: Vec::new() },
        );
    h.run_steps(3);
    h
}

/// Type `text` into cell (`k`, `col`), press Enter, and take what the table asked for.
fn edit(h: &mut Harness<'static, Bare>, k: usize, col: ecad_widgets::table::ColumnId, text: &str) -> Vec<Ask> {
    let s = h.state_mut();
    assert!(s.p.table.start_edit(&s.p.source, k, col), "the cell is set here");
    s.p.table.edit.as_mut().unwrap().text = text.into();
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(3);
    std::mem::take(&mut h.state_mut().asks)
}

/// **Add potential**: its row is there at once with its name to be typed, and the table is told `name`, Enter.
fn add_named(h: &mut Harness<'static, ecad_app::shell::app::App>, name: &str) {
    h.get_by_label(ADD).click();
    h.run_steps(8);
    let cell = h.state().settings.potentials.table.edit.as_ref().map(|e| e.col);
    assert_eq!(cell, Some(NAME), "the name is ready to type");
    h.state_mut().settings.potentials.table.edit.as_mut().unwrap().text = name.into();
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(8);
}

#[test]
fn potentials_are_edited_in_their_table_one_transaction_a_cell() {
    let mut h = harness_with(None);
    h.state_mut().open_potentials();
    h.run_steps(6);
    let row_of = |rows: &[PotentialSetting], name: &str| rows.iter().position(|r| r.name.as_str() == name).unwrap();
    // A new project's table: 24V is DC +.
    let rows = h.state().settings.potentials.source.rows.clone();
    assert_eq!(rows[row_of(&rows, "24V")].kind, Some(ecad_model::connectivity::wiring::PotentialKind::DcPlus));
    // Add potential: the row at once, then its name.
    let before = head(&mut h);
    h.get_by_label(ADD).click();
    h.run_steps(8);
    assert_eq!(head(&mut h), before + 1, "the row is there at once, one transaction");
    assert!(doc(&mut h).settings().wiring.potential("New").is_some_and(|p| p.kind.is_none()), "nothing is said of it yet");
    assert!(h.query_all_by_label_contains(KIND_BLANK).next().is_some(), "a blank kind says that it is");
    // Left there, it is a potential like another: a name typed later only names it.
    h.key_press(Key::Escape);
    h.run_steps(4);
    let k = row_of(&h.state().settings.potentials.source.rows, "New");
    let p = &mut h.state_mut().settings.potentials;
    assert!(p.table.start_edit(&p.source, k, NAME));
    p.table.edit.as_mut().unwrap().text = "48V".into();
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(6);
    assert_eq!(head(&mut h), before + 2, "one transaction");
    assert!(doc(&mut h).settings().wiring.potential("48V").is_some_and(|p| p.kind.is_none()), "it is renamed, and nothing filled in");

    // The cells, on the table alone.
    let rows = h.state().settings.potentials.source.rows.clone();
    let k = row_of(&rows, "48V");
    let mut t = bare(rows);
    // Its supply, typed as people write it: the whole table with it.
    let asks = edit(&mut t, k, SUPPLY, "48 V DC");
    let [Ask::Cell(key, SUPPLY, line)] = asks.as_slice() else { panic!("{asks:?}") };
    assert_eq!(*key, k);
    assert!(line.starts_with("wiresettings ") && line.contains(r#""supply":"48 V DC""#), "{line}");
    let before = head(&mut h);
    ok(&mut h, line);
    assert_eq!(head(&mut h), before + 1, "one transaction");
    assert!(doc(&mut h).settings().wiring.potential("48V").and_then(|p| p.supply).is_some(), "the supply is stored");
    // What it is, in the person's own words: stored as typed, shown in its cell, and a blank clears it.
    let asks = edit(&mut t, k, DESCRIPTION, "55-0-55, centre tapped");
    let [Ask::Cell(_, DESCRIPTION, line)] = asks.as_slice() else { panic!("{asks:?}") };
    ok(&mut h, line);
    let said = |h: &mut _| doc(h).settings().wiring.potential("48V").and_then(|p| p.description.clone()).map(|d| d.to_string());
    assert_eq!(said(&mut h).as_deref(), Some("55-0-55, centre tapped"));
    h.state_mut().open_potentials();
    h.run_steps(6);
    assert!(h.query_by_label_contains("55-0-55, centre tapped").is_some(), "the table shows it");
    let mut t = bare(h.state().settings.potentials.source.rows.clone());
    // Another cell written keeps it; its own, blank, clears it.
    let asks = edit(&mut t, k, KIND, "DC +");
    let [Ask::Cell(_, KIND, line)] = asks.as_slice() else { panic!("{asks:?}") };
    ok(&mut h, line);
    assert_eq!(said(&mut h).as_deref(), Some("55-0-55, centre tapped"));
    let asks = edit(&mut t, k, DESCRIPTION, "");
    let [Ask::Cell(_, DESCRIPTION, line)] = asks.as_slice() else { panic!("{asks:?}") };
    ok(&mut h, line);
    assert_eq!(said(&mut h), None);
    // The smallest size of its wires, as people write it; blank clears it.
    let asks = edit(&mut t, k, SMALLEST_SIZE, "0.75 mm\u{b2}");
    let [Ask::Cell(_, SMALLEST_SIZE, line)] = asks.as_slice() else { panic!("{asks:?}") };
    ok(&mut h, line);
    let least = |h: &mut _| doc(h).settings().wiring.potential("48V").and_then(|p| p.smallest_size).and_then(|x| x.mm2());
    assert_eq!(least(&mut h), Some(0.75));
    let mut t = bare(h.state().settings.potentials.source.rows.clone());
    let asks = edit(&mut t, k, KIND, "DC +");
    let [Ask::Cell(_, KIND, line)] = asks.as_slice() else { panic!("{asks:?}") };
    ok(&mut h, line);
    assert_eq!(least(&mut h), Some(0.75), "another cell written keeps it");
    let asks = edit(&mut t, k, SMALLEST_SIZE, "");
    let [Ask::Cell(_, SMALLEST_SIZE, line)] = asks.as_slice() else { panic!("{asks:?}") };
    ok(&mut h, line);
    assert_eq!(least(&mut h), None);
    // A kind that is none of the list is refused under the cell; nothing is asked.
    let asks = edit(&mut t, k, KIND, "line");
    assert!(asks.is_empty(), "{asks:?}");
    assert!(t.state().p.table.refusal.is_some(), "the refusal is under the cell");
    // Renaming onto an existing name asks first.
    let asks = edit(&mut t, k, NAME, "24V");
    assert!(asks.is_empty(), "{asks:?}");
    assert_eq!(t.state().p.merge, Some(("48V".into(), "24V".into())));
    assert!(t.query_by_id(MERGE).is_some(), "Merge is offered");
    t.state_mut().p.merge = None;
    // A plain rename is renamepotential, one transaction.
    let asks = edit(&mut t, k, NAME, "48VDC");
    let [Ask::Cell(_, NAME, line)] = asks.as_slice() else { panic!("{asks:?}") };
    assert_eq!(line, r#"renamepotential {"from":"48V","to":"48VDC"}"#);
    let before = head(&mut h);
    ok(&mut h, line);
    assert_eq!(head(&mut h), before + 1, "one transaction");
    assert!(doc(&mut h).settings().wiring.potential("48VDC").is_some());
}

/// What a new potential's name says is filled in and told; a name that says nothing leaves the kind blank, and that is told too.
#[test]
fn a_new_potential_is_what_its_name_says() {
    use ecad_model::connectivity::wiring::PotentialKind;
    let mut h = harness_with(None);
    let mut add = |name: &str, told: &str| {
        h.state_mut().open_potentials();
        h.run_steps(6);
        let before = head(&mut h);
        add_named(&mut h, name);
        assert_eq!(head(&mut h), before + 2, "the row, then its name with what it says");
        assert!(h.query_all_by_label_contains(told).next().is_some(), "{name}: {told}");
        let doc = doc(&mut h);
        assert!(doc.settings().wiring.potential("New").is_none(), "the row that was added is the one named");
        let p = doc.settings().wiring.potential(name).unwrap();
        (p.kind, p.supply.map(|s| s.to_string()), p.prefix.as_ref().map(ToString::to_string))
    };
    let prefix = |p: &str| Some(p.to_string());
    let minus = add("-10V", "Filled in from the name -10V: DC \u{2212}, -10 V DC.");
    assert_eq!(minus, (Some(PotentialKind::DcMinus), Some("-10 V DC".into()), prefix("-10V-")));
    assert_eq!(add("0V-2", "Filled in from the name 0V-2"), (Some(PotentialKind::Dc0V), None, prefix("0V-2-")));
    assert_eq!(add("HEAT", "The name HEAT does not say what it is"), (None, None, prefix("HEAT-")), "it is not taken for a phase");
}

/// A new row given the name of another potential is refused under its cell; both stay as they were.
#[test]
fn a_new_potential_never_takes_the_name_of_another() {
    let mut h = harness_with(None);
    h.state_mut().open_potentials();
    h.run_steps(6);
    let before = doc(&mut h).settings().wiring.potentials.len();
    add_named(&mut h, "24V");
    assert!(h.state().settings.potentials.table.refusal.is_some());
    assert_eq!(h.state().settings.potentials.merge, None, "nothing was drawn on it: there is nothing to join");
    assert_eq!(doc(&mut h).settings().wiring.potentials.len(), before + 1);
}

/// Properties sets the values of the potential picked, each one transaction, as the table does.
#[test]
fn the_panel_of_a_potential_takes_typing() {
    use ecad_model::connectivity::wiring::PotentialKind;
    let mut h = harness_with(None);
    h.state_mut().open_potentials();
    h.run_steps(6);
    add_named(&mut h, "HEAT");
    for (key, text) in [("description", "Heater feed"), ("supply", "48 V DC"), ("prefix", "H")] {
        let before = head(&mut h);
        let field = h.get_by_id(&format!("{}.{key}", ecad_app::workspace::detail::DETAIL_FIELD));
        field.focus();
        h.run_steps(2);
        h.key_press_modifiers(egui::Modifiers::COMMAND, Key::A);
        h.run_steps(1);
        h.get_by_id(&format!("{}.{key}", ecad_app::workspace::detail::DETAIL_FIELD)).type_text(text);
        h.run_steps(2);
        h.key_press(Key::Enter);
        h.run_steps(6);
        assert_eq!(head(&mut h), before + 1, "{key}: one transaction");
    }
    let is = doc(&mut h).settings().wiring.potential("HEAT").cloned().unwrap();
    assert_eq!(is.description.map(|d| d.to_string()).as_deref(), Some("Heater feed"));
    assert_eq!(is.supply.map(|s| s.to_string()).as_deref(), Some("48 V DC"));
    assert_eq!(is.prefix.map(|p| p.to_string()).as_deref(), Some("H"));
    // A kind that is none of the others.
    let k = h.state().settings.potentials.source.rows.iter().position(|r| r.name.as_str() == "HEAT").unwrap();
    let mut t = bare(h.state().settings.potentials.source.rows.clone());
    let asks = edit(&mut t, k, KIND, "Custom");
    let [Ask::Cell(_, KIND, line)] = asks.as_slice() else { panic!("{asks:?}") };
    ok(&mut h, line);
    assert_eq!(doc(&mut h).settings().wiring.potential("HEAT").unwrap().kind, Some(PotentialKind::Custom));
}

#[test]
fn potentials_have_their_own_tab_and_open_potentials_shows_it() {
    let deltas = Deltas::default();
    let mut h = harness_with(Some(deltas.clone()));
    // Settings has no Potentials page: they are Wiring's.
    h.state_mut().open_settings(ecad_app::settings::Section::PageTypes);
    h.run_steps(4);
    assert!(h.query_by_id("ecad.settings.pages.tabs.potentials").is_none(), "no Potentials tab in Settings");
    // Open potentials (the Checks fix) leaves Settings for Wiring ▸ Potentials.
    h.state_mut().open_potentials();
    h.run_steps(6);
    assert!(!h.state().shell.settings_open && h.state().potentials_shown(), "Wiring ▸ Potentials");
    let screen = h.ctx.content_rect();
    let add = h.get_by_label(ADD).rect();
    assert!(screen.contains_rect(add), "Add potential at {add:?}, the window {screen:?}");
    // The table with every row is in view.
    add_named(&mut h, "TRY24");
    let made = doc(&mut h).settings().wiring.potential("TRY24").cloned().expect("the row is in the project");
    assert_eq!(made.kind, None, "its name says nothing");
    // For the picture: a transformer's secondary, said in words.
    let mut rows = h.state().settings.potentials.source.rows.clone();
    let k = rows.iter().position(|r| r.name.as_str() == "TRY24").unwrap();
    let mut t = bare(std::mem::take(&mut rows));
    let asks = edit(&mut t, k, DESCRIPTION, "55-0-55, centre tapped");
    let [Ask::Cell(_, _, line)] = asks.as_slice() else { panic!("{asks:?}") };
    ok(&mut h, line);
    h.run_steps(6);
    crate::pages::project_panel::take(&h, &deltas, "potentials-description.png");
    let n = h.state().settings.potentials.source.rows.len();
    let rows: Vec<egui::Rect> = h.query_all_by_role(egui::accesskit::Role::Row).map(|r| r.rect()).collect();
    assert_eq!(rows.len(), n, "every potential is a row on screen");
    assert!(rows.iter().all(|r| screen.contains_rect(*r)), "rows at {rows:?}, the window {screen:?}");
}
