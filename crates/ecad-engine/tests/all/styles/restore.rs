//! `restoredefaults` (docs/user/projects.md, "Project info and project settings"): the project's own values taken off many
//! defaults and settings in one step, what a person typed as content left alone.

use crate::common::H;
use ecad_model::Word;
use ecad_model::registry::{Scope, Source, resolve};
use serde_json::{Value, json};

const SEED: u64 = 43;

/// Every setting the command knows.
fn all() -> Value {
    json!(ecad_electrical::styles::commands::restore::OwnSetting::ALL.iter().map(|s| s.word()).collect::<Vec<_>>())
}

fn what(v: &Value) -> Vec<(String, String, String)> {
    let text = |r: &Value, k: &str| r[k].as_str().unwrap_or_default().to_string();
    v["restored"].as_array().unwrap().iter().map(|r| (text(r, "what"), text(r, "was"), text(r, "now"))).collect()
}

fn row(what: &str, was: &str, now: &str) -> (String, String, String) {
    (what.into(), was.into(), now.into())
}

#[test]
fn many_values_go_in_one_step_and_the_reply_says_each() {
    let mut h = H::new(SEED);
    h.run("place", json!({"symbol": "coil", "at": [100, 100]})).unwrap();
    let clean = h.doc();
    for (id, params) in [
        ("setdefault", json!({"key": "text.run.gap", "value": "20"})),
        ("setdefault", json!({"key": "tags.padding", "value": "3"})),
        ("projectprops", json!({"customer": "Northern Pumps", "sheet": "A4", "tag_prefixes": {"coil": "Q", "cable": "WC"}, "provisional": true})),
        ("textstyle", json!({"kind": "tag", "height": 4})),
        ("textstyle", json!({"kind": "wire_label", "height": 3})),
        ("checkrule", json!({"check": "unnumbered", "on": "no"})),
        ("fieldrule", json!({"field": "part.supplier_part_no", "required": "yes", "name": "Order code"})),
    ] {
        h.run(id, params.clone()).unwrap_or_else(|e| panic!("{id} {params}: {e}"));
    }
    let set = h.doc();
    let head = h.head();
    let v = h.run("restoredefaults", json!({"keys": ["text.run.gap", "tags.padding", "text.tag.show"], "settings": all()})).unwrap();
    assert_eq!((v["changed"].clone(), h.head()), (json!(true), head + 1));
    let said = what(&v);
    for expected in [
        row("tags.padding", "3", "2"),
        row("tag_letters.coil", "-Q", "-K"),
        row("tag_letters.cable", "-WC", "-W"),
        row("provisional_tags", "yes", "no"),
        row("text_kinds.tag.height", "4", "2.5"),
        row("required_fields.part.supplier_part_no", "yes", "no"),
    ] {
        assert!(said.contains(&expected), "{expected:?} in {said:?}");
    }
    assert!(said.iter().any(|(w, was, _)| w == "sheet" && was.contains("A4")), "{said:?}");
    assert!(said.iter().any(|(w, ..)| w == "checks.unnumbered"), "{said:?}");
    assert!(!said.iter().any(|(w, ..)| w == "text.tag.show"), "it was the standard's: {said:?}");
    let doc = h.doc();
    let gap = ecad_drawing_style::REGISTRY.find("text.run.gap").unwrap();
    assert_eq!(resolve(&doc, gap, Scope::project()).from, Source::Builtin);
    assert_eq!((doc.settings().sheet(), doc.settings().tag_padding()), (clean.settings().sheet(), clean.settings().tag_padding()));
    assert!(doc.settings().checks.is_empty());
    // What was typed as content stays.
    assert_eq!(ecad_electrical::pages::frames::project_text(&doc, "customer"), ecad_electrical::pages::frames::project_text(&set, "customer"));
    let rules: Vec<_> = doc.settings().fields.values().map(|r| (r.name.clone().map(|n| n.to_string()), r.required)).collect();
    assert_eq!(rules, [(Some("Order code".to_string()), None)]);
    // Again, nothing is recorded; one undo brings all back.
    let again = h.run("restoredefaults", json!({"keys": ["text.run.gap"], "settings": all()})).unwrap();
    assert_eq!((again["changed"].clone(), h.head()), (json!(false), head + 1));
    h.cmdline("u");
    assert_eq!(h.doc().settings(), set.settings());
    h.check();
}

/// The tags are written in the style the project then has.
#[test]
fn the_tags_follow_their_style() {
    let mut h = H::new(SEED);
    h.run("place", json!({"symbol": "coil", "at": [100, 100]})).unwrap();
    let tags = |h: &mut H| h.doc().devices().values().filter_map(|d| d.tag().map(|t| t.to_string())).collect::<Vec<_>>();
    let before = tags(&mut h);
    h.run("projectprops", json!({"tag_dash": false})).unwrap();
    assert_ne!(tags(&mut h), before);
    h.run("restoredefaults", json!({"keys": ["tags.dash", "tags.case"]})).unwrap();
    assert_eq!(tags(&mut h), before);
    assert!(!h.doc().display().contains_key("tags.dash"));
    h.check();
}

/// A revision scheme that is fixed stays, and the rest is restored.
#[test]
fn an_issued_revision_scheme_stays() {
    let mut h = H::new(SEED);
    let letters = json!({"rev_scheme": {"stages": [{"kind": "letters"}]}});
    h.run("projectprops", letters.clone()).unwrap();
    let scheme = h.doc().project().rev_scheme.clone();
    assert_ne!(scheme, ecad_model::RevScheme::default());
    let v = h.run("restoredefaults", json!({"settings": ["revision_scheme"]})).unwrap();
    assert_eq!((what(&v).len(), h.doc().project().rev_scheme.clone()), (1, ecad_model::RevScheme::default()));
    h.run("projectprops", letters).unwrap();
    h.run("projectprops", json!({"tag_padding": 3})).unwrap();
    h.run("revision", json!({"description": "First issue", "drawn": "CVA"})).unwrap();
    h.run("issuerevision", json!({"date": "2026-11-01"})).unwrap();
    let v = h.run("restoredefaults", json!({"keys": ["tags.padding"], "settings": ["revision_scheme"]})).unwrap();
    assert_eq!(what(&v), [row("tags.padding", "3", "2")]);
    assert_eq!(h.doc().project().rev_scheme, scheme);
}

#[test]
fn a_wrong_key_or_level_records_nothing() {
    let mut h = H::new(SEED);
    let head = h.head();
    assert!(h.run("restoredefaults", json!({"keys": ["text.nope"]})).unwrap_err().contains("No default"));
    assert!(h.run("restoredefaults", json!({"settings": ["customer"]})).is_err());
    assert_eq!(h.head(), head);
}
