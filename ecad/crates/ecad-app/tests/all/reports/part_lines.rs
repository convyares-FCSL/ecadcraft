//! A device's part lines through the typed commands, on the demo (docs/user/reports.md, "The BOM" and "Part lines"):
//! `partset` edits the one main part, so a second call changes that line and adds none; its answer names `partline`,
//! which adds the device's further lines (accessories).

use serde_json::{Value, json};

use crate::pages::project_panel::doc;
use crate::shell::on_the_demo::{H, demo};

fn run(h: &mut H, id: &str, p: Value) -> Value {
    let r = h.state_mut().cad.run(id, p).unwrap_or_else(|e| panic!("{id}: {e}"));
    h.run_steps(2);
    r
}

#[test]
fn partset_edits_the_main_part_and_points_to_partline_for_more_lines() {
    let (_tmp, mut h, _) = demo("part-lines");
    let first = run(&mut h, "partset", json!({"device": "-K01", "made_by": {"company": "Generic", "part_number": "CT-9A"}}));
    let second = run(&mut h, "partset", json!({"device": "-K01", "bought_from": {"company": "Example Supplies", "part_number": "ES-1"}}));
    let k = doc(&mut h).components_tagged("-K01")[0];
    let d = doc(&mut h).devices().get(&k).cloned().unwrap();
    // The second call edited the same line: both halves are on the main part, no accessory was added.
    let main = d.main.as_deref().expect("a main part");
    assert!(main.made_by.is_some() && main.bought_from.is_some(), "{main:?}");
    assert!(d.accessories.is_empty());
    // Each answer says how to add another line.
    for r in [&first, &second] {
        assert!(r["message"].as_str().is_some_and(|m| m.contains("partline")), "{r}");
    }
    // The command it names adds the line.
    run(&mut h, "partline", json!({"device": k.hex(), "add": {"part_number": "AB-1NO", "maker": "Generic", "description": "Aux block 1NO"}}));
    let d = doc(&mut h).devices().get(&k).cloned().unwrap();
    assert_eq!(d.accessories.len(), 1);
    assert!(d.main.is_some(), "the main part is kept");
}

/// A part line repeating the main part (or another line) is a mistake as often as a wish: Checks says to give one
/// line quantity 2, above a note.
#[test]
fn the_same_part_twice_on_one_device_is_a_check_until_it_is_one_line() {
    let (_tmp, mut h, _) = demo("part-twice");
    let rows = |h: &mut H| -> Vec<Value> {
        let v = run(h, "checks", json!({}));
        v["checks"].as_array().unwrap().iter().filter(|c| c["kind"] == "part-twice").cloned().collect()
    };
    let k = doc(&mut h).components_tagged("-K01")[0];
    run(&mut h, "partset", json!({"device": "-K01", "made_by": {"company": "Generic", "part_number": "CT-9A"}}));
    let before = rows(&mut h).len();
    run(&mut h, "partline", json!({"device": k.hex(), "add": {"part_number": "ct-9a", "maker": "generic"}}));
    let now = rows(&mut h);
    assert_eq!(now.len(), before + 1);
    let row = now.iter().find(|c| c["which"].as_str().unwrap().starts_with("-K01")).expect("a row on -K01");
    assert_eq!(row["severity"], "warning", "above a note");
    let said = row["which"].as_str().unwrap();
    assert!(said.contains("CT-9A") && said.contains("quantity 2"), "{said}");
    run(&mut h, "u", json!({}));
    assert_eq!(rows(&mut h).len(), before, "one line, no row");
    run(&mut h, "partline", json!({"device": k.hex(), "add": {"part_number": "CT-9B", "maker": "Generic", "qty": 2}}));
    assert_eq!(rows(&mut h).len(), before, "quantity 2 on one line, no row");
}
