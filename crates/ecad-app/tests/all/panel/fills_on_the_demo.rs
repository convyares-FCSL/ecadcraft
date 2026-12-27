//! The fill of a trunking run and a cut-out in Properties on a panel layout page of the demo project: one picked has it in its section,
//! several have one for them all. Pictures, the PDFs and the DXF are written only when `ECAD_TESTER_SHOTS` names a folder.

use ecad_app::inspector::panel_page::{CUTOUT, SEVERAL, TRUNKING};
use ecad_app::inspector::section_name;
use ecad_app::inspector::shapes as ids;
use ecad_app::shell::app::App;
use ecad_app::shell::cards::Card;
use ecad_engine::panel::draw::PanelObject;
use ecad_model::{Color, FillPattern, ItemFill, ItemLook, PageId, PageKind, PanelItemId, ShapeFill};
use egui_kittest::Harness;
use serde_json::{Value, json};

use crate::common::ById;
use crate::pages::project_panel::{Deltas, doc, head, shots, take};

type H = Harness<'static, App>;

fn run(h: &mut H, cmd: &str, p: Value) -> Value {
    let v = h.state_mut().cad.run(cmd, p.clone()).unwrap_or_else(|e| panic!("{cmd} {p}: {e}"));
    h.run_steps(2);
    v
}

fn pick(h: &mut H, page: PageId, items: &[PanelItemId]) {
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    let of = |i: &PanelItemId| PanelObject::Item(*i);
    let handles = p.read(&mut t.cad.session, |p, _| items.iter().flat_map(|i| p.pages[&page].map.panel_handles(of(i))).collect::<Vec<_>>()).unwrap();
    t.cad.session.set_selection(handles);
    h.run_steps(4);
}

fn press(h: &mut H, id: &str) {
    h.get_by_id(id).click();
    h.run_steps(4);
}

fn look(h: &mut H, page: PageId, id: PanelItemId) -> ItemLook {
    doc(h).pages()[&page].panel_looks.get(&id).copied().unwrap_or_default()
}

/// The PDF of the page in black and in colour, when pictures are asked for.
fn print(h: &mut H, name: &str) {
    let Some(to) = shots() else { return };
    for colour in ["mono", "colour"] {
        run(h, "printbook", json!({"path": to.join(format!("{name}-{colour}.pdf")), "scope": {"pages": "300"}, "colour": colour}));
    }
}

#[test]
fn a_trunking_run_and_a_cut_out_are_filled_in_properties_and_put_in_front() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = crate::wires::volt_drop::demo(deltas.clone());
    let d = doc(&mut h);
    let page = *d.page_order().iter().find(|p| matches!(d.pages()[p].kind, PageKind::PanelLayout { .. })).unwrap();
    run(&mut h, "pageprops", json!({"page": page.hex(), "number": "300"}));
    h.state_mut().show_page(page).unwrap();
    h.state_mut().fit_sheet();
    let e = d.pages()[&page].kind.enclosure().unwrap();
    let location = d.project().locations.iter().find(|l| l.id == d.enclosures()[&e].location).unwrap().tag.to_string();
    // One run on its own, one upright, and one that the devices of a rail stand on.
    let on_a_rail = d.representations().values().find_map(|r| r.form.footprint().filter(|f| f.rail.is_some())).expect("a device on a rail");
    let runs: Vec<PanelItemId> = [
        json!({"from": [20, 330], "length": 440, "size": "40x60"}),
        json!({"from": [490, 20], "length": 690, "size": "60x80", "axis": "vertical"}),
        json!({"from": [20, on_a_rail.at.y.0], "length": 440, "size": "60x80"}),
    ]
    .into_iter()
    .map(|mut p| {
        p["location"] = json!(location);
        PanelItemId::parse(run(&mut h, "trunking", p)["item"].as_str().unwrap()).unwrap()
    })
    .collect();
    let cut = run(&mut h, "cutout", json!({"location": location, "face": "plate", "at": [265, 90], "size": "160x90"}));
    let cut = PanelItemId::parse(cut["item"].as_str().unwrap()).unwrap();
    h.state_mut().open_card(Card::Page);

    // One run: in its own section, hatched until something else is picked.
    pick(&mut h, page, &runs[..1]);
    assert!(h.query_by_id(&section_name(TRUNKING)).is_some(), "the Trunking section");
    let before = head(&mut h);
    press(&mut h, &format!("{}.solid", ids::FILL));
    let grey = ItemFill::Own(ShapeFill { pattern: FillPattern::Solid, color: Color::Rgb(0xD9_D9D9) });
    assert_eq!((look(&mut h, page, runs[0]).fill, head(&mut h)), (grey, before + 1));
    let _ = take(&h, &deltas, "1-one-run-solid.png");
    press(&mut h, &format!("{}.lines", ids::FILL));
    crate::common::get_by_key(&h, ids::SPACING).focus();
    h.run_steps(1);
    h.key_press_modifiers(eframe::egui::Modifiers::COMMAND, eframe::egui::Key::A);
    crate::common::get_by_key(&h, ids::SPACING).type_text("1.5");
    h.run_steps(1);
    h.key_press(eframe::egui::Key::Enter);
    h.run_steps(4);
    let fill = look(&mut h, page, runs[0]).fill;
    assert!(matches!(fill, ItemFill::Own(ShapeFill { pattern: FillPattern::Lines { spacing }, .. }) if spacing == 1.5), "{fill:?}");
    press(&mut h, &format!("{}.hatched", ids::FILL));
    assert_eq!(look(&mut h, page, runs[0]), ItemLook::default());

    // A cut-out has no hatch to go back to.
    pick(&mut h, page, &[cut]);
    assert!(h.query_by_id(&section_name(CUTOUT)).is_some() && h.query_by_id(&format!("{}.hatched", ids::FILL)).is_none());
    press(&mut h, &format!("{}.dots", ids::FILL));
    assert!(matches!(look(&mut h, page, cut).fill, ItemFill::Own(ShapeFill { pattern: FillPattern::Dots { .. }, .. })));
    let _ = take(&h, &deltas, "2-cut-out-dots.png");

    // Every run at once.
    pick(&mut h, page, &runs);
    assert!(h.query_by_id(&section_name(SEVERAL)).is_some(), "the section of several");
    let before = head(&mut h);
    press(&mut h, &format!("{}.solid", ids::FILL));
    assert_eq!(head(&mut h), before + 1, "one step");
    assert!(runs.iter().all(|r| look(&mut h, page, *r).fill == grey));
    let _ = take(&h, &deltas, "3-every-run-solid.png");
    print(&mut h, "solid");
    press(&mut h, ids::FRONT);
    assert!(runs.iter().all(|r| look(&mut h, page, *r).order > 0));
    let _ = take(&h, &deltas, "4-in-front.png");
    print(&mut h, "in-front");
    // The fills as they look with none of them selected.
    pick(&mut h, page, &[cut]);
    let _ = take(&h, &deltas, "4-in-front-not-selected.png");
    pick(&mut h, page, &runs);
    if let Some(to) = shots() {
        run(&mut h, "exportdxf", json!({"scope": {"pages": "300"}, "folder": to.join("dxf")}));
    }
    press(&mut h, ids::BACK);
    assert!(runs.iter().all(|r| look(&mut h, page, *r).order < 0));
    for fill in ["lines", "dots", "none"] {
        press(&mut h, &format!("{}.{fill}", ids::FILL));
        print(&mut h, fill);
    }
    let _ = take(&h, &deltas, "5-none.png");
    assert!(runs.iter().all(|r| look(&mut h, page, *r).fill == ItemFill::None));
}
