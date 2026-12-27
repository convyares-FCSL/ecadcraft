//! **Rails**, for real: the rails of a cabinet in the list, and devices put on them, in SolidCraft without its window. Checked by relations:
//! - the rails are called from the top down and a click selects the one alone;
//! - a device goes to its rail by the face picked, and a second of its part number by any face of it;
//! - it slides to the rail's end and no further, and the run is taken back in one step;
//! - an export after it has each device where it stands, on the door too, whether that is shut or open;
//! - an upright rail takes a device as a level one does.
//!
//! It skips, saying why, when a program is not there, and writes only in the one folder.

use ecad_solidcraft_e2e::{SolidCraft, build_package};
use serde_json::{Value, json};

use crate::common::{RAILS, assign_runs, draw, draw_body, draw_cabinet, exec, import_and_assign, place_device, programs};
use crate::export::{component, corners, ecad_in, folder, ok, steps};

/// The face of the body `body` that looks along `way`.
fn face(sc: &mut SolidCraft, body: &str, way: [i32; 3]) -> Value {
    let faces = ok(sc.command("model.faces", json!({"body": body})));
    let looks = |f: &&Value| (0..3).all(|k| (f["plane_normal"][k].as_f64().unwrap() - f64::from(way[k])).abs() < 1e-6);
    let f = faces["faces"].as_array().unwrap().iter().find(looks).unwrap_or_else(|| panic!("{body} has no such face"));
    json!([{"type": "face", "body": body, "index": f["index"], "point": f["point"]}])
}

const BACK: [i32; 3] = [0, 1, 0];
const FRONT: [i32; 3] = [0, -1, 0];

/// `pick`, clicked at `x`, `z` of the same face.
fn clicked(pick: &Value, x: f64, z: f64) -> Value {
    let mut at = pick.clone();
    (at[0]["point"][0], at[0]["point"][2]) = (json!(x), json!(z));
    at
}

fn shift(sc: &mut SolidCraft, name: &str, by: [f64; 3]) {
    let occurrence = component(sc, name)["occurrences"][0]["id"].clone();
    ok(sc.command("occurrence.move", json!({"occurrence": occurrence, "translate": by})));
}

fn assert_near(a: f64, b: f64, what: &str) {
    assert!((a - b).abs() < 0.01, "{what}: {a}, not {b}");
}

fn middle([lo, hi]: [[f64; 3]; 2]) -> [f64; 3] {
    [0, 1, 2].map(|k| (lo[k] + hi[k]) / 2.0)
}

#[test]
#[ignore = "slow: builds the plugin and drives ecad-mcp and solidcraft-cli (about a minute); run with --ignored"]
fn devices_are_put_on_rails_slide_along_them_and_are_exported_there() {
    let Some((solidcraft, ecad_bin)) = programs() else { return };
    let sub = "Rails 0a1b2c3d4e5f";
    let dir = folder("rails", sub);
    // What an earlier run remembered for the part number would be known here.
    let _ = std::fs::remove_dir_all(dir.join("settings"));
    let zip = ok(build_package(&dir.join("package")));

    let mut ecad = ecad_in(&dir, &ecad_bin);
    let [k1, k2] = [100.0, 140.0].map(|x| place_device(&mut ecad, [x, 100.0], Some("45x90x75"), "rail"));
    let on_door = place_device(&mut ecad, [220.0, 100.0], Some("40x40x50"), "rail");
    for k in [&k1, &k2] {
        exec(&mut ecad, "setprop", json!({"device": k, "key": "manufacturer_part_no", "value": "KM-9"}));
    }
    let page = exec(&mut ecad, "newpage", json!({"location": "+CP1"}))["page"].clone();
    for z in [300, 600] {
        exec(&mut ecad, "rail", json!({"location": "+CP1", "from": [40, z], "length": 450}));
    }
    for (k, x) in [(&k1, 80), (&k2, 180)] {
        exec(&mut ecad, "placefootprint", json!({"device": k, "page": page, "at": [x, 600]}));
    }
    exec(&mut ecad, "placefootprint", json!({"device": on_door, "page": page, "face": "door-outside", "at": [220, 500]}));
    let x = exec(&mut ecad, "panelexport", json!({"location": "+CP1"}))["exchange"].clone();
    let panel = format!("{sub}/+CP1.panel.json");
    std::fs::write(dir.join(&panel), format!("{x}\n")).unwrap();
    let tag = |k: &str| {
        let all = x["devices"].as_array().unwrap();
        all.iter().find(|d| d["id"] == json!(format!("cmp-{k}"))).unwrap()["tag"].as_str().unwrap().to_string()
    };
    let (t1, t2, t3) = (tag(&k1), tag(&k2), tag(&on_door));

    let mut sc = ok(SolidCraft::start(&solidcraft, &dir, &zip, &["file"]));
    draw_cabinet(&mut sc, &x);
    // The device on the door stands off it by a rail and 1 mm.
    let [lo, hi] = corners(&mut sc, &t3);
    let z = middle([lo, hi])[2];
    draw(&mut sc, &json!(0), "Door rail", [[lo[0] - 50.0, lo[1], z - 17.5], [hi[0] + 50.0, lo[1] + 7.5, z + 17.5]]);
    // Its cap goes through the door: of a part behind it nothing is exported.
    let [c, front] = [middle([lo, hi])[0], corners(&mut sc, "Door")[0][1]];
    let part = component(&mut sc, &t3)["id"].clone();
    ok(sc.command("component.activate", json!({"component": part})));
    let cap =
        json!({"operation": "new_body", "body_name": "cap", "corner": [c - 5.0, front - 13.5, z - 5.0], "length": 10, "width": 20, "height": 10});
    ok(sc.command("solid.box", cap));
    ok(sc.command("component.activate", json!({"component": 0})));
    shift(&mut sc, &t3, [0.0, 8.5, 0.0]);
    import_and_assign(&mut sc, &panel);
    assign_runs(&mut sc, "rails", &["Door rail"]);
    ok(sc.plugin("auto-locate", json!({})));

    let rails = ok(sc.plugin("refresh", json!({})))["rails"].clone();
    let bodies: Vec<String> = rails.as_array().unwrap().iter().map(|r| r["bodies"][0].as_str().unwrap().to_string()).collect();
    let heights: Vec<f64> = bodies.iter().map(|b| middle(corners(&mut sc, b))[2]).collect();
    assert!(bodies.len() == 3 && heights[0] > heights[1] && bodies[2] == "Door rail", "{rails}");
    let went = ok(sc.plugin("goto", json!({"panel": "rails", "event": "select", "row": format!("rail:{}", rails[0]["id"].as_str().unwrap())})));
    assert!(went["said"].as_str().unwrap().contains(&t1), "{went}");
    let selected = ok(sc.command("selection.get", json!({})));
    let items = selected["items"].as_array().unwrap_or_else(|| panic!("{selected}"));
    assert!(items.len() == 1 && items[0].to_string().contains(&bodies[0]), "{selected}");

    // The first: its back is picked. It stands 2 before the rail and 3 too high.
    shift(&mut sc, &t1, [0.0, -2.0, 3.0]);
    shift(&mut sc, &t2, [0.0, -2.0, -4.0]);
    let (before, count) = (corners(&mut sc, &t1), steps(&mut sc));
    let [seat, front] = [face(&mut sc, &t1, BACK), face(&mut sc, &bodies[0], FRONT)];
    let rail = clicked(&front, middle(before)[0], middle(before)[2]);
    let done = ok(sc.plugin("put-on-rail", json!({"seat": seat, "rail": rail})));
    let on = corners(&mut sc, &t1);
    let runs = corners(&mut sc, &bodies[0]);
    assert_near(on[1][1], runs[0][1], "its back is on the rail's front");
    assert_near(middle(on)[2], middle(runs)[2], "level with the rail");
    assert_near(on[0][0], before[0][0], "its middle is where the rail was clicked");
    assert!(done["message"].as_str().unwrap().contains("2 back, 3 down"), "{done}");
    // One step, and what is remembered holds after it is taken back.
    assert_eq!(steps(&mut sc), count + 1);
    ok(sc.command("edit.undo", json!({})));
    assert_eq!((corners(&mut sc, &t1), steps(&mut sc)), (before, count));
    let listed = ok(sc.command("joint.list", json!({"quiet": true})));
    assert_eq!(listed["joints"], json!([]), "{listed}");
    assert_eq!(component(&mut sc, RAILS)["occurrences"][0]["grounded"], json!(false));

    // Then by any face, and the second of the part number with it.
    for t in [&t1, &t2] {
        let along = middle(corners(&mut sc, t))[0];
        // At the rail's end first, then where it was, now that it is on the rail.
        for (x, stands) in [(runs[0][0] + 1.0, None), (along, Some(along))] {
            let any = face(&mut sc, t, FRONT);
            ok(sc.plugin("put-on-rail", json!({"seat": any, "rail": clicked(&front, x, middle(runs)[2])})));
            let on = corners(&mut sc, t);
            assert_near(on[1][1], runs[0][1], "its back is on the rail's front");
            match stands {
                Some(x) => assert_near(middle(on)[0], x, "its middle is where the rail was clicked"),
                None => assert_near(on[0][0], runs[0][0], "it is whole on the rail"),
            }
        }
    }
    let door_seat = face(&mut sc, &t3, FRONT);
    let done = ok(sc.plugin("put-on-rail", json!({"seat": door_seat})));
    assert_eq!(done["rail"], json!("Rail 3"), "{done}");
    assert_near(corners(&mut sc, &t3)[0][1], corners(&mut sc, "Door rail")[1][1], "it stands on the door's rail");

    // Dragged far past the end it stops there, and the rail stays.
    let occurrence = component(&mut sc, &t2)["occurrences"][0]["id"].clone();
    let at = middle(corners(&mut sc, &t2));
    let reached = ok(sc.command("joint.reach", json!({"occurrence": occurrence, "at": at, "point": [5000.0, at[1], at[2]], "quiet": true})));
    assert_eq!((&reached["reached"], &reached["stopped_by_limit"][0]["limit"]), (&json!(false), &json!("max")), "{reached}");
    assert_near(corners(&mut sc, &t2)[1][0], runs[1][0], "its side is at the rail's end");
    assert_eq!(corners(&mut sc, &bodies[0]), runs);

    // The export has it all, and again with the door swung open and what is on it, which the joint takes along.
    let mut places = Vec::new();
    for swing in [false, true] {
        if swing {
            let hinge = corners(&mut sc, "Door")[0];
            for name in ["Door", "Door rail"] {
                let occurrence = component(&mut sc, name)["occurrences"][0]["id"].clone();
                let turn = json!({"occurrence": occurrence, "space": "world", "axis": [0, 0, 1], "angle": "-90 deg", "origin": hinge, "move_grounded": true});
                ok(sc.command("occurrence.move", turn));
            }
        }
        let sent = ok(sc.plugin("export", json!({})));
        let file: Value = serde_json::from_slice(&std::fs::read(dir.join(sub).join("+CP1.panel-drawing.json")).unwrap()).unwrap();
        let of = |k: &str| file["devices"].as_array().unwrap().iter().find(|d| d["id"] == json!(format!("cmp-{k}"))).unwrap()["placement"].clone();
        assert_eq!((&of(&k1)["at"], &of(&k2)["at"]), (&json!([80.0, 600.0]), &json!([467.5, 600.0])), "{sent}");
        assert_eq!((&of(&k1)["rail"], &of(&on_door)["face"]), (&of(&k2)["rail"], &json!("door-outside")), "open: {swing}, {} {sent}", of(&on_door));
        places.push(of(&on_door));
    }
    assert_eq!(places[0], places[1], "the door's device is where it was on the door");

    // An upright rail beside the cabinet's own, and a part that is of no device.
    let plate = corners(&mut sc, "Mounting plate");
    let runs = component(&mut sc, RAILS)["id"].clone();
    draw_body(&mut sc, &runs, "Upright", [[plate[1][0] - 40.0, -7.5, 50.0], [plate[1][0] - 5.0, 0.0, 250.0]]);
    draw(&mut sc, &json!(0), "Loose", [[1500.0, -60.0, 900.0], [1530.0, 0.0, 960.0]]);
    let [seat, rail] = [face(&mut sc, "Loose", BACK), face(&mut sc, "Upright", FRONT)];
    let rail = clicked(&rail, plate[1][0] - 20.0, 249.0);
    ok(sc.plugin("put-on-rail", json!({"seat": seat, "rail": rail, "height": 2.0, "depth": 1.0})));
    let [lo, hi] = corners(&mut sc, "Loose");
    assert_near(middle([lo, hi])[0], plate[1][0] - 22.5 + 2.0, "height is to the right");
    assert_near(hi[1], -8.5, "depth is off the rail");
    assert_near(hi[2], 250.0, "at the nearest end, whole on the rail");
}
