//! The Device panel's Linked devices on the demo project (docs/user/properties.md, "Device links").

use ecad_app::inspector;
use ecad_app::inspector::{LINK_ROW, LINK_TO};
use ecad_app::shell::cards::Card;
use eframe::egui::{Key, vec2};
use egui_kittest::kittest::NodeT;
use serde_json::json;

use super::device_sections_on_the_demo::add;
use crate::common::ById;
use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

/// Pick `words` of **Linked as**.
pub(crate) fn link_as(h: &mut H, words: &str) {
    h.get_by_id(inspector::LINK_AS).scroll_to_me();
    h.run_steps(4);
    crate::pages::new_page_on_the_demo::pick(h, inspector::LINK_AS, words);
}

/// The device tagged `tag` selected by its main symbol, with the Device card's Linked devices open.
pub(crate) fn select(h: &mut H, tag: &str) {
    let d = doc(h);
    let rep = ecad_electrical::symbols::reps::head(&d, d.components_tagged(tag)[0]).unwrap();
    h.state_mut().goto_symbols(&[rep]).unwrap();
    show(h);
}

fn show(h: &mut H) {
    h.state_mut().open_inspector();
    for x in Card::SELECTION {
        h.state_mut().shell.state.card_open.open[x.index()] = x == Card::Device;
    }
    h.run_steps(5);
    if h.query_by_id(LINK_TO).is_none() {
        if h.query_by_id(&inspector::section_name("links")).is_some() {
            h.get_by_id(&inspector::section_name("links")).scroll_to_me();
            h.run_steps(3);
            h.get_by_id(&inspector::section_name("links")).click();
            h.run_steps(3);
        } else {
            add(h, "links");
        }
    }
}

fn row(h: &H) -> Option<String> {
    h.query_by_id(&format!("{LINK_ROW}.0")).and_then(|n| n.accesskit_node().label())
}

#[test]
fn a_link_is_made_shown_on_both_devices_followed_and_taken_off() {
    let (_tmp, mut h, _) = demo("device-links");
    h.set_size(vec2(1920.0, 1600.0));
    select(&mut h, "-K01");
    assert_eq!(row(&h), None);
    let link = |h: &mut H, tag: &str| {
        h.get_by_id(LINK_TO).focus();
        h.run_steps(1);
        h.get_by_id(LINK_TO).type_text(tag);
        h.run_steps(1);
        h.key_press(Key::Enter);
        h.run_steps(4);
    };
    link(&mut h, "-ZZ99");
    assert!(doc(&mut h).device_links().is_empty(), "no such device");
    select(&mut h, "-K01");
    link(&mut h, "-G01");
    assert_eq!(doc(&mut h).device_links().len(), 1);
    assert!(row(&h).is_some_and(|r| r.contains("-G01")), "{:?}", row(&h));
    // Retagged from elsewhere: the row follows.
    let g = doc(&mut h).components_tagged("-G01")[0].hex();
    h.state_mut().cad.run("setprop", json!({"device": g, "key": "tag", "value": "-G77"})).unwrap();
    h.run_steps(4);
    assert!(row(&h).is_some_and(|r| r.contains("-G77")), "{:?}", row(&h));
    // A click goes to the other device, which shows the first.
    h.get_by_id(&format!("{LINK_ROW}.0")).scroll_to_me();
    h.run_steps(5);
    h.get_by_id(&format!("{LINK_ROW}.0")).click();
    h.run_steps(5);
    show(&mut h);
    assert!(row(&h).is_some_and(|r| r.contains("-K01")), "{:?}", row(&h));
    h.get_by_id(&format!("{LINK_ROW}.0.unlink")).click();
    h.run_steps(4);
    assert!(doc(&mut h).device_links().is_empty());
    assert_eq!(row(&h), None);
}

#[test]
fn a_device_is_linked_as_the_auxiliary_block_of_another() {
    let (_tmp, mut h, _) = demo("device-links-as");
    h.set_size(vec2(1920.0, 1600.0));
    select(&mut h, "-K01");
    link_as(&mut h, "Auxiliary block");
    h.get_by_id(LINK_TO).focus();
    h.run_steps(1);
    h.get_by_id(LINK_TO).type_text("-G01");
    h.run_steps(1);
    h.key_press(Key::Enter);
    h.run_steps(4);
    let d = doc(&mut h);
    let kinds: Vec<_> = d.device_links().values().map(|l| l.kind).collect();
    assert_eq!(kinds, [ecad_model::LinkKind::AuxiliaryBlock]);
    assert!(row(&h).is_some_and(|r| r.contains("auxiliary block")), "{:?}", row(&h));
}
