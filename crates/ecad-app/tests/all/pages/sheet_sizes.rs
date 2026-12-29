//! The demo on every sheet size, either way up: what is drawn on a page is on its sheet, and the printed book has each page
//! at its own size. Pictures are written only when `ECAD_TESTER_SHOTS` names a folder.

use std::collections::BTreeSet;

use ecad_canvas::doc::{EntityKind, HAlign, entity_bounds};
use ecad_electrical::pages::frames;
use ecad_electrical::pages::generated::LAYER;
use ecad_engine::export::printbook;
use ecad_model::document::sheet;
use ecad_model::{GenKind, PageId, Word};
use serde_json::{Value, json};

use crate::common::get_by_key;
use crate::pages::project_panel::{Deltas, doc, shots, take};

type H = egui_kittest::Harness<'static, ecad_app::shell::app::App>;

fn run(h: &mut H, cmd: &str, params: Value) -> Value {
    h.state_mut().cad.run(cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"))
}

/// The sheets `pages` print on, and what is drawn off them or, on a generated page, in the title block.
fn printed(h: &mut H, pages: &[PageId]) -> (usize, Vec<String>) {
    let app = h.state_mut();
    let p = app.project().unwrap().clone();
    p.read(&mut app.cad.session, |p, _| {
        let doc = p.ledger.document();
        let reports = p.derived().page_reports(doc);
        let (d, sheets) = printbook::build(doc, pages, &BTreeSet::new(), 0.05, reports).unwrap();
        let mut off = Vec::new();
        for e in d.model.iter() {
            let mut b = entity_bounds(&d, e, 0);
            // The box of a text allows for the widest letters; a line along the sheet is as wide as the page fitted it.
            if let EntityKind::Text(t) = &e.kind
                && t.halign == HAlign::Left
                && t.rotation == 0.0
            {
                b.max.x = b.min.x + frames::wide(&t.value, t.height) * t.width_factor;
            }
            if b.is_empty() {
                continue;
            }
            let on = sheets.iter().find(|s| b.min.x > s.lo.x - 0.5 && b.max.x < s.hi.x + 0.5 && b.min.y > s.lo.y - 0.5 && b.max.y < s.hi.y + 0.5);
            let in_block = |s: &printbook::Sheet| {
                e.common.layer == LAYER && b.min.y < s.lo.y + sheet::margins_of(doc, s.page).bottom + sheet::keep_out(doc, s.page)
            };
            if on.is_none_or(in_block) {
                off.push(format!("{:?} {:?} {:.60}", b.min, b.max, format!("{:?}", e.kind)));
            }
        }
        (sheets.len(), off)
    })
    .unwrap()
}

/// The sizes a drawing area is narrow on, one of the ISO sizes that is not, and the largest US one.
const SIZES: [&str; 8] = ["A4", "A4 portrait", "A3 portrait", "Letter", "Letter portrait", "Legal portrait", "A2", "ANSI E"];

#[test]
fn every_kind_of_page_lies_on_its_sheet_at_every_size() {
    let (_tmp, mut h) = crate::wires::volt_drop::demo(Deltas::default());
    // A CPU and a coupler with their slots, on a network, so the PLC and network pages have content.
    crate::plc::iolist_on_the_demo::nodes(&mut h);
    let mut pages = Vec::new();
    for kind in GenKind::ALL {
        let page = match kind {
            ecad_model::GenKind::Report => json!({"report": "Wire list", "title": kind.title()}),
            _ => json!({"generated": kind.word(), "title": kind.title()}),
        };
        let v = run(&mut h, "newpage", page);
        pages.push((kind.word(), v["page"].as_str().and_then(PageId::parse).unwrap()));
    }
    let v = run(&mut h, "newpage", json!({"generated": "terminal_blocks", "style": "graphic", "title": "Strips"}));
    pages.push(("graphic strips", v["page"].as_str().and_then(PageId::parse).unwrap()));
    let out = shots();
    let mut wrong = Vec::new();
    for name in SIZES {
        for (kind, page) in &pages {
            run(&mut h, "pageprops", json!({"page": page.hex(), "sheet": name}));
            let off = printed(&mut h, &[*page]).1;
            if let Some(first) = off.first() {
                wrong.push(format!("{kind} on {name}: {} off it, such as {first}", off.len()));
            }
        }
        if let Some(out) = &out {
            let file = out.join(format!("sheets-{}.pdf", name.replace(' ', "-")));
            run(&mut h, "printbook", json!({"path": file, "colour": "colour"}));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

fn click(h: &mut H, id: &str) {
    get_by_key(h, id).click();
    h.run_steps(4);
}

/// The project's sheet is set upright and to a US size in Settings, a frame for an upright sheet is made in the title block
/// editor, and a page is drawn on each.
#[test]
fn a_sheet_size_is_chosen_in_settings_and_for_a_title_block() {
    use ecad_app::settings::Section;
    let deltas = Deltas::default();
    let (_tmp, mut h) = crate::wires::volt_drop::demo(deltas.clone());
    for (shown, stored) in [("A4 portrait", (210, 297, 4, 6)), ("Letter", (279, 216, 6, 4))] {
        h.state_mut().open_settings(Section::Sheet);
        h.run_steps(4);
        click(&mut h, "ecad.projectprops.size");
        if shown == "Letter" {
            let _ = take(&h, &deltas, "sheet-sizes-list.png");
        }
        click(&mut h, shown);
        if shown == "A4 portrait" {
            let _ = take(&h, &deltas, "sheet-sizes-settings.png");
        }
        click(&mut h, "ecad.projectprops.ok");
        let s = doc(&mut h).settings().sheet();
        assert_eq!((s.width, s.height, s.columns, s.rows), stored, "{shown}");
        assert_eq!(s.preset_name(), Some(shown));

        let page = run(&mut h, "newpage", json!({"title": format!("Pump on {shown}")}))["page"].clone();
        for (symbol, at) in [("mcb1", [60, 180]), ("coil", [60, 100]), ("lamp", [110, 100])] {
            run(&mut h, "place", json!({"symbol": symbol, "at": at}));
        }
        run(&mut h, "text", json!({"at": [120, 180], "text": "Drawn at full size", "height": 3.5}));
        if let Some(out) = shots() {
            let number = doc(&mut h).pages()[&PageId::parse(page.as_str().unwrap()).unwrap()].number.as_ref().unwrap().to_string();
            let file = out.join(format!("sheet-drawn-{}.pdf", shown.replace(' ', "-")));
            run(&mut h, "printbook", json!({"path": file, "scope": {"pages": number}, "colour": "colour"}));
        }
    }

    h.state_mut().open_title_blocks(None);
    h.run_steps(4);
    click(&mut h, ecad_app::title_blocks::list::NEW);
    click(&mut h, ecad_app::title_blocks::new::PAPER);
    click(&mut h, "A4 portrait");
    click(&mut h, ecad_app::title_blocks::new::CREATE);
    let _ = take(&h, &deltas, "sheet-sizes-title-block.png");
    let d = doc(&mut h);
    let rows = ecad_app::title_blocks::read_rows(&d);
    let made = rows.iter().find(|r| r.layer == ecad_model::registry::styles::Layer::Project).unwrap();
    assert!(made.line.starts_with("A4 portrait"), "{}", made.line);
    assert!((made.layout.size.0 - 190.0).abs() < 1e-9, "{:?}", made.layout.size);
}
