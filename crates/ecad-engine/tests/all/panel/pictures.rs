//! A panel's devices drawn with their pictures from 3D: what covers what, turned and cropped views, the page's Device detail,
//! the rectangle that stands in for a picture that cannot be used, and the same drawing on screen and in a DXF.

use std::sync::Arc;

use super::scene::{self, DUCT, ENC, FAN, PAGE, RAIL, contactor, device, kept, rep, scene};
use crate::common::{H, id};
use ecad_canvas::doc::{Drawing, EntityKind, Outline, PictureFiles, Wipeout};
use ecad_canvas::geom::{Bounds2, Polyline, Vec2};
use ecad_engine::panel::draw::{PanelObject, PanelPart, parts_on_page};
use ecad_engine::panel::views::{StandIn, Views, stand_ins};
use ecad_engine::styles::draw::DrawStyles;
use ecad_model::geometry::units::Mm;
use ecad_model::objects::panel::{Crop, DeviceDetail, Face, FacePt, PanelView, Scale, Size2, ViewFaces};
use ecad_model::objects::panel_labels::{LabelLook, LabelShows};
use ecad_model::{DeviceId, Document, Form, Op, Page, PageId, PageKind, Representation, Subject};
use serde_json::json;

/// A detail page beside the overview, which holds the footprints.
const DETAIL: PageId = PageId(0x3d_31);

fn files(views: &std::collections::BTreeMap<ecad_model::objects::underlay::AssetHash, ecad_model::objects::underlay::Asset>) -> PictureFiles {
    views.iter().map(|(h, a)| (h.0, a.bytes.clone())).collect()
}

fn parts(doc: &Document, files: &PictureFiles) -> Vec<PanelPart> {
    parts_of(doc, PAGE, files)
}

fn parts_of(doc: &Document, page: PageId, files: &PictureFiles) -> Vec<PanelPart> {
    let styles = DrawStyles::new(doc, &ecad_model::palette::sheet::PAPER);
    parts_on_page(doc, page, &styles, &Views::of(doc, page, files), None)
}

fn viewed(doc: &mut Document, scale: Scale, view: PanelView) {
    doc.edit_parts(|p| p.pages.get_mut(&PAGE).unwrap().kind = PageKind::PanelLayout { enclosure: ENC, scale, view });
}

/// The detail page of the plate cut to `crop`, at 1:2.
fn detail_page(doc: &mut Document, crop: Crop) {
    let view = PanelView { faces: ViewFaces::Plate, crop, ..PanelView::default() };
    let kind = PageKind::PanelLayout { enclosure: ENC, scale: Scale::S2, view };
    doc.edit_parts(|p| {
        p.pages.insert(DETAIL, Page { kind, ..Page::titled("Detail").unwrap() });
        p.page_order.retain(|x| *x != DETAIL);
        p.page_order.push(DETAIL);
    });
}

/// The scene in a project of its own, its page in the window.
fn project(scale: Scale) -> H {
    let (doc, views) = scene(scale);
    let mut h = H::new(0x3d);
    h.cfg(|p| views.into_iter().for_each(|(hash, asset)| p.ledger.keep_asset(hash, asset)));
    let ops = scene::ops(&h.doc(), &doc);
    h.project.apply_ops(&mut h.s, "Panel", ops).unwrap();
    h.activate(PAGE);
    h
}

fn drawing(h: &mut H) -> Drawing {
    h.pv(|p, _| ecad_engine::pages::preview::preview_drawing(p, PAGE)).unwrap()
}

fn place(h: &mut H, n: u128, edit: impl FnOnce(&mut ecad_model::objects::panel::PanelPlacement)) {
    let before = h.doc().representations()[&rep(n)].clone();
    let Form::Footprint(mut place) = before.form.clone() else { panic!("a footprint") };
    edit(&mut place);
    let after = Representation { form: Form::Footprint(place), ..before.clone() };
    h.project.apply_ops(&mut h.s, "Move", vec![Op::ModifyRepresentation { id: rep(n), before, after }]).unwrap();
}

fn area(k: &EntityKind) -> Option<&Wipeout> {
    if let EntityKind::Wipeout(w) = k { Some(w) } else { None }
}

fn bounds(points: &[Vec2]) -> Bounds2 {
    let mut b = Bounds2::EMPTY;
    points.iter().for_each(|p| b.add(*p));
    b
}

/// The box round what `n`'s blank areas cover.
fn covered(parts: &[PanelPart], n: u128) -> Bounds2 {
    let of = parts.iter().filter(|p| p.of == PanelObject::Footprint(rep(n))).filter_map(|p| area(&p.kind));
    bounds(&of.flat_map(|w| w.boundary.points(0.001)).collect::<Vec<_>>())
}

/// Where in `parts` the first and the last shape of `of` are, its texts apart.
fn span(parts: &[PanelPart], of: PanelObject) -> (usize, usize) {
    let mine = |p: &PanelPart| p.of == of && p.text.is_none();
    (parts.iter().position(mine).unwrap(), parts.iter().rposition(mine).unwrap())
}

#[test]
fn what_stands_further_out_covers_what_is_behind_it() {
    let (doc, views) = scene(Scale::S5);
    let p = parts(&doc, &files(&views));
    let device = |n| span(&p, PanelObject::Footprint(rep(n)));
    // Trunking stands before the rails and hides the plate behind it, and has its hatch and size on top.
    let duct = span(&p, PanelObject::Item(DUCT));
    assert!(
        area(&p[duct.0].kind).is_some() && span(&p, PanelObject::Item(RAIL)).0 < duct.0 && span(&p, PanelObject::Face(ENC, Face::Plate)).1 < duct.0
    );
    assert!(p.iter().rposition(|x| x.of == PanelObject::Item(DUCT) && x.text.is_some()).unwrap() > duct.0);
    let order = [
        duct,
        // No size and no picture, so how far out it stands is not known: behind the others.
        device(8),
        device(6),
        device(3),
        device(1),
        device(4),
        device(5),
        // The dashes of what is cut in the plate show on the device before it.
        span(&p, PanelObject::Item(FAN)),
    ];
    assert!(order.windows(2).all(|w| w[0].1 < w[1].0), "{order:?}");
    assert!(span(&p, PanelObject::Item(RAIL)).0 < device(8).0);
    // A device laid out by hand covers one behind it alike.
    assert!(device(6).1 < device(7).0 && area(&p[device(7).0].kind).is_some());
    // Labels are on top of every blank area.
    let last = p.iter().rposition(|p| area(&p.kind).is_some()).unwrap();
    assert!(p.iter().position(|p| matches!(p.of, PanelObject::Label(_))).unwrap() > last);
    // Nothing is filled: a fill lies under every blank area of the page.
    assert!(p.iter().all(|p| !matches!(&p.kind, EntityKind::LwPolyline(l) if l.fill.is_some())));
}

#[test]
fn a_picture_is_drawn_at_its_true_size_turned_and_with_its_holes() {
    let (doc, views) = scene(Scale::S5);
    let p = parts(&doc, &files(&views));
    let near = |b: Bounds2, w: f64, h: f64| {
        let d = b.max - b.min;
        assert!((d.x - w / 5.0).abs() < 1e-3 && (d.y - h / 5.0).abs() < 1e-3, "{b:?} for {w} × {h}");
    };
    near(covered(&p, 1), 45.0, 90.0);
    near(covered(&p, 2), 90.0, 45.0);
    // The rail runs through -K2's middle; -K1 stands 8 mm above it.
    let (k1, k2) = (covered(&p, 1).center(), covered(&p, 2).center());
    assert!((k1.y - k2.y - 8.0 / 5.0).abs() < 1e-3 && (k2.x - k1.x - 80.0 / 5.0).abs() < 1e-3, "{k1:?} {k2:?}");
    // The rounded top of -K1 is at the left once -K2 is turned a quarter anticlockwise.
    let bends = |n: u128, c: Vec2| -> Vec<Vec2> {
        let mine = p.iter().filter(|x| x.of == PanelObject::Footprint(rep(n))).filter_map(|x| area(&x.kind));
        let corners = mine.filter_map(|w| if let Outline::Path(c) = &w.boundary { Some(c.clone()) } else { None }).flatten();
        corners.filter(|c| c.bulge != 0.0).map(|x| x.p - c).collect()
    };
    let (up, left) = (bends(1, k1), bends(2, k2));
    assert!(up.len() == 2 && up.iter().all(|p| p.y > 0.0), "{up:?}");
    assert!(left.len() == 2 && left.iter().all(|p| p.x < 0.0), "{left:?}");
    // What is behind the ring is seen through its hole, and its outline has both circles.
    let ring: Vec<&PanelPart> = p.iter().filter(|x| x.of == PanelObject::Footprint(rep(4))).collect();
    let areas: Vec<&Wipeout> = ring.iter().filter_map(|x| area(&x.kind)).collect();
    assert!(areas.len() == 1 && !areas[0].line && areas[0].holes.len() == 1, "{areas:?}");
    let mut radii: Vec<f64> = ring.iter().filter_map(|x| if let EntityKind::Circle(c) = &x.kind { Some(c.radius * 5.0) } else { None }).collect();
    radii.sort_by(f64::total_cmp);
    assert_eq!(radii.iter().map(|r| r.round()).collect::<Vec<_>>(), [20.0, 30.0, 35.0]);
}

#[test]
fn the_inner_lines_are_drawn_down_to_one_to_five_or_as_the_page_says() {
    let (mut doc, views) = scene(Scale::S5);
    let files = files(&views);
    let mut count = |scale, device_detail| {
        viewed(&mut doc, scale, PanelView { device_detail, ..PanelView::default() });
        parts(&doc, &files).iter().filter(|p| p.of == PanelObject::Footprint(rep(1))).count()
    };
    let outline = count(Scale::S5, DeviceDetail::Off);
    let lines = contactor()["lines"].as_array().unwrap().len();
    assert_eq!(outline, 2, "the blank area and the line round it");
    for (scale, detail, want) in [
        (Scale::S4, DeviceDetail::Automatic, lines),
        (Scale::S5, DeviceDetail::Automatic, lines),
        (Scale::S10, DeviceDetail::Automatic, 0),
        (Scale::S10, DeviceDetail::On, lines),
        (Scale::S4, DeviceDetail::Off, 0),
    ] {
        // The tag stands clear of them, so none is cut.
        assert_eq!(count(scale, detail) - outline, want, "{scale:?} {detail:?}");
    }
}

#[test]
fn a_picture_that_is_lost_or_of_another_size_has_a_rectangle_in_its_place_and_says_so() {
    let (mut doc, views) = scene(Scale::S5);
    let all = files(&views);
    let k9 = PanelObject::Footprint(rep(9));
    let other = (k9, StandIn::OtherSize { fits: Size2::new(45.0, 90.0), now: Size2::new(45.0, 100.0) });
    assert_eq!(stand_ins(&doc, PAGE, &Views::of(&doc, PAGE, &all)), [other]);
    let size = |p: &[PanelPart], n| {
        let b = covered(p, n);
        let d = (b.max - b.min) * 5.0;
        [d.x.round(), d.y.round()]
    };
    assert_eq!(size(&parts(&doc, &all), 9), [45.0, 100.0], "ECAD's size, never the picture stretched to it");
    // The ring is -T1's and -S1's.
    let mut some = all.clone();
    some.remove(&kept(&scene::ring()).0.0);
    let lost = [PanelObject::Footprint(rep(4)), PanelObject::Footprint(rep(10))].map(|of| (of, StandIn::Lost));
    let mut said = stand_ins(&doc, PAGE, &Views::of(&doc, PAGE, &some));
    said.retain(|s| s.0 != k9);
    assert_eq!(said, lost);
    let p = parts(&doc, &some);
    assert_eq!(size(&p, 4), [70.0, 70.0]);
    assert!(p.iter().filter(|x| x.of == PanelObject::Footprint(rep(4))).all(|x| !matches!(x.kind, EntityKind::Circle(_))));
    // Bytes that are no view are as good as none, and so are the plate's.
    let no_view = ecad_file::schema::asset_hash(b"{}");
    some.insert(no_view, b"{}".as_slice().into());
    doc.edit_parts(|p| p.enclosures.get_mut(&ENC).unwrap().in_3d.as_mut().unwrap().plate.view = ecad_model::objects::underlay::AssetHash(no_view));
    assert!(stand_ins(&doc, PAGE, &Views::of(&doc, PAGE, &some)).contains(&(PanelObject::Face(ENC, Face::Plate), StandIn::Lost)));
}

#[test]
fn a_moved_device_neither_reads_nor_parses_a_view_again() {
    let mut h = project(Scale::S5);
    let hash = kept(&contactor()).0;
    let look = |h: &mut H| {
        h.pv(|p, pg| {
            let files = pg.drawing_of(p, PAGE).unwrap().picture_files.clone();
            (files[&hash.0].clone(), Views::of(p.ledger.document(), PAGE, &files).get(&hash).unwrap().clone())
        })
    };
    let before = look(&mut h);
    place(&mut h, 1, |p| p.at = FacePt::new(90.0, 600.0));
    let after = look(&mut h);
    assert!(Arc::ptr_eq(&before.0, &after.0), "the same bytes");
    assert!(Arc::ptr_eq(&before.1, &after.1), "the same view");
    h.check();
}

#[test]
fn a_device_brought_forward_covers_the_other_whatever_was_drawn_first() {
    let mut h = project(Scale::S5);
    let first = |h: &mut H, n: u128| {
        h.pv(|p, pg| {
            let map = &p.pages.get(&PAGE).unwrap().map;
            let d = pg.drawing_of(p, PAGE).unwrap();
            d.model.iter().position(|e| map.get(e.handle) == Some(ecad_engine::Mapped::Panel(PanelObject::Footprint(rep(n))))).unwrap()
        })
    };
    assert!(first(&mut h, 3) < first(&mut h, 4));
    place(&mut h, 3, |p| p.in_3d.as_mut().unwrap().shape.as_mut().unwrap().front = Mm(200.0));
    assert!(first(&mut h, 3) > first(&mut h, 4) && first(&mut h, 3) > first(&mut h, 5));
    h.check();
}

#[test]
fn what_a_person_draws_on_the_page_is_over_the_devices() {
    let mut h = project(Scale::S5);
    // Typed at true size, as on every page to a scale: at 1:5 it is on paper from 100,100 to 200,150.
    h.cmdline("line 500,500 1000,750 ");
    let d = drawing(&mut h);
    let line = d.model.iter().position(|e| {
        e.common.layer != ecad_engine::panel::draw::LAYER && matches!(&e.kind, EntityKind::Line(l) if l.a.x == 100.0 && l.b.x == 200.0)
    });
    let last = d.model.iter().enumerate().filter(|(_, e)| area(&e.kind).is_some()).last().unwrap().0;
    assert!(line.unwrap() > last);
}

#[test]
fn a_cropped_view_cuts_pictures_at_its_edge() {
    let (mut doc, views) = scene(Scale::S2);
    // Through -K1, -T1's hole, -Q1 and -F1.
    for (lo, hi) in [([60.0, 230.0], [120.0, 280.0]), ([55.0, 560.0], [160.0, 645.0])] {
        let crop = Crop::Rect { lo: FacePt::new(lo[0], lo[1]), hi: FacePt::new(hi[0], hi[1]) };
        detail_page(&mut doc, crop);
        let p = parts_of(&doc, DETAIL, &files(&views));
        let of = |x: &&PanelPart| matches!(x.of, PanelObject::Footprint(_));
        let areas: Vec<&Wipeout> = p.iter().filter(of).filter_map(|x| area(&x.kind)).collect();
        assert!(areas.len() >= 2, "{}", areas.len());
        let window = areas.iter().map(|w| bounds(&w.boundary.points(0.001))).fold(Bounds2::EMPTY, |a, b| a.union(&b));
        let size = window.max - window.min;
        assert!(size.x <= (hi[0] - lo[0]) / 2.0 + 1e-6 && size.y <= (hi[1] - lo[1]) / 2.0 + 1e-6, "{window:?}");
        for w in areas {
            let edge = bounds(&w.boundary.points(0.001));
            for q in w.holes.iter().flat_map(|h| h.points(0.001)) {
                assert!(q.x > edge.min.x && q.x < edge.max.x && q.y > edge.min.y && q.y < edge.max.y, "a hole stays within its area");
            }
        }
        for x in p.iter().filter(of) {
            let points = match &x.kind {
                EntityKind::Line(l) => vec![l.a.xy(), l.b.xy()],
                EntityKind::LwPolyline(l) => Polyline { vertices: l.vertices.clone(), closed: l.closed }.tessellate(0.001),
                EntityKind::Arc(a) => {
                    [a.start, (a.start + a.end) / 2.0, a.end].map(|t| a.center.xy() + Vec2::new(t.cos(), t.sin()) * a.radius).to_vec()
                }
                _ => continue,
            };
            for q in points {
                let inside = q.x > window.min.x - 0.01 && q.x < window.max.x + 0.01 && q.y > window.min.y - 0.01 && q.y < window.max.y + 0.01;
                assert!(inside, "{q:?} outside {window:?}: {:?}", x.kind);
            }
        }
    }
}

#[test]
fn a_dxf_holds_each_device_as_one_group_with_its_picture() {
    let mut h = project(Scale::S5);
    let folder = tempfile::Builder::new().prefix("ecad-panel-dxf-").tempdir().unwrap();
    let v = h.run("exportdxf", json!({"folder": folder.path()})).unwrap();
    let files: Vec<String> = v["files"].as_array().unwrap().iter().map(|f| f["path"].as_str().unwrap().to_string()).collect();
    let read = |f: &String| ecad_engine::import::dxf_file::read(&std::fs::read(f).unwrap()).unwrap();
    let d = files.iter().map(read).find(|d| d.model.iter().any(|e| area(&e.kind).is_some())).expect("a page with blank areas");
    let screen = drawing(&mut h);
    let count = |d: &Drawing| d.model.iter().filter(|e| area(&e.kind).is_some()).count();
    assert_eq!(count(&d), count(&screen));
    // Every line of the layer that is a device's is in a group, and a group is picked as one.
    let grouped: Vec<_> = d.groups.iter().filter(|g| g.members.iter().any(|m| area(&d.model.get(*m).unwrap().kind).is_some())).collect();
    assert_eq!(grouped.len(), scene::stands().len() + 1, "each device, and the trunking run");
    assert!(grouped.iter().all(|g| g.selectable && g.members.len() > 1));
    let ring = grouped.iter().find(|g| g.members.iter().filter(|m| matches!(d.model.get(**m).unwrap().kind, EntityKind::Circle(_))).count() == 3);
    assert!(ring.is_some(), "the ring's circles go with it");
    assert!(d.model.iter().filter_map(|e| area(&e.kind)).any(|w| w.holes.len() == 1), "with its hole");
    // On the page itself a click takes the whole of one too.
    let on_page: Vec<_> = screen.groups.iter().filter(|g| g.members.iter().any(|m| area(&screen.model.get(*m).unwrap().kind).is_some())).collect();
    assert_eq!(on_page.len(), grouped.len());
    assert!(on_page.iter().all(|g| g.selectable));
    assert!(h.doc().devices().contains_key(&device(1)));
}

#[test]
fn a_strip_with_a_picture_has_its_numbers_on_a_detail_page_and_no_made_up_screws() {
    let mut h = project(Scale::S5);
    let first = h.first_page();
    h.activate(first);
    let strip: DeviceId = id(&h.run("place", json!({"symbol": "terminal_block", "at": [100, 150]})).unwrap(), "device");
    h.run("place", json!({"symbol": "terminal_block", "at": [130, 150], "device": strip.hex()})).unwrap();
    let (mut doc, views) = (h.doc(), files(&scene(Scale::S5).1));
    detail_page(&mut doc, Crop::Rail(RAIL));
    // The numbers and the made-up screws at -K1's place: the picture's own are 1.5 mm in radius on paper.
    let on = |doc: &Document, files: &PictureFiles| {
        let p = parts_of(doc, DETAIL, files);
        let at = |f: fn(&EntityKind) -> bool| p.iter().filter(|x| x.of == PanelObject::Footprint(rep(1)) && f(&x.kind)).count();
        (
            at(|k| matches!(k, EntityKind::Text(t) if ["1", "2"].contains(&t.value.as_str()))),
            at(|k| matches!(k, EntityKind::Circle(c) if c.radius < 1.45)),
        )
    };
    assert_eq!(on(&doc, &views), (0, 0), "a contactor has nothing made up");
    // The strip in its place: two terminals, each numbered at both edges.
    doc.edit_parts(|p| {
        let sheet = p.devices.get(&device(1)).unwrap().datasheet.clone();
        p.devices.get_mut(&strip).unwrap().datasheet = sheet;
        p.representations.get_mut(&rep(1)).unwrap().subject = Subject::Device(strip);
    });
    assert_eq!(on(&doc, &views), (4, 0), "with its picture");
    assert_eq!(on(&doc, &PictureFiles::default()), (4, 4), "without it, made-up screws");
    // Two positions 10 mm wide with end brackets beside them: the numbers stand at the positions, in the middle of the picture.
    doc.edit_parts(|p| {
        let sheet = &mut p.devices.get_mut(&strip).unwrap().datasheet;
        sheet.pitch = Some(Mm(10.0));
        let height = sheet.size.unwrap().height;
        let Form::Footprint(place) = &mut p.representations.get_mut(&rep(1)).unwrap().form else { panic!("a footprint") };
        let shape = place.in_3d.as_mut().unwrap().shape.as_mut().unwrap();
        shape.picture.fits = Size2 { width: Mm(20.0), height };
    });
    let parts = parts_of(&doc, DETAIL, &views);
    let mut at: Vec<f64> = (parts.iter().filter(|x| x.of == PanelObject::Footprint(rep(1))))
        .filter_map(|x| if let EntityKind::Text(t) = &x.kind { Some(t.align_pt.unwrap_or(t.insert).x) } else { None })
        .collect();
    at.sort_by(f64::total_cmp);
    assert_eq!(at.len(), 4);
    let blank = parts.iter().filter(|x| x.of == PanelObject::Footprint(rep(1))).find_map(|x| area(&x.kind)).unwrap();
    let Outline::Path(corners) = &blank.boundary else { panic!("a box") };
    let (lo, hi) = corners.iter().fold((f64::MAX, f64::MIN), |(lo, hi), c| (lo.min(c.p.x), hi.max(c.p.x)));
    let unit = (hi - lo) / 45.0;
    assert!((at[3] - at[0] - 10.0 * unit).abs() < 1e-6 && ((at[0] + at[3]) / 2.0 - (lo + hi) / 2.0).abs() < 1e-6, "{at:?} in {lo}..{hi}");
}

/// Straight pieces that follow what `k` draws; none for a text or a blank area.
fn drawn(k: &EntityKind) -> Vec<(Vec2, Vec2)> {
    let round = |c: Vec2, r: f64, a: f64, b: f64| (0..=64).map(|i| c + Vec2::from_angle(a + (b - a) * f64::from(i) / 64.0) * r).collect::<Vec<_>>();
    let points = match k {
        EntityKind::Line(l) => vec![l.a.xy(), l.b.xy()],
        EntityKind::LwPolyline(l) => Polyline { vertices: l.vertices.clone(), closed: l.closed }.tessellate(0.001),
        EntityKind::Circle(c) => round(c.center.xy(), c.radius, 0.0, std::f64::consts::TAU),
        EntityKind::Arc(a) => round(a.center.xy(), a.radius, a.start, a.end),
        _ => return Vec::new(),
    };
    points.windows(2).map(|w| (w[0], w[1])).collect()
}

/// The box device `n`'s tag prints in, and the line to it when it stands beside the device.
fn tag_of(doc: &Document, parts: &[PanelPart], n: u128) -> (Bounds2, Option<(Vec2, Vec2)>) {
    let key = ecad_model::objects::panel_labels::LabelKey {
        of: ecad_model::objects::panel_labels::Labelled::Footprint(rep(n)),
        shows: ecad_model::objects::panel_labels::LabelShows::Tag,
    };
    let styles = DrawStyles::new(doc, &ecad_model::palette::sheet::PAPER);
    let own: Vec<&PanelPart> = parts.iter().filter(|p| p.of == PanelObject::Label(key)).collect();
    let text = own.iter().find_map(|p| if let EntityKind::Text(t) = &p.kind { Some((t, p.text.unwrap())) } else { None });
    let (t, kind) = text.unwrap_or_else(|| panic!("device {n} has its tag"));
    let (along, up) = (ecad_engine::styles::draw::width_in(styles.fonts_for(kind), styles.style(kind), &t.value) / 2.0, t.height / 2.0);
    assert!(matches!(t.halign, ecad_canvas::doc::HAlign::Center), "device {n}: its tag found no place");
    let half = if t.rotation == 0.0 { Vec2::new(along, up) } else { Vec2::new(up, along) };
    let at = t.align_pt.unwrap().xy();
    (bounds(&[at - half, at + half]), own.iter().find_map(|p| if let EntityKind::Line(l) = &p.kind { Some((l.a.xy(), l.b.xy())) } else { None }))
}

/// Whether `a`–`b` comes into `area`.
fn enters((a, b): (Vec2, Vec2), area: &Bounds2) -> bool {
    (0..=200).map(|i| a + (b - a) * (f64::from(i) / 200.0)).any(|p| p.x > area.min.x && p.x < area.max.x && p.y > area.min.y && p.y < area.max.y)
}

#[test]
fn a_tag_stands_on_a_blank_patch_or_beside_its_device_with_a_line_to_its_outline() {
    let mut beside = 0;
    for scale in [Scale::S2, Scale::S4, Scale::S5, Scale::S10] {
        let (doc, views) = scene(scale);
        // The same drawing with no label on it: every line there is whole.
        let mut bare = doc.clone();
        bare.edit_parts(|p| p.pages.get_mut(&PAGE).unwrap().panel_labels.tag = None);
        let (p, bare) = (parts(&doc, &files(&views)), parts(&bare, &files(&views)));
        for d in scene::stands() {
            let what = format!("{} at {scale:?}", d.tag);
            let (text, leader) = tag_of(&doc, &p, d.n);
            let own = |x: &&PanelPart| x.of == PanelObject::Footprint(rep(d.n));
            for x in bare.iter().filter(own) {
                assert!(drawn(&x.kind).iter().all(|s| !enters(*s, &text)), "{what}: its tag stands on a line of the device: {:?}", x.kind);
            }
            let Some((from, end)) = leader else {
                let device = covered(&p, d.n);
                assert!(device.contains_box(&text), "{what}: a tag with no line to it is on its device");
                continue;
            };
            beside += 1;
            assert!(from.dist(end) > 0.1, "{what}");
            // It ends on the outline, not on the box round it.
            let rims = p.iter().filter(own).filter_map(|x| area(&x.kind)).flat_map(|w| w.boundary.points(0.001)).collect::<Vec<_>>();
            let near = rims.windows(2).map(|w| {
                let (along, to) = (w[1] - w[0], end - w[0]);
                (to - along * (to.dot(along) / along.dot(along).max(1e-12)).clamp(0.0, 1.0)).len()
            });
            assert!(near.fold(f64::INFINITY, f64::min) < 0.02, "{what}: its line ends at {end:?}, off the outline");
        }
        // A tag and its line leave the centre marks of a device in the door whole.
        for d in scene::stands().iter().filter(|d| d.face == Face::Door) {
            let (text, leader) = tag_of(&doc, &p, d.n);
            let c = covered(&p, d.n).center();
            let tip = 22.5 / 2.0 / scale.n() + 1.5;
            for mark in [Vec2::new(tip, 0.0), Vec2::new(0.0, tip)].map(|v| (c - v, c + v)) {
                assert!(!enters(mark, &text), "{} at {scale:?}", d.tag);
            }
            assert!(leader.is_none_or(|l| (l.1.x - c.x).abs() > 0.5), "{} at {scale:?}: in line with its centre mark", d.tag);
        }
    }
    assert!(beside > 0, "some devices are too narrow or too busy");
}

#[test]
fn a_bom_ref_is_never_turned() {
    let shows = |p: &PanelPart| matches!(p.of, PanelObject::Label(k) if k.shows == LabelShows::BomRef);
    for scale in [Scale::S2, Scale::S4, Scale::S5, Scale::S10] {
        let (mut doc, views) = scene(scale);
        doc.edit_parts(|p| p.pages.get_mut(&PAGE).unwrap().panel_labels.bom_ref = Some(LabelLook::Inline));
        let refs: Vec<PanelPart> = parts(&doc, &files(&views)).into_iter().filter(|p| shows(p) && p.text.is_some()).collect();
        assert!(!refs.is_empty(), "{scale:?}");
        for p in refs {
            let EntityKind::Text(t) = &p.kind else { panic!("{:?}", p.kind) };
            assert!(t.rotation.abs() < 1e-9, "{} at {scale:?} stands on its side", t.value);
        }
    }
}
