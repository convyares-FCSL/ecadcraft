//! Required fields on the demo (docs/user/checks.md, "Required fields"): a field the project requires and an
//! object leaves blank is one `required-blank` count row, worded with the field's display name; a field not
//! required lists nothing, though blanks stay valid; the kept rows follow each rule change as a fresh build
//! does; `applyfielddefaults` takes the company's values again.

use ecad_electrical::checks::{Check, Kind};
use serde_json::{Value, json};

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

fn run(h: &mut H, id: &str, p: Value) -> Value {
    let r = h.state_mut().cad.run(id, p).unwrap_or_else(|e| panic!("{id}: {e}"));
    h.run_steps(2);
    r
}

/// The required-blank rows' words, kept (the report models updated commit by commit) and from scratch.
fn rows(h: &mut H) -> (Vec<String>, Vec<String>) {
    let p = h.state().project().cloned().unwrap();
    let kept = p
        .configure(&mut h.state_mut().cad.session, |p| {
            p.reports();
            p.kept_reports().map(|o| o.required_checks()).unwrap_or_default()
        })
        .unwrap();
    let fresh: Vec<Check> = ecad_engine::checks::all(&doc(h), 0.01).into_iter().filter(|c| c.kind == Kind::RequiredBlank).collect();
    let words = |v: Vec<Check>| -> Vec<String> {
        let mut w: Vec<String> = v.iter().map(Check::which).collect();
        w.sort();
        w
    };
    (words(kept), words(fresh))
}

#[test]
fn a_required_field_left_blank_is_one_row_named_as_the_project_shows_it() {
    let (mut h, _, _) = demo("required-fields");
    let (kept, fresh) = rows(&mut h);
    assert_eq!(kept, fresh);
    // Built in, a supplier part number is not required: nothing about it is listed.
    assert!(!kept.iter().any(|w| w.contains("Supplier part number")), "{kept:?}");

    // Required and renamed in the project: one row, in the project's word.
    let r = run(&mut h, "fieldrule", json!({"field": "part.order_code", "required": "yes", "name": "Article No"}));
    assert_eq!((r["required"].clone(), r["required_from"].clone(), r["shown_as"].clone()), (json!(true), json!("project"), json!("Article No")));
    let (kept, fresh) = rows(&mut h);
    assert_eq!(kept, fresh);
    let row: Vec<&String> = kept.iter().filter(|w| w.ends_with("no Article No")).collect();
    assert_eq!(row.len(), 1, "{kept:?}");

    // Typing the field on one part line lowers the count by one.
    let n = |w: &str| w.split_whitespace().next().and_then(|n| n.parse::<usize>().ok()).unwrap_or(1);
    let before = n(row[0]);
    run(&mut h, "partset", json!({"device": "-K01", "bought_from": {"company": "Example Supplies", "part_number": "ES-1"}}));
    let (kept, fresh) = rows(&mut h);
    assert_eq!(kept, fresh);
    let after = kept.iter().find(|w| w.ends_with("no Article No")).map_or(0, |w| n(w));
    assert_eq!(after + 1, before, "{kept:?}");

    // The company's values again: the project's rule is gone, and so is the row.
    let r = run(&mut h, "applyfielddefaults", json!({}));
    assert_eq!(r["cleared"], json!(["part.order_code"]));
    let (kept, fresh) = rows(&mut h);
    assert_eq!(kept, fresh);
    assert!(!kept.iter().any(|w| w.contains("Article No")), "{kept:?}");
}

#[test]
fn a_field_rule_is_refused_in_plain_words() {
    let (mut h, _, _) = demo("required-refusals");
    for (p, says) in [
        (json!({"field": "part.colour", "required": "yes"}), "No field"),
        (json!({"field": "part.supplier", "name": "x".repeat(41)}), "1 to 40"),
        (json!({"field": "part.supplier", "required": "maybe"}), "yes, no or inherit"),
        (json!({"field": "part.supplier", "level": "standard", "required": "yes"}), "no standard"),
        (json!({"field": "part.supplier"}), "Give"),
    ] {
        let e = h.state_mut().cad.run("fieldrule", p.clone()).expect_err(&p.to_string()).to_string();
        assert!(e.contains(says), "{p}: {e}");
    }
}
