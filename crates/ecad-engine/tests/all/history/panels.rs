//! What two branches did to one panel: an enclosure each for one location, a layout page each, one device placed on both,
//! and two devices put in one place. Each is a conflict that is settled in the merge.

use ecad_electrical::panel::{footprint_of, footprints, is_to_place};
use ecad_model::{DeviceId, Document, EnclosureId};
use serde_json::{Value, json};

use super::branches_and_versions::{TempDir, raw, saved, verify};
use crate::common::{H, close_all, id};

const HERE: &str = "+CP1";

/// A device of 45 x 90 at location `+CP1`.
fn device(h: &mut H, x: i32) -> DeviceId {
    let d: DeviceId = id(&raw(h, "place", json!({"symbol": "coil", "at": [x, 0], "tag": format!("-K{x}")})).unwrap(), "device");
    for (key, value) in [("location", HERE), ("size", "45x90x75")] {
        raw(h, "setprop", json!({"device": d.hex(), "key": key, "value": value})).unwrap();
    }
    d
}

/// Lists `+CP1` where it is not listed yet.
fn listed(h: &mut H) {
    if h.doc().project().locations.is_empty() {
        raw(h, "designationadd", json!({"aspect": "location", "code": HERE})).unwrap();
    }
}

/// `+CP1`'s enclosure of size `size`, with its layout page.
fn panel(h: &mut H, size: &str) {
    listed(h);
    raw(h, "newpage", json!({"location": HERE})).unwrap();
    raw(h, "enclosure", json!({"location": HERE, "size": size})).unwrap();
}

/// Puts `d` on the plate at `at`, or moves it there.
fn put(h: &mut H, d: DeviceId, at: [i32; 2]) {
    let page = overview(&h.doc());
    match self::at(h, d) {
        Some([x, y]) => raw(h, "panelmove", json!({"device": d.hex(), "by": [f64::from(at[0]) - x, f64::from(at[1]) - y]})),
        None => raw(h, "placefootprint", json!({"device": d.hex(), "page": page, "face": "plate", "at": at})),
    }
    .unwrap();
}

/// The panel layout page of `+CP1`.
fn overview(doc: &Document) -> String {
    ecad_electrical::panel::page_of(doc, enclosure(doc)).unwrap().hex()
}

/// The one enclosure of the project.
fn enclosure(doc: &Document) -> EnclosureId {
    let all: Vec<EnclosureId> = doc.enclosures().keys().copied().collect();
    assert_eq!(all.len(), 1, "one enclosure at {HERE}");
    all[0]
}

fn at(h: &mut H, d: DeviceId) -> Option<[f64; 2]> {
    footprint_of(&h.doc(), d).map(|f| [f.place.at.x.0, f.place.at.y.0])
}

/// `theirs` on a new branch S and `ours` on main; main is shown.
fn forked(h: &mut H, ours: &mut dyn FnMut(&mut H), theirs: &mut dyn FnMut(&mut H)) {
    raw(h, "branch", json!({"name": "S"})).unwrap();
    theirs(h);
    raw(h, "switchbranch", json!({"branch": "main"})).unwrap();
    ours(h);
}

fn preview(h: &mut H, choices: &Value) -> Value {
    raw(h, "merge", json!({"from": "S", "preview": true, "choices": choices})).unwrap()
}

/// The conflict whose id holds `what`.
fn asked(pv: &Value, what: &str) -> Value {
    let all = pv["conflicts"].as_array().unwrap();
    all.iter().find(|c| c["id"].as_str().unwrap().contains(what)).unwrap_or_else(|| panic!("{what} is asked: {pv}")).clone()
}

/// Merges with `side` for conflict `c`, and main for whatever else is asked (a page number, the page order).
fn settle(h: &mut H, c: &Value, side: &str) {
    let mut choices = json!({c["id"].as_str().unwrap(): side});
    for _ in 0..4 {
        let pv = preview(h, &choices);
        assert_eq!(pv["problem"], json!(null), "never a dead end: {pv}");
        for open in pv["unanswered"].as_array().unwrap() {
            let c = asked(&pv, open.as_str().unwrap());
            choices[open.as_str().unwrap()] = c["choices"][0].clone();
        }
    }
    let r = raw(h, "merge", json!({"from": "S", "choices": choices})).unwrap();
    assert_eq!(r["merged"], json!(true), "{r}");
    h.check();
}

fn done(mut h: H, path: &str) {
    close_all(&mut h.s);
    drop(h);
    verify(path);
}

fn says(c: &Value, words: &[&str]) {
    let all = format!("{} | {} | {}", c["text"], c["main"], c["branch"]);
    for w in words {
        assert!(all.contains(w), "it says {w}: {all}");
    }
}

/// Each branch gave `+CP1` an enclosure, whether the location was there before or each added it: the one kept stays with
/// its devices, and those of the other are to place again.
#[test]
fn an_enclosure_from_each_branch_asks_whose_stays() {
    let tmp = TempDir::new("panel-enclosures");
    for (n, (there_before, side)) in [(true, "main"), (true, "branch"), (false, "main"), (false, "branch")].into_iter().enumerate() {
        let (mut h, path) = saved(&tmp, 300 + n as u64);
        if there_before {
            listed(&mut h);
        }
        let (mut ours, mut theirs) = (None, None);
        forked(
            &mut h,
            &mut |h| {
                panel(h, "600x600x210");
                ours = Some(device(h, 700));
                put(h, ours.unwrap(), [100, 300]);
            },
            &mut |h| {
                panel(h, "800x800x300");
                theirs = Some(device(h, 900));
                put(h, theirs.unwrap(), [100, 300]);
            },
        );
        let c = asked(&preview(&mut h, &json!({})), "/enclosure");
        says(&c, &[HERE, "600 \u{d7} 600", "800 \u{d7} 800", "1 device"]);
        settle(&mut h, &c, side);
        let doc = h.doc();
        let (stays, goes, width) = if side == "main" { (ours, theirs, 600.0) } else { (theirs, ours, 800.0) };
        let e = enclosure(&doc);
        assert_eq!(doc.enclosures()[&e].size.width.0, width);
        assert_eq!(footprints(&doc, e).iter().map(|f| f.device).collect::<Vec<_>>(), [stays.unwrap()]);
        assert!(is_to_place(&doc, goes.unwrap()), "its device stays in the project, to place again");
        done(h, &path);
    }
}

/// The enclosure was there without a page, and each branch added its layout page.
#[test]
fn a_layout_page_from_each_branch_asks_whose_stays() {
    let tmp = TempDir::new("panel-pages");
    for (n, side) in ["main", "branch"].into_iter().enumerate() {
        let (mut h, path) = saved(&tmp, 310 + n as u64);
        listed(&mut h);
        raw(&mut h, "enclosure", json!({"location": HERE, "size": "600x600x210"})).unwrap();
        let (a, b) = (device(&mut h, 700), device(&mut h, 900));
        let each = |h: &mut H, d: DeviceId| {
            raw(h, "newpage", json!({"location": HERE})).unwrap();
            put(h, d, [100, 300]);
        };
        forked(&mut h, &mut |h| each(h, a), &mut |h| each(h, b));
        let c = asked(&preview(&mut h, &json!({})), "/layout");
        says(&c, &[HERE]);
        settle(&mut h, &c, side);
        let (stays, goes) = if side == "main" { (a, b) } else { (b, a) };
        assert!(at(&mut h, stays).is_some() && at(&mut h, goes).is_none());
        done(h, &path);
    }
}

/// One device placed on both branches is one footprint: where the places differ it is asked, where they do not it is not.
#[test]
fn a_device_placed_on_both_branches_asks_where_it_stands() {
    let tmp = TempDir::new("panel-one-device");
    for (n, (theirs, side)) in [([400, 300], "main"), ([400, 300], "branch"), ([100, 300], "")].into_iter().enumerate() {
        let (mut h, path) = saved(&tmp, 320 + n as u64);
        panel(&mut h, "600x600x210");
        let d = device(&mut h, 700);
        forked(&mut h, &mut |h| put(h, d, [100, 300]), &mut |h| put(h, d, theirs));
        let pv = preview(&mut h, &json!({}));
        if side.is_empty() {
            assert_eq!((pv["conflicts"].as_array().unwrap().len(), &pv["problem"]), (0, &json!(null)), "{pv}");
            raw(&mut h, "merge", json!({"from": "S"})).unwrap();
        } else {
            let c = asked(&pv, "/placement");
            says(&c, &["-K700", "100, 300", "400, 300"]);
            settle(&mut h, &c, side);
        }
        assert_eq!(at(&mut h, d), Some(if side == "branch" { [400.0, 300.0] } else { [100.0, 300.0] }));
        done(h, &path);
    }
}

/// Two devices put in one place: the one kept stays; the other goes back to where it was, or off the panel when it was on
/// none or its old place is taken.
#[test]
fn two_devices_put_in_one_place_ask_which_stays() {
    let tmp = TempDir::new("panel-one-spot");
    let spot = [100, 300];
    for (n, (side, taken)) in [("main", false), ("branch", false), ("main", true)].into_iter().enumerate() {
        let (mut h, path) = saved(&tmp, 330 + n as u64);
        panel(&mut h, "600x600x210");
        let (new, old, third, beside) = (device(&mut h, 700), device(&mut h, 900), device(&mut h, 1100), device(&mut h, 1300));
        put(&mut h, old, [400, 300]);
        forked(
            &mut h,
            &mut |h| {
                put(h, new, spot);
                // Somebody took the place the other device had.
                if taken {
                    put(h, old, [400, 450]);
                    put(h, third, [400, 300]);
                }
            },
            &mut |h| {
                put(h, beside, [145, 300]);
                put(h, old, [110, 300]);
            },
        );
        let pv = preview(&mut h, &json!({}));
        if taken {
            // Both moved the old one: where it stands is asked first.
            let c = asked(&pv, "/placement");
            let mut choices = json!({c["id"].as_str().unwrap(): "branch"});
            let c = asked(&preview(&mut h, &choices), "rule/place/");
            choices[c["id"].as_str().unwrap()] = json!(side);
            let r = raw(&mut h, "merge", json!({"from": "S", "choices": choices})).unwrap();
            assert_eq!(r["merged"], json!(true), "{r}");
            assert_eq!(at(&mut h, third), Some([400.0, 300.0]));
            assert_eq!(at(&mut h, old), None, "its old place is taken");
            assert!(is_to_place(&h.doc(), old));
            done(h, &path);
            continue;
        }
        let c = asked(&pv, "rule/place/");
        assert_eq!(pv["conflicts"].as_array().unwrap().len(), 1, "one question: {pv}");
        says(&c, &[HERE, "plate", "-K700", "-K900", "goes back"]);
        settle(&mut h, &c, side);
        if side == "main" {
            assert_eq!((at(&mut h, new), at(&mut h, old)), (Some([100.0, 300.0]), Some([400.0, 300.0])));
        } else {
            assert_eq!((at(&mut h, new), at(&mut h, old)), (None, Some([110.0, 300.0])));
        }
        done(h, &path);
    }
}

/// Devices side by side, and two that one branch alone put in one place, are not the merge's question.
#[test]
fn only_what_the_two_branches_put_in_one_place_is_asked() {
    let tmp = TempDir::new("panel-no-question");
    let (mut h, path) = saved(&tmp, 340);
    panel(&mut h, "600x600x210");
    let d: Vec<DeviceId> = (7..11).map(|x| device(&mut h, 100 * x)).collect();
    forked(&mut h, &mut |h| put(h, d[0], [100, 300]), &mut |h| {
        put(h, d[1], [145, 300]);
        put(h, d[2], [400, 300]);
        put(h, d[3], [410, 300]);
    });
    let pv = preview(&mut h, &json!({}));
    assert!(pv["conflicts"].as_array().unwrap().is_empty(), "{pv}");
    raw(&mut h, "merge", json!({"from": "S"})).unwrap();
    assert!(d.iter().all(|d| footprint_of(&h.doc(), *d).is_some()));
    done(h, &path);
}
