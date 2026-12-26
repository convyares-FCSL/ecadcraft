//! A person's revision cloud on the demo project: it is recorded on the page as one bulged polyline, is kept by the project as drawn, and mirrors with its arcs still bulging outwards. (See
//! `docs/user/drawing.md`, "Revision clouds".)

use crate::canvas::mouse::{doc, harness_with};
use crate::checks::ui::demo_file;
use ecad_canvas::doc::{EntityKind, Handle};
use ecad_engine::Mapped;
use ecad_model::{ItemKind, PageId, Primitive};
use serde_json::json;

type H = egui_kittest::Harness<'static, ecad_app::shell::app::App>;

/// The bulges of each closed bulged polyline drawn on the shown page, as the page view draws it, with its handle. What
/// the page works out for itself (a T's dot is one too) is no drawn item in the page's map.
fn clouds(h: &mut H, page: PageId) -> Vec<(Handle, Vec<f64>)> {
    let entities: Vec<_> = h.state().cad.session.doc().unwrap().model.iter().map(|e| (e.handle, e.kind.clone())).collect();
    let t = h.state_mut();
    let project = t.project().unwrap().clone();
    project
        .read(&mut t.cad.session, |p, _| {
            let map = &p.pages[&page].map;
            entities
                .into_iter()
                .filter(|(handle, _)| matches!(map.get(*handle), Some(Mapped::Item(_))))
                .filter_map(|(handle, kind)| match kind {
                    EntityKind::LwPolyline(p) if p.closed && p.vertices.iter().any(|v| v.bulge != 0.0) => {
                        Some((handle, p.vertices.iter().map(|v| v.bulge).collect()))
                    }
                    _ => None,
                })
                .collect()
        })
        .unwrap()
}

#[test]
fn a_revision_cloud_is_kept_on_a_demo_page() {
    let tmp = tempfile::Builder::new().prefix("ecad-revcloud-demo-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let path = demo_file(&dir);
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let page = doc(&mut h).page_order()[0];
    h.state_mut().show_page(page).unwrap();
    h.run_steps(3);
    assert!(clouds(&mut h, page).is_empty(), "the demo's first page has no cloud yet");

    h.state_mut().cad.run("revcloud", json!({"p1": [20, 20], "p2": [80, 50], "arcLength": 8})).unwrap_or_else(|e| panic!("revcloud: {e}"));
    h.run_steps(3);
    let drawn = clouds(&mut h, page);
    assert_eq!(drawn.len(), 1, "one cloud on the page");
    let (handle, drawn) = &drawn[0];
    let sign = drawn[0].signum();
    assert!(drawn.iter().all(|b| b.signum() == sign), "every arc bulges the same way: {drawn:?}");

    // Mirrored about a vertical line, the arcs turn the other way round the outline, so still outwards.
    h.state_mut()
        .cad
        .run("mirror", json!({"handles": [handle], "p1": [100, 0], "p2": [100, 10], "erase": true}))
        .unwrap_or_else(|e| panic!("mirror: {e}"));
    h.run_steps(3);
    let mirrored: Vec<Vec<f64>> = clouds(&mut h, page).into_iter().map(|(_, bulges)| bulges).collect();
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
}
