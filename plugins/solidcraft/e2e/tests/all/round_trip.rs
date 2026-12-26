//! The round trip, for real: ECAD (`ecad-mcp`, as an agent) builds a small panel and exports it; SolidCraft
//! (`solidcraft-cli mcp --headless`) installs the plugin with one folder granted, imports the exchange file from
//! a project's subfolder of it and draws the panel; ECAD places the DXF and map as an underlay. Checked by relations:
//! - the drawing comes back beside the exchange file, and its map names it by length and SHA-256;
//! - every device placed in ECAD is in the drawing map, on the view of its face, and the device not in panel
//!   yet is in no view;
//! - each plate device's outline lies inside the plate as the map's own scale puts it, and the DXF draws the
//!   plate's four edges there;
//! - left to right, the outlines keep the placements' order, and their spacing is the placements' spacing times
//!   one scale, which is each view's `scale` in the map and the scale SolidCraft reports;
//! - the door device, placed off the door's centre, lies inside the door's edges in the DXF on the side and at
//!   the distance it was placed, the door seen from outside;
//! - every placed device's tag is text in the DXF, on `ECAD-TAGS`, inside its outline, and the map's drawing
//!   area holds every outline and stays inside the sheet's border, so ECAD crops the border off;
//! - each view's title ("Mounting plate", "Door") is text on `ECAD-TITLES` under its view, at least 2.5 mm high,
//!   inside the drawing area;
//! - every entry of the map names the cabinet and the device's own location as ECAD exported them, the door device's under
//!   the cabinet's;
//! - the underlay page lists every placed device by tag, and its status is `from data` (the best a drawing placed
//!   from data reaches: nothing out of date or unknown); after a device changes in ECAD it is out of date.
//!
//! A second test links a device to a part drawn by hand, lying on its side and with its own zero far from it: it is drawn as
//! the device, and moved and sent again it is drawn there, and ECAD names the device as moved and not as resized.
//!
//! They skip, saying why, when SolidCraft or `ecad-mcp` is not there. They write only in the one folder
//! (`ecad_solidcraft_e2e::e2e_dir`) and grant the plugin only that folder.

use std::path::PathBuf;

use ecad_solidcraft_e2e::{Mcp, SolidCraft, build_package, draw_in_solidcraft, dxf_segments, dxf_texts, e2e_dir, ecad_mcp, solidcraft_cli};
use ecad_solidcraft_plugin::drawing_map::DxfMark;
use serde_json::{Value, json};

pub(crate) fn exec(ecad: &mut Mcp, command: &str, params: Value) -> Value {
    ecad.tool("execute", json!({"command": command, "params": params})).unwrap_or_else(|e| panic!("{e}"))
}

pub(crate) fn place_device(ecad: &mut Mcp, at: [f64; 2], size: Option<&str>, mounting: &str) -> String {
    let k = exec(ecad, "place", json!({"symbol": "coil", "at": at}));
    let k = k["device"].as_str().unwrap().to_string();
    exec(ecad, "setprop", json!({"device": k, "key": "location", "value": "+CP1"}));
    if let Some(s) = size {
        exec(ecad, "setprop", json!({"device": k, "key": "size", "value": s}));
    }
    exec(ecad, "setprop", json!({"device": k, "key": "mounting", "value": mounting}));
    k
}

fn centre(outline: &Value) -> [f64; 2] {
    let pts = outline.as_array().unwrap();
    let n = pts.len() as f64;
    [pts.iter().map(|p| p[0].as_f64().unwrap()).sum::<f64>() / n, pts.iter().map(|p| p[1].as_f64().unwrap()).sum::<f64>() / n]
}

fn has_segment(segs: &[[[f64; 2]; 2]], a: [f64; 2], b: [f64; 2]) -> bool {
    let near = |p: [f64; 2], q: [f64; 2]| (p[0] - q[0]).abs() < 0.05 && (p[1] - q[1]).abs() < 0.05;
    // An edge may be drawn whole or as pieces along it: look for a segment on the edge's line covering most of it.
    let on = |p: [f64; 2]| {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let len2 = dx * dx + dy * dy;
        let t = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2;
        let q = [a[0] + t * dx, a[1] + t * dy];
        near(p, q) && (-0.01..=1.01).contains(&t)
    };
    segs.iter().any(|s| (near(s[0], a) && near(s[1], b)) || (near(s[0], b) && near(s[1], a))) || {
        let along: f64 =
            segs.iter().filter(|s| on(s[0]) && on(s[1])).map(|s| ((s[1][0] - s[0][0]).powi(2) + (s[1][1] - s[0][1]).powi(2)).sqrt()).sum();
        along >= 0.9 * ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt()
    }
}

/// Say why the test did nothing, on both outputs: cargo still reports a skipped test as `ok`.
pub(crate) fn skip(why: &str) {
    println!("skipped: {why}");
    eprintln!("skipped: {why}");
}

/// SolidCraft's program and ECAD's, or `None` having said which is not there.
pub(crate) fn programs() -> Option<(PathBuf, PathBuf)> {
    let (solidcraft, ecad) = (solidcraft_cli(), ecad_mcp());
    if solidcraft.is_none() {
        skip("SolidCraft is not installed (set SOLIDCRAFT_CLI to its solidcraft-cli)");
    } else if ecad.is_none() {
        skip("ecad-mcp is not built (cargo build -p ecad-mcp, or set ECAD_MCP)");
    }
    solidcraft.zip(ecad)
}

#[test]
#[ignore = "slow: builds the plugin and drives ecad-mcp and solidcraft-cli (about a minute); run with --ignored"]
fn an_ecad_panel_goes_to_solidcraft_and_its_drawing_comes_back_as_an_underlay() {
    let Some((solidcraft, ecad_bin)) = programs() else { return };
    let dir = e2e_dir();
    std::fs::create_dir_all(&dir).unwrap();
    let sub = "Round trip 0a1b2c3d4e5f";
    std::fs::create_dir_all(dir.join(sub)).unwrap();
    let [panel, dxf_file, map_file] = ["panel.json", "dxf", "map.json"].map(|e| format!("{sub}/+CP1.{e}"));
    for f in ["round-trip.ecad", "round-trip.ecad.lock", &panel, &dxf_file, &map_file] {
        let _ = std::fs::remove_file(dir.join(f));
    }
    let zip = build_package(&dir.join("package")).unwrap_or_else(|e| panic!("{e}"));

    // ECAD: a panel with three devices on a rail, one in the door and one not in panel yet, with no size.
    let project = dir.join("round-trip.ecad");
    let root = dir.to_str().unwrap();
    let args = ["--automation-read-root", root, "--automation-write-root", root, "--write", "--create", project.to_str().unwrap()];
    let mut ecad = Mcp::start("ecad-mcp", &ecad_bin, &args, &dir.join("ecad-mcp.log")).unwrap();
    let k1 = place_device(&mut ecad, [100.0, 100.0], Some("45x90x75"), "rail");
    let k2 = place_device(&mut ecad, [140.0, 100.0], Some("22.5x90x70"), "rail");
    let k3 = place_device(&mut ecad, [180.0, 100.0], Some("54x90x80"), "rail");
    let s1 = place_device(&mut ecad, [220.0, 100.0], Some("40x40x50"), "door");
    exec(&mut ecad, "setprop", json!({"device": s1, "key": "location", "value": "+CP1+DOOR"}));
    let unplaced = place_device(&mut ecad, [260.0, 100.0], None, "plate");
    let page = exec(&mut ecad, "newpage", json!({"location": "+CP1"}));
    exec(&mut ecad, "rail", json!({"location": "+CP1", "from": [40, 600], "length": 450}));
    for (k, x) in [(&k1, 80.0), (&k3, 320.0), (&k2, 180.0)] {
        exec(&mut ecad, "placefootprint", json!({"device": k, "page": page["page"], "at": [x, 600]}));
    }
    // Off the door's centre, so a door drawn mirrored would put it on the wrong side.
    exec(&mut ecad, "placefootprint", json!({"device": s1, "page": page["page"], "face": "door", "at": [120, 500]}));
    let export = exec(&mut ecad, "panelexport", json!({"location": "+CP1"}));
    let x = &export["exchange"];
    std::fs::write(dir.join(&panel), format!("{x}\n")).unwrap();

    // SolidCraft: install with the one folder granted, import from it, draw.
    let drawn = draw_in_solidcraft(&solidcraft, &dir, &zip, &panel).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(drawn.imported["devices"], json!(5), "{:?}", drawn.imported);
    assert_eq!(drawn.drawing["files"], json!([dxf_file, map_file]), "{:?}", drawn.drawing);
    let dxf = std::fs::read_to_string(dir.join(&dxf_file)).unwrap();
    let map_text = std::fs::read_to_string(dir.join(&map_file)).unwrap();
    let map: Value = serde_json::from_str(&map_text).unwrap();
    let mark = DxfMark::of(dxf.as_bytes());
    assert_eq!(map["dxf"], json!({"bytes": mark.bytes, "sha256": mark.sha256}), "the map names the DXF beside it");
    assert_eq!(map["built_from"], x["fingerprint"]);
    assert_eq!(map["enclosure"], x["enclosure"]["id"]);

    // Where each device belongs, on every entry of the map.
    let views = map["views"].as_array().unwrap().iter().map(|v| &v["devices"]);
    let entries: Vec<&Value> = views.chain([&map["devices"]]).flat_map(|d| d.as_array().unwrap()).collect();
    assert_eq!(entries.len(), 4 + 5, "the four placed in a view, and all five in `devices`");
    for e in &entries {
        let d = x["devices"].as_array().unwrap().iter().find(|d| d["id"] == e["id"]).unwrap();
        assert_eq!((&e["enclosure"], &e["location"]), (&x["enclosure"]["id"], &d["location"]), "{e}");
    }
    assert!(entries.iter().any(|e| e["location"]["designation"] == "+CP1+DOOR"), "{map}");

    // The map: each placed device on the view of its face; the unplaced one nowhere.
    let view = |looks: &str| map["views"].as_array().unwrap().iter().find(|v| v["looks_at"] == looks).cloned().unwrap();
    let id = |k: &str| format!("cmp-{k}");
    let in_view = |v: &Value, k: &str| v["devices"].as_array().unwrap().iter().find(|d| d["id"] == json!(id(k))).cloned();
    let (plate_view, door_view) = (view("plate"), view("door"));
    for k in [&k1, &k2, &k3] {
        assert!(in_view(&plate_view, k).is_some(), "{k} on the plate view: {map}");
    }
    assert!(in_view(&door_view, &s1).is_some(), "the door device on the door view: {map}");
    assert!(in_view(&plate_view, &unplaced).is_none() && in_view(&door_view, &unplaced).is_none(), "not in panel: in no view");

    // Order and spacing: one scale from the outermost pair, every pair the same; then the plate where it puts it.
    let at = |k: &str| -> [f64; 2] {
        let d = x["devices"].as_array().unwrap().iter().find(|d| d["id"] == json!(id(k))).unwrap();
        [d["placement"]["at"][0].as_f64().unwrap(), d["placement"]["at"][1].as_f64().unwrap()]
    };
    let mut plate_devs: Vec<(String, [f64; 2], [f64; 2])> =
        [&k1, &k2, &k3].iter().map(|k| (k.to_string(), at(k), centre(&in_view(&plate_view, k).unwrap()["outline"]))).collect();
    plate_devs.sort_by(|a, b| a.1[0].total_cmp(&b.1[0]));
    let sheet_order: Vec<f64> = plate_devs.iter().map(|d| d.2[0]).collect();
    assert!(sheet_order.windows(2).all(|w| w[0] < w[1]), "left to right as placed: {plate_devs:?}");
    let (first, last) = (&plate_devs[0], &plate_devs[plate_devs.len() - 1]);
    let scale = (last.2[0] - first.2[0]) / (last.1[0] - first.1[0]);
    assert!(scale > 0.0);
    // Each view's scale in the map is the scale SolidCraft drew it at: the one the drawing reports, and the one its
    // geometry shows.
    let (paper, real) = drawn.drawing["scale"].as_str().and_then(|s| s.split_once(':')).unwrap();
    let reported = paper.parse::<f64>().unwrap() / real.parse::<f64>().unwrap();
    for v in [&plate_view, &door_view] {
        let s = v["scale"].as_f64().unwrap_or_else(|| panic!("the view gives its scale: {v}"));
        assert!((s - reported).abs() < 1e-9, "the {} view's scale {s} is the drawing's {}", v["looks_at"], drawn.drawing["scale"]);
        assert!((s - scale).abs() < 1e-4 * s, "and the scale its outlines are drawn at ({scale})");
    }
    for w in plate_devs.windows(2) {
        let gap = (w[1].2[0] - w[0].2[0]) - (w[1].1[0] - w[0].1[0]) * scale;
        assert!(gap.abs() < 0.01, "spacing follows the placements at one scale: {plate_devs:?}");
    }
    let plate = x["enclosure"]["plate"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect::<Vec<_>>();
    let origin = [first.2[0] - first.1[0] * scale, first.2[1] - first.1[1] * scale];
    let top = [origin[0] + plate[0] * scale, origin[1] + plate[1] * scale];
    for (k, _, _) in &plate_devs {
        for p in in_view(&plate_view, k).unwrap()["outline"].as_array().unwrap() {
            let (px, py) = (p[0].as_f64().unwrap(), p[1].as_f64().unwrap());
            assert!(px > origin[0] && px < top[0] && py > origin[1] && py < top[1], "{k}'s outline inside the plate view");
        }
    }
    let visible = dxf_segments(&dxf, "VISIBLE");
    let corners = [origin, [top[0], origin[1]], top, [origin[0], top[1]]];
    for i in 0..4 {
        assert!(has_segment(&visible, corners[i], corners[(i + 1) % 4]), "the DXF draws the plate's edge {i} where the map puts it");
    }

    // The door view: the door's edges are the visible lines right of the sheet's middle (the plate view is left of
    // it, and a door device's body is behind the door, so hidden). The door device lies inside them, nearer the left
    // edge as it is placed, and the door is drawn at the plate view's scale.
    // The sheet's border (10 mm in) and its centring marks are visible lines too; the views start 15 mm in, so the
    // door's lines are the visible ones right of the middle and more than 12 mm inside every edge.
    let sheet = [map["sheet"]["size"][0].as_f64().unwrap(), map["sheet"]["size"][1].as_f64().unwrap()];
    let inside = |p: [f64; 2]| p[0] > sheet[0] / 2.0 && p[0] < sheet[0] - 12.0 && p[1] > 12.0 && p[1] < sheet[1] - 12.0;
    let door_lines: Vec<[[f64; 2]; 2]> = visible.iter().filter(|s| inside(s[0]) && inside(s[1])).copied().collect();
    assert!(!door_lines.is_empty(), "the DXF draws the door");
    let xs = || door_lines.iter().flat_map(|s| [s[0][0], s[1][0]]);
    let ys = || door_lines.iter().flat_map(|s| [s[0][1], s[1][1]]);
    let (dl, dr) = (xs().fold(f64::MAX, f64::min), xs().fold(f64::MIN, f64::max));
    let (db, dt) = (ys().fold(f64::MAX, f64::min), ys().fold(f64::MIN, f64::max));
    let door = x["enclosure"]["door"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect::<Vec<_>>();
    assert!(((dr - dl) - door[0] * scale).abs() < 0.05 && ((dt - db) - door[1] * scale).abs() < 0.05, "the door at the plate's scale");
    let s1_outline = in_view(&door_view, &s1).unwrap()["outline"].clone();
    for p in s1_outline.as_array().unwrap() {
        let (px, py) = (p[0].as_f64().unwrap(), p[1].as_f64().unwrap());
        assert!(px > dl && px < dr && py > db && py < dt, "the door device's outline inside the door's edges");
    }
    let s1_centre = centre(&s1_outline);
    assert!(s1_centre[0] < (dl + dr) / 2.0, "a device left on the door is left in the door view");
    assert!((s1_centre[0] - (dl + at(&s1)[0] * scale)).abs() < 0.05, "and as far from the door's left edge as placed");

    // Tags: every placed device's tag is text inside its outline. The drawing area holds every outline and lies
    // inside the sheet's border (10 mm in), so cropping to it leaves the border out.
    let texts = dxf_texts(&dxf, "ECAD-TAGS");
    let tag_of = |k: &str| x["devices"].as_array().unwrap().iter().find(|d| d["id"] == json!(id(k))).unwrap()["tag"].as_str().unwrap().to_string();
    let area = &map["sheet"]["drawing_area"];
    let (a, b) = ([area[0][0].as_f64().unwrap(), area[0][1].as_f64().unwrap()], [area[1][0].as_f64().unwrap(), area[1][1].as_f64().unwrap()]);
    assert!(a[0] > 10.0 && a[1] > 10.0 && b[0] < sheet[0] - 10.0 && b[1] < sheet[1] - 10.0, "the drawing area inside the border: {area}");
    for (k, v) in [(&k1, &plate_view), (&k2, &plate_view), (&k3, &plate_view), (&s1, &door_view)] {
        let outline = in_view(v, k).unwrap()["outline"].clone();
        let pts: Vec<[f64; 2]> = outline.as_array().unwrap().iter().map(|p| [p[0].as_f64().unwrap(), p[1].as_f64().unwrap()]).collect();
        let (lo, hi) = (pts[0], pts[2]);
        let tag = tag_of(k);
        let (_, p, _) = texts.iter().find(|t| t.0 == tag).unwrap_or_else(|| panic!("{tag} is text in the DXF: {texts:?}"));
        assert!(p[0] > lo[0] && p[0] < hi[0] && p[1] > lo[1] && p[1] < hi[1], "{tag} inside its outline");
        assert!(pts.iter().all(|q| q[0] >= a[0] && q[0] <= b[0] && q[1] >= a[1] && q[1] <= b[1]), "{tag}'s outline inside the drawing area");
    }

    // View titles: "Mounting plate" under the plate, "Door" under the door, on the layer ECAD shows, at least
    // 2.5 mm high (read on printed A3) and inside the drawing area, so ECAD keeps them.
    let titles = dxf_texts(&dxf, "ECAD-TITLES");
    assert_eq!(titles.iter().map(|t| t.0.as_str()).collect::<Vec<_>>(), ["Mounting plate", "Door"], "{titles:?}");
    for (t, (l, r, bottom)) in titles.iter().zip([(origin[0], top[0], origin[1]), (dl, dr, db)]) {
        let (p, h) = (t.1, t.2);
        assert!(h >= 2.5, "{} is {h} mm high", t.0);
        assert!(p[0] > l && p[0] < r && p[1] + h / 2.0 < bottom, "{} under its view: {p:?}", t.0);
        assert!(p[1] - h / 2.0 >= a[1] && p[0] >= a[0] && p[0] <= b[0], "{} inside the drawing area: {area}", t.0);
    }

    // ECAD: place it from data; every placed device listed; current, then out of date after a change.
    let placed = exec(&mut ecad, "underlay", json!({"location": "+CP1", "dxf": dxf, "map": map_text}));
    let info = exec(&mut ecad, "underlayinfo", json!({"page": placed["page"]}));
    let tags: Vec<String> = info["devices"].as_array().unwrap().iter().filter_map(|d| d["tag"].as_str().map(str::to_string)).collect();
    for k in [&k1, &k2, &k3, &s1] {
        assert!(tags.contains(&tag_of(k)), "the underlay lists {}: {info}", tag_of(k));
    }
    assert_eq!(info["status"], json!("from data"), "nothing worse than placed from data: {info}");
    assert_eq!(info["changes"], json!([]), "{info}");
    exec(&mut ecad, "setprop", json!({"device": k2, "key": "size", "value": "30x90x70"}));
    let info = exec(&mut ecad, "underlayinfo", json!({"page": placed["page"]}));
    assert_eq!(info["status"], json!("out of date"), "a changed device makes the drawing out of date: {info}");
}

#[test]
#[ignore = "slow: builds the plugin and drives ecad-mcp and solidcraft-cli (about a minute); run with --ignored"]
fn a_part_assigned_by_hand_is_drawn_and_drawn_again_where_it_is_moved_to() {
    let Some((solidcraft, ecad_bin)) = programs() else { return };
    let dir = e2e_dir().join("by-hand");
    let sub = "By hand 0a1b2c3d4e5f";
    std::fs::create_dir_all(dir.join(sub)).unwrap();
    let panel = format!("{sub}/+CP1.panel.json");
    for f in ["by-hand.ecad", "by-hand.ecad.lock", &panel, &format!("{sub}/+CP1.dxf"), &format!("{sub}/+CP1.map.json")] {
        let _ = std::fs::remove_file(dir.join(f));
    }
    let zip = build_package(&dir.join("package")).unwrap_or_else(|e| panic!("{e}"));

    let project = dir.join("by-hand.ecad");
    let root = dir.to_str().unwrap();
    let args = ["--automation-read-root", root, "--automation-write-root", root, "--write", "--create", project.to_str().unwrap()];
    let mut ecad = Mcp::start("ecad-mcp", &ecad_bin, &args, &dir.join("ecad-mcp.log")).unwrap();
    let devices = [100.0, 140.0].map(|x| place_device(&mut ecad, [x, 100.0], Some("45x90x75"), "plate"));
    let page = exec(&mut ecad, "newpage", json!({"location": "+CP1"}));
    for (k, x) in devices.iter().zip([100, 200]) {
        exec(&mut ecad, "placefootprint", json!({"device": k, "page": page["page"], "at": [x, 600]}));
    }
    let export = exec(&mut ecad, "panelexport", json!({"location": "+CP1"}));
    std::fs::write(dir.join(&panel), format!("{}\n", export["exchange"])).unwrap();
    let id = format!("cmp-{}", devices[0]);

    let mut sc = SolidCraft::start(&solidcraft, &dir, &zip, &[]).unwrap_or_else(|e| panic!("{e}"));
    let ok = |r: Result<Value, String>| r.unwrap_or_else(|e| panic!("{e}"));
    ok(sc.plugin("import", json!({"file": panel})));
    // By hand: 90 wide and 45 high, so the device on its side, its middle 300 mm from the plate's left edge and 200 from its
    // foot, made 1 m to the right of that and moved into place.
    let measured = ok(sc.command("inspect.measure", json!({})));
    let plate = &measured["bodies"].as_array().unwrap().iter().find(|b| b["name"] == "Mounting plate").unwrap()["bbox"]["min"];
    let [left, front, foot] = [0, 1, 2].map(|k| plate[k].as_f64().unwrap());
    let own = ok(sc.command("component.create", json!({"name": "My relay", "parent": 0, "activate": true})));
    let corner = json!([left + 255.0 + 1000.0, front - 75.0, foot + 177.5]);
    ok(sc.command("solid.box", json!({"corner": corner, "length": 90, "width": 75, "height": 45, "operation": "new_body", "body_name": "relay"})));
    ok(sc.command("component.activate", json!({"component": 0})));
    let shift = |sc: &mut SolidCraft, by: f64| ok(sc.command("occurrence.move", json!({"occurrence": own["occurrence"], "translate": [by, 0, 0]})));
    shift(&mut sc, -1000.0);
    ok(sc.command("select.set", json!({"items": [{"type": "occurrence", "path": [own["occurrence"]]}]})));
    ok(sc.plugin("assign", json!({"device": id})));
    let listed = ok(sc.plugin("devices", json!({})));
    let row = listed["devices"].as_array().unwrap().iter().find(|d| d["id"] == json!(id)).unwrap_or_else(|| panic!("{listed}"));
    assert_eq!((&row["linked"], &row["parts"][0]["name"]), (&json!(true), &json!("My relay")), "{listed}");

    for (by, x) in [(0.0, 300.0), (60.0, 360.0)] {
        if by != 0.0 {
            shift(&mut sc, by);
        }
        let drawn = ok(sc.plugin("drawing", json!({"include_dxf": true})));
        assert_eq!(drawn["not_drawn"], json!([]), "{drawn}");
        let device = drawn["map"]["devices"].as_array().unwrap().iter().find(|d| d["id"] == json!(id)).unwrap();
        let at = &device["in_3d"]["placement"]["at"];
        assert!((at[0].as_f64().unwrap() - x).abs() < 0.01 && (at[1].as_f64().unwrap() - 200.0).abs() < 0.01, "{device}");
        assert_eq!(device["in_3d"]["size"], json!([45.0, 90.0, 75.0]), "its own size, though it lies on its side");
        let [dxf, map] = ["dxf", "map.json"].map(|e| std::fs::read_to_string(dir.join(format!("{sub}/+CP1.{e}"))).unwrap());
        let placed = exec(&mut ecad, "underlay", json!({"location": "+CP1", "dxf": dxf, "map": map}));
        let info = exec(&mut ecad, "underlayinfo", json!({"page": placed["page"]}));
        let moved = format!("moved in 3D on the plate from x 100, y 600 mm to x {x}, y 200 mm");
        let changes = info["changes"].as_array().unwrap();
        assert!(changes.len() == 1 && changes[0].as_str().unwrap().ends_with(&moved), "only this device, and only moved: {info}");
    }
}
