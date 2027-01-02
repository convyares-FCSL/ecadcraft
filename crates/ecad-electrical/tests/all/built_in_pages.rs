//! Every sheet, paper, line pattern, scale and report that the program brings, and the sizes it offers, held to `built_in_pages.txt`: a line
//! for each, as the program gives it. A default value that has a row in Settings is in the record of `ecad-drawing-style`.

use ecad_electrical::panel::underlay::scales;
use ecad_electrical::plc::testsheet::signed_by;
use ecad_electrical::styles::wire::{dashes_of, offered_thicknesses};
use ecad_electrical::title_blocks::text_sizes;
use ecad_model::document::papers::{Preset, presets};
use ecad_model::document::sheet::{Margins, margins_text, paper_for, paper_media, paper_mm};
use ecad_model::objects::report::{all_ready_made, in_a_release, ready_made, shipped_name};
use ecad_model::palette::{line, wire};
use ecad_model::{Document, SheetSpec};

fn now() -> Vec<String> {
    let (doc, mut out) = (Document::default(), Vec::new());
    for Preset { name, .. } in presets() {
        let s = SheetSpec::preset(name).unwrap();
        let paper = s.size_name();
        out.push(format!("sheet {name} {s:?} | {} | {} | {:?} {}", s.text(), s.summary(), paper_mm(&paper), paper_media(&paper)));
    }
    for typed in ["a3", "ansi a", "ANSI B portrait", "ansi d", "594x420", "600x400", "297x210 4x4 letters", "letter landscape", "B4"] {
        out.push(format!("sheet typed {typed:?}: {:?}", SheetSpec::parse(typed).map(|s| s.text())));
    }
    for (w, h) in [(297.0, 210.0), (279.0, 216.0), (216.0, 356.0), (432.0, 279.0), (300.0, 200.0), (210.5, 297.4), (1118.0, 864.0), (900.0, 600.0)] {
        out.push(format!("paper for {w} x {h}: {:?}", paper_for(w, h)));
    }
    out.push(format!("no such paper {:?} {}", paper_mm("B4"), paper_media("B4")));
    out.push(format!(
        "margins {} | {} | title block {}",
        margins_text(&Margins::default()),
        Margins::default().left,
        ecad_model::document::sheet::title_block_height()
    ));
    out.push(format!("scales of a drawing under a page {:?}", scales(&doc)));
    out.push(format!("text sizes {:?}", text_sizes(&doc)));
    out.push(format!("thicknesses {:?}", offered_thicknesses(&doc)));
    out.push(format!("signed by {:?}", signed_by(&doc)));
    out.push(format!("dashed {:?}", dashes_of(&doc, line::DASHED).unwrap()));
    out.push(format!("dash-dot {:?}", dashes_of(&doc, line::DASHDOT).unwrap()));
    out.push(format!("busbar {:?}", dashes_of(&doc, wire::BUSBAR_LINETYPE).unwrap()));
    for id in all_ready_made() {
        let name = shipped_name(id).unwrap();
        let (released, report) = (in_a_release(id), serde_json::to_string(&ready_made(id).unwrap()).unwrap());
        out.push(format!("report {} {name:?} | released {released} | {report}", id.0));
    }
    out
}

#[test]
fn every_built_in_sheet_and_report_is_what_the_record_says() {
    let now = now();
    let record: Vec<&str> = include_str!("built_in_pages.txt").lines().collect();
    let changed: Vec<String> = now.iter().zip(&record).filter(|(n, r)| n != *r).map(|(n, r)| format!("  is  {n}\n  was {r}")).collect();
    assert!(changed.is_empty(), "changed; if it is meant, put the new line in built_in_pages.txt:\n{}", changed.join("\n"));
    assert_eq!(now.len(), record.len(), "one line for each:\n{}", now.join("\n"));
}
