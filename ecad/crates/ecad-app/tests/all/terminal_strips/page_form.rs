//! The demo's graphic strip page, as a technician reads it: a cable on the side its cores land on, each core named by
//! its colour, PE in green and yellow with its text in ink, an end plate only where the strip stores one, and a long
//! strip running onto further sheets without splitting a position. (See `docs/user/terminal-strips.md`, "Strip
//! pages".) The tests check what is drawn and where it is relative to the strip, never the layout's numbers.

use cadcraft_engine::doc::{EntityKind, color::Color};
use ecad_model::PageId;
use serde_json::json;

use crate::shell::on_the_demo::{H, demo};

/// A text drawn on the shown sheet: its value and its anchor's height on the paper.
struct Drawn {
    value: String,
    y: f64,
}

/// The texts on the sheet shown.
fn texts(h: &H) -> Vec<Drawn> {
    let Ok(d) = h.state().cad.session.doc() else { return Vec::new() };
    d.model
        .iter()
        .filter_map(|e| match &e.kind {
            EntityKind::Text(t) => Some(Drawn { value: t.value.clone(), y: t.align_pt.unwrap_or(t.insert).y }),
            _ => None,
        })
        .collect()
}

/// The colour indexes of the lines on the sheet shown, and whether any text has a colour of its own.
fn colours(h: &H) -> (Vec<u8>, bool) {
    let Ok(d) = h.state().cad.session.doc() else { return (Vec::new(), false) };
    let lines = d.model.iter().filter(|e| matches!(e.kind, EntityKind::Line(_))).filter_map(|e| match e.common.color {
        Color::Index(i) => Some(i),
        _ => None,
    });
    // The strip's own texts (the frame's are the frame style's colour).
    let text = d.model.iter().any(|e| {
        e.common.layer == ecad_electrical::pages::generated::LAYER
            && matches!(e.kind, EntityKind::Text(_))
            && matches!(e.common.color, Color::Index(_))
    });
    (lines.collect(), text)
}

/// The demo with a new graphic strip page; the page.
fn strip_page(tag: &str) -> (H, std::path::PathBuf, PageId) {
    let (mut h, dir, _) = demo(tag);
    h.state_mut().panel_action(ecad_app::pages::project_panel::Action::NewStripPage);
    h.run_steps(6);
    let page = *crate::pages::project_panel::doc(&mut h).page_order().last().expect("the strip page");
    (h, dir, page)
}

/// Show the sheet of `page` that draws strip `strip` (its tag); `None` when no sheet does.
fn show_strip(h: &mut H, page: PageId, strip: &str) -> Option<usize> {
    for i in 0..8 {
        h.state_mut().show_page(page).ok()?;
        if !h.state_mut().show_sheet(page, i) && i > 0 {
            return None;
        }
        h.run_steps(4);
        if texts(h).iter().any(|t| t.value == strip) {
            return Some(i);
        }
    }
    None
}

/// -W01 lands on -X02's clamp 1 (from the panel), and -X02's clamp 2 goes on as plain wires: the cable's tag is drawn
/// above the strip, never below it, and -X01 (no cable) has no cable box.
#[test]
fn a_cable_is_drawn_on_the_clamp_its_cores_land_on() {
    let (mut h, dir, page) = strip_page("strip-cable-side");
    show_strip(&mut h, page, "-X02").expect("-X02's sheet");
    let t = texts(&h);
    let band = t.iter().find(|t| t.value == "-X02").map(|t| t.y).expect("the strip's tag");
    let cable: Vec<f64> = t.iter().filter(|t| t.value.starts_with("-W01")).map(|t| t.y).collect();
    assert!(!cable.is_empty(), "-W01's box is drawn");
    assert!(cable.iter().all(|y| *y > band), "above the strip, on clamp 1's side: {cable:?} vs {band}");
    show_strip(&mut h, page, "-X01").expect("-X01's sheet");
    assert!(!texts(&h).iter().any(|t| t.value.starts_with("-W01")), "no cable on -X01");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Each of -W01's cores at -X02 is named by its colour, from its cable type in core order.
#[test]
fn each_core_lead_names_its_core_colour() {
    let (mut h, dir, page) = strip_page("strip-core-colours");
    let d = crate::pages::project_panel::doc(&mut h);
    let w01 = d.cables_tagged("-W01")[0];
    let cable = &d.cables()[&w01];
    let type_colours = ecad_electrical::styles::cable::core_colours(&d, w01);
    let landed: Vec<String> = cable
        .cores
        .iter()
        .enumerate()
        .filter(|(_, m)| m.wire().is_some())
        .filter_map(|(i, m)| ecad_electrical::cables::words::core_colour(m.label_str().unwrap_or(""), i, &type_colours))
        .collect();
    assert!(!landed.is_empty(), "-W01's type names its cores' colours");
    show_strip(&mut h, page, "-X02").expect("-X02's sheet");
    let t = texts(&h);
    for c in &landed {
        assert!(t.iter().any(|x| &x.value == c), "{c} is drawn: {:?}", t.iter().map(|x| &x.value).collect::<Vec<_>>());
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// -X01's PE position is drawn in green and yellow; every text stays in ink.
#[test]
fn a_pe_position_is_green_and_yellow_and_its_text_is_ink() {
    let (mut h, dir, page) = strip_page("strip-pe");
    show_strip(&mut h, page, "-X01").expect("-X01's sheet");
    let (lines, coloured_text) = colours(&h);
    assert!(lines.contains(&3) && lines.contains(&2), "green and yellow strokes: {lines:?}");
    assert!(!coloured_text, "text in ink");
    show_strip(&mut h, page, "-X02").expect("-X02's sheet");
    assert!(!colours(&h).0.contains(&3), "-X02 has no PE position, so no green");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The strip page as Print Book prints it: in colour PE keeps its green and yellow (the yellow is no missing-value mark
/// to leave out); in mono the green stripes print in ink as a hatch and the yellow ones are left out.
#[test]
fn a_pe_position_prints_green_and_yellow_in_colour_and_hatched_in_mono() {
    use ecad_electrical::terminal_strips::pages::{PE_LAYER, PE_SECOND_LAYER};
    let (mut h, dir, page) = strip_page("strip-pe-print");
    let d = crate::pages::project_panel::doc(&mut h);
    let reports = ecad_electrical::reports::kept::ReportModels::build_with(&d, &ecad_engine::styles::draw::LOOK);
    let print = |colour: bool| {
        let (drawing, _) =
            ecad_engine::export::printbook::build_in(&d, &[page], &Default::default(), 0.01, Some(&reports), false, colour).expect("the page prints");
        let on = |layer: &str| drawing.model.iter().filter(|e| e.common.layer == layer).map(|e| e.common.color).collect::<Vec<_>>();
        (on(PE_LAYER), on(PE_SECOND_LAYER))
    };
    let (green, yellow) = print(true);
    assert!(!green.is_empty() && green.iter().all(|c| *c == Color::Index(3)), "green prints green: {green:?}");
    assert!(!yellow.is_empty() && yellow.iter().all(|c| *c == Color::Index(2)), "yellow prints yellow: {yellow:?}");
    let (green, yellow) = print(false);
    assert!(!green.is_empty() && green.iter().all(|c| *c == Color::Index(7)), "mono: the green stripes in ink: {green:?}");
    assert!(yellow.is_empty(), "mono: no yellow stripes");
    let _ = std::fs::remove_dir_all(&dir);
}

/// An end plate is drawn only once the strip stores one: storing it adds to the sheet, taking it away restores it.
#[test]
fn an_end_plate_is_drawn_only_where_the_strip_stores_one() {
    let (mut h, dir, page) = strip_page("strip-end-plate");
    let count = |h: &H| h.state().cad.session.doc().map_or(0, |d| d.model.iter().count());
    show_strip(&mut h, page, "-X01").expect("-X01's sheet");
    let without = count(&h);
    let x01 = crate::pages::project_panel::doc(&mut h).components_tagged("-X01")[0].hex();
    let run = |h: &mut H, items: &str| {
        h.state_mut().cad.session.execute("accessory", &json!({"strip": x01, "at": "end", "items": items})).expect("accessory");
        h.run_steps(6);
    };
    run(&mut h, "end_plate");
    show_strip(&mut h, page, "-X01").expect("-X01's sheet");
    let with = count(&h);
    assert!(with > without, "the end plate is drawn: {with} vs {without}");
    run(&mut h, "");
    show_strip(&mut h, page, "-X01").expect("-X01's sheet");
    assert_eq!(count(&h), without, "taken away, the sheet is as it was");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A strip too long for one sheet runs onto further sheets, and each position is on exactly one of them.
#[test]
fn a_long_strip_runs_onto_further_sheets_and_never_splits_a_position() {
    let (mut h, dir, page) = strip_page("strip-pages");
    let x01 = crate::pages::project_panel::doc(&mut h).components_tagged("-X01")[0].hex();
    h.state_mut().cad.session.execute("setprop", &json!({"device": x01, "key": "terminal_blocks", "value": "60"})).expect("60 positions");
    h.run_steps(6);
    let mut seen: Vec<String> = Vec::new();
    let mut sheets = 0;
    for i in 0..8 {
        h.state_mut().show_page(page).expect("the page");
        if !h.state_mut().show_sheet(page, i) {
            break;
        }
        h.run_steps(4);
        let t = texts(&h);
        if !t.iter().any(|x| x.value == "-X01") {
            continue;
        }
        sheets += 1;
        // A position's label is its number alone, on the band's centre line with the strip's tag.
        let band = t.iter().find(|x| x.value == "-X01").map(|x| x.y).unwrap_or_default();
        seen.extend(
            t.into_iter()
                .filter(|x| (x.y - band).abs() < 0.01 && !x.value.is_empty() && x.value.chars().all(|c| c.is_ascii_digit()))
                .map(|x| x.value),
        );
    }
    assert!(sheets > 1, "-X01 runs onto further sheets");
    let mut unique = seen.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), seen.len(), "no position on two sheets");
    assert!(unique.len() >= 60, "every position is drawn: {}", unique.len());
    let _ = std::fs::remove_dir_all(&dir);
}

/// End devices are off by default (the targets' text only). On for the project, -X01's neighbours going to -Q01 share
/// one box with -Q01's tag, the others one each; set off on this page alone, the page shows none again.
#[test]
fn neighbours_to_one_end_device_share_one_box_and_the_page_can_turn_it_off() {
    let (mut h, dir, page) = strip_page("strip-end-devices");
    let set = |h: &mut H, level: &str, value: &str| {
        let mut p = json!({"key": "strippage.end_devices", "level": level, "value": value});
        if level == "page" {
            p["page"] = json!(page.hex());
        }
        h.state_mut().cad.session.execute("setdefault", &p).expect("setdefault");
        h.run_steps(6);
    };
    let boxes = |h: &mut H, tag: &str| {
        show_strip(h, page, "-X01").expect("-X01's sheet");
        texts(h).iter().filter(|t| t.value == tag).count()
    };
    let d = crate::pages::project_panel::doc(&mut h);
    let x01 = d.components_tagged("-X01")[0];
    // How many of -X01's positions go to -Q01, from the strip's own plan.
    let to_q01 = {
        let q01 = d.components_tagged("-Q01")[0];
        let w = |w| d.wires().get(&w).map(|x| x.ends.iter().any(|t| d.connection_points().get(t).and_then(|p| p.device()) == Some(q01)));
        d.connection_points_of(x01).filter(|(t, _)| d.wires().iter().any(|(id, x)| x.ends.contains(t) && w(*id) == Some(true))).count()
    };
    assert!(to_q01 > 1, "the demo's -X01 has neighbours going to -Q01");
    assert_eq!(boxes(&mut h, "-Q01"), 0, "off by default");
    set(&mut h, "project", "yes");
    assert_eq!(boxes(&mut h, "-Q01"), 1, "the {to_q01} neighbours to -Q01 share one box");
    assert_eq!(boxes(&mut h, "-Q02"), 1, "-Q02 has its own");
    set(&mut h, "page", "no");
    assert_eq!(boxes(&mut h, "-Q01"), 0, "this page turns it off");
    let _ = std::fs::remove_dir_all(&dir);
}
