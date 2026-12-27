//! The sides of an enclosure on its page: ticked by `pageprops`, a second page of further ones, everything placed on any of them by a
//! click and by the command's `face`, and a hole seen from both sides.

use ecad_canvas::doc::EntityKind;
use ecad_electrical::panel::footprint_of;
use ecad_engine::panel::draw::{PanelObject, PanelPart, parts_on_page};
use ecad_engine::panel::views::Views;
use ecad_engine::styles::draw::DrawStyles;
use ecad_model::objects::panel::{CutOutShape, Face, FacePt, PanelItemKind, PanelView, Scale, Shows, View};
use ecad_model::{PageId, PageKind, PanelItemId, Word};
use serde_json::{Value, json};

use super::forms::{Panel, panel};
use crate::common::id;

const RIGHT: Face = Face::RightOutside;

fn set(t: &mut Panel, params: Value) -> Result<Value, String> {
    let mut p = json!({"page": t.page.hex()});
    p.as_object_mut().unwrap().extend(params.as_object().unwrap().clone());
    let r = t.h.run("pageprops", p);
    t.h.check();
    r
}

fn kind(t: &mut Panel, page: PageId) -> (Scale, PanelView) {
    match t.h.doc().pages()[&page].kind {
        PageKind::PanelLayout { scale, view, .. } => (scale, view),
        _ => panic!("not a panel page"),
    }
}

fn faces(v: &PanelView) -> Vec<Face> {
    v.views().unwrap().iter().filter_map(View::face).collect()
}

/// The page with the right side beside the plate and the door.
fn with_right_side() -> Panel {
    let mut t = panel();
    set(&mut t, json!({"show": ["right-outside"]})).unwrap();
    t
}

fn drawn(t: &mut Panel) -> Vec<PanelPart> {
    let doc = t.h.doc();
    parts_on_page(&doc, t.page, &DrawStyles::new(&doc, &ecad_model::palette::sheet::PAPER), &Views::default(), None)
}

#[test]
fn a_page_shows_the_views_ticked_for_it_and_steps_to_a_scale_at_which_they_fit() {
    let mut t = panel();
    let (page, before) = (t.page, t.log_len());
    let (scale, view) = kind(&mut t, page);
    assert_eq!(faces(&view), [Face::Plate, Face::DoorOutside], "a new page");
    let every: Vec<&str> = Face::ALL.iter().map(|f| f.word()).collect();
    let v = set(&mut t, json!({"views": every})).unwrap();
    let (now, view) = kind(&mut t, page);
    assert_eq!(view.views().unwrap().len(), Face::ALL.len());
    assert!(now.n() > scale.n(), "{scale:?} to {now:?}");
    assert_eq!(v["scale"], json!(now.word()), "the reply says the scale: {v}");
    let said = t.h.s.log.iter().rev().take(4).cloned().collect::<Vec<_>>().join("\n");
    assert!(said.contains(&format!("The page is now at {}", now.word())), "{said}");
    assert_eq!(t.log_len(), before + 1, "one step");
    // Views taken off leave the scale as it is, and an order typed is not an order on the page.
    set(&mut t, json!({"views": ["right-outside", "plate"]})).unwrap();
    let (after, view) = kind(&mut t, page);
    assert_eq!((after, faces(&view)), (now, vec![Face::Plate, RIGHT]));
    assert!(matches!(view.shows, Shows::Whole { overview: true, .. }), "still the overview");
}

#[test]
fn views_no_page_can_show_are_refused_and_change_nothing() {
    let mut t = panel();
    let before = t.h.doc();
    for (params, says) in [
        (json!({"views": []}), "at least one view"),
        (json!({"hide": ["plate", "door-outside"]}), "at least one view"),
        (json!({"show": ["door"]}), "door"),
        (json!({"views": Face::ALL.iter().map(|f| f.word()).collect::<Vec<_>>(), "scale": "1:1"}), "1:1"),
    ] {
        let e = set(&mut t, params.clone()).unwrap_err();
        assert!(e.contains(says), "{params}: {e}");
    }
    assert_eq!(t.h.doc(), before);
    t.h.run("enclosure", json!({"location": "+CP1", "door": "none"})).unwrap();
    let e = set(&mut t, json!({"show": ["door-inside"]})).unwrap_err();
    assert!(e.contains("no door"), "{e}");
}

#[test]
fn a_new_page_with_these_views_leaves_the_overview_as_it_is() {
    let mut t = panel();
    let (first, before) = (t.page, t.h.doc());
    let v = t.h.run("newpage", json!({"location": "+CP1", "views": ["right-outside", "left-outside"]})).unwrap();
    let second: PageId = id(&v, "page");
    t.h.check();
    assert_ne!(first, second);
    let (_, view) = kind(&mut t, second);
    assert_eq!(faces(&view), [Face::LeftOutside, RIGHT]);
    assert!(matches!(view.shows, Shows::Whole { overview: false, .. }));
    assert_eq!(t.h.doc().pages()[&first], before.pages()[&first]);
}

#[test]
fn everything_goes_on_a_wall_by_a_click() {
    let mut t = with_right_side();
    let doc = t.h.doc();
    let size = doc.enclosures().values().next().unwrap().face(RIGHT).unwrap();
    let high = size.height.0;

    t.start("rail");
    assert!(t.prompt().contains("on any view"), "{}", t.prompt());
    t.click(RIGHT, 20.0, high - 100.0);
    t.click(RIGHT, 180.0, high - 100.0);
    t.start("trunking");
    t.click(RIGHT, 20.0, high - 250.0);
    t.click(RIGHT, 180.0, high - 250.0);
    t.start("cutout");
    t.typed("ROund");
    t.typed("22.5");
    t.click(RIGHT, 60.0, 80.0);
    t.h.s.input(ecad_canvas::Input::Cancel).unwrap();
    let on: Vec<_> = t.items().into_iter().map(|(_, k, f)| (std::mem::discriminant(&k), f)).collect();
    assert_eq!(on.len(), 3, "{:?}", t.items());
    assert!(on.iter().all(|(_, f)| *f == RIGHT), "{:?}", t.items());
    let hole: PanelItemId = t.items().iter().find(|(_, k, _)| matches!(k, PanelItemKind::CutOut { .. })).unwrap().0;

    t.start("dimension");
    t.click(RIGHT, 0.5, 0.5);
    t.click(RIGHT, 60.0, 80.0);
    t.click(RIGHT, 30.0, -20.0);
    t.h.s.input(ecad_canvas::Input::Cancel).unwrap();
    assert!(t.items().iter().any(|(_, k, f)| matches!(k, PanelItemKind::Dimension { .. }) && *f == RIGHT), "{:?}", t.items());

    t.h.run("panelnote", json!({"item": hole.hex(), "note": "Socket for the drive"})).unwrap();
    t.h.check();
    let parts = drawn(&mut t);
    assert!(parts.iter().any(|p| matches!(&p.kind, EntityKind::Text(x) if x.value.contains("Socket for the drive"))), "the note is drawn");
}

/// A side is named by its own word where points are typed, and the prompt says which one they are on.
#[test]
fn a_typed_point_is_on_the_side_named_last() {
    let mut t = with_right_side();
    t.start("cutout");
    t.typed("ROund");
    t.typed("22.5");
    assert!(t.prompt().ends_with("<plate>") || t.prompt().contains("<plate>"), "{}", t.prompt());
    t.typed("right-outside");
    assert!(t.prompt().contains("<right side (outside)>"), "{}", t.prompt());
    t.typed("60,80");
    let it = t.items();
    let (_, kind, face) = &it[0];
    assert_eq!(*face, RIGHT);
    assert!(matches!(kind, PanelItemKind::CutOut { at, .. } if *at == FacePt::new(60.0, 80.0)), "{kind:?}");
}

#[test]
fn everything_goes_on_a_side_the_command_names() {
    let mut t = with_right_side();
    let (page, d) = (t.page.hex(), t.k[0]);
    for (cmd, params) in [
        ("rail", json!({"location": "+CP1", "face": "right-outside", "from": [20, 300], "length": 150})),
        ("trunking", json!({"location": "+CP1", "face": "left-inside", "from": [20, 300], "length": 150, "size": "40x60"})),
        ("cutout", json!({"location": "+CP1", "face": "bottom-outside", "at": [100, 100], "size": "200x80"})),
        ("placefootprint", json!({"device": d.hex(), "page": page, "face": "right-outside", "at": [100, 150]})),
    ] {
        t.h.run(cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"));
        t.h.check();
    }
    let mut on: Vec<Face> = t.items().iter().map(|(_, _, f)| *f).collect();
    on.sort();
    let mut want = vec![RIGHT, Face::LeftInside, Face::BottomOutside];
    want.sort();
    assert_eq!(on, want);
    assert_eq!(footprint_of(&t.h.doc(), d).unwrap().place.face, RIGHT);
    // Moved on to the door by a click on its view, and back by the command.
    t.start("panelmove");
    t.click(RIGHT, 100.0, 150.0);
    t.click(RIGHT, 100.0, 150.0);
    t.click(Face::DoorOutside, 200.0, 300.0);
    assert_eq!(footprint_of(&t.h.doc(), d).unwrap().place.face, Face::DoorOutside);
    t.h.run("panelmove", json!({"device": d.hex(), "by": [0, 0], "face": "door-inside"})).unwrap();
    assert_eq!(footprint_of(&t.h.doc(), d).unwrap().place.face, Face::DoorInside);
}

/// The middles of the circles `of` draws, drawing units.
fn circles(parts: &[PanelPart], of: PanelObject) -> Vec<(f64, f64)> {
    parts
        .iter()
        .filter(|p| p.of == of)
        .filter_map(|p| match &p.kind {
            EntityKind::Circle(c) => Some((c.center.x, c.center.y)),
            _ => None,
        })
        .collect()
}

/// A hole is stored once. On the other side it is drawn as far from the right as it is from the left here, with the tag of the device in
/// it, and it follows when the device moves.
#[test]
fn a_hole_is_drawn_mirrored_on_the_other_side() {
    let mut t = panel();
    set(&mut t, json!({"views": ["door-outside", "door-inside"]})).unwrap();
    let d = t.k[0];
    for (key, value) in [("mounting", "door"), ("cut_out", "22.5"), ("size", "30x30x50"), ("tag", "-S07")] {
        t.h.run("setprop", json!({"device": d.hex(), "key": key, "value": value})).unwrap();
    }
    let page = t.page.hex();
    let v = t.h.run("cutout", json!({"location": "+CP1", "face": "door-inside", "at": [400, 500], "size": "50"})).unwrap();
    let hole: PanelItemId = id(&v, "item");
    t.h.run("placefootprint", json!({"device": d.hex(), "page": page, "face": "door-outside", "at": [100, 300]})).unwrap();
    t.h.check();
    let wide = t.h.doc().enclosures().values().next().unwrap().face(Face::DoorOutside).unwrap().width.0;

    for x in [100.0, 150.0] {
        let rep = footprint_of(&t.h.doc(), d).unwrap().rep;
        let l = t.layout();
        let parts = drawn(&mut t);
        let has = |of, face, at: FacePt| {
            let p = l.to_page(face, at).unwrap();
            circles(&parts, of).iter().any(|c| (c.0 - p.x).abs() < 1e-6 && (c.1 - p.y).abs() < 1e-6)
        };
        assert!(has(PanelObject::Footprint(rep), Face::DoorInside, FacePt::new(wide - x, 300.0)), "its hole from inside, at {x}");
        assert!(has(PanelObject::Item(hole), Face::DoorInside, FacePt::new(400.0, 500.0)), "the cut-out where it was drawn");
        assert!(has(PanelObject::Item(hole), Face::DoorOutside, FacePt::new(wide - 400.0, 500.0)), "and from outside");
        let tags: Vec<f64> = parts
            .iter()
            .filter_map(|p| match &p.kind {
                EntityKind::Text(x) if x.value == "-S07" => Some(x.insert.x),
                _ => None,
            })
            .collect();
        assert_eq!(tags.len(), 2, "its tag on both sides");
        t.h.run("panelmove", json!({"device": d.hex(), "by": [50, 0]})).unwrap();
        t.h.check();
    }
    assert_eq!(t.items().len(), 1, "one hole is one record");
    assert!(matches!(t.items()[0].1, PanelItemKind::CutOut { shape: CutOutShape::Round { .. }, .. }));
}

/// The row of a side no page shows can be put right by its button, ignored, and turned off.
#[test]
fn a_side_on_no_page_is_shown_by_its_button_ignored_or_turned_off() {
    fn rows(t: &mut Panel) -> Vec<Value> {
        let v = t.h.run("checks", json!({})).unwrap();
        let rows = v["rows"].as_array().or_else(|| v["checks"].as_array()).cloned().unwrap_or_default();
        rows.into_iter().filter(|r| r["kind"] == "face-not-shown" && r["ignored"] != json!(true)).collect()
    }
    let mut t = panel();
    t.h.run("cutout", json!({"location": "+CP1", "face": "top-outside", "at": [100, 100], "size": "22.5"})).unwrap();
    t.h.check();
    let row = rows(&mut t);
    assert_eq!(row.len(), 1);
    assert!(row[0].to_string().contains("on the top (outside) is on no page"), "{row:?}");
    let before = t.h.doc();
    set(&mut t, json!({"show": ["top-outside"]})).unwrap();
    assert!(rows(&mut t).is_empty());
    t.h.s.undo().unwrap();
    t.h.check();
    assert_eq!(t.h.doc(), before);
    let finding = rows(&mut t)[0]["finding"].clone();
    t.h.run("ignorecheck", json!({"finding": finding, "reason": "Drawn by the builder"})).unwrap();
    assert!(rows(&mut t).is_empty(), "ignored");
    t.h.run("ignorecheck", json!({"finding": finding, "back": true})).unwrap();
    t.h.run("checkrule", json!({"check": "face-not-shown", "on": "no"})).unwrap();
    assert!(rows(&mut t).is_empty(), "turned off");
}

/// The tags of a row stand just over the devices of their own view, however tall a device of the next view is at that level.
#[test]
fn a_tall_device_in_the_door_does_not_lift_the_tags_on_the_wall() {
    let mut t = with_right_side();
    let (page, small, tall) = (t.page.hex(), t.k[0], t.k[1]);
    for (d, size, tag) in [(small, "28x28x40", "-X07"), (tall, "200x300x8", "-P07")] {
        t.h.run("setprop", json!({"device": d.hex(), "key": "size", "value": size})).unwrap();
        t.h.run("setprop", json!({"device": d.hex(), "key": "tag", "value": tag})).unwrap();
    }
    t.h.run("placefootprint", json!({"device": small.hex(), "page": page, "face": "right-outside", "at": [100, 400]})).unwrap();
    let tag_at = |t: &mut Panel| {
        let of = |p: &PanelPart| match &p.kind {
            EntityKind::Text(x) if x.value == "-X07" => Some((x.insert.x, x.insert.y)),
            _ => None,
        };
        drawn(t).iter().find_map(of).unwrap()
    };
    let alone = tag_at(&mut t);
    t.h.run("placefootprint", json!({"device": tall.hex(), "page": page, "face": "door-outside", "at": [300, 400]})).unwrap();
    t.h.check();
    assert_eq!(tag_at(&mut t), alone);
}
