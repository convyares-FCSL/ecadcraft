//! Lists saved as Excel on the demo: the rows and columns shown, numbers as numbers with the unit in the heading, tags as
//! text (docs/user/reports.md, "Export as CSV or Excel").

use calamine::{Data, Reader as _};
use ecad_app::lists::excel_dialog as dialog;
use ecad_app::shell::ListsView;
use serde_json::json;

use super::part_lines::run;
use crate::canvas::mouse::{Deltas, shot};
use crate::common::{get_by_key, has_key};
use crate::shell::on_the_demo::{H, button};

/// The first sheet of the workbook at `path`: its name, and its rows with the headings first.
pub(super) fn read(path: &std::path::Path) -> (String, Vec<Vec<Data>>) {
    let mut book: calamine::Xlsx<_> = calamine::open_workbook(path).unwrap();
    let name = book.sheet_names()[0].clone();
    assert!(book.worksheet_formula(&name).unwrap().is_empty(), "nothing is a formula");
    let rows = book.worksheet_range(&name).unwrap().rows().map(<[Data]>::to_vec).collect();
    (name, rows)
}

/// The column headed `heading`, without the heading.
pub(super) fn column(rows: &[Vec<Data>], heading: &str) -> Vec<Data> {
    let at = rows[0].iter().position(|h| h == heading).unwrap_or_else(|| panic!("{heading}: {:?}", rows[0]));
    rows[1..].iter().map(|r| r.get(at).cloned().unwrap_or_default()).collect()
}

fn save(h: &mut H, path: &std::path::Path) {
    assert!(has_key(h, dialog::PATH));
    h.state_mut().dialogs.excel.as_mut().unwrap().path = path.to_string_lossy().into_owned();
    h.run_steps(2);
    get_by_key(h, dialog::SAVE).click();
    h.run_steps(3);
    let note = h.state().dialogs.excel.as_ref().unwrap().note.clone().unwrap().0;
    assert!(note.contains(" rows to "), "{note}");
}

/// Export on the ribbon, and `kind` in its list.
fn choose(h: &mut H, kind: &str) {
    button(h, "Export").click();
    h.run_steps(4);
    button(h, kind).click();
    h.run_steps(4);
}

/// What Export's list offers, from the top; the list is closed again.
fn kinds(h: &mut H) -> Vec<&'static str> {
    button(h, "Export").click();
    h.run_steps(4);
    let mut at = ["CSV", "Excel"].map(|k| (button(h, k).rect().top(), k));
    at.sort_by(|a, b| a.0.total_cmp(&b.0));
    button(h, "Export").click();
    h.run_steps(4);
    at.map(|(_, k)| k).to_vec()
}

#[test]
fn a_list_is_saved_as_excel_as_it_is_shown() {
    let deltas = Deltas::default();
    let (tmp, mut h) = crate::wires::volt_drop::demo(deltas.clone());
    h.state_mut().show_project_tab(ListsView::Devices);
    h.run_steps(6);
    choose(&mut h, "Excel");
    if let Some(dir) = std::env::var_os("ECAD_TESTER_SHOTS") {
        shot(&h, &deltas, &std::path::Path::new(&dir).join("excel.png"));
    }
    let file = tmp.path().join("devices.xlsx");
    save(&mut h, &file);
    let (name, rows) = read(&file);
    assert_eq!(name, "Devices");
    let csv = h.state().panel.devices.table.csv(&h.state().panel.devices.source);
    assert_eq!(rows.len(), csv.lines().count(), "the heading and the rows shown");
    assert!(column(&rows, "Tag").contains(&Data::String("-K01".into())));
    get_by_key(&h, dialog::CLOSE).click();
    h.run_steps(2);
    assert!(h.state().dialogs.excel.is_none());
    assert_eq!(kinds(&mut h), ["Excel", "CSV"], "the kind used last is first");

    let file = tmp.path().join("bom.xlsx");
    let said = run(&mut h, "bom", json!({"path": file}));
    let (name, rows) = read(&file);
    assert_eq!((name.as_str(), rows.len()), ("BOM", said["rows"].as_u64().unwrap() as usize + 1));
    assert!(column(&rows, "Qty").iter().all(|q| matches!(q, Data::Float(_))), "{:?}", column(&rows, "Qty"));
    let file = tmp.path().join("wires.xlsx");
    run(&mut h, "wirelist", json!({"path": file}));
    let (_, rows) = read(&file);
    assert!(column(&rows, "Size (mm\u{b2})").contains(&Data::Float(0.5)));
    assert!(column(&rows, "Wire number").iter().any(|n| matches!(n, Data::String(_))), "a wire number is text");
}
