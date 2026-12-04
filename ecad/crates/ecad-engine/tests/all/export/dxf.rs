//! DXF export from outside: `exportdxf` on small projects, each file read back with CADCraft's
//! DXF reader. What a page holds survives the round trip (symbols as named blocks, every printed
//! text, the units), what only the screen shows does not, and file names are safe.

use crate::common::{H, id, place, pts};
use cadcraft_engine::doc::color::Color;
use cadcraft_engine::doc::{Drawing, EntityKind};
use ecad_electrical::reports::kept::ReportModels;
use ecad_engine::export::dxf::{self, DxfFile, DxfVersion, file_name};
use ecad_engine::export::printbook;
use ecad_model::{ItemKind, PageId};
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// The connection point marks' layer (screen only).
const MARKS: &str = "ECAD-TERMINALS";

fn b64(s: &str) -> Vec<u8> {
    let val = |c: u8| -> Option<u32> {
        match c {
            b'A'..=b'Z' => Some(u32::from(c - b'A')),
            b'a'..=b'z' => Some(u32::from(c - b'a') + 26),
            b'0'..=b'9' => Some(u32::from(c - b'0') + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let (mut out, mut acc, mut bits) = (Vec::new(), 0u32, 0);
    for c in s.bytes() {
        let Some(v) = val(c) else { continue };
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    out
}

/// A page with a coil, two contacts of it and a 24 V wire (drawn blue).
fn small(seed: u64) -> (H, PageId) {
    let mut h = H::new(seed);
    let page = h.first_page();
    let k: ecad_model::DeviceId = id(&place(&mut h, "coil", (100.0, 150.0)), "device");
    for x in [160.0, 200.0] {
        h.run("place", json!({"symbol": "no", "at": [x, 150.0], "device": k.hex()})).unwrap();
    }
    h.points_at(&[(40.0, 60.0), (120.0, 60.0)]);
    h.run("wire", json!({"points": pts(&[(40.0, 60.0), (120.0, 60.0)]), "potential": "24V"})).unwrap();
    (h, page)
}

/// `exportdxf` with `params`, each file read back: (reply, [(name, raw text, drawing)]).
fn export(h: &mut H, params: Value) -> (Value, Vec<(String, String, Drawing)>) {
    let v = h.run("exportdxf", params).unwrap();
    let files = v["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            let bytes = b64(f["data"].as_str().unwrap_or_else(|| panic!("data without a folder: {f}")));
            assert_eq!(bytes.len() as u64, f["bytes"].as_u64().unwrap());
            let d = cadcraft_io::read(&bytes, "x.dxf").unwrap_or_else(|e| panic!("{} reads back: {e}", f["name"]));
            (f["name"].as_str().unwrap().to_string(), String::from_utf8_lossy(&bytes).into_owned(), d)
        })
        .collect();
    (v, files)
}

fn texts(d: &Drawing) -> Vec<String> {
    let mut t: Vec<String> = d.model.iter().filter_map(|e| if let EntityKind::Text(t) = &e.kind { Some(t.value.clone()) } else { None }).collect();
    t.sort();
    t
}

#[test]
fn a_page_round_trips_in_every_version() {
    let (mut h, page) = small(0x0D_0001);
    let doc = h.doc();
    let symbols = doc.items_on(page).filter(|(_, i)| matches!(i.kind, ItemKind::Symbol(_))).count();
    let symbol_names: BTreeSet<String> = doc
        .items_on(page)
        .filter_map(|(_, i)| if let ItemKind::Symbol(s) = &i.kind { doc.definitions().get(&s.definition).map(|d| d.name.to_string()) } else { None })
        .collect();
    let tol = h.p(|p| p.tolerance);
    let reports = ReportModels::build_with(&doc, &ecad_engine::styles::draw::LOOK);
    let (printed, _) = printbook::build_in(&doc, &[page], &BTreeSet::new(), tol, Some(&reports), false, true).unwrap();
    // Every text the Print Book prints, without the screen-only ones (none on this page).
    let want = texts(&printed);
    assert!(want.iter().any(|t| t.contains("-K")), "the coil's tag prints: {want:?}");
    for v in DxfVersion::ALL {
        let (reply, files) = export(&mut h, json!({"version": v.words(), "colour": "colour"}));
        assert_eq!(reply["version"], v.words(), "{reply}");
        assert_eq!(files.len(), 1, "one page, one file: {reply}");
        let (name, raw, d) = &files[0];
        assert!(name.ends_with(".dxf"), "{name}");
        assert!(raw.contains(v.writer().code()), "{}: $ACADVER {}", v.words(), v.writer().code());
        assert_eq!(d.header.get("INSUNITS").and_then(|x| x.as_i64()), Some(4), "millimetres");
        // Symbols: named blocks, one insert each.
        let inserts: Vec<String> =
            d.model.iter().filter_map(|e| if let EntityKind::Insert(i) = &e.kind { Some(i.block.clone()) } else { None }).collect();
        assert_eq!(inserts.len(), symbols, "one insert per symbol");
        for b in &inserts {
            assert!(d.blocks.contains_key(b), "{b} is defined");
            // A block name holds no `/` (and the other characters DXF refuses): they become `_`.
            let safe: BTreeSet<String> =
                symbol_names.iter().map(|n| n.replace(['<', '>', '/', '\\', '"', ':', ';', '?', '*', '|', ',', '=', '`'], "_")).collect();
            assert!(safe.contains(b), "named by its symbol, not an id: {b} (symbols {symbol_names:?})");
        }
        // Nothing screen-only, in model space or in a block.
        assert!(d.layer(MARKS).is_none(), "no marks layer");
        assert!(d.model.iter().all(|e| e.common.layer != MARKS));
        assert!(d.blocks.values().flat_map(|b| b.entities.iter()).all(|e| !matches!(e.kind, EntityKind::Point(_))), "no marks in blocks");
        // Every printed text, with its string.
        assert_eq!(texts(d), want, "{}", v.words());
        // Fonts are named by file.
        assert!(raw.contains("BarlowSemiCondensed-Regular.ttf"), "{}: the sheet font's file", v.words());
        assert!(d.layers.iter().all(|l| l.on && !l.locked && !l.frozen));
    }
}

#[test]
fn a_file_before_2007_says_which_texts_it_cannot_hold() {
    let (mut h, _) = small(0x0D_0007);
    h.run("text", json!({"at": [100, 100], "text": "Motor 5 \u{3a9}", "height": 2.5})).unwrap();
    let (v, _) = export(&mut h, json!({"version": "2000"}));
    assert!(v["notes"].to_string().contains("1 text has characters DXF 2000 cannot hold"), "{v}");
    let (v, files) = export(&mut h, json!({}));
    assert_eq!(v["notes"], json!([]), "2018 holds it: {v}");
    assert!(texts(&files[0].2).iter().any(|t| t.contains('\u{3a9}')), "and keeps it");
}

#[test]
fn mono_is_all_ink_and_colour_keeps_the_wire_colour() {
    let (mut h, _) = small(0x0D_0002);
    let true_colours = |d: &Drawing| d.model.iter().filter(|e| matches!(e.common.color, Color::True(_))).count();
    let (_, mono) = export(&mut h, json!({"colour": "mono"}));
    assert_eq!(true_colours(&mono[0].2), 0, "mono: no colour");
    let (_, colour) = export(&mut h, json!({"colour": "colour"}));
    assert!(true_colours(&colour[0].2) > 0, "colour: the 24 V wire is blue");
}

#[test]
fn a_long_generated_page_gives_one_file_per_sheet() {
    let mut h = H::new(0x0D_0003);
    for x in [100.0, 110.0] {
        h.run("wire", json!({"points": pts(&[(x, 200.0), (x, 100.0)])})).unwrap();
    }
    let v = h.run("terminalblocks", json!({"from": [90, 150], "to": [120, 150]})).unwrap();
    let strip: ecad_model::DeviceId = id(&v, "strip");
    h.run("setprop", json!({"device": strip.hex(), "key": "terminal_blocks", "value": "120"})).unwrap();
    let page: PageId = id(&h.run("newpage", json!({"generated": "terminal_blocks", "number": "400"})).unwrap(), "page");
    let doc = h.doc();
    let n = ecad_electrical::pages::generated::sheets_of(&doc, page, Some(&ReportModels::build_with(&doc, &ecad_engine::styles::draw::LOOK)));
    assert!(n >= 2, "the plan runs onto several sheets ({n})");
    let (reply, files) = export(&mut h, json!({"scope": {"pages": "400"}}));
    assert_eq!(files.len(), n, "{reply}");
    let spec = ecad_model::document::sheet::sheet_of(&doc, page);
    for (i, (name, _, d)) in files.iter().enumerate() {
        assert!(name.starts_with(&(400 + i).to_string()), "sheet {} has its own number: {name}", i + 1);
        let e = d.extents(&cadcraft_engine::doc::Space::Model);
        assert!(e.min.x >= -0.5 && e.max.x <= f64::from(spec.width) + 0.5, "{name} lies on its own sheet: {e:?}");
    }
}

#[test]
fn file_names_are_safe_everywhere() {
    let rows: &[(&str, &str, &str)] = &[
        ("100", "Supply", "100 Supply.dxf"),
        ("100", "", "100.dxf"),
        ("1", "a/b\\c:d*e?f\"g<h>i|j", "1 a_b_c_d_e_f_g_h_i_j.dxf"),
        ("CON", "", "CON_.dxf"),
        ("con", "", "con_.dxf"),
        ("LPT1", "", "LPT1_.dxf"),
        ("12", "Main.", "12 Main.dxf"),
        ("12", "tab\there", "12 tab_here.dxf"),
        ("", "", "page.dxf"),
    ];
    for (number, title, want) in rows {
        assert_eq!(file_name(number, title), *want, "{number:?} {title:?}");
    }
    let long = file_name("1", &"x".repeat(500));
    assert_eq!(long.chars().count(), dxf::MAX_FILE_STEM + 4, "cut: {long}");
}

#[test]
fn two_pages_with_the_same_name_get_two_files() {
    let mut h = H::new(0x0D_0004);
    let first = h.first_page();
    h.run("pageprops", json!({"page": first.hex(), "title": "Same"})).unwrap();
    let second: PageId = id(&h.run("newpage", json!({"title": "Same"})).unwrap(), "page");
    // The same number too, where the book allows it.
    let n = h.run("pageprops", json!({"page": second.hex(), "number": "1"}));
    let (_, files) = export(&mut h, json!({}));
    let names: BTreeSet<String> = files.iter().map(|f| f.0.to_lowercase()).collect();
    assert_eq!(names.len(), 2, "two different names: {:?} ({n:?})", files.iter().map(|f| &f.0).collect::<Vec<_>>());
}

#[test]
fn writing_is_all_or_nothing() {
    let dir = std::env::temp_dir().join(format!("ecad-dxf-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = |name: &str| DxfFile { name: name.into(), page: PageId::from(1u128), number: "1".into(), sheet: 1, bytes: b"0\nEOF\n".to_vec() };
    // A folder in the place of the second file: nothing is written.
    std::fs::create_dir_all(dir.join("2 B.dxf")).unwrap();
    let r = dxf::write_all(&dir.to_string_lossy(), &[file("1 A.dxf"), file("2 B.dxf")]);
    let e = r.expect_err("the second file cannot be written");
    assert!(e.to_string().contains("2 B.dxf"), "names the file: {e}");
    let left: Vec<_> = std::fs::read_dir(&dir).unwrap().filter_map(Result::ok).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(left, vec!["2 B.dxf".to_string()], "only what was there");
    // A good run writes both and replaces an old file.
    std::fs::remove_dir_all(dir.join("2 B.dxf")).unwrap();
    std::fs::write(dir.join("1 A.dxf"), b"old").unwrap();
    let paths = dxf::write_all(&dir.to_string_lossy(), &[file("1 A.dxf"), file("2 B.dxf")]).unwrap();
    assert_eq!(paths.len(), 2);
    assert_eq!(std::fs::read(dir.join("1 A.dxf")).unwrap(), b"0\nEOF\n");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn exporting_into_a_folder_records_nothing() {
    let (mut h, _) = small(0x0D_0005);
    let dir = std::env::temp_dir().join(format!("ecad-dxf-folder-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let before = h.head();
    let v = h.run("exportdxf", json!({"folder": dir.to_string_lossy()})).unwrap();
    assert_eq!(h.head(), before, "nothing recorded");
    let f = &v["files"][0];
    assert!(f["data"].is_null(), "written, not returned: {v}");
    let path = f["path"].as_str().unwrap();
    assert!(std::path::Path::new(path).is_file(), "{path}");
    assert!(v["message"].as_str().unwrap().starts_with("Exported 1 page as DXF 2018 to"), "{v}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_page_number_that_matches_nothing_is_named() {
    let (mut h, _) = small(0x0D_0006);
    let v = h.run("exportdxf", json!({"scope": {"pages": "1, 999"}})).unwrap();
    assert_eq!(v["unknown"], json!(["999"]), "{v}");
    assert!(h.run("exportdxf", json!({"scope": {"pages": "999"}})).is_err(), "no page matches");
    assert!(h.run("exportdxf", json!({"version": "2005"})).is_err(), "not a version");
}
