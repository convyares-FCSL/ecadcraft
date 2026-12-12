//! Report sheets as pages of the book, on the demo: its terminal strip -X02 grown to 120 blocks gives a terminal
//! plan that runs onto several sheets.

use ecad_model::PageId;

use crate::pages::project_panel::{doc, ok};
use crate::shell::on_the_demo::{H, demo};

/// The demo with -X02 at 120 blocks and its terminal plan as page 400, shown; the plan's page and sheet count.
fn long_plan(h: &mut H) -> (PageId, usize) {
    let strip = doc(h).components_tagged("-X02")[0];
    ok(h, &format!(r#"setprop {{"device": "{}", "key": "terminal_blocks", "value": "120"}}"#, strip.hex()));
    ok(h, r#"newpage {"generated": "terminal_blocks", "number": "400"}"#);
    h.run_steps(4);
    let page = *doc(h).page_order().iter().find(|p| ecad_model::document::book::stored_number(&doc(h), **p) == Some("400")).expect("page 400");
    let sheets = h.state().panel.sheets().numbers.len();
    assert!(sheets >= 3, "the plan runs onto several sheets ({sheets})");
    (page, sheets)
}

/// Page Down steps through a report's sheets before the next page, Page Up back; the sheet shown is the one the
/// Book marks.
#[test]
fn page_down_steps_through_the_demo_reports_sheets() {
    let (mut h, dir, _) = demo("sheets");
    let (page, sheets) = long_plan(&mut h);
    h.state_mut().show_page(page).unwrap();
    h.run_steps(3);
    for k in 1..sheets {
        h.state_mut().step_page(true);
        h.run_steps(3);
        assert_eq!(h.state().panel.active, Some(page), "still the plan at sheet {k}");
        assert_eq!(h.state().panel.sheets().shown, k, "sheet {} shown", k + 1);
    }
    h.state_mut().step_page(false);
    h.run_steps(3);
    assert_eq!(h.state().panel.sheets().shown, sheets - 2, "Page Up goes back a sheet");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A sheet's number names that sheet as a page of the book: Print Book and DXF of `401` give one sheet, and a range
/// over the plan's sheets gives those.
#[test]
fn a_sheet_number_prints_that_sheet_of_the_demo_report() {
    ecad_engine::export::printbook::install_io();
    let (mut h, dir, _) = demo("print");
    let (_, sheets) = long_plan(&mut h);
    let print = |h: &mut H, pages: &str| {
        let scope = serde_json::from_value(serde_json::json!({ "pages": pages })).unwrap();
        let params = ecad_engine::reports::commands::PrintbookParams { scope: Some(scope), ..Default::default() };
        ecad_engine::commands::call::<ecad_engine::reports::commands::Printbook>(&mut h.state_mut().cad.session, params).unwrap()
    };
    assert_eq!(print(&mut h, "401").sheets, 1, "sheet 2 alone");
    assert_eq!(print(&mut h, "400").sheets, 1, "the plan's first sheet alone");
    assert_eq!(print(&mut h, "401-402").sheets, 2, "a range of its sheets");
    assert_eq!(print(&mut h, &format!("400-{}", 400 + sheets - 1)).sheets, sheets, "all of them");
    let dxf = |h: &mut H, pages: &str| {
        let scope = serde_json::from_value(serde_json::json!({ "pages": pages })).unwrap();
        let params = ecad_engine::export::commands::ExportdxfParams { scope: Some(scope), ..Default::default() };
        ecad_engine::commands::call::<ecad_engine::export::commands::Exportdxf>(&mut h.state_mut().cad.session, params).unwrap()
    };
    let v = dxf(&mut h, "401");
    assert_eq!(v.files.len(), 1, "{:?}", v.files.iter().map(|f| &f.name).collect::<Vec<_>>());
    assert_eq!(v.files[0].page, "401");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A taller title block (the project's frame) leaves fewer rows on a sheet of the demo's terminal plan: the rows move
/// to more sheets instead
/// of being cut off at the block.
#[test]
fn a_tall_title_block_moves_the_demo_reports_rows_to_more_sheets() {
    use serde_json::json;
    let (mut h, dir, _) = demo("tall");
    let (page, sheets) = long_plan(&mut h);
    let rows = ecad_electrical::pages::generated::rows_per_sheet(&doc(&mut h), page);
    let run = |h: &mut H, cmd: &str, p: serde_json::Value| {
        let r = h.state_mut().cad.session.execute(cmd, &p).unwrap_or_else(|e| panic!("{cmd}: {e}"));
        h.run_steps(2);
        r
    };
    let id = run(&mut h, "titleblock", json!({"new": {"from": "sheet", "sheet": "A3", "name": "Tall"}}))["id"].clone();
    let mut body = run(&mut h, "titleblock", json!({"id": id}))["body"].clone();
    let height = body["size"][1].as_f64().expect("the block's height");
    body["size"][1] = json!(height * 2.5);
    run(&mut h, "titleblock", json!({"id": id, "body": body}));
    run(&mut h, "setdefault", json!({"key": "print.frame.style", "level": "project", "value": id}));
    h.run_steps(4);
    let fewer = ecad_electrical::pages::generated::rows_per_sheet(&doc(&mut h), page);
    assert!(fewer < rows, "a sheet under the tall block holds fewer rows ({fewer}, was {rows})");
    let now = h.state().panel.sheets().numbers.len();
    assert!(now > sheets, "the rows moved to more sheets ({now}, was {sheets})");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The demo's terminal plan grown onto the next page's number: Checks warns, naming both pages, with Renumber pages
/// as the fix; nothing is renumbered by itself.
#[test]
fn a_report_meeting_the_next_page_warns_naming_both() {
    let (mut h, dir, _) = demo("clash");
    ok(&mut h, r#"newpage {"title": "Field wiring", "number": "403"}"#);
    let (page, sheets) = long_plan(&mut h);
    assert!(sheets >= 4, "the plan reaches 403 ({sheets} sheets)");
    let field = *doc(&mut h).page_order().iter().find(|p| ecad_model::document::book::stored_number(&doc(&mut h), **p) == Some("403")).unwrap();
    h.state_mut().panel.tab = ecad_app::pages::project_panel::Tab::Checks;
    h.run_steps(6);
    let rows = h.state().panel.checks.rows().to_vec();
    // The demo's own terminal plan grows with -X02 too and may meet its next page: the row about page 400.
    let clash = rows
        .iter()
        .find(|r| r.check.kind == ecad_electrical::checks::Kind::ContinuationClash && r.check.which.contains("400"))
        .expect("a clash row for page 400");
    let words = clash.check.which.clone();
    assert!(words.contains("Terminal") && words.contains("400") && words.contains("Field wiring") && words.contains("403"), "{words}");
    assert_eq!(clash.check.fix, Some(ecad_electrical::checks::Fix::RenumberPage(field)), "Renumber pages is the fix");
    assert_eq!(ecad_model::document::book::stored_number(&doc(&mut h), page), Some("400"), "nothing renumbered by itself");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A report page added to a folder with a start number takes that start: its block begins there.
#[test]
fn a_new_report_page_takes_its_folders_start() {
    use serde_json::json;
    let (mut h, dir, _) = demo("start");
    let made = h.state_mut().cad.session.execute("newfolder", &json!({"name": "Terminal plans"})).unwrap();
    let folder = made["folder"].as_str().unwrap().to_string();
    h.state_mut().cad.session.execute("folderprops", &json!({"folder": folder, "start": "400"})).unwrap();
    let page = h.state_mut().cad.session.execute("newpage", &json!({"generated": "terminal_blocks", "folder": folder})).unwrap();
    h.run_steps(4);
    let id = ecad_model::PageId(ecad_model::naming::id::hex_id(page["page"].as_str().unwrap()).unwrap());
    assert_eq!(ecad_model::document::book::stored_number(&doc(&mut h), id), Some("400"), "{page}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Each of the demo plan's sheets is a page row of the Book (`401  Terminal plan`), not a sheet caption; a click shows
/// that sheet, and only its row is current.
#[test]
fn each_sheet_of_the_demo_report_is_a_book_row() {
    use egui_kittest::kittest::{NodeT, Queryable};
    let (mut h, dir, _) = demo("rows");
    let (page, sheets) = long_plan(&mut h);
    h.state_mut().show_page(page).unwrap();
    h.run_steps(4);
    let title = doc(&mut h).pages()[&page].title.to_string();
    for k in 1..sheets {
        let label = ecad_app::pages::project_panel::row_label(&(400 + k).to_string(), &title);
        assert!(h.query_by_label(&label).is_some(), "a Book row {label}");
    }
    let second = ecad_app::pages::project_panel::row_label("401", &title);
    h.get_by_label(&second).click();
    h.run_steps(4);
    assert_eq!(h.state().panel.sheets().shown, 1, "the click shows sheet 2");
    let current = |h: &H, label: &str| {
        let n = h.get_by_label(label);
        let n = n.accesskit_node();
        n.is_selected() == Some(true) || n.toggled() == Some(eframe::egui::accesskit::Toggled::True)
    };
    assert!(current(&h, &second), "its row is current");
    let first = ecad_app::pages::project_panel::row_label("400", &title);
    assert!(!current(&h, &first), "the report's own row is not");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Publish on the demo: each of the plan's sheets is a tile of its own; "All n pages" on its first tile unticks the
/// whole report, and a page range ticks exactly those pages, which then print by their numbers.
#[test]
fn publish_has_a_tile_per_page_of_the_demo_report() {
    use egui_kittest::kittest::Queryable;
    let (mut h, dir, _) = demo("publish");
    let (page, sheets) = long_plan(&mut h);
    h.state_mut().set_workspace(ecad_app::shell::Workspace::Publish);
    h.run_steps(6);
    let tile = |k: usize| {
        if k == 0 { format!("{}.{}", ecad_app::publish::PAGE, page.hex()) } else { format!("{}.{}.{}", ecad_app::publish::PAGE, page.hex(), k + 1) }
    };
    for k in 0..sheets {
        assert!(h.query_by_label(&tile(k)).is_some(), "a tile for sheet {}", k + 1);
    }
    h.get_by_label(&format!("{}.all", tile(0))).click();
    h.run_steps(4);
    assert!((0..sheets).all(|k| h.state().publish.excluded.contains(&(page, k))), "the whole report is left out");
    h.state_mut().publish.range = "401-402".into();
    h.state_mut().publish_tick_range();
    h.run_steps(4);
    let ticked: Vec<usize> = (0..sheets).filter(|k| !h.state().publish.excluded.contains(&(page, *k))).collect();
    assert_eq!(ticked, vec![1, 2], "only 401 and 402");
    assert_eq!(h.state().dialogs.print_book.as_ref().map(|d| d.pages.clone()), Some("401, 402".to_string()), "they print by number");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The page bar counts pages of the book: the plan's third page is `402`, two pages of the book after its first,
/// and the plan, last in the book, ends the count; Page Down moves the place by one.
#[test]
fn the_page_bar_counts_pages_of_the_book() {
    let (mut h, dir, _) = demo("bar");
    let (page, sheets) = long_plan(&mut h);
    h.state_mut().show_sheet(page, 0);
    h.run_steps(4);
    let first = h.state().book_place().0;
    h.state_mut().show_sheet(page, 2);
    h.run_steps(4);
    assert_eq!(h.state().book_place(), (first + 2, first - 1 + sheets), "402 is the plan's third page of the book");
    h.state_mut().step_page(true);
    h.run_steps(3);
    assert_eq!(h.state().book_place().0, first + 3, "Page Down moves on one page of the book");
    let _ = std::fs::remove_dir_all(&dir);
}
