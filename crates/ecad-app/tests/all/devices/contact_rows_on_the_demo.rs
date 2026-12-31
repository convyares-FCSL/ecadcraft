//! Which contacts a contact table lists, chosen on the demo: in the coil's Symbol card, and for the project on Settings ▸
//! References and contacts.

use super::contact_from_list_on_the_demo::shown;
use super::place_from_list_on_the_demo::{contacts, empty_page, named};
use crate::canvas::mouse::{Deltas, doc, head, shot};
use crate::common::ById;
use crate::plc::counts_on_the_demo::H;
use ecad_app::settings::{Section, lines, page};
use ecad_app::shell::cards::Card;
use ecad_electrical::references::devices::parse::rows_listed;
use ecad_model::objects::devices::TableRows;
use serde_json::json;

const ROWS: &str = "ecad.inspector.layout.contact-rows";

fn run(h: &mut H, command: &str, params: serde_json::Value) {
    h.state_mut().cad.run(command, params).unwrap();
    h.run_steps(4);
}

/// Two copies of -K01 on an empty page: main contacts, an NC drawn as one side of a change-over, an NO and a spare NO.
fn relays(deltas: &Deltas) -> (tempfile::TempDir, H) {
    let (tmp, mut h) = crate::plc::counts_on_the_demo::demo(deltas.clone());
    let k01 = named(&doc(&mut h), "-K01");
    run(&mut h, "ecadduplicate", json!({"device": k01.hex()}));
    run(&mut h, "ecadduplicate", json!({"device": k01.hex()}));
    empty_page(&mut h);
    for (tag, x) in [("-K12", 60), ("-K13", 200)] {
        contacts(&mut h, tag, "3P, 11/12 NC");
        for (symbol, dx) in [("coil", 0), ("power3", 30), ("nc", 70)] {
            run(&mut h, "place", json!({"device": tag, "symbol": symbol, "at": [x + dx, 220]}));
        }
        contacts(&mut h, tag, "3P, 11/12/14 CO, 23/24 NO, 33/34 NO");
        run(&mut h, "place", json!({"device": tag, "symbol": "no", "at": [x + 90, 220]}));
    }
    (tmp, h)
}

#[test]
fn the_symbol_card_chooses_which_contacts_the_table_lists() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_t, mut h) = relays(&deltas);
    // Tall enough that the card shows its sections without scrolling.
    h.set_size(eframe::egui::vec2(1920.0, 1400.0));
    shown(&mut h, "-K12");
    crate::inspector::tabs::only(&mut h, Card::Symbol);
    h.state_mut().settings.inspector.folded.set_folded("contacts", false, false);
    h.state_mut().settings.inspector.folded.set_folded("texts", false, true);
    h.run_steps(6);
    let k = named(&doc(&mut h), "-K12");
    let steps = head(&mut h);
    assert_eq!(rows_listed(&doc(&mut h), k), (TableRows::All, false), "the project's at first");
    h.get_by_id(&format!("{ROWS}.used only")).click();
    h.run_steps(4);
    assert_eq!((rows_listed(&doc(&mut h), k), head(&mut h)), ((TableRows::Used, true), steps + 1), "one step");
    if let Some(dir) = std::env::var_os("ECAD_TESTER_SHOTS").map(std::path::PathBuf::from) {
        std::fs::create_dir_all(&dir).unwrap();
        run(&mut h, "zoom", json!({"mode": "window", "p1": [-21, 100], "p2": [381, 260]}));
        h.run_steps(6);
        shot(&h, &deltas, &dir.join("contact-rows.png"));
    }
    h.get_by_id(&format!("{ROWS}.project")).click();
    h.run_steps(4);
    assert_eq!(rows_listed(&doc(&mut h), k), (TableRows::All, false));
}

#[test]
fn the_projects_choice_is_with_where_the_tables_go() {
    let deltas: Deltas = std::sync::Arc::default();
    let (_t, mut h) = crate::plc::counts_on_the_demo::demo(deltas.clone());
    // It is the line under the one that says where they go.
    let of_sheets: Vec<_> = lines::of(Section::Sheets).collect();
    let at = of_sheets.iter().position(|l| l.holds("print.contact_table_rows")).unwrap();
    assert_eq!(of_sheets[at - 1].own, Some(lines::Own::ContactTable));
    crate::common::open_setting(&mut h, "print.contact_table_rows");
    assert!(h.query_by_id(&format!("{}.print.contact_table_rows", page::VALUE)).is_some());
    if let Some(dir) = std::env::var_os("ECAD_TESTER_SHOTS").map(std::path::PathBuf::from) {
        shot(&h, &deltas, &dir.join("contact-rows-settings.png"));
    }
}
