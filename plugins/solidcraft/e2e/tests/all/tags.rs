//! The tags in the 3D view, for real: a panel from ECAD, its cabinet drawn in SolidCraft, the tags there unasked, put right and turned off.
//! Checked by relations:
//! - the drawing file is the same to the byte whether its views are drawn with the tags there or without;
//! - each button makes one step to undo when a tag changes and none when nothing does, and an undo takes the tags back whole;
//! - a tag goes where its part is moved, and is hidden with it, and while the door is shown so is each tag of what is behind it;
//! - a note of the person's own stays as it is.
//!
//! It skips, saying why, when a program is not there, and writes only in the one folder.

use ecad_solidcraft_e2e::{SolidCraft, build_package};
use serde_json::{Value, json};

use crate::common::{draw_cabinet, exec, import_and_assign, place_device, programs};
use crate::export::{component, corners, ecad_in, folder, ok, steps};

const OWN: &str = "Check this";

/// Each note's text, place and whether it is hidden, the person's own left out.
fn tags(sc: &mut SolidCraft) -> Vec<(String, [f64; 3], bool)> {
    let listed = ok(sc.command("note.list", json!({})));
    let of = |n: &Value| (n["text"].as_str().unwrap().to_string(), serde_json::from_value(n["anchor"].clone()).unwrap(), n["hidden"] == true);
    let (own, mut ours): (Vec<_>, Vec<_>) = listed["notes"].as_array().unwrap().iter().map(of).partition(|(text, ..)| text == OWN);
    assert_eq!(own, [(OWN.to_string(), [1.0, 2.0, 3.0], false)], "the person's own");
    ours.sort_by(|a, b| a.0.cmp(&b.0));
    ours
}

/// The middle of the front of the body `name`, to 0.001 mm.
fn front_of(sc: &mut SolidCraft, name: &str) -> [f64; 3] {
    let [lo, hi] = corners(sc, name);
    [(lo[0] + hi[0]) / 2.0, lo[1], (lo[2] + hi[2]) / 2.0].map(|v| (v * 1e3).round() / 1e3)
}

/// How many steps to undo `run` made.
fn made(sc: &mut SolidCraft, run: impl FnOnce(&mut SolidCraft)) -> i64 {
    let before = steps(sc);
    run(sc);
    steps(sc) - before
}

#[test]
#[ignore = "slow: builds the plugin and drives ecad-mcp and solidcraft-cli (about a minute); run with --ignored"]
fn the_tags_in_3d_follow_the_parts_and_stay_out_of_what_goes_to_ecad() {
    let Some((solidcraft, ecad_bin)) = programs() else { return };
    let sub = "Tags 0a1b2c3d4e5f";
    let dir = folder("tags", sub);
    let zip = build_package(&dir.join("package")).unwrap_or_else(|e| panic!("{e}"));

    let mut ecad = ecad_in(&dir, &ecad_bin);
    let [k1, k2] = [100.0, 140.0].map(|x| place_device(&mut ecad, [x, 100.0], Some("18x90x75"), "plate"));
    let s1 = place_device(&mut ecad, [220.0, 100.0], Some("40x40x50"), "door");
    let page = exec(&mut ecad, "newpage", json!({"location": "+CP1"}));
    exec(&mut ecad, "enclosure", json!({"location": "+CP1", "size": "600x800x300"}));
    for (k, x) in [(&k1, 100), (&k2, 118)] {
        exec(&mut ecad, "placefootprint", json!({"device": k, "page": page["page"], "at": [x, 600]}));
    }
    exec(&mut ecad, "placefootprint", json!({"device": s1, "page": page["page"], "face": "door-outside", "at": [120, 500]}));
    let export = exec(&mut ecad, "panelexport", json!({"location": "+CP1"}));
    let panel = format!("{sub}/+CP1.panel.json");
    std::fs::write(dir.join(&panel), format!("{}\n", export["exchange"])).unwrap();
    let all = export["exchange"]["devices"].as_array().unwrap();
    let [k1, k2, s1] = [k1, k2, s1].map(|k| all.iter().find(|d| d["id"] == json!(format!("cmp-{k}"))).unwrap()["tag"].as_str().unwrap().to_string());
    let path = dir.join(sub).join("+CP1.panel-drawing.json");

    // The same cabinet twice, each drawn from nothing: first without the tags, then with them.
    let mut files = Vec::new();
    let mut last = None;
    for on in [false, true] {
        drop(last.take());
        let mut sc = ok(SolidCraft::start(&solidcraft, &dir, &zip, &["file"]));
        draw_cabinet(&mut sc, &export["exchange"]);
        // A recess in the front, so that there is a view to draw, right where the tag is.
        let ([lo, _], at) = (corners(&mut sc, &k1), front_of(&mut sc, &k1));
        let part = component(&mut sc, &k1)["id"].clone();
        ok(sc.command("component.activate", json!({"component": part})));
        let base = [at[0], lo[1], at[2]];
        ok(sc.command("solid.cylinder", json!({"operation": "cut", "targets": [k1], "diameter": 10, "height": 5, "base": base, "axis": "Y"})));
        ok(sc.command("component.activate", json!({"component": 0})));
        import_and_assign(&mut sc, &panel);
        ok(sc.command("note.add", json!({"text": OWN, "anchor": [1, 2, 3]})));
        assert_eq!(tags(&mut sc).len(), 3, "there without being asked for");
        assert_eq!(made(&mut sc, |sc| drop(ok(sc.plugin("show-or-hide", json!({"tags": on}))))), i64::from(!on));
        assert_eq!(tags(&mut sc).len(), if on { 3 } else { 0 });
        let sent = ok(sc.plugin("export", json!({})));
        assert!(sent["views_drawn_now"].as_u64().unwrap() > 0, "{sent}");
        files.push(std::fs::read(&path).unwrap());
        last = Some(sc);
    }
    assert!(files[0] == files[1], "the tags are in the drawing file");
    let mut sc = last.unwrap();

    // Those in view: the button's while the door is shown, the contactors' while it is hidden.
    let expected = |sc: &mut SolidCraft, seen: &[&String]| {
        let mut all = [&k1, &k2, &s1].map(|tag| (tag.clone(), front_of(sc, tag), !seen.contains(&tag))).to_vec();
        all.sort_by(|a, b| a.0.cmp(&b.0));
        all
    };
    let is_right = |sc: &mut SolidCraft, seen: &[&String]| assert_eq!(tags(sc), expected(sc, seen));
    let refresh = |sc: &mut SolidCraft| drop(ok(sc.plugin("import-refresh", json!({}))));
    is_right(&mut sc, &[&s1]);
    assert_eq!(made(&mut sc, refresh), 0, "nothing is different");

    let moved = component(&mut sc, &k2)["occurrences"][0]["id"].clone();
    ok(sc.command("occurrence.move", json!({"occurrence": moved, "translate": [70, 0, 0]})));
    assert_eq!(made(&mut sc, refresh), 1);
    is_right(&mut sc, &[&s1]);

    // One edited and one deleted by hand.
    let listed = ok(sc.command("note.list", json!({})));
    let id = |text: &str| listed["notes"].as_array().unwrap().iter().find(|n| n["text"] == text).unwrap()["id"].clone();
    ok(sc.command("note.update", json!({"note": id(&k1), "text": "mine"})));
    ok(sc.command("note.delete", json!({"note": id(&k2)})));
    assert_eq!((made(&mut sc, refresh), made(&mut sc, refresh)), (1, 0));
    is_right(&mut sc, &[&s1]);

    // To a contactor and back to the button, each with its tags in the same step.
    assert_eq!(made(&mut sc, |sc| drop(ok(sc.plugin("goto", json!({"device": k1}))))), 1);
    is_right(&mut sc, &[&k1, &k2]);
    assert_eq!(made(&mut sc, |sc| drop(ok(sc.plugin("goto", json!({"device": s1}))))), 1);
    is_right(&mut sc, &[&s1]);

    // The row that says there are no rails is no device.
    assert_eq!(made(&mut sc, |sc| assert_eq!(ok(sc.plugin("goto", json!({"event": "select", "row": "none:"}))), json!({}))), 0);
    is_right(&mut sc, &[&s1]);

    // The button hidden by hand; then it is unassigned and assigned again.
    let button = component(&mut sc, &s1)["occurrences"][0]["id"].clone();
    ok(sc.command("browser.visibility", json!({"visible": false, "paths": [[button]]})));
    assert_eq!(made(&mut sc, refresh), 1);
    is_right(&mut sc, &[]);
    ok(sc.command("browser.visibility", json!({"visible": true, "paths": [[button]]})));
    ok(sc.plugin("goto", json!({"device": s1})));
    assert_eq!(made(&mut sc, |sc| drop(ok(sc.plugin("unassign", json!({}))))), 1);
    assert!(tags(&mut sc).iter().all(|(text, ..)| *text != s1));
    // The one button with nothing selected succeeds, says so and is no step to undo.
    ok(sc.plugin("goto", json!({"device": s1})));
    ok(sc.command("select.set", json!({"items": []})));
    let mut idle = Value::Null;
    assert_eq!(made(&mut sc, |sc| idle = ok(sc.plugin("assign-unassign", json!({})))), 0, "{idle}");
    assert!(idle["done"] == false && idle["reason"].as_str().unwrap().starts_with("nothing is selected in 3D"), "{idle}");
    assert_eq!(made(&mut sc, |sc| drop(ok(sc.plugin("auto-assign", json!({}))))), 1);
    is_right(&mut sc, &[&s1]);
    // The one button, pressed twice with no click between.
    ok(sc.plugin("goto", json!({"device": s1})));
    for n in [2, 3] {
        assert_eq!(made(&mut sc, |sc| drop(ok(sc.plugin("assign-unassign", json!({}))))), 1);
        assert_eq!(tags(&mut sc).len(), n);
    }
    is_right(&mut sc, &[&s1]);

    assert_eq!(made(&mut sc, |sc| drop(ok(sc.plugin("show-or-hide", json!({"tags": false}))))), 1);
    assert!(tags(&mut sc).is_empty());
    assert_eq!(made(&mut sc, refresh), 0);
    assert!(tags(&mut sc).is_empty(), "off, they stay away");
    ok(sc.command("edit.undo", json!({})));
    is_right(&mut sc, &[&s1]);
    assert_eq!(made(&mut sc, refresh), 0, "the tags that came back are known");

    let (_, usage) = ok(sc.measured("refresh", json!({})));
    println!("refresh of 3 devices with tags: {usage}");
    // The four buttons of the tab View: only the tags are in the design.
    let off = ok(sc.plugin("tags", json!({})));
    assert!(off["tags"] == false && off["said"].as_str().unwrap().starts_with("Tags off."), "{off}");
    assert!(tags(&mut sc).is_empty());
    for button in ["devices", "rails", "messages"] {
        let press = |sc: &mut SolidCraft| ok(sc.plugin(button, json!({})))[button].as_bool().unwrap();
        let mut both = Vec::new();
        assert_eq!(made(&mut sc, |sc| both = vec![press(sc), press(sc)]), 0);
        assert!(both[0] != both[1], "{button}: {both:?}");
    }
    let (_, usage) = ok(sc.measured("refresh", json!({})));
    println!("refresh of 3 devices without: {usage}");
}
