//! Report pages added one after another from the lists of the demo's Browser and page well stand in the book, and are numbered, in the
//! order they were added.

use crate::common::ById;
use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};
use ecad_app::shell::status_bar::ADD_PAGE;
use ecad_model::PageId;
use ecad_model::document::book::Book;

fn click(h: &mut H, id: &str) {
    h.get_by_id(id).click();
    h.run_steps(4);
}

/// The titles and numbers of the pages made since `before`, in book order.
fn added(h: &mut H, before: &[PageId]) -> Vec<(String, String)> {
    let d = doc(h);
    let book = Book::of(&d);
    book.order.iter().filter(|p| !before.contains(p)).map(|p| (d.pages()[p].title.to_string(), book.number(&d, *p))).collect()
}

fn report(h: &mut H, name: &str) -> String {
    let d = doc(h);
    let (id, _) = ecad_electrical::reports::commands::report::in_order(&d).into_iter().find(|(_, r)| r.name == name).expect("the report");
    format!("ecad.newpage.report.{}", id.hex())
}

/// With `from` the page in front, each report added by the page well's **+**.
fn added_by_the_well(name: &str, from: impl Fn(&[PageId]) -> PageId) {
    let (_tmp, mut h, _) = demo(name);
    let before = Book::of(&doc(&mut h)).order.clone();
    h.state_mut().show_page(from(&before)).unwrap();
    h.run_steps(4);
    let names = ["Wire list", "Device list", "Terminal list", "I/O list"];
    for name in names {
        let id = report(&mut h, name);
        crate::shell::on_the_demo::button(&h, ADD_PAGE).click();
        h.run_steps(4);
        click(&mut h, "ecad.newpage.type.report");
        click(&mut h, &id);
    }
    let got = added(&mut h, &before);
    assert_eq!(got.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>(), names, "{got:?}");
    let numbers: Vec<u32> = got.iter().map(|(_, n)| n.parse().unwrap()).collect();
    assert!(numbers.is_sorted(), "{numbers:?}");
}

#[test]
fn reports_added_from_the_page_wells_list_stand_in_the_order_they_were_added() {
    added_by_the_well("report-order-well", |book| book[0]);
}

/// In Panels a report waits in Draw, so the panel page stays in front while the next one is added.
#[test]
fn reports_added_while_a_panel_page_is_open_stand_in_the_order_they_were_added() {
    added_by_the_well("report-order-panels", |book| book[4]);
}

/// The other way round: a panel page added from Draw waits in Panels, and the report added next goes after it. The guide:
/// docs/user/pages.md, "Add, rename, number and move pages".
#[test]
fn a_panel_page_added_between_reports_keeps_its_place() {
    let (_tmp, mut h, _) = demo("report-order-between");
    let before = Book::of(&doc(&mut h)).order.clone();
    h.state_mut().show_page(before[0]).unwrap();
    h.run_steps(4);
    let add = |h: &mut H, id: Option<String>| {
        crate::shell::on_the_demo::button(h, ADD_PAGE).click();
        h.run_steps(4);
        click(h, if id.is_some() { "ecad.newpage.type.report" } else { "ecad.newpage.type.panel" });
        match id {
            Some(id) => click(h, &id),
            None => click(h, "ecad.newpage.location.+JB1"),
        }
    };
    for name in [Some("Wire list"), None, Some("Device list"), Some("Terminal list")] {
        let id = name.map(|n| report(&mut h, n));
        add(&mut h, id);
    }
    let got: Vec<String> = added(&mut h, &before).into_iter().map(|(t, _)| t).collect();
    assert_eq!(got.len(), 4, "{got:?}");
    assert_eq!((got[0].as_str(), got[2].as_str(), got[3].as_str()), ("Wire list", "Device list", "Terminal list"), "{got:?}");
}

#[test]
fn pages_added_from_the_browsers_list_stand_in_the_order_they_were_added() {
    let (_tmp, mut h, _) = demo("report-order-browser");
    h.state_mut().open_card(ecad_app::shell::cards::Card::Browser);
    h.run_steps(4);
    let before = Book::of(&doc(&mut h)).order.clone();
    h.state_mut().show_page(before[0]).unwrap();
    h.run_steps(4);
    for kind in ["iotest", "contents", "plcnodes", "cover"] {
        click(&mut h, "ecad.project.newpage.kind");
        click(&mut h, &format!("ecad.project.newpage.{kind}"));
    }
    let got = added(&mut h, &before);
    assert_eq!(got.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>(), ["I/O test sheet", "Contents", "PLC nodes", "Cover"], "{got:?}");
    let numbers: Vec<u32> = got.iter().map(|(_, n)| n.parse().unwrap()).collect();
    assert!(numbers.is_sorted(), "{numbers:?}");
}
