//! docs/user/references.md, "Reference arrows": an arrow's name is drawn beside it from the start, clear of the wire's number
//! and of every other text, and can be hidden. On the demo; what else is
//! written near one is counted on crowded pages by `pages::page_faults`.

use ecad_electrical::devices::texts::TextOf;
use ecad_engine::dev::page_faults::Found;
use ecad_model::{Aid, PageId, Subject};
use serde_json::json;

use crate::pages::page_faults::{drawn_pages, faults, run};
use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

/// The names of the arrows on `page`, and those of them drawn.
fn names(h: &mut H, page: PageId) -> (Vec<String>, Vec<String>) {
    let d = doc(h);
    let named = d.representations_on(page).filter_map(|(_, r)| match r.subject {
        Subject::Aid(a) => match d.aids().get(&a)? {
            Aid::Continuation { name, .. } => name.as_ref().map(ToString::to_string),
            _ => None,
        },
        _ => None,
    });
    let mut named: Vec<String> = named.collect();
    let drawn = ecad_engine::devices::draw::all_texts_on_page(&d, page);
    let mut drawn: Vec<String> = drawn.iter().filter(|t| t.shown && t.text.of == TextOf::Name).map(|t| t.text.value.clone()).collect();
    named.sort();
    drawn.sort();
    (named, drawn)
}

#[test]
fn every_arrows_name_is_drawn_clear_of_the_other_texts_until_it_is_hidden() {
    let (_tmp, mut h, _) = demo("arrow-names");
    let pages = drawn_pages(&mut h);
    let mut seen = 0;
    for page in &pages {
        let (named, drawn) = names(&mut h, *page);
        assert_eq!(drawn, named, "the names drawn, and the arrows' own");
        seen += named.len();
        let on_another: Vec<Found> = faults(&mut h, *page).into_iter().filter(|f| f.fault.is_label()).collect();
        assert!(on_another.is_empty(), "{on_another:?}");
    }
    assert!(seen > 3, "the demo names its arrows: {seen}");
    run(&mut h, "setdefault", json!({"key": "text.continuation_name.show", "value": "off"}));
    for page in pages {
        assert!(names(&mut h, page).1.is_empty(), "hidden for the whole project");
    }
}
