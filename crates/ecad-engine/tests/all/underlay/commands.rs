//! A drawing from 3D placed from files: the map is read from beside the DXF, the drawing is drawn on its own
//! locked layer under the page and cropped to the map's drawing area, its parts map back to the underlay, and
//! its status follows the files on disk (current, changed, missing) and the project (out of date, also a Checks
//! row).

use super::mark;
use crate::common::{H, id, place, tmp_dir};

use ecad_engine::Mapped;
use ecad_engine::panel::draw::PanelObject;
use ecad_engine::underlay::draw::LAYER;
use ecad_model::{PageId, UnderlayId};
use serde_json::{Value, json};

const SEED: u64 = 0x25_0503;

fn line(layer: &str, a: (f64, f64), b: (f64, f64)) -> String {
    format!("0\nLINE\n8\n{layer}\n10\n{}\n20\n{}\n11\n{}\n21\n{}\n", a.0, a.1, b.0, b.1)
}

/// A 200 × 100 frame on `VISIBLE` (from x 10 to 210) and one hidden line, with `extra` entities.
fn dxf(extra: &str) -> String {
    format!(
        "0\nSECTION\n2\nENTITIES\n{}{}{}{}{}{extra}0\nENDSEC\n0\nEOF\n",
        line("VISIBLE", (10.0, 10.0), (210.0, 10.0)),
        line("VISIBLE", (210.0, 10.0), (210.0, 110.0)),
        line("VISIBLE", (210.0, 110.0), (10.0, 110.0)),
        line("VISIBLE", (10.0, 110.0), (10.0, 10.0)),
        line("HIDDEN", (20.0, 20.0), (60.0, 20.0)),
    )
}

/// +CP1 with one device; the `panelexport` reply and the device's id.
fn project() -> (H, Value, String) {
    let mut h = H::new(SEED);
    let v = place(&mut h, "coil", (100.0, 100.0));
    let d = v["device"].as_str().unwrap().to_string();
    for (key, value) in [("location", "+CP1"), ("size", "45x90x75"), ("mounting", "rail")] {
        h.run("setprop", json!({"device": d, "key": key, "value": value})).unwrap();
    }
    h.run("newpage", json!({"location": "+CP1"})).unwrap();
    let x = h.run("panelexport", json!({"location": "+CP1"})).unwrap();
    (h, x, d)
}

/// The map for `x` and the DXF `drawing`, cropped to x 5..150 (so the frame's right side and its long lines fall outside).
fn map(x: &Value, device: &str, drawing: &str) -> String {
    json!({
        "format": "ecad.panel-drawing", "version": 3, "dxf": mark(drawing),
        "built_from": x["fingerprint"], "enclosure": x["exchange"]["enclosure"]["id"],
        "sheet": {"name": "Panel +CP1", "size": [420, 297], "drawing_area": [[5, 5], [150, 200]]},
        "views": [{"name": "Front", "looks_at": "plate", "devices": [
            {"id": format!("cmp-{device}"), "enclosure": x["exchange"]["enclosure"]["id"], "location": x["exchange"]["enclosure"]["location"], "tag": "-K01", "outline": [[20, 20], [60, 20], [60, 80], [20, 80]]}]}]
    })
    .to_string()
}

/// What each of the underlay's entities on `page` maps to.
fn drawn(h: &mut H, page: PageId) -> Vec<Option<Mapped>> {
    let handles: Vec<_> = h.pv(|p, pg| pg.entities_of(p, page)).into_iter().filter(|e| e.common.layer == LAYER).map(|e| e.handle).collect();
    handles.into_iter().map(|e| h.mapped(page, e)).collect()
}

fn status(h: &mut H, page: PageId) -> Value {
    h.run("underlayinfo", json!({"page": page})).unwrap()
}

fn log_len(h: &mut H) -> usize {
    h.p(|p| p.ledger.log().len())
}

#[test]
fn an_underlay_from_files_is_drawn_cropped_on_its_locked_layer_and_its_status_follows_the_files() {
    let (mut h, x, d) = project();
    let dir = tmp_dir("underlay");
    let file = dir.join("+CP1.dxf");
    std::fs::write(&file, dxf("")).unwrap();
    std::fs::write(dir.join("+CP1.map.json"), map(&x, &d, &dxf(""))).unwrap();

    let before = log_len(&mut h);
    let v = h.run("underlay", json!({"location": "+CP1", "path": file.to_str().unwrap()})).unwrap();
    assert_eq!(log_len(&mut h), before + 1, "one transaction");
    assert_eq!(v["devices"], json!(1), "the map beside the DXF is read: {v}");
    let page: PageId = id(&v, "page");
    let underlay: UnderlayId = id(&v, "underlay");
    let doc = h.doc();
    let u = &doc.underlays()[&underlay];
    assert!(u.crop && u.map_source.as_ref().is_some_and(|m| m.as_str().ends_with("+CP1.map.json")), "{u:?}");
    h.check();

    // Cropped: the left side and the hidden line lie inside x 5..150; the other three sides do not. The map's tag
    // is drawn too.
    let parts = drawn(&mut h, page);
    assert_eq!(parts.len(), 3, "{parts:?}");
    assert!(parts.iter().all(|m| *m == Some(Mapped::Panel(PanelObject::Underlay(underlay)))), "{parts:?}");

    let s = status(&mut h, page);
    assert_eq!((s["status"].clone(), s["words"].clone()), (json!("current"), json!("")), "{s}");

    // A point inside -K01's outline (sheet 40, 50) is the device under the cursor; one outside is not.
    let u = h.doc().underlays()[&underlay].clone();
    let on_page = |q: [f64; 2]| (u.at.x + (q[0] - 5.0) * u.scale, u.at.y + (q[1] - 5.0) * u.scale);
    h.activate(page);
    let uid = h.s.state().unwrap().uid;
    let target = |h: &mut H, at: (f64, f64)| {
        h.p(|p| ecad_engine::pointer::kind::classify(p, uid, ecad_canvas::geom::Vec2::new(at.0, at.1), 0.5, None, &[], false))
    };
    let t = target(&mut h, on_page([40.0, 50.0]));
    assert_eq!(t.component.map(|c| c.hex()), Some(d.clone()), "{t:?}");
    assert_eq!(target(&mut h, on_page([100.0, 50.0])).component, None);

    h.run("modifyunderlay", json!({"page": page, "crop": false})).unwrap();
    assert_eq!(drawn(&mut h, page).len(), 6, "uncropped: every shape and the tag");

    // The 3D program writes the DXF again: changed, until it is reloaded. Until its map is written too the two do not belong
    // together, and a reload says so.
    let more = dxf(&line("VISIBLE", (30.0, 30.0), (40.0, 40.0)));
    std::fs::write(&file, &more).unwrap();
    let s = status(&mut h, page);
    assert_eq!((s["status"].clone(), s["words"].clone()), (json!("changed"), json!("Changed in the 3D program")), "{s}");
    let before = log_len(&mut h);
    let e = h.run("reloadunderlay", json!({"page": page})).unwrap_err();
    assert!(e.contains("do not belong together") && e.contains("Send the drawing again"), "{e}");
    assert_eq!(log_len(&mut h), before, "nothing recorded");
    std::fs::write(dir.join("+CP1.map.json"), map(&x, &d, &more)).unwrap();
    assert_eq!(h.run("reloadunderlay", json!({"page": page})).unwrap()["changed"], json!(true));
    assert_eq!(log_len(&mut h), before + 1);
    assert_eq!(drawn(&mut h, page).len(), 7, "the new line is drawn");
    assert_eq!(status(&mut h, page)["status"], json!("current"));
    assert_eq!(h.run("reloadunderlay", json!({"page": page})).unwrap()["changed"], json!(false));
    assert_eq!(log_len(&mut h), before + 1, "unchanged: nothing recorded");

    // The project changes: out of date, by tag.
    h.run("setprop", json!({"device": d, "key": "tag", "value": "-K7"})).unwrap();
    let s = status(&mut h, page);
    assert_eq!(s["status"], json!("out of date"), "{s}");
    assert_eq!(s["changes"], json!(["-K07: tag (was -K01)"]), "{s}");
    let rows: Vec<_> = ecad_engine::checks::all(&h.doc(), 0.1).into_iter().filter(|c| c.kind.name().starts_with("underlay-")).collect();
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!((rows[0].kind.name(), rows[0].page), ("underlay-out-of-date", Some(page)));
    assert_eq!(rows[0].what(), "+CP1's drawing from 3D: Out of date: 1 device changed; export again");

    // The file goes: missing, and the kept copy is still drawn.
    std::fs::remove_file(&file).unwrap();
    assert_eq!(status(&mut h, page)["status"], json!("missing"));
    assert_eq!(drawn(&mut h, page).len(), 7);
    h.check();
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn placing_refuses_a_bad_dxf_a_map_for_another_enclosure_a_page_that_is_not_drawn_and_a_missing_file() {
    let (mut h, x, d) = project();
    let other = map(&x, &d, &dxf("")).replace(x["exchange"]["enclosure"]["id"].as_str().unwrap(), "enc-000000000000000000000000000000ff");
    let before = log_len(&mut h);
    let e = h.run("underlay", json!({"location": "+CP1", "dxf": dxf(""), "map": other})).unwrap_err();
    assert!(e.contains("another enclosure"), "{e}");
    assert!(h.run("underlay", json!({"location": "+CP1", "dxf": "not a drawing"})).is_err(), "not a DXF");
    let empty = "0\nSECTION\n2\nENTITIES\n0\nENDSEC\n0\nEOF\n";
    assert!(h.run("underlay", json!({"location": "+CP1", "dxf": empty})).is_err(), "an empty drawing");
    let panel_page = h.doc().page_order().last().copied().unwrap();
    let e = h.run("underlay", json!({"page": panel_page, "dxf": dxf("")})).unwrap_err();
    assert!(e.contains("drawn page of its own"), "{e}");
    // A DXF the 3D program has not written yet: its path and the steps that make it.
    let missing = std::env::temp_dir().join(format!("ecad no drawing {}", ecad_store::disk::unique())).join("+CP1.dxf");
    let missing = missing.to_str().unwrap();
    let e = h.run("underlay", json!({"location": "+CP1", "path": missing})).unwrap_err();
    assert!(e.contains(&format!("No drawing at {missing} yet")) && e.contains("Export for 3D"), "{e}");
    assert_eq!(log_len(&mut h), before, "nothing recorded");
}

#[test]
fn a_missing_map_is_kept_a_changed_reload_undoes_and_deleting_the_page_takes_the_drawing() {
    let (mut h, x, d) = project();
    let dir = tmp_dir("underlay-map-missing");
    let file = dir.join("+CP1.dxf");
    let map_file = dir.join("+CP1.map.json");
    std::fs::write(&file, dxf("")).unwrap();
    std::fs::write(&map_file, map(&x, &d, &dxf(""))).unwrap();
    let v = h.run("underlay", json!({"location": "+CP1", "path": file.to_str().unwrap()})).unwrap();
    let page: PageId = id(&v, "page");
    let underlay: UnderlayId = id(&v, "underlay");
    let first = h.doc().underlays()[&underlay].clone();

    // The map's file goes: not "changed", and the kept map still names the device.
    std::fs::remove_file(&map_file).unwrap();
    let s = status(&mut h, page);
    assert_eq!((s["status"].clone(), s["words"].clone()), (json!("map missing"), json!("Map file missing; showing the kept map")), "{s}");

    // The DXF changes: Reload reads it and keeps the map.
    std::fs::write(&file, dxf(&line("VISIBLE", (30.0, 30.0), (40.0, 40.0)))).unwrap();
    assert_eq!(status(&mut h, page)["status"], json!("changed"));
    let before = log_len(&mut h);
    assert_eq!(h.run("reloadunderlay", json!({"page": page})).unwrap()["changed"], json!(true));
    assert_eq!(log_len(&mut h), before + 1);
    let reloaded = h.doc().underlays()[&underlay].clone();
    assert_ne!(reloaded.dxf, first.dxf);
    assert_eq!((reloaded.map.clone(), reloaded.map_source.clone()), (first.map.clone(), first.map_source.clone()));
    assert_eq!(drawn(&mut h, page).len(), 4, "cropped, with the new line and the tag");

    // Undo brings back the old drawing, and draws it.
    h.run("undo", json!({})).unwrap();
    assert_eq!(h.doc().underlays()[&underlay], first);
    assert_eq!(drawn(&mut h, page).len(), 3);
    h.check();

    // Deleting the page takes its drawing in the same step; undo brings both back.
    let other = h.doc().page_order()[0];
    h.activate(other);
    let before = log_len(&mut h);
    h.run("deletepage", json!({"page": page})).unwrap();
    assert_eq!(log_len(&mut h), before + 1, "one transaction");
    let doc = h.doc();
    assert!(!doc.pages().contains_key(&page) && !doc.underlays().contains_key(&underlay));
    h.run("undo", json!({})).unwrap();
    assert_eq!(h.doc().underlays().get(&underlay), Some(&first));
    assert_eq!(drawn(&mut h, page).len(), 3);
    h.check();
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn paths_under_the_project_folder_are_kept_relative_and_an_export_path_is_read_from_it() {
    let (mut h, x, d) = project();
    let dir = tmp_dir("underlay-relative");
    h.run("saveas", json!({"path": dir.join("p.ecad").to_str().unwrap()})).unwrap();
    std::fs::create_dir_all(dir.join("3d")).unwrap();
    let file = dir.join("3d").join("+CP1.dxf");
    std::fs::write(&file, dxf("")).unwrap();
    std::fs::write(dir.join("3d").join("+CP1.map.json"), map(&x, &d, &dxf(""))).unwrap();
    let v = h.run("underlay", json!({"location": "+CP1", "path": file.to_str().unwrap()})).unwrap();
    let u = h.doc().underlays()[&id::<UnderlayId>(&v, "underlay")].clone();
    let kept = |p: &Option<ecad_model::objects::underlay::SourcePath>| p.as_ref().map(|p| p.as_str().to_string());
    assert_eq!((kept(&u.source), kept(&u.map_source)), (Some("3d/+CP1.dxf".into()), Some("3d/+CP1.map.json".into())));
    assert_eq!(status(&mut h, id(&v, "page"))["status"], json!("current"), "read from the project's folder");
    // A path outside the folder is kept as given.
    let elsewhere = tmp_dir("underlay-elsewhere").join("x.dxf");
    std::fs::write(&elsewhere, dxf("")).unwrap();
    h.run("modifyunderlay", json!({"page": id::<PageId>(&v, "page"), "dxf_path": elsewhere.to_str().unwrap()})).unwrap();
    assert_eq!(kept(&h.doc().underlays()[&u_id(&v)].source), Some(elsewhere.to_str().unwrap().to_string()));
    // An export to a relative path lands in the project's folder.
    h.run("panelexport", json!({"location": "+CP1", "path": "3d/+CP1.panel.json"})).unwrap();
    assert!(dir.join("3d").join("+CP1.panel.json").is_file());
    let _ = std::fs::remove_dir_all(dir);
}

/// The map as a 3D program writes it without a drawing area: the whole A3 sheet, its frame included.
fn whole_sheet_map(x: &Value, device: &str) -> String {
    json!({
        "format": "ecad.panel-drawing", "version": 3, "dxf": mark(""),
        "built_from": x["fingerprint"], "enclosure": x["exchange"]["enclosure"]["id"],
        "sheet": {"name": "Panel +CP1", "size": [420, 297]},
        "views": [{"name": "Plate", "looks_at": "plate", "devices": [
            {"id": format!("cmp-{device}"), "enclosure": x["exchange"]["enclosure"]["id"], "location": x["exchange"]["enclosure"]["location"], "tag": "-K01", "outline": [[64.25, 191.5], [73.25, 191.5], [73.25, 209.5], [64.25, 209.5]]}]}]
    })
    .to_string()
}

#[test]
fn the_maps_tags_are_drawn_and_the_drawing_sits_inside_the_frame_above_the_title_block() {
    let (mut h, x, d) = project();
    // The DXF draws the 3D program's sheet frame on the A3 sheet's edge and carries no text.
    let frame = [((0.0, 0.0), (420.0, 0.0)), ((420.0, 0.0), (420.0, 297.0)), ((420.0, 297.0), (0.0, 297.0)), ((0.0, 297.0), (0.0, 0.0))];
    let shapes: String = frame.iter().map(|(a, b)| line("VISIBLE", *a, *b)).collect();
    let dxf = format!("0\nSECTION\n2\nENTITIES\n{shapes}0\nENDSEC\n0\nEOF\n");
    let v = h.run("underlay", json!({"location": "+CP1", "dxf": dxf, "map": whole_sheet_map(&x, &d)})).unwrap();
    let page: PageId = id(&v, "page");

    // The tag comes from the map, at the middle of the device's outline, along its longer side.
    let texts: Vec<_> = h
        .pv(|p, pg| pg.entities_of(p, page))
        .into_iter()
        .filter(|e| e.common.layer == LAYER)
        .filter_map(|e| match &e.kind {
            ecad_canvas::doc::EntityKind::Text(t) => Some(t.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(texts.iter().map(|t| t.value.as_str()).collect::<Vec<_>>(), ["-K01"], "{texts:?}");
    let u = h.doc().underlays()[&u_id(&v)].clone();
    let mid = (u.at.x + u.scale * 68.75, u.at.y + u.scale * 200.5);
    let at = texts[0].align_pt.unwrap_or(texts[0].insert);
    assert!((at.x - mid.0).abs() < 1e-6 && (at.y - mid.1).abs() < 1e-6, "{at:?} vs {mid:?}");
    assert!(texts[0].rotation.abs() < 1e-9, "horizontal, though the outline is taller than wide");
    assert!(texts[0].height >= ecad_electrical::panel::underlay::MIN_TAG_MM - 1e-9, "never too small to read: {}", texts[0].height);

    // The whole sheet (no drawing area to crop to) is fitted inside the page's frame and above its title block,
    // so the 3D program's frame never runs into ECAD's.
    let doc = h.doc();
    let spec = ecad_model::document::sheet::sheet_of(&doc, page);
    let m = ecad_model::document::sheet::margins_of(&doc, page);
    let floor = m.bottom + ecad_model::document::sheet::keep_out(&doc, page);
    let (w, top) = (420.0 * u.scale, u.at.y + 297.0 * u.scale);
    assert!(u.at.y >= floor - 1e-9, "the drawing's bottom {} is above the title block's top {floor}", u.at.y);
    assert!(top <= f64::from(spec.height) - m.top + 1e-9, "its top {top} is inside the frame");
    assert!(u.at.x >= m.left - 1e-9 && u.at.x + w <= f64::from(spec.width) - m.right + 1e-9, "{u:?}");
}

/// The texts drawn on `page`'s drawing from 3D.
fn tag_texts(h: &mut H, page: PageId) -> Vec<String> {
    h.pv(|p, pg| pg.entities_of(p, page))
        .into_iter()
        .filter(|e| e.common.layer == LAYER)
        .filter_map(|e| match &e.kind {
            ecad_canvas::doc::EntityKind::Text(t) => Some(t.value.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_3d_programs_own_tags_on_ecad_tags_are_left_out_so_each_device_shows_one_tag() {
    let (mut h, x, d) = project();
    // The 3D program writes its own tag text on `ECAD-TAGS` (for other viewers) and a note on `TEXT`.
    let text = |layer: &str, value: &str| format!("0\nTEXT\n8\n{layer}\n10\n68.75\n20\n200.5\n40\n2.5\n1\n{value}\n");
    let dxf = |extra: &str| {
        format!(
            "0\nSECTION\n2\nENTITIES\n{}{}{}{extra}0\nENDSEC\n0\nEOF\n",
            line("VISIBLE", (0.0, 0.0), (420.0, 0.0)),
            text("ECAD-TAGS", "-K01"),
            text("TEXT", "Plate")
        )
    };
    let v = h.run("underlay", json!({"location": "+CP1", "dxf": dxf(""), "map": whole_sheet_map(&x, &d)})).unwrap();
    let page: PageId = id(&v, "page");
    let mut shown = tag_texts(&mut h, page);
    shown.sort();
    assert_eq!(shown, ["-K01", "Plate"], "one tag per device, from the map; the DXF's other text stays");

    // A reload with the layer still there: still one tag.
    let again = dxf(&line("VISIBLE", (0.0, 297.0), (420.0, 297.0)));
    assert_eq!(h.run("reloadunderlay", json!({"page": page, "dxf": again})).unwrap()["changed"], json!(true));
    assert_eq!(tag_texts(&mut h, page).iter().filter(|t| *t == "-K01").count(), 1);

    // Without a map the layer is the only tags there are, so it is drawn.
    let other = h.run("newpage", json!({})).unwrap();
    let blank: PageId = id(&other, "page");
    h.run("underlay", json!({"page": blank, "dxf": dxf("")})).unwrap();
    assert!(tag_texts(&mut h, blank).contains(&"-K01".to_string()), "lines only: the DXF's tags are drawn");
}

#[test]
fn the_drawing_scale_is_the_maps_view_scale_times_the_placement_scale() {
    let (mut h, x, d) = project();
    let dxf = format!("0\nSECTION\n2\nENTITIES\n{}0\nENDSEC\n0\nEOF\n", line("VISIBLE", (0.0, 0.0), (420.0, 0.0)));
    let mut map: Value = serde_json::from_str(&whole_sheet_map(&x, &d)).unwrap();
    // A door view first, at 1:10, then the plate at 1:5: the plate's counts.
    map["views"] = json!([{"name": "Door", "looks_at": "door", "devices": [], "scale": 0.1}, {"name": "Plate", "looks_at": "plate", "devices": map["views"][0]["devices"].clone(), "scale": 0.2}]);
    let v = h.run("underlay", json!({"location": "+CP1", "dxf": dxf, "map": map.to_string(), "scale": 1.0})).unwrap();
    let page: PageId = id(&v, "page");
    let s = status(&mut h, page);
    assert_eq!((s["scale"].clone(), s["drawing_scale"].clone()), (json!(1.0), json!("1:5")), "SolidCraft's 1:5 placed 1:1: {s}");
    h.run("modifyunderlay", json!({"page": page, "scale": std::f64::consts::FRAC_1_SQRT_2})).unwrap();
    assert_eq!(status(&mut h, page)["drawing_scale"], json!("1:7.07"));

    // Without a view scale nothing is said about it.
    let blank: PageId = id(&h.run("newpage", json!({})).unwrap(), "page");
    let plain = whole_sheet_map(&x, &d);
    let other = h.run("underlay", json!({"page": blank, "dxf": dxf, "map": plain}));
    let other = other.unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(status(&mut h, id(&other, "page"))["drawing_scale"], Value::Null);

    // A bad view scale is refused, naming the view.
    map["views"][1]["scale"] = json!(5);
    let e = h.run("underlay", json!({"location": "+CP1", "dxf": dxf, "map": map.to_string()})).unwrap_err();
    assert!(e.contains("view 2's scale is not a number more than 0 and at most 1"), "{e}");
}

#[test]
fn a_door_view_is_drawn_with_its_devices_tagged_and_every_tag_reads_horizontally() {
    let (mut h, x, d) = project();
    let mut map: Value = serde_json::from_str(&whole_sheet_map(&x, &d)).unwrap();
    // The same device on the door view too, in a narrow outline (2 mm wide) where a fitted tag would be too small.
    let door = json!({"name": "Door", "looks_at": "door", "devices": [
        {"id": format!("cmp-{d}"), "enclosure": x["exchange"]["enclosure"]["id"], "location": x["exchange"]["enclosure"]["location"], "tag": "-K01", "outline": [[300, 100], [302, 100], [302, 140], [300, 140]]}]});
    map["views"].as_array_mut().unwrap().push(door);
    let dxf = format!("0\nSECTION\n2\nENTITIES\n{}0\nENDSEC\n0\nEOF\n", line("VISIBLE", (0.0, 0.0), (420.0, 0.0)));
    let v = h.run("underlay", json!({"location": "+CP1", "dxf": dxf, "map": map.to_string()})).unwrap();
    let page: PageId = id(&v, "page");
    let texts: Vec<_> = h
        .pv(|p, pg| pg.entities_of(p, page))
        .into_iter()
        .filter(|e| e.common.layer == LAYER)
        .filter_map(|e| match &e.kind {
            ecad_canvas::doc::EntityKind::Text(t) => Some(t.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(texts.iter().map(|t| t.value.as_str()).collect::<Vec<_>>(), ["-K01", "-K01"], "the plate's and the door's");
    let min = ecad_electrical::panel::underlay::MIN_TAG_MM;
    for t in &texts {
        assert!(t.rotation.abs() < 1e-9 && t.height >= min - 1e-9, "horizontal and readable: {t:?}");
    }
}

fn u_id(v: &Value) -> UnderlayId {
    id(v, "underlay")
}

/// The recovery journal holds steps and no bytes: a crash right after the drawing is placed, or read again, must find
/// its bytes in the file.
#[test]
fn a_drawing_from_3d_is_there_after_a_crash_right_after_it_was_placed_or_read_again() {
    for reload in [false, true] {
        let (mut h, x, d) = project();
        let dir = tmp_dir("underlay-crash");
        let path = dir.join("p.ecad").display().to_string();
        h.cfg(|p| {
            p.storage.persistence = ecad_engine::Persistence::File;
            p.display.view_settings = ecad_engine::cables::views::Settings::at(dir.join("settings"));
        });
        h.run("saveas", json!({"path": path})).unwrap();
        let v = h.run("underlay", json!({"location": "+CP1", "dxf": dxf(""), "map": map(&x, &d, &dxf(""))})).unwrap();
        let page: PageId = id(&v, "page");
        if reload {
            h.write().unwrap();
            let more = dxf(&line("VISIBLE", (30.0, 30.0), (90.0, 90.0)));
            h.run("reloadunderlay", json!({"page": page, "dxf": more})).unwrap();
        }
        let live = h.doc();
        // Gone without a close, as a kill leaves it.
        drop(h);
        let (mut h, summary) = crate::project::saving::open(&dir, &path);
        assert_eq!(h.doc(), live, "{summary}");
        let u = live.underlays().values().next().unwrap();
        assert!(h.p(|p| p.ledger.asset(&u.dxf)).is_some(), "the drawing itself is there: {summary}");
    }
}
