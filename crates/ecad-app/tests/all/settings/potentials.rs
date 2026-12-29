//! Wiring ▸ Potentials: the table shows the project's potentials; the ribbon's Add potential writes a row in one
//! transaction; a cell asks for its own line (`wiresettings` with the whole table, `renamepotential` for a name),
//! each one transaction; a bad kind is refused under its cell; a rename onto an existing name asks before it
//! merges; Open potentials (a Checks fix) goes there, out of Settings.

use crate::common::ById;
use ecad_app::settings::potentials::{Ask, DESCRIPTION, KIND, KIND_BLANK, MERGE, MINIMUM_SIZE, NAME, NEW_KIND, NEW_NAME, Potentials, SUPPLY};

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

#[test]
fn potentials_are_edited_in_their_table_one_transaction_a_cell() {
    let mut h = harness_with(None);
    h.state_mut().open_potentials();
    h.run_steps(6);
    let row_of = |rows: &[PotentialSetting], name: &str| rows.iter().position(|r| r.name.as_str() == name).unwrap();
    // A new project's table: 24V is a line potential.
    let rows = h.state().settings.potentials.source.rows.clone();
    assert_eq!(rows[row_of(&rows, "24V")].kind, Some(ecad_model::connectivity::wiring::PotentialKind::Line));
    // Add potential: a name, Enter, one transaction.
    let before = head(&mut h);
    h.get_by_label(ADD).click();
    h.run_steps(3);
    h.get_by_id(NEW_NAME).type_text("48V");
    h.run_steps(1);
    h.key_press(Key::Enter);
    h.run_steps(6);
    // What it is in a circuit is asked before it is made; left blank it counts as a line, and its row says so.
    assert_eq!(head(&mut h), before, "nothing until it is answered");
    h.get_by_id(&format!("{NEW_KIND}.blank")).click();
    h.run_steps(6);
    assert_eq!(head(&mut h), before + 1, "one transaction");
    assert!(h.query_all_by_label_contains(KIND_BLANK).next().is_some(), "a blank kind says what it counts as");
    assert!(doc(&mut h).settings().wiring.potential("48V").is_some(), "the row is in the project");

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
    let asks = edit(&mut t, k, KIND, "line");
    let [Ask::Cell(_, KIND, line)] = asks.as_slice() else { panic!("{asks:?}") };
    ok(&mut h, line);
    assert_eq!(said(&mut h).as_deref(), Some("55-0-55, centre tapped"));
    let asks = edit(&mut t, k, DESCRIPTION, "");
    let [Ask::Cell(_, DESCRIPTION, line)] = asks.as_slice() else { panic!("{asks:?}") };
    ok(&mut h, line);
    assert_eq!(said(&mut h), None);
    // The smallest size of its wires, as people write it; blank clears it.
    let asks = edit(&mut t, k, MINIMUM_SIZE, "0.75 mm\u{b2}");
    let [Ask::Cell(_, MINIMUM_SIZE, line)] = asks.as_slice() else { panic!("{asks:?}") };
    ok(&mut h, line);
    let least = |h: &mut _| doc(h).settings().wiring.potential("48V").and_then(|p| p.minimum_size).map(|x| x.0);
    assert_eq!(least(&mut h), Some(0.75));
    let mut t = bare(h.state().settings.potentials.source.rows.clone());
    let asks = edit(&mut t, k, KIND, "line");
    let [Ask::Cell(_, KIND, line)] = asks.as_slice() else { panic!("{asks:?}") };
    ok(&mut h, line);
    assert_eq!(least(&mut h), Some(0.75), "another cell written keeps it");
    let asks = edit(&mut t, k, MINIMUM_SIZE, "");
    let [Ask::Cell(_, MINIMUM_SIZE, line)] = asks.as_slice() else { panic!("{asks:?}") };
    ok(&mut h, line);
    assert_eq!(least(&mut h), None);
    // A kind that is not line, neutral, return or earth is refused under the cell; nothing is asked.
    let asks = edit(&mut t, k, KIND, "phase");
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

/// A new potential takes the voltage its name says with the kind it says, and neither with another kind.
#[test]
fn a_new_potential_is_what_its_name_says() {
    use ecad_model::connectivity::wiring::PotentialKind;
    let mut h = harness_with(None);
    let mut add = |name: &str, kind: &str| {
        h.state_mut().open_potentials();
        h.run_steps(6);
        h.get_by_label(ADD).click();
        h.run_steps(3);
        h.get_by_id(NEW_NAME).type_text(name);
        h.run_steps(1);
        h.key_press(Key::Enter);
        h.run_steps(6);
        h.get_by_id(&format!("{NEW_KIND}.{kind}")).click();
        h.run_steps(6);
        let doc = doc(&mut h);
        let p = doc.settings().wiring.potential(name).unwrap();
        (p.kind, p.supply.map(|s| s.to_string()))
    };
    assert_eq!(add("-10V", "line"), (Some(PotentialKind::Line), Some("-10 V DC".into())));
    assert_eq!(add("0V-2", "return"), (Some(PotentialKind::Return), None));
    assert_eq!(add("12V", "blank"), (None, None), "left blank it says nothing");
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
    h.get_by_label(ADD).click();
    h.run_steps(3);
    h.get_by_id(NEW_NAME).type_text("TRY24");
    h.run_steps(1);
    h.key_press(Key::Enter);
    h.run_steps(6);
    // Enter again takes what its name suggests: a line.
    h.key_press(Key::Enter);
    h.run_steps(6);
    let made = doc(&mut h).settings().wiring.potential("TRY24").cloned().expect("the row is in the project");
    assert_eq!(made.kind, Some(ecad_model::connectivity::wiring::PotentialKind::Line));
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
