//! docs/user/references.md, "Reference arrows": behind each arrow stands what its wire carries, at the same place on every
//! one, clear of the other texts of the demo, and it can be hidden. On the demo; what else is
//! written near one is counted on crowded pages by `pages::page_faults`.

use ecad_electrical::devices::texts::TextOf;
use ecad_engine::dev::page_faults::Found;
use ecad_model::{AidKind, PageId, Subject};
use serde_json::json;

use crate::pages::page_faults::{drawn_pages, faults, run};
use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

/// What the wires of the arrows on `page` carry, and what is drawn behind them.
fn names(h: &mut H, page: PageId) -> (Vec<String>, Vec<String>) {
    let d = doc(h);
    let named = d.representations_on(page).filter_map(|(_, r)| match r.subject {
        Subject::Aid(a) if d.aids().get(&a)?.kind() == AidKind::Continuation => {
            ecad_electrical::continuations::carried(&d, a).or_else(|| Some(ecad_electrical::continuations::display_name(&d, a)))
        }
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
fn what_every_arrows_wire_carries_is_drawn_clear_of_the_other_texts_until_it_is_hidden() {
    let (_tmp, mut h, _) = demo("arrow-names");
    let pages = drawn_pages(&mut h);
    let mut seen = 0;
    for page in &pages {
        let (named, drawn) = names(&mut h, *page);
        assert_eq!(drawn, named, "what is drawn, and what the wires carry");
        seen += named.len();
    }
    // Clear of the other texts; what runs over at a fixed place, as a long description past the frame, is in Checks and is no arrow's.
    let placed = crate::pages::page_faults::but_what_checks_lists(&mut h, &pages);
    let on_another: Vec<Found> = placed.into_iter().filter(|f| f.fault.is_label()).collect();
    assert!(on_another.is_empty(), "{on_another:?}");
    let d = doc(&mut h);
    for page in &pages {
        let arrows = names(&mut h, *page).1;
        let theirs = faults(&mut h, *page).into_iter().filter(|f| f.texts.iter().any(|t| arrows.contains(t))).collect::<Vec<_>>();
        assert!(theirs.is_empty(), "{:?}: {theirs:?}", d.pages()[page].title);
    }
    assert!(seen > 3, "the demo has arrows: {seen}");
    run(&mut h, "setdefault", json!({"key": "text.continuation_name.show", "value": "off"}));
    for page in pages {
        assert!(names(&mut h, page).1.is_empty(), "hidden for the whole project");
    }
}
