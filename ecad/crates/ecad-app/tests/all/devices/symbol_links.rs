//! Symbol links on the demo (docs/user/devices.md, "Linking a device's symbols"): -S01 drawn a second time beside
//! its push button on page 3, the two joined: one step; a dashed line runs between them and only the first shows
//! the tag; undo takes it back; deleting the second symbol drops it from the link in the same step, and undo brings
//! both back.

use cadcraft_engine::Input;
use ecad_electrical::devices::commands::symbol_links::LAYER;
use ecad_model::{DeviceId, RepresentationId};
use serde_json::{Value, json};

use crate::pages::project_panel::{doc, head, ok};
use crate::shell::on_the_demo::{H, demo};

fn run(h: &mut H, id: &str, params: Value) -> Value {
    let r = h.state_mut().cad.run(id, params).unwrap_or_else(|e| panic!("{id}: {e}"));
    h.run_steps(2);
    r
}

/// The dashes drawn on the page shown.
fn dashes(h: &mut H) -> usize {
    h.state_mut().cad.session.doc().map_or(0, |d| d.model.iter().filter(|e| e.common.layer == LAYER).count())
}

/// The tags shown beside each of `reps` on the page shown.
fn tags_shown(h: &mut H, reps: &[RepresentationId]) -> Vec<bool> {
    let d = doc(h);
    let page = d.representations()[&reps[0]].page;
    let texts = ecad_engine::devices::draw::all_texts_on_page_with(&d, page, None);
    reps.iter().map(|r| texts.iter().any(|t| t.text.rep == *r && t.text.of == ecad_electrical::devices::texts::TextOf::Tag && t.shown)).collect()
}

fn links(h: &mut H, c: DeviceId) -> usize {
    doc(h).devices()[&c].symbol_links.len()
}

/// The drawn handle of symbol `r`'s first item.
fn handle_of(h: &mut H, r: RepresentationId) -> cadcraft_engine::doc::Handle {
    let (page, item) = {
        let d = doc(h);
        (d.representations()[&r].page, d.representations()[&r].items[0])
    };
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    p.read(&mut t.cad.session, |p, _| p.pages[&page].map.item(item)).unwrap().unwrap()
}

/// -S01's symbol, its page shown, and a second contact of -S01 placed beside it.
fn e_stop_twice(h: &mut H) -> (DeviceId, RepresentationId, RepresentationId) {
    let d = doc(h);
    let s01 = d.devices().iter().find(|(_, x)| x.tag() == Some("-S01")).map(|(k, _)| *k).expect("-S01");
    let (lead, page) =
        d.representations_of(ecad_model::Subject::Device(s01)).find(|(_, r)| r.form == ecad_model::Form::Symbol).map(|(k, r)| (k, r.page)).unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    let second = run(h, "place", json!({"symbol": "nc", "at": [65, 225], "tag": "S01"}));
    assert_eq!(second["device"], json!(s01.hex()), "{second}");
    (s01, lead, serde_json::from_value(second["representation"].clone()).unwrap())
}

#[test]
fn two_symbols_of_the_e_stop_are_linked_by_a_dashed_line_and_share_one_tag() {
    let (_tmp, mut h, _) = demo("symbol-links");
    // -S01 drawn again beside its push button: a second contact of the same device.
    let (s01, lead, second) = e_stop_twice(&mut h);
    assert_eq!(tags_shown(&mut h, &[lead, second]), [true, true], "both tagged before the link");
    assert_eq!(dashes(&mut h), 0);

    // Linked: one step, a dashed line, the tag on the first only.
    let before = head(&mut h);
    let r = run(&mut h, "linksymbols", json!({"symbols": [lead.hex(), second.hex()]}));
    assert_eq!((r["linked"].clone(), head(&mut h)), (json!(2), before + 1), "{r}");
    assert!(dashes(&mut h) > 1, "a dashed line between them");
    assert_eq!(tags_shown(&mut h, &[lead, second]), [true, false]);

    // Undo takes it back.
    ok(&mut h, "u");
    h.run_steps(2);
    assert_eq!((links(&mut h, s01), dashes(&mut h)), (0, 0));
    assert_eq!(tags_shown(&mut h, &[lead, second]), [true, true]);
    ok(&mut h, "redo");
    h.run_steps(2);
    assert_eq!(links(&mut h, s01), 1);

    // Deleting the second symbol drops it from the link in the same step; undo brings both back.
    let before = head(&mut h);
    let handle = handle_of(&mut h, second);
    run(&mut h, "erase", json!({"handles": [handle.hex()]}));
    assert_eq!((head(&mut h), links(&mut h, s01), dashes(&mut h)), (before + 1, 0, 0));
    ok(&mut h, "u");
    h.run_steps(2);
    assert_eq!((links(&mut h, s01), tags_shown(&mut h, &[lead, second])), (1, vec![true, false]));

    // A symbol of another device is refused.
    let s02 = doc(&mut h).devices().iter().find(|(_, x)| x.tag() == Some("-S02")).map(|(k, _)| *k).unwrap();
    let other = doc(&mut h).representations_of(ecad_model::Subject::Device(s02)).map(|(k, _)| k).next().unwrap();
    let refused = h.state_mut().cad.run("linksymbols", json!({"symbols": [lead.hex(), other.hex()]}));
    assert!(refused.is_err(), "{refused:?}");

    // Unlinked: the tags come back.
    run(&mut h, "unlinksymbols", json!({"representation": second.hex()}));
    assert_eq!((links(&mut h, s01), dashes(&mut h)), (0, 0));
    assert_eq!(tags_shown(&mut h, &[lead, second]), [true, true]);
}

#[test]
fn the_link_tool_picks_the_leader_then_the_others_and_erasing_the_line_unlinks() {
    let (_tmp, mut h, _) = demo("symbol-link-tool");
    let (s01, lead, second) = e_stop_twice(&mut h);
    let (a, b) = (handle_of(&mut h, lead), handle_of(&mut h, second));
    let before = head(&mut h);
    let s = &mut h.state_mut().cad.session;
    s.start("linksymbols").unwrap();
    for i in [Input::Pick(vec![a]), Input::Pick(vec![a]), Input::Pick(vec![b]), Input::Enter] {
        s.input(i).unwrap();
    }
    h.run_steps(2);
    assert_eq!((head(&mut h), links(&mut h, s01)), (before + 1, 1), "picking the leader twice counts once");
    assert_eq!(tags_shown(&mut h, &[lead, second]), [true, false], "the first picked keeps the tag");

    // Erasing the line unlinks: the tags come back.
    let line = h.state_mut().cad.session.doc().unwrap().model.iter().find(|e| e.common.layer == LAYER).map(|e| e.handle).unwrap();
    run(&mut h, "erase", json!({"handles": [line.hex()]}));
    assert_eq!((links(&mut h, s01), dashes(&mut h)), (0, 0));
    assert_eq!(tags_shown(&mut h, &[lead, second]), [true, true]);
}
