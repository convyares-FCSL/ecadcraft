//! Report pages added one after another from the demo's Browser and page well stand in the book, and are numbered, in the
//! order they were added.

use crate::pages::new_page_on_the_demo::{create, pick};
use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};
use ecad_app::pages::new_page::{LOCATION, TYPE};
use ecad_app::pages::project_panel::NEW_PAGE;
use ecad_app::shell::status_bar::ADD_PAGE;
use ecad_model::PageId;
use ecad_model::document::book::Book;

/// A page of the type `words`, from the button `from`.
fn add(h: &mut H, from: &str, words: &str) {
    crate::shell::on_the_demo::button(h, from).click();
    h.run_steps(4);
    pick(h, TYPE, words);
}

/// The location `tag` in the open box.
fn pick_location(h: &mut H, tag: &str) {
    use ecad_electrical::locations::designations::{Aspect, entries};
    let of = entries(&doc(h), Aspect::Location).into_iter().find(|e| e.designation == tag).expect("the location");
    let words = of.description.map_or_else(|| tag.to_string(), |d| format!("{tag} \u{b7} {d}"));
    pick(h, LOCATION, &words);
}

/// The titles and numbers of the pages made since `before`, in book order.
fn added(h: &mut H, before: &[PageId]) -> Vec<(String, String)> {
    let d = doc(h);
    let book = Book::of(&d);
    book.order.iter().filter(|p| !before.contains(p)).map(|p| (d.pages()[p].title.to_string(), book.number(&d, *p))).collect()
}

/// With `from` the page in front, each report added by the page well's **+**.
fn added_by_the_well(name: &str, from: impl Fn(&[PageId]) -> PageId) {
    let (_tmp, mut h, _) = demo(name);
    let before = Book::of(&doc(&mut h)).order.clone();
    h.state_mut().show_page(from(&before)).unwrap();
    h.run_steps(4);
    let names = ["Wire list", "Device list", "Terminal list", "I/O list"];
    for name in names {
        add(&mut h, ADD_PAGE, &format!("Report: {name}"));
        create(&mut h);
    }
    let got = added(&mut h, &before);
    assert_eq!(got.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>(), names, "{got:?}");
    let numbers: Vec<u32> = got.iter().map(|(_, n)| n.parse().unwrap()).collect();
    assert!(numbers.is_sorted(), "{numbers:?}");
}

#[test]
fn reports_added_from_the_page_well_stand_in_the_order_they_were_added() {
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
    for name in ["Report: Wire list", "Panel layout", "Report: Device list", "Report: Terminal list"] {
        add(&mut h, ADD_PAGE, name);
        if name == "Panel layout" {
            let b = h.state().dialogs.new_page.clone().unwrap();
            if b.locations[b.location].tag != "+JB1" {
                pick_location(&mut h, "+JB1");
            }
        }
        create(&mut h);
    }
    let got: Vec<String> = added(&mut h, &before).into_iter().map(|(t, _)| t).collect();
    assert_eq!(got.len(), 4, "{got:?}");
    assert_eq!((got[0].as_str(), got[2].as_str(), got[3].as_str()), ("Wire list", "Device list", "Terminal list"), "{got:?}");
}

#[test]
fn pages_added_from_the_browser_stand_in_the_order_they_were_added() {
    let (_tmp, mut h, _) = demo("report-order-browser");
    h.state_mut().open_card(ecad_app::shell::cards::Card::Browser);
    h.run_steps(4);
    let before = Book::of(&doc(&mut h)).order.clone();
    h.state_mut().show_page(before[0]).unwrap();
    h.run_steps(4);
    for name in ["Report: I/O test sheet", "Cover sheet: Contents", "Report: PLC nodes", "Cover sheet: Cover"] {
        add(&mut h, NEW_PAGE, name);
        create(&mut h);
    }
    let got = added(&mut h, &before);
    assert_eq!(got.iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>(), ["I/O test sheet", "Contents", "PLC nodes", "Cover"], "{got:?}");
    let numbers: Vec<u32> = got.iter().map(|(_, n)| n.parse().unwrap()).collect();
    assert!(numbers.is_sorted(), "{numbers:?}");
}
