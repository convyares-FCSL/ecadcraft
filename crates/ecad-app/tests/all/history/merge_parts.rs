//! A merge on the demo project keeps what each branch set on a device's part and accessories and on a cable's part and
//! length, and asks where both set one field differently.

use crate::canvas::mouse::{doc, harness_with};
use crate::checks::ui::demo_file;
use ecad_model::{Cable, Device};
use egui_kittest::Harness;
use serde_json::{Value, json};

type H = Harness<'static, ecad_app::shell::app::App>;

/// The demo, opened from a folder of its own.
fn demo(tag: &str) -> (tempfile::TempDir, H) {
    let tmp = tempfile::Builder::new().prefix(&format!("ecad-merge-parts-{tag}-")).tempdir().unwrap();
    let path = demo_file(tmp.path());
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(3);
    (tmp, h)
}

fn run(h: &mut H, command: &str, params: Value) -> Value {
    let r = h.state_mut().cad.session.execute(command, &params).unwrap_or_else(|e| panic!("{command} {params}: {e}"));
    h.run_steps(1);
    r
}

/// `theirs` run on a new branch and `ours` on main, which is shown.
fn forked(h: &mut H, theirs: &[(&str, Value)], ours: &[(&str, Value)]) {
    run(h, "branch", json!({"name": "S"}));
    for (command, params) in theirs {
        run(h, command, params.clone());
    }
    run(h, "switchbranch", json!({"branch": "main"}));
    for (command, params) in ours {
        run(h, command, params.clone());
    }
}

/// What the merge asks: each conflict's id and words.
fn asked(h: &mut H) -> Vec<(String, Value)> {
    let r = run(h, "merge", json!({"from": "S", "preview": true}));
    r["conflicts"].as_array().unwrap().iter().map(|c| (c["id"].as_str().unwrap().to_string(), c.clone())).collect()
}

fn merged(h: &mut H, choices: Value) {
    let r = run(h, "merge", json!({"from": "S", "choices": choices}));
    assert_eq!(r["merged"], json!(true), "{r}");
}

fn device(h: &mut H, tag: &str) -> Device {
    doc(h).devices().values().find(|d| d.tag() == Some(tag)).cloned().unwrap()
}

fn cable(h: &mut H, tag: &str) -> Cable {
    doc(h).cables().values().find(|c| c.tag.shown().as_deref() == Some(tag)).cloned().unwrap()
}

#[test]
fn a_description_on_one_branch_and_a_supplier_on_the_other_are_both_kept() {
    let (_tmp, mut h) = demo("supplier");
    let before = device(&mut h, "-K01").main.unwrap();
    forked(
        &mut h,
        &[("partset", json!({"device": "-K01", "supplier": "Shop"}))],
        &[("setprop", json!({"device": "-K01", "key": "description", "value": "Pump on"}))],
    );
    assert_eq!(asked(&mut h), []);
    merged(&mut h, json!({}));
    let d = device(&mut h, "-K01");
    let part = d.main.clone().expect("the device keeps its part");
    assert_eq!(d.description.unwrap().as_str(), "Pump on");
    assert_eq!((part.supplier(), part.manufacturer_part_no()), (Some("Shop"), before.manufacturer_part_no()));
}

#[test]
fn a_cables_length_and_part_are_kept() {
    let (_tmp, mut h) = demo("cable");
    forked(
        &mut h,
        &[("cableedit", json!({"cable": "-W01", "set": {"length": "12.5"}}))],
        &[("cableedit", json!({"cable": "-W01", "set": {"manufacturer": "Generic", "manufacturer_part_no": "CAB-7"}}))],
    );
    assert_eq!(asked(&mut h), []);
    merged(&mut h, json!({}));
    let c = cable(&mut h, "-W01");
    assert_eq!(c.length.map(|l| l.to_string()).as_deref(), Some("12.5"));
    assert_eq!(c.part.unwrap().manufacturer_part_no(), Some("CAB-7"));
}

#[test]
fn accessories_merge_one_by_one() {
    let (_tmp, mut h) = demo("accessories");
    let add = |no: &str| ("partline", json!({"device": "-K01", "add": {"manufacturer": "Generic", "manufacturer_part_no": no}}));
    let had = device(&mut h, "-K01").accessories.len();
    for no in ["AUX-1", "AUX-2"] {
        run(&mut h, "partline", add(no).1);
    }
    let line = had + 1;
    forked(
        &mut h,
        &[("partline", json!({"device": "-K01", "line": line, "set": {"supplier": "Shop"}})), add("AUX-3")],
        &[("partline", json!({"device": "-K01", "line": line + 1, "remove": true})), add("AUX-4")],
    );
    assert_eq!(asked(&mut h), []);
    merged(&mut h, json!({}));
    let list = device(&mut h, "-K01").accessories;
    let mut said: Vec<_> = list.iter().skip(had).map(|a| (a.line.manufacturer_part_no().unwrap(), a.line.supplier())).collect();
    said.sort_unstable();
    assert_eq!(said, [("AUX-1", Some("Shop")), ("AUX-3", None), ("AUX-4", None)]);
}

#[test]
fn one_field_set_differently_on_both_is_asked() {
    let (_tmp, mut h) = demo("both");
    let set = |supplier: &str, length: &str| {
        [("partset", json!({"device": "-K01", "supplier": supplier})), ("cableedit", json!({"cable": "-W01", "set": {"length": length}}))]
    };
    forked(&mut h, &set("Theirs", "7"), &set("Ours", "5"));
    let asked = asked(&mut h);
    assert_eq!(asked.len(), 2, "{asked:?}");
    let of = |end: &str| asked.iter().find(|(id, _)| id.ends_with(end)).unwrap_or_else(|| panic!("{end}: {asked:?}")).0.clone();
    let (supplier, length) = (of("/main.supplier"), of("/length"));
    let words = json!(asked).to_string();
    assert!(["Ours", "Theirs", "5 m", "7 m"].iter().all(|w| words.contains(w)), "{words}");
    merged(&mut h, json!({supplier: "branch", length: "main"}));
    assert_eq!(device(&mut h, "-K01").main.unwrap().supplier(), Some("Theirs"));
    assert_eq!(cable(&mut h, "-W01").length.map(|l| l.to_string()).as_deref(), Some("5"));
}

#[test]
fn another_part_and_a_supplier_of_the_old_one_are_never_mixed() {
    let (_tmp, mut h) = demo("another");
    forked(
        &mut h,
        &[("partset", json!({"device": "-K01", "supplier": "Shop", "supplier_part_no": "OLD-1"}))],
        &[("partset", json!({"device": "-K01", "manufacturer_part_no": "CT-12A"}))],
    );
    let asked = asked(&mut h);
    let [(id, words)] = asked.as_slice() else { panic!("one question: {asked:?}") };
    assert!(id.ends_with("/main.line") && words.to_string().contains("CT-12A") && words.to_string().contains("OLD-1"), "{words}");
    merged(&mut h, json!({id: "main"}));
    let part = device(&mut h, "-K01").main.unwrap();
    assert_eq!((part.manufacturer_part_no(), part.supplier_part_no()), (Some("CT-12A"), None));
}

/// The one question a merge asks about `tag`: the values it names, main's side and the branch's.
fn asked_of(h: &mut H, tag: &str) -> (String, String, String) {
    let all = asked(h);
    let [(_, c)] = all.as_slice() else { panic!("one question: {all:#?}") };
    let word = |k: &str| c[k].as_str().unwrap_or_default().to_string();
    let (_, what) = c["text"].as_str().unwrap().split_once(&format!("{tag} \u{b7} ")).unwrap_or_else(|| panic!("names {tag}: {c}"));
    (what.to_string(), word("main"), word("branch"))
}

/// Both sides set one rating: the question names it, with the value of each side.
#[test]
fn a_question_about_a_rating_names_it_and_shows_both_values() {
    let (_tmp, mut h) = demo("rating");
    let set = |value: &str| ("setprop", json!({"device": "-Q11", "key": "rating.current_range", "value": value}));
    forked(&mut h, &[set("4–6.3 A")], &[set("6.3–10 A")]);
    let (what, main, branch) = asked_of(&mut h, "-Q11");
    assert_eq!((what.as_str(), main.as_str(), branch.as_str()), ("Current setting range", "6.3–10 A", "4–6.3 A"));
}

/// Each side set another rating of one device: one question, which names every value that is not alike.
#[test]
fn a_question_about_two_ratings_names_both_on_each_side() {
    let (_tmp, mut h) = demo("ratings");
    let set = |key: &str, value: &str| ("setprop", json!({"device": "-Q11", "key": key, "value": value}));
    forked(&mut h, &[set("rating.current_range", "4–6.3 A")], &[set("rating.trip_class", "20")]);
    let (what, main, branch) = asked_of(&mut h, "-Q11");
    assert_eq!(what, "Current setting range, Trip class");
    assert!(main.contains("Trip class class 20") && branch.contains("Current setting range 4–6.3 A"), "{main} | {branch}");
    assert_ne!(main, branch);
}
