//! On the demo project, a slot's Properties in German and French: a pinned start, a slot in no node, and what another PLC type
//! does, which the languages test of every tab does not open (docs/user/plc.md).

use super::counts_on_the_demo::{H, demo, node, pick, run, slot};
use crate::canvas::mouse::Deltas;
use crate::common::ById;
use ecad_app::text;
use ecad_electrical::plc::node::{SlotKind, article_said, change_said, slot_types};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

const TYPE: &str = "ecad.plc.slot.editor.type";

#[test]
fn a_slots_card_says_its_start_and_another_type_in_the_language_shown() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let n = node(h, "plccpu", 8);
    let a = slot(h, &n, "plcdi", 8);
    run(h, "plcaddress", json!({"slot": a.hex(), "input_start": 20})).unwrap();
    pick(h, n);
    h.get_by_id("ecad.plc.tile.1").click();
    h.run_steps(6);
    for (language, pinned, asked) in [
        ("de", "fest", "in AO-Steckplatz \u{e4}ndern? Seine Kan\u{e4}le werden Analogausg\u{e4}nge (bisher Digitaleing\u{e4}nge)"),
        ("fr", "fixe", "en emplacement de sorties analogiques\u{a0}? Ses voies deviennent des sorties analogiques (avant"),
    ] {
        h.state_mut().language_command(&format!("ui.language {language}"));
        h.run_steps(6);
        assert!(painted(h, pinned), "{language}: the start is said to be typed");
        assert!(!painted(h, "pinned"), "{language}");
        h.get_by_id(TYPE).click();
        h.run_steps(6);
        h.get_by_id(&format!("{TYPE}.AO")).click();
        h.run_steps(6);
        let words = said_with(h, "8 ").join("\n").replace('\u{202f}', "\u{a0}").replace(" ?", "\u{a0}?");
        assert!(words.contains(asked), "{language}: {words}");
        h.get_by_label(text::scope(language, || text::by_id("agent.undo_session.cancel"))).click();
        h.run_steps(6);
    }
}

/// Whether `words` is painted, as a text of its own.
fn painted(h: &H, words: &str) -> bool {
    h.output().shapes.iter().any(|c| matches!(&c.shape, eframe::egui::Shape::Text(t) if t.galley.text() == words))
}

/// The labels on the screen that hold `part`.
fn said_with(h: &H, part: &str) -> Vec<String> {
    let all = h.query_all_by_label_contains(part);
    all.filter_map(|n| n.accesskit_node().label().or_else(|| n.accesskit_node().value())).collect()
}

/// Every pair of types, with no channel, one and several: no sentence and no noun of it is left in English.
#[test]
fn what_another_type_does_has_words_in_german_and_french() {
    let kinds: Vec<SlotKind> = slot_types().into_iter().map(|(.., t)| SlotKind::of_stated(&t)).collect();
    for language in ["de", "fr"] {
        text::scope(language, || {
            for to in &kinds {
                // An IO-Link master, a CPU: the same name in German.
                let noun = text::said(&article_said(*to));
                assert!(!noun.starts_with("a ") && !noun.starts_with("an ") && !noun.contains("slot"), "{language}: {noun}");
                for from in &kinds {
                    for n in [None, Some(1), Some(8)] {
                        let said = change_said(*from, *to, n);
                        let shown = text::said(&said);
                        let left = ["channel", "slot", " its ", " none", "inputs", "outputs"].into_iter().find(|w| shown.contains(w));
                        assert!(shown != said.english() && left.is_none(), "{language}: {shown}");
                    }
                }
            }
        });
    }
}
