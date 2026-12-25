//! The commands of the location and function trees: what a designation finds, and what adding, renaming, moving, merging
//! and removing do to the entries and to everything that stores one.

use ecad_electrical::locations::designations::{self, Aspect};
use ecad_model::{DeviceId, Op};
use serde_json::{Value, json};

use crate::common::{H, id};

const L: &str = "location";

fn add(h: &mut H, code: &str) {
    h.run("designationadd", json!({"aspect": L, "code": code})).unwrap();
}

fn tree(h: &mut H) -> Vec<String> {
    designations::entries(&h.doc(), Aspect::Location).into_iter().map(|e| e.designation).collect()
}

/// A coil at (`x`, 50) in location `at`.
fn coil(h: &mut H, x: i32, at: &str) -> DeviceId {
    let v = h.run("place", json!({"symbol": "coil", "at": [x, 50]})).unwrap();
    let c: DeviceId = id(&v, "device");
    h.run("setlocation", json!({"device": c.hex(), "value": at})).unwrap();
    c
}

fn at(h: &mut H, c: DeviceId) -> Option<String> {
    ecad_electrical::locations::resolve(&h.doc(), c).value
}

/// `cmd` is refused with a message that holds `why`, and records nothing.
fn refused(h: &mut H, cmd: &str, params: Value, why: &str) {
    let head = h.head();
    let e = h.run(cmd, params).unwrap_err().to_string();
    assert!(e.contains(why), "{cmd}: {e}");
    assert_eq!(h.head(), head, "{cmd}: nothing recorded");
}

#[test]
fn a_designation_finds_its_entry_and_a_single_level_only_where_it_is_the_one() {
    let mut h = H::new(0x4e9_2701);
    for code in ["+SITE+ROOM+CP1", "+SITE+ROOM+CP10", "+SITE+ROOM+CP2", "+YARD+CP2"] {
        add(&mut h, code);
    }
    // Each entry, then what is under it, by natural order; the levels above were added with it.
    assert_eq!(tree(&mut h), ["+SITE", "+SITE+ROOM", "+SITE+ROOM+CP1", "+SITE+ROOM+CP2", "+SITE+ROOM+CP10", "+YARD", "+YARD+CP2"]);
    for e in designations::entries(&h.doc(), Aspect::Location) {
        let found = h.run("designations", json!({"aspect": L, "under": e.designation.to_lowercase()})).unwrap();
        assert_eq!(found["locations"]["entries"][0]["key"], e.key.as_str(), "{}", e.designation);
    }
    let c = coil(&mut h, 50, "+CP1");
    assert_eq!(at(&mut h, c).as_deref(), Some("+SITE+ROOM+CP1"), "the only +CP1");
    refused(&mut h, "setlocation", json!({"device": c.hex(), "value": "+CP2"}), "+SITE+ROOM+CP2 and +YARD+CP2");
    for bad in ["+R1+", "++R1", "+"] {
        refused(&mut h, "designationadd", json!({"aspect": L, "code": bad}), "");
    }
}

#[test]
fn a_move_changes_one_entry_and_everything_under_it_reads_anew() {
    let mut h = H::new(0x4e9_2702);
    add(&mut h, "+R1+CP1+DOOR");
    add(&mut h, "+R2+CP2");
    let c = coil(&mut h, 50, "+R1+CP1+DOOR");
    let stored = h.doc().devices()[&c].clone();
    let v = h.run("designationmove", json!({"aspect": L, "from": "+R1+CP1", "parent": "+R2"})).unwrap();
    assert_eq!(v["designation"], "+R2+CP1");
    let ops = h.p(|p| p.ledger.log().last().unwrap().ops.clone());
    assert!(matches!(ops.as_slice(), [Op::ModifyDesignation { .. }]), "only the entry is written: {ops:?}");
    assert_eq!(at(&mut h, c).as_deref(), Some("+R2+CP1+DOOR"));
    assert_eq!(h.doc().devices()[&c], stored);
    // The counts follow the tree.
    let rows = h.run("designations", json!({"aspect": L, "search": "+r2"})).unwrap();
    let r2 = &rows["locations"]["entries"][0];
    assert_eq!((r2["designation"].as_str(), r2["devices"].as_u64(), r2["under"].as_u64()), (Some("+R2"), Some(0), Some(1)), "{r2}");
    // Within itself, and beside an entry with its code.
    refused(&mut h, "designationmove", json!({"aspect": L, "from": "+R2", "parent": "+R2+CP1"}), "inside it");
    add(&mut h, "+CP1");
    refused(&mut h, "designationmove", json!({"aspect": L, "from": "+R2+CP1", "parent": null}), "already has +CP1");
    refused(&mut h, "designationmove", json!({"aspect": L, "from": "+CP1"}), "parent");
    // A rename is of the entry's own level; a designation of another place is a move.
    h.run("designationedit", json!({"aspect": L, "code": "+R2+CP1", "to": "+R2+CP7"})).unwrap();
    assert_eq!(at(&mut h, c).as_deref(), Some("+R2+CP7+DOOR"));
    refused(&mut h, "designationedit", json!({"aspect": L, "code": "+R2+CP7", "to": "+R1+CP7"}), "designationmove");
    refused(&mut h, "designationedit", json!({"aspect": L, "code": "+R2+CP7", "to": "+cp2"}), "already in the list");
}

#[test]
fn a_merge_takes_what_is_under_both_and_all_that_stores_them() {
    let mut h = H::new(0x4e9_2703);
    for code in ["+OLD+CP1+DOOR", "+OLD+CP3", "+NEW+CP1"] {
        add(&mut h, code);
    }
    let (door, cp1, cp3) = (coil(&mut h, 50, "+OLD+CP1+DOOR"), coil(&mut h, 80, "+OLD+CP1"), coil(&mut h, 110, "+OLD+CP3"));
    h.run("enclosure", json!({"location": "+OLD+CP1"})).unwrap();
    let before = h.doc();
    let head = h.head();
    let v = h.run("designationmerge", json!({"aspect": L, "from": "+OLD", "into": "+NEW"})).unwrap();
    assert_eq!(h.head(), head + 1, "one step");
    let pairs: Vec<_> = v["merged"].as_array().unwrap().iter().map(|p| (p["from"].as_str().unwrap(), p["into"].as_str().unwrap())).collect();
    assert_eq!(pairs, [("+OLD", "+NEW"), ("+OLD+CP1", "+NEW+CP1")]);
    assert_eq!(tree(&mut h), ["+NEW", "+NEW+CP1", "+NEW+CP1+DOOR", "+NEW+CP3"]);
    assert_eq!([door, cp1, cp3].map(|c| at(&mut h, c).unwrap()), ["+NEW+CP1+DOOR", "+NEW+CP1", "+NEW+CP3"]);
    let doc = h.doc();
    let housed = doc.enclosures().values().next().unwrap().location;
    assert_eq!(doc.project().location_designation(housed).as_deref(), Some("+NEW+CP1"), "the enclosure goes with its location");
    h.cmdline("u");
    assert_eq!(*h.doc().project(), *before.project());
    // Two enclosures cannot be one, at any level.
    h.run("enclosure", json!({"location": "+NEW+CP1"})).unwrap();
    refused(&mut h, "designationmerge", json!({"aspect": L, "from": "+OLD", "into": "+NEW"}), "Both +OLD+CP1 and +NEW+CP1 have an enclosure");
    refused(&mut h, "designationmerge", json!({"aspect": L, "from": "+NEW", "into": "+NEW+CP1"}), "inside it");
}

/// A description is under the language it is typed in, the drawing language when none is named.
#[test]
fn a_description_is_kept_under_its_language() {
    let mut h = H::new(0x4e9_2710);
    let held = |h: &mut H, code: &str| {
        let v = h.run("designations", json!({"aspect": L, "under": code})).unwrap();
        let e = &v["locations"]["entries"][0];
        (e["description"].clone(), e["descriptions"].clone())
    };
    let german = |h: &mut H| h.run("setdefault", json!({"key": "print.language", "level": "project", "value": "german"})).unwrap();
    h.run("designationadd", json!({"aspect": L, "code": "+CP1", "description": "Pump frame"})).unwrap();
    h.run("designationadd", json!({"aspect": L, "code": "+CP2", "description": "Ch\u{e2}ssis", "language": "french"})).unwrap();
    german(&mut h);
    assert_eq!(held(&mut h, "+CP1"), (json!("Pump frame"), json!({"english": "Pump frame"})), "the first there is, never nothing");
    h.run("designationedit", json!({"aspect": L, "code": "+CP1", "description": "Pumpenrahmen"})).unwrap();
    assert_eq!(held(&mut h, "+CP1"), (json!("Pumpenrahmen"), json!({"english": "Pump frame", "german": "Pumpenrahmen"})));

    // A merge fills only the languages the kept entry lacks.
    h.run("designationedit", json!({"aspect": L, "code": "+CP2", "language": "english", "description": "Frame"})).unwrap();
    h.run("designationmerge", json!({"aspect": L, "from": "+CP2", "into": "+CP1"})).unwrap();
    assert_eq!(held(&mut h, "+CP1").1, json!({"english": "Pump frame", "german": "Pumpenrahmen", "french": "Ch\u{e2}ssis"}));

    // Cleared in one language, the others stay.
    h.run("designationedit", json!({"aspect": L, "code": "+CP1", "description": null})).unwrap();
    assert_eq!(held(&mut h, "+CP1"), (json!("Pump frame"), json!({"english": "Pump frame", "french": "Ch\u{e2}ssis"})));

    refused(&mut h, "designationedit", json!({"aspect": L, "code": "+CP1", "language": "french"}), "give `description` too");
    refused(&mut h, "designationedit", json!({"aspect": L, "code": "+CP1", "language": "latin", "description": "x"}), "language");
}

/// A cable whose end is only planned at a location uses it, and follows a merge.
#[test]
fn a_planned_cable_end_uses_its_location() {
    let mut h = H::new(0x4e9_2704);
    add(&mut h, "+A");
    add(&mut h, "+B");
    let k: ecad_model::CableId = id(&h.run("cablenew", json!({})).unwrap(), "cable");
    h.run("cableedit", json!({"cable": k.hex(), "set": {"to": {"location": "+A"}}})).unwrap();
    refused(&mut h, "designationremove", json!({"aspect": L, "code": "+A"}), "1 cable");
    h.run("designationmerge", json!({"aspect": L, "from": "+A", "into": "+B"})).unwrap();
    let planned = ecad_electrical::cables::planned(&h.doc(), k, ecad_electrical::cables::Side::To, Aspect::Location);
    assert_eq!(planned.as_deref(), Some("+B"));
}

#[test]
fn a_removal_leaves_what_is_used_and_what_stands_above_it() {
    let mut h = H::new(0x4e9_2705);
    for code in ["+R1+CP1", "+R1+CP2", "+R2+CP1", "+R3+CP1"] {
        add(&mut h, code);
    }
    coil(&mut h, 50, "+R1+CP1");
    h.run("enclosure", json!({"location": "+R3+CP1"})).unwrap();
    refused(&mut h, "designationremove", json!({"aspect": L, "code": "+R2"}), "+R2");
    refused(&mut h, "designationremove", json!({"aspect": L, "code": "+R1", "children": true}), "+R1+CP1");
    refused(&mut h, "designationremove", json!({"aspect": L, "code": "+R3", "children": true}), "+R3+CP1");
    let v = h.run("designationremove", json!({"aspect": L, "unused": true})).unwrap();
    assert_eq!(v["removed"], json!(["+R1+CP2", "+R2", "+R2+CP1"]));
    assert_eq!(tree(&mut h), ["+R1", "+R1+CP1", "+R3", "+R3+CP1"]);
}

/// Every command that writes the trees writes them entry by entry: a branch merge can then keep both sides' changes.
#[test]
fn no_command_writes_a_tree_through_the_project_s_own_record() {
    let mut h = H::new(0x4e9_2706);
    let page = h.doc().page_order()[0];
    let c = coil(&mut h, 50, "+A+B");
    for (cmd, params) in [
        ("setfunction", json!({"device": c.hex(), "value": "=F1+"})),
        ("setfunction", json!({"device": c.hex(), "value": "=F1=P1"})),
        ("projectprops", json!({"location": "+C+D", "function": "=F2"})),
        ("pageprops", json!({"page": page.hex(), "location": "+E", "function": "=F3"})),
        ("locationbox", json!({"location": "+G+H", "corners": [[0, 0], [20, 20]], "proposal": "keep"})),
        ("bomitem", json!({"description": "Label set", "qty": 1, "location": "+I"})),
        ("designationedit", json!({"aspect": L, "code": "+E", "to": "+J", "description": "Yard"})),
        ("designationmove", json!({"aspect": L, "from": "+J", "parent": "+A"})),
        ("designationmerge", json!({"aspect": L, "from": "+C", "into": "+G"})),
        ("designationremove", json!({"unused": true})),
    ] {
        let _ = h.run(cmd, params);
    }
    let mut written = 0;
    for t in h.p(|p| p.ledger.log().to_vec()) {
        for op in &t.ops {
            match op {
                Op::ModifyProject { before, after } => {
                    assert!(before.locations == after.locations && before.functions == after.functions, "{}", t.label)
                }
                Op::AddDesignation(_) | Op::RemoveDesignation(_) | Op::ModifyDesignation { .. } => written += 1,
                _ => {}
            }
        }
    }
    assert!(written > 10, "the commands wrote the trees: {written}");
}
