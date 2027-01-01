//! Potentials by id: wires and lines name a row of the potentials table by its id, so two branches that each add the same new
//! potential merge to one row, and a potential renamed and then created again under its old name is two rows. (Renaming
//! changes no wire: `potentials_contracts`.)

use ecad_mcp::{EcadMcp, Options};
use ecad_model::{Document, PotentialId, RouteId};
use serde_json::json;

use crate::mcp_contracts::{Client, TempDir};

/// A saved file project with two lines (free ends: each keeps the potential given to it); their ids.
fn project(dir: &TempDir, name: &str) -> (Client, RouteId, RouteId) {
    let path = dir.file(name);
    let mut c = Client::new(EcadMcp::create(&path, Options { write: true, ..Options::default() }).unwrap());
    let a = c.exec("wire", json!({"points": [[0, 40], [60, 40]]}))["route"].as_str().and_then(RouteId::parse).unwrap();
    let b = c.exec("wire", json!({"points": [[0, 80], [60, 80]]}))["route"].as_str().and_then(RouteId::parse).unwrap();
    c.ok("save", json!({}));
    (c, a, b)
}

fn rows_named(doc: &Document, name: &str) -> Vec<PotentialId> {
    doc.settings().wiring.potentials.iter().filter(|p| p.name.as_str() == name).map(|p| p.id).collect()
}

/// The branch gives one line the new potential 48V, main gives the other line 48V too: the merge keeps one 48V row,
/// and both lines carry it.
#[test]
fn two_branches_adding_the_same_new_potential_merge_to_one_row() {
    let dir = TempDir::new("potential-ids-merge");
    let (mut c, a, b) = project(&dir, "merge.ecadproj");
    c.exec("branch", json!({"name": "Option P"}));
    c.exec("potential", json!({"line": a.hex(), "value": "48V"}));
    c.exec("switchbranch", json!({"branch": "main"}));
    c.exec("potential", json!({"line": b.hex(), "value": "48V"}));
    let r = c.exec("merge", json!({"from": "Option P"}));
    assert_eq!(r["merged"], json!(true), "{r}");
    let doc = c.doc();
    let rows = rows_named(&doc, "48V");
    assert_eq!(rows.len(), 1, "one 48V row: {rows:?}");
    assert_eq!(doc.routes()[&a].potential, Some(rows[0]), "the branch's line");
    assert_eq!(doc.routes()[&b].potential, Some(rows[0]), "main's line");
}

/// 48V renamed to 48VDC keeps its id; 48V typed again afterwards is a new row with an id of its own, so the two never
/// meet.
#[test]
fn a_renamed_potentials_old_name_typed_again_is_a_new_row() {
    let dir = TempDir::new("potential-ids-reuse");
    let (mut c, a, b) = project(&dir, "reuse.ecadproj");
    c.exec("potential", json!({"line": a.hex(), "value": "48V"}));
    let first = c.doc().routes()[&a].potential.expect("48V on the first line");
    c.exec("renamepotential", json!({"from": "48V", "to": "48VDC"}));
    c.exec("potential", json!({"line": b.hex(), "value": "48V"}));
    let doc = c.doc();
    let second = doc.routes()[&b].potential.expect("48V on the second line");
    assert_ne!(first, second, "a fresh id for the new row");
    assert_eq!(doc.settings().wiring.potential_name(first), "48VDC");
    assert_eq!(doc.settings().wiring.potential_name(second), "48V");
    assert_eq!(rows_named(&doc, "48V"), vec![second]);
}
