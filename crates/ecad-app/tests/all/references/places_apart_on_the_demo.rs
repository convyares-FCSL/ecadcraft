//! A reference that names several places (a continuation arrow's other ends, a cable's other pages, a connector's other
//! half) lists them as the app lists anything, a comma between, so two are never read as one. On the demo, and on arrows with one
//! to five other ends. A contact table keeps clear of an arrow's places.

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};
use ecad_electrical::pages::printed_texts::Of;
use ecad_electrical::references::devices::table::Shape;
use ecad_model::look::TextKind;
use ecad_model::{Document, PageId, Pt, RepresentationId, Subject};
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

/// Whether two boxes share more than a hairline.
fn meet(a: &(Pt, Pt), b: &(Pt, Pt)) -> bool {
    a.0.x.max(b.0.x) + 0.1 < a.1.x.min(b.1.x) && a.0.y.max(b.0.y) + 0.1 < a.1.y.min(b.1.y)
}

/// The boxes of what the symbols `of` print on `page` besides their tags: a coil's contact table, an arrow's places.
fn boxes(d: &Document, page: PageId, of: impl Fn(RepresentationId) -> bool) -> Vec<(Pt, Pt)> {
    let texts = ecad_electrical::pages::printed_texts::on_page(d, page, &ecad_engine::styles::draw::LOOK);
    texts.into_iter().filter(|t| matches!(t.of, Of::Part(r, _) if of(r))).map(|t| t.bx).collect()
}

/// An arrow put beside a coil, whose places print where the coil's contact table is: the table makes way for them.
#[test]
fn a_contact_table_keeps_clear_of_an_arrows_places() {
    let (_tmp, mut h, _) = demo("table-and-arrow");
    let far = PageId::parse(run(&mut h, "newpage", json!({"title": "Other end"}))["page"].as_str().unwrap()).unwrap();
    h.state_mut().show_page(far).unwrap();
    run(&mut h, "place", json!({"symbol": "continuation", "at": [250, 150], "name": "BESIDE"}));
    let d = doc(&mut h);
    let (coil, page) = d
        .page_order()
        .iter()
        .flat_map(|p| d.representations_on(*p).map(move |(r, _)| (r, *p)))
        .find(|(r, p)| ecad_electrical::references::devices::classify::shows_contact_table(&d, *r) && boxes(&d, *p, |x| x == *r).len() > 3)
        .expect("a coil with a contact table");
    h.state_mut().show_page(page).unwrap();
    let table = boxes(&d, page, |r| r == coil);
    let centre = |b: &(Pt, Pt)| ((b.0.x + b.1.x) / 2.0, (b.0.y + b.1.y) / 2.0);
    let arrows = |d: &Document, page: PageId| boxes(d, page, |r| matches!(d.representations()[&r].subject, Subject::Aid(_)));
    let mut met = false;
    for cell in &table {
        // Where an arrow's places stand from where it is put, on the grid.
        let put = |h: &mut H, at: [f64; 2]| {
            let before = arrows(&doc(h), page);
            run(h, "place", json!({"symbol": "continuation", "at": at, "name": "BESIDE"}));
            let d = doc(h);
            (arrows(&d, page).into_iter().find(|b| !before.contains(b)).expect("its places"), d)
        };
        let (free, _) = put(&mut h, [250.0, 150.0]);
        run(&mut h, "u", json!({}));
        let (from, to) = (centre(&free), centre(cell));
        let grid = |v: f64| (v / 2.5).round() * 2.5;
        let at = [grid(250.0 + to.0 - from.0), grid(150.0 + to.1 - from.1)];
        let (places, d) = put(&mut h, at);
        met |= table.iter().any(|t| meet(&places, t));
        let now = boxes(&d, page, |r| r == coil);
        assert!(!now.iter().any(|t| meet(&places, t)), "the arrow at {at:?}: its places {places:?} are on the table {now:?}");
        run(&mut h, "u", json!({}));
    }
    assert!(met, "the arrow's places stand where the table was");
}
