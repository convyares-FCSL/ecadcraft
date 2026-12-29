//! A busbar across devices on one rail is one device: its ends Auto or picked, its place drawn from the devices there and never stored,
//! one row on the BOM, listed by Checks when it is not drawn, laid by clicks.

use crate::common::{H, id, place};

use ecad_canvas::Input;
use ecad_canvas::doc::EntityKind;
use ecad_canvas::geom::Vec2;
use ecad_electrical::devices::tags::tag_words;
use ecad_electrical::panel::{busbar_devices, busbar_ends, busbar_place, busbar_span, footprint_area, footprint_of, to_place};
use ecad_electrical::reports::kept::ReportModels;
use ecad_electrical::reports::{BomRow, Group};
use ecad_engine::panel::draw::{PanelObject, PanelPart, parts_on_page};
use ecad_engine::styles::draw::DrawStyles;
use ecad_model::{DeviceId, PageId, PanelItemId, WireId};
use serde_json::json;

fn device(h: &mut H, at: (f64, f64)) -> DeviceId {
    let v = place(h, "coil", at);
    let d = v["device"].as_str().unwrap().to_string();
    h.run("setprop", json!({"device": d, "key": "location", "value": "+CP1"})).unwrap();
    h.run("setprop", json!({"device": d, "key": "size", "value": "45x90x75"})).unwrap();
    h.run("setprop", json!({"device": d, "key": "mounting", "value": "rail"})).unwrap();
    id(&v, "device")
}

/// +CP1's overview with a rail and three devices butted on it, and a fourth device placed off any rail.
fn panel(seed: u64) -> (H, PageId, PanelItemId, Vec<DeviceId>) {
    let mut h = H::new(seed);
    let k: Vec<DeviceId> = (0..4).map(|i| device(&mut h, (100.0 + 50.0 * i as f64, 100.0))).collect();
    let page: PageId = id(&h.run("newpage", json!({"location": "+CP1"})).unwrap(), "page");
    let rail: PanelItemId = id(&h.run("rail", json!({"location": "+CP1", "from": [20, 600], "length": 400})).unwrap(), "item");
    for (i, d) in k.iter().take(3).enumerate() {
        h.run("placefootprint", json!({"device": d.hex(), "page": page, "at": [100.0 + 45.0 * i as f64, 600], "rail": rail})).unwrap();
    }
    h.run("placefootprint", json!({"device": k[3].hex(), "page": page, "at": [100, 300]})).unwrap();
    (h, page, rail, k)
}

fn bom(h: &mut H) -> Vec<BomRow> {
    h.run("bom", json!({})).unwrap();
    h.cfg(|p| p.reports().bom_with(Group::Part, false))
}

/// A busbar over devices `over`, its runs drawn between their symbols, tagged by the project.
fn run_over(h: &mut H, over: &[DeviceId]) -> DeviceId {
    let doc = h.doc();
    let first = |d: DeviceId| doc.connection_points_of(d).map(|(t, _)| t).next().unwrap().hex();
    let mut bar = None;
    for w in over.windows(2) {
        let wire = h.run("connectpoints", json!({"from": first(w[0]), "to": first(w[1])})).unwrap()["wire"].clone();
        let runs = bar.map_or_else(|| json!({"wires": [wire]}), |b: DeviceId| json!({"wires": [wire], "device": b.hex()}));
        bar = Some(id(&h.run("busbar", runs).unwrap(), "device"));
    }
    bar.expect("two devices")
}

/// The Qty of busbar `d`'s rows on the BOM.
fn qty(h: &mut H, d: DeviceId) -> Vec<String> {
    let tag = tag_words(&h.doc(), d);
    bom(h).iter().filter(|r| r.tags.contains(&tag)).map(BomRow::qty_text).collect()
}

fn metres(h: &mut H, d: DeviceId) -> f64 {
    let q = qty(h, d);
    assert_eq!(q.len(), 1, "one row: {q:?}");
    q[0].strip_suffix(" m").and_then(|m| m.parse::<f64>().ok()).expect("in metres") * 1000.0
}

/// The devices at busbar `d`'s ends, when it is drawn.
fn ends(h: &mut H, d: DeviceId) -> Option<(DeviceId, DeviceId)> {
    let doc = h.doc();
    let (_, it) = busbar_place(&doc, d).expect("it is laid");
    busbar_span(&doc, it).and(busbar_ends(&doc, it))
}

fn same_as_built(h: &mut H) {
    let (kept, built) = h.cfg(|p| (p.reports().clone(), ReportModels::build_with(p.ledger.document(), &ecad_engine::styles::draw::LOOK)));
    assert_eq!(kept.bom_with(Group::Part, false), built.bom_with(Group::Part, false));
}

/// Devices `a` to `b`'s span along the rail, face mm.
fn span(h: &mut H, a: DeviceId, b: DeviceId) -> f64 {
    let doc = h.doc();
    let r = |d: DeviceId| footprint_area(&doc, &footprint_of(&doc, d).unwrap());
    let (ra, rb) = (r(a), r(b));
    ra.x1.max(rb.x1) - ra.x0.min(rb.x0)
}

fn parts(h: &mut H, page: PageId) -> Vec<PanelPart> {
    let doc = h.doc();
    parts_on_page(&doc, page, &DrawStyles::new(&doc, &ecad_model::palette::sheet::PAPER), &Default::default(), None)
}

/// The x and y extents of what is drawn for `of` (lines and polylines).
fn extent(parts: &[PanelPart], of: PanelObject) -> Option<((f64, f64), (f64, f64))> {
    let pts: Vec<(f64, f64)> = parts
        .iter()
        .filter(|p| p.of == of)
        .flat_map(|p| match &p.kind {
            EntityKind::Line(l) => vec![(l.a.x, l.a.y), (l.b.x, l.b.y)],
            EntityKind::LwPolyline(l) => l.vertices.iter().map(|v| (v.p.x, v.p.y)).collect(),
            _ => Vec::new(),
        })
        .collect();
    let (xs, ys): (Vec<f64>, Vec<f64>) = pts.into_iter().unzip();
    let range = |v: &[f64]| (v.iter().copied().fold(f64::INFINITY, f64::min), v.iter().copied().fold(f64::NEG_INFINITY, f64::max));
    (!xs.is_empty()).then(|| (range(&xs), range(&ys)))
}

fn checks_of(h: &mut H, kind: &str) -> usize {
    let v = h.run("checks", json!({})).unwrap();
    let rows = v["rows"].as_array().or_else(|| v["checks"].as_array()).cloned().unwrap_or_default();
    rows.iter().filter(|r| r["kind"] == kind).count()
}

/// One length of comb busbar cut for two rails is a tag in each place. In pieces each tag is one bought; in metres with the length it is
/// sold in, both cuts come from the one piece bought, and from two when one is too short for both.
#[test]
fn one_length_cut_for_two_rails_is_bought_once() {
    let (mut h, page, _, k) = panel(0x73_08);
    let low: PanelItemId = id(&h.run("rail", json!({"location": "+CP1", "from": [20, 400], "length": 400})).unwrap(), "item");
    let first = h.first_page();
    h.activate(first);
    let more: Vec<DeviceId> = (0..2).map(|i| device(&mut h, (100.0 + 50.0 * i as f64, 150.0))).collect();
    for (i, d) in more.iter().enumerate() {
        h.run("placefootprint", json!({"device": d.hex(), "page": page, "at": [100.0 + 45.0 * i as f64, 400], "rail": low})).unwrap();
    }
    let lay = |h: &mut H, a: DeviceId, b: DeviceId| -> DeviceId {
        let item: PanelItemId = id(&h.run("panelbusbar", json!({"from": a.hex(), "to": b.hex()})).unwrap(), "item");
        h.doc().panel_items()[&item].busbar().unwrap()
    };
    let bars = [lay(&mut h, k[0], k[2]), lay(&mut h, more[0], more[1])];
    let part = |h: &mut H, more: serde_json::Value| {
        for d in bars {
            let mut p = json!({"device": d.hex(), "manufacturer": "Generic", "manufacturer_part_no": "COMB-1"});
            p.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            h.run("partset", p).unwrap();
        }
    };
    let bought = |h: &mut H| -> Vec<String> {
        let rows = bom(h);
        rows.iter().filter(|r| r.manufacturer_part_no.as_deref() == Some("COMB-1")).map(BomRow::qty_text).collect()
    };
    part(&mut h, json!({}));
    assert_eq!(bought(&mut h), ["2"], "each tag is a piece until its part says it is cut");
    part(&mut h, json!({"unit": "m", "stock_length": 1}));
    assert_eq!(bought(&mut h), ["1 \u{d7} 1 m"], "0.135 and 0.09 m from one piece");
    part(&mut h, json!({"stock_length": "0.2"}));
    assert_eq!(bought(&mut h), ["2 \u{d7} 0.2 m"]);
    same_as_built(&mut h);
}

/// What Checks says of busbars on two rails.
fn on_two_rails(h: &mut H, what: &str) -> Vec<String> {
    h.checks_as_built(what);
    let v = h.run("checks", json!({})).unwrap();
    let rows = v["rows"].as_array().or_else(|| v["checks"].as_array()).cloned().unwrap_or_default();
    rows.iter().filter(|r| r["kind"] == "busbar-two-rails").map(|r| r["text"].as_str().unwrap().to_string()).collect()
}

/// One busbar over breakers on two rails is counted for the rail it lies on, and Checks names both until each piece has a tag of its own. The
/// rows follow what is moved, renumbered and taken away, on this enclosure and on another.
#[test]
fn a_busbar_joining_devices_on_another_rail_is_a_row_until_that_piece_has_its_own_tag() {
    let (mut h, page, rail, k) = panel(0x73_09);
    let add_rail = |h: &mut H, code: &str, y: i32| -> PanelItemId {
        id(&h.run("rail", json!({"location": code, "from": [20, y], "length": 400})).unwrap(), "item")
    };
    let low = add_rail(&mut h, "+CP1", 200);
    let first = h.first_page();
    h.activate(first);
    let more: Vec<DeviceId> = (0..2).map(|i| device(&mut h, (100.0 + 50.0 * i as f64, 150.0))).collect();
    let put = |h: &mut H, d: DeviceId, page: PageId, x: f64, y: i32, rail: PanelItemId| {
        if footprint_of(&h.doc(), d).is_some() {
            h.run("removefootprint", json!({"device": d.hex()})).unwrap();
        }
        h.run("placefootprint", json!({"device": d.hex(), "page": page, "at": [x, y], "rail": rail})).unwrap();
    };
    let bar = run_over(&mut h, &[k[0], k[1], more[0], more[1]]);
    h.run("panelbusbar", json!({"device": bar.hex(), "rail": rail})).unwrap();
    assert!(on_two_rails(&mut h, "laid").is_empty(), "a device with no place says nothing");

    put(&mut h, more[0], page, 100.0, 200, low);
    put(&mut h, more[1], page, 145.0, 200, low);
    let said = |n: usize, code: &str| {
        format!("-WB01 is counted for rail 1 on +CP1 only, but also joins devices on rail {n} on {code}: give the piece there its own tag")
    };
    assert_eq!(on_two_rails(&mut h, "two rails"), [said(2, "+CP1")], "one row a rail, however many devices");
    let middle = add_rail(&mut h, "+CP1", 400);
    assert_eq!(on_two_rails(&mut h, "a rail between"), [said(3, "+CP1")]);
    h.run("deletepanelitem", json!({"item": middle})).unwrap();

    // The other piece in another enclosure.
    for d in &more {
        h.run("setprop", json!({"device": d.hex(), "key": "location", "value": "+CP2"})).unwrap();
    }
    let there: PageId = id(&h.run("newpage", json!({"location": "+CP2"})).unwrap(), "page");
    let far = add_rail(&mut h, "+CP2", 300);
    put(&mut h, more[0], there, 100.0, 300, far);
    put(&mut h, more[1], there, 145.0, 300, far);
    assert_eq!(on_two_rails(&mut h, "another enclosure"), [said(1, "+CP2")]);
    add_rail(&mut h, "+CP2", 500);
    assert_eq!(on_two_rails(&mut h, "a rail above it there"), [said(2, "+CP2")]);
    h.run("removefootprint", json!({"device": more[1].hex()})).unwrap();
    assert_eq!(on_two_rails(&mut h, "one device left there").len(), 1);
    h.run("removefootprint", json!({"device": more[0].hex()})).unwrap();
    assert!(on_two_rails(&mut h, "none left there").is_empty());
    h.run("undo", json!({})).unwrap();
    assert_eq!(on_two_rails(&mut h, "undone").len(), 1);

    put(&mut h, more[1], there, 145.0, 300, far);

    // A tag of its own for the piece there. The run from one rail to the other is still a run of the first.
    let doc = h.doc();
    let there_ends = |w: &WireId| {
        let on = |p| doc.connection_points()[&p].device().is_some_and(|d| more.contains(&d));
        doc.wires()[w].ends.into_iter().filter(|p| on(*p)).count()
    };
    let runs = |n: usize| doc.runs_of(bar).filter(|w| there_ends(w) == n).map(|w| w.hex()).collect::<Vec<_>>();
    assert_eq!((runs(2).len(), runs(1).len()), (1, 1));
    h.run("busbar", json!({"wires": runs(2)})).unwrap();
    assert_eq!(on_two_rails(&mut h, "two tags, and a run between the rails").len(), 1);
    h.run("busbar", json!({"wires": runs(1), "device": null})).unwrap();
    assert!(on_two_rails(&mut h, "a wire between the rails").is_empty());
}

/// Laid with Auto ends it lies from the first to the last device its runs join, on their tops, and follows them: the drawing, the Checks
/// and its row in metres.
#[test]
fn a_busbar_on_auto_lies_over_the_devices_its_runs_join_and_follows_them() {
    let (mut h, page, rail, k) = panel(0x5f_01);
    let bar = run_over(&mut h, &k[..2]);
    let said = h.run("panelbusbar", json!({"device": bar.hex(), "rail": rail})).unwrap();
    let item: PanelItemId = id(&said, "item");
    assert_eq!(ends(&mut h, bar), Some((k[0], k[1])));
    assert!(!to_place(&h.doc(), h.doc().panel_items()[&item].enclosure).contains(&bar), "it is in the panel");

    let doc = h.doc();
    let rep = |d: DeviceId| footprint_of(&doc, d).unwrap().rep;
    let p = parts(&mut h, page);
    let ((bx0, bx1), (by0, _)) = extent(&p, PanelObject::Item(item)).expect("the bar is drawn");
    let ((ax0, _), (_, ay1)) = extent(&p, PanelObject::Footprint(rep(k[0]))).unwrap();
    let ((_, cx1), _) = extent(&p, PanelObject::Footprint(rep(k[1]))).unwrap();
    assert!((bx0 - ax0).abs() < 1e-6 && (bx1 - cx1).abs() < 1e-6, "from the first device's edge to the last's");
    assert!(by0 >= ay1 - 1e-6, "on the devices' tops");
    h.run("panelbusbar", json!({"item": item, "edge": "bottom"})).unwrap();
    let (_, (_, y1)) = extent(&parts(&mut h, page), PanelObject::Item(item)).unwrap();
    assert!(y1 < by0, "on their bottom edge");

    h.run("partset", json!({"device": bar.hex(), "manufacturer_part_no": "BB-9", "unit": "m"})).unwrap();
    let first = span(&mut h, k[0], k[1]);
    assert!((metres(&mut h, bar) - first).abs() < 1.0, "as long as the devices");
    same_as_built(&mut h);
    // A run to the third device takes the bar there.
    let doc = h.doc();
    let point = |d: DeviceId| doc.connection_points_of(d).map(|(t, _)| t).next().unwrap().hex();
    let more = h.run("connectpoints", json!({"from": point(k[1]), "to": point(k[2])})).unwrap()["wire"].clone();
    h.run("busbar", json!({"wires": [more], "device": bar.hex()})).unwrap();
    assert_eq!(ends(&mut h, bar), Some((k[0], k[2])));
    let all = span(&mut h, k[0], k[2]);
    assert!((metres(&mut h, bar) - all).abs() < 1.0 && all > first, "the row followed the run");
    same_as_built(&mut h);
    h.run("panelmove", json!({"device": k[2].hex(), "by": [60, 0]})).unwrap();
    assert!((metres(&mut h, bar) - all - 60.0).abs() < 1.0, "and the device");
    same_as_built(&mut h);

    // With none of its devices on the rail it is not drawn, has no metres, and Checks says so.
    assert_eq!(checks_of(&mut h, "busbar-off-rail"), 0);
    for d in &k[..3] {
        h.run("removefootprint", json!({"device": d.hex()})).unwrap();
    }
    assert_eq!(ends(&mut h, bar), None);
    assert!(extent(&parts(&mut h, page), PanelObject::Item(item)).is_none());
    assert_eq!(qty(&mut h, bar), [""], "in metres it has no quantity");
    assert_eq!(checks_of(&mut h, "busbar-off-rail"), 1);
    same_as_built(&mut h);
}

/// The two ends picked stay picked, whatever its runs join; one that leaves the rail leaves it not drawn.
#[test]
fn picked_ends_stay_and_one_that_leaves_its_rail_is_named() {
    let (mut h, _page, _rail, k) = panel(0x5f_03);
    let bar = run_over(&mut h, &k[..2]);
    h.run("panelbusbar", json!({"device": bar.hex(), "from": k[2].hex(), "to": k[0].hex()})).unwrap();
    assert_eq!(ends(&mut h, bar), Some((k[2], k[0])));
    let doc = h.doc();
    assert_eq!(busbar_devices(&doc, busbar_place(&doc, bar).unwrap().1), k[..3], "every device it lies across, in rail order");
    // In pieces it is one, however long, and its row has its own tag alone.
    h.run("partset", json!({"device": bar.hex(), "manufacturer_part_no": "BB-9"})).unwrap();
    assert_eq!(qty(&mut h, bar), ["1"]);
    h.run("removefootprint", json!({"device": k[2].hex()})).unwrap();
    assert_eq!(ends(&mut h, bar), None);
    assert_eq!(checks_of(&mut h, "busbar-off-rail"), 1);
    assert_eq!(qty(&mut h, bar), ["1"], "bought all the same");
    // Auto again: its runs are still on the rail.
    let item = busbar_place(&h.doc(), bar).unwrap().0;
    h.run("panelbusbar", json!({"item": item, "from": null, "to": null})).unwrap();
    assert_eq!(ends(&mut h, bar), Some((k[0], k[1])));
    assert_eq!(checks_of(&mut h, "busbar-off-rail"), 0);
    same_as_built(&mut h);
}

/// A new one is a device of the project, at the enclosure's location; it lies in one place, and both go with the device.
#[test]
fn a_new_busbar_is_one_device_in_one_place() {
    let (mut h, _page, rail, k) = panel(0x5f_02);
    let devices = h.doc().devices().len();
    let over = json!({"from": k[0].hex(), "to": k[1].hex()});
    let item: PanelItemId = id(&h.run("panelbusbar", over).unwrap(), "item");
    let doc = h.doc();
    let bar = doc.panel_items()[&item].busbar().unwrap();
    assert_eq!(doc.devices().len(), devices + 1);
    assert_eq!(tag_words(&doc, bar), "-WB01");
    assert_eq!(ecad_electrical::panel::enclosure_of(&doc, bar), Some(doc.panel_items()[&item].enclosure));
    // Laid again it is moved.
    let again: PanelItemId = id(&h.run("panelbusbar", json!({"device": "-WB01", "from": k[1].hex(), "to": k[2].hex()})).unwrap(), "item");
    assert_eq!((again, ends(&mut h, bar)), (item, Some((k[1], k[2]))));
    let err = h.run("placefootprint", json!({"device": bar.hex(), "at": [100, 200]})).unwrap_err();
    assert!(err.contains("-WB01"), "one place only: {err}");

    // Taken off the panel it is to place again; deleting its rail takes the place too.
    h.run("deletepanelitem", json!({"item": item})).unwrap();
    assert!(h.doc().devices().contains_key(&bar) && busbar_place(&h.doc(), bar).is_none());
    h.run("panelbusbar", json!({"device": bar.hex(), "rail": rail})).unwrap();
    h.run("deletepanelitem", json!({"item": rail})).unwrap();
    assert!(h.doc().devices().contains_key(&bar) && busbar_place(&h.doc(), bar).is_none(), "it went with its rail, the device stays");
}

/// Deleting the device takes its place, and one undo brings back both.
#[test]
fn a_deleted_busbar_takes_its_place_with_it() {
    let (mut h, _page, _rail, k) = panel(0x5f_04);
    let item: PanelItemId = id(&h.run("panelbusbar", json!({"from": k[0].hex(), "to": k[1].hex()})).unwrap(), "item");
    let bar = h.doc().panel_items()[&item].busbar().unwrap();
    h.run("ecaddelete", json!({"device": bar.hex()})).unwrap();
    assert!(!h.doc().panel_items().contains_key(&item) && !h.doc().devices().contains_key(&bar));
    h.run("undo", json!({})).unwrap();
    assert_eq!(h.doc().panel_items()[&item].busbar(), Some(bar));
}

/// What cannot be: ends on two rails or on none, a device that is no busbar, one end alone.
#[test]
fn a_busbar_lies_across_devices_on_one_rail() {
    let (mut h, page, rail, k) = panel(0x5f_05);
    for (params, says) in [
        (json!({"from": k[0].hex(), "to": k[3].hex()}), "no rail"),
        (json!({"from": k[0].hex()}), "both ends"),
        (json!({"device": k[0].hex(), "rail": rail}), "not a comb busbar"),
        (json!({}), "rail"),
    ] {
        let err = h.run("panelbusbar", params.clone()).unwrap_err();
        assert!(err.contains(says), "{params}: {err}");
    }
    let bar = run_over(&mut h, &k[..2]);
    h.run("placefootprint", json!({"device": bar.hex(), "page": page, "at": [200, 200]})).unwrap();
    let err = h.run("panelbusbar", json!({"device": bar.hex(), "rail": rail})).unwrap_err();
    assert!(err.contains("remove it there first"), "{err}");
}

/// By clicks: pick it, click the rail, Enter for Auto; or click its two end devices. A note is typed for what is clicked.
#[test]
fn a_busbar_is_laid_and_a_rail_noted_by_clicks() {
    let (mut h, page, _rail, k) = panel(0x5f_06);
    let bar = run_over(&mut h, &k[..2]);
    h.activate(page);
    let doc = h.doc();
    let e = doc.enclosures().values().next().unwrap().clone();
    let layout = ecad_electrical::panel::layout::layout(&doc, page, &e).unwrap();
    let at = |d: DeviceId| {
        let f = footprint_of(&doc, d).unwrap();
        let p = layout.to_page(f.place.face, f.place.at).unwrap();
        Vec2::new(p.x, p.y)
    };
    let rail_at = {
        let p = layout.to_page(ecad_model::Face::Plate, ecad_model::objects::panel::FacePt::new(40.0, 600.0)).unwrap();
        Vec2::new(p.x, p.y)
    };
    h.s.start("panelbusbar").unwrap();
    let prompt = h.s.current_prompt().unwrap();
    assert_eq!(prompt.choices, [tag_words(&doc, bar)], "the busbars not in the panel yet: {}", prompt.message);
    h.s.input(Input::Text(tag_words(&doc, bar))).unwrap();
    h.s.input(Input::Point(rail_at)).unwrap();
    let said = h.s.current_prompt().unwrap().message.clone();
    assert!(said.contains(&format!("{} to {}", tag_words(&doc, k[0]), tag_words(&doc, k[1]))), "what Auto takes: {said}");
    h.s.input(Input::Enter).unwrap();
    assert_eq!(ends(&mut h, bar), Some((k[0], k[1])));
    assert!(h.s.running.is_none(), "one busbar at a time");

    // None waits now: it starts with a new one, and asks for its rail.
    h.s.start("panelbusbar").unwrap();
    assert!(h.s.current_prompt().unwrap().message.starts_with("New comb busbar -WB02"), "{}", h.s.current_prompt().unwrap().message);
    for p in [rail_at, at(k[1]), at(k[2])] {
        h.s.input(Input::Point(p)).unwrap();
    }
    let second = h.doc().devices().iter().find(|(d, _)| tag_words(&h.doc(), **d) == "-WB02").map(|(d, _)| *d).unwrap();
    assert_eq!(ends(&mut h, second), Some((k[1], k[2])));

    h.s.start("panelnote").unwrap();
    h.s.input(Input::Point(rail_at)).unwrap();
    h.s.input(Input::Text("Incoming supply".into())).unwrap();
    let note = |h: &mut H| h.doc().panel_items().values().find(|it| it.is_rail()).and_then(|it| it.note.as_ref().map(ToString::to_string));
    assert_eq!(note(&mut h).as_deref(), Some("Incoming supply"));
    h.s.input(Input::Point(rail_at)).unwrap();
    h.s.input(Input::Enter).unwrap();
    assert_eq!(note(&mut h).as_deref(), Some("Incoming supply"), "Enter leaves it");
    h.s.cancel();
}
