//! The notes and texts drawn on a page: several lines, a width and an alignment, and words found and replaced on all pages.

use ecad_canvas::doc::{EntityKind, entity_bounds};
use ecad_model::{ItemId, ItemKind, PageId, Primitive, TextHAlign};
use serde_json::{Value, json};

use crate::common::{H, close_all, place, reopen, tmp_dir};

const LONG: &str = "All conductors not marked are 0.5 mm2 and blue.\nControl voltage 24 V DC.";

/// The texts drawn on `page`, as [`Primitive::Text`]s.
fn texts(h: &mut H, page: PageId) -> Vec<(ItemId, Primitive)> {
    let doc = h.doc();
    doc.items_on(page)
        .filter(|(id, _)| doc.representation_of_item(*id).is_none())
        .filter_map(|(id, i)| match &i.kind {
            ItemKind::Primitive(p @ Primitive::Text { .. }) => Some((id, p.clone())),
            _ => None,
        })
        .collect()
}

fn text(h: &mut H, at: [f64; 2], says: &str) -> ItemId {
    let page = h.p(|p| p.active_page()).unwrap();
    let before: Vec<ItemId> = texts(h, page).into_iter().map(|t| t.0).collect();
    h.run("text", json!({"at": at, "text": says, "height": 2.5})).unwrap();
    texts(h, page).into_iter().map(|t| t.0).find(|t| !before.contains(t)).unwrap()
}

fn lines(p: &Primitive) -> Vec<String> {
    let Primitive::Text { value, .. } = p else { panic!("{p:?}") };
    value.lines().map(str::to_string).collect()
}

/// What `text` covers on its page: width and height.
fn covers(h: &mut H, page: PageId, text: ItemId) -> (f64, f64) {
    let handle = h.handle_of(page, text);
    let d = h.s.doc().unwrap();
    let b = entity_bounds(d, d.entity(handle).unwrap(), 0);
    (b.width(), b.height())
}

#[test]
fn a_text_with_lines_and_a_width_wraps_and_comes_back_from_the_file() {
    let mut h = H::new(0x7E_0001);
    let page = h.first_page();
    let t = text(&mut h, [30.0, 200.0], LONG);
    assert_eq!(lines(&texts(&mut h, page)[0].1).len(), 2, "one text of two lines");
    let free = covers(&mut h, page, t);
    h.run("modifytext", json!({"text": t.hex(), "width": 30})).unwrap();
    let set = covers(&mut h, page, t);
    assert!(set.0 < free.0 * 0.7 && set.1 > free.1 * 1.8, "narrower and higher: {free:?} to {set:?}");
    assert_eq!(lines(&texts(&mut h, page)[0].1), LONG.lines().collect::<Vec<_>>(), "the breaks are not in its words");

    // Moved and scaled on the page it stays a text with a width.
    let handle = h.handle_of(page, t).hex();
    h.run("scale", json!({"handles": [handle], "base": [30, 200], "factor": 2})).unwrap();
    let Primitive::Text { width, height, .. } = &texts(&mut h, page)[0].1 else { unreachable!() };
    assert_eq!((*width, *height), (Some(60.0), 5.0));
    h.cmdline("u");
    h.check();

    let dir = tmp_dir("texts");
    let path = crate::styles::contracts::save_as(&mut h, &dir, "texts.ecadproj");
    let before = h.doc();
    close_all(&mut h.s);
    let mut h = reopen(&path, 0x7E_0002);
    assert_eq!(h.doc().items(), before.items());
    h.run("modifytext", json!({"text": t.hex(), "width": 0})).unwrap();
    assert!(matches!(&texts(&mut h, page)[0].1, Primitive::Text { width: None, .. }));
    std::fs::remove_dir_all(dir).ok();
}

/// Left, centre or right: the lines are aligned within the room the text has, which stays where it is.
#[test]
fn a_text_aligned_another_way_stays_in_its_place() {
    let mut h = H::new(0x7E_0003);
    let page = h.first_page();
    let t = text(&mut h, [30.0, 200.0], LONG);
    h.run("modifytext", json!({"text": t.hex(), "width": 40})).unwrap();
    for (word, x, halign) in [("center", 50.0, TextHAlign::Center), ("right", 70.0, TextHAlign::Right), ("left", 30.0, TextHAlign::Left)] {
        h.run("modifytext", json!({"text": t.hex(), "align": word})).unwrap();
        let Primitive::Text { at, halign: now, .. } = &texts(&mut h, page)[0].1 else { unreachable!() };
        assert!((at.x - x).abs() < 1e-9 && (at.y - 200.0).abs() < 1e-9 && *now == halign, "{word}: {at:?} {now:?}");
    }
    for (key, bad) in [("height", 0.0), ("height", -1.0), ("width", -5.0)] {
        assert!(h.run("modifytext", json!({"text": t.hex(), key: bad})).is_err(), "{key} {bad}");
    }
    h.run("modifytext", json!({"text": t.hex(), "says": " "})).unwrap();
    assert!(texts(&mut h, page).is_empty(), "a text that says nothing is taken away");
}

/// Two pages with texts and a device whose tag has the words too.
fn two_pages(seed: u64) -> (H, PageId, PageId) {
    let mut h = H::new(seed);
    let one = h.first_page();
    place(&mut h, "coil", (100.0, 150.0));
    text(&mut h, [30.0, 200.0], "Pump 1 runs\nwith pump 2");
    text(&mut h, [30.0, 250.0], "PUMP ROOM");
    text(&mut h, [30.0, 100.0], "Fan");
    h.run("newpage", json!({"title": "Second"})).unwrap();
    let two = h.p(|p| p.active_page()).unwrap();
    assert_ne!(one, two);
    text(&mut h, [30.0, 100.0], "pumps");
    (h, one, two)
}

fn says(v: &Value, key: &str) -> Vec<String> {
    v["texts"].as_array().unwrap().iter().map(|t| t[key].as_str().unwrap_or("-").to_string()).collect()
}

#[test]
fn words_are_replaced_on_every_page_and_one_undo_takes_it_back() {
    let (mut h, one, two) = two_pages(0x7E_0004);
    let (before, n) = (h.doc(), h.head());
    let v = h.run("findtext", json!({"find": "pump", "replace": "Valve"})).unwrap();
    assert_eq!(h.head(), n, "looking changes nothing");
    assert_eq!(says(&v, "says"), ["PUMP ROOM", "Pump 1 runs\nwith pump 2", "pumps"], "by page, from the top");
    assert_eq!(says(&v, "after"), ["Valve ROOM", "Valve 1 runs\nwith Valve 2", "Valves"]);
    assert_eq!((v["total"].as_u64(), v["texts"][2]["number"].as_str()), (Some(4), Some("2")), "{v}");
    assert!(v["texts"][0]["field"].is_string(), "{v}");
    assert_eq!(says(&h.run("findtext", json!({"find": "pump", "match_case": true})).unwrap(), "says").len(), 2);
    assert_eq!(says(&h.run("findtext", json!({"find": "pump", "whole_word": true})).unwrap(), "says").len(), 2);
    assert_eq!(says(&h.run("findtext", json!({"find": "pump", "page": two.hex()})).unwrap(), "says"), ["pumps"]);

    let v = h.run("replacetext", json!({"find": "pump", "replace": "Valve"})).unwrap();
    assert_eq!(v["message"], "Replaced 4 times, in 3 texts.");
    assert_eq!(h.head(), n + 1, "one step");
    assert_eq!((texts(&mut h, one).len(), texts(&mut h, two).len()), (3, 1));
    assert_eq!(h.run("findtext", json!({"find": "pump"})).unwrap()["total"], 0);
    h.check();
    h.cmdline("u");
    assert!(h.doc() == before, "one undo");
}

#[test]
fn a_tag_is_not_replaced_and_a_text_can_be_left_out() {
    let (mut h, one, _) = two_pages(0x7E_0005);
    let doc = h.doc();
    let tag = doc.devices().keys().map(|d| ecad_electrical::devices::tags::tag_words(&doc, *d)).next().unwrap();
    let v = h.run("findtext", json!({"find": tag})).unwrap();
    assert_eq!(v["total"], 0, "{tag}: {v}");
    let room = texts(&mut h, one).into_iter().find(|(_, p)| lines(p) == ["PUMP ROOM"]).unwrap().0;
    h.run("replacetext", json!({"find": "pump", "replace": "", "texts": [room.hex()]})).unwrap();
    let mut now: Vec<String> = texts(&mut h, one).iter().map(|(_, p)| lines(p).join("/")).collect();
    now.sort();
    assert_eq!(now, [" ROOM", "Fan", "Pump 1 runs/with pump 2"]);
    let n = h.head();
    h.run("replacetext", json!({"find": "nothing like it", "replace": "x"})).unwrap();
    assert_eq!(h.head(), n, "nothing found, nothing recorded");
}

/// On the page the words of TEXT are one text however many lines it has, and a text that is given none is taken away.
#[test]
fn text_typed_line_by_line_is_one_text() {
    let mut h = H::new(0x7E_0006);
    let page = h.first_page();
    for line in ["text", "30,200", "2.5", "0", "First", "Second", ""] {
        h.cmdline(line);
    }
    let made = texts(&mut h, page);
    assert_eq!(made.len(), 1);
    assert_eq!(lines(&made[0].1), ["First", "Second"]);
    h.cmdline("u");
    assert!(texts(&mut h, page).is_empty(), "one step");
}

/// A text drawn with a width is drawn on the page in as many lines as it is measured to have.
#[test]
fn the_lines_drawn_are_no_wider_than_the_width() {
    let mut h = H::new(0x7E_0007);
    let page = h.first_page();
    let t = text(&mut h, [30.0, 200.0], LONG);
    h.run("modifytext", json!({"text": t.hex(), "width": 30})).unwrap();
    let handle = h.handle_of(page, t);
    let d = h.s.doc().unwrap();
    let EntityKind::Paragraph(p) = &d.entity(handle).unwrap().kind else { panic!("a text with a width") };
    let fonts = ecad_canvas::text::Fonts::shared();
    let drawn = ecad_canvas::text::broken(fonts, d, p);
    assert!(drawn.value.lines().count() > 2, "{}", drawn.value);
    assert_eq!(drawn.value.split_whitespace().collect::<Vec<_>>(), LONG.split_whitespace().collect::<Vec<_>>(), "every word is there");
    let font = d.text_style(&p.text.style).map(|s| ecad_canvas::fonts::TextFont::resolve(&s.font)).unwrap();
    for line in drawn.value.lines() {
        assert!(ecad_canvas::fonts::text_width(&font, line, 2.5, 1.0) <= 30.0 + 1e-6, "{line}");
    }
}
