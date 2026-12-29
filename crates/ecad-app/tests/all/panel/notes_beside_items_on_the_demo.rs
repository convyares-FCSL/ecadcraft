//! Panel page notes and bands as a printed pack lays them out, on the demo project's +CP1: a note goes beside its item
//! in the nearest margin with a leader that crosses no device, a band of two rails prints the trunking runs beside it
//! whole, a trunking run's note prints on every page that shows a run of its size, and a trunking run's size label keeps
//! clear of text drafted over it. (See `docs/user/panel-layout.md`, "Views".) The tests check where things lie relative
//! to each other, never the layout's numbers.

use crate::canvas::mouse::{doc, harness_with};
use crate::checks::ui::demo_file;
use ecad_canvas::doc::EntityKind;
use ecad_electrical::panel::layout::{FaceLayout, Window};
use ecad_engine::panel::draw::{PanelObject, PanelPart};
use ecad_model::look::TextKind;
use ecad_model::objects::panel::FacePt;
use ecad_model::{PageId, PanelItemId, Pt};
use serde_json::{Value, json};

type H = egui_kittest::Harness<'static, ecad_app::shell::app::App>;

fn run(h: &mut H, cmd: &str, params: Value) -> Value {
    let v = h.state_mut().cad.run(cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"));
    h.run_steps(3);
    v
}

fn page_of(v: &Value) -> PageId {
    v["page"].as_str().and_then(PageId::parse).unwrap()
}

fn item_of(v: &Value) -> PanelItemId {
    serde_json::from_value(v["item"].clone()).unwrap()
}

fn parts(h: &mut H, page: PageId) -> Vec<PanelPart> {
    let d = doc(h);
    let kept = ecad_electrical::reports::kept::ReportModels::build_with(&d, &ecad_engine::styles::draw::LOOK);
    ecad_engine::panel::draw::parts_on_page(
        &d,
        page,
        &ecad_engine::styles::draw::DrawStyles::new(&d, &ecad_model::palette::sheet::PAPER),
        &Default::default(),
        Some(&kept),
    )
}

fn layout_of(h: &mut H, page: PageId) -> FaceLayout {
    let d = doc(h);
    let enc = d.enclosures().values().next().unwrap().clone();
    ecad_electrical::panel::layout::layout(&d, page, &enc).unwrap()
}

/// A text part's box on the page, its width counted as the drawing does (a character 0.62 of its height).
fn text_box(t: &ecad_canvas::doc::Text) -> (Pt, Pt) {
    use ecad_canvas::doc::{HAlign, VAlign};
    let w = t.value.chars().count() as f64 * t.height * 0.62 * t.width_factor;
    let at = t.align_pt.unwrap_or(t.insert);
    let x0 = match t.halign {
        HAlign::Center | HAlign::Middle => at.x - w / 2.0,
        HAlign::Right => at.x - w,
        _ => at.x,
    };
    let y0 = match t.valign {
        VAlign::Top => at.y - t.height,
        VAlign::Middle => at.y - t.height / 2.0,
        _ => at.y,
    };
    (Pt::new(x0, y0), Pt::new(x0 + w, y0 + t.height))
}

fn overlaps(a: (Pt, Pt), b: (Pt, Pt)) -> bool {
    a.0.x < b.1.x && b.0.x < a.1.x && a.0.y < b.1.y && b.0.y < a.1.y
}

/// Whether segment `a`–`b` runs through the inside of rectangle `r`.
fn crosses(a: Pt, b: Pt, r: (Pt, Pt)) -> bool {
    (1..200).any(|i| {
        let t = f64::from(i) / 200.0;
        let (x, y) = (a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t);
        x > r.0.x + 1e-6 && x < r.1.x - 1e-6 && y > r.0.y + 1e-6 && y < r.1.y - 1e-6
    })
}

/// The window's page rectangle.
fn window_on_page(l: &FaceLayout) -> (Pt, Pt) {
    let w: Window = l.window.expect("a cropped view");
    (l.to_page(w.face, w.lo).unwrap(), l.to_page(w.face, w.hi).unwrap())
}

/// The lines drawn for `item` with an end outside the window: its note's leader.
fn leaders(cut: &[PanelPart], item: PanelItemId, win: (Pt, Pt)) -> Vec<(Pt, Pt)> {
    cut.iter()
        .filter(|p| p.of == PanelObject::Item(item))
        .filter_map(|p| match &p.kind {
            EntityKind::Line(l) => Some((Pt::new(l.a.x, l.a.y), Pt::new(l.b.x, l.b.y))),
            _ => None,
        })
        .filter(|(a, b)| [a, b].iter().any(|p| p.x < win.0.x - 1e-6 || p.x > win.1.x + 1e-6))
        .collect()
}

/// The texts drawn for `item` whose value starts with `words`.
fn note_texts<'a>(cut: &'a [PanelPart], item: PanelItemId, words: &str) -> Vec<&'a ecad_canvas::doc::Text> {
    cut.iter()
        .filter(|p| p.of == PanelObject::Item(item))
        .filter_map(|p| match &p.kind {
            EntityKind::Text(t) if t.value.starts_with(words) => Some(t),
            _ => None,
        })
        .collect()
}

/// The page rectangle of `item` on layout `l`.
fn item_on_page(h: &mut H, l: &FaceLayout, item: PanelItemId) -> (Pt, Pt) {
    let d = doc(h);
    let it = &d.panel_items()[&item];
    let r = ecad_electrical::panel::geometry::item_rect(&it.kind).unwrap();
    (l.to_page(it.face, FacePt::new(r.x0, r.y0)).unwrap(), l.to_page(it.face, FacePt::new(r.x1, r.y1)).unwrap())
}

/// The demo opened with three rails on +CP1 (the demo's with its devices, two below), a second trunking run between the
/// lower two, cut-outs at the plate's left and right edges level with the demo's devices, and a note on each cut-out.
struct Scene {
    _tmp: tempfile::TempDir,
    h: H,
    rails: [PanelItemId; 3],
    trunking: [PanelItemId; 2],
    cuts: [PanelItemId; 2],
}

fn scene(tag: &str) -> Scene {
    let tmp = tempfile::Builder::new().prefix(&format!("ecad-panel-notes-{tag}-")).tempdir().unwrap();
    let path = demo_file(tmp.path());
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    run(&mut h, "newpage", json!({"location": "+CP1"}));
    let d = doc(&mut h);
    let first = d.panel_items().iter().find(|(_, it)| it.is_rail()).map(|(id, _)| *id).expect("the demo's rail");
    let upper = d.panel_items().iter().find(|(_, it)| !it.is_rail()).map(|(id, _)| *id).expect("the demo's trunking");
    let width = d.enclosures().values().next().unwrap().plate.width.0;
    let second = item_of(&run(&mut h, "rail", json!({"location": "+CP1", "from": [50, 450], "length": 450})));
    let third = item_of(&run(&mut h, "rail", json!({"location": "+CP1", "from": [50, 250], "length": 450})));
    // Between the lower two rails, across the line halfway between them.
    let lower = item_of(&run(&mut h, "trunking", json!({"location": "+CP1", "from": [30, 350], "length": 490, "size": "40x60"})));
    let left = item_of(&run(
        &mut h,
        "cutout",
        json!({"location": "+CP1", "at": [12, 650], "size": "16x80", "note": "LEFT CUT-OUT IN THE BASE OF THE TRUNKING TO ALLOW FOR CABLE ACCESS"}),
    ));
    let right = item_of(&run(
        &mut h,
        "cutout",
        json!({"location": "+CP1", "at": [width - 12.0, 650], "size": "16x80", "note": "RIGHT CUT-OUT IN THE BASE OF THE TRUNKING TO ALLOW FOR CABLE ACCESS"}),
    ));
    Scene { _tmp: tmp, h, rails: [first, second, third], trunking: [upper, lower], cuts: [left, right] }
}

/// Each cut-out's note prints in the margin on its own side of the band, and no leader on the page runs through a
/// device: the right-hand cut-out's leader no longer crosses the rail's devices from the left.
#[test]
fn a_note_sits_beside_its_item_and_its_leader_crosses_no_device() {
    let mut s = scene("beside");
    let [first, second, _] = s.rails;
    let page = page_of(&run(&mut s.h, "newpage", json!({"location": "+CP1", "rails": [first.hex(), second.hex()]})));
    run(&mut s.h, "panelnote", json!({"item": first.hex(), "note": "RAIL ONE TERMINALS"}));
    let l = layout_of(&mut s.h, page);
    let win = window_on_page(&l);
    let cut = parts(&mut s.h, page);
    let [left, right] = s.cuts;
    let l_note = note_texts(&cut, left, "");
    let r_note = note_texts(&cut, right, "");
    assert!(l_note.len() > 1 && r_note.len() > 1, "both cut-out notes print, wrapped");
    assert!(l_note.iter().all(|t| text_box(t).1.x <= win.0.x + 1e-6), "the left cut-out's note is in the left margin");
    assert!(r_note.iter().all(|t| text_box(t).0.x >= win.1.x - 1e-6), "the right cut-out's note is in the right margin");
    // Both margins fit the drawing area: a note wraps narrower rather than run off the page.
    let (left_edge, right_edge) = (l.paper(l.area.0), l.paper(l.area.2));
    for t in l_note.iter().chain(&r_note) {
        let (lo, hi) = text_box(t);
        assert!(lo.x >= left_edge - 1e-6 && hi.x <= right_edge + 1e-6, "{} stays inside the drawing area", t.value);
    }
    // Every footprint on the page, as the page draws it.
    let d = doc(&mut s.h);
    let e = *d.enclosures().keys().next().unwrap();
    let devices: Vec<(String, (Pt, Pt))> = ecad_electrical::panel::footprints(&d, e)
        .iter()
        .filter_map(|f| {
            let a = ecad_electrical::panel::footprint_area(&d, f);
            let lo = l.to_page(f.place.face, FacePt::new(a.x0, a.y0))?;
            let hi = l.to_page(f.place.face, FacePt::new(a.x1, a.y1))?;
            Some((ecad_electrical::devices::tags::tag_words(&d, f.device), (lo, hi)))
        })
        .collect();
    assert!(devices.len() >= 3, "the demo's devices are on the page");
    for item in [left, right, first] {
        let ls = leaders(&cut, item, win);
        assert_eq!(ls.len(), 1, "one leader for each note");
        for (a, b) in ls {
            for (tag, r) in &devices {
                assert!(!crosses(a, b, *r), "the leader to {item:?} crosses {tag}");
            }
        }
    }
}

/// A page of two rails prints the trunking runs beside its rails whole, above and below, even where a run lies past the
/// line halfway to the next rail.
#[test]
fn a_band_of_two_rails_prints_the_trunking_beside_it_whole() {
    let mut s = scene("band");
    let [first, second, third] = s.rails;
    let [upper, lower] = s.trunking;
    for (pair, runs) in [([first, second], vec![upper, lower]), ([second, third], vec![upper, lower])] {
        let page = page_of(&run(&mut s.h, "newpage", json!({"location": "+CP1", "rails": [pair[0].hex(), pair[1].hex()]})));
        let l = layout_of(&mut s.h, page);
        let win = window_on_page(&l);
        for t in runs {
            let r = item_on_page(&mut s.h, &l, t);
            assert!(r.0.y >= win.0.y - 1e-6 && r.1.y <= win.1.y + 1e-6, "the run {t:?} prints whole on the page of {pair:?}");
        }
    }
}

/// A trunking run's note prints on every page that shows a run of its size, with its leader to that run: here a page of
/// an area that shows only the lower run.
#[test]
fn a_trunking_note_prints_on_every_page_that_shows_trunking() {
    let mut s = scene("trunking-note");
    let [upper, lower] = s.trunking;
    run(&mut s.h, "panelnote", json!({"item": upper.hex(), "note": "ALL TRUNKING 40x60 SLOTTED"}));
    let width = doc(&mut s.h).enclosures().values().next().unwrap().plate.width.0;
    let area = page_of(&run(&mut s.h, "newpage", json!({"location": "+CP1", "area": {"lo": {"x": 0, "y": 200}, "hi": {"x": width, "y": 400}}})));
    let l = layout_of(&mut s.h, area);
    let win = window_on_page(&l);
    let cut = parts(&mut s.h, area);
    let printed = note_texts(&cut, upper, "ALL TRUNKING");
    assert!(!printed.is_empty(), "the note prints on a page that shows only the lower run");
    let ls = leaders(&cut, upper, win);
    assert_eq!(ls.len(), 1, "with one leader");
    let r = item_on_page(&mut s.h, &l, lower);
    let inside = |p: Pt| p.x >= r.0.x - 1e-6 && p.x <= r.1.x + 1e-6 && p.y >= r.0.y - 1e-6 && p.y <= r.1.y + 1e-6;
    assert!(ls.iter().any(|(a, b)| inside(*a) || inside(*b)), "the leader ends on the run the page shows");
}

/// A trunking run's size label moves along the run clear of a text drafted over it.
#[test]
fn a_trunking_size_label_keeps_clear_of_text_drafted_over_it() {
    let mut s = scene("label");
    let [first, second, _] = s.rails;
    let [upper, _] = s.trunking;
    let page = page_of(&run(&mut s.h, "newpage", json!({"location": "+CP1", "rails": [first.hex(), second.hex()]})));
    crate::common::to_panels(&mut s.h);
    let l = layout_of(&mut s.h, page);
    let r = item_on_page(&mut s.h, &l, upper);
    let mid = Pt::new((r.0.x + r.1.x) / 2.0, (r.0.y + r.1.y) / 2.0);
    run(&mut s.h, "text", json!({"at": [mid.x, mid.y], "text": "CABLE ENTRY FROM THE TOP", "height": 3.5, "justify": "MC"}));
    let d = doc(&mut s.h);
    let banner = d
        .items_on(page)
        .find_map(|(_, i)| match &i.kind {
            ecad_model::ItemKind::Primitive(ecad_model::Primitive::Text { value, at, height, .. }) if value.starts_with("CABLE ENTRY") => {
                let w = value.chars().count() as f64 * height * 0.62;
                Some((Pt::new(at.x - w / 2.0, at.y - height / 2.0), Pt::new(at.x + w / 2.0, at.y + height / 2.0)))
            }
            _ => None,
        })
        .expect("the drafted text is on the page");
    let cut = parts(&mut s.h, page);
    let labels: Vec<(Pt, Pt)> = cut
        .iter()
        .filter(|p| p.of == PanelObject::Item(upper) && p.text == Some(TextKind::Description))
        .filter_map(|p| match &p.kind {
            EntityKind::Text(t) if t.value.contains('\u{d7}') => Some(text_box(t)),
            _ => None,
        })
        .collect();
    assert_eq!(labels.len(), 1, "the run has its size label");
    assert!(!overlaps(labels[0], banner), "the size label is clear of the drafted text");
    assert!(labels[0].0.x >= r.0.x - 1e-6 && labels[0].1.x <= r.1.x + 1e-6, "and still on its run");
}
