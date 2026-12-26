//! Texts on the demo's drawn pages at the printed sizes: no shown text (a tag, a point label, a reference, a wire
//! label) covers another, no wire label lies on a cable slash (where its core numbers are), and none reaches into
//! the title block band at the bottom of the sheet.

use ecad_app::shell::app::App;
use serde_json::json;

type Box2 = (ecad_model::Pt, ecad_model::Pt);

/// Boxes that share more than a hairline (printed letters that touch are not covered).
fn overlap(a: &Box2, b: &Box2) -> bool {
    let w = a.1.x.min(b.1.x) - a.0.x.max(b.0.x);
    let h = a.1.y.min(b.1.y) - a.0.y.max(b.0.y);
    w > 0.1 && h > 0.1
}

#[test]
fn no_text_covers_another_or_the_title_block() {
    let tmp = tempfile::Builder::new().prefix("ecad-text-overlaps-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let path = crate::checks::ui::demo_file(&dir);
    let mut t = App::new(None).unwrap();
    t.close_project();
    t.open_project(&path).unwrap();
    // The watermark lies under the whole page on purpose.
    t.cad.run("setdefault", json!({"key": "print.draft", "level": "project", "value": "no"})).unwrap();
    let p = t.project().unwrap().clone();
    let pages: Vec<ecad_model::PageId> = p
        .read(&mut t.cad.session, |p, _| {
            let doc = p.ledger.document();
            doc.page_order().iter().copied().filter(|pg| ecad_electrical::pages::generated::kind_of(doc, *pg).is_none()).collect()
        })
        .unwrap();
    let mut found = Vec::new();
    for (n, page) in pages.into_iter().enumerate() {
        t.cad.run("openpage", json!({"page": page.hex()})).unwrap();
        let (texts, band, slashes, wire_labels) = p
            .read(&mut t.cad.session, |p, pg| {
                let doc = p.ledger.document();
                let slashes: Vec<Box2> = doc
                    .representations_on(page)
                    .filter(|(_, r)| matches!(r.subject, ecad_model::Subject::Cable(_)))
                    .flat_map(|(_, r)| r.items.iter())
                    .filter_map(|i| match doc.items().get(i).map(|x| &x.kind) {
                        Some(ecad_model::ItemKind::Primitive(ecad_model::Primitive::Line { a, b })) => Some((*a, *b)),
                        _ => None,
                    })
                    .collect();
                let draws = ecad_electrical::styles::wire::WireDraws::new(doc);
                let wire_labels: Vec<(String, Box2)> = ecad_electrical::wires::labels::labels_measured(
                    doc,
                    &ecad_electrical::wires::routes::LineWires::new(doc),
                    page,
                    &Default::default(),
                    &ecad_engine::styles::draw::LOOK,
                    &draws,
                )
                .iter()
                .map(|l| (l.text.clone(), ecad_electrical::wires::labels::label_box(l)))
                .collect();
                let texts = ecad_electrical::devices::text_place::shown_text_boxes(doc, page, &ecad_engine::styles::draw::LOOK);
                // The title block band: up to the top of the frame's lowest texts (its captions and values).
                let d = pg.drawing_of(p, page).unwrap();
                let frame: Vec<(f64, f64)> = pg
                    .frame_entities_of(p, page)
                    .iter()
                    .filter(|e| matches!(e.kind, ecad_canvas::doc::EntityKind::Text(_)))
                    .map(|e| {
                        let b = ecad_canvas::doc::entity_bounds(&d, e, 0);
                        (b.min.y, b.max.y)
                    })
                    .collect();
                let low = frame.iter().map(|b| b.0).fold(f64::MAX, f64::min);
                let band = frame.iter().filter(|b| b.0 < low + 60.0).map(|b| b.1).fold(f64::MIN, f64::max);
                (texts, band, slashes, wire_labels)
            })
            .unwrap();
        // A wire label on a cable slash: any of 20 points along the slash inside its box.
        for (w, wb) in &wire_labels {
            for (sa, sb) in &slashes {
                let on = (0..=20).map(|k| f64::from(k) / 20.0).any(|f| {
                    let (x, y) = (sa.x + (sb.x - sa.x) * f, sa.y + (sb.y - sa.y) * f);
                    x > wb.0.x && x < wb.1.x && y > wb.0.y && y < wb.1.y
                });
                if on {
                    found.push(format!("page {}: wire label {w:?} lies on a cable slash", n + 1));
                }
            }
        }
        for (i, (a, ab)) in texts.iter().enumerate() {
            if ab.0.y < band {
                found.push(format!("page {}: {a:?} reaches into the title block ({:.1} < {band:.1})", n + 1, ab.0.y));
            }
            for (b, bb) in texts.iter().skip(i + 1) {
                if overlap(ab, bb) {
                    found.push(format!("page {}: {a:?} {ab:?} covers {b:?} {bb:?}", n + 1));
                }
            }
        }
    }
    drop(t);
    let _ = std::fs::remove_dir_all(dir);
    assert!(found.is_empty(), "{} overlaps:\n{}", found.len(), found.join("\n"));
}
