//! A reference that names several places (a continuation arrow's other ends, a cable's other pages, a connector's other
//! half) lists them as the app lists anything, a comma between, so two are never read as one. On the demo, and on arrows with one
//! to five other ends.

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};
use ecad_electrical::references::devices::table::Shape;
use ecad_model::look::TextKind;
use ecad_model::{Document, PageId};
use serde_json::{Value, json};

fn run(h: &mut H, cmd: &str, p: Value) -> Value {
    h.state_mut().cad.run(cmd, p.clone()).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"))
}

/// The reference texts drawn on `page`.
fn texts(d: &Document, page: PageId) -> Vec<String> {
    let cables = ecad_electrical::references::cables::markers_on_page(d, page, &ecad_engine::styles::draw::LOOK);
    let drawn = ecad_engine::references::draw::devices::parts_on_page(d, page).into_iter().filter_map(|p| match p.shape {
        Shape::Text { kind: TextKind::Reference, value, .. } => Some(value),
        _ => None,
    });
    drawn.chain(cables.into_iter().map(|m| m.text)).collect()
}

/// How many places `text` names, each apart from the next.
fn places(text: &str, what: &str) -> usize {
    let each: Vec<&str> = text.split(", ").collect();
    for p in &each {
        assert!(!p.is_empty() && !p.contains(char::is_whitespace), "{what}: {text:?} runs two places together");
    }
    each.len()
}

#[test]
fn two_places_in_one_reference_never_read_as_one() {
    let (_tmp, mut h, _) = demo("places-apart");
    let d = doc(&mut h);
    let most = d.page_order().iter().flat_map(|p| texts(&d, *p)).map(|t| places(&t, "the demo")).max();
    assert!(most >= Some(2), "a reference of the demo names several places");

    // The same name on more and more pages: every arrow names each other place, or counts the rest.
    let mut pages = Vec::new();
    for n in 0..6 {
        let page = PageId::parse(run(&mut h, "newpage", json!({"title": format!("Page {n}")}))["page"].as_str().unwrap()).unwrap();
        h.state_mut().show_page(page).unwrap();
        run(&mut h, "place", json!({"symbol": "continuation", "at": [250, 150], "name": "APART"}));
        pages.push(page);
        if n == 0 {
            continue;
        }
        let d = doc(&mut h);
        for page in &pages {
            let got = texts(&d, *page);
            assert_eq!(got.len(), 1, "the arrow's: {got:?}");
            for t in got {
                assert_eq!(places(&t, "generated"), pages.len().min(5) - 1, "{t:?} of {} pages", pages.len());
            }
        }
    }
}
