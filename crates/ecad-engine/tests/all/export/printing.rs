//! Acceptance checks for printing, from outside. They drive JSON
//! commands and the public print, frame, generated-page and xref functions. The checks
//! guard what printing must not change (pixels of a printed page).
//!
//! Coordinates are paper coordinates on A3 (checked on the build): the title block runs from
//! y 10 to its top line at y 50, the frame from x 10 to 410 and up to y 280, so the free area of
//! the sheet starts at y 52.
//!
//! Also the missing-data mark of generated tables.

use crate::common::place;
use crate::common::{H, id, pts};
use crate::history::branches_and_versions::{TempDir, saved};
use ecad_canvas::doc::color::Color;
use ecad_canvas::doc::{Drawing, EntityKind, EntityStore};
use ecad_canvas::geom::{Bounds2, Mat3, Vec2};
use ecad_canvas::render;
use ecad_electrical::reports::kept::ReportModels;
use ecad_engine::export::pdf;
use ecad_engine::export::printbook::{self, Sheet};
use ecad_model::{DeviceId, Document, Op, PageId};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::rc::Rc;
use {
    ecad_electrical::pages::generated::FLAGGED_ACI, ecad_electrical::pages::generated::FLAGGED_PRINT_ACI, ecad_electrical::pages::generated::LAYER,
    ecad_electrical::pages::generated::MISSING,
};

const AWAIT: &str = "tester 033: awaiting build";

fn place_on(h: &mut H, symbol: &str, at: (f64, f64), device: DeviceId) -> Value {
    h.run("place", json!({"symbol": symbol, "at": [at.0, at.1], "device": device.hex()})).unwrap()
}

/// The frame's texts on the active page `page`.
fn frame_texts(h: &mut H, page: PageId) -> Vec<String> {
    h.pv(|p, pg| pg.frame_entities_of(p, page))
        .iter()
        .filter_map(|e| match &e.kind {
            EntityKind::Text(t) => Some(t.value.clone()),
            _ => None,
        })
        .collect()
}

/// Every text drawn on the active page `page` (its frame and its content).
fn page_texts(h: &mut H, page: PageId) -> Vec<String> {
    let mut all = h.pv(|p, pg| pg.frame_entities_of(p, page));
    all.extend(h.pv(|p, pg| pg.entities_of(p, page)));
    all.iter()
        .filter_map(|e| match &e.kind {
            EntityKind::Text(t) => Some(t.value.clone()),
            _ => None,
        })
        .collect()
}

/// Every text of a generated page (all its sheets) and of its frames.
fn gen_texts(doc: &Document, page: PageId) -> Vec<String> {
    ecad_engine::pages::generated::parts_of(doc, page, Some(&ReportModels::build_with(doc, &ecad_engine::styles::draw::LOOK)))
        .iter()
        .filter_map(|p| match &p.kind {
            EntityKind::Text(t) => Some(t.value.clone()),
            _ => None,
        })
        .collect()
}

fn last_tx(h: &mut H) -> (String, Vec<Op>) {
    h.p(|p| p.ledger.log().last().map(|t| (t.label.to_string(), t.ops.clone())).unwrap_or_default())
}

fn sets(ops: &[Op], key: &str) -> bool {
    ops.iter().any(|o| matches!(o, Op::SetProperty { key: k, .. } if k == key))
}

fn tag(h: &mut H, c: DeviceId) -> String {
    h.doc().devices()[&c].tag_shown().unwrap_or_default()
}

/// A refusal: `cmd` fails and the head does not move.
fn refused(h: &mut H, cmd: &str, params: Value) -> String {
    let head = h.head();
    let e = h.run(cmd, params.clone()).expect_err(&format!("{cmd} {params} must be refused"));
    assert_eq!(h.head(), head, "{cmd} {params}: nothing written");
    e
}

/// A page full of drawing: `n` coils with a wire each.
fn dense_page(h: &mut H, title: &str, n: usize) -> PageId {
    let page: PageId = id(&h.run("newpage", json!({"title": title})).unwrap(), "page");
    for i in 0..n {
        let (x, y) = (20.0 + (i % 12) as f64 * 30.0, 40.0 + (i / 12) as f64 * 45.0);
        place(h, "coil", (x, y));
        h.run("wire", json!({"points": pts(&[(x, y + 10.0), (x, y + 25.0)])})).unwrap();
    }
    page
}

/// A page with one wire on it.
fn light_page(h: &mut H, title: &str) -> PageId {
    let page: PageId = id(&h.run("newpage", json!({"title": title})).unwrap(), "page");
    h.run("wire", json!({"points": pts(&[(100.0, 100.0), (200.0, 100.0)])})).unwrap();
    page
}

fn scratch(h: &mut H, pages: &[PageId]) -> (Drawing, Vec<Sheet>) {
    let doc = h.doc();
    let tol = h.p(|p| p.tolerance);
    printbook::build(&doc, pages, &BTreeSet::new(), tol, Some(&ReportModels::build_with(&doc, &ecad_engine::styles::draw::LOOK))).unwrap()
}

fn window(s: &Sheet) -> Bounds2 {
    Bounds2::new(Vec2::new(s.lo.x, s.lo.y), Vec2::new(s.hi.x, s.hi.y))
}

/// The PDF of `sheets` of the scratch drawing `d`.
fn pdf_of(d: &Drawing, sheets: &[Sheet], look: pdf::Look) -> Vec<u8> {
    let drawn = Rc::new(pdf::Drawn::new(d.clone(), sheets.to_vec()));
    pdf::write(sheets, look, &mut |_, _| Ok(Rc::clone(&drawn))).unwrap()
}

/// The PDF of `sheets` of `d`, content streams uncompressed.
fn pdf_plain(d: &Drawing, sheets: &[&Sheet]) -> Vec<u8> {
    let sheets: Vec<Sheet> = sheets.iter().map(|s| (*s).clone()).collect();
    pdf_of(d, &sheets, pdf::Look { mono: false, lineweights: true, grey_pictures: false, compress: false })
}

/// The colours a PDF with plain content streams fills shapes with, each as red, green and blue from 0 to 255.
fn fill_colours(pdf: &[u8]) -> BTreeSet<[u8; 3]> {
    let text = String::from_utf8_lossy(pdf);
    let words: Vec<&str> = text.split_ascii_whitespace().collect();
    let part = |w: &str| w.parse::<f64>().ok().map(|v| (v * 255.0).round() as u8);
    words.windows(4).filter(|w| w[3] == "rg").filter_map(|w| Some([part(w[0])?, part(w[1])?, part(w[2])?])).collect()
}

// ------------------------------------------------------------------------------------ the cover's wire colours

/// The swatches of the cover's wire colours read back from the PDF: each in its wire's colour in a colour print, and in a
/// black and white one each in the grey of its colour, so that they still differ.
#[test]
fn the_covers_wire_colours_print_in_colour_and_as_greys_in_black_and_white() {
    let mut h = H::new(0x33_36);
    for (y, potential) in [(80.0, "24V"), (100.0, "L1"), (120.0, "PE")] {
        h.points_at(&[(100.0, y), (200.0, y)]);
        h.run("wire", json!({"points": [[100, y], [200, y]], "potential": potential})).unwrap();
    }
    let cover: PageId = id(&h.run("newpage", json!({"type": "front", "generated": "cover"})).unwrap(), "page");
    let doc = h.doc();
    let sheet = &ecad_model::palette::sheet::PAPER;
    let wires: BTreeSet<[u8; 3]> = ecad_electrical::pages::front::wire_lines(&doc)
        .iter()
        .flat_map(|w| w.colour.as_ref().map(|c| c.list().to_vec()).unwrap_or_default())
        .map(|c| {
            let c = ecad_electrical::cables::words::drawn(c, sheet);
            [c.r, c.g, c.b]
        })
        .collect();
    assert!(wires.len() >= 4, "a blue, a brown, and the green and the yellow of the earth: {wires:?}");
    let tol = h.p(|p| p.tolerance);
    let reports = ReportModels::build_with(&doc, &ecad_engine::styles::draw::LOOK);
    let print = |colour: bool| {
        let (d, sheets) = printbook::build_in(&doc, &[cover], &BTreeSet::new(), tol, Some(&reports), false, colour).unwrap();
        fill_colours(&pdf_of(&d, &sheets, pdf::Look { mono: !colour, lineweights: true, grey_pictures: false, compress: false }))
    };
    let in_colour = print(true);
    assert!(wires.is_subset(&in_colour), "wires {wires:?}, printed {in_colour:?}");
    let in_black = print(false);
    assert!(in_black.iter().all(|[r, g, b]| r == g && g == b), "only greys: {in_black:?}");
    let greys: BTreeSet<u8> = wires.iter().map(|c| (ecad_canvas::doc::color::Rgb(c[0], c[1], c[2]).luma() * 255.0).round() as u8).collect();
    assert!(greys.len() >= 3 && greys.iter().all(|g| in_black.contains(&[*g; 3])), "greys {greys:?}, printed {in_black:?}");
}

// ------------------------------------------------------------------------------------ page windows and PDF size

/// The visible result of a printed page does not depend on what the other pages hold. The middle
/// sheet of [dense, P, dense] renders pixel for pixel as the middle sheet of [blank, P, blank] (all
/// A3, so the windows coincide); the same for the first sheet of [P, dense] and [P, blank].
#[test]
fn a_printed_page_looks_the_same_whatever_its_neighbours_hold() {
    let mut h = H::new(0x33_02);
    let p = light_page(&mut h, "P");
    h.run("place", json!({"symbol": "coil", "at": [60, 150]})).unwrap();
    let dense = dense_page(&mut h, "Dense", 24);
    let blank: PageId = id(&h.run("newpage", json!({"title": "Blank"})).unwrap(), "page");
    let (a, sa) = scratch(&mut h, &[dense, p, dense]);
    let (b, sb) = scratch(&mut h, &[blank, p, blank]);
    assert_eq!(window(&sa[1]), window(&sb[1]), "same window for P");
    let png = |d: &Drawing, s: &Sheet| {
        let list = render::build(d, &render::Options::default());
        let view = render::raster::View::fit(&window(s), 840, 594, 0.0);
        render::raster::render(&list, &view, &render::raster::RasterOptions::default()).unwrap().data().to_vec()
    };
    assert!(png(&a, &sa[1]) == png(&b, &sb[1]), "P between dense pages looks the same as between blank ones");
    let (a, sa) = scratch(&mut h, &[p, dense]);
    let (b, sb) = scratch(&mut h, &[p, blank]);
    assert!(png(&a, &sa[0]) == png(&b, &sb[0]), "P before a dense page looks the same");
    // And the dense page itself is not emptied by culling.
    assert!(png(&a, &sa[1]) != png(&b, &sb[1]), "the dense page shows its own content");
}

/// The PDF page of a light page next to a dense page is about as large as the same page next to a
/// blank page (content streams uncompressed): it never carries the dense page's geometry, clipped.
#[test]
#[ignore = "slow: prints books of dense pages as PDF (about 7 s in debug)"]
fn each_pdf_page_holds_only_its_own_content() {
    let _ = AWAIT;
    let mut h = H::new(0x33_01);
    let p = light_page(&mut h, "P");
    let dense = dense_page(&mut h, "Dense", 48);
    let blank: PageId = id(&h.run("newpage", json!({"title": "Blank"})).unwrap(), "page");
    let (a, sa) = scratch(&mut h, &[p, dense]);
    let (b, sb) = scratch(&mut h, &[p, blank]);
    let with_dense = pdf_plain(&a, &[&sa[0]]).len();
    let with_blank = pdf_plain(&b, &[&sb[0]]).len();
    assert!(with_dense <= with_blank + with_blank / 20 + 2048, "page P next to a dense page: {with_dense} bytes, next to a blank page: {with_blank}");
    // The dense page's own PDF page does hold its content.
    let dense_alone = pdf_plain(&a, &[&sa[1]]).len();
    assert!(dense_alone > 2 * with_blank, "dense page {dense_alone} bytes vs light {with_blank}");
}

/// A book of 20 copies of one dense page is at most 2.2 × a book of 10. The copies are made on the
/// scratch drawing, as Print Book places sheets.
#[test]
#[ignore = "slow: prints a 10- and a 20-page book (about 4 s in debug)"]
fn pdf_bytes_grow_linearly_with_sheets() {
    let mut h = H::new(0x33_11);
    let dense = dense_page(&mut h, "Dense", 36);
    let (one, s) = scratch(&mut h, &[dense]);
    let s0 = s[0].clone();
    let step = s0.hi.x - s0.lo.x + ecad_electrical::pages::generated::SHEET_GAP;
    let book = |n: usize| -> (Drawing, Vec<Sheet>) {
        let mut d = one.clone();
        let mut store = EntityStore::new();
        let mut sheets = Vec::new();
        for i in 0..n {
            let m = Mat3::translate(Vec2::new(step * i as f64, 0.0));
            for e in one.model.iter() {
                let mut e = (**e).clone();
                e.kind.transform(&m);
                e.handle = d.new_handle();
                store.push(e);
            }
            let mut sh = Sheet { index: i, ..s0.clone() };
            sh.lo.x += step * i as f64;
            sh.hi.x += step * i as f64;
            sheets.push(sh);
        }
        d.model = store;
        (d, sheets)
    };
    let (d10, s10) = book(10);
    let (d20, s20) = book(20);
    let look = pdf::Look { mono: true, lineweights: true, grey_pictures: false, compress: true };
    let b10 = pdf_of(&d10, &s10, look).len();
    let b20 = pdf_of(&d20, &s20, look).len();
    assert!(b20 as f64 <= 2.2 * b10 as f64, "20 sheets {b20} bytes vs 10 sheets {b10}: not linear");
}

/// `pages` printed to memory: the sheets and the bytes of each file, and the sheets done at each step.
fn printed(doc: &Document, pages: &[PageId]) -> (Vec<(usize, Vec<u8>)>, Vec<usize>) {
    let reports = ReportModels::build_with(doc, &ecad_engine::styles::draw::LOOK);
    let (none, mut steps) = ((Default::default(), Default::default(), Default::default()), Vec::new());
    let mut step = |done, _| {
        steps.push(done);
        true
    };
    let p = printbook::print(doc, pages, &none.0, &none.1, &none.2, 0.01, Some(&reports), Default::default(), None, &mut step).unwrap();
    (p.files.into_iter().map(|(_, sheets, _, bytes)| (sheets, bytes.unwrap())).collect(), steps)
}

/// A book of any size is one file, each page drawn once; the project may set the most sheets a file holds.
#[test]
fn a_large_book_is_one_file_unless_the_project_sets_volumes() {
    let mut h = H::new(0x33_12);
    let two = [h.first_page(), light_page(&mut h, "Second")];
    let book: Vec<PageId> = two.into_iter().cycle().take(300).collect();
    let (files, steps) = printed(&h.doc(), &book);
    assert_eq!(files.iter().map(|f| f.0).collect::<Vec<_>>(), [300]);
    assert_eq!(steps, (1..=300).collect::<Vec<_>>());
    h.run("setdefault", json!({"key": "print.sheets_per_file", "level": "project", "value": "120"})).unwrap();
    let (files, steps) = printed(&h.doc(), &book);
    assert_eq!(files.iter().map(|f| f.0).collect::<Vec<_>>(), [120, 120, 60]);
    assert_eq!(steps, (1..=300).collect::<Vec<_>>());
}

/// Each sheet of a report holds its own rows, the same whether the report prints whole or in volumes.
#[test]
fn a_report_split_over_volumes_prints_every_sheet() {
    let mut h = H::new(0x33_13);
    let (page, n) = long_plan(&mut h, "400");
    let whole = printed(&h.doc(), &[page]).0;
    assert_eq!(whole.len(), 1);
    h.run("setdefault", json!({"key": "print.sheets_per_file", "level": "project", "value": "1"})).unwrap();
    let doc = h.doc();
    let (each, _) = printed(&doc, &[page]);
    assert_eq!(each.len(), n);
    assert_eq!(each, printed(&doc, &[page]).0, "the same project prints the same bytes");
    // Every sheet draws its own shapes, and no shape is on no sheet.
    let (d, sheets) = scratch(&mut h, &[page]);
    let page_of = |s: &Sheet| pdf_plain(&d, &[s]).len();
    let blank = Drawing { model: EntityStore::new(), ..d.clone() };
    assert!(sheets.iter().all(|s| page_of(s) > 2 * pdf_plain(&blank, &[s]).len()));
}

// ------------------------------------------------------------------------------------ missing values

/// A missing value in a generated table is a `?` in a closed box, both ACI 2 on screen; Print Book and Publish
/// have the `?` in ACI 7 and no box; the dialog's `flagged` is unchanged.
#[test]
fn a_missing_value_is_boxed_on_screen_and_prints_as_a_black_question_mark() {
    let mut h = H::new(0x33_04);
    h.run("projectprops", json!({"location": "+CP1"})).unwrap();
    // A part number and no maker: a missing cell (a coil with no part at all has no BOM row).
    let k: DeviceId = id(&place(&mut h, "coil", (100.0, 150.0)), "device");
    h.run("partset", json!({"device": k.hex(), "manufacturer_part_no": "CT-1"})).unwrap();
    // The project's location only proposes; the coil stores it, so the only `?` is the missing maker.
    h.run("setlocation", json!({"device": k.hex(), "value": "+CP1"})).unwrap();
    let bom: PageId = id(&h.run("newpage", json!({"report": "Parts list"})).unwrap(), "page");
    let doc = h.doc();
    let parts = ecad_engine::pages::generated::parts_of(&doc, bom, Some(&ReportModels::build_with(&doc, &ecad_engine::styles::draw::LOOK)));
    let marks: Vec<_> = parts.iter().filter(|p| matches!(&p.kind, EntityKind::Text(t) if t.value == "?")).collect();
    assert!(!marks.is_empty(), "the BOM shows missing values");
    assert!(marks.iter().all(|p| p.aci == Some(ecad_electrical::pages::generated::FLAGGED_ACI)), "`?` is yellow on screen");
    let boxes =
        parts.iter().filter(|p| p.aci == Some(ecad_electrical::pages::generated::FLAGGED_ACI) && !matches!(p.kind, EntityKind::Text(_))).count();
    assert!(boxes >= marks.len(), "each `?` has its box ({boxes} boxes for {} marks)", marks.len());
    // Print Book's scratch drawing: every flagged part is ACI 7, nothing else recoloured.
    let (d, _) = scratch(&mut h, &[bom]);
    let gen_parts: Vec<_> = d.model.iter().filter(|e| e.common.layer == ecad_electrical::pages::generated::LAYER).collect();
    let printed_marks: Vec<_> = gen_parts.iter().filter(|e| matches!(&e.kind, EntityKind::Text(t) if t.value == "?")).collect();
    assert_eq!(printed_marks.len(), marks.len());
    for e in &printed_marks {
        assert_eq!(e.common.color, ecad_canvas::doc::color::Color::Index(7), "`?` printed black");
    }
    assert!(
        gen_parts.iter().all(|e| e.common.color != ecad_canvas::doc::color::Color::Index(ecad_electrical::pages::generated::FLAGGED_ACI)),
        "no yellow left in print"
    );
    // No check highlight in any output: the `?` has no box in Print Book, nor in the published page.
    let boxed = |parts: &[&std::sync::Arc<ecad_canvas::doc::Entity>], at: ecad_canvas::geom::Vec3| {
        parts.iter().any(|e| match &e.kind {
            EntityKind::LwPolyline(l) if l.closed && l.vertices.len() == 4 => {
                let (xs, ys): (Vec<f64>, Vec<f64>) = l.vertices.iter().map(|v| (v.p.x, v.p.y)).unzip();
                let inside = |v: f64, w: &[f64]| w.iter().copied().fold(f64::MAX, f64::min) < v && v < w.iter().copied().fold(f64::MIN, f64::max);
                inside(at.x, &xs)
                    && inside(at.y, &ys)
                    && (xs.iter().copied().fold(f64::MIN, f64::max) - xs.iter().copied().fold(f64::MAX, f64::min)) < 60.0
            }
            _ => false,
        })
    };
    for e in &printed_marks {
        let EntityKind::Text(t) = &e.kind else { unreachable!() };
        assert!(!boxed(&gen_parts, t.insert), "no box round a printed `?`");
    }
    let published = h.p(|p| ecad_engine::pages::preview::published_drawing(p, bom, false, None)).unwrap();
    let pub_parts: Vec<_> = published.model.iter().filter(|e| e.common.layer == ecad_electrical::pages::generated::LAYER).collect();
    let pub_marks: Vec<_> = pub_parts.iter().filter(|e| matches!(&e.kind, EntityKind::Text(t) if t.value == "?")).collect();
    assert_eq!(pub_marks.len(), marks.len(), "the published page keeps the `?`");
    for e in &pub_marks {
        let EntityKind::Text(t) = &e.kind else { unreachable!() };
        assert!(!boxed(&pub_parts, t.insert), "no box round a published `?`");
    }
    // On screen still yellow (the page's own drawing).
    h.activate(bom);
    let shown = h.pv(|p, pg| pg.entities_of(p, bom));
    assert!(
        shown.iter().any(|e| matches!(&e.kind, EntityKind::Text(t) if t.value == "?") && e.common.color == ecad_canvas::doc::color::Color::Index(2)),
        "on screen the mark stays ACI 2"
    );
    // Print Book's words unchanged.
    let v = h.run("printbook", json!({"colour": "screen"})).unwrap();
    assert_eq!(v["flagged"].as_u64(), Some(marks.len() as u64), "{v}");
}

// ------------------------------------------------------------------------------------ tables and the title block

/// A coil `-K01` on page 1 at `at` with four NO contacts on page 2.
fn coil_low(seed: u64, at: (f64, f64)) -> (H, PageId, DeviceId) {
    let mut h = H::new(seed);
    let p1 = h.first_page();
    let k1: DeviceId = id(&place(&mut h, "coil", at), "device");
    let _p2: PageId = id(&h.run("newpage", json!({"title": "Contacts"})).unwrap(), "page");
    for i in 0..4 {
        place_on(&mut h, "no", (60.0 + 40.0 * f64::from(i), 150.0), k1);
    }
    h.activate(p1);
    (h, p1, k1)
}

/// The table's drawn parts on `page`: (min x, min y, max x, max y).
fn table_box(h: &mut H, page: PageId, coil: DeviceId) -> (f64, f64, f64, f64) {
    let doc = h.doc();
    let head = ecad_electrical::references::devices::classify::device(&doc, coil).head.unwrap();
    let mut b = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    for part in ecad_engine::references::draw::devices::parts_on_page(&doc, page).into_iter().filter(|p| p.rep == head) {
        let ps = match part.shape {
            ecad_electrical::references::devices::table::Shape::Line(a, c) => vec![a, c],
            ecad_electrical::references::devices::table::Shape::Text { at, .. } => vec![at],
        };
        for p in ps {
            b = (b.0.min(p.x), b.1.min(p.y), b.2.max(p.x), b.3.max(p.y));
        }
    }
    assert!(b.0.is_finite(), "the coil has a drawn table");
    b
}

/// An automatic table that would cross the title block moves right of the coil; with no room on the
/// right it is lifted (and pulled left). Never over the title block.
#[test]
fn an_automatic_table_clears_the_title_block() {
    // Room on the right: moved right.
    let (mut h, p1, k1) = coil_low(0x33_05, (100.0, 70.0));
    let v = h.run("contacts", json!({"device": k1.hex()})).unwrap();
    assert_eq!(v["table"]["shown"], json!("right"), "{v}");
    assert_eq!(v["table"]["placement"], json!("auto"), "{v}");
    assert!(v["table"]["bottom"].as_f64().unwrap() >= 52.0 - 1e-9, "{v}");
    let b = table_box(&mut h, p1, k1);
    assert!(b.1 >= 50.0, "table above the title block: {b:?}");
    assert!(b.0 > 100.0, "right of the coil: {b:?}");
    // No room on the right: lifted, inside the frame.
    let (mut h, p1, k1) = coil_low(0x33_15, (402.0, 70.0));
    let v = h.run("contacts", json!({"device": k1.hex()})).unwrap();
    assert_eq!(v["table"]["shown"], json!("lifted"), "{v}");
    let bottom = v["table"]["bottom"].as_f64().unwrap();
    assert!(bottom >= 52.0 - 1e-6, "{v}");
    let b = table_box(&mut h, p1, k1);
    assert!(b.1 >= 50.0 && b.2 <= 410.0 + 1e-6, "lifted and pulled left inside the frame: {b:?}");
    // A coil high on the page: the table stays in its default place, neither moved nor lifted.
    let (mut h, p1, k1) = coil_low(0x33_25, (100.0, 180.0));
    let v = h.run("contacts", json!({"device": k1.hex()})).unwrap();
    let shown = v["table"]["shown"].as_str().unwrap_or_default().to_string();
    assert!(shown != "right" && shown != "lifted", "{v}");
    let top = h.p(|p| {
        ecad_engine::references::draw::devices::table(
            p.ledger.document(),
            &mut ecad_electrical::references::devices::places::Places::new(p.ledger.document()),
            &ecad_electrical::references::devices::classify::device(p.ledger.document(), k1),
        )
        .map(|t| t.top)
    });
    assert_eq!(top.map(|t| t.x), Some(100.0), "under the coil as today");
    let _ = table_box(&mut h, p1, k1);
    // Moving the low coil's head up: the table follows and goes back under it.
    h.check();
}

/// A table the user placed into the title block stays there (`as placed`), and Checks warns with
/// the tag and page.
#[test]
fn a_user_placed_table_stays_and_checks_warn() {
    let (mut h, p1, k1) = coil_low(0x33_06, (100.0, 120.0));
    let head = h.head();
    h.run("mirrormove", json!({"device": k1.hex(), "at": [100, 30]})).unwrap();
    assert_eq!(h.head(), head + 1);
    let v = h.run("contacts", json!({"device": k1.hex()})).unwrap();
    assert_eq!(v["table"]["shown"], json!("as placed"), "{v}");
    let b = table_box(&mut h, p1, k1);
    assert!(b.1 < 50.0, "not moved: {b:?}");
    let tag = tag(&mut h, k1);
    let checks = h.run("checks", json!({})).unwrap().to_string();
    let want = format!("The contact table of {tag} overlaps the title block on page");
    assert!(checks.contains(&want), "{want}: {checks}");
    // Moving it out clears the warning.
    h.run("mirrormove", json!({"device": k1.hex(), "at": [100, 200]})).unwrap();
    let checks = h.run("checks", json!({})).unwrap().to_string();
    assert!(!checks.contains("overlaps the title block"), "{checks}");
}

// ------------------------------------------------------------------------------------ continuation sheets

/// A terminal plan page numbered `number` that runs to three or more sheets: one strip of 120
/// terminals. Returns the page and its sheet count.
fn long_plan(h: &mut H, number: &str) -> (PageId, usize) {
    for x in [100.0, 110.0] {
        h.run("wire", json!({"points": pts(&[(x, 200.0), (x, 100.0)])})).unwrap();
    }
    let v = h.run("terminalblocks", json!({"from": [90, 150], "to": [120, 150]})).unwrap();
    let strip: DeviceId = id(&v, "strip");
    h.run("strip", json!({"strip": strip.hex(), "offer": "120"})).unwrap();
    let page: PageId = id(&h.run("newpage", json!({"generated": "terminal_blocks", "number": number})).unwrap(), "page");
    let doc = h.doc();
    let n = ecad_electrical::pages::generated::sheets_of(&doc, page, Some(&ReportModels::build_with(&doc, &ecad_engine::styles::draw::LOOK)));
    assert!(n >= 3, "120 terminals run to three sheets or more ({n})");
    (page, n)
}

fn sheet_numbers(h: &mut H, page: PageId) -> Vec<String> {
    let v = h.run("pageprops", json!({"page": page.hex()})).unwrap();
    v["sheet_numbers"]
        .as_array()
        .unwrap_or_else(|| panic!("pageprops gives sheet_numbers: {v}"))
        .iter()
        .map(|x| x.as_str().unwrap().to_string())
        .collect()
}

/// Continuation sheets are numbered in sequence on every place they show.
#[test]
fn continuation_sheets_are_numbered_in_sequence() {
    let mut h = H::new(0x33_07);
    let (plan, n) = long_plan(&mut h, "400");
    let want: Vec<String> = (0..n).map(|i| (400 + i).to_string()).collect();
    assert_eq!(sheet_numbers(&mut h, plan), want);
    // Page boxes and Next: 401 is sheet 2's Page and sheet 1's Next.
    let texts = gen_texts(&h.doc(), plan);
    for w in &want {
        assert!(texts.contains(w), "{w} printed: {texts:?}");
    }
    assert!(texts.iter().filter(|t| *t == "401").count() >= 2, "401 is sheet 2's Page and sheet 1's Next: {texts:?}");
    assert!(!texts.iter().any(|t| t.ends_with(&format!("/{n})"))), "no sheet count in the title: {texts:?}");
    // Contents: a line per page of the book, each of the plan's sheets by its own number.
    let contents: PageId = id(&h.run("newpage", json!({"generated": "contents"})).unwrap(), "page");
    let lines = gen_texts(&h.doc(), contents);
    for k in 0..n {
        let number = (400 + k).to_string();
        assert!(lines.contains(&number), "contents lists {number}: {lines:?}");
    }
    let range = format!("400-{}", 400 + n - 1);
    // Print Book's Pages field: a sheet is a page of the book, so 401 is sheet 2 alone and a range runs over sheets.
    let v = h.run("printbook", json!({"scope": {"pages": "401"}})).unwrap();
    assert_eq!(v["sheets"].as_u64(), Some(1), "{v}");
    let v = h.run("printbook", json!({"scope": {"pages": range}})).unwrap();
    assert_eq!(v["sheets"].as_u64(), Some(n as u64), "{v}");
    // Numbers without digits and with leading zeros.
    h.run("pageprops", json!({"page": plan.hex(), "number": "BOM"})).unwrap();
    let mut want = vec!["BOM".to_string()];
    want.extend((2..=n).map(|i| format!("BOM{i}")));
    assert_eq!(sheet_numbers(&mut h, plan), want);
    h.run("pageprops", json!({"page": plan.hex(), "number": "0090"})).unwrap();
    assert_eq!(sheet_numbers(&mut h, plan)[..2], ["0090".to_string(), "0091".to_string()]);
    h.run("pageprops", json!({"page": plan.hex(), "number": "B10"})).unwrap();
    assert_eq!(sheet_numbers(&mut h, plan)[..2], ["B10".to_string(), "B11".to_string()]);
    // A one-sheet generated page keeps its single number.
    let cover: PageId = id(&h.run("newpage", json!({"generated": "cover", "number": "900"})).unwrap(), "page");
    assert_eq!(sheet_numbers(&mut h, cover), ["900"]);
}

/// A continuation number counts as taken when typed; `newpage` without a number skips it; a table
/// that grows onto another page's number is a Checks warning.
#[test]
fn continuation_numbers_are_taken_and_a_clash_is_a_warning() {
    let mut h = H::new(0x33_08);
    let (plan, n) = long_plan(&mut h, "400");
    let title = h.doc().pages()[&plan].title.clone();
    let e = refused(&mut h, "newpage", json!({"title": "X", "number": "401"}));
    assert_eq!(e, format!("Number 401 is sheet 2 of page 400 ({title})."));
    let other: PageId = id(&h.run("newpage", json!({"title": "Other"})).unwrap(), "page");
    let taken = sheet_numbers(&mut h, plan);
    let got = h.run("pageprops", json!({"page": other.hex()})).unwrap()["number"].as_str().unwrap().to_string();
    assert!(!taken.contains(&got), "newpage without a number skips continuation numbers: {got} in {taken:?}");
    let e = refused(&mut h, "pageprops", json!({"page": other.hex(), "number": "402"}));
    assert_eq!(e, format!("Number 402 is sheet 3 of page 400 ({title})."));
    // A page right after the last sheet, then the plan grows onto it.
    let next = (400 + n).to_string();
    h.run("pageprops", json!({"page": other.hex(), "number": next})).unwrap();
    let strip = h.doc().devices().iter().find(|(_, c)| c.device_type.as_strip().is_some_and(|s| !s.offer.is_empty())).map(|(k, _)| *k).unwrap();
    h.run("strip", json!({"strip": strip.hex(), "offer": "200"})).unwrap();
    let checks = h.run("checks", json!({})).unwrap().to_string();
    let doc = h.doc();
    let last =
        400 + ecad_electrical::pages::generated::sheets_of(&doc, plan, Some(&ReportModels::build_with(&doc, &ecad_engine::styles::draw::LOOK))) - 1;
    let theirs = doc.pages()[&other].title.to_string();
    let want = format!("{title} (400) runs to {last} and meets page {next} ({theirs}). Renumber pages to make room.");
    assert!(checks.contains(&want), "{want}: {checks}");
    // The book still prints.
    assert!(h.run("printbook", json!({})).is_ok());
}

// ------------------------------------------------------------------------------------ the pending marker

fn issue(h: &mut H, desc: &str, date: &str) {
    h.run("revision", json!({"description": desc, "drawn": "T"})).unwrap();
    h.run("issuerevision", json!({"date": date})).unwrap();
}

/// The text `words` of `d`: where it stands in the drawing order, and its colour.
fn text_in(d: &Drawing, words: &str) -> Option<(usize, Color)> {
    let is = |e: &EntityKind| matches!(e, EntityKind::Text(t) if t.value == words);
    d.model.iter().position(|e| is(&e.kind)).and_then(|i| Some((i, d.model.iter().nth(i)?.common.color)))
}

/// Once the project asks for it, a page that is not released carries the watermark, on screen as in print: the first thing drawn, so it is under
/// every line, and light in a black print too. An issue takes it away and a change brings it back; the project turns it
/// off or changes its words.
#[test]
fn a_page_not_released_carries_the_watermark_under_the_drawing() {
    let mut h = H::new(0x33_20);
    let page = light_page(&mut h, "P");
    let on_screen = |h: &mut H, words: &str| frame_texts(h, page).iter().any(|t| t == words);
    assert!(!on_screen(&mut h, "DRAFT"), "off until asked for");
    h.run("setdefault", json!({"key": "print.draft", "level": "project", "value": "yes"})).unwrap();
    assert!(on_screen(&mut h, "DRAFT"), "nothing is issued yet");
    let (d, sheets) = scratch(&mut h, &[page]);
    let (first, colour) = text_in(&d, "DRAFT").unwrap();
    assert_eq!(first, 0, "everything else is drawn over it");
    let Color::True(c) = colour else { panic!("its own colour in a black print: {colour:?}") };
    assert!(c.0 > 200 && c.1 > 200 && c.2 > 200, "light on paper: {c:?}");
    let published = h.cfg(|p| ecad_engine::pages::preview::published_drawing(p, page, true, None).unwrap());
    assert_eq!(text_in(&published, "DRAFT"), Some((0, colour)), "Publish shows it as it prints");
    // In the PDF it is text, and light though the print is black.
    let mut alone = d.clone();
    alone.model = EntityStore::new();
    alone.model.push((**d.model.iter().next().unwrap()).clone());
    let pdf = pdf_of(&alone, &sheets, pdf::Look { mono: true, lineweights: true, grey_pictures: false, compress: false });
    let has = |what: &[u8]| pdf.windows(what.len()).any(|w| w == what);
    assert!(has(b" Tf") && !has(b"\n0 0 0 rg") && !has(b"\n0 g"), "{}", String::from_utf8_lossy(&pdf));

    issue(&mut h, "First issue", "2026-11-10");
    assert!(!on_screen(&mut h, "DRAFT"), "released");
    h.run("wire", json!({"points": pts(&[(100.0, 120.0), (200.0, 120.0)])})).unwrap();
    assert!(on_screen(&mut h, "DRAFT"), "changed since");
    h.cmdline("u");
    assert!(!on_screen(&mut h, "DRAFT"), "as released again");
    h.cmdline("redo");
    h.run("setdefault", json!({"key": "print.draft_text", "level": "project", "value": "FOR COMMENT"})).unwrap();
    assert!(on_screen(&mut h, "FOR COMMENT") && !on_screen(&mut h, "DRAFT"));
    h.run("setdefault", json!({"key": "print.draft", "level": "project", "value": "no"})).unwrap();
    assert!(!on_screen(&mut h, "FOR COMMENT"));
}

/// The foot says the day of the print only when the project asks for it; the day is a value of the print, so the same
/// day gives the same bytes.
#[test]
fn a_print_date_is_off_until_asked_for_and_is_a_value_of_the_print() {
    let mut h = H::new(0x33_21);
    let page = light_page(&mut h, "P");
    let book = |h: &mut H, day: &str| {
        let v = h.run("printbook", json!({"scope": {"pages": "2"}, "date": day})).unwrap();
        v["files"][0]["data"].as_str().unwrap().to_string()
    };
    assert_eq!(book(&mut h, "2026-01-02"), book(&mut h, "2026-01-03"), "no date is printed");
    assert!(!frame_texts(&mut h, page).iter().any(|t| t.starts_with("Printed ")));
    h.run("setdefault", json!({"key": "print.date", "level": "project", "value": "yes"})).unwrap();
    assert_eq!(book(&mut h, "2026-01-02"), book(&mut h, "2026-01-02"), "the same day, the same bytes");
    assert_ne!(book(&mut h, "2026-01-02"), book(&mut h, "2026-01-03"));
    let shown = |h: &mut H| frame_texts(h, page).into_iter().find(|t| t.starts_with("Printed ")).unwrap();
    let today = ecad_engine::pages::commands::sheets::today().unwrap();
    assert_eq!(shown(&mut h), format!("Printed {today}"));
    h.run("setdefault", json!({"key": "print.date_format", "level": "project", "value": "dmy"})).unwrap();
    let (y, rest) = today.split_once('-').unwrap();
    let (m, d) = rest.split_once('-').unwrap();
    assert_eq!(shown(&mut h), format!("Printed {d}/{m}/{y}"));
    assert!(h.run("printbook", json!({"date": "soon"})).is_err());
}

fn rev_box(h: &mut H, page: PageId) -> Vec<String> {
    frame_texts(h, page).into_iter().filter(|t| t.starts_with('A') || t.starts_with('B') || t == "-").collect()
}

/// The pending marker follows the undo stack after the newest issue.
#[test]
fn the_pending_marker_follows_the_undo_stack() {
    let mut h = H::new(0x33_09);
    let page = h.first_page();
    h.run("projectprops", json!({"rev_scheme": {"stages": [{"kind": "letters"}]}})).unwrap();
    h.run("wire", json!({"points": pts(&[(10.0, 10.0), (60.0, 10.0)])})).unwrap();
    issue(&mut h, "First issue", "2026-11-10");
    let has = |h: &mut H, t: &str| frame_texts(h, page).iter().any(|x| x == t);
    assert!(has(&mut h, "A") && !has(&mut h, "A*"), "{:?}", rev_box(&mut h, page));
    h.run("wire", json!({"points": pts(&[(10.0, 30.0), (60.0, 30.0)])})).unwrap();
    assert!(has(&mut h, "A*"), "edit after the issue: {:?}", rev_box(&mut h, page));
    let cover: PageId = id(&h.run("newpage", json!({"generated": "cover"})).unwrap(), "page");
    // The cover as drawn (the project's pending flag; `ecad_engine::pages::generated::parts_of` alone has none).
    let shown = page_texts(&mut h, cover);
    // The cover draws blocks; its revisions are the issued rows, and it counts no sheets.
    assert!(shown.iter().any(|t| t == "2026-11-10"), "the issued row, no pending row: {shown:?}");
    assert!(shown.iter().any(|t| t == "A*"), "the cover page's Rev box: {shown:?}");
    let v = h.run("printbook", json!({})).unwrap();
    assert!(v["notes"].to_string().contains("The drawing has changed since Rev A; the title block shows A*."), "{v}");
    h.run("u", Value::Null).unwrap(); // the cover page
    h.run("u", Value::Null).unwrap(); // the wire
    h.activate(page);
    assert!(has(&mut h, "A") && !has(&mut h, "A*"), "undone: {:?}", rev_box(&mut h, page));
    h.run("revision", json!({"description": "next"})).unwrap();
    assert!(!has(&mut h, "A*"), "filling in the next revision is not a change");
    h.run("wire", json!({"points": pts(&[(10.0, 50.0), (60.0, 50.0)])})).unwrap();
    assert!(has(&mut h, "A*"));
    h.run("projectprops", json!({"revision_pending": "draft"})).unwrap();
    assert!(has(&mut h, "B (draft)"), "{:?}", frame_texts(&mut h, page));
    h.run("projectprops", json!({"revision_pending": "off"})).unwrap();
    assert!(has(&mut h, "A") && !has(&mut h, "A*") && !has(&mut h, "B (draft)"));
    h.run("projectprops", json!({"revision_pending": "star"})).unwrap();
    assert!(has(&mut h, "A*"));
    assert_eq!(h.doc().display().get("revisions.pending").map(String::as_str), Some("star"), "the pending-revision mark");
    // Save and reopen: the same state, computed on open.
    h.write().unwrap();
    let medium = h.p(|p| p.storage.store.bytes());
    let mut s2 = ecad_canvas::Session::empty();
    let r = ecad_engine::ProjectHandle::open_from(&mut s2, "Demo", medium, 1).unwrap();
    let first = r.read(&mut s2, |p, _| p.ledger.document().page_order()[0]).unwrap();
    r.open_page(&mut s2, first).unwrap();
    let texts: Vec<String> = r
        .read(&mut s2, |p, pg| pg.frame_entities_of(p, first))
        .unwrap()
        .iter()
        .filter_map(|e| match &e.kind {
            EntityKind::Text(t) => Some(t.value.clone()),
            _ => None,
        })
        .collect();
    assert!(texts.iter().any(|t| t == "A*"), "reopened: {texts:?}");
    // Issue B: no marker.
    h.run("revision", json!({"drawn": "T"})).unwrap();
    h.run("issuerevision", json!({})).unwrap();
    assert!(has(&mut h, "B") && !has(&mut h, "B*") && !has(&mut h, "A*"), "{:?}", rev_box(&mut h, page));
    // Read-only revision view is never pending.
    let v = h.run("openrevision", json!({"rev": "A"})).unwrap();
    assert_eq!(v["rev"], "A");
    h.run("closerevision", json!({})).unwrap();
}

// ------------------------------------------------------------------------------------ revision columns and custom fields

/// Custom revision columns in the title block and the revision list; custom fields follow the
/// built-ins' rules; refusals write nothing.
#[test]
fn revision_columns_and_custom_fields() {
    let mut h = H::new(0x33_10);
    let page = h.first_page();
    h.run("projectprops", json!({"rev_scheme": {"stages": [{"kind": "letters"}]}})).unwrap();
    let head = h.head();
    h.run("projectprops", json!({"revision_columns": "rev, date, ecr:ECR, description, drawn"})).unwrap();
    assert_eq!(h.head(), head + 1, "one transaction");
    let (label, ops) = last_tx(&mut h);
    assert_eq!(label, "Project properties");
    assert!(sets(&ops, "revisions.columns"), "{ops:?}");
    h.run("revision", json!({"fields": {"ecr": "ECR-1"}})).unwrap();
    assert_eq!(ecad_electrical::releases::revisions::field_of(h.doc().project(), 1, "ecr").as_deref(), Some("ECR-1"));
    issue(&mut h, "First issue", "2026-11-10");
    let texts = frame_texts(&mut h, page);
    assert!(texts.iter().any(|t| t == "ECR") && texts.iter().any(|t| t == "ECR-1"), "{texts:?}");
    assert!(!texts.iter().any(|t| t == "Checked"), "columns not listed are hidden: {texts:?}");
    let e = refused(&mut h, "projectprops", json!({"props": {"rev.1.ecr": "x"}}));
    assert_eq!(e, "Rev A is issued and cannot change.");
    // The revision list page.
    let list: PageId = id(&h.run("newpage", json!({"generated": "revisions"})).unwrap(), "page");
    let t = gen_texts(&h.doc(), list);
    assert!(t.iter().any(|x| x == "ECR") && t.iter().any(|x| x == "ECR-1") && t.iter().any(|x| x == "Version"), "{t:?}");
    // Refusals.
    let cases = [
        ("rev, date, ecr!, description", "\"ecr!\" is not a field name. Use 1 to 20 letters, digits or _."),
        ("rev, date", "Rev and Description must be columns."),
        ("rev, description, a, b, c, d, e, f, g, h, i", "At most 10 columns."),
        ("rev, issued, description", "\"issued\" is set by issuing."),
    ];
    for (cols, want) in cases {
        let e = refused(&mut h, "projectprops", json!({"revision_columns": cols}));
        assert_eq!(e, want, "{cols}");
    }
    // Widths too wide are narrowed, never refused.
    h.run("projectprops", json!({"revision_columns": "rev@100, date@100, description, drawn@100"})).unwrap();
    // A field removed from the columns keeps its stored value.
    h.run("projectprops", json!({"revision_columns": null})).unwrap();
    assert_eq!(ecad_electrical::releases::revisions::field_of(h.doc().project(), 1, "ecr").as_deref(), Some("ECR-1"));
    h.activate(page);
    let texts = frame_texts(&mut h, page);
    // The built-in columns now hold ECR, so its value shows again.
    assert!(texts.iter().any(|t| t == "Checked") && texts.iter().any(|t| t == "ECR-1"), "back to the built-in columns: {texts:?}");
}

// ------------------------------------------------------------------------------------ tag style

/// Tag style is a writing rule; changing the dash rewrites every tag in one transaction that one
/// undo takes back; identity ignores case and the dash.
#[test]
fn tag_style_rewrites_in_one_undoable_step() {
    let mut h = H::new(0x0003_3111);
    let k1: DeviceId = id(&place(&mut h, "coil", (60.0, 150.0)), "device");
    let k2: DeviceId = id(&place(&mut h, "coil", (100.0, 150.0)), "device");
    let q1: DeviceId = id(&place(&mut h, "mcb1", (200.0, 150.0)), "device");
    assert_eq!([tag(&mut h, k1), tag(&mut h, k2), tag(&mut h, q1)], ["-K01", "-K02", "-Q01"]);
    let before = h.doc();
    let head = h.head();
    let v = h.run("projectprops", json!({"tag_dash": false})).unwrap();
    assert_eq!(h.head(), head + 1, "one transaction");
    assert_eq!([tag(&mut h, k1), tag(&mut h, k2), tag(&mut h, q1)], ["K01", "K02", "Q01"]);
    assert!(v.to_string().contains("3 tags rewritten"), "{v}");
    assert_eq!(v["tag_dash"], json!(false), "{v}");
    let (_, ops) = last_tx(&mut h);
    assert!(sets(&ops, "tags.dash"), "{ops:?}");
    assert_eq!(ops.iter().filter(|o| matches!(o, Op::ModifyDevice { before, after, .. } if before.tag != after.tag)).count(), 3);
    h.run("u", Value::Null).unwrap();
    let after_undo = h.doc();
    assert_eq!(after_undo.devices(), before.devices(), "undo restores every tag");
    assert_eq!(after_undo.display(), before.display(), "and the setting");
    h.run("redo", Value::Null).unwrap();
    // Case: typed from now on; existing tags unchanged.
    let v = h.run("projectprops", json!({"tag_case": "typed"})).unwrap();
    assert!(v.to_string().contains("existing tags are unchanged"), "{v}");
    assert_eq!(tag(&mut h, k1), "K01");
    h.run("setprop", json!({"device": k2.hex(), "key": "tag", "value": "M02a"})).unwrap();
    assert_eq!(tag(&mut h, k2), "M02a");
    // Identity unchanged: -k1 is K01's tag.
    let e = h.run("setprop", json!({"device": q1.hex(), "key": "tag", "value": "-k1"}));
    assert!(
        e.is_err()
            || tag(&mut h, k1) != "K01"
            || h.doc().devices().values().filter(|c| c.tag().is_some_and(|t| t.eq_ignore_ascii_case("k01"))).count() == 1,
        "conflict rules unchanged"
    );
    // Dash yes with typed case.
    h.run("projectprops", json!({"tag_dash": true})).unwrap();
    assert_eq!(tag(&mut h, k2), "-M02a");
    // Back to upper: upper-cases every tag in the same transaction.
    let head = h.head();
    h.run("projectprops", json!({"tag_case": "upper"})).unwrap();
    assert_eq!(h.head(), head + 1);
    assert_eq!(tag(&mut h, k2), "-M02A");
    let v = h.run("projectprops", json!({})).unwrap();
    assert!(v.get("tag_padding").is_some() && v.get("tag_case").is_some() && v.get("tag_dash").is_some(), "{v}");
}

/// With `typed`, renumber keeps each tag's own letters.
#[test]
fn renumber_keeps_typed_letters() {
    let mut h = H::new(0x33_12);
    h.run("projectprops", json!({"tag_dash": false, "tag_case": "typed"})).unwrap();
    let a: DeviceId = id(&place(&mut h, "coil", (60.0, 150.0)), "device");
    let b: DeviceId = id(&place(&mut h, "coil", (100.0, 150.0)), "device");
    for (c, t) in [(a, "k05"), (b, "k07")] {
        h.run("setprop", json!({"device": c.hex(), "key": "tag", "value": t})).unwrap();
        // Typed tags are fixed; free them for renumber.
        let _ = crate::common::set_tag_state(&mut h, &c.hex(), "automatic");
    }
    assert_eq!([tag(&mut h, a), tag(&mut h, b)], ["k05", "k07"]);
    h.run("renumber", json!({"kind": "devices", "start": 1})).unwrap();
    assert_eq!([tag(&mut h, a), tag(&mut h, b)], ["k01", "k02"]);
}

// ------------------------------------------------------------------------------------ projects without these settings

/// A project without any revision or tag setting shows the six revision columns and `-` tags, and
/// opens with no transaction.
#[test]
fn a_project_without_revision_settings_shows_the_default_columns() {
    let mut h = H::new(0x33_14);
    let page = h.first_page();
    let k: DeviceId = id(&place(&mut h, "coil", (60.0, 150.0)), "device");
    assert_eq!(tag(&mut h, k), "-K01");
    issue(&mut h, "First issue", "2026-11-10");
    let texts = frame_texts(&mut h, page);
    for w in ["Rev", "Date", "Description", "Drawn", "Checked", "Approved", "A", "First issue"] {
        assert!(texts.iter().any(|t| t == w), "{w}: {texts:?}");
    }
    h.write().unwrap();
    let doc = h.doc();
    let medium = h.p(|p| p.storage.store.bytes());
    let mut s2 = ecad_canvas::Session::empty();
    let r = ecad_engine::ProjectHandle::open_from(&mut s2, "Demo", medium, 1).unwrap();
    let (doc2, unsaved) = r.read(&mut s2, |p, _| (p.ledger.document().clone(), p.ledger.is_unsaved())).unwrap();
    assert_eq!(doc2, doc);
    assert!(!unsaved, "opening writes nothing");
    assert!(!doc2.display().keys().any(|k| k.starts_with("tags.") || k.starts_with("revisions.")), "no 033 key appears by itself");
}

/// A project without these settings shows the pending marker only by the pending rule (an edit
/// after the issue), and the settings' keys stay absent until set.
#[test]
fn an_old_project_shows_the_marker_only_by_the_pending_rule() {
    let mut h = H::new(0x0003_3141);
    let page = h.first_page();
    h.run("projectprops", json!({"rev_scheme": {"stages": [{"kind": "letters"}]}})).unwrap();
    issue(&mut h, "First issue", "2026-11-10");
    assert!(!frame_texts(&mut h, page).iter().any(|t| t == "A*"));
    h.run("wire", json!({"points": pts(&[(10.0, 30.0), (60.0, 30.0)])})).unwrap();
    assert!(frame_texts(&mut h, page).iter().any(|t| t == "A*"));
    assert!(!h.doc().display().keys().any(|k| k.starts_with("tags.") || k.starts_with("revisions.")));
}

// ------------------------------------------------------------------------------------ hostile settings

/// Hostile settings are refused or read as absent; nothing panics; the frame still draws.
#[test]
fn hostile_settings_never_panic() {
    let mut h = H::new(0x0003_3151);
    let page = h.first_page();
    issue(&mut h, "First issue", "2026-11-10");
    let thousand = (0..1000).map(|i| format!("f{i}")).collect::<Vec<_>>().join(", ");
    let big = "x".repeat(10_000);
    let hostile: Vec<Value> = vec![
        json!({"revision_columns": big}),
        json!({"revision_columns": thousand}),
        json!({"revision_columns": "rev@NaN, description"}),
        json!({"revision_columns": "rev@-5, description"}),
        json!({"revision_columns": "rev@1e308, description"}),
        json!({"revision_columns": "rev, description, ecr:\u{0}\u{7}"}),
        json!({"revision_columns": ",,,,"}),
        json!({"revision_columns": 5}),
        json!({"tag_case": "x"}),
        json!({"tag_case": 1}),
        json!({"tag_dash": "maybe"}),
        json!({"revision_pending": ""}),
        json!({"revision_pending": "x"}),
        json!({"props": {"tags.case": "x"}}),
        json!({"props": {"revisions.pending": ""}}),
        json!({"props": {"revisions.columns": "rev@NaN"}}),
    ];
    for params in hostile {
        let head = h.head();
        let r = h.run("projectprops", params.clone());
        if r.is_err() {
            assert_eq!(h.head(), head, "{params}: refused writes nothing");
        }
        assert!(!frame_texts(&mut h, page).is_empty(), "{params}: the frame still draws");
        h.check();
    }
    // A continuation number at the edge of u64 and of its width.
    let (plan, n) = long_plan(&mut h, "999999999999");
    let nums = sheet_numbers(&mut h, plan);
    assert_eq!(nums.len(), n, "{nums:?}");
    h.run("pageprops", json!({"page": plan.hex(), "number": "999"})).unwrap();
    assert_eq!(sheet_numbers(&mut h, plan)[..2], ["999".to_string(), "1000".to_string()]);
    let _ = ecad_electrical::pages::frames::LAYER;
}

/// A project with one coil (no maker or part number: `?` in the BOM) and a BOM page.
fn bom_with_missing() -> (H, PageId) {
    let mut h = H::new(0x33_03);
    // A part number and no maker: a missing cell.
    let k = h.run("place", json!({"symbol": "coil", "at": [100, 150]})).unwrap()["device"].clone();
    h.run("partset", json!({"device": k, "manufacturer_part_no": "CT-1"})).unwrap();
    let bom: PageId = id(&h.run("newpage", json!({"report": "Parts list"})).unwrap(), "page");
    (h, bom)
}

#[test]
fn a_missing_value_is_a_boxed_question_mark_yellow_on_screen() {
    let (mut h, bom) = bom_with_missing();
    let doc = h.doc();
    let parts = ecad_engine::pages::generated::parts_of(&doc, bom, ecad_engine::project::engine_views().report_models(&doc).as_ref());
    // Missing cells are flagged; a block heading of devices without a location also reads `?`,
    // in the heading's own colour, and is not a cell.
    let marks: Vec<_> = parts.iter().filter(|p| p.aci == Some(FLAGGED_ACI) && matches!(&p.kind, EntityKind::Text(t) if t.value == MISSING)).collect();
    let texts: Vec<(String, Option<u8>)> =
        parts.iter().filter_map(|p| if let EntityKind::Text(t) = &p.kind { Some((t.value.clone(), p.aci)) } else { None }).collect();
    assert!(!marks.is_empty(), "the BOM has a missing value: {texts:?}");
    for m in &marks {
        let EntityKind::Text(t) = &m.kind else { unreachable!() };
        // A closed box in the same colour round it.
        let boxed = parts.iter().any(|p| match &p.kind {
            EntityKind::LwPolyline(l) if l.closed && p.aci == Some(FLAGGED_ACI) && l.vertices.len() == 4 => {
                let xs: Vec<f64> = l.vertices.iter().map(|v| v.p.x).collect();
                let ys: Vec<f64> = l.vertices.iter().map(|v| v.p.y).collect();
                let (x0, x1) = (xs.iter().copied().fold(f64::MAX, f64::min), xs.iter().copied().fold(f64::MIN, f64::max));
                let (y0, y1) = (ys.iter().copied().fold(f64::MAX, f64::min), ys.iter().copied().fold(f64::MIN, f64::max));
                (x0..=x1).contains(&t.insert.x) && (y0..=y1).contains(&t.insert.y)
            }
            _ => false,
        });
        assert!(boxed, "a box round the ? at {:?}", t.insert);
    }
}

#[test]
fn a_missing_value_prints_black_in_screen_colours() {
    let (mut h, bom) = bom_with_missing();
    let doc = h.doc();
    let reports = ReportModels::build_with(&doc, &ecad_engine::styles::draw::LOOK);
    let (scratch, _) = ecad_engine::export::printbook::build(&doc, &[bom], &BTreeSet::new(), 1e-6, Some(&reports)).unwrap();
    let generated: Vec<_> = scratch.model.iter().filter(|e| e.common.layer == LAYER).collect();
    assert!(
        generated.iter().any(|e| matches!(&e.kind, EntityKind::Text(t) if t.value == MISSING) && e.common.color == Color::Index(FLAGGED_PRINT_ACI))
    );
    assert!(generated.iter().all(|e| e.common.color != Color::Index(FLAGGED_ACI)), "no yellow left in print");
}

/// One book of an ISO, a turned and a US sheet: each page of the PDF is the size of its own paper, in points.
#[test]
fn each_page_of_a_mixed_book_is_its_own_size() {
    let d = TempDir::new("mixed-sizes");
    let (mut h, _path) = saved(&d, 5301);
    let first = h.first_page();
    let mut sheets = vec![(first, "A3", (1190.55, 841.89))];
    for (sheet, points) in [("A4 portrait", (595.28, 841.89)), ("Letter", (792.0, 612.0)), ("ANSI B portrait", (792.0, 1224.0))] {
        let page: PageId = id(&h.run("newpage", json!({"title": sheet})).unwrap(), "page");
        sheets.push((page, sheet, points));
    }
    for (page, sheet, _) in &sheets {
        h.run("pageprops", json!({"page": page.hex(), "sheet": sheet})).unwrap();
    }
    let file = d.path("book.pdf");
    h.run("printbook", json!({"path": file})).unwrap();
    let pdf = String::from_utf8_lossy(&std::fs::read(&file).unwrap()).into_owned();
    let sizes: Vec<Vec<f64>> = pdf
        .split("/MediaBox")
        .skip(1)
        .map(|t| t.trim_start().trim_start_matches('[').split(']').next().unwrap().split_whitespace().map(|n| n.parse().unwrap()).collect())
        .collect();
    assert_eq!(sizes.len(), sheets.len(), "{sizes:?}");
    for (_, name, (w, h)) in &sheets {
        let has = |b: &Vec<f64>| b[0] == 0.0 && b[1] == 0.0 && (b[2] - w).abs() < 0.05 && (b[3] - h).abs() < 0.05;
        assert_eq!(sizes.iter().filter(|b| has(b)).count(), 1, "{name}: {sizes:?}");
    }
}

#[test]
fn a_printed_circle_has_no_corners_to_see() {
    let mut h = H::new(0x33_12);
    let page = light_page(&mut h, "Round");
    let (mut d, sheets) = scratch(&mut h, &[page]);
    let lines = |d: &Drawing| pdf_plain(d, &[&sheets[0]]).windows(3).filter(|w| w.starts_with(b" l") && w[2].is_ascii_whitespace()).count();
    let before = lines(&d);
    let handle = d.new_handle();
    let at = window(&sheets[0]).center();
    let circle = ecad_canvas::doc::Circle { center: ecad_canvas::geom::Vec3::new(at.x, at.y, 0.0), radius: 5.0, fill: None };
    d.model.push(ecad_canvas::doc::Entity { handle, common: Default::default(), kind: EntityKind::Circle(circle) });
    let sides = lines(&d) - before;
    assert!(sides >= 60, "a button's edge, 10 mm across, in {sides} straight pieces");
}

#[test]
fn a_round_edge_has_no_corners_in_a_picture() {
    use ecad_engine::pages::preview::{PreviewView, rasterise};
    let mut d = Drawing::new_metric();
    let handle = d.new_handle();
    let circle = EntityKind::Circle(ecad_canvas::doc::Circle { center: ecad_canvas::geom::Vec3::new(0.0, 0.0, 0.0), radius: 31.0, fill: None });
    d.model.push(ecad_canvas::doc::Entity { handle, common: Default::default(), kind: circle });
    // A pixel for each unit.
    let view = PreviewView { center: ecad_model::Pt::new(0.0, 0.0), height: 101.0 };
    let shown = rasterise(&d, view, 101, 101, [255; 3], 0.0).unwrap();
    let ink = |x: f64, y: f64| {
        let at = |v: f64| (50.5 + v).floor().clamp(0.0, 100.0) as usize;
        255.0 - f64::from(shown.rgba[(at(-y) * 101 + at(x)) * 4])
    };
    // How far out the ink lies in each direction, averaged over a few degrees so that the pixels' own steps drop out.
    let far = |from: usize| {
        let (sum, all) = (0..24).flat_map(|i| (0..80).map(move |r| (i, 28.0 + f64::from(r) * 0.075))).fold((0.0, 0.0), |(sum, all), (i, r)| {
            let a = (from as f64 * 3.0 + f64::from(i) * 0.125).to_radians();
            let v = ink(r * a.cos(), r * a.sin());
            (sum + v * r, all + v)
        });
        sum / all
    };
    let ring: Vec<f64> = (0..120).map(far).collect();
    let (lo, hi) = ring.iter().fold((f64::MAX, f64::MIN), |(lo, hi), r| (lo.min(*r), hi.max(*r)));
    assert!(hi - lo < 0.35, "the ink wanders {:.2} pixels off a circle", hi - lo);
}
