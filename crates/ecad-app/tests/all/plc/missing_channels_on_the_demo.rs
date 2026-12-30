//! On the demo project, **Draw the missing channels** in a slot's Properties: what fits inside the frame goes down, the rest is
//! said and goes on another page (docs/user/plc.md, "Channels").

use super::counts_on_the_demo::{H, demo, node, run, slot};
use super::set_in_properties_on_the_demo::{reads, show_slot};
use crate::canvas::mouse::{Deltas, doc};
use ecad_model::{DeviceId, Document, PageId, Pt};
use egui_kittest::kittest::Queryable;
use serde_json::json;

fn new_page(h: &mut H, title: &str) -> PageId {
    let page = run(h, "newpage", json!({ "title": title })).unwrap()["page"].as_str().unwrap().to_string();
    let page = PageId::parse(&page).unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(4);
    page
}

/// Presses the button in the slot's Properties, with `page` open.
fn press(h: &mut H, n: DeviceId, c: DeviceId, page: PageId) {
    h.state_mut().show_page(page).unwrap();
    show_slot(h, n, c);
    h.get_by_label("Draw the missing channels").scroll_to_me();
    h.run_steps(20);
    h.get_by_label("Draw the missing channels").click();
    h.run_steps(6);
}

/// The channels of `c` drawn on `page`.
fn on_page(d: &Document, c: DeviceId, page: PageId) -> Vec<u32> {
    let shown = |t| d.representations_showing(t).any(|(_, r)| r.page == page);
    ecad_electrical::plc::channels::points(d, c).into_iter().filter(|(_, p)| p.first().is_some_and(|x| shown(x.1))).map(|x| x.0).collect()
}

/// The left and right side of the frame of `page`.
fn sides(d: &Document, page: PageId) -> (f64, f64) {
    use ecad_model::document::sheet;
    let (s, m) = (sheet::sheet_of(d, page), sheet::margins_of(d, page));
    (m.left, f64::from(s.width) - m.right)
}

fn assert_inside(d: &Document, page: PageId) {
    let (left, right) = sides(d, page);
    for r in ecad_electrical::plc::draw::runs_on_page(d, page) {
        assert!(r.left >= left && r.right <= right, "{} to {} in {left} to {right}", r.left, r.right);
    }
}

#[test]
fn the_missing_channels_go_down_as_far_as_the_frame_and_the_rest_on_another_page() {
    let (_tmp, mut h) = demo(Deltas::default());
    let n = node(&mut h, "plccpu", 4);
    let ai = slot(&mut h, &n, "plcai", 8);
    for i in 0..8 {
        run(&mut h, "plcchannel", json!({"slot": ai.hex(), "channel": i, "text": format!("Tank {i} level")})).unwrap();
    }
    let first = new_page(&mut h, "Levels");
    run(&mut h, "place", json!({"symbol": "chai", "at": [70, 200], "device": ai.hex(), "channel": 0})).unwrap();
    let before = doc(&mut h);

    press(&mut h, n, ai, first);
    let d = doc(&mut h);
    assert_eq!(on_page(&d, ai, first), [0, 1, 2, 3], "four of 80 mm fit beside each other");
    assert_inside(&d, first);
    assert!(reads(&h, "4-7 to place"), "Properties says which are left");
    if let Some(out) = crate::pages::project_panel::shots() {
        let number = ecad_electrical::references::cables::page_number(&d, first);
        run(&mut h, "printbook", json!({"scope": {"pages": number}, "path": out.join("PLC-54-page.pdf")})).unwrap();
    }
    run(&mut h, "u", json!({})).unwrap();
    assert_eq!(on_page(&doc(&mut h), ai, first), [0], "one Undo takes back the press");
    assert_eq!(doc(&mut h).items().len(), before.items().len());
    run(&mut h, "redo", json!({})).unwrap();

    // Nothing more fits there: nothing is drawn, and it says so.
    press(&mut h, n, ai, first);
    let d = doc(&mut h);
    assert_eq!(on_page(&d, ai, first), [0, 1, 2, 3]);
    let tag = ecad_electrical::devices::tags::tag_words(&d, ai);
    let said = format!("No more channels of {tag} fit inside the frame here. Still to place: channels 4–7.");
    assert!(reads(&h, &said), "it says so");

    let second = new_page(&mut h, "More levels");
    press(&mut h, n, ai, second);
    let d = doc(&mut h);
    assert_eq!(on_page(&d, ai, second), [4, 5, 6, 7]);
    assert_inside(&d, second);
    assert!(h.query_by_label("Draw the missing channels").is_none(), "none is left");
}

/// On another page the channels go where a page made for the slot has them, never over what is drawn there.
#[test]
fn the_missing_channels_never_go_over_what_is_drawn() {
    let (_tmp, mut h) = demo(Deltas::default());
    let n = node(&mut h, "plccpu", 4);
    let ai = slot(&mut h, &n, "plcai", 8);
    let first = new_page(&mut h, "Levels");
    run(&mut h, "place", json!({"symbol": "chai", "at": [70, 200], "device": ai.hex(), "channel": 0})).unwrap();
    let other = new_page(&mut h, "Lamps");
    let clear = run(&mut h, "plcchannels", json!({"slot": ai.hex(), "rest": true})).unwrap();
    assert_eq!((clear["channels"].clone(), clear["left"].clone()), (json!([1, 2, 3, 4]), json!([5, 6, 7])), "{clear}");
    let at: Pt =
        ecad_electrical::plc::draw::runs_on_page(&doc(&mut h), other).first().map(|r| Pt::new((r.left + r.right) / 2.0, r.top - 20.0)).unwrap();
    run(&mut h, "u", json!({})).unwrap();
    run(&mut h, "place", json!({"symbol": "lamp", "at": [at.x, at.y]})).unwrap();
    let refused = run(&mut h, "plcchannels", json!({"slot": ai.hex(), "rest": true})).unwrap_err().to_string();
    assert!(refused.contains("no clear place") && refused.contains("PLC in Draw"), "{refused}");
    let d = doc(&mut h);
    assert!(on_page(&d, ai, other).is_empty() && on_page(&d, ai, first) == [0]);
}
