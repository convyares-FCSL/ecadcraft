//! The Print Book's PDF on the demo: its bookmarks, its page numbers and its references as links
//! (docs/user/publish.md, "Bookmarks and links").

use ecad_electrical::reports::kept::ReportModels;
use ecad_engine::export::printbook;
use ecad_model::{Document, PageId};
use serde_json::json;

use super::part_lines::run;
use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::demo;

const DATASHEET: &str = "https://maker.example/ct-9a.pdf";

/// The demo with a datasheet on -K01, its first two pages in a folder, and a contents page.
fn project(tag: &str) -> (Document, ReportModels) {
    let (_tmp, mut h, _) = demo(tag);
    run(&mut h, "partset", json!({"device": "-K01", "datasheet": DATASHEET}));
    run(&mut h, "newpage", json!({"generated": "contents"}));
    run(&mut h, "newfolder", json!({"name": "Schematics"}));
    let d = doc(&mut h);
    let folder = d.folders().keys().next().unwrap().hex();
    for p in &d.page_order()[..2] {
        run(&mut h, "movepage", json!({"page": p.hex(), "folder": folder}));
    }
    let d = doc(&mut h);
    let reports = ReportModels::build_with(&d, &ecad_engine::styles::draw::LOOK);
    (d, reports)
}

/// The PDF of `pages`, a byte a character.
fn pdf(d: &Document, r: &ReportModels, pages: &[PageId]) -> String {
    let none = (&Default::default(), &Default::default(), &Default::default());
    let mut p = printbook::print(d, pages, none.0, none.1, none.2, 0.01, Some(r), Default::default(), None, &mut |_, _| true).unwrap();
    p.files.remove(0).3.unwrap().iter().map(|b| char::from(*b)).collect()
}

fn count(pdf: &str, what: &str) -> usize {
    pdf.matches(what).count()
}

#[test]
fn the_pdf_has_the_page_tree_the_page_numbers_and_links() {
    let (d, r) = project("pdf-tree");
    let whole = pdf(&d, &r, d.page_order());
    assert_eq!(whole, pdf(&d, &r, d.page_order()), "the same project prints the same bytes");
    for title in ["(Schematics)", "(1 Power distribution)", "(2 Motor starter)", "(3 Control)", "(6 Terminal plan)", "(7 Terminal plan)"] {
        assert_eq!(count(&whole, &format!("/Title{title}")), 1, "{title}");
    }
    for number in ["/P(1)", "/P(7)"] {
        assert_eq!(count(&whole, number), 1, "{number}");
    }
    assert_eq!(count(&whole, &format!("/URI({DATASHEET})")), 1, "from its tag in the parts list");
    // One page alone: its references name pages that are not in the file.
    let motor = d.page_order().iter().find(|p| d.pages()[*p].title.as_str() == "Motor starter").copied().unwrap();
    let alone = pdf(&d, &r, &[motor]);
    assert_eq!((count(&alone, "/Subtype/Link"), count(&alone, "/Title(2 Motor starter)")), (0, 1));
    assert!(count(&whole, "/Subtype/Link") > 40);
}

#[test]
fn a_reference_goes_to_the_place_it_names() {
    use ecad_electrical::pages::generated::Goes;
    let (d, r) = project("pdf-places");
    let (drawn, sheets) = printbook::build(&d, d.page_order(), &Default::default(), 0.01, Some(&r)).unwrap();
    let mut places = ecad_electrical::references::devices::places::Places::new(&d);
    let mut read = 0;
    for s in &sheets {
        for l in &s.links {
            let Goes::Page { page, at: Some(at), .. } = &l.goes else { continue };
            // The reference texts within the link, as the page prints them.
            for e in drawn.model.iter() {
                let ecad_canvas::doc::EntityKind::Text(t) = &e.kind else { continue };
                let b = ecad_canvas::doc::extent_bounds(&drawn, e);
                let inside = b.min.x >= l.lo.x && b.min.y >= l.lo.y && b.max.x <= l.hi.x && b.max.y <= l.hi.y;
                if inside && t.value.contains('/') {
                    assert_eq!(t.value, places.text(*page, Some(*at)), "on page {}", s.number);
                    read += 1;
                }
            }
        }
    }
    assert!(read > 20, "arrows, contacts, coils and terminals: {read}");
    // Two places in one text: each goes to its own page.
    let first = &sheets[0];
    let pages: std::collections::BTreeSet<_> =
        first.links.iter().filter_map(|l| if let Goes::Page { page, .. } = l.goes { Some(page) } else { None }).collect();
    assert!(pages.len() >= 3, "{pages:?}");
}
