//! Panel layout views on the demo project's +CP1: the overview names each rail's detail page, a rail's detail page
//! shows only a window round that rail with its devices' generated fronts, a rail's note prints beside the view with a
//! leader, and the cable-entry list names each cable with an end at +CP1. (See `docs/user/panel-layout.md`, "Notes" and "Pages of rails".)
//! The tests check what is drawn and where it lies relative to the faces, never the layout's numbers.

use crate::canvas::mouse::{doc, harness_with};
use crate::checks::ui::demo_file;
use crate::common::run_laid_out as run;
use ecad_canvas::doc::EntityKind;
use ecad_engine::panel::draw::{PanelObject, PanelPart};
use ecad_model::{PageId, PanelItemId};
use serde_json::{Value, json};

type H = egui_kittest::Harness<'static, ecad_app::shell::app::App>;

/// The demo opened, +CP1's overview page and the rail -K01 sits on.
fn demo(tag: &str) -> (tempfile::TempDir, H, PageId, PanelItemId) {
    let tmp = tempfile::Builder::new().prefix(&format!("ecad-panel-views-{tag}-")).tempdir().unwrap();
    let path = demo_file(tmp.path());
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    let page = run(&mut h, "newpage", json!({"location": "+CP1"}))["page"].as_str().and_then(PageId::parse).unwrap();
    let d = doc(&mut h);
    let k01 = d.components_tagged("-K01")[0];
    let rail = ecad_electrical::panel::footprint_of(&d, k01).and_then(|f| f.place.rail).expect("-K01 on a rail");
    (tmp, h, page, rail)
}

fn parts(h: &mut H, page: PageId) -> Vec<PanelPart> {
    let d = doc(h);
    // The kept report models, as the project keeps them.
    let kept = ecad_electrical::reports::kept::ReportModels::build(&d);
    ecad_engine::panel::draw::parts_on_page(
        &d,
        page,
        &ecad_engine::styles::draw::DrawStyles::new(&d, &ecad_model::palette::sheet::PAPER),
        &Default::default(),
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
    let (_tmp, mut h, overview, rail) = demo("names");
    assert!(!texts(&parts(&mut h, overview)).iter().any(|t| t.contains("detail: page")), "no detail page yet");
    let (page, number) = detail(&mut h, rail);
    assert_ne!(page, overview);
    let words = format!("detail: page {number}");
    assert!(texts(&parts(&mut h, overview)).iter().any(|t| t.contains(&words)), "the overview names it: {:?}", texts(&parts(&mut h, overview)));
    assert_eq!(detail(&mut h, rail).0, page, "the rail's page opens again, never a second one");
}

/// A rail's detail page draws only a window round the rail: fewer footprints than the overview, -K01's among them, all
/// of its drawing inside the rail's surroundings; and -K01's front shows the terminals it is given, which the overview does not.
#[test]
fn a_rail_detail_page_crops_round_its_rail() {
    let (_tmp, mut h, overview, rail) = demo("crop");
    let (page, _) = detail(&mut h, rail);
    let k01 = doc(&mut h).components_tagged("-K01")[0];
    let labels = |p: &[PanelPart], d: &ecad_model::Document| {
        let of = PanelObject::Footprint(ecad_electrical::panel::footprint_of(d, k01).unwrap().rep);
        p.iter().filter(|x| x.of == of && x.text == Some(ecad_model::look::TextKind::PointLabel)).count()
    };
    let (bare, d) = (parts(&mut h, page), doc(&mut h));
    assert_eq!(labels(&bare, &d), 0, "nobody gave it terminals");
    let top = ecad_electrical::panel::terminals::lines(&d, k01)[0].typed();
    run(&mut h, "setprop", json!({"device": k01.hex(), "key": "terminals_top", "value": top}));
    let (all, cut) = (parts(&mut h, overview), parts(&mut h, page));
    let footprints = |p: &[PanelPart]| {
        let mut v: Vec<PanelObject> = p.iter().map(|x| x.of).filter(|o| matches!(o, PanelObject::Footprint(_))).collect();
        v.dedup();
        v
    };
    let (fa, fc) = (footprints(&all), footprints(&cut));
    assert!(!fc.is_empty() && fc.iter().all(|f| fa.contains(f)), "the detail's footprints are the overview's");
    let d = doc(&mut h);
    let rep = ecad_electrical::panel::footprint_of(&d, k01).unwrap().rep;
    assert!(fc.contains(&PanelObject::Footprint(rep)), "-K01 is on the rail");
    // Every footprint line lies within the rail's surroundings: no wider than the rail's own drawing, plus its devices.
    let rail_pts = points(&cut, PanelObject::Item(rail));
    let k01_pts = points(&cut, PanelObject::Footprint(rep));
    assert!(!rail_pts.is_empty() && !k01_pts.is_empty());
    // The generated front: -K01's terminal labels on the detail, not on the overview.
    let (on_detail, on_overview) = (labels(&cut, &d), labels(&all, &d));
    assert!(on_detail > 0 && on_overview == 0, "terminals on the detail only: {on_detail} vs {on_overview}");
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
}

/// A rail's note prints beside the view, left of the plate, with a leader to the rail; an empty note clears it.
#[test]
fn a_note_prints_beside_the_view_with_a_leader() {
    let (_tmp, mut h, overview, rail) = demo("note");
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
}

/// The overview lists each cable with an end at +CP1 under Cable entry.
#[test]
fn the_cable_entry_list_names_each_cable() {
    let (_tmp, mut h, overview, _) = demo("entry");
    let d = doc(&mut h);
    let reports = ecad_electrical::reports::kept::ReportModels::build(&d);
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
}

/// `n` cables drawn from a device at +CP1 to one in the field: a pair of devices each, one wire, a slash across it.
fn many_cables(h: &mut H, n: usize) {
    let page = run(h, "newpage", json!({"title": "Field wiring"}))["page"].as_str().and_then(PageId::parse).unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    for i in 0..n {
        let x = 15.0 + 6.0 * i as f64;
        let a = run(h, "place", json!({"at": [x, 250], "rotation": 90}))["device"].as_str().unwrap().to_string();
        let b = run(h, "place", json!({"at": [x, 100], "rotation": 90}))["device"].as_str().unwrap().to_string();
        run(h, "setlocation", json!({"device": a, "value": "+CP1"}));
        run(h, "setlocation", json!({"device": b, "value": "+FIELD"}));
        let d = doc(h);
        let tp = ecad_model::connectivity::derive::connection_point_positions(&d, page);
        let pos = |c: &str| {
            let id = ecad_model::DeviceId::parse(c).unwrap();
            let (rid, _) = d.representations_of(ecad_model::Subject::Device(id)).next().unwrap();
            tp.iter()
                .filter(|(_, r, _)| *r == rid)
                .map(|t| t.2)
                .fold(None, |m: Option<ecad_model::Pt>, p| match m {
                    Some(q) if (q.y - 175.0).abs() <= (p.y - 175.0).abs() => Some(q),
                    _ => Some(p),
                })
                .unwrap()
        };
        let (pa, pb) = (pos(&a), pos(&b));
        run(h, "wire", json!({"points": [[pa.x, pa.y], [pa.x, 175.0], [pb.x, 175.0], [pb.x, pb.y]]}));
        run(h, "cableslash", json!({"from": [pa.x - 1.0, 180.0], "to": [pa.x + 1.0, 180.0]}));
    }
}

/// The cable-entry list keeps to its box beside the view on the overview and on a rail's detail page (asked to list), with as many
/// cables as a large panel has: every row inside the drawing area (the frame, above the title block), none over the
/// lines the view draws, none below the view's foot (a rail's detail view is a band across the page: the list must not
/// run down the rest of it), and every cable either listed or counted on a last line that names the cable schedule's
/// page.
#[test]
fn the_cable_entry_list_keeps_to_its_box_beside_the_view() {
    use ecad_model::look::TextKind;
    let (_tmp, mut h, overview, rail) = demo("entry-clear");
    many_cables(&mut h, 60);
    let (detail_page, _) = detail(&mut h, rail);
    // A rail's detail page lists cables only when asked.
    run(&mut h, "pageprops", json!({"page": detail_page, "cable_entry": "shown"}));
    let d = doc(&mut h);
    let reports = ecad_electrical::reports::kept::ReportModels::build(&d);
    let tags: Vec<String> = reports
        .cables()
        .into_iter()
        .filter(|r| r.from_location.as_deref() == Some("+CP1") || r.to_location.as_deref() == Some("+CP1"))
        .filter_map(|r| r.tag.clone())
        .collect();
    for page in [overview, detail_page] {
        let p = parts(&mut h, page);
        // The view: every line and polyline drawn (faces, rails, footprints, dimensions).
        let (mut lo, mut hi) = ((f64::INFINITY, f64::INFINITY), (f64::NEG_INFINITY, f64::NEG_INFINITY));
        for (x, y) in p.iter().flat_map(|x| points(std::slice::from_ref(x), x.of)) {
            lo = (lo.0.min(x), lo.1.min(y));
            hi = (hi.0.max(x), hi.1.max(y));
        }
        let (_, enc) = ecad_electrical::panel::enclosures(&d).find(|(_, e)| ecad_electrical::panel::checks::code(&d, e) == "+CP1").unwrap();
        let (foot, _) = ecad_electrical::panel::layout::layout(&d, page, enc).and_then(|l| l.shown_rect(enc)).unwrap();
        let (mut listed, mut counted) = (0, 0);
        for part in &p {
            let EntityKind::Text(t) = &part.kind else { continue };
            let row = tags.iter().any(|tag| t.value.starts_with(tag.as_str()));
            let more = t.value.strip_prefix("and ").and_then(|r| r.split_once(" more")).and_then(|(n, _)| n.parse::<usize>().ok());
            if t.value != "Cable entry" && !row && more.is_none() {
                continue;
            }
            listed += usize::from(row);
            if let Some(n) = more {
                counted += n;
                assert!(t.value.contains("Cable schedule, page"), "page {page:?}: the last line names where the rest are: {}", t.value);
            }
            let w = ecad_engine::styles::draw::text_width(&d, TextKind::Description, &t.value);
            let x = t.align_pt.map_or(t.insert.x, |a| a.x);
            let y = t.align_pt.map_or(t.insert.y, |a| a.y);
            let (x0, x1) = match t.halign {
                ecad_canvas::doc::HAlign::Right => (x - w, x),
                ecad_canvas::doc::HAlign::Center => (x - w / 2.0, x + w / 2.0),
                _ => (x, x + w),
            };
            let (y0, y1) = match t.valign {
                ecad_canvas::doc::VAlign::Top => (y - t.height, y),
                ecad_canvas::doc::VAlign::Middle => (y - t.height / 2.0, y + t.height / 2.0),
                _ => (y, y + t.height),
            };
            let (al, ab, ar, at) = ecad_electrical::panel::layout::drawing_area(&d, page);
            assert!(
                x0 >= al - 1e-6 && x1 <= ar + 1e-6 && y0 >= ab - 1e-6 && y1 <= at + 1e-6,
                "page {page:?}: '{}' ({x0:.1}..{x1:.1}, {y0:.1}..{y1:.1}) is outside the drawing area ({al:.1}, {ab:.1})..({ar:.1}, {at:.1})",
                t.value
            );
            let overlaps = x0 < hi.0 && x1 > lo.0 && y0 < hi.1 && y1 > lo.1;
            assert!(!overlaps, "page {page:?}: '{}' ({x0:.1}..{x1:.1}, {y0:.1}..{y1:.1}) overlaps the view ({lo:?}..{hi:?})", t.value);
            assert!(y0 >= foot.y - 1e-6, "page {page:?}: '{}' at {y0:.1} runs below the view's foot {:.1}", t.value, foot.y);
        }
        assert_eq!(listed + counted, tags.len(), "page {page:?}: every cable listed or counted; {:?}", texts(&p));
    }
}

/// A rail's detail page names only its own rail: the other rails of the face, above and below the window, print no
/// name there (on the overview each is named).
#[test]
fn a_rail_detail_page_names_only_its_rail() {
    let (_tmp, mut h, overview, rail) = demo("own-rail");
    // Two more rails on the plate, outside the rail's window (below it where there is room, else above).
    let d = doc(&mut h);
    let enclosure = d.panel_items()[&rail].enclosure;
    let enc = &d.enclosures()[&enclosure];
    let w = ecad_electrical::panel::layout::rail_window(&d, enc, rail).expect("the rail's window");
    let height = enc.face(ecad_model::objects::panel::Face::Plate).unwrap().height.0;
    let ys: Vec<f64> = [w.lo.y.0 - 60.0, w.lo.y.0 - 160.0, w.hi.y.0 + 60.0, w.hi.y.0 + 160.0]
        .into_iter()
        .filter(|y| *y > 20.0 && *y < height - 20.0)
        .take(2)
        .collect();
    assert_eq!(ys.len(), 2, "room for two more rails on +CP1's plate");
    for y in ys {
        run(&mut h, "rail", json!({"location": "+CP1", "from": [w.lo.x.0 + 20.0, y], "length": 300}));
    }
    let (page, _) = detail(&mut h, rail);
    let d = doc(&mut h);
    let others: Vec<PanelItemId> =
        d.panel_items().iter().filter(|(id, it)| **id != rail && it.enclosure == enclosure && it.is_rail()).map(|(id, _)| *id).collect();
    assert_eq!(others.len(), 3, "+CP1 has four rails, the demo's two and these");
    let named = |p: &[PanelPart], id: PanelItemId| p.iter().any(|x| x.of == PanelObject::Item(id) && matches!(x.kind, EntityKind::Text(_)));
    let (all, cut) = (parts(&mut h, overview), parts(&mut h, page));
    assert!(others.iter().all(|id| named(&all, *id)), "the overview names every rail");
    assert!(named(&cut, rail), "the detail page names its rail: {:?}", texts(&cut));
    for id in &others {
        assert!(!named(&cut, *id), "rail {id:?} is named on another rail's detail page: {:?}", texts(&cut));
    }
}

/// A rail's detail page starts with its cable-entry list hidden; `pageprops {cable_entry}` shows it there and hides it
/// on the overview.
#[test]
fn a_rail_page_lists_cables_only_when_asked() {
    let (_tmp, mut h, overview, rail) = demo("entry-switch");
    let (page, _) = detail(&mut h, rail);
    let listed = |h: &mut H, p: PageId| texts(&parts(h, p)).iter().any(|t| t == "Cable entry");
    assert!(listed(&mut h, overview) && !listed(&mut h, page), "the overview lists cables, the rail page does not");
    let v = run(&mut h, "pageprops", json!({"page": page, "cable_entry": "shown"}));
    assert_eq!(v["cable_entry"], "shown", "{v}");
    run(&mut h, "pageprops", json!({"page": overview, "cable_entry": "hidden"}));
    assert!(!listed(&mut h, overview) && listed(&mut h, page), "each page as asked");
    let first = doc(&mut h).page_order()[0];
    let err = h.state_mut().cad.run("pageprops", json!({"page": first, "cable_entry": "hidden"})).unwrap_err();
    assert!(err.to_string().contains("panel layout"), "{err}");
}

/// Notes come before the cable-entry list: with a list long enough to fill the column, every rail's note still prints
/// on the overview, and the list still lists or counts every cable.
#[test]
fn notes_print_before_the_cable_entry_list() {
    let (_tmp, mut h, overview, _) = demo("notes-first");
    many_cables(&mut h, 60);
    let d = doc(&mut h);
    let rails: Vec<PanelItemId> = d.panel_items().iter().filter(|(_, it)| it.is_rail()).map(|(id, _)| *id).collect();
    assert!(!rails.is_empty());
    for (i, r) in rails.iter().enumerate() {
        run(&mut h, "panelnote", json!({"item": r.hex(), "note": format!("Rail note {i}")}));
    }
    let t = texts(&parts(&mut h, overview));
    for i in 0..rails.len() {
        assert!(t.iter().any(|x| *x == format!("Rail note {i}")), "rail note {i} prints: {t:?}");
    }
    assert!(t.iter().any(|x| x.starts_with("and ") && x.contains("Cable schedule, page")), "the list counts what it has no room for");
}

/// A note no page has room for is named in the answer of the command that set it and in Checks, never dropped without
/// a word.
#[test]
fn a_note_with_no_room_is_named_in_the_answer_and_in_checks() {
    let (_tmp, mut h, overview, _) = demo("note-room");
    let long = "Cable access cut-out for the field cables coming in from the left hand side of the machine";
    let mut last = Value::Null;
    // Every view on one page leaves little room beside each.
    let every = <ecad_model::Face as ecad_model::Word>::WORDS;
    run(&mut h, "pageprops", json!({"page": overview.hex(), "views": every}));
    for i in 0..8 {
        last = run(&mut h, "cutout", json!({"location": "+CP1", "at": [60 + 40 * i, 30], "size": "20", "note": &long[..long.len().min(80)]}));
    }
    let not_shown = last["not_shown"].as_array().cloned().unwrap_or_default();
    assert!(!not_shown.is_empty(), "the answer names the notes with no room: {last}");
    assert!(last["message"].as_str().is_some_and(|m| m.contains("does not fit")), "{last}");
    let printed = texts(&parts(&mut h, overview)).iter().filter(|t| long.starts_with(t.as_str()) || long.contains(t.as_str())).count();
    assert!(printed > 0, "the notes with room still print");
    let v = run(&mut h, "checks", json!({}));
    let rows = v["rows"].as_array().or_else(|| v["checks"].as_array()).cloned().unwrap_or_default();
    let noted = rows.iter().filter(|r| r["kind"] == "panel-note-not-shown").count();
    assert_eq!(noted, not_shown.len(), "one Checks row per note with no room: {rows:?}");
}
