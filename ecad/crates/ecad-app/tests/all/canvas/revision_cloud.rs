//! A person's revision cloud on the demo project: it is recorded on the page as one bulged polyline, is kept by the project as drawn, and mirrors with its arcs still bulging outwards. (See
//! `docs/user/drawing.md`, "Revision clouds".)

use crate::canvas::mouse::{doc, harness_with};
use crate::checks::ui::demo_file;
use cadcraft_engine::doc::EntityKind;
use ecad_model::{ItemKind, Primitive};
use serde_json::json;

type H = egui_kittest::Harness<'static, ecad_app::shell::app::App>;

/// The bulges of each closed bulged polyline on the shown page, as CADCraft draws it.
fn clouds(h: &H) -> Vec<Vec<f64>> {
    let d = h.state().cad.session.doc().unwrap();
    d.model
        .iter()
        .filter_map(|e| match &e.kind {
            EntityKind::LwPolyline(p) if p.closed && p.vertices.iter().any(|v| v.bulge != 0.0) => Some(p.vertices.iter().map(|v| v.bulge).collect()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_revision_cloud_is_kept_on_a_demo_page() {
    let dir = std::env::temp_dir().join(format!("ecad-revcloud-demo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = demo_file(&dir);
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let page = doc(&mut h).page_order()[0];
    h.state_mut().show_page(page).unwrap();
    h.run_steps(3);
    assert!(clouds(&h).is_empty(), "the demo's first page has no cloud yet");

    h.state_mut().cad.run("revcloud", json!({"p1": [20, 20], "p2": [80, 50], "arcLength": 8})).unwrap_or_else(|e| panic!("revcloud: {e}"));
    h.run_steps(3);
    let drawn = clouds(&h);
    assert_eq!(drawn.len(), 1, "one cloud on the page");
    let sign = drawn[0][0].signum();
    assert!(drawn[0].iter().all(|b| b.signum() == sign), "every arc bulges the same way: {drawn:?}");

    // Mirrored about a vertical line, the arcs turn the other way round the outline, so still outwards.
    let handle = {
        let d = h.state().cad.session.doc().unwrap();
        d.model
            .iter()
            .find(|e| matches!(&e.kind, EntityKind::LwPolyline(p) if p.vertices.iter().any(|v| v.bulge != 0.0)))
            .map(|e| e.handle.hex())
            .unwrap()
    };
    h.state_mut()
        .cad
        .run("mirror", json!({"handles": [handle], "p1": [100, 0], "p2": [100, 10], "erase": true}))
        .unwrap_or_else(|e| panic!("mirror: {e}"));
    h.run_steps(3);
    let mirrored = clouds(&h);
    assert_eq!(mirrored.len(), 1, "still one cloud");
    assert!(mirrored[0].iter().all(|b| b.signum() == -sign), "mirrored arcs bulge the other way: {mirrored:?}");

    // The project records it as one bulged polyline, as drawn (the file round trip is ecad-file's test).
    let kept: Vec<Vec<f64>> = doc(&mut h)
        .items()
        .values()
        .filter(|i| i.page == page)
        .filter_map(|i| match &i.kind {
            ItemKind::Primitive(Primitive::Polyline { vertices, closed: true, bulges }) if !bulges.is_straight() => {
                Some((0..vertices.len()).map(|k| bulges.at(k)).collect())
            }
            _ => None,
        })
        .collect();
    assert_eq!(kept, mirrored, "the project keeps the cloud as drawn");
    let _ = std::fs::remove_dir_all(&dir);
}
