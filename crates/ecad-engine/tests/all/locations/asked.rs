//! The Location Box tool asks once the box is drawn what it is for and where its name goes, shows the name there, and makes
//! both in one step of undo (docs/user/locations.md, "Location boxes and function boxes").

use ecad_canvas::Input;
use ecad_canvas::doc::EntityKind;
use ecad_canvas::geom::Vec2;
use ecad_electrical::locations::designations::Aspect;
use ecad_electrical::locations::{LocBox, boxes_on, labels_on_page};
use ecad_engine::locations::next::Choice;
use ecad_model::{BoxLabel, Compass8, TextHAlign, TextTurn, TextVAlign};
use serde_json::json;

use crate::common::H;

const SIZE: [&str; 2] = ["20,40", "120,140"];

fn draw(h: &mut H) {
    h.s.start("locationbox").unwrap();
    for corner in SIZE {
        h.s.cmdline(corner).unwrap();
    }
}

fn choose(h: &mut H, f: impl FnOnce(&mut Choice)) {
    h.cfg(|p| f(&mut p.defaults.location_box));
}

fn boxes(h: &mut H) -> Vec<LocBox> {
    let page = h.first_page();
    boxes_on(&h.doc(), page)
}

/// The names the tool shows on the page, with the pointer far from the box.
fn shown(h: &H) -> Vec<String> {
    let all = h.s.preview(Vec2::new(900.0, 900.0));
    all.into_iter().filter_map(|e| if let EntityKind::Text(t) = e.kind { Some(t.value) } else { None }).collect()
}

#[test]
fn a_drawn_box_asks_for_its_location_and_enter_makes_box_and_name_in_one_undo() {
    let mut h = H::new(0x72f_d001);
    h.run("designationadd", json!({"aspect": "location", "tag": "+CP7", "description": "Main room"})).unwrap();
    let before = h.head();
    draw(&mut h);
    let prompt = h.s.current_prompt().expect("it asks what the box is for");
    assert!(!prompt.accept.point && prompt.accept.text, "{prompt:?}");
    assert_eq!(h.head(), before, "nothing is made before Enter");
    assert_eq!(shown(&h), ["?"]);
    // Enter with nothing chosen makes no box and keeps asking.
    let _ = h.s.input(Input::Enter);
    assert!(h.s.prompting() && boxes(&mut h).is_empty());

    let label = BoxLabel { anchor: Compass8::Ne, rotation: TextTurn::Quarter, outside: true };
    choose(&mut h, |c| {
        c.choose("+CP7".into());
        c.label = label;
    });
    assert_eq!(shown(&h), ["+CP7 - Main room"]);
    h.s.input(Input::Enter).unwrap();
    assert!(!h.s.prompting());
    let made = boxes(&mut h);
    assert_eq!((made[0].location.as_deref(), made[0].label), (Some("+CP7"), Some(label)));
    assert_eq!(h.s.selection().len(), 1, "the box is selected for Properties");
    h.check();
    h.s.undo().unwrap();
    assert!(boxes(&mut h).is_empty(), "one undo takes both back");

    // The next box asks again, and its name goes where the last one's went.
    draw(&mut h);
    let next = h.cfg(|p| p.defaults.location_box.clone());
    assert_eq!((next.designation, next.label), (None, label));
    // Esc takes back the last corner alone.
    h.s.escape();
    assert!(h.s.current_prompt().is_some_and(|p| p.accept.point), "it asks for the other corner again");
    h.s.cmdline("90,100").unwrap();
    assert!(h.s.current_prompt().is_some_and(|p| !p.accept.point));
    h.s.input(Input::Cancel).unwrap();
    assert!(!h.s.prompting() && boxes(&mut h).is_empty(), "Cancel makes nothing");
}

#[test]
fn a_new_function_is_made_with_its_description_and_its_box() {
    let mut h = H::new(0x72f_d002);
    draw(&mut h);
    choose(&mut h, |c| {
        c.ask(Aspect::Function);
        c.choose("=PUMP".into());
        c.description = "Pump 1".into();
    });
    assert_eq!(shown(&h), ["=PUMP - Pump 1"]);
    h.s.input(Input::Enter).unwrap();
    let made = boxes(&mut h);
    assert_eq!((made[0].function.as_deref(), made[0].location.as_deref(), made[0].label), (Some("=PUMP"), None, None));
    assert_eq!(made[0].function_description.as_deref(), Some("Pump 1"));
    h.s.undo().unwrap();
    assert!(boxes(&mut h).is_empty());
    assert!(ecad_electrical::locations::designations::find(&h.doc(), Aspect::Function, "=PUMP").is_none(), "one undo takes the function back too");
}

/// What is typed is the answer, with its sign or without; one typed before the first corner asks nothing.
#[test]
fn a_typed_location_answers_and_one_typed_first_asks_nothing() {
    let mut h = H::new(0x72f_d003);
    for (typed, location, function) in [("+CP3", Some("+CP3"), None), ("CP4", Some("+CP4"), None), ("=F1+CP5", Some("+CP5"), Some("=F1"))] {
        draw(&mut h);
        h.s.cmdline(typed).unwrap();
        assert!(!h.s.prompting(), "{typed}");
        let made = boxes(&mut h).into_iter().find(|b| b.location.as_deref() == location).unwrap_or_else(|| panic!("{typed}"));
        assert_eq!(made.function.as_deref(), function, "{typed}");
    }
    h.s.start("locationbox").unwrap();
    for typed in ["+CP6", SIZE[0], SIZE[1]] {
        h.s.cmdline(typed).unwrap();
    }
    assert!(!h.s.prompting());
    assert!(boxes(&mut h).iter().any(|b| b.location.as_deref() == Some("+CP6") && b.label.is_none()));
}

/// A box too small is refused before anything is asked.
#[test]
fn a_box_too_small_is_not_asked_about() {
    let mut h = H::new(0x72f_d004);
    h.s.start("locationbox").unwrap();
    for corner in ["20,40", "22,42"] {
        h.s.cmdline(corner).unwrap();
    }
    assert!(h.s.current_prompt().is_some_and(|p| p.accept.point), "it asks for the corners again");
}

/// Inside, the name's box is within the outline; outside it is clear of it and runs along the edge from its corner.
#[test]
fn a_name_stands_at_each_corner_inside_or_outside_and_either_way_round() {
    let mut h = H::new(0x72f_d005);
    let v = h.run("locationbox", json!({"location": "+CP1", "corners": [[20, 40], [120, 140]]})).unwrap();
    let page = h.first_page();
    let (lo, hi) = (20.0, 120.0);
    let (bottom, top) = (40.0, 140.0);
    for (anchor, right, up) in [("nw", false, true), ("ne", true, true), ("sw", false, false), ("se", true, false)] {
        for (outside, rotation) in [(false, 0), (false, 90), (true, 0), (true, 90)] {
            let place =
                json!({"representation": v["representation"], "kind": "box_label", "anchor": anchor, "outside": outside, "rotation": rotation});
            h.run("textplace", place.clone()).unwrap();
            let l = labels_on_page(&h.doc(), page).remove(0);
            // The text's box as it stands on the page, for a text 20 long and 3 high.
            let (across, along) = (
                match l.halign {
                    TextHAlign::Left => (0.0, 20.0),
                    TextHAlign::Right => (-20.0, 0.0),
                    _ => (-10.0, 10.0),
                },
                match l.valign {
                    TextVAlign::Top => (-3.0, 0.0),
                    TextVAlign::Bottom => (0.0, 3.0),
                    _ => (-1.5, 1.5),
                },
            );
            let (x, y) = if rotation == 0 { (across, along) } else { ((-along.1, -along.0), across) };
            let (x, y) = ((l.at.x + x.0, l.at.x + x.1), (l.at.y + y.0, l.at.y + y.1));
            let within = x.0 >= lo && x.1 <= hi && y.0 >= bottom && y.1 <= top;
            let clear = x.1 < lo || x.0 > hi || y.1 < bottom || y.0 > top;
            assert!(if outside { clear } else { within }, "{place}: {x:?} {y:?}");
            // It stays at its corner either way.
            assert_eq!(((x.0 + x.1) / 2.0 > 70.0, (y.0 + y.1) / 2.0 > 90.0), (right, up), "{place}: {x:?} {y:?}");
            // Outside it runs along the edge it stands at, from the corner.
            if outside && rotation == 0 {
                assert!(if right { x.1 == hi } else { x.0 == lo }, "{place}: {x:?}");
            } else if outside {
                assert!(if up { y.1 == top } else { y.0 == bottom }, "{place}: {y:?}");
            }
        }
    }
    h.run("textplace", json!({"representation": v["representation"], "kind": "box_label", "reset": true, "rotation": 0})).unwrap();
    assert_eq!(boxes(&mut h)[0].label, None, "put back inside its top-left corner");
    let e = h.run("textplace", json!({"representation": v["representation"], "kind": "tag", "anchor": "n", "outside": true})).unwrap_err();
    assert!(e.to_string().contains("box_label"), "{e}");
}

/// The three rows of Properties give the same choice for a box that is there.
#[test]
fn properties_move_the_name_of_a_box_that_is_there() {
    let mut h = H::new(0x72f_d006);
    let v = h.run("locationbox", json!({"location": "+CP1", "corners": [[20, 40], [120, 140]]})).unwrap();
    let aid = v["aid"].clone();
    let mut set = |key: &str, value: &str| {
        h.run("setprop", json!({"aids": [aid], "key": key, "value": value})).unwrap();
        let id = ecad_model::AidId::parse(aid.as_str().unwrap()).unwrap();
        let rows = h.cfg(|p| ecad_electrical::properties::box_section(p.ledger.document(), &ecad_drawing_style::REGISTRY, id, None).rows);
        rows.iter().filter(|r| r.key.starts_with("name_")).map(|r| r.value.clone()).collect::<Vec<_>>()
    };
    assert_eq!(set("name_corner", "Bottom right"), ["Bottom right", "Inside", "Horizontal"]);
    assert_eq!(set("name_side", "Outside"), ["Bottom right", "Outside", "Horizontal"]);
    assert_eq!(set("name_direction", "vertical"), ["Bottom right", "Outside", "Vertical"]);
    assert_eq!(boxes(&mut h)[0].label, Some(BoxLabel { anchor: Compass8::Se, rotation: TextTurn::Quarter, outside: true }));
    h.check();
}

/// A description goes with one new location or function.
#[test]
fn a_description_is_refused_where_nothing_new_takes_it() {
    let mut h = H::new(0x72f_d007);
    let mut draw = |location: &str, function: Option<&str>| {
        h.run("locationbox", json!({"location": location, "function": function, "description": "Yard", "corners": [[20, 40], [120, 140]]}))
    };
    draw("+YARD", None).unwrap();
    assert!(draw("+YARD", None).is_err(), "it is in the list");
    draw("+YARD", Some("=NEW")).unwrap();
    assert!(draw("+A", Some("=B")).is_err(), "both are new");
}
