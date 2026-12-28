//! What stands beside the views of a page: each note with its own view, whatever others the page shows, and the overall height in the
//! drawing area. The tests check where things lie to each other, never the layout's numbers.

use ecad_canvas::doc::{EntityKind, HAlign, VAlign};
use ecad_electrical::panel::geometry::item_rect;
use ecad_electrical::panel::{footprint_area, footprints};
use ecad_engine::panel::draw::{PanelObject, PanelPart, parts_on_page};
use ecad_engine::panel::views::Views;
use ecad_engine::styles::draw::DrawStyles;
use ecad_model::objects::panel::{Face, FacePt, PanelItemKind};
use ecad_model::{PanelItemId, Pt, Word};
use serde_json::{Value, json};

use super::forms::{Panel, panel};
use crate::common::id;

type Box2 = (Pt, Pt);

fn set(t: &mut Panel, params: Value) {
    let mut p = json!({"page": t.page.hex()});
    p.as_object_mut().unwrap().extend(params.as_object().unwrap().clone());
    t.h.run("pageprops", p).unwrap();
    t.h.check();
}

fn drawn(t: &mut Panel) -> Vec<PanelPart> {
    let doc = t.h.doc();
    parts_on_page(&doc, t.page, &DrawStyles::new(&doc, &ecad_model::palette::sheet::PAPER), &Views::default(), None)
}

/// A panel 600 × 600 with a screen and a row of lamps on the door, the holes of the screen's screws, a fan and a gland plate, each with a note.
fn noted() -> (Panel, Vec<PanelItemId>) {
    let mut t = panel();
    let page = t.page.hex();
    t.h.run("enclosure", json!({"location": "+CP1", "size": "600x600x210", "plate": "530x530", "door": "600x600"})).unwrap();
    for (d, size, at) in [(t.k[0], "200x150x8", [300, 430]), (t.k[1], "60x60x60", [97, 120]), (t.k[2], "60x60x60", [233, 120])] {
        t.h.run("setprop", json!({"device": d.hex(), "key": "size", "value": size})).unwrap();
        t.h.run("placefootprint", json!({"device": d.hex(), "page": page, "face": "door-outside", "at": at})).unwrap();
    }
    let mut items: Vec<PanelItemId> = Vec::new();
    let mut hole = |face: Face, at: [i32; 2], size: &str, note: &str| {
        let v = t.h.run("cutout", json!({"location": "+CP1", "face": face.word(), "at": at, "size": size, "note": note})).unwrap();
        items.push(id(&v, "item"));
    };
    for at in [[195, 510], [405, 510], [195, 350], [405, 350]] {
        hole(Face::DoorOutside, at, "5.5", "M5");
    }
    hole(Face::DoorOutside, [480, 110], "120x120", "Fan with filter");
    hole(Face::DoorOutside, [560, 300], "22.5", "Key switch, wired by the builder of the machine");
    hole(Face::Plate, [100, 100], "100x60", "Opening for the cables to the drive under the plate");
    hole(Face::BottomOutside, [300, 105], "200x100", "Gland plate");
    hole(Face::RightOutside, [100, 300], "60x60", "Socket");
    hole(Face::LeftInside, [100, 300], "60x60", "Lamp");
    let v = t.h.run("trunking", json!({"location": "+CP1", "face": "plate", "from": [20, 300], "length": 490, "size": "40x60"})).unwrap();
    items.push(id(&v, "item"));
    t.h.run("panelnote", json!({"item": items.last().unwrap().hex(), "note": "All trunking slotted"})).unwrap();
    t.h.check();
    (t, items)
}

/// The box of a text, a character counted as 0.62 of its height.
fn text_box(p: &PanelPart) -> Option<Box2> {
    let EntityKind::Text(t) = &p.kind else { return None };
    let (w, h) = (t.value.chars().count() as f64 * t.height * 0.62, t.height);
    let at = t.align_pt.unwrap_or(t.insert);
    let x = match t.halign {
        HAlign::Center | HAlign::Middle => -w / 2.0,
        HAlign::Right => -w,
        _ => 0.0,
    };
    let y = match t.valign {
        VAlign::Top => -h,
        VAlign::Middle => -h / 2.0,
        _ => 0.0,
    };
    let b = if t.rotation == 0.0 { (x, y, x + w, y + h) } else { (-(y + h), x, -y, x + w) };
    Some((Pt::new(at.x + b.0, at.y + b.1), Pt::new(at.x + b.2, at.y + b.3)))
}

fn overlap(a: Box2, b: Box2) -> bool {
    let e = 1e-6;
    a.0.x + e < b.1.x && b.0.x + e < a.1.x && a.0.y + e < b.1.y && b.0.y + e < a.1.y
}

fn runs_through(a: Pt, b: Pt, r: Box2) -> bool {
    (0..=400).map(|i| f64::from(i) / 400.0).any(|t| {
        let (x, y) = (a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
        x > r.0.x + 1e-6 && x < r.1.x - 1e-6 && y > r.0.y + 1e-6 && y < r.1.y - 1e-6
    })
}

/// Whatever is ticked, each note of a view shown is written once, over nothing, or named as one with no room, and its leader keeps to its own view.
#[test]
fn a_note_keeps_to_its_own_view() {
    let (mut t, items) = noted();
    let six = ["left-inside", "plate", "door-inside", "door-outside", "right-outside", "bottom-outside"];
    let every: Vec<&str> = Face::ALL.iter().map(|f| f.word()).collect();
    let two = &["plate", "door-outside"][..];
    for views in [two, &["plate"], &["door-outside"], &["plate", "door-outside", "right-outside"], &["door-inside", "door-outside"], &six, &every] {
        set(&mut t, json!({"views": views}));
        let (doc, l) = (t.h.doc(), t.layout());
        let enc = doc.enclosures().values().next().unwrap();
        let e = *doc.enclosures().keys().next().unwrap();
        let parts = drawn(&mut t);
        let faces: Vec<(Face, Box2)> = l.faces().map(|f| (f, l.shown_box(enc, f).unwrap())).collect();
        let mut solid: Vec<Box2> = footprints(&doc, e).iter().filter_map(|f| l.box_on_page(f.place.face, &footprint_area(&doc, f))).collect();
        solid.extend(
            doc.panel_items()
                .values()
                .filter(|i| matches!(i.kind, PanelItemKind::CutOut { .. }))
                .filter_map(|i| l.box_on_page(i.face, &item_rect(&i.kind)?)),
        );
        let texts: Vec<(usize, Box2)> = parts.iter().enumerate().filter_map(|(i, p)| Some((i, text_box(p)?))).collect();
        let mut no_room = 0;
        for item in &items {
            let it = &doc.panel_items()[item];
            let Some((_, own)) = faces.iter().find(|(f, _)| *f == it.face) else { continue };
            let words = it.note.as_ref().unwrap().as_str();
            let of: Vec<(usize, &PanelPart)> = parts.iter().enumerate().filter(|(_, p)| p.of == PanelObject::Item(*item)).collect();
            let said = |p: &PanelPart| match &p.kind {
                EntityKind::Text(x) if words.contains(&x.value) => Some(x.value.clone()),
                _ => None,
            };
            let lines: Vec<String> = of.iter().filter_map(|(_, p)| said(p)).collect();
            if lines.is_empty() {
                no_room += 1;
                continue;
            }
            assert_eq!(lines.join(" "), words, "{views:?}: written once");
            for (i, p) in of.iter().filter(|(_, p)| said(p).is_some()) {
                let b = text_box(p).unwrap();
                assert!(b.0.x >= l.paper(l.area.0) && b.1.x <= l.paper(l.area.2) && b.0.y >= l.paper(l.area.1), "{views:?}: {words} on the sheet");
                assert!(faces.iter().all(|(f, v)| *f == it.face || !overlap(b, *v)), "{views:?}: {words} stands in another view");
                assert!(solid.iter().all(|s| !overlap(b, *s)), "{views:?}: {words} stands on a device or a hole");
                let over = texts.iter().find(|(j, o)| j != i && overlap(b, *o));
                assert!(over.is_none(), "{views:?}: {words} stands on {:?}", over.map(|o| &parts[o.0].kind));
            }
            // The lines of the item in its own view: a hole is drawn on its other side too.
            let near = |p: Pt| p.x > own.0.x - 1e-6 && p.x < own.1.x + 1e-6 && p.y > own.0.y - 1e-6 && p.y < own.1.y + 1e-6;
            for (_, p) in &of {
                let EntityKind::Line(x) = &p.kind else { continue };
                let (a, b) = (Pt::new(x.a.x, x.a.y), Pt::new(x.b.x, x.b.y));
                if near(a) || near(b) {
                    let other = faces.iter().find(|(f, v)| *f != it.face && runs_through(a, b, *v));
                    assert!(other.is_none(), "{views:?}: the leader of {words} crosses {other:?}");
                    let figure = texts.iter().find(|(i, o)| parts[*i].of == PanelObject::Face(e, it.face) && runs_through(a, b, *o));
                    assert!(figure.is_none(), "{views:?}: the leader of {words} runs through a dimension's figures or a caption");
                }
            }
        }
        // Only a page crowded with every view leaves one out, and Checks names each it does.
        assert!(no_room == 0 || views.len() == every.len(), "{views:?}: {no_room} notes have no room");
        let found = t.h.run("checks", json!({})).unwrap();
        let named = found["checks"].as_array().unwrap().iter().filter(|r| r["kind"] == "panel-note-not-shown").count();
        assert_eq!(named, no_room, "{views:?}: {found}");
    }
}

/// A page of one view is drawn in its drawing area at every scale that is said to fit, the overall height too.
#[test]
fn the_overall_height_of_one_view_stays_on_the_sheet() {
    let mut t = panel();
    let mut drawn_at = 0;
    for (width, face) in
        [600, 700, 735, 740, 750, 760, 780].into_iter().flat_map(|w| [(w, Face::DoorOutside), (w, Face::DoorInside), (w, Face::BackOutside)])
    {
        t.h.run("enclosure", json!({"location": "+CP1", "size": format!("{width}x300x210"), "door": format!("{width}x300")})).unwrap();
        // A width too large for the sheet at 1:2 is refused.
        if t.h.run("pageprops", json!({"page": t.page.hex(), "views": [face.word()], "scale": "1:2"})).is_err() {
            continue;
        }
        drawn_at += 1;
        let l = t.layout();
        let edge = (l.paper(l.area.0), l.paper(l.area.2));
        let at = l.to_page(face, FacePt::new(0.0, 0.0)).unwrap();
        let mut heights = 0;
        for b in drawn(&mut t).iter().filter(|p| matches!(&p.kind, EntityKind::Text(x) if x.value == "300")).filter_map(text_box) {
            heights += 1;
            assert!(b.0.x >= edge.0 && b.1.x <= edge.1, "{width} {face:?}: the height is written at {b:?}, the sheet is {edge:?}");
            assert!(b.1.x < at.x, "where room is kept for it");
        }
        assert_eq!(heights, 1, "{width} {face:?}");
    }
    assert!(drawn_at > 3, "a page that is nearly full is among them");
}
