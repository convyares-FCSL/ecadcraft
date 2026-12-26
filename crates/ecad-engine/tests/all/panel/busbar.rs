//! A busbar across devices on one rail: drawn over them with its part number, as long as they span and moving with
//! them; on the BOM in metres of that span, the kept model equal to a rebuild after its devices move; listed by Checks
//! once a device leaves its rail; gone with its rail.

use crate::common::{H, id, place};

use ecad_canvas::doc::EntityKind;
use ecad_electrical::panel::{footprint_area, footprint_of};
use ecad_electrical::reports::kept::ReportModels;
use ecad_electrical::reports::{BomRow, Group};
use ecad_engine::panel::draw::{PanelObject, PanelPart, parts_on_page};
use ecad_engine::styles::draw::DrawStyles;
use ecad_model::{DeviceId, PageId, PanelItemId};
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

/// The busbar row's metres, in mm.
fn bom_mm(h: &mut H) -> Option<f64> {
    let rows = bom(h);
    let r = rows.iter().find(|r| r.description.as_deref() == Some("Busbar"))?;
    r.qty_text().strip_suffix(" m").and_then(|m| m.parse::<f64>().ok()).map(|m| m * 1000.0)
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

/// The bar lies over its two end devices, from the first's left edge to the last's right edge, above their tops, with
/// its Item number on the BOM and never its part number; on the BOM it is their span in metres. Moving the last device stretches it on the page and the BOM
/// (the kept model equal to a rebuild); taking it off the panel leaves no bar and no BOM row, and Checks says why.
#[test]
fn a_busbar_spans_its_devices_and_follows_them() {
    let (mut h, page, _rail, k) = panel(0x5f_01);
    let v = h.run("panelbusbar", json!({"from": k[0].hex(), "to": k[1].hex(), "manufacturer_part_no": "BB-9"})).unwrap();
    let bar: PanelItemId = id(&v, "item");
    let first = span(&mut h, k[0], k[1]);
    assert!((bom_mm(&mut h).expect("a Busbar row") - first).abs() < 1.0, "the BOM length is the devices' span");
    same_as_built(&mut h);

    let doc = h.doc();
    let rep = |d: DeviceId| footprint_of(&doc, d).unwrap().rep;
    h.run("panellabel", json!({"page": page, "shows": "bom-ref", "look": "inline"})).unwrap();
    let item = h.cfg(|p| p.reports().clone()).bom_refs(&doc)[&ecad_electrical::reports::Owner::PanelItem(bar)].clone();
    let p = parts(&mut h, page);
    let ((bx0, bx1), (by0, _)) = extent(&p, PanelObject::Item(bar)).expect("the bar is drawn");
    let ((ax0, _), (_, ay1)) = extent(&p, PanelObject::Footprint(rep(k[0]))).unwrap();
    let ((_, cx1), (_, cy1)) = extent(&p, PanelObject::Footprint(rep(k[1]))).unwrap();
    assert!((bx0 - ax0).abs() < 1e-6 && (bx1 - cx1).abs() < 1e-6, "the bar runs from the first device's edge to the last's");
    assert!(by0 >= ay1.max(cy1) - 1e-6, "the bar sits on the devices' tops");
    let words: Vec<String> = p
        .iter()
        .filter(|x| x.of == PanelObject::Item(bar))
        .filter_map(|x| match &x.kind {
            EntityKind::Text(t) => Some(t.value.clone()),
            _ => None,
        })
        .collect();
    assert!(words.iter().any(|w| w.starts_with("BUSBAR") && w.ends_with(&item)) && words.iter().any(|w| w.contains("CUT TO LENGTH")), "{words:?}");
    assert!(!words.iter().any(|w| w.contains("BB-9")), "a part number is on the BOM: {words:?}");

    h.run("panelmove", json!({"device": k[1].hex(), "by": [45, 0]})).unwrap_or_else(|_| {
        // The next device butts it: move the third out of the way first.
        h.run("panelmove", json!({"device": k[2].hex(), "by": [100, 0]})).unwrap();
        h.run("panelmove", json!({"device": k[1].hex(), "by": [45, 0]})).unwrap()
    });
    let longer = span(&mut h, k[0], k[1]);
    assert!(longer > first + 1.0, "the device moved away along the rail");
    assert!((bom_mm(&mut h).unwrap() - longer).abs() < 1.0, "the BOM length followed the device");
    same_as_built(&mut h);
    let ((_, bx1_after), _) = extent(&parts(&mut h, page), PanelObject::Item(bar)).unwrap();
    assert!(bx1_after > bx1 + 1e-6, "the bar stretched with it");

    assert_eq!(checks_of(&mut h, "busbar-off-rail"), 0);
    h.run("removefootprint", json!({"device": k[1].hex()})).unwrap();
    assert!(extent(&parts(&mut h, page), PanelObject::Item(bar)).is_none(), "no bar without its end device");
    assert_eq!(bom_mm(&mut h), None, "nor a BOM row");
    same_as_built(&mut h);
    assert_eq!(checks_of(&mut h, "busbar-off-rail"), 1);
}

/// A busbar's BOM row is tagged with every device it spans, in rail order, middle ones included, and named by its
/// part's description; renaming a middle device reaches the row (the kept model equal to a rebuild).
#[test]
fn a_busbar_row_names_the_devices_it_spans() {
    let (mut h, _page, _rail, k) = panel(0x5f_03);
    let tags = |h: &mut H| {
        let doc = h.doc();
        k.iter().take(3).map(|d| ecad_electrical::devices::tags::tag_shown_of(&doc, *d).unwrap()).collect::<Vec<_>>()
    };
    let words = "Comb busbar 3-pole";
    h.run("panelbusbar", json!({"from": k[2].hex(), "to": k[0].hex(), "manufacturer_part_no": "BB-9", "description": words})).unwrap();
    let row = |h: &mut H| bom(h).into_iter().find(|r| r.manufacturer_part_no.as_deref() == Some("BB-9")).expect("the busbar's row");
    let r = row(&mut h);
    assert_eq!(r.description.as_deref(), Some(words), "the row is named by its part's description");
    assert_eq!(r.tags, tags(&mut h), "every device it spans, in rail order");
    same_as_built(&mut h);

    h.run("setprop", json!({"device": k[1].hex(), "key": "tag", "value": "-Q9"})).unwrap();
    assert_eq!(row(&mut h).tags, tags(&mut h), "a renamed middle device reaches the row");
    assert!(!r.tags.contains(&tags(&mut h)[1]), "the middle device's tag changed");
    same_as_built(&mut h);
}

/// A busbar's end devices must be on the panel, on one rail; deleting the rail deletes its busbar.
#[test]
fn a_busbar_lies_on_one_rail_and_goes_with_it() {
    let (mut h, _page, rail, k) = panel(0x5f_02);
    let err = h.run("panelbusbar", json!({"from": k[0].hex(), "to": k[3].hex()})).unwrap_err();
    assert!(err.contains("no rail"), "{err}");
    let other = device(&mut h, (400.0, 100.0));
    let err = h.run("panelbusbar", json!({"from": k[0].hex(), "to": other.hex()})).unwrap_err();
    assert!(err.contains("not on the panel"), "{err}");
    let bar: PanelItemId = id(&h.run("panelbusbar", json!({"from": k[2].hex(), "to": k[0].hex()})).unwrap(), "item");
    assert!(h.doc().panel_items().contains_key(&bar));
    h.run("deletepanelitem", json!({"item": rail})).unwrap();
    assert!(!h.doc().panel_items().contains_key(&bar), "the busbar went with its rail");
}
