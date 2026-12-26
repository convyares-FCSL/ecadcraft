//! Every sign ECAD prints on a page is in the font it is printed in: one the font lacks prints as an empty box.

use crate::canvas::mouse::{doc, harness_with};
use crate::checks::ui::demo_file;
use ecad_canvas::doc::EntityKind;
use ecad_canvas::fonts::TextFont;
use ecad_electrical::terminal_strips::accessories::Acc;
use ecad_model::objects::devices::GapItem;
use ecad_model::{DeviceType, GenKind, Word};
use serde_json::json;
use std::collections::BTreeSet;

/// The demo with a page of every kind ECAD draws itself, a strip that has every accessory, bars and a wire bridge among
/// them, printed under each UI language.
#[test]
fn every_sign_on_the_demos_printed_pages_is_in_its_font() {
    for language in ["en", "fr", "de"] {
        let tmp = tempfile::Builder::new().prefix("ecad-printed-signs-").tempdir().unwrap();
        let path = demo_file(tmp.path());
        let mut h = harness_with(None);
        h.state_mut().language_command(&format!("ui.language {language}"));
        h.state_mut().close_project();
        h.run_steps(2);
        h.state_mut().open_project(&path).unwrap();
        h.run_steps(3);
        let d = doc(&mut h);
        let strips: Vec<_> = d.devices().iter().filter(|(_, x)| matches!(x.device_type, DeviceType::TerminalStrip(_))).map(|(id, _)| *id).collect();
        let mut run = |id: &str, v: serde_json::Value| h.state_mut().cad.run(id, v.clone()).unwrap_or_else(|e| panic!("{id} {v}: {e}"));
        let x01 = d.components_tagged("-X01")[0];
        let every: Vec<&str> = GapItem::BUILT_IN.iter().map(|(_, word)| *word).collect();
        run("accessory", json!({"strip": x01, "at": "1", "add": every}));
        run("accessory", json!({"strip": x01, "at": "1", "on": true, "add": [Acc::Marker.to_string()]}));
        run("jumperbar", json!({"strip": x01, "positions": "1-2"}));
        run("partline", json!({"device": d.components_tagged("-K01")[0], "add": {"manufacturer_part_no": "AB-1NO", "description": "Aux block 1NO"}}));
        let motor = d.devices().iter().find(|(_, x)| matches!(x.device_type, DeviceType::Motor(_))).map(|(id, _)| *id).expect("a motor");
        run("setprop", json!({"device": motor, "key": "rating", "value": "7.5 kW, 400 V, cos phi 0.85"}));
        for kind in GenKind::ALL.iter().copied() {
            for style in ["table", "graphic"] {
                if style == "table" || kind == GenKind::TerminalBlocks {
                    let mut page = if kind == GenKind::Report { json!({"report": "Wire list"}) } else { json!({"generated": kind.word()}) };
                    if kind == GenKind::TerminalBlocks {
                        page["style"] = json!(style);
                    }
                    run("newpage", page);
                }
            }
        }
        for s in &strips {
            run("newpage", json!({"generated": "terminal_blocks", "strip": s.hex()}));
        }
        h.run_steps(3);
        let d = doc(&mut h);
        let reports = ecad_electrical::reports::kept::ReportModels::build_with(&d, &ecad_engine::styles::draw::LOOK);
        let (drawing, _) =
            ecad_engine::export::printbook::build_in(&d, d.page_order(), &Default::default(), 0.01, Some(&reports), false, true).unwrap();
        let mut seen = 0;
        let mut missing = BTreeSet::new();
        for e in drawing.model.iter().chain(drawing.blocks.values().flat_map(|b| b.entities.iter())) {
            let EntityKind::Text(t) = &e.kind else { continue };
            seen += 1;
            let style = drawing.text_styles.iter().find(|s| s.name.eq_ignore_ascii_case(&t.style)).unwrap_or_else(|| panic!("style {}", t.style));
            let font = TextFont::resolve(&style.font);
            missing.extend(t.value.chars().filter(|c| font.has_glyph(*c) != Some(true)).map(|c| (c, t.value.clone())));
        }
        assert!(seen > 100, "the pages have texts");
        assert!(missing.is_empty(), "{language}: {missing:#?}");
    }
}
