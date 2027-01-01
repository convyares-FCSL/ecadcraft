//! A report page of several sheets in the app: the Pages tree lists its sheets under it while it
//! is shown, a click on a sheet shows that sheet, and a go-to into a later sheet shows that sheet
//! centred on its own point.

use ecad_model::PageId;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;

use super::project_panel::{build, doc, new_app, ok};
use ecad_app::shell::app::App;

fn shown(h: &mut Harness<'static, App>, page: PageId) -> (usize, usize) {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| p.shown_sheet(page)).unwrap()
}

#[test]
fn the_tree_lists_a_report_pages_sheets_and_a_go_to_shows_the_right_one() {
    let mut h = build(new_app(), None);
    h.state_mut().cad.session.viewport_px = (1280.0, 800.0);
    let first = doc(&mut h).page_order()[0];
    ok(&mut h, r#"newpage {"report":"Parts list","title":"Parts"}"#);
    let bom = doc(&mut h).page_order()[1];
    ok(&mut h, &format!("openpage {}", json!({"page": first.hex()})));
    // One heading and 50 rows: two sheets.
    for i in 0..50 {
        ok(&mut h, &format!("place {}", json!({"symbol": "coil", "at": [10 + (i % 12) * 30, 40 + (i / 12) * 30]})));
    }
    // Each bought, so each has its BOM row.
    for (i, c) in doc(&mut h).devices().keys().copied().collect::<Vec<_>>().into_iter().enumerate() {
        ok(&mut h, &format!("partset {}", json!({"device": c.hex(), "manufacturer_part_no": format!("CT-{i}")})));
    }
    // An edit elsewhere leaves the report's count of sheets as it was last worked out.
    h.run_steps(3);
    assert!(h.state().panel.report_sheets(bom).is_none(), "one sheet, until the parts list is looked at");
    // Looked at, it is up to date. Each sheet is a page of the Book, its own row by its own number, shown or not.
    ok(&mut h, &format!("openpage {}", json!({"page": bom.hex()})));
    h.run_steps(3);
    ok(&mut h, &format!("openpage {}", json!({"page": first.hex()})));
    h.run_steps(3);
    let numbers = h.state().panel.report_sheets(bom).map(<[String]>::to_vec).unwrap_or_default();
    assert_eq!(numbers.len(), 2, "both sheets are pages of the Book");
    let second = ecad_app::pages::project_panel::row_label(&numbers[1], "Parts");
    assert!(h.query_by_label(&second).is_some(), "sheet 2 is a row of its own");
    ok(&mut h, &format!("openpage {}", json!({"page": bom.hex()})));
    h.run_steps(3);
    h.get_by_label(&second).click();
    h.run_steps(3);
    assert_eq!(shown(&mut h, bom), (1, 2));

    // A go-to into the first sheet of the side-by-side layout shows it, at its own point.
    h.state_mut().goto_place(bom, ecad_model::Pt::new(30.0, 100.0));
    h.run_steps(2);
    assert_eq!(shown(&mut h, bom), (0, 2));
    // And into the second (it starts at 420 + 50 mm): the view is centred on its point there.
    h.state_mut().goto_place(bom, ecad_model::Pt::new(470.0 + 30.0, 100.0));
    h.run_steps(2);
    assert_eq!(shown(&mut h, bom), (1, 2));
    let centre = h.state().cad.session.state().map(|s| s.view().center).unwrap();
    assert!((centre.x - 30.0).abs() < 1e-6 && (centre.y - 100.0).abs() < 1e-6, "{centre:?}");
}

/// The demo's terminal plan prints on two sheets (one per strip): the second is a page of the Book everywhere. Home
/// and the title block count it, the Page card and the page bar name it by its own number, and the page bar keeps the
/// first sheet's button while it is shown (and its own while the first is). The plan shows -W01 on the clamp it lands on.
#[test]
fn on_the_demo_a_terminal_plans_second_sheet_is_a_page_of_the_book() {
    let tmp = tempfile::Builder::new().prefix("ecad-report-sheets-demo-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let path = crate::checks::ui::demo_file(&dir);
    let mut h = crate::canvas::mouse::harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let d = doc(&mut h);
    let plan = d.page_order().iter().copied().find(|p| h.state().panel.report_sheets(*p).is_some_and(|n| n.len() == 2));
    let plan = plan.expect("the demo's terminal plan prints on two sheets");
    let numbers = h.state().panel.report_sheets(plan).unwrap().to_vec();
    let book = d.page_order().len() + 1;
    // Home's card and the title block count every sheet.
    assert_eq!(h.state_mut().status().unwrap().pages, book, "Home counts the Book's pages");
    let total = {
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        let first = d.page_order()[0];
        p.read(&mut t.cad.session, |p, _| ecad_engine::pages::generated::input_of(p.ledger.document(), first, Some(p.reports_with_pages())).1)
            .unwrap()
    };
    assert_eq!(total, book, "the title block's total counts every sheet");
    // So does Project info's title block preview.
    h.state_mut().open_settings(ecad_app::settings::Section::Project);
    h.run_steps(4);
    let of = format!("of {book}");
    assert!(h.query_all_by_label_contains(&of).next().is_some(), "Project info's preview says {of}");
    h.state_mut().close_settings();
    h.run_steps(2);
    // The first sheet shown: the second has its own button on the page bar.
    h.state_mut().show_page(plan).unwrap();
    h.run_steps(3);
    let button = |n: &str| format!("Page {n}");
    assert!(h.query_by_label(&button(&numbers[1])).is_some(), "the second sheet's button");
    // The second shown: the Page card names it, and the first keeps its button.
    assert!(h.state_mut().show_sheet(plan, 1));
    h.run_steps(3);
    let card = ecad_app::inspector::page::current(h.state_mut()).expect("the Page card");
    assert_eq!(card.number, numbers[1], "the Page card is numbered by the sheet shown");
    assert!(h.query_by_label(&button(&numbers[0])).is_some(), "the first sheet's button stays");
    assert!(h.query_by_label(&button(&numbers[1])).is_none(), "the sheet shown sits at the centre");
    // The Book's heading names the sheet shown.
    let heading = ecad_app::shell::left::summary(h.state(), ecad_app::shell::state::LeftTab::Pages);
    assert!(heading.starts_with(&format!("{:0>2} ", numbers[1])), "the Book's heading names the sheet shown: {heading}");
    // -W01 comes into -X02 from -F11, on clamp 1: the printed plan shows it on clamp 1's side, not clamp 2's.
    let rows = {
        let t = h.state_mut();
        let p = t.project().unwrap().clone();
        p.read(&mut t.cad.session, |p, _| {
            let laid = ecad_electrical::pages::generated::Laid::of(
                p.ledger.document(),
                plan,
                ecad_model::GenKind::TerminalBlocks,
                Some(p.reports_with_pages()),
            );
            laid.rows.iter().map(|r| r.cells.clone()).collect::<Vec<_>>()
        })
        .unwrap()
    };
    let f11 = rows.iter().find(|c| c.first().is_some_and(|t| t == "-F11:2")).expect("-X02's line from -F11:2");
    assert_eq!((f11[1].as_str(), f11[2].as_str()), ("-W01", "1"), "clamp 1's cable and core: {f11:?}");
    assert_eq!((f11[7].as_str(), f11[8].as_str()), ("", ""), "nothing on clamp 2's: {f11:?}");
}
