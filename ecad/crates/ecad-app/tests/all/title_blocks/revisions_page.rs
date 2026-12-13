//! The revisions page's own columns, on the demo (docs/user/releases.md, "Revisions page"): by default it uses
//! the title block's; given its own list it shows those, and the title block keeps its own.

use serde_json::{Value, json};

use crate::shell::on_the_demo::{H, demo};

fn run(h: &mut H, id: &str, params: Value) -> Value {
    let r = h.state_mut().cad.run(id, params).unwrap_or_else(|e| panic!("{id}: {e}"));
    h.run_steps(2);
    r
}

/// The texts of the DXF files whose names contain `name`, exported into `dir`.
fn dxf_of(h: &mut H, dir: &std::path::Path, name: &str) -> String {
    let _ = std::fs::remove_dir_all(dir);
    run(h, "exportdxf", json!({"folder": dir.to_string_lossy()}));
    let mut out = String::new();
    for f in std::fs::read_dir(dir).unwrap() {
        let p = f.unwrap().path();
        if p.file_name().is_some_and(|n| n.to_string_lossy().contains(name)) {
            out.push_str(&std::fs::read_to_string(p).unwrap_or_default());
        }
    }
    out
}

/// Whether `dxf` holds a text exactly `t` (a DXF text value is a line of its own).
fn has(dxf: &str, t: &str) -> bool {
    dxf.lines().any(|l| l.trim_end() == t)
}

#[test]
fn the_revisions_page_takes_its_own_columns() {
    let (mut h, dir, _) = demo("revisions-page");
    let out = dir.join("dxf");
    run(&mut h, "projectprops", json!({"revision_columns": "rev, date, description, validated:Validated"}));
    run(&mut h, "projectprops", json!({"revision_page_columns": "rev, date, description, verified:Verified@25"}));
    let page = dxf_of(&mut h, &out, "Revision");
    assert!(has(&page, "Verified"), "the page shows its own columns");
    let reply = run(&mut h, "projectprops", json!({}));
    assert_eq!(reply["revision_columns_stored"], json!("rev, date, description, validated:Validated"), "the title block keeps its own");
    // `same` follows the title block again.
    run(&mut h, "projectprops", json!({"revision_page_columns": "same"}));
    assert!(!has(&dxf_of(&mut h, &out, "Revision"), "Verified"), "same drops the page's own columns");
    let e = h.state_mut().cad.run("projectprops", json!({"revision_page_columns": "date"})).unwrap_err().to_string();
    assert!(e.contains("Rev and Description"), "{e}");
    let _ = std::fs::remove_dir_all(dir);
}
