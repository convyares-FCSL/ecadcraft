//! Settings ▸ Pages and sheets ▸ Potentials: the table shows the project's potentials; Add potential
//! writes a row in one transaction; a cell asks for its own line (`wiresettings` with the whole table,
//! `renamepotential` for a name), each one transaction; a bad kind is refused under its cell; a rename
//! onto an existing name asks before it merges; the table has its own tab, which Open potentials opens.

use ecad_app::settings::potentials::{ADD, Ask, KIND, MERGE, NAME, Potentials, SUPPLY};
use ecad_electrical::wires::commands::nets::PotentialSetting;
use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;

use crate::canvas::mouse::{doc, harness_with, head, ok};

/// The table alone, with what it asked for.
struct Bare {
    p: Potentials,
    asks: Vec<Ask>,
}

fn bare(rows: Vec<PotentialSetting>) -> Harness<'static, Bare> {
    let mut p = Potentials::default();
    p.refresh(1, || Some(rows));
    let mut h =
        Harness::builder().with_context_setup(cadcraft_ui_egui::framework::install_headless).with_size(egui::vec2(1200.0, 800.0)).build_ui_state(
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
    h.get_by_label("ecad.projectsettings.potentials.new").type_text("48V");
    h.run_steps(1);
    h.key_press(Key::Enter);
    h.run_steps(6);
    assert_eq!(head(&mut h), before + 1, "one transaction");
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
    // A kind that is not line, return or earth is refused under the cell; nothing is asked.
    let asks = edit(&mut t, k, KIND, "neutral");
    assert!(asks.is_empty(), "{asks:?}");
    assert!(t.state().p.table.refusal.is_some(), "the refusal is under the cell");
    // Renaming onto an existing name asks first.
    let asks = edit(&mut t, k, NAME, "24V");
    assert!(asks.is_empty(), "{asks:?}");
    assert_eq!(t.state().p.merge, Some(("48V".into(), "24V".into())));
    assert!(t.query_by_label(MERGE).is_some(), "Merge is offered");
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

#[test]
fn potentials_have_their_own_tab_and_open_potentials_shows_it() {
    let mut h = harness_with(None);
    // Pages and sheets shows a Potentials tab beside Page types and Text styles, in view.
    h.state_mut().open_settings(ecad_app::settings::Section::Pages);
    h.run_steps(4);
    let screen = h.ctx.content_rect();
    let tab = "ecad.settings.pages.tabs.potentials";
    assert!(screen.contains_rect(h.get_by_label(tab).rect()), "the Potentials tab is in view");
    // Open potentials (the Checks fix) goes to that tab.
    h.state_mut().open_settings(ecad_app::settings::Section::Standards);
    h.run_steps(2);
    h.state_mut().open_potentials();
    h.run_steps(6);
    assert_eq!(h.state().settings.section, ecad_app::settings::Section::Potentials);
    let add = h.get_by_label(ADD).rect();
    assert!(screen.contains_rect(add), "Add potential at {add:?}, the window {screen:?}");
    // The table with every row is in view.
    h.get_by_label(ADD).click();
    h.run_steps(3);
    h.get_by_label("ecad.projectsettings.potentials.new").type_text("TRY24");
    h.run_steps(1);
    h.key_press(Key::Enter);
    h.run_steps(6);
    assert!(doc(&mut h).settings().wiring.potential("TRY24").is_some(), "the row is in the project");
    let n = h.state().settings.potentials.source.rows.len();
    let rows: Vec<egui::Rect> = h.query_all_by_role(egui::accesskit::Role::Row).map(|r| r.rect()).collect();
    assert_eq!(rows.len(), n, "every potential is a row on screen");
    assert!(rows.iter().all(|r| screen.contains_rect(*r)), "rows at {rows:?}, the window {screen:?}");
}
