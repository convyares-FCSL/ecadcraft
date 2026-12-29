//! The texts beside a symbol: which there are, the order they stand in, where they stand, and what turns one on or off.

use crate::common::{H, id};

use ecad_electrical::devices::texts::TextOf;
use ecad_electrical::references::devices::table::Shape;
use ecad_model::{DeviceId, PageId, Pt, RepresentationId};
use serde_json::{Value, json};

struct Relay {
    device: DeviceId,
    coil: RepresentationId,
    contact: RepresentationId,
}

fn rep(v: &Value) -> RepresentationId {
    id(v, "representation")
}

fn described(h: &mut H, device: DeviceId, location: &str) {
    let c = device.hex();
    h.run("setprop", json!({"device": c, "key": "description", "value": "Pump relay"})).unwrap();
    h.run("partset", json!({"device": c, "manufacturer": "Relbo", "manufacturer_part_no": "RL4"})).unwrap();
    h.run("setlocation", json!({"device": c, "value": location})).unwrap();
    h.run("setfunction", json!({"device": c, "value": "=TRF"})).unwrap();
}

/// A page of `=TRF` and `+CP1` with a relay in `location`: its coil at (100, 150) and a contact at (200, 150).
fn relay(h: &mut H, location: &str) -> Relay {
    let page = h.first_page();
    h.run("pageprops", json!({"page": page.hex(), "location": "+CP1", "function": "=TRF"})).unwrap();
    let coil = h.run("place", json!({"symbol": "coil", "at": [100, 150], "tag": "K11"})).unwrap();
    let device: DeviceId = id(&coil, "device");
    let contact = h.run("place", json!({"symbol": "no", "at": [200, 150], "device": device.hex()})).unwrap();
    described(h, device, location);
    Relay { device, coil: rep(&coil), contact: rep(&contact) }
}

/// The texts drawn beside `rep`, from the top down, the place of its coil among them.
fn beside(h: &mut H, page: PageId, rep: RepresentationId) -> Vec<(String, Pt)> {
    let doc = h.doc();
    let mut out: Vec<(String, Pt)> = ecad_engine::devices::draw::texts_on_page(&doc, page)
        .into_iter()
        .filter(|t| t.rep == rep && !matches!(t.of, TextOf::ConnectionPoint(_)))
        .map(|t| (t.value, t.at))
        .collect();
    for part in ecad_engine::references::draw::devices::parts_on_page(&doc, page) {
        if let Shape::Text { kind: ecad_model::look::TextKind::Reference, at, value, .. } = part.shape
            && part.rep == rep
        {
            assert!(part.place, "drawn as a place");
            out.push((value, at));
        }
    }
    out.sort_by(|a, b| b.1.y.total_cmp(&a.1.y));
    out
}

fn words(h: &mut H, rep: RepresentationId) -> Vec<String> {
    let page = h.first_page();
    beside(h, page, rep).into_iter().map(|(w, _)| w).collect()
}

#[test]
fn a_coil_says_everything_and_its_contact_the_tag_the_description_and_the_place() {
    let mut h = H::new(0x5501);
    let k = relay(&mut h, "+SKID");
    assert_eq!(words(&mut h, k.coil), ["-K11", "Pump relay", "Relbo RL4", "+SKID"], "the function is the page's");
    let contact = words(&mut h, k.contact);
    assert_eq!((contact.len(), &contact[..2], &contact[3]), (4, &["-K11".to_string(), "Pump relay".into()][..], &"+SKID".to_string()));
    assert!(contact[2].contains('/'), "the coil's place under the description: {contact:?}");
    // A push button's contact has no coil to point to.
    let b = h.run("place", json!({"symbol": "pbno", "at": [250, 150], "tag": "S11"})).unwrap();
    described(&mut h, id(&b, "device"), "+CP1");
    assert_eq!(words(&mut h, rep(&b)), ["-S11", "Pump relay", "Relbo RL4"], "its location is the page's");
}

#[test]
fn the_texts_stand_in_the_same_places_whatever_is_beside_them() {
    let mut h = H::new(0x5502);
    let page = h.first_page();
    let k = relay(&mut h, "+SKID");
    let before = beside(&mut h, page, k.contact);
    assert!(before.windows(2).all(|w| w[0].1.x == w[1].1.x), "one edge: {before:?}");
    // A neighbour, and a wire, right through them.
    h.run("place", json!({"symbol": "lamp", "at": [185, 150], "tag": "P1"})).unwrap();
    h.run("wire", json!({"points": [[170, 154], [195, 154]]})).unwrap();
    assert_eq!(beside(&mut h, page, k.contact), before);
    // One turned off leaves the tag where it is.
    let coil = beside(&mut h, page, k.coil)[0].clone();
    h.run("setdefault", json!({"key": "text.description.show", "value": "no"})).unwrap();
    assert_eq!(beside(&mut h, page, k.coil)[0], coil);
    assert_eq!(words(&mut h, k.coil), ["-K11", "Relbo RL4", "+SKID"]);
}

#[test]
fn a_symbol_on_the_dotted_line_has_its_terminal_labels_alone_until_one_is_turned_on() {
    let mut h = H::new(0x5503);
    let page = h.first_page();
    let k = relay(&mut h, "+SKID");
    let other = rep(&h.run("place", json!({"symbol": "no", "at": [240, 150], "device": k.device.hex()})).unwrap());
    h.run("linksymbols", json!({"symbols": [k.contact.hex(), other.hex()]})).unwrap();
    assert_eq!(words(&mut h, other), Vec::<String>::new());
    let labels = ecad_engine::devices::draw::texts_on_page(&h.doc(), page).into_iter().filter(|t| t.rep == other).count();
    assert_eq!(labels, 2, "its two numbers");
    assert_eq!(words(&mut h, k.contact).len(), 4, "the leading one keeps its texts");
    h.run("showtext", json!({"kind": "description", "show": "yes", "representation": other.hex()})).unwrap();
    assert_eq!(words(&mut h, other), ["Pump relay"]);
}

#[test]
fn the_full_tag_and_the_other_side_are_the_projects_choice() {
    let mut h = H::new(0x5504);
    let page = h.first_page();
    let k = relay(&mut h, "+SKID");
    h.run("setdefault", json!({"key": "text.tag.form", "value": "full"})).unwrap();
    assert_eq!(words(&mut h, k.coil), ["+SKID-K11", "Pump relay", "Relbo RL4"]);
    h.run("setdefault", json!({"key": "text.function.show", "value": "yes"})).unwrap();
    assert_eq!(words(&mut h, k.coil)[0], "=TRF+SKID-K11", "turned on where the page says it already");
    h.run("setdefault", json!({"key": "text.place.side", "value": "across"})).unwrap();
    let texts = beside(&mut h, page, k.contact);
    let (tag, place) = (texts[0].1, texts.iter().find(|(w, _)| w.contains('/')).unwrap().1);
    assert!(tag.x < 200.0 && place.x > 200.0, "either side of the contact: {texts:?}");
}

#[test]
fn a_block_moved_by_hand_keeps_its_place_and_takes_the_coils_place_with_it() {
    let mut h = H::new(0x5505);
    let page = h.first_page();
    let k = relay(&mut h, "+CP1");
    let before = beside(&mut h, page, k.contact);
    h.run("textplace", json!({"representation": k.contact.hex(), "kind": "tag", "at": [220, 170], "justify": "LT"})).unwrap();
    let after = beside(&mut h, page, k.contact);
    assert_eq!(after[0].1, Pt::new(220.0, 170.0));
    let down = |t: &[(String, Pt)]| t.iter().map(|(_, p)| t[0].1.y - p.y).collect::<Vec<_>>();
    assert!(down(&before).iter().zip(down(&after)).all(|(a, b)| (a - b).abs() < 1e-9), "{before:?} {after:?}");
}

#[test]
fn a_text_turned_on_for_the_page_or_the_project_holds_for_a_contact_and_not_for_a_linked_symbol() {
    let mut h = H::new(0x5506);
    let page = h.first_page();
    let k = relay(&mut h, "+CP1");
    h.run("setdefault", json!({"key": "text.manufacturer.show", "value": "yes"})).unwrap();
    let texts = words(&mut h, k.contact);
    assert_eq!((texts.len(), texts[3].as_str()), (4, "Relbo"), "{texts:?}");
    let other = rep(&h.run("place", json!({"symbol": "no", "at": [240, 150], "device": k.device.hex()})).unwrap());
    h.run("linksymbols", json!({"symbols": [k.contact.hex(), other.hex()]})).unwrap();
    h.run("showtext", json!({"kind": "tag", "show": "yes", "page": page.hex()})).unwrap();
    assert_eq!(words(&mut h, other), Vec::<String>::new(), "its other symbol says them");
    h.run("showtext", json!({"kind": "manufacturer", "show": "yes", "device": k.device.hex()})).unwrap();
    h.run("showtext", json!({"kind": "tag", "show": "yes", "representation": other.hex()})).unwrap();
    assert_eq!(words(&mut h, other), ["-K11", "Relbo"], "turned on for the device, and for itself");
}

/// Every text beside a symbol goes and comes back by `showtext`, at the symbol and at its page, and the drawing follows
/// each time as one made afresh; the ticks of the Symbol card say the same.
#[test]
fn each_text_is_turned_off_and_on_at_a_symbol_and_at_its_page() {
    use ecad_model::Word;
    use ecad_model::look::ShownText;
    let mut h = H::new(0x5508);
    let page = h.first_page();
    let k = relay(&mut h, "+SKID");
    h.run("setfunction", json!({"device": k.device.hex(), "value": "=AUX"})).unwrap();
    let all = words(&mut h, k.coil);
    assert_eq!(all, ["-K11", "Pump relay", "Relbo RL4", "+SKID =AUX"]);
    let ticks = |h: &mut H, r| ecad_electrical::devices::beside::shown_at(&h.doc(), r, &ecad_engine::styles::draw::LOOK);
    for at in [json!({"representation": k.coil.hex()}), json!({"page": page.hex()})] {
        for (text, gone) in [
            (ShownText::Tag, "-K11"),
            (ShownText::Description, "Pump relay"),
            (ShownText::Manufacturer, "Relbo"),
            (ShownText::ManufacturerPartNo, "RL4"),
            (ShownText::DeviceLocation, "+SKID"),
            (ShownText::Function, "=AUX"),
        ] {
            for (show, on) in [(json!("no"), false), (json!("yes"), true), (json!(null), true)] {
                let mut p = json!({"kind": text.word(), "show": show});
                p.as_object_mut().unwrap().extend(at.as_object().unwrap().clone());
                h.run("showtext", p.clone()).unwrap();
                h.check();
                assert_eq!(words(&mut h, k.coil).join("|").contains(gone), on, "{p}");
                assert_eq!(ticks(&mut h, k.coil)[&text], on, "{p}");
            }
        }
        assert_eq!(words(&mut h, k.coil), all);
    }
    // The place of a contact's coil: at the contact and at the page. A coil has none to turn off.
    let with = words(&mut h, k.contact);
    for at in [("representation", k.contact.hex()), ("page", page.hex())] {
        for (show, on) in [(json!("no"), false), (json!(null), true)] {
            h.run("showtext", json!({"kind": "reference", "show": show, at.0: at.1})).unwrap();
            h.check();
            assert_eq!((words(&mut h, k.contact).len() == with.len(), ticks(&mut h, k.contact)[&ShownText::Reference]), (on, on), "{at:?}");
        }
    }
    assert!(!ticks(&mut h, k.coil).contains_key(&ShownText::Reference));
}

/// The full tag at one symbol, at its page and in the project: the narrowest wins.
#[test]
fn the_full_tag_is_chosen_at_a_symbol_a_page_or_the_project() {
    let mut h = H::new(0x5509);
    let page = h.first_page();
    let k = relay(&mut h, "+SKID");
    let set = |h: &mut H, level: &str, key: Option<(&str, String)>, value: &str| {
        let mut p = json!({"key": "text.tag.form", "level": level, "value": value});
        if let Some((k, v)) = key {
            p[k] = json!(v);
        }
        h.run("setdefault", p).unwrap();
        h.check();
    };
    let tags = |h: &mut H| (words(h, k.coil)[0].clone(), words(h, k.contact)[0].clone());
    let (bare, full) = ("-K11".to_string(), "+SKID-K11".to_string());
    set(&mut h, "object", Some(("representation", k.coil.hex())), "full");
    assert_eq!(tags(&mut h), (full.clone(), bare.clone()));
    set(&mut h, "page", Some(("page", page.hex())), "full");
    set(&mut h, "object", Some(("representation", k.coil.hex())), "tag");
    assert_eq!(tags(&mut h), (bare, full));
}

/// A tick on one symbol reaches the page it is drawn on, and no other page of its device.
#[test]
fn a_tick_on_one_symbol_leaves_the_other_pages_as_they_are() {
    let mut h = H::new(0x550a);
    let one = h.first_page();
    let k = relay(&mut h, "+SKID");
    let two: PageId = id(&h.run("newpage", json!({"title": "Contacts"})).unwrap(), "page");
    h.run("place", json!({"symbol": "nc", "at": [200, 150], "device": k.device.hex()})).unwrap();
    h.activate(one);
    for (rep, kind) in [(k.coil, "description"), (k.contact, "reference"), (k.contact, "tag"), (k.coil, "function")] {
        let before = h.p(|p| p.change_count());
        h.run("showtext", json!({"kind": kind, "show": "no", "representation": rep.hex()})).unwrap();
        let pages = h.p(|p| p.changes_since(before));
        assert_eq!(pages, Some(std::collections::BTreeSet::from([one])), "{kind}, not {two:?}");
    }
    h.check();
}

#[test]
fn a_place_is_red_on_the_page_and_in_a_colour_print_and_ink_in_a_black_one() {
    use ecad_canvas::doc::{Color, EntityKind};
    let mut h = H::new(0x5507);
    let page = h.first_page();
    let k = relay(&mut h, "+CP1");
    let place = words(&mut h, k.contact)[2].clone();
    let colours = |d: &ecad_canvas::doc::Drawing| -> Vec<Color> {
        d.model.iter().filter(|e| matches!(&e.kind, EntityKind::Text(t) if t.value == place)).map(|e| e.common.color).collect()
    };
    let doc = h.doc();
    let fan = Default::default();
    for (colour, red) in [(true, true), (false, false)] {
        let (d, _) = ecad_engine::export::printbook::build_in(&doc, &[page], &fan, 0.01, None, false, colour).unwrap();
        let found = colours(&d);
        assert!(!found.is_empty() && found.iter().all(|c| matches!(c, Color::True(_)) == red), "colour {colour}: {found:?}");
    }
}

/// Where each text of `rep` stands, its point labels too.
fn placed(h: &mut H, rep: RepresentationId) -> Vec<(TextOf, String, Pt)> {
    let page = h.first_page();
    ecad_engine::devices::draw::texts_on_page(&h.doc(), page).into_iter().filter(|t| t.rep == rep).map(|t| (t.of, t.value, t.at)).collect()
}

/// docs/user/styles.md, "The texts beside a symbol": the offset moves the whole block away from the symbol, on the side it
/// stands, and nothing else; one symbol's own comes before the project's.
#[test]
fn the_offset_moves_the_whole_block_the_way_it_stands_and_nothing_else() {
    let mut h = H::new(0x5530);
    let page = h.first_page();
    let k = relay(&mut h, "+SKID");
    for (anchor, way) in [("w", (-1.0, 0.0)), ("e", (1.0, 0.0)), ("n", (0.0, 1.0)), ("s", (0.0, -1.0))] {
        h.run("textplace", json!({"representation": k.contact.hex(), "kind": "tag", "anchor": anchor})).unwrap();
        let (block, all) = (beside(&mut h, page, k.contact), placed(&mut h, k.contact));
        let own = json!({"key": "text.offset", "level": "object", "representation": k.contact.hex(), "value": "4"});
        h.run("setdefault", own).unwrap();
        let (moved, now) = (beside(&mut h, page, k.contact), placed(&mut h, k.contact));
        assert_eq!(block.len(), 4, "the tag, the description, the place of the coil and the location: {block:?}");
        assert_eq!(moved.len(), block.len());
        for (a, b) in block.iter().zip(&moved) {
            assert_eq!(a.0, b.0);
            assert!((b.1.x - a.1.x - 2.5 * way.0).abs() < 1e-9 && (b.1.y - a.1.y - 2.5 * way.1).abs() < 1e-9, "{anchor}: {a:?} to {b:?}");
        }
        let labels = |t: &[(TextOf, String, Pt)]| t.iter().filter(|x| matches!(x.0, TextOf::ConnectionPoint(_))).cloned().collect::<Vec<_>>();
        assert_eq!((labels(&all).len(), labels(&all)), (2, labels(&now)), "the pin labels stay");
        h.run("setdefault", json!({"key": "text.offset", "level": "object", "representation": k.contact.hex(), "value": null})).unwrap();
        assert_eq!(beside(&mut h, page, k.contact), block);
    }
    // The project's moves every symbol but the one with its own, and a block put by hand stays where it was put.
    h.run("setdefault", json!({"key": "text.offset", "level": "object", "representation": k.contact.hex(), "value": "1.5"})).unwrap();
    let (coil, contact) = (beside(&mut h, page, k.coil), beside(&mut h, page, k.contact));
    h.run("setdefault", json!({"key": "text.offset", "level": "project", "value": "3"})).unwrap();
    assert!((coil[0].1.x - beside(&mut h, page, k.coil)[0].1.x - 1.5).abs() < 1e-9);
    assert_eq!(beside(&mut h, page, k.contact), contact);
    h.run("textplace", json!({"representation": k.coil.hex(), "kind": "tag", "at": [60, 170]})).unwrap();
    let put = beside(&mut h, page, k.coil);
    h.run("setdefault", json!({"key": "text.offset", "level": "project", "value": "6"})).unwrap();
    assert_eq!(beside(&mut h, page, k.coil), put);
    assert!(h.run("setdefault", json!({"key": "text.offset", "level": "project", "value": "80"})).is_err());
    assert!(h.run("setdefault", json!({"key": "text.offset", "level": "page", "page": page.hex(), "value": "2"})).is_err());
}

/// docs/user/styles.md, "The texts beside a symbol": a user field prints only where it is ticked, last in the block, each on a
/// line of its own in the smallest size, and an empty one prints nothing.
#[test]
fn a_user_field_prints_last_and_only_where_it_is_asked_for() {
    let mut h = H::new(0x5531);
    let page = h.first_page();
    let k = relay(&mut h, "+SKID");
    let before = words(&mut h, k.coil);
    h.run("setprop", json!({"device": k.device.hex(), "key": "user.1", "value": "Row 7"})).unwrap();
    h.run("setprop", json!({"device": k.device.hex(), "key": "user.3", "value": "Spare in store"})).unwrap();
    assert_eq!(words(&mut h, k.coil), before, "off from the start");
    for n in 1..=5 {
        h.run("showtext", json!({"kind": format!("user_{n}"), "show": "yes", "representation": k.coil.hex()})).unwrap();
    }
    let lines = ["-K11", "Pump relay", "Relbo RL4", "+SKID", "Row 7", "Spare in store"];
    assert_eq!(words(&mut h, k.coil), lines, "the empty ones print nothing");
    assert_eq!(words(&mut h, k.contact).len(), 4, "this symbol's tick is its own");
    let heights: Vec<f64> = ecad_engine::devices::draw::texts_on_page(&h.doc(), page)
        .into_iter()
        .filter(|t| t.rep == k.coil && matches!(t.of, TextOf::User(_) | TextOf::LocationAndFunction))
        .map(|t| t.height)
        .collect();
    assert_eq!(heights, [1.5; 3], "the smallest size");
    h.run("showtext", json!({"kind": "user_1", "show": "yes", "page": page.hex()})).unwrap();
    assert_eq!(words(&mut h, k.contact).last().map(String::as_str), Some("Row 7"), "a page's tick holds for a contact too");
}
