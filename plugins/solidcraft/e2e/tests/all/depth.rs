//! **The depth view with outlines from 3D**, for real: a cabinet with a contactor and a breaker on a rail, a pushbutton through the door and a relay on its
//! inside goes to SolidCraft, where each gets a part with steps in it, and comes back. Checked by relations:
//! - each device is drawn from the left with the steps its part has, and from the right with the same mirrored;
//! - the pushbutton is drawn with what is before the door and what is behind it;
//! - the drawn outlines are as far apart as the caption says from the sizes;
//! - an update that brings only outlines asks nothing and says so in one line, and the same again brings nothing.
//!
//! It skips, saying why, when a program is not there, and writes only in the one folder. With `ECAD_DEPTH_PICTURE` it also asks ECAD for a picture of the page
//! and writes the reply there.

use ecad_solidcraft_e2e::{Mcp, SolidCraft};
use serde_json::{Value, json};

use crate::common::{draw_cabinet, exec, import_and_assign, place_device};
use crate::export::{component, corners, ok};
use crate::trip::{Trip, shift, update};

const SCALE: f64 = 5.0;

/// Cut the box from `lo` to `hi` off the body `tag` of the component of that name.
fn cut(sc: &mut SolidCraft, tag: &str, lo: [f64; 3], hi: [f64; 3]) {
    let part = component(sc, tag)["id"].clone();
    ok(sc.command("component.activate", json!({"component": part})));
    let [w, d, h] = [0, 1, 2].map(|k| hi[k] - lo[k]);
    ok(sc.command("solid.box", json!({"operation": "cut", "targets": [tag], "corner": lo, "length": w, "width": d, "height": h})));
    ok(sc.command("component.activate", json!({"component": 0})));
}

/// Take `depth` off the front (or, on the inside of the door, off what faces the plate) of the part `tag`, from `below` its foot up to `above`.
fn step(sc: &mut SolidCraft, tag: &str, (below, above): (f64, f64), depth: f64, towards_door: bool) {
    let [lo, hi] = corners(sc, tag);
    let y = if towards_door { [lo[1], lo[1] + depth] } else { [hi[1] - depth, hi[1]] };
    cut(sc, tag, [lo[0], y[0], lo[2] + below], [hi[0], y[1], lo[2] + above]);
}

type Corner = [f64; 2];

/// The corners of a line of the drawing, however deep the reply has them.
fn corners_of(v: &Value) -> Option<Vec<Corner>> {
    match v {
        Value::Object(of) => match of.get("vertices").and_then(Value::as_array) {
            Some(list) => list.iter().map(|v| if v["p"].is_null() { v } else { &v["p"] }).map(point).collect(),
            None => of.values().find_map(corners_of),
        },
        Value::Array(of) => of.iter().find_map(corners_of),
        _ => None,
    }
}

fn point(p: &Value) -> Option<Corner> {
    let of = |k: usize, name: &str| p[k].as_f64().or(p[name].as_f64());
    Some([of(0, "x")?, of(1, "y")?])
}

/// Where on the page each drawn line stands whose corners are those of `want`, which are in millimetres of the cabinet: its lower left corner, from left to
/// right. A silhouette has 1024 rows, so its steps are right to a tenth of a millimetre.
fn found(ecad: &mut Mcp, want: &[Corner]) -> Vec<Corner> {
    let all = ok(ecad.tool("query_entities", json!({"limit": 100_000})));
    let near = |a: &Corner, b: &Corner| (0..2).all(|k| (a[k] - b[k]).abs() < 0.15);
    let mut at: Vec<Corner> = Vec::new();
    for line in all["entities"].as_array().unwrap().iter().filter_map(corners_of) {
        let lo = [0, 1].map(|k| line.iter().map(|p| p[k]).fold(f64::INFINITY, f64::min));
        let own: Vec<Corner> = line.iter().map(|p| [0, 1].map(|k| (p[k] - lo[k]) * SCALE)).collect();
        if want.iter().all(|w| own.iter().any(|p| near(p, w))) && own.iter().all(|p| want.iter().any(|w| near(p, w))) {
            at.push(lo);
        }
    }
    at.sort_by(|a, b| a[0].total_cmp(&b[0]));
    at.dedup_by(|a, b| near(a, b));
    at
}

fn mirrored(of: &[Corner]) -> Vec<Corner> {
    let wide = of.iter().map(|p| p[0]).fold(0.0, f64::max);
    of.iter().map(|[x, y]| [wide - x, *y]).collect()
}

/// The contactor from the left, the door to the right: 75 deep, 55 at its foot and 45 at its head.
const CONTACTOR: [Corner; 8] = [[0.0, 0.0], [55.0, 0.0], [55.0, 25.0], [75.0, 25.0], [75.0, 60.0], [45.0, 60.0], [45.0, 90.0], [0.0, 90.0]];
/// The pushbutton: a block 25 deep, a stem of 20 through to the door, and a cap 12 before it.
const BUTTON: [Corner; 12] = [
    [0.0, 0.0],
    [25.0, 0.0],
    [25.0, 12.0],
    [45.0, 12.0],
    [45.0, 5.0],
    [57.0, 5.0],
    [57.0, 35.0],
    [45.0, 35.0],
    [45.0, 28.0],
    [25.0, 28.0],
    [25.0, 40.0],
    [0.0, 40.0],
];
/// The relay on the inside of the door, 10 less deep at its foot, on the side of the plate.
const RELAY: [Corner; 6] = [[10.0, 0.0], [30.0, 0.0], [30.0, 60.0], [0.0, 60.0], [0.0, 20.0], [10.0, 20.0]];

#[test]
#[ignore = "slow: builds the plugin and drives ecad-mcp and solidcraft-cli (about a minute); run with --ignored"]
fn a_device_on_the_plate_and_one_through_the_door_come_back_with_their_outlines() {
    let Some(trip) = Trip::new("depth") else { return };
    let mut ecad = trip.ecad();
    let devices = [("45x90x75", "rail"), ("18x90x70", "rail"), ("40x40x12", "door"), ("40x60x30", "plate")];
    let of: Vec<String> =
        devices.iter().enumerate().map(|(i, (size, on))| place_device(&mut ecad, [100.0 + 30.0 * i as f64, 100.0], Some(size), on)).collect();
    exec(&mut ecad, "setprop", json!({"device": of[2], "key": "behind", "value": "45"}));
    let page = exec(&mut ecad, "newpage", json!({"location": "+CP1"}))["page"].clone();
    exec(&mut ecad, "rail", json!({"location": "+CP1", "from": [40, 600], "length": 450}));
    // The pushbutton stands before the contactor.
    for (k, face, at) in [(0, "plate", [80, 600]), (1, "plate", [140, 600]), (2, "door-outside", [115, 635]), (3, "door-inside", [400, 300])] {
        exec(&mut ecad, "placefootprint", json!({"device": of[k], "page": page, "face": face, "at": at}));
    }
    let (file, first) = trip.export(&mut ecad);
    let tag = |k: usize| -> String {
        let all = first["devices"].as_array().unwrap();
        all.iter().find(|d| d["id"] == json!(format!("cmp-{}", of[k]))).unwrap()["tag"].as_str().unwrap().into()
    };

    let mut sc = trip.solidcraft();
    draw_cabinet(&mut sc, &first);
    step(&mut sc, &tag(0), (0.0, 25.0), 20.0, true);
    step(&mut sc, &tag(0), (60.0, 90.0), 30.0, true);
    step(&mut sc, &tag(3), (0.0, 20.0), 10.0, false);
    let [lo, hi] = corners(&mut sc, &tag(2));
    for (from, to, below, above) in [(0.0, 12.0, 5.0, 35.0), (12.0, 32.0, 12.0, 28.0)] {
        for z in [[0.0, below], [above, 40.0]] {
            cut(&mut sc, &tag(2), [lo[0], lo[1] + from, lo[2] + z[0]], [hi[0], lo[1] + to, lo[2] + z[1]]);
        }
    }
    import_and_assign(&mut sc, &file);
    let sent = ok(sc.plugin("export", json!({})));
    assert_eq!((&sent["left_out"], &sent["outlines_drawn_now"]), (&json!([]), &json!(3)), "the breaker is a plain box: {sent}");
    update(&mut ecad, |_| "in3d");

    exec(&mut ecad, "pageprops", json!({"page": page, "views": ["depth-left", "plate", "depth-right"], "scale": "1:5"}));
    let at: Vec<Vec<Corner>> = [&CONTACTOR[..], &BUTTON, &RELAY].iter().map(|o| found(&mut ecad, o)).collect();
    let back: Vec<Vec<Corner>> = [&CONTACTOR[..], &BUTTON, &RELAY].iter().map(|o| found(&mut ecad, &mirrored(o))).collect();
    let counts = |all: &[Vec<Corner>]| all.iter().map(Vec::len).collect::<Vec<_>>();
    assert_eq!((counts(&at), counts(&back)), (vec![1; 3], vec![1; 3]), "each once from the left, and once mirrored: {at:?} {back:?}");
    assert!((0..3).all(|k| at[k][0][0] < back[k][0][0]), "the view from the left is the first on the page");
    // From the front of the contactor to the back of the pushbutton, which are 246 apart less 82.5 and 45.
    let gap = (at[1][0][0] - at[0][0][0]) * SCALE - 75.0;
    assert!((gap - 118.5).abs() < 0.01, "{gap}");
    let caption = ok(ecad.tool("find_text", json!({"contains": "Smallest gap 118.5"})));
    assert_eq!(caption["count"], 2, "{caption}");
    if let Some(picture) = std::env::var_os("ECAD_DEPTH_PICTURE") {
        let reply = ok(ecad.request("tools/call", json!({"name": "render", "arguments": {"width": 6400, "height": 4524, "background": "white"}})));
        std::fs::write(picture, reply.to_string()).unwrap();
    }

    // The stem is behind the door, so from the front the pushbutton looks as before when it gets thinner.
    cut(&mut sc, &tag(2), [lo[0], lo[1] + 12.0, lo[2] + 12.0], [hi[0], lo[1] + 32.0, lo[2] + 15.0]);
    let sent = ok(sc.plugin("export", json!({})));
    assert_eq!(sent["outlines_drawn_now"], json!(1), "{sent}");
    let (asked, done) = update(&mut ecad, |_| "ecad");
    assert_eq!(asked, Vec::<Value>::new());
    assert!(done["message"].as_str().unwrap().contains(&format!("{}: new outline from the side", tag(2))), "{done}");
    assert_eq!(found(&mut ecad, &BUTTON), Vec::<Corner>::new());
    ok(sc.plugin("export", json!({})));
    assert_eq!(update(&mut ecad, |_| "ecad").1["changed"], json!(false));

    // A device that was moved has its outline still.
    shift(&mut sc, &tag(0), [40.0, 0.0, 0.0]);
    let sent = ok(sc.plugin("export", json!({})));
    assert_eq!((&sent["views_drawn_now"], &sent["outlines_drawn_now"]), (&json!(0), &json!(0)), "{sent}");
    update(&mut ecad, |_| "in3d");
    assert_eq!(found(&mut ecad, &CONTACTOR).len(), 1);
}
