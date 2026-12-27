//! **Locations**, for real: a cabinet with its rails in two components and its trunking in two, a device on a rail, one through the door and one on a
//! wall, in SolidCraft without its window. Checked by relations:
//! - all components of rails, and of trunking, are taken in one press, and each body is one rail or piece;
//! - what is measured is where each stands, and what is set by hand stays;
//! - of the inside and the outside one half is in view, and changing over twice brings back what was;
//! - ECAD's reader takes the export, which has each device on the face of its location.
//!
//! It skips, saying why, when a program is not there, and writes only in the one folder.

use ecad_solidcraft_e2e::{SolidCraft, build_package, panel_drawing_reader};
use serde_json::{Value, json};

use crate::common::{RAILS, TRUNKING, assign_runs, draw, draw_cabinet, exec, import_and_assign, place_device, programs, skip};
use crate::export::{component, corners, ecad_in, folder, ok, read_by_ecad};

/// The names of the bodies in view.
fn seen(sc: &mut SolidCraft) -> Vec<String> {
    let d = ok(sc.command("document.inspect", json!({"measure": false, "timeline": false})));
    d["bodies"].as_array().unwrap().iter().filter(|b| b["visible"] == true).map(|b| b["name"].as_str().unwrap().to_string()).collect()
}

#[test]
#[ignore = "slow: builds the plugin and drives ecad-mcp and solidcraft-cli (about a minute); run with --ignored"]
fn a_cabinet_with_rails_and_trunking_in_parts_is_located_shown_by_halves_and_exported() {
    let Some((solidcraft, ecad_bin)) = programs() else { return };
    let Some(reader) = panel_drawing_reader() else {
        return skip("ECAD's reader is not built (cargo build -p ecad-electrical --example check_panel_drawing)");
    };
    let sub = "Locations 0a1b2c3d4e5f";
    let dir = folder("locations", sub);
    let zip = ok(build_package(&dir.join("package")));

    let mut ecad = ecad_in(&dir, &ecad_bin);
    let k1 = place_device(&mut ecad, [100.0, 100.0], Some("45x90x75"), "rail");
    let s1 = place_device(&mut ecad, [220.0, 100.0], Some("40x40x50"), "door");
    let on_wall = place_device(&mut ecad, [260.0, 100.0], Some("40x80x60"), "plate");
    let page = exec(&mut ecad, "newpage", json!({"location": "+CP1"}))["page"].clone();
    exec(&mut ecad, "enclosure", json!({"location": "+CP1", "size": "600x800x300"}));
    exec(&mut ecad, "rail", json!({"location": "+CP1", "from": [40, 600], "length": 450}));
    exec(&mut ecad, "trunking", json!({"location": "+CP1", "from": [40, 700], "length": 450, "size": "40x60"}));
    exec(&mut ecad, "placefootprint", json!({"device": k1, "page": page, "at": [80, 600]}));
    exec(&mut ecad, "placefootprint", json!({"device": s1, "page": page, "face": "door-outside", "at": [120, 500]}));
    let x = exec(&mut ecad, "panelexport", json!({"location": "+CP1"}))["exchange"].clone();
    let panel = format!("{sub}/+CP1.panel.json");
    std::fs::write(dir.join(&panel), format!("{x}\n")).unwrap();
    let tag = |k: &str| -> String {
        let all = x["devices"].as_array().unwrap();
        all.iter().find(|d| d["id"] == json!(format!("cmp-{k}"))).unwrap()["tag"].as_str().unwrap().into()
    };
    let (t1, ts, tw) = (tag(&k1), tag(&s1), tag(&on_wall));

    let mut sc = ok(SolidCraft::start(&solidcraft, &dir, &zip, &["file"]));
    for name in ["NOTICE", "LICENSE-MIT", "LICENSE-APACHE"] {
        assert!(dir.join("plugins/ecad-panel").join(name).is_file(), "SolidCraft installs {name} with the plugin");
    }
    draw_cabinet(&mut sc, &x);
    draw(&mut sc, &json!(0), "Lower rail", [[40.0, -7.5, 282.5], [490.0, 0.0, 317.5]]);
    draw(&mut sc, &json!(0), "Lower duct", [[40.0, -60.0, 180.0], [490.0, 0.0, 220.0]]);
    // From beside the cabinet to the left wall, whose sheet is 2 mm, halfway its depth.
    let (housing, [lo, _]) = (corners(&mut sc, "Enclosure"), corners(&mut sc, &tw));
    let to = [housing[0][0] + 2.0, housing[0][1] + 120.0, housing[0][2] + 300.0];
    // The door's device goes 12 mm forward, through it: of a part behind it nothing is exported.
    for (t, by) in [(&tw, [0, 1, 2].map(|k| to[k] - lo[k])), (&ts, [0.0, -12.0, 0.0])] {
        let occurrence = component(&mut sc, t)["occurrences"][0]["id"].clone();
        ok(sc.command("occurrence.move", json!({"occurrence": occurrence, "translate": by})));
    }

    import_and_assign(&mut sc, &panel);
    // Taken off, so that both are given in one press.
    for (row, names) in [("rails", [RAILS, "Lower rail"]), ("trunking", [TRUNKING, "Lower duct"])] {
        ok(sc.plugin("goto", json!({"device": row})));
        ok(sc.plugin("unassign", json!({})));
        let done = assign_runs(&mut sc, row, &names);
        assert!(names.iter().all(|n| done["message"].as_str().unwrap().contains(n)), "{done}");
    }
    let listed = ok(sc.plugin("refresh", json!({})));
    let rails: Vec<&Value> = listed["rails"].as_array().unwrap().iter().map(|r| &r["bodies"][0]).collect();
    assert_eq!(rails, ["rail 1", "Lower rail"], "{listed}");

    ok(sc.plugin("auto-locate", json!({})));
    let located = |sc: &mut SolidCraft| {
        let listed = ok(sc.plugin("refresh", json!({})));
        let of = |t: &String| listed["devices"].as_array().unwrap().iter().find(|d| d["tag"] == json!(t)).unwrap()["located"].clone();
        [&t1, &ts, &tw].map(of)
    };
    assert_eq!(located(&mut sc), [json!("plate"), json!("door-outside"), json!("left-inside")]);
    // By hand it stays, whatever is measured.
    for side in ["right-inside", "left-outside"] {
        ok(sc.plugin("goto", json!({"device": tw})));
        ok(sc.plugin("location", json!({"location": side})));
        ok(sc.plugin("auto-locate", json!({})));
        assert_eq!(located(&mut sc)[2], json!(side));
    }

    // A click on its row shows the half it is in now.
    ok(sc.plugin("goto", json!({"device": tw})));
    let outside = seen(&mut sc);
    assert!([&ts, &tw].iter().all(|t| outside.contains(t)) && !outside.contains(&t1), "{outside:?}");
    ok(sc.plugin("show-inside-outside", json!({})));
    let inside = seen(&mut sc);
    assert!(inside.contains(&t1) && ["rail 1", "Lower duct"].iter().all(|b| inside.iter().any(|i| i == b)), "{inside:?}");
    assert!(outside.iter().all(|b| !inside.contains(b)), "never both: {inside:?} and {outside:?}");
    ok(sc.plugin("show-inside-outside", json!({})));
    assert_eq!(seen(&mut sc), outside);

    // Of a device on the outside with nothing out of the wall there is no view: it is named. Pushed 10 mm through the wall it is exported there.
    let sent = ok(sc.plugin("export", json!({})));
    assert_eq!(sent["left_out"].as_array().unwrap().iter().map(|l| &l["name"]).collect::<Vec<_>>(), [&json!(tw)], "{sent}");
    let occurrence = component(&mut sc, &tw)["occurrences"][0]["id"].clone();
    ok(sc.command("occurrence.move", json!({"occurrence": occurrence, "translate": [-12.0, 0.0, 0.0]})));
    let sent = ok(sc.plugin("export", json!({})));
    let path = dir.join(sub).join("+CP1.panel-drawing.json");
    let file: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    let of = |k: &str| file["devices"].as_array().unwrap().iter().find(|d| d["id"] == json!(format!("cmp-{k}"))).unwrap()["placement"].clone();
    assert_eq!([&k1, &s1, &on_wall].map(|k| of(k)["face"].clone()), [json!("plate"), json!("door-outside"), json!("left-outside")], "{sent}");
    let kinds: Vec<&Value> = file["runs"].as_array().unwrap().iter().map(|r| &r["kind"]).collect();
    assert_eq!(["rail", "trunking"].map(|k| kinds.iter().filter(|v| **v == k).count()), [2, 2], "{sent}");
    println!("ECAD reads it: {}", read_by_ecad(&reader, &path));
}
