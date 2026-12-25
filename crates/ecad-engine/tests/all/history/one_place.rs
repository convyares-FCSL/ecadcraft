//! Locations and functions two branches gave one code: a merge makes them one entry, or asks whose code stays.

use ecad_electrical::locations::designations::{self, Aspect};
use ecad_model::DeviceId;
use serde_json::{Value, json};

use super::branches_and_versions::{TempDir, raw, saved, verify};
use crate::common::{H, close_all, id};

fn add(h: &mut H, code: &str) {
    raw(h, "designationadd", json!({"aspect": "location", "code": code})).unwrap();
}

fn rename(h: &mut H, from: &str, to: &str) {
    raw(h, "designationedit", json!({"aspect": "location", "code": from, "to": to})).unwrap();
}

/// A coil at `x`, in location or function `at`.
fn coil(h: &mut H, x: i32, aspect: Aspect, at: &str) -> DeviceId {
    let d: DeviceId = id(&raw(h, "place", json!({"symbol": "coil", "at": [x, 0], "tag": format!("-K{x}")})).unwrap(), "device");
    raw(h, "setprop", json!({"device": d.hex(), "key": aspect.property(), "value": at})).unwrap();
    d
}

/// Every entry of `aspect` as it reads.
fn tree(h: &mut H, aspect: Aspect) -> Vec<String> {
    designations::entries(&h.doc(), aspect).into_iter().map(|e| e.designation).collect()
}

fn at(h: &mut H, d: DeviceId, aspect: Aspect) -> Option<String> {
    let doc = h.doc();
    designations::shown(&doc, aspect, designations::device_key(&doc.devices()[&d], aspect).as_deref())
}

/// `on_branch` done on a new branch S and `on_main` on main; main is shown.
fn forked(h: &mut H, on_branch: &mut dyn FnMut(&mut H), on_main: &mut dyn FnMut(&mut H)) {
    raw(h, "branch", json!({"name": "S"})).unwrap();
    on_branch(h);
    raw(h, "switchbranch", json!({"branch": "main"})).unwrap();
    on_main(h);
}

fn preview(h: &mut H) -> Value {
    raw(h, "merge", json!({"from": "S", "preview": true})).unwrap()
}

fn merged(h: &mut H, choices: Value) {
    let r = raw(h, "merge", json!({"from": "S", "choices": choices})).unwrap();
    assert_eq!(r["merged"], json!(true), "{r}");
    h.check();
}

/// The project closes and its file checks clean.
fn done(mut h: H, path: &str) {
    close_all(&mut h.s);
    drop(h);
    verify(path);
}

/// Both branches add `+CP1` (or `=F1`) with one under it and a device in each: one tree is left, and every device is in
/// it.
#[test]
fn a_code_both_branches_added_is_one_entry_after_the_merge() {
    let d = TempDir::new("one-place");
    for (n, (aspect, code, under)) in [(Aspect::Location, "+CP1", "+CP1+DOOR"), (Aspect::Function, "=F1", "=F1=A")].into_iter().enumerate() {
        let (mut h, path) = saved(&d, 60 + n as u64);
        let before = tree(&mut h, aspect).len();
        let (mut ours, mut theirs) = (Vec::new(), Vec::new());
        forked(&mut h, &mut |h| theirs.extend([coil(h, 700, aspect, &code.to_lowercase()), coil(h, 800, aspect, under)]), &mut |h| {
            ours.extend([coil(h, 900, aspect, code), coil(h, 1000, aspect, under)])
        });
        let pv = preview(&mut h);
        assert_eq!(pv["problem"], json!(null), "{pv}");
        assert!(pv["after"].as_str().unwrap().contains(&format!("{} is on both branches", code.to_lowercase())), "it says so: {pv}");
        merged(&mut h, json!({}));
        assert_eq!(tree(&mut h, aspect).len(), before + 2, "{:?}", tree(&mut h, aspect));
        for (x, place) in ours.into_iter().chain(theirs).zip([code, under, code, under]) {
            assert_eq!(at(&mut h, x, aspect).as_deref(), Some(place));
        }
        done(h, &path);
    }
}

/// Two entries that were there before the fork and got one code are two places: the merge asks whose code stays.
#[test]
fn two_entries_renamed_to_one_code_ask_whose_stays() {
    let d = TempDir::new("one-code");
    for (n, (choice, left)) in [("main", "+B"), ("branch", "+A")].into_iter().enumerate() {
        let (mut h, path) = saved(&d, 70 + n as u64);
        add(&mut h, "+A");
        add(&mut h, "+B");
        forked(&mut h, &mut |h| rename(h, "+B", "+CP1"), &mut |h| rename(h, "+A", "+CP1"));
        let pv = preview(&mut h);
        let asked = pv["conflicts"].as_array().unwrap();
        assert_eq!(asked.len(), 1, "{pv}");
        assert!(asked[0]["main"].as_str().unwrap().contains("+A") && asked[0]["branch"].as_str().unwrap().contains("+B"), "{pv}");
        let cid = asked[0]["id"].as_str().unwrap().to_string();
        merged(&mut h, json!({cid: choice}));
        let codes = tree(&mut h, Aspect::Location);
        let there = |c: &str| codes.iter().any(|x| x == c);
        assert!(there(left) && there("+CP1") && !(there("+A") && there("+B")), "{codes:?}");
        done(h, &path);
    }
}

/// One branch renames `+A` to `+CP1`, the other adds `+CP1`: they are one, whichever side added it.
#[test]
fn a_code_one_branch_added_and_the_other_renamed_to_is_one_entry() {
    let d = TempDir::new("one-renamed");
    for (n, main_renames) in [true, false].into_iter().enumerate() {
        let (mut h, path) = saved(&d, 80 + n as u64);
        let old = coil(&mut h, 700, Aspect::Location, "+A");
        let mut new = None;
        let mut renames = |h: &mut H| rename(h, "+A", "+CP1");
        let mut adds = |h: &mut H| new = Some(coil(h, 900, Aspect::Location, "+CP1"));
        if main_renames {
            forked(&mut h, &mut adds, &mut renames)
        } else {
            forked(&mut h, &mut renames, &mut adds)
        }
        merged(&mut h, json!({}));
        assert_eq!(tree(&mut h, Aspect::Location).iter().filter(|c| *c == "+CP1").count(), 1);
        for x in [old, new.unwrap()] {
            assert_eq!(at(&mut h, x, Aspect::Location).as_deref(), Some("+CP1"));
        }
        done(h, &path);
    }
}

/// Each branch gave its `+CP1` an enclosure, and a location has one: the merge says which place it is and what to do.
#[test]
fn an_enclosure_on_each_side_is_said_in_words() {
    let d = TempDir::new("one-enclosure");
    let (mut h, _path) = saved(&d, 90);
    let panel = |h: &mut H| {
        add(h, "+CP1");
        raw(h, "newpage", json!({"location": "+CP1"})).unwrap();
    };
    forked(&mut h, &mut |h| panel(h), &mut |h| panel(h));
    let pv = preview(&mut h);
    // Its layout page has a number and the pages an order, which are asked too.
    let answers: serde_json::Map<String, Value> =
        pv["conflicts"].as_array().unwrap().iter().map(|c| (c["id"].as_str().unwrap().into(), c["choices"][0].clone())).collect();
    let pv = raw(&mut h, "merge", json!({"from": "S", "preview": true, "choices": answers})).unwrap();
    let said = pv["problem"].as_str().unwrap_or_default();
    assert!(said.contains("+CP1") && said.contains("enclosure") && said.contains("delete one"), "{pv}");
}

/// An entry both branches added keeps what each says of it; two descriptions in one language are asked.
#[test]
fn an_entry_made_one_keeps_the_descriptions_of_both() {
    let d = TempDir::new("one-both-described");
    let (mut h, path) = saved(&d, 97);
    let new = |h: &mut H, language: &str, text: &str| {
        raw(h, "designationadd", json!({"aspect": "location", "code": "+Z9", "language": language, "description": text})).unwrap();
    };
    let also = |h: &mut H, text: &str| {
        raw(h, "designationedit", json!({"aspect": "location", "code": "+Z9", "language": "french", "description": text})).unwrap();
    };
    forked(
        &mut h,
        &mut |h| {
            new(h, "german", "Pumpe");
            also(h, "Pompe");
        },
        &mut |h| {
            new(h, "english", "Pump");
            also(h, "Pompes");
        },
    );
    let pv = preview(&mut h);
    let asked = pv["conflicts"].as_array().unwrap();
    assert_eq!(asked.len(), 1, "{pv}");
    let cid = asked[0]["id"].as_str().unwrap().to_string();
    merged(&mut h, json!({cid: "main"}));
    let v = raw(&mut h, "designations", json!({"aspect": "location", "under": "+Z9"})).unwrap();
    assert_eq!(v["locations"]["entries"][0]["descriptions"], json!({"english": "Pump", "german": "Pumpe", "french": "Pompes"}));
    done(h, &path);
}

/// A description in German on one branch and in French on the other are both kept; two in one language are asked.
#[test]
fn each_language_of_a_description_merges_on_its_own() {
    let d = TempDir::new("one-described");
    let (mut h, path) = saved(&d, 95);
    let describe = |h: &mut H, language: &str, text: &str| {
        raw(h, "designationedit", json!({"aspect": "location", "code": "+Z9", "language": language, "description": text})).unwrap();
    };
    add(&mut h, "+Z9");
    forked(
        &mut h,
        &mut |h| {
            describe(h, "french", "Pompe");
            describe(h, "english", "Pump");
        },
        &mut |h| {
            describe(h, "german", "Pumpe");
            describe(h, "english", "Pumps");
        },
    );
    let pv = preview(&mut h);
    let asked = pv["conflicts"].as_array().unwrap();
    assert_eq!(asked.len(), 1, "{pv}");
    let cid = asked[0]["id"].as_str().unwrap().to_string();
    assert!(cid.ends_with(".english"), "{cid}");
    merged(&mut h, json!({cid: "branch"}));
    let v = raw(&mut h, "designations", json!({"aspect": "location", "under": "+Z9"})).unwrap();
    assert_eq!(v["locations"]["entries"][0]["descriptions"], json!({"english": "Pump", "german": "Pumpe", "french": "Pompe"}));
    done(h, &path);
}
