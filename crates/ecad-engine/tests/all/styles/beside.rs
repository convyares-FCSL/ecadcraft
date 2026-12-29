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
    h.run("setdefault", json!({"key": "tags.form", "value": "full"})).unwrap();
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
fn a_text_turned_on_for_the_page_or_the_project_holds_for_a_contact_and_a_linked_symbol() {
    let mut h = H::new(0x5506);
    let page = h.first_page();
    let k = relay(&mut h, "+CP1");
    h.run("setdefault", json!({"key": "text.manufacturer.show", "value": "yes"})).unwrap();
    let texts = words(&mut h, k.contact);
    assert_eq!((texts.len(), texts[3].as_str()), (4, "Relbo"), "{texts:?}");
    let other = rep(&h.run("place", json!({"symbol": "no", "at": [240, 150], "device": k.device.hex()})).unwrap());
    h.run("linksymbols", json!({"symbols": [k.contact.hex(), other.hex()]})).unwrap();
    assert_eq!(words(&mut h, other), ["Relbo"]);
    h.run("showtext", json!({"kind": "tag", "show": "yes", "page": page.hex()})).unwrap();
    assert_eq!(words(&mut h, other), ["-K11", "Relbo"]);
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
