//! Devices in a depth view with their outlines from 3D: as they are from the left and mirrored from the right, all of one through the door,
//! the box that stands in for one that does not fit, and the same in a DXF.

use ecad_canvas::doc::{EntityKind, Outline};
use ecad_engine::panel::draw::{PanelObject, PanelPart, parts_on_page};
use ecad_engine::panel::views::Views;
use ecad_engine::styles::draw::DrawStyles;
use ecad_model::geometry::units::Mm;
use ecad_model::objects::panel::in_3d::{DeviceIn3d, Picture, ShapeIn3d};
use ecad_model::objects::panel::{DepthFrom, DeviceSize, Face, FacePt, PanelPlacement, QuarterTurn, Size2, View};
use ecad_model::{Form, Op, Pt, Representation};
use serde_json::{Value, json};

use super::depth::{before_each_other, captions, set};
use super::forms::Panel;
use super::scene::kept;

const LEFT: View = View::Depth(DepthFrom::Left);
const RIGHT: View = View::Depth(DepthFrom::Right);
/// The devices on the plate and in the door.
const G: usize = 0;
const P: usize = 1;

fn outline(size: [i32; 2], path: Value) -> Value {
    json!({"size": size, "lines": [], "outline": [{"holes": [], "outer": {"path": path}}]})
}

/// 120 deep and 120 high, the upper part 60 deep.
fn stepped() -> Value {
    outline([12000, 12000], json!([[0, 0], [12000, 0], [12000, 4000], [6000, 4000], [6000, 12000], [0, 12000]]))
}

/// 48 behind the door and 8 before it: a body 76 high with a rim 96 high.
fn rimmed() -> Value {
    outline([5600, 9600], json!([[0, 1000], [4800, 1000], [4800, 0], [5600, 0], [5600, 9600], [4800, 9600], [4800, 8600], [0, 8600]]))
}

fn place(t: &mut Panel, k: usize, edit: impl FnOnce(&mut PanelPlacement)) {
    let doc = t.h.doc();
    let id = ecad_electrical::panel::footprint_of(&doc, t.k[k]).unwrap().rep;
    let before = doc.representations()[&id].clone();
    let Form::Footprint(mut place) = before.form.clone() else { panic!("a footprint") };
    edit(&mut place);
    let after = Representation { form: Form::Footprint(place), ..before.clone() };
    t.h.project.apply_ops(&mut t.h.s, "Edit", vec![Op::ModifyRepresentation { id, before, after }]).unwrap();
}

/// What an update from 3D records of device `k` where it stands: `size`, its foremost point `front` before its face, and its outline.
fn from_3d(t: &mut Panel, k: usize, size: [f64; 3], front: f64, side: &Value) {
    let (view, asset) = kept(side);
    t.h.cfg(|p| p.ledger.keep_asset(view, asset));
    let picture = Picture { view, fits: Size2::new(size[0], size[1]) };
    let shape = ShapeIn3d {
        size: DeviceSize::new(size[0], size[1], Some(size[2])),
        front: Mm(front),
        picture,
        from_left: Some(Picture { view, fits: Size2::new(size[2], size[1]) }),
    };
    place(t, k, |p| p.in_3d = Some(Box::new(DeviceIn3d { face: p.face, at: p.at, turn: p.turn, part_no: None, shape: Some(shape) })));
}

/// The two before each other, each with its outline.
fn outlined() -> Panel {
    let mut t = before_each_other();
    from_3d(&mut t, G, [60.0, 120.0, 120.0], 120.0, &stepped());
    from_3d(&mut t, P, [96.0, 96.0, 56.0], 8.0, &rimmed());
    t
}

/// The page drawn from the bytes its project gives for it.
fn drawn(t: &mut Panel, views: &[&str]) -> Vec<PanelPart> {
    let page = t.page;
    t.h.run("pageprops", json!({"page": page.hex(), "views": views})).unwrap();
    t.h.check();
    let doc = t.h.doc();
    let mut files = Default::default();
    t.h.cfg(|p| files = p.images_for(&doc, &[page]));
    let styles = DrawStyles::new(&doc, &ecad_model::palette::sheet::PAPER);
    parts_on_page(&doc, page, &styles, &Views::of(&doc, page, &files), None)
}

/// The corners of what device `k` covers in `view`, in that view's millimetres, one list for each blank area.
fn covers(t: &mut Panel, parts: &[PanelPart], k: usize, view: View) -> Vec<Vec<[i64; 2]>> {
    let doc = t.h.doc();
    let of = PanelObject::Footprint(ecad_electrical::panel::footprint_of(&doc, t.k[k]).unwrap().rep);
    let l = t.layout();
    let (o, x) = (l.view_to_page(view, FacePt::new(0.0, 0.0)).unwrap(), l.view_to_page(view, FacePt::new(100.0, 0.0)).unwrap());
    let unit = (x.x - o.x) / 100.0;
    let wide = 230.0 * unit;
    let near = |p: &Pt| p.x > o.x - 20.0 * unit && p.x < o.x + wide;
    let area = |p: &PanelPart| match &p.kind {
        EntityKind::Wipeout(w) => match &w.boundary {
            Outline::Path(c) => Some(c.iter().map(|c| Pt::new(c.p.x, c.p.y)).collect::<Vec<_>>()),
            _ => None,
        },
        _ => None,
    };
    let mut all: Vec<Vec<[i64; 2]>> = (parts.iter().filter(|p| p.of == of).filter_map(area).filter(|c| c.iter().all(near)))
        .map(|c| c.iter().map(|p| [((p.x - o.x) / unit).round() as i64, ((p.y - o.y) / unit).round() as i64]).collect())
        .collect();
    all.iter_mut().for_each(|c| c.sort_unstable());
    all.sort();
    all
}

fn sorted(mut corners: Vec<[i64; 2]>) -> Vec<Vec<[i64; 2]>> {
    corners.sort_unstable();
    vec![corners]
}

/// The corners of -G01's outline: the plate's front is 30 from the back, and its foot is at 390.
fn of_g(x: impl Fn(i64) -> i64) -> Vec<Vec<[i64; 2]>> {
    sorted([[30, 390], [150, 390], [150, 430], [90, 430], [90, 510], [30, 510]].map(|[a, y]| [x(a), y]).to_vec())
}

/// Those of -P01's: its body begins 162 from the back, its rim stands on the door's front, 210 from it.
fn of_p(x: impl Fn(i64) -> i64) -> Vec<Vec<[i64; 2]>> {
    let points = [[162, 432], [210, 432], [210, 422], [218, 422], [218, 518], [210, 518], [210, 508], [162, 508]];
    sorted(points.map(|[a, y]| [x(a), y]).to_vec())
}

#[test]
fn an_outline_is_as_3d_gives_it_from_the_left_and_mirrored_from_the_right() {
    let mut t = outlined();
    let parts = drawn(&mut t, &["depth-left", "depth-right"]);
    for (view, x) in [(LEFT, &(|x| x) as &dyn Fn(i64) -> i64), (RIGHT, &|x| 210 - x)] {
        assert_eq!(covers(&mut t, &parts, G, view), of_g(x), "{}", view.word());
        assert_eq!(covers(&mut t, &parts, P, view), of_p(x), "{}: what is before the door and what is behind it", view.word());
    }
    // What is said comes from the sizes, with an outline as without.
    assert!(captions(&parts).contains("Smallest gap 12: -G01 to -P01"), "{}", captions(&parts));
}

/// A box of ECAD's size stands in for an outline of another size or turn, for one that is lost, and for a device with no depth.
#[test]
fn a_box_stands_in_for_an_outline_that_does_not_fit() {
    let boxed = |t: &mut Panel, k, x: [i64; 2], y: [i64; 2]| {
        let parts = drawn(t, &["depth-left"]);
        assert!(covers(t, &parts, k, LEFT).contains(&vec![[x[0], y[0]], [x[0], y[1]], [x[1], y[0]], [x[1], y[1]]]));
    };
    let mut t = outlined();
    set(&mut t, G, "size", "60x120x110");
    boxed(&mut t, G, [30, 140], [390, 510]);
    set(&mut t, G, "size", "60x130x120");
    boxed(&mut t, G, [30, 150], [385, 515]);
    set(&mut t, G, "size", "60x120");
    boxed(&mut t, G, [30, 70], [390, 510]);
    set(&mut t, G, "size", "70x120x120");
    let parts = drawn(&mut t, &["depth-left"]);
    assert_eq!(covers(&mut t, &parts, G, LEFT), of_g(|x| x), "its width is not seen from the side");
    place(&mut t, G, |p| p.turn = QuarterTurn::R180);
    boxed(&mut t, G, [30, 150], [390, 510]);

    // Through the door the two depths count together.
    set(&mut t, P, "behind", "40");
    boxed(&mut t, P, [170, 210], [422, 518]);
    boxed(&mut t, P, [210, 218], [422, 518]);

    let mut t = outlined();
    let gone = ecad_model::objects::underlay::AssetHash([9; 32]);
    place(&mut t, G, |p| p.in_3d.as_mut().unwrap().shape.as_mut().unwrap().from_left.as_mut().unwrap().view = gone);
    boxed(&mut t, G, [30, 150], [390, 510]);
}

/// Moved to the inside of the door it faces the plate: what one sees from the left is its other side.
#[test]
fn a_device_that_faces_the_other_way_is_turned_round() {
    let mut t = outlined();
    place(&mut t, G, |p| (p.face, p.at) = (Face::DoorInside, FacePt::new(500.0, 200.0)));
    let parts = drawn(&mut t, &["depth-left"]);
    let want = sorted([[210, 140], [90, 140], [90, 180], [150, 180], [150, 260], [210, 260]].to_vec());
    assert_eq!(covers(&mut t, &parts, G, LEFT), want);
}

/// ECAD kept a depth of its own: the outline stands on the plate and is not stretched, and one through the door keeps its rim on it.
#[test]
fn an_outline_of_a_depth_that_was_kept_stands_on_what_its_device_stands_on() {
    let mut t = outlined();
    set(&mut t, G, "size", "60x120x125");
    set(&mut t, P, "behind", "50");
    for (k, deep) in [(G, 125.0), (P, 58.0)] {
        place(&mut t, k, |p| p.in_3d.as_mut().unwrap().shape.as_mut().unwrap().from_left.as_mut().unwrap().fits.width = Mm(deep));
    }
    let parts = drawn(&mut t, &["depth-left"]);
    assert_eq!(covers(&mut t, &parts, G, LEFT), of_g(|x| x));
    assert_eq!(covers(&mut t, &parts, P, LEFT), of_p(|x| x));
    assert!(captions(&parts).contains("Smallest gap 5: -G01 to -P01"), "by its sizes: {}", captions(&parts));
}

/// An outline has no lines on it, so the page's Device detail leaves a depth view as it is.
#[test]
fn device_detail_changes_nothing_in_a_depth_view() {
    let mut t = outlined();
    let page = t.page.hex();
    let mut with = |detail: &str| {
        t.h.run("pageprops", json!({"page": page, "device_detail": detail})).unwrap();
        drawn(&mut t, &["depth-left", "depth-right"])
    };
    assert_eq!(with("on"), with("off"));
}

/// The outlines are read for a page with a depth view alone; the print and the DXF draw from the same bytes.
#[test]
fn a_page_holds_the_outlines_it_shows_and_a_dxf_draws_them() {
    let mut t = outlined();
    let (page, side) = (t.page, kept(&stepped()).0);
    // A front of its own, so that the outline is no other picture.
    let (front, asset) = kept(&super::scene::block(6000, 12000));
    t.h.cfg(|p| p.ledger.keep_asset(front, asset));
    place(&mut t, G, |p| p.in_3d.as_mut().unwrap().shape.as_mut().unwrap().picture.view = front);
    let held = |t: &mut Panel| {
        let doc = t.h.doc();
        let mut held = false;
        t.h.cfg(|p| held = p.images_for(&doc, &[page]).contains_key(&side.0));
        held
    };
    drawn(&mut t, &["plate"]);
    assert!(!held(&mut t));
    drawn(&mut t, &["depth-left"]);
    assert!(held(&mut t));

    let folder = tempfile::Builder::new().prefix("ecad-depth-dxf-").tempdir().unwrap();
    let v = t.h.run("exportdxf", json!({"folder": folder.path()})).unwrap();
    let files: Vec<String> = v["files"].as_array().unwrap().iter().map(|f| f["path"].as_str().unwrap().to_string()).collect();
    let corner = t.layout().view_to_page(LEFT, FacePt::new(90.0, 430.0)).unwrap();
    let holds = |f: &String| {
        let read = ecad_engine::import::dxf_file::read(&std::fs::read(f).unwrap()).unwrap();
        read.model.iter().any(|e| match &e.kind {
            EntityKind::LwPolyline(o) => o.vertices.iter().any(|v| (v.p.x - corner.x).abs() < 1e-6 && (v.p.y - corner.y).abs() < 1e-6),
            _ => false,
        })
    };
    assert!(files.iter().any(holds), "the step of its outline, where the page has it");
}
