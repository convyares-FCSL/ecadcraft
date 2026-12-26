//! The card of the shapes picked on a page: a click fills them and puts them in front of the drawing or behind it. Pictures and
//! the PDF are written only when `ECAD_TESTER_SHOTS` names a folder.

use ecad_app::inspector::shapes as ids;
use ecad_app::shell::app::App;
use ecad_canvas::geom::Vec2;
use ecad_model::{Color, FillPattern, Item, ItemKind, PageId, Primitive};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::{Value, json};

use crate::common::ById;
use crate::pages::project_panel::{Deltas, doc, take};

type H = Harness<'static, App>;

fn run(h: &mut H, cmd: &str, params: Value) -> Value {
    let v = h.state_mut().cad.run(cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"));
    h.run_steps(2);
    v
}

/// The circles on `page`, from left to right.
fn circles(h: &mut H, page: PageId) -> Vec<Item> {
    let d = doc(h);
    let mut all: Vec<(f64, Item)> = d
        .items_on(page)
        .filter_map(|(_, i)| if let ItemKind::Primitive(Primitive::Circle { center, .. }) = &i.kind { Some((center.x, i.clone())) } else { None })
        .collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all.into_iter().map(|c| c.1).collect()
}

fn pick(h: &mut H, x: f64, y: f64) {
    let at = h.state().cad.canvas.xf.unwrap().to_screen(Vec2::new(x, y));
    crate::common::click(h, at);
    h.run_steps(4);
}

fn press(h: &mut H, id: &str) {
    h.get_by_id(id).click();
    h.run_steps(4);
}

#[test]
fn the_card_of_a_picked_shape_fills_it_and_puts_it_in_front_or_behind() {
    let deltas = Deltas::default();
    let (_tmp, mut h) = crate::wires::volt_drop::demo(deltas.clone());
    let page = run(&mut h, "newpage", json!({"title": "Fills"}))["page"].as_str().and_then(PageId::parse).unwrap();
    h.state_mut().show_page(page).unwrap();
    for (n, x) in [80.0, 130.0, 180.0, 230.0].into_iter().enumerate() {
        run(&mut h, "place", json!({"symbol": "coil", "at": [x, 150]}));
        run(&mut h, "line", json!({"points": [[x - 25.0, 140], [x + 25.0, 140]]}));
        run(&mut h, "circle", json!({"center": [x, 150], "radius": 18 + n}));
    }
    h.state_mut().open_card(ecad_app::shell::cards::Card::Device);
    let fill = |h: &mut H, n: usize| circles(h, page)[n].fill;

    pick(&mut h, 80.0, 168.0);
    press(&mut h, &format!("{}.solid", ids::FILL));
    assert_eq!(fill(&mut h, 0).map(|f| (f.pattern, f.color)), Some((FillPattern::Solid, Color::Rgb(0xD9_D9D9))));
    pick(&mut h, 130.0, 169.0);
    press(&mut h, &format!("{}.lines", ids::FILL));
    pick(&mut h, 180.0, 170.0);
    press(&mut h, &format!("{}.dots", ids::FILL));
    assert_eq!(fill(&mut h, 2).map(|f| f.pattern), Some(FillPattern::Dots { spacing: 2.5 }));

    // The last one covers the coil in it, until it is sent back.
    pick(&mut h, 230.0, 171.0);
    press(&mut h, &format!("{}.solid", ids::FILL));
    press(&mut h, ids::COLOUR);
    h.get_by_label("Yellow").click();
    h.run_steps(4);
    assert_eq!(fill(&mut h, 3).map(|f| f.color), Some(Color::Rgb(0xFF_D500)));
    press(&mut h, ids::FRONT);
    assert!(circles(&mut h, page)[3].order > 0);
    let _ = take(&h, &deltas, "fills-page.png");
    if let Some(dir) = std::env::var_os("ECAD_TESTER_SHOTS") {
        let to = std::path::Path::new(&dir);
        let number = doc(&mut h).pages()[&page].number.as_ref().unwrap().to_string();
        run(&mut h, "printbook", json!({"path": to.join("fills.pdf"), "scope": {"pages": number}, "colour": "colour"}));
        run(&mut h, "exportdxf", json!({"scope": {"pages": number}, "folder": to.join("fills-dxf")}));
    }
    press(&mut h, ids::BACK);
    assert!(circles(&mut h, page)[3].order < 0);
}
