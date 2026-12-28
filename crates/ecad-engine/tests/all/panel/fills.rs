//! The fill of trunking runs and cut-outs on a panel layout page and which lie on top: on that page only, over and under what else is on
//! the panel, with every text on a blank patch; copied, deleted, undone, in the project's file and in a DXF.

use ecad_canvas::doc::EntityKind;
use ecad_engine::panel::draw::{PanelObject, PanelPart, parts_on_page};
use ecad_engine::panel::views::Views;
use ecad_engine::styles::draw::DrawStyles;
use ecad_model::{Color, FillPattern, ItemFill, ItemLook, PageId, PanelItemId, PanelItemKind, ShapeFill};
use serde_json::{Value, json};

use super::forms::{Panel, panel};
use crate::common::{close_all, id, reopen, tmp_dir};

const LIGHT_GREY: Color = Color::Rgb(0xD9_D9D9);

fn make(t: &mut Panel, cmd: &str, mut p: Value) -> PanelItemId {
    p["location"] = json!("+CP1");
    let v = t.h.run(cmd, p).unwrap();
    t.h.check();
    id(&v, "item")
}

fn trunking(t: &mut Panel, y: f64) -> PanelItemId {
    make(t, "trunking", json!({"from": [20, y], "length": 400, "size": "60x80"}))
}

fn hole(t: &mut Panel, at: [f64; 2]) -> PanelItemId {
    make(t, "cutout", json!({"face": "plate", "at": at, "size": "120x120"}))
}

/// Device 0 with its middle at `at` on the plate.
fn device(t: &mut Panel, at: [f64; 2]) {
    t.h.run("placefootprint", json!({"device": t.k[0].hex(), "page": t.page.hex(), "face": "plate", "at": at})).unwrap();
}

fn modify(t: &mut Panel, items: &[PanelItemId], mut p: Value) -> Value {
    p["panel_items"] = json!(items.iter().map(|i| i.hex()).collect::<Vec<_>>());
    p["page"] = json!(t.page.hex());
    let v = t.h.run("modifyshapes", p).unwrap();
    t.h.check();
    v
}

fn look(t: &mut Panel, page: PageId, id: PanelItemId) -> ItemLook {
    t.h.doc().pages()[&page].panel_looks.get(&id).copied().unwrap_or_default()
}

fn parts(t: &mut Panel, page: PageId) -> Vec<PanelPart> {
    let doc = t.h.doc();
    parts_on_page(&doc, page, &DrawStyles::new(&doc, &ecad_model::palette::sheet::PAPER), &Views::default(), None)
}

/// Where the filled shape of `id` is in the drawing.
fn filled_at(parts: &[PanelPart], id: PanelItemId) -> Option<usize> {
    parts.iter().position(|p| p.of == PanelObject::Item(id) && p.kind.fill().is_some_and(|f| f.in_place))
}

fn first_and_last_device_part(parts: &[PanelPart]) -> (usize, usize) {
    let on = |p: &PanelPart| matches!(p.of, PanelObject::Footprint(_));
    (parts.iter().position(on).unwrap(), parts.iter().rposition(on).unwrap())
}

fn own(pattern: FillPattern, color: Color) -> ItemFill {
    ItemFill::Own(ShapeFill { pattern, color })
}

#[test]
fn a_fill_is_the_pages_own_and_goes_with_a_copy_and_the_file() {
    let mut t = panel();
    let page = t.page;
    let (run, cut) = (trunking(&mut t, 400.0), hole(&mut t, [265.0, 200.0]));
    let rail = t.rail_at_600();
    let usual = parts(&mut t, page).len();
    let v = modify(&mut t, &[run, cut], json!({"fill": "solid"}));
    assert_eq!(v["panel_items"].as_array().unwrap().len(), 2, "{v}");
    assert_eq!(look(&mut t, page, run).fill, own(FillPattern::Solid, LIGHT_GREY));
    modify(&mut t, &[cut], json!({"fill": "dots", "colour": "red", "spacing": 1.5}));
    let red = look(&mut t, page, cut).fill;
    assert!(matches!(red, ItemFill::Own(ShapeFill { pattern: FillPattern::Dots { spacing }, .. }) if spacing == 1.5), "{red:?}");
    // Nothing changes on the enclosure's other pages.
    let other = id::<PageId>(&t.h.run("newpage", json!({"location": "+CP1", "rail": rail.hex()})).unwrap(), "page");
    assert!(other != page && t.h.doc().pages()[&other].panel_looks.is_empty());
    t.h.run("openpage", json!({"page": page.hex()})).unwrap();

    // Only these two kinds have a fill, and a fill is one that can be drawn.
    for p in [json!({"panel_items": [rail.hex()], "fill": "solid"}), json!({"panel_items": [run.hex()], "fill": "lines", "spacing": 0.01})] {
        assert!(t.h.run("modifyshapes", p.clone()).is_err(), "{p}");
    }

    // A copy and an array are filled as the first one is, in the same step.
    let before = t.h.doc().panel_items().len();
    let v = t.h.run("panelcopy", json!({"item": cut.hex(), "by": [0, 150]})).unwrap();
    let copy: PanelItemId =
        t.h.doc()
            .panel_items()
            .keys()
            .copied()
            .find(|i| *i != cut && t.h.doc().pages()[&page].panel_looks.contains_key(i) && *i != run)
            .unwrap_or_else(|| panic!("{v}"));
    assert_eq!(look(&mut t, page, copy).fill, red);
    t.h.run("undo", json!({})).unwrap();
    assert_eq!((t.h.doc().panel_items().len(), t.h.doc().pages()[&page].panel_looks.len()), (before, 2));
    t.h.run("panelarray", json!({"item": cut.hex(), "rows": 1, "columns": 2, "spacing": [130, 0]})).unwrap();
    assert_eq!(t.h.doc().pages()[&page].panel_looks.len(), 3);
    t.h.run("undo", json!({})).unwrap();
    t.h.check();

    // Back to what a run and a cut-out are by themselves, the page keeps nothing of them.
    modify(&mut t, &[run, cut], json!({"fill": "usual"}));
    assert!(t.h.doc().pages()[&page].panel_looks.is_empty());
    t.h.run("undo", json!({})).unwrap();
    modify(&mut t, &[run, cut], json!({"fill": "none"}));
    assert_eq!((look(&mut t, page, run).fill, look(&mut t, page, cut).fill), (ItemFill::None, ItemFill::Usual));
    assert!(parts(&mut t, page).len() < usual, "a run with no fill has no hatch");
    t.h.run("undo", json!({})).unwrap();

    // Deleted, its fill goes with it, and undo brings both back.
    t.h.run("deletepanelitem", json!({"item": run.hex()})).unwrap();
    assert!(!t.h.doc().pages()[&page].panel_looks.contains_key(&run));
    t.h.run("undo", json!({})).unwrap();
    let dir = tmp_dir("panel-fills");
    let path = crate::styles::contracts::save_as(&mut t.h, &dir, "fills.ecadproj");
    close_all(&mut t.h.s);
    let mut h = reopen(&path, 0xF1_0044);
    let looks = h.doc().pages()[&page].panel_looks.clone();
    assert_eq!((looks[&run].fill, looks[&cut].fill), (own(FillPattern::Solid, LIGHT_GREY), red));
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn a_filled_run_lies_under_the_devices_until_it_is_brought_to_the_front() {
    let mut t = panel();
    let page = t.page;
    let (run, cut) = (trunking(&mut t, 400.0), hole(&mut t, [265.0, 400.0]));
    device(&mut t, [200.0, 400.0]);
    modify(&mut t, &[run, cut], json!({"fill": "solid"}));
    let p = parts(&mut t, page);
    let (first, _) = first_and_last_device_part(&p);
    let (r, c) = (filled_at(&p, run).unwrap(), filled_at(&p, cut).unwrap());
    assert!(c < r && r < first, "the cut-out {c}, the run {r}, the device {first}");

    modify(&mut t, &[run], json!({"order": "front"}));
    let p = parts(&mut t, page);
    let (_, last) = first_and_last_device_part(&p);
    assert!(filled_at(&p, run).unwrap() > last && filled_at(&p, cut).unwrap() < last);
    // The other in front of that.
    modify(&mut t, &[cut], json!({"order": "front"}));
    let p = parts(&mut t, page);
    assert!(filled_at(&p, cut) > filled_at(&p, run));
    // Behind all of it, after the plate.
    modify(&mut t, &[run], json!({"order": "back"}));
    let p = parts(&mut t, page);
    let plate = p.iter().position(|x| matches!(x.of, PanelObject::Face(..))).unwrap();
    let r = filled_at(&p, run).unwrap();
    assert!(plate < r && r < first_and_last_device_part(&p).0);
}

#[test]
fn every_text_over_a_fill_stands_on_a_blank_patch_drawn_after_it() {
    let mut t = panel();
    let page = t.page;
    let run = trunking(&mut t, 400.0);
    let upright = make(&mut t, "trunking", json!({"from": [450, 20], "length": 600, "size": "60x80", "axis": "vertical"}));
    for fill in ["solid", "lines", "dots"] {
        for order in ["back", "front"] {
            modify(&mut t, &[run, upright], json!({"fill": fill, "order": order}));
            let p = parts(&mut t, page);
            for item in [run, upright] {
                let f = filled_at(&p, item).unwrap();
                let (at, text) = p
                    .iter()
                    .enumerate()
                    .find_map(|(i, x)| match &x.kind {
                        EntityKind::Text(s) if x.of == PanelObject::Item(item) => Some((i, s.clone())),
                        _ => None,
                    })
                    .expect("the run's size");
                let on = text.align_pt.unwrap_or(text.insert);
                let patch = p[f..at].iter().any(|x| matches!(&x.kind, EntityKind::Wipeout(w) if !w.line && w.contains(on.xy(), 0.01)));
                assert!(patch, "{fill}, {order}: {:?} at {on:?}", text.value);
            }
        }
    }
}

#[test]
fn a_page_of_a_rail_cuts_a_fill_at_its_window() {
    let mut t = panel();
    let rail = t.rail_at_600();
    let upright = make(&mut t, "trunking", json!({"from": [450, 20], "length": 690, "size": "60x80", "axis": "vertical"}));
    let page = id::<PageId>(&t.h.run("newpage", json!({"location": "+CP1", "rail": rail.hex()})).unwrap(), "page");
    let tall = |p: &[PanelPart]| {
        let part = &p[filled_at(p, upright).expect("still filled")];
        let (lo, hi) = part.kind.fill_outline(0.01).iter().fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(v.y), hi.max(v.y)));
        hi - lo
    };
    t.page = page;
    modify(&mut t, &[upright], json!({"fill": "lines"}));
    let p = parts(&mut t, page);
    let whole = {
        let doc = t.h.doc();
        let ecad_model::PageKind::PanelLayout { scale, .. } = doc.pages()[&page].kind else { panic!("a panel layout page") };
        let PanelItemKind::Trunking { length, .. } = doc.panel_items()[&upright].kind else { panic!("a run") };
        length.0 / scale.n()
    };
    assert!(tall(&p) > 1.0 && tall(&p) < whole - 1.0, "{} of {whole}", tall(&p));
}

#[test]
fn a_dxf_has_the_fill_and_the_patches_in_the_same_order() {
    let mut t = panel();
    let run = trunking(&mut t, 400.0);
    device(&mut t, [200.0, 400.0]);
    modify(&mut t, &[run], json!({"fill": "solid", "order": "front"}));
    let number = t.h.doc().pages()[&t.page].number.as_ref().unwrap().to_string();
    let v = t.h.run("exportdxf", json!({"scope": {"pages": number}})).unwrap();
    let raw = String::from_utf8(crate::export::dxf::b64(v["files"][0]["data"].as_str().unwrap())).unwrap();
    let kinds: Vec<&str> = raw.lines().map(str::trim).skip_while(|l| *l != "ENTITIES").collect();
    let hatch = kinds.iter().rposition(|l| *l == "HATCH").expect("the fill");
    let patch = kinds.iter().rposition(|l| *l == "WIPEOUT").expect("the patch under the size");
    let size = kinds.iter().rposition(|l| l.contains("60") && l.contains("80")).expect("the size");
    assert!(hatch < patch && patch < size, "{hatch} {patch} {size}");
}
