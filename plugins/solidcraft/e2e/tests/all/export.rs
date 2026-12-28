//! **Export**, for real: ECAD exports a panel, the cabinet drawn in SolidCraft has models with holes and round parts in it,
//! the panel is imported and the parts assigned, the plugin sends it, and ECAD's own reader takes the file. Checked by relations:
//! - each device is in the file where it stands, with a view of what is seen of it; two alike have one view;
//! - of a push button through the door one sees only what stands in front of the door, though it is wider behind;
//! - the design has one step more to undo after the first send and none after the next, which gives the same bytes;
//! - a device with no size in ECAD gets that of its part;
//! - a device that was moved has the same view at another place;
//! - a part drawn by hand on its side and linked to a device is that device, turned, and follows where it is moved;
//! - a large panel of models with many faces stays within what SolidCraft allows a run.
//!
//! They skip, saying why, when a program is not there, and write only in the one folder.

use std::path::{Path, PathBuf};
use std::process::Command;

use ecad_solidcraft_e2e::{Mcp, SolidCraft, build_package, e2e_dir, panel_drawing_reader};
use serde_json::{Value, json};

use crate::common::{draw_cabinet, exec, import_and_assign, place_device, programs, skip};

pub(crate) fn ok<T>(r: Result<T, String>) -> T {
    r.unwrap_or_else(|e| panic!("{e}"))
}

/// A folder of the test's own, with `sub` for the project, and the parts of a drawing left there taken away.
pub(crate) fn folder(name: &str, sub: &str) -> PathBuf {
    let dir = e2e_dir().join(name);
    std::fs::create_dir_all(dir.join(sub)).unwrap();
    for f in ["panel.ecadproj".to_string(), "panel.ecadproj.lock".into(), format!("{sub}/+CP1.panel-drawing.json")] {
        let _ = std::fs::remove_file(dir.join(f));
    }
    dir
}

pub(crate) fn ecad_in(dir: &Path, program: &Path) -> Mcp {
    let (project, root) = (dir.join("panel.ecadproj"), dir.to_str().unwrap());
    let args = ["--automation-read-root", root, "--automation-write-root", root, "--write", "--create", project.to_str().unwrap()];
    ok(Mcp::start("ecad-mcp", program, &args, &dir.join("ecad-mcp.log")))
}

/// What ECAD's reader says of the file, which is not in parts.
pub(crate) fn read_by_ecad(reader: &Path, file: &Path) -> String {
    let out = Command::new(reader).arg(file).output().unwrap();
    assert!(out.status.success(), "ECAD refuses the file: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

/// The lowest corner of the box round the body `name`, and the highest.
pub(crate) fn corners(sc: &mut SolidCraft, name: &str) -> [[f64; 3]; 2] {
    let measured = ok(sc.command("inspect.measure", json!({})));
    let of = measured["bodies"].as_array().unwrap().iter().find(|b| b["name"] == name).unwrap_or_else(|| panic!("no {name}"));
    ["min", "max"].map(|k| serde_json::from_value(of["bbox"][k].clone()).unwrap())
}

pub(crate) fn component(sc: &mut SolidCraft, name: &str) -> Value {
    let listed = ok(sc.command("component.list", json!({})));
    listed["components"].as_array().unwrap().iter().find(|c| c["name"] == name).unwrap_or_else(|| panic!("no {name}")).clone()
}

pub(crate) fn steps(sc: &mut SolidCraft) -> i64 {
    let d = ok(sc.command("document.inspect", json!({"history": true, "bodies": false, "timeline": false, "measure": false})));
    d["undo_history"].as_array().into_iter().flatten().map(|s| s["steps"].as_i64().unwrap()).sum()
}

fn device<'a>(file: &'a Value, id: &str) -> &'a Value {
    file["devices"].as_array().unwrap().iter().find(|d| d["id"] == json!(format!("cmp-{id}"))).unwrap_or_else(|| panic!("no {id}"))
}

#[test]
#[ignore = "slow: builds the plugin and drives ecad-mcp and solidcraft-cli (about a minute); run with --ignored"]
fn ecad_reads_what_export_writes_and_an_unchanged_part_keeps_its_view() {
    let Some((solidcraft, ecad_bin)) = programs() else { return };
    let Some(reader) = panel_drawing_reader() else {
        return skip("ECAD's reader is not built (cargo build -p ecad-electrical --example check_panel_drawing)");
    };
    let sub = "Send 0a1b2c3d4e5f";
    let dir = folder("export", sub);
    let zip = build_package(&dir.join("package")).unwrap_or_else(|e| panic!("{e}"));

    let mut ecad = ecad_in(&dir, &ecad_bin);
    let [k1, k2] = [100.0, 140.0].map(|x| place_device(&mut ecad, [x, 100.0], Some("45x90x75"), "rail"));
    let s1 = place_device(&mut ecad, [220.0, 100.0], Some("40x40x50"), "door");
    let unplaced = place_device(&mut ecad, [260.0, 100.0], Some("20x20x20"), "plate");
    let bare = place_device(&mut ecad, [300.0, 100.0], None, "plate");
    let page = exec(&mut ecad, "newpage", json!({"location": "+CP1"}));
    exec(&mut ecad, "rail", json!({"location": "+CP1", "from": [40, 600], "length": 450}));
    for (k, x) in [(&k1, 80.0), (&k2, 180.0)] {
        exec(&mut ecad, "placefootprint", json!({"device": k, "page": page["page"], "at": [x, 600]}));
    }
    exec(&mut ecad, "placefootprint", json!({"device": bare, "page": page["page"], "at": [300, 300]}));
    exec(&mut ecad, "placefootprint", json!({"device": s1, "page": page["page"], "face": "door-outside", "at": [120, 500]}));
    exec(&mut ecad, "cutout", json!({"location": "+CP1", "face": "door-outside", "at": [300, 300], "size": "92x45"}));
    let export = exec(&mut ecad, "panelexport", json!({"location": "+CP1"}));
    let panel = format!("{sub}/+CP1.panel.json");
    std::fs::write(dir.join(&panel), format!("{}\n", export["exchange"])).unwrap();
    let tag = |k: &str| -> String {
        let all = export["exchange"]["devices"].as_array().unwrap();
        all.iter().find(|d| d["id"] == json!(format!("cmp-{k}"))).unwrap()["tag"].as_str().unwrap().into()
    };

    let mut sc = ok(SolidCraft::start(&solidcraft, &dir, &zip, &["file"]));
    draw_cabinet(&mut sc, &export["exchange"]);
    // Two contactors with a round recess in the front, and a button: a cap before the door, a stem through it, a block behind,
    // beside the plain box the part has already, which goes 50 mm in from the door.
    for k in [&k1, &k2] {
        let [lo, hi] = corners(&mut sc, &tag(k));
        let base = [(lo[0] + hi[0]) / 2.0, lo[1], (lo[2] + hi[2]) / 2.0];
        // Made in the component, so that the recess moves with it.
        let part = component(&mut sc, &tag(k))["id"].clone();
        ok(sc.command("component.activate", json!({"component": part})));
        ok(sc.command("solid.cylinder", json!({"operation": "cut", "targets": [tag(k)], "diameter": 20, "height": 5, "base": base, "axis": "Y"})));
    }
    let ([door, _], [lo, hi]) = (corners(&mut sc, "Door"), corners(&mut sc, &tag(&s1)));
    let [x, z] = [0, 2].map(|i| (lo[i] + hi[i]) / 2.0);
    let button = component(&mut sc, &tag(&s1))["id"].clone();
    ok(sc.command("component.activate", json!({"component": button})));
    for (name, diameter, from, to) in [("cap", 30.0, -12.0, -2.0), ("stem", 16.0, -2.0, 20.0), ("block", 60.0, 10.0, 45.0)] {
        ok(sc.command(
            "solid.cylinder",
            json!({"operation": "new_body", "body_name": name, "diameter": diameter, "height": to - from, "base": [x, door[1] + from, z], "axis": "Y"}),
        ));
    }
    ok(sc.command("component.activate", json!({"component": 0})));

    import_and_assign(&mut sc, &panel);

    let before = steps(&mut sc);
    let (sent, usage) = ok(sc.measured("export", json!({})));
    println!("the small cabinet, all drawn: {usage}");
    let path = dir.join(sub).join("+CP1.panel-drawing.json");
    let first = std::fs::read(&path).unwrap();
    assert_eq!(read_by_ecad(&reader, &path), "5 devices of which 5 stand in 3D, 0 without a size, 1 runs, 1 cut-outs, 0 left out, 8 views");
    // The contactor, the button and the door with its hole; a plain box needs no drawing of its own.
    assert_eq!((&sent["views_drawn_now"], steps(&mut sc)), (&json!(3), before + 1), "{sent}");
    // The two contactors have one outline from the left and the button its own; that of a plain box is a rectangle.
    assert_eq!(sent["outlines_drawn_now"], 2, "{sent}");
    let file: Value = serde_json::from_slice(&first).unwrap();
    assert_eq!(file["built_from"], export["exchange"]["fingerprint"]);
    let (c1, c2, button) = (device(&file, &k1), device(&file, &k2), device(&file, &s1));
    assert_eq!((&c1["placement"]["at"], &c2["placement"]["at"], &c1["view"]), (&json!([80.0, 600.0]), &json!([180.0, 600.0]), &c2["view"]));
    assert_eq!(c1["from_left"], c2["from_left"]);
    let outlines = [c1, button].map(|d| file["views"][d["from_left"].as_str().unwrap()]["size"].clone());
    assert_eq!(outlines, [json!([7500, 9000]), json!([6400, 6000])], "all of the button, also behind the door");
    assert_eq!(c1["placement"]["rail"], file["runs"][0]["id"]);
    let hole = &file["cut_outs"][0];
    assert_eq!((&hole["at"], &hole["shape"]), (&json!([300.0, 300.0]), &json!({"rect": [92.0, 45.0]})));
    let view = |d: &Value| file["views"][d["view"].as_str().unwrap()].clone();
    assert!(view(c1)["lines"].as_array().unwrap().contains(&json!({"circle": [2250, 4500, 1000]})), "{}", view(c1));
    assert_eq!((&button["placement"]["face"], &button["placement"]["at"]), (&json!("door-outside"), &json!([120.0, 500.0])));
    assert_eq!((&button["front"], &button["size"]), (&json!(12.0), &json!([60.0, 60.0, 64.0])));
    // A circle, or as many arcs as SolidCraft has it in: nothing of it past the cap's 30 mm.
    let outer = view(button)["outline"][0]["outer"].clone();
    assert_eq!(outer, json!({"circle": [3000, 3000, 1500]}), "only the cap");
    // The part beside the cabinet is exported on the face of its location all the same, and named.
    assert_eq!(device(&file, &unplaced)["placement"]["face"], json!("plate"));
    assert!(sent["message"].as_str().unwrap().contains(&format!("stands well off that: {}", tag(&unplaced))), "{sent}");
    let bare = device(&file, &bare);
    assert_eq!((&bare["placement"]["at"], &bare["size"]), (&json!([300.0, 300.0]), &json!([50.0, 50.0, 50.0])));
    assert!(bare["view"].is_string());

    let (again, usage) = ok(sc.measured("export", json!({})));
    println!("the small cabinet, nothing drawn: {usage}");
    assert_eq!((&again["views_drawn_now"], &again["outlines_drawn_now"], steps(&mut sc)), (&json!(0), &json!(0), before + 1), "{again}");
    assert!(std::fs::read(&path).unwrap() == first, "an unchanged design sends the same bytes");
    assert_eq!(std::fs::metadata(dir.join(sub).join("part-view.svg")).unwrap().len(), 0);

    let moved = component(&mut sc, &tag(&k2))["occurrences"][0]["id"].clone();
    ok(sc.command("occurrence.move", json!({"occurrence": moved, "translate": [70, 0, 0]})));
    let sent = ok(sc.plugin("export", json!({})));
    assert_eq!((&sent["views_drawn_now"], &sent["outlines_drawn_now"]), (&json!(0), &json!(0)), "{sent}");
    read_by_ecad(&reader, &path);
    let mut now: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(device(&now, &k2)["placement"]["at"], json!([250.0, 600.0]));
    let place = now["devices"].as_array_mut().unwrap().iter_mut().find(|d| d["id"] == json!(format!("cmp-{k2}"))).unwrap();
    place["placement"]["at"] = json!([180.0, 600.0]);
    now["fingerprint"] = file["fingerprint"].clone();
    for (now, was) in now["devices"].as_array().unwrap().iter().zip(file["devices"].as_array().unwrap()) {
        assert_eq!(now, was);
    }
    assert_eq!(now, file, "nothing else is different");
}

/// A part of 90 wide and 45 high, with its own zero 1 m from where it stands. The part it takes the place of still stands on the plate, and
/// is left out by name.
#[test]
#[ignore = "slow: builds the plugin and drives ecad-mcp and solidcraft-cli (about a minute); run with --ignored"]
fn a_part_assigned_by_hand_is_exported_again_where_it_is_moved_to() {
    let Some((solidcraft, ecad_bin)) = programs() else { return };
    let sub = "By hand 0a1b2c3d4e5f";
    let dir = folder("by-hand", sub);
    let zip = build_package(&dir.join("package")).unwrap_or_else(|e| panic!("{e}"));

    let mut ecad = ecad_in(&dir, &ecad_bin);
    let devices = [100.0, 140.0].map(|x| place_device(&mut ecad, [x, 100.0], Some("45x90x75"), "plate"));
    let page = exec(&mut ecad, "newpage", json!({"location": "+CP1"}));
    for (k, x) in devices.iter().zip([100, 200]) {
        exec(&mut ecad, "placefootprint", json!({"device": k, "page": page["page"], "at": [x, 600]}));
    }
    let export = exec(&mut ecad, "panelexport", json!({"location": "+CP1"}));
    let panel = format!("{sub}/+CP1.panel.json");
    std::fs::write(dir.join(&panel), format!("{}\n", export["exchange"])).unwrap();
    let id = format!("cmp-{}", devices[0]);

    let mut sc = ok(SolidCraft::start(&solidcraft, &dir, &zip, &["file"]));
    draw_cabinet(&mut sc, &export["exchange"]);
    import_and_assign(&mut sc, &panel);
    // Its middle is 300 mm from the plate's left edge and 200 from its foot.
    let [[left, front, foot], _] = corners(&mut sc, "Mounting plate");
    let own = ok(sc.command("component.create", json!({"name": "My relay", "parent": 0, "activate": true})));
    let corner = json!([left + 255.0 + 1000.0, front - 75.0, foot + 177.5]);
    ok(sc.command("solid.box", json!({"corner": corner, "length": 90, "width": 75, "height": 45, "operation": "new_body", "body_name": "relay"})));
    ok(sc.command("component.activate", json!({"component": 0})));
    let shift = |sc: &mut SolidCraft, by: f64| ok(sc.command("occurrence.move", json!({"occurrence": own["occurrence"], "translate": [by, 0, 0]})));
    shift(&mut sc, -1000.0);
    ok(sc.command("select.set", json!({"items": [{"type": "occurrence", "path": [own["occurrence"]]}]})));
    // As in the window: the row is clicked, and the button is given none.
    ok(sc.plugin("goto", json!({"event": "select", "row": id})));
    ok(sc.plugin("assign", json!({})));
    let listed = ok(sc.plugin("refresh", json!({})));
    let row = listed["devices"].as_array().unwrap().iter().find(|d| d["id"] == json!(id)).unwrap_or_else(|| panic!("{listed}"));
    assert_eq!((&row["assigned"], &row["parts"][0]["name"]), (&json!(true), &json!("My relay")), "{listed}");

    for (by, x) in [(0.0, 300.0), (60.0, 360.0)] {
        if by != 0.0 {
            shift(&mut sc, by);
        }
        let sent = ok(sc.plugin("export", json!({})));
        assert_eq!(sent["left_out"], json!([{"device": null, "name": "-K01", "why": "no_device"}]), "{sent}");
        let file: Value = serde_json::from_slice(&std::fs::read(dir.join(sub).join("+CP1.panel-drawing.json")).unwrap()).unwrap();
        let k = device(&file, &devices[0]);
        let at = &k["placement"]["at"];
        assert!((at[0].as_f64().unwrap() - x).abs() < 0.01 && (at[1].as_f64().unwrap() - 200.0).abs() < 0.01, "{k}");
        assert_eq!((&k["size"], &k["placement"]["turn"]), (&json!([45.0, 90.0, 75.0]), &json!(90)), "its own size, though it lies on its side");
    }
}

/// 150 devices of 40 sizes, each with 48 holes, so of about a hundred faces.
#[test]
#[ignore = "slow: builds the plugin and drives ecad-mcp and solidcraft-cli (some minutes); run with --ignored"]
fn a_large_panel_is_exported_within_what_solidcraft_allows_a_run() {
    let Some((solidcraft, ecad_bin)) = programs() else { return };
    let Some(reader) = panel_drawing_reader() else {
        return skip("ECAD's reader is not built (cargo build -p ecad-electrical --example check_panel_drawing)");
    };
    let sub = "Large 0a1b2c3d4e5f";
    let dir = folder("large", sub);
    let zip = build_package(&dir.join("package")).unwrap_or_else(|e| panic!("{e}"));

    let mut ecad = ecad_in(&dir, &ecad_bin);
    let size = |i: usize| [18 + i % 8 * 4, 60 + i % 40 / 8 * 10];
    let devices: Vec<String> = (0..150)
        .map(|i| {
            let [w, h] = size(i);
            place_device(&mut ecad, [40.0 + (i % 15) as f64 * 20.0, 40.0 + (i / 15) as f64 * 15.0], Some(&format!("{w}x{h}x60")), "plate")
        })
        .collect();
    let page = exec(&mut ecad, "newpage", json!({"location": "+CP1"}));
    exec(&mut ecad, "enclosure", json!({"location": "+CP1", "size": "1200x2000x400"}));
    for (i, k) in devices.iter().enumerate() {
        exec(&mut ecad, "placefootprint", json!({"device": k, "page": page["page"], "at": [60 + i % 20 * 50, 100 + i / 20 * 130]}));
    }
    let export = exec(&mut ecad, "panelexport", json!({"location": "+CP1"}));
    let panel = format!("{sub}/+CP1.panel.json");
    std::fs::write(dir.join(&panel), format!("{}\n", export["exchange"])).unwrap();

    let mut sc = ok(SolidCraft::start(&solidcraft, &dir, &zip, &["file"]));
    draw_cabinet(&mut sc, &export["exchange"]);
    let measured = ok(sc.command("inspect.measure", json!({})));
    for (i, d) in export["exchange"]["devices"].as_array().unwrap().iter().enumerate() {
        let tag = d["tag"].as_str().unwrap();
        let of = measured["bodies"].as_array().unwrap().iter().find(|b| b["name"] == tag).unwrap();
        let ([x, y, z], [w, h]) =
            (serde_json::from_value::<[f64; 3]>(of["bbox"]["min"].clone()).unwrap(), [0, 1].map(|k| d["size"][k].as_f64().unwrap()));
        let (dx, dy, hole) = (w / 6.0, h / 8.0, format!("hole {i}"));
        let base = [x + dx / 2.0, y, z + dy / 2.0];
        let cut = json!({"operation": "cut", "targets": [tag], "diameter": 2, "height": 4, "base": base, "axis": "Y", "name": hole});
        ok(sc.command("solid.cylinder", cut));
        let all = json!({"features": [hole], "dir1": [1, 0, 0], "count1": 6, "spacing1": dx, "dir2": [0, 0, 1], "count2": 8, "spacing2": dy});
        ok(sc.command("solid.pattern.rectangular", all));
    }
    let assigned = import_and_assign(&mut sc, &panel);
    assert_eq!(assigned["assigned"].as_array().unwrap().len(), 153, "{assigned}");
    for drawn in [40, 0] {
        let (sent, usage) = ok(sc.measured("export", json!({})));
        println!("{} views drawn: {usage}", sent["views_drawn_now"]);
        assert_eq!((&sent["views_drawn_now"], &sent["devices_placed"]), (&json!(drawn), &json!(150)), "{sent}");
        let of = |k: &str| usage[k].as_f64().unwrap();
        assert!(of("fuel_consumed") < 0.5 * of("fuel_limit") && of("memory_peak_bytes") < 0.5 * of("memory_limit_bytes"), "{usage}");
    }
    let read = read_by_ecad(&reader, &dir.join(sub).join("+CP1.panel-drawing.json"));
    assert!(read.starts_with("150 devices of which 150 stand in 3D, 0 without a size"), "{read}");
}
