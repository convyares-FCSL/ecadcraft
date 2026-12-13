//! The grid and reference form as a project setting, on the demo (docs/user/references.md, "Grid and reference form"):
//! with lettered columns, numbered rows and `page-column-row`, every reference the book prints and every answer an
//! agent reads uses `3-B-5`; none keeps today's `3/B5`.

use serde_json::{Value, json};

use crate::shell::on_the_demo::{H, demo};

fn run(h: &mut H, id: &str, params: Value) -> Value {
    let r = h.state_mut().cad.run(id, params).unwrap_or_else(|e| panic!("{id}: {e}"));
    h.run_steps(2);
    r
}

/// Every text of the whole book as DXF, and the answers agents read references in.
fn everything(h: &mut H, dir: &std::path::Path) -> String {
    let _ = std::fs::remove_dir_all(dir);
    run(h, "exportdxf", json!({"folder": dir.to_string_lossy()}));
    let mut out = String::new();
    for f in std::fs::read_dir(dir).unwrap() {
        out.push_str(&std::fs::read_to_string(f.unwrap().path()).unwrap_or_default());
        out.push('\n');
    }
    let k1 = h.state_mut().cad.run("devices", json!({"tag": "-K01"})).unwrap();
    let k1 = k1.to_string();
    for (id, p) in [
        ("cablereferences", json!({})),
        ("wirelist", json!({})),
        ("stripplan", json!({})),
        ("checks", json!({"limit": 500})),
        ("bom", json!({"limit": 500})),
        ("contacts", json!({"device": "-K01"})),
    ] {
        if let Ok(v) = h.state_mut().cad.run(id, p) {
            out.push_str(&v.to_string());
            out.push('\n');
        }
    }
    out.push_str(&k1);
    out
}

/// The tokens of `text` that read as references in `old` (`3/B5`, `12/C10`) or pack (`3-B-5`) form.
fn forms(text: &str) -> (Vec<String>, Vec<String>) {
    let (mut old, mut pack) = (Vec::new(), Vec::new());
    for t in text.split(|c: char| c.is_whitespace() || matches!(c, '"' | ',' | '(' | ')' | '[' | ']' | '{' | '}' | ';')) {
        let digits = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
        let letter = |s: &str| s.len() == 1 && s.chars().all(|c| c.is_ascii_uppercase());
        if let Some((p, z)) = t.split_once('/')
            && digits(p)
            && z.len() >= 2
            && letter(&z[..1])
            && digits(&z[1..])
        {
            old.push(t.to_string());
        }
        let parts: Vec<&str> = t.split('-').collect();
        if let [p, c, r] = parts.as_slice()
            && digits(p)
            && letter(c)
            && digits(r)
        {
            pack.push(t.to_string());
        }
    }
    (old, pack)
}

#[test]
fn the_pack_grid_and_reference_form_reaches_every_reference() {
    let (mut h, dir, _) = demo("pack-form");
    let out = dir.join("dxf");
    let (old, _) = forms(&everything(&mut h, &out));
    assert!(!old.is_empty(), "today's form prints first");
    run(&mut h, "projectprops", json!({"sheet": "A3 letters numbers", "reference_style": "page-column-row"}));
    let (old, pack) = forms(&everything(&mut h, &out));
    assert!(old.is_empty(), "no reference keeps today's form: {old:?}");
    assert!(!pack.is_empty(), "references print as page-column-row");
    // The frame letters its columns and numbers its rows.
    let d = crate::pages::project_panel::doc(&mut h);
    let page = d.page_order()[0];
    let grid = ecad_model::document::sheet::Grid::of(&d, page);
    assert_eq!((grid.column_label(2), grid.row_label(5)), ("B".to_string(), "5".to_string()));
    let _ = std::fs::remove_dir_all(dir);
}
