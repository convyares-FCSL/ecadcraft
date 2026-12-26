//! Tags brought level with one of them (`aligntags`): a wire's number along its own wire, a device's tag up and down or left
//! and right, all in one step.

use ecad_electrical::styles::commands::align::{Aligntags, AligntagsParams, AligntagsReply, TagAt, Tags, Way};
use ecad_electrical::wires::labels::WireLabel;
use ecad_engine::commands::call;
use ecad_engine::styles::draw::LOOK;
use ecad_model::{DeviceId, Pt, RepresentationId, Subject, WireId};
use serde_json::json;

use crate::common::{H, id};

/// A numbered wire between two terminals.
fn wired(h: &mut H, from: [f64; 2], to: [f64; 2], number: &str) -> WireId {
    for at in [from, to] {
        h.run("place", json!({"symbol": "terminal_block", "at": at})).unwrap();
    }
    let w: WireId = id(&h.run("wire", json!({"points": [from, to]})).unwrap(), "wire");
    h.run("wirenumber", json!({"wire": w.hex(), "value": number})).unwrap();
    w
}

fn number(h: &mut H, w: WireId) -> WireLabel {
    let page = h.first_page();
    ecad_engine::wires::draw::labels_on_page(&h.doc(), page).into_iter().find(|l| l.conductor == w).unwrap()
}

/// The lower left corner of tag `t`.
fn corner(h: &mut H, t: TagAt) -> Pt {
    let page = h.first_page();
    let doc = h.doc();
    Tags::on(&doc, page, &LOOK).bounds(&doc, &t, &LOOK).unwrap().0
}

fn align(h: &mut H, first: TagAt, others: &[TagAt], way: Option<Way>) -> AligntagsReply {
    call::<Aligntags>(&mut h.s, AligntagsParams { first, others: others.to_vec(), way }).unwrap()
}

#[test]
fn numbers_slide_along_their_wires_until_they_are_level() {
    let mut h = H::new(0xA116);
    let up: Vec<WireId> = [40.0, 60.0, 80.0].iter().enumerate().map(|(i, x)| wired(&mut h, [*x, 200.0], [*x, 100.0], &format!("90{i}"))).collect();
    let short = wired(&mut h, [100.0, 200.0], [100.0, 170.0], "911");
    let level = wired(&mut h, [40.0, 60.0], [160.0, 60.0], "912");
    h.run("textplace", json!({"kind": "wire_label", "wire": up[0].hex(), "at": [40, 120]})).unwrap();
    let tag = |h: &mut H, w: WireId| TagAt::number(&number(h, w)).unwrap();
    let first = tag(&mut h, up[0]);
    let others: Vec<TagAt> = [up[1], up[2], short, level].into_iter().map(|w| tag(&mut h, w)).collect();
    let (before, was) = (h.doc(), corner(&mut h, first));
    let done = align(&mut h, first, &others, None);
    assert_eq!(done, AligntagsReply { aligned: 2, too_short: 1, other_way: 1 });
    assert_eq!(done.words(), "2 tags lined up. 1 stays: its wire does not reach. 1 stays: its wire runs the other way.");
    for t in [first, others[0], others[1]] {
        assert!((corner(&mut h, t).y - was.y).abs() < 1e-6, "level with the first, which has not moved");
    }
    let line = |h: &mut H, w| number(h, w).route(&h.doc()).unwrap().label_at.clone();
    assert_eq!(line(&mut h, up[1]).len(), 1, "it keeps the place, as one moved by hand");
    assert!(line(&mut h, short).is_empty() && line(&mut h, level).is_empty());
    // Asked again there is nothing to do, and one undo takes the whole set back.
    let head = h.doc();
    align(&mut h, first, &others[..2], None);
    assert_eq!(h.doc().routes(), head.routes());
    h.run("undo", json!({})).unwrap();
    assert_eq!(h.doc().routes(), before.routes());
    h.check();
}

#[test]
fn numbers_of_level_wires_start_in_one_line() {
    let mut h = H::new(0xA117);
    let w = [60.0, 80.0].map(|y| wired(&mut h, [40.0, y], [160.0, y], &format!("9{y}")));
    h.run("textplace", json!({"kind": "wire_label", "wire": w[0].hex(), "at": [70, 60]})).unwrap();
    let [a, b] = w.map(|w| TagAt::number(&number(&mut h, w)).unwrap());
    assert_eq!(align(&mut h, a, &[b], None).aligned, 1);
    assert!((corner(&mut h, a).x - corner(&mut h, b).x).abs() < 1e-6);
}

#[test]
fn device_tags_move_straight_up_or_down_or_to_the_side() {
    let mut h = H::new(0xA118);
    let place = |h: &mut H, at: [f64; 2]| -> TagAt {
        let d: DeviceId = id(&h.run("place", json!({"symbol": "coil", "at": at})).unwrap(), "device");
        TagAt::device(h.doc().representations_of(Subject::Device(d)).next().unwrap().0)
    };
    let a = place(&mut h, [100.0, 150.0]);
    let b = place(&mut h, [140.0, 153.0]);
    let c = place(&mut h, [103.0, 100.0]);
    // One that reads upwards.
    let d = place(&mut h, [180.0, 156.0]);
    h.run("textplace", json!({"representation": d.representation.hex(), "rotation": 90})).unwrap();
    // They stand left of their symbols, so the right-hand end is the one that lines up.
    let at = |h: &mut H| {
        let (page, doc) = (h.first_page(), h.doc());
        let tags = Tags::on(&doc, page, &LOOK);
        [a, b, c, d].map(|t| tags.bounds(&doc, &t, &LOOK).map(|(lo, hi)| Pt::new(hi.x, lo.y)).unwrap())
    };
    let was = at(&mut h);
    // Each the shorter way: b and d to its height, c to its side.
    assert_eq!(align(&mut h, a, &[b, c, d], None).aligned, 3);
    let head = h.doc();
    align(&mut h, a, &[b, c, d], None);
    assert_eq!(h.doc().representations(), head.representations(), "level already: nothing to write");
    let now = at(&mut h);
    let same = |a: Pt, b: Pt| assert!(a.dist(b) < 1e-6, "{a:?} {b:?}");
    same(now[0], was[0]);
    same(now[1], Pt::new(was[1].x, was[0].y));
    same(now[2], Pt::new(was[0].x, was[2].y));
    same(now[3], Pt::new(was[3].x, was[0].y));
    h.run("undo", json!({})).unwrap();
    let back = at(&mut h);
    assert!(back.iter().zip(&was).all(|(a, b)| a.dist(*b) < 1e-9), "one step");
    align(&mut h, a, &[b, c], Some(Way::Side));
    let now = at(&mut h);
    same(now[1], Pt::new(was[0].x, was[1].y));
    same(now[2], Pt::new(was[0].x, was[2].y));
    h.check();
}

#[test]
fn what_is_no_tag_is_refused() {
    let mut h = H::new(0xA119);
    let w = wired(&mut h, [40.0, 60.0], [160.0, 60.0], "907");
    let t = TagAt::number(&number(&mut h, w)).unwrap();
    let none = TagAt::device(RepresentationId(1));
    let refused = call::<Aligntags>(&mut h.s, AligntagsParams { first: t, others: vec![none], way: None });
    assert!(refused.is_err_and(|e| e.to_string().contains("no wire number")));
}
