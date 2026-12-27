//! The drilling drawing of a door: every hole in it is placed from the chosen corner, sized and named, nothing is written over
//! anything else, and what the PDF prints at 1:1 is as long as the door is.

use std::collections::BTreeSet;
use std::rc::Rc;

use ecad_canvas::doc::{EntityKind, HAlign};
use ecad_electrical::panel::labels::apart;
use ecad_electrical::reports::kept::ReportModels;
use ecad_engine::export::{pdf, printbook};
use ecad_engine::panel::draw::{PanelObject, PanelPart, parts_on_page};
use ecad_engine::panel::views::Views;
use ecad_engine::styles::draw::{DrawStyles, text_width};
use ecad_model::objects::panel::{Face, FacePt};
use ecad_model::{Document, Pt};
use serde_json::json;

use super::forms::{Panel, panel};

/// A 240 × 180 door on its page at 1:1: two buttons in one row, a hole for a fan drawn by hand on the
/// inside, and a lamp nobody gave a hole.
fn door() -> Panel {
    let mut t = panel();
    t.h.run("enclosure", json!({"location": "+CP1", "size": "240x180x100", "plate": "200x140", "door": "240x180"})).unwrap();
    let k = t.k.clone();
    for (d, tag, cut_out, at) in [(k[0], "-S1", "22.5", [60.0, 40.0]), (k[1], "-S2", "22.5", [120.25, 40.0]), (k[2], "-H1", "", [30.0, 150.0])] {
        for (key, value) in [("tag", tag), ("mounting", "door"), ("cut_out", cut_out), ("size", "30x30x50")] {
            t.h.run("setprop", json!({"device": d.hex(), "key": key, "value": value})).unwrap();
        }
        t.h.run("placefootprint", json!({"device": d.hex(), "page": t.page.hex(), "face": "door-outside", "at": at})).unwrap();
    }
    t.h.run("cutout", json!({"location": "+CP1", "face": "door-inside", "at": [60, 110], "size": "92x46", "note": "Fan"})).unwrap();
    t.h.run("pageprops", json!({"page": t.page.hex(), "views": ["door-outside"], "holes_from": "bottom-left", "scale": "1:1"})).unwrap();
    t.h.check();
    t
}

fn parts(doc: &Document, t: &Panel) -> Vec<PanelPart> {
    parts_on_page(doc, t.page, &DrawStyles::new(doc, &ecad_model::palette::sheet::PAPER), &Views::default(), None)
}

fn texts(parts: &[PanelPart]) -> Vec<(&PanelPart, &ecad_canvas::doc::Text)> {
    let mut out = Vec::new();
    for p in parts {
        if let EntityKind::Text(t) = &p.kind {
            out.push((p, t));
        }
    }
    out
}

/// Each text of `parts` with the box it fills.
pub(super) fn boxes(doc: &Document, parts: &[PanelPart]) -> Vec<(String, (Pt, Pt))> {
    texts(parts)
        .into_iter()
        .map(|(p, x)| {
            let (w, h) = (text_width(doc, p.text.unwrap(), &x.value), x.height);
            let at = x.align_pt.unwrap();
            let from = match x.halign {
                HAlign::Right => -w,
                HAlign::Left => 0.0,
                _ => -w / 2.0,
            };
            let up = match x.valign {
                ecad_canvas::doc::VAlign::Top => -h,
                ecad_canvas::doc::VAlign::Bottom => 0.0,
                _ => -h / 2.0,
            };
            let (lo, hi) = if x.rotation == 0.0 { ((from, up), (from + w, up + h)) } else { ((up, from), (up + h, from + w)) };
            (x.value.clone(), (Pt::new(at.x + lo.0, at.y + lo.1), Pt::new(at.x + hi.0, at.y + hi.1)))
        })
        .collect()
}

/// The figures of the page's running dimensions along x or y: each with where its line meets the edge line.
pub(super) fn figures(parts: &[PanelPart], upright: bool) -> Vec<(f64, Pt)> {
    let face = texts(parts).into_iter().filter(|(p, _)| matches!(p.of, PanelObject::Face(..)));
    let figures = face.filter_map(|(_, t)| Some((t.value.parse::<f64>().ok()?, t))).filter(|(_, t)| (t.rotation != 0.0) == upright);
    figures.map(|(v, t)| (v, t.align_pt.map(|a| Pt::new(a.x, a.y)).unwrap_or_default())).collect()
}

#[test]
fn every_hole_of_a_door_has_its_place_its_size_and_its_name() {
    let mut t = door();
    let doc = t.h.doc();
    let parts = parts(&doc, &t);
    let across: Vec<f64> = figures(&parts, true).iter().map(|f| f.0).collect();
    // The fan's hole is drawn 60 from the left as seen from inside, so 180 from outside.
    assert_eq!(across, [0.0, 60.0, 120.25, 180.0, 240.0]);
    let up: Vec<f64> = figures(&parts, false).iter().map(|f| f.0).collect();
    assert_eq!(up, [0.0, 40.0, 110.0, 180.0], "holes in one row share a figure");
    let words: Vec<&str> = texts(&parts).iter().map(|(_, t)| t.value.as_str()).collect();
    for want in ["-S01", "-S02", "Fan", "\u{d8}22.5", "92 \u{d7} 46", "Hole centres in mm from the bottom left corner", "No hole given for -H01"] {
        assert!(words.contains(&want), "{want}: {words:?}");
    }
    // The holes alone: no device's box, and no dimension of the whole face beside the running ones.
    let holes: BTreeSet<_> = parts.iter().filter(|p| !matches!(p.of, PanelObject::Face(..))).map(|p| p.of).collect();
    assert_eq!(holes.len(), 3, "{holes:?}");

    // From the top right corner the same holes read the other way.
    t.h.run("pageprops", json!({"page": t.page.hex(), "holes_from": "top-right"})).unwrap();
    let doc = t.h.doc();
    let parts = self::parts(&doc, &t);
    let across: Vec<f64> = figures(&parts, true).iter().map(|f| f.0).collect();
    assert_eq!(across, [0.0, 60.0, 119.75, 180.0, 240.0]);
    let up: Vec<f64> = figures(&parts, false).iter().map(|f| f.0).collect();
    assert_eq!(up, [0.0, 70.0, 140.0, 180.0]);

    // Cleared, the page is the layout again.
    t.h.run("pageprops", json!({"page": t.page.hex(), "holes_from": null})).unwrap();
    let doc = t.h.doc();
    assert!(figures(&self::parts(&doc, &t), true).len() < 5);
}

#[test]
fn nothing_on_a_crowded_drilling_drawing_is_written_over_anything_else() {
    let mut t = door();
    t.h.run("enclosure", json!({"location": "+CP1", "size": "600x600x200", "plate": "500x500", "door": "600x600"})).unwrap();
    // Rows of small holes 9 mm apart, 1.8 mm on the paper: less than a figure is high.
    for i in 0..12 {
        let (x, y) = (200.0 + 9.0 * f64::from(i), 300.0 + f64::from(i % 3) * 9.0);
        t.h.run("cutout", json!({"location": "+CP1", "face": "door-outside", "at": [x, y], "size": "5"})).unwrap();
    }
    let v = t.h.run("pageprops", json!({"page": t.page.hex(), "scale": "1:5"})).unwrap();
    assert_eq!(v["scale"], json!("1:5"));
    let doc = t.h.doc();
    let parts = parts(&doc, &t);
    let boxes = boxes(&doc, &parts);
    for (i, (a, one)) in boxes.iter().enumerate() {
        for (b, other) in boxes.iter().skip(i + 1) {
            assert!(apart(*one, *other), "{a} at {one:?} and {b} at {other:?}");
        }
    }
    assert_eq!(boxes.iter().filter(|(v, _)| v.contains("\u{d8}5")).count(), 12, "each hole has its size");
}

/// Every straight line of a PDF with plain content streams, in millimetres of the paper it is printed on, and that paper's size.
fn printed(pdf: &[u8]) -> (Vec<((f64, f64), (f64, f64))>, (f64, f64)) {
    const POINT: f64 = 25.4 / 72.0;
    let text = String::from_utf8_lossy(pdf);
    let words: Vec<&str> = text.split(|c: char| c.is_ascii_whitespace() || c == '[' || c == ']').filter(|w| !w.is_empty()).collect();
    let number = |i: usize| words.get(i).and_then(|w| w.parse::<f64>().ok());
    let media = words.iter().position(|w| w.ends_with("/MediaBox")).expect("a page has its size");
    let paper = (number(media + 3).unwrap() * POINT, number(media + 4).unwrap() * POINT);
    // The matrices in force: `cm` puts one before the last.
    let (mut now, mut kept) = ([1.0, 0.0, 0.0, 1.0, 0.0, 0.0], Vec::new());
    let mut pen = (0.0, 0.0);
    let mut lines = Vec::new();
    for (i, w) in words.iter().enumerate() {
        let on = |m: [f64; 6], x: f64, y: f64| ((m[0] * x + m[2] * y + m[4]) * POINT, (m[1] * x + m[3] * y + m[5]) * POINT);
        match *w {
            "q" => kept.push(now),
            "Q" => now = kept.pop().unwrap_or(now),
            "cm" if i >= 6 => {
                let a: Vec<f64> = (i - 6..i).filter_map(number).collect();
                if let [a, b, c, d, e, f] = a[..] {
                    let m = now;
                    now = [
                        a * m[0] + b * m[2],
                        a * m[1] + b * m[3],
                        c * m[0] + d * m[2],
                        c * m[1] + d * m[3],
                        e * m[0] + f * m[2] + m[4],
                        e * m[1] + f * m[3] + m[5],
                    ];
                }
            }
            "m" | "l" if i >= 2 => {
                let (Some(x), Some(y)) = (number(i - 2), number(i - 1)) else { continue };
                let p = on(now, x, y);
                if *w == "l" {
                    lines.push((pen, p));
                }
                pen = p;
            }
            _ => {}
        }
    }
    (lines, paper)
}

/// The straight lines of `page` as the PDF prints it, and the paper's size, in millimetres.
pub(super) fn page_printed(t: &mut Panel, page: ecad_model::PageId) -> (Vec<((f64, f64), (f64, f64))>, (f64, f64)) {
    let doc = t.h.doc();
    let tol = t.h.p(|p| p.tolerance);
    let reports = ReportModels::build_with(&doc, &ecad_engine::styles::draw::LOOK);
    let (d, sheets) = printbook::build(&doc, &[page], &BTreeSet::new(), tol, Some(&reports)).unwrap();
    let drawn = Rc::new(pdf::Drawn::new(d, sheets.clone()));
    let look = pdf::Look { mono: true, lineweights: true, grey_pictures: false, compress: false };
    let pdf = pdf::write(&sheets, look, &mut |_, _| Ok(Rc::clone(&drawn))).unwrap();
    printed(&pdf)
}

#[test]
fn a_door_printed_at_true_size_measures_as_it_is() {
    let mut t = door();
    let page = t.page;
    let (lines, paper) = page_printed(&mut t, page);
    let close = |a: f64, b: f64| (a - b).abs() < 0.05;
    assert!(close(paper.0, 420.0) && close(paper.1, 297.0), "an A3 sheet: {paper:?}");
    let corner = t.layout().to_page(Face::DoorOutside, FacePt::new(0.0, 0.0)).unwrap();
    let has = |x: f64, y: f64, w: f64, h: f64| {
        let (a, b) = ((corner.x + x, corner.y + y), (corner.x + x + w, corner.y + y + h));
        let at = |p: (f64, f64), q: (f64, f64)| close(p.0, q.0) && close(p.1, q.1);
        lines.iter().any(|(p, q)| (at(*p, a) && at(*q, b)) || (at(*p, b) && at(*q, a)))
    };
    assert!(has(0.0, 0.0, 240.0, 0.0), "the door's foot is 240 mm long on the paper");
    assert!(has(240.0, 0.0, 0.0, 180.0), "and its side 180 mm");
    assert!(has(180.0 - 46.0, 110.0 - 23.0, 92.0, 0.0), "the fan's hole is 92 mm wide, 134 mm from the left and 87 mm up");
}
