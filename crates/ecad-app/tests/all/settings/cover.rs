//! Settings ▸ Sheets ▸ Cover on the demo project (docs/user/pages.md, "The cover"): the blocks are put in another order, each change one step,
//! and the picture beside the list follows.

use crate::canvas::mouse::{Deltas, doc, harness_with, head};
use crate::checks::ui::demo_file;
use crate::common::{ById, click_key, key, open_setting};
use ecad_app::settings::{Section, cover, page};
use ecad_electrical::pages::front::Block;
use ecad_electrical::pages::front::order::Order;
use eframe::egui::{Key, Modifiers, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};

type H = Harness<'static, ecad_app::shell::app::App>;

const BLOCKS: &str = "front.cover.blocks";

fn demo(deltas: Option<Deltas>) -> (tempfile::TempDir, H) {
    let tmp = tempfile::Builder::new().prefix("ecad-cover-").tempdir().unwrap();
    let path = demo_file(tmp.path());
    let mut h = harness_with(deltas);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    (tmp, h)
}

fn order(h: &mut H) -> String {
    Order::of(&doc(h)).to_string()
}

fn press(h: &mut H, control: &str, block: &str) {
    click_key(h, &format!("{control}.{block}"));
}

/// Types `text` over the share of `block`.
fn type_share(h: &mut H, block: &str, text: &str) {
    let id = format!("{}.{block}", cover::SHARE);
    h.get_by_id(&id).focus();
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.run_steps(1);
    h.get_by_id(&id).type_text(text);
    h.run_steps(2);
}

#[test]
fn the_blocks_are_moved_put_beside_and_shared_each_in_one_step() {
    let (_tmp, mut h) = demo(None);
    open_setting(&mut h, BLOCKS);
    assert!(h.query_by_id(cover::PICTURE).is_some(), "the cover as it prints");
    let first = head(&mut h);
    press(&mut h, cover::DOWN, "symbol_legend");
    press(&mut h, cover::BESIDE, "wire_colours");
    press(&mut h, cover::UP, "structure_tags");
    assert_eq!(order(&mut h), "notes 1; wire_colours 1; structure_tags 1, revisions 2; symbol_legend");
    assert_eq!(head(&mut h), first + 3);

    type_share(&mut h, "structure_tags", "4");
    key(&mut h, Key::Enter);
    h.run_steps(3);
    assert_eq!(order(&mut h), "notes 1; wire_colours 1; structure_tags 4, revisions 2; symbol_legend");
    // What is no share says so and writes nothing; Esc puts back what was there.
    let before = head(&mut h);
    type_share(&mut h, "revisions", "12");
    key(&mut h, Key::Enter);
    h.run_steps(3);
    assert!(h.query_by_label_contains("whole number from 1 to 9").is_some());
    type_share(&mut h, "revisions", "5");
    key(&mut h, Key::Escape);
    h.run_steps(3);
    assert_eq!(head(&mut h), before);
    // A share is written when another page is opened too.
    type_share(&mut h, "revisions", "3");
    h.state_mut().open_settings(Section::Look);
    h.run_steps(3);
    assert!(order(&mut h).contains("revisions 3"), "{}", order(&mut h));

    // The logo's side and a switch, and Put back for the list: its order and its switches in one step, and not the logo.
    open_setting(&mut h, "front.cover.logo_side");
    click_key(&mut h, &format!("{}.front.cover.logo_side.right", page::VALUE));
    click_key(&mut h, &format!("{}.front.cover.notes", page::VALUE));
    assert!(!Block::Notes.on(&doc(&mut h)));
    let before = head(&mut h);
    click_key(&mut h, &format!("{}.{BLOCKS}", page::RESET));
    assert_eq!(head(&mut h), before + 1);
    let d = doc(&mut h);
    assert!(Block::Notes.on(&d) && !d.display().contains_key(BLOCKS));
    assert_eq!(d.display().get("front.cover.logo_side").map(String::as_str), Some("right"));
}

/// The symbol legend has a line of its own: nothing can be put beside it, and the first block has none above it.
#[test]
fn what_cannot_be_is_not_offered() {
    let (_tmp, mut h) = demo(None);
    open_setting(&mut h, BLOCKS);
    let there = |h: &H, control: &str, block: &str| h.query_by_id(&format!("{control}.{block}")).map(|n| !n.accesskit_node().is_disabled());
    for (control, block, want) in [
        (cover::UP, "notes", Some(false)),
        (cover::DOWN, "notes", Some(true)),
        (cover::DOWN, "structure_tags", Some(false)),
        (cover::BESIDE, "notes", None),
        (cover::BESIDE, "symbol_legend", None),
        (cover::SHARE, "symbol_legend", None),
        (cover::BESIDE, "revisions", Some(false)),
        (cover::BESIDE, "wire_colours", Some(true)),
    ] {
        assert_eq!(there(&h, control, block), want, "{control} of {block}");
    }
}

/// The tab, for a person to look at (written only when `ECAD_TESTER_SHOTS` names a folder).
#[test]
fn pictures_of_the_cover() {
    if crate::common::shots().is_none() {
        return;
    }
    let deltas = Deltas::default();
    let (_tmp, mut h) = demo(Some(deltas.clone()));
    for (wide, high) in [(1920.0, 1080.0), (1366.0, 768.0)] {
        h.set_size(vec2(wide, high));
        open_setting(&mut h, BLOCKS);
        crate::common::save_both(&mut h, &deltas, &format!("cover-{wide}-default"));
        for (key, value) in [(BLOCKS, "revisions 2, structure_tags 1; wire_colours 1, notes 2; symbol_legend"), ("front.cover.logo_side", "right")] {
            crate::common::run(&mut h, "setdefault", serde_json::json!({"key": key, "value": value}));
        }
        crate::common::run(&mut h, "setdefault", serde_json::json!({"key": "front.cover.structure_tags", "value": "yes"}));
        press(&mut h, cover::ROW, "revisions");
        for language in ["en", "de", "fr"] {
            h.state_mut().language_command(&format!("ui.language {language}"));
            h.run_steps(3);
            crate::common::save_both(&mut h, &deltas, &format!("cover-{wide}-other-order-{language}"));
        }
        h.state_mut().language_command("ui.language en");
        press(&mut h, cover::ROW, "revisions");
        for key in [BLOCKS, "front.cover.logo_side", "front.cover.structure_tags"] {
            crate::common::run(&mut h, "setdefault", serde_json::json!({"key": key, "reset": true}));
        }
    }
}
