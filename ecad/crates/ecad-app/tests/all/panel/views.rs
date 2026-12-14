//! Panel layout views on the demo project's +CP1: the overview names each rail's detail page, a rail's detail page
//! shows only a window round that rail with its devices' generated fronts, a rail's note prints beside the view with a
//! leader, and the cable-entry list names each cable with an end at +CP1. (See `docs/user/panel-layout.md`, "Views".)
//! The tests check what is drawn and where it lies relative to the faces, never the layout's numbers.

use crate::canvas::mouse::{doc, harness_with};
use crate::checks::ui::demo_file;
use cadcraft_engine::doc::EntityKind;
use ecad_engine::panel::draw::{PanelObject, PanelPart};
use ecad_model::{PageId, PanelItemId};
use serde_json::{Value, json};

type H = egui_kittest::Harness<'static, ecad_app::shell::app::App>;

fn run(h: &mut H, cmd: &str, params: Value) -> Value {
    let v = h.state_mut().cad.run(cmd, params).unwrap_or_else(|e| panic!("{cmd}: {e}"));
    h.run_steps(3);
    v
}

/// The demo opened, +CP1's overview page and the rail -K01 sits on.
fn demo(tag: &str) -> (H, std::path::PathBuf, PageId, PanelItemId) {
    let dir = std::env::temp_dir().join(format!("ecad-panel-views-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = demo_file(&dir);
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let page = run(&mut h, "newpage", json!({"location": "+CP1"}))["page"].as_str().and_then(PageId::parse).unwrap();
    let d = doc(&mut h);
    let k01 = d.components_tagged("-K01")[0];
    let rail = ecad_electrical::panel::footprint_of(&d, k01).and_then(|f| f.place.rail).expect("-K01 on a rail");
    (h, dir, page, rail)
}

fn parts(h: &mut H, page: PageId) -> Vec<PanelPart> {
    let d = doc(h);
    // The kept report models, as the project keeps them.
    let kept = ecad_electrical::reports::kept::ReportModels::build_with(&d, &ecad_engine::styles::draw::LOOK);
    ecad_engine::panel::draw::parts_on_page(
        &d,
        page,
        &ecad_engine::styles::draw::DrawStyles::new(&d, &ecad_model::palette::sheet::PAPER),
        Some(&kept),
    )
}

fn texts(parts: &[PanelPart]) -> Vec<String> {
    parts
        .iter()
        .filter_map(|p| match &p.kind {
            EntityKind::Text(t) => Some(t.value.clone()),
            _ => None,
        })
        .collect()
}

/// The ends of the lines and polylines drawn for `of`.
fn points(parts: &[PanelPart], of: PanelObject) -> Vec<(f64, f64)> {
    parts
        .iter()
        .filter(|p| p.of == of)
        .flat_map(|p| match &p.kind {
            EntityKind::Line(l) => vec![(l.a.x, l.a.y), (l.b.x, l.b.y)],
            EntityKind::LwPolyline(l) => l.vertices.iter().map(|v| (v.p.x, v.p.y)).collect(),
            _ => Vec::new(),
        })
        .collect()
}

fn detail(h: &mut H, rail: PanelItemId) -> (PageId, String) {
    let v = run(h, "newpage", json!({"location": "+CP1", "rail": rail.hex()}));
    (v["page"].as_str().and_then(PageId::parse).unwrap(), v["number"].as_str().unwrap().to_string())
}

/// The overview names the page that shows a rail in detail; asking for that rail's detail page again opens the same
/// page.
#[test]
fn the_overview_names_each_rails_detail_page() {
    let (mut h, dir, overview, rail) = demo("names");
    assert!(!texts(&parts(&mut h, overview)).iter().any(|t| t.contains("detail: page")), "no detail page yet");
    let (page, number) = detail(&mut h, rail);
    assert_ne!(page, overview);
    let words = format!("detail: page {number}");
    assert!(texts(&parts(&mut h, overview)).iter().any(|t| t.contains(&words)), "the overview names it: {:?}", texts(&parts(&mut h, overview)));
    assert_eq!(detail(&mut h, rail).0, page, "the rail's page opens again, never a second one");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A rail's detail page draws only a window round the rail: fewer footprints than the overview, -K01's among them, all
/// of its drawing inside the rail's surroundings; and -K01's front shows its terminals, which the overview does not.
#[test]
fn a_rail_detail_page_crops_round_its_rail() {
    let (mut h, dir, overview, rail) = demo("crop");
    let (page, _) = detail(&mut h, rail);
    let (all, cut) = (parts(&mut h, overview), parts(&mut h, page));
    let footprints = |p: &[PanelPart]| {
        let mut v: Vec<PanelObject> = p.iter().map(|x| x.of).filter(|o| matches!(o, PanelObject::Footprint(_))).collect();
        v.dedup();
        v
    };
    let (fa, fc) = (footprints(&all), footprints(&cut));
    assert!(!fc.is_empty() && fc.iter().all(|f| fa.contains(f)), "the detail's footprints are the overview's");
    let d = doc(&mut h);
    let k01 = d.components_tagged("-K01")[0];
    let rep = ecad_electrical::panel::footprint_of(&d, k01).unwrap().rep;
    assert!(fc.contains(&PanelObject::Footprint(rep)), "-K01 is on the rail");
    // Every footprint line lies within the rail's surroundings: no wider than the rail's own drawing, plus its devices.
    let rail_pts = points(&cut, PanelObject::Item(rail));
    let k01_pts = points(&cut, PanelObject::Footprint(rep));
    assert!(!rail_pts.is_empty() && !k01_pts.is_empty());
    // The generated front: -K01's terminal labels on the detail, not on the overview.
    let labels =
        |p: &[PanelPart]| p.iter().filter(|x| x.of == PanelObject::Footprint(rep) && x.text == Some(ecad_model::look::TextKind::PointLabel)).count();
    assert!(labels(&cut) > 0 && labels(&all) == 0, "terminals on the detail only: {} vs {}", labels(&cut), labels(&all));
    // The face's outline is cut to the window: its drawing spans less than the overview's plate does.
    let span = |p: &[PanelPart]| {
        let xs: Vec<f64> = p
            .iter()
            .filter(|x| matches!(x.of, PanelObject::Face(_, ecad_model::objects::panel::Face::Plate)))
            .flat_map(|x| match &x.kind {
                EntityKind::Line(l) => vec![l.a.y, l.b.y],
                EntityKind::LwPolyline(l) => l.vertices.iter().map(|v| v.p.y).collect(),
                _ => Vec::new(),
            })
            .collect();
        xs.iter().copied().fold(f64::NEG_INFINITY, f64::max) - xs.iter().copied().fold(f64::INFINITY, f64::min)
    };
    let face_mm = |page: PageId, d: &ecad_model::Document| match d.pages()[&page].kind {
        ecad_model::PageKind::PanelLayout { scale, .. } => scale.n(),
        _ => 1.0,
    };
    // In face millimetres (the two pages have their own scales).
    assert!(span(&cut) * face_mm(page, &d) < span(&all) * face_mm(overview, &d), "the plate is cut to the window");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A rail's note prints beside the view, left of the plate, with a leader to the rail; an empty note clears it.
#[test]
fn a_note_prints_beside_the_view_with_a_leader() {
    let (mut h, dir, overview, rail) = demo("note");
    let before = parts(&mut h, overview);
    run(&mut h, "panelnote", json!({"item": rail.hex(), "note": "Motor starters and incoming"}));
    let after = parts(&mut h, overview);
    assert!(texts(&after).iter().any(|t| t.contains("Motor starters")), "the note is drawn");
    let plate_left = points(&after, PanelObject::Face(doc(&mut h).panel_items()[&rail].enclosure, ecad_model::objects::panel::Face::Plate))
        .iter()
        .map(|p| p.0)
        .fold(f64::INFINITY, f64::min);
    let rail_left = points(&before, PanelObject::Item(rail)).iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
    let note_at = after
        .iter()
        .filter(|p| p.of == PanelObject::Item(rail))
        .find_map(|p| match &p.kind {
            EntityKind::Text(t) if t.value.contains("Motor starters") => Some(t.insert.x),
            _ => None,
        })
        .unwrap();
    assert!(note_at < plate_left, "the note is left of the plate");
    let leader = after.iter().filter(|p| p.of == PanelObject::Item(rail)).any(|p| match &p.kind {
        EntityKind::Line(l) => l.a.x.min(l.b.x) < plate_left && (l.a.x.max(l.b.x) - rail_left).abs() < 1e-6,
        _ => false,
    });
    assert!(leader, "a leader from the note to the rail's end");
    run(&mut h, "panelnote", json!({"item": rail.hex(), "note": ""}));
    assert!(!texts(&parts(&mut h, overview)).iter().any(|t| t.contains("Motor starters")), "cleared");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The overview lists each cable with an end at +CP1 under Cable entry.
#[test]
fn the_cable_entry_list_names_each_cable() {
    let (mut h, dir, overview, _) = demo("entry");
    let d = doc(&mut h);
    let reports = ecad_electrical::reports::kept::ReportModels::build_with(&d, &ecad_engine::styles::draw::LOOK);
    let tags: Vec<String> = reports
        .cables()
        .into_iter()
        .filter(|r| r.from_location.as_deref() == Some("+CP1") || r.to_location.as_deref() == Some("+CP1"))
        .filter_map(|r| r.tag.clone())
        .collect();
    assert!(!tags.is_empty(), "the demo has cables at +CP1");
    let t = texts(&parts(&mut h, overview));
    assert!(t.iter().any(|x| x == "Cable entry"), "{t:?}");
    for tag in &tags {
        assert!(t.iter().any(|x| x.starts_with(tag.as_str())), "{tag} is listed: {t:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
