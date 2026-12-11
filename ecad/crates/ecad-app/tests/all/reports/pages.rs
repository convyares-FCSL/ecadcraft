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

/// The demo's report page shows in its title block's Generated the date its rows last changed (today, after a change
/// to the strip it lists); an ordinary page shows nothing there.
#[test]
fn the_demo_report_page_says_when_it_was_generated() {
    let (mut h, dir, _) = demo("generated");
    let (page, _) = long_plan(&mut h);
    let generated = |h: &mut H, pg: PageId| {
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        p.read(&mut t.cad.session, |p, _| ecad_engine::pages::generated::input_of(p.ledger.document(), pg, p.kept_reports()).0.generated.clone())
            .unwrap()
    };
    let today = ecad_electrical::releases::revisions::date_of_ms(ecad_engine::now_ms().unwrap()).unwrap();
    assert_eq!(generated(&mut h, page), today, "the plan's rows changed today");
    let first = doc(&mut h).page_order()[0];
    assert_eq!(generated(&mut h, first), "", "an ordinary page has no Generated");
    let _ = std::fs::remove_dir_all(&dir);
}
