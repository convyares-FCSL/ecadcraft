//! DXF export from outside: `exportdxf` on small projects, each file read back with the canvas's
//! DXF reader. What a page holds survives the round trip (symbols as named blocks, every printed
//! text, the units), what only the screen shows does not, and file names are safe.

use crate::common::{H, id, place, pts};
use ecad_canvas::doc::color::Color;
use ecad_canvas::doc::{Drawing, EntityKind, HVal};
use ecad_electrical::reports::kept::ReportModels;
use ecad_engine::export::dxf::{self, DxfFile, file_name};
use ecad_engine::export::printbook;
use ecad_model::objects::output_set::DxfVersion;
use ecad_model::{ItemKind, PageId, Word as _};
use serde_json::{Value, json};
use std::collections::BTreeSet;

/// The connection point marks' layer (screen only).
const MARKS: &str = "ECAD-TERMINALS";

pub(crate) fn b64(s: &str) -> Vec<u8> {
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
pub(crate) fn export(h: &mut H, params: Value) -> (Value, Vec<(String, String, Drawing)>) {
    let v = h.run("exportdxf", params).unwrap();
    let files = v["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            let bytes = b64(f["data"].as_str().unwrap_or_else(|| panic!("data without a folder: {f}")));
            assert_eq!(bytes.len() as u64, f["bytes"].as_u64().unwrap());
            let d = ecad_engine::import::dxf_file::read(&bytes).unwrap_or_else(|e| panic!("{} reads back: {e}", f["name"]));
            (f["name"].as_str().unwrap().to_string(), String::from_utf8_lossy(&bytes).into_owned(), d)
        })
        .collect();
    (v, files)
}

/// A wire's T in a DXF is as in print: a filled dot, one closed line as wide as its radius, in ink; or, in a project that
/// draws angles, no dot, the line ends 2 mm short of the T, with a slant from there to the line it lands on.
#[test]
fn a_tee_is_a_filled_dot_or_an_angle_in_a_dxf() {
    let mut h = H::new(0xdf_33);
    for at in [(50.0, 100.0), (250.0, 100.0), (150.0, 200.0)] {
        place(&mut h, "coil", at);
    }
    let page = h.first_page();
    let doc = h.doc();
    let point = |tag: &str, label: &str| {
        let c = doc.components_tagged(tag)[0];
        let t = doc.connection_points_of(c).find(|(_, t)| t.label.as_deref() == Some(label)).unwrap().0;
        ecad_model::connectivity::derive::connection_point_positions(&doc, page).into_iter().find(|(x, _, _)| *x == t).unwrap().2
    };
    let (a, b, c) = (point("-K01", "A1"), point("-K02", "A1"), point("-K03", "A2"));
    let y = a.y + 20.0;
    h.run("wire", json!({"points": pts(&[(a.x, a.y), (a.x, y), (b.x, y), (b.x, b.y)])})).unwrap();
    h.run("wire", json!({"points": pts(&[(c.x, c.y), (c.x, y)])})).unwrap();
    // The dots, the slants of 2 mm by 2 mm, and how near the T an end of an upright line comes.
    let read = |h: &mut H| {
        let (_, files) = export(h, json!({"colour": "mono"}));
        let d = &files[0].2;
        let (mut dots, mut slants, mut ends) = (0, Vec::new(), Vec::new());
        for e in d.model.iter() {
            match &e.kind {
                EntityKind::LwPolyline(p) if p.closed && p.vertices.len() == 2 && p.vertices.iter().all(|v| v.bulge == 1.0) => {
                    assert!((p.const_width - 0.5).abs() < 1e-9 && e.common.color == Color::Index(7), "{e:?}");
                    dots += 1;
                }
                EntityKind::Line(l) => {
                    let (x, y) = ((l.a.x - l.b.x).abs(), (l.a.y - l.b.y).abs());
                    if (x - 2.0).abs() < 1e-6 && (y - 2.0).abs() < 1e-6 {
                        slants.push(l.a);
                    }
                    ends.extend([l.a.xy(), l.b.xy()]);
                }
                EntityKind::LwPolyline(p) => ends.extend(p.vertices.iter().map(|v| v.p)),
                _ => {}
            }
        }
        (dots, slants, ends)
    };
    let (dots, slants, _) = read(&mut h);
    assert_eq!((dots, slants.len()), (1, 0), "a dot");
    h.run("setdefault", json!({"key": "wiring.tee_form", "value": "angle"})).unwrap();
    let (dots, slants, ends) = read(&mut h);
    assert_eq!((dots, slants.len()), (0, 1), "an angle");
    let from = slants[0].xy();
    assert!(ends.iter().filter(|p| p.dist(from) < 1e-6).count() >= 2, "the line ends where the slant starts: {from:?} {ends:?}");
    let tee = ecad_canvas::geom::Vec2::new(from.x, from.y - 2.0);
    assert!(ends.iter().all(|p| p.dist(tee) > 1e-6), "nothing is drawn on to the T");
}

/// Each insert's place and angle: (x, y, rotation), rounded to 0.001.
fn insert_places(d: &Drawing) -> Vec<(i64, i64, i64)> {
    let r = |v: f64| (v * 1000.0).round() as i64;
    let mut out: Vec<(i64, i64, i64)> = d
        .model
        .iter()
        .filter_map(|e| if let EntityKind::Insert(i) = &e.kind { Some((r(i.insert.x), r(i.insert.y), r(i.rotation))) } else { None })
        .collect();
    out.sort_unstable();
    out
}

pub(crate) fn texts(d: &Drawing) -> Vec<String> {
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
    let places = insert_places(&printed);
    let spec = ecad_model::document::sheet::sheet_of(&doc, page);
    for v in DxfVersion::ALL.iter().copied() {
        let (reply, files) = export(&mut h, json!({"version": v.word(), "colour": "colour"}));
        assert_eq!(reply["version"], v.word(), "{reply}");
        assert_eq!(files.len(), 1, "one page, one file: {reply}");
        let (name, raw, d) = &files[0];
        assert!(name.ends_with(".dxf"), "{name}");
        let code = dxf::Options { version: v, ..dxf::Options::default() }.writer().code();
        assert!(raw.contains(code), "{}: $ACADVER {code}", v.word());
        assert_eq!(d.header.get("INSUNITS").and_then(|x| x.as_i64()), Some(4), "millimetres");
        assert_eq!(d.header.get("LWDISPLAY").and_then(|x| x.as_i64()), Some(1), "lineweights shown");
        let Some(HVal::Point(far)) = d.header.get("LIMMAX") else { panic!("$LIMMAX") };
        assert!((far.x - f64::from(spec.width)).abs() < 1e-6 && (far.y - f64::from(spec.height)).abs() < 1e-6, "the sheet's far corner: {far:?}");
        // Symbols: named blocks, one insert each.
        let inserts: Vec<String> =
            d.model.iter().filter_map(|e| if let EntityKind::Insert(i) = &e.kind { Some(i.block.clone()) } else { None }).collect();
        assert_eq!(inserts.len(), symbols, "one insert per symbol");
        assert_eq!(insert_places(d), places, "{}: each symbol where the Print Book puts it", v.word());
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
        assert_eq!(texts(d), want, "{}", v.word());
        // Fonts are named by file.
        assert!(raw.contains("BarlowSemiCondensed-SemiBold.ttf"), "{}: the sheet font's file (semi-bold text)", v.word());
        assert!(raw.contains("BarlowSemiCondensed-Bold.ttf"), "{}: its file for bold text", v.word());
        for st in &d.text_styles {
            let f = st.font.to_ascii_lowercase();
            assert!(
                f.is_empty() || f.ends_with(".ttf") || f.ends_with(".shx") || f == "txt",
                "{}: style {} names a file: {}",
                v.word(),
                st.name,
                st.font
            );
        }
        assert!(d.layers.iter().all(|l| l.on && !l.locked && !l.frozen));
    }
}

#[test]
fn every_version_keeps_a_character_outside_the_code_page() {
    let (mut h, _) = small(0x0D_0007);
    h.run("text", json!({"at": [100, 100], "text": "Motor 5 \u{3a9} \u{20ac}", "height": 2.5})).unwrap();
    for v in ["2000", "2018"] {
        let (reply, files) = export(&mut h, json!({"version": v}));
        assert_eq!(reply["notes"], json!([]), "{v}: nothing to note: {reply}");
        assert!(texts(&files[0].2).iter().any(|t| t.contains("Motor 5 \u{3a9} \u{20ac}")), "{v} reads back with Ω and €");
    }
}

#[test]
fn mono_is_all_ink_and_colour_keeps_the_wire_colour() {
    let (mut h, page) = small(0x0D_0002);
    // A cable across two wires, shown as a fan (the cable layer is magenta on screen).
    for y in [80.0, 90.0] {
        h.wire_pp(&[(40.0, y), (120.0, y)]).unwrap();
    }
    let k: ecad_model::CableId = id(&h.run("cableslash", json!({"from": [80, 75], "to": [80, 95], "tag": "C1"})).unwrap(), "cable");
    h.run("cableview", json!({"cable": k.hex(), "view": "fan"})).unwrap();
    let true_colours = |d: &Drawing| d.model.iter().filter(|e| matches!(e.common.color, Color::True(_))).count();
    let (_, mono) = export(&mut h, json!({"colour": "mono"}));
    let d = &mono[0].2;
    assert!(d.model.iter().any(|e| e.common.layer.to_ascii_uppercase().contains("CABLE")), "the cable view is drawn: {page:?}");
    for e in d.model.iter() {
        assert_eq!(e.common.color, Color::Index(7), "mono: an entity on {} is ink", e.common.layer);
    }
    for l in &d.layers {
        assert_eq!(l.color, Color::Index(7), "mono: layer {} is ink", l.name);
    }
    for (name, b) in d.blocks.iter() {
        for e in b.entities.iter() {
            assert!(
                matches!(e.common.color, Color::Index(7) | Color::ByBlock | Color::ByLayer),
                "mono: block {name} part is ink: {:?}",
                e.common.color
            );
        }
    }
    let (_, colour) = export(&mut h, json!({"colour": "colour"}));
    assert!(true_colours(&colour[0].2) > 0, "colour: the 24 V wire is blue");
    // Publish's preview with Colour = Black: the same, every entity, layer and block part in ink.
    let black = h.p(|p| ecad_engine::pages::preview::published_drawing(p, page, true, None)).unwrap();
    assert!(black.model.iter().any(|e| e.common.layer.to_ascii_uppercase().contains("CABLE")), "the cable is in the preview");
    for e in black.model.iter() {
        assert_eq!(e.common.color, Color::Index(7), "Black: an entity on {} is ink", e.common.layer);
    }
    for l in &black.layers {
        assert_eq!(l.color, Color::Index(7), "Black: layer {} is ink", l.name);
    }
    for (name, b) in black.blocks.iter() {
        assert!(b.entities.iter().all(|e| matches!(e.common.color, Color::Index(7) | Color::ByBlock | Color::ByLayer)), "Black: block {name} is ink");
    }
    let shown = h.p(|p| ecad_engine::pages::preview::published_drawing(p, page, false, None)).unwrap();
    assert!(true_colours(&shown) > 0, "Colour keeps the wire colours");
}

#[test]
fn a_long_generated_page_gives_one_file_per_sheet() {
    let mut h = H::new(0x0D_0003);
    for x in [100.0, 110.0] {
        h.run("wire", json!({"points": pts(&[(x, 200.0), (x, 100.0)])})).unwrap();
    }
    let v = h.run("terminalblocks", json!({"from": [90, 150], "to": [120, 150]})).unwrap();
    let strip: ecad_model::DeviceId = id(&v, "strip");
    h.run("strip", json!({"strip": strip.hex(), "offer": "120"})).unwrap();
    let page: PageId = id(&h.run("newpage", json!({"generated": "terminal_blocks", "number": "400"})).unwrap(), "page");
    let doc = h.doc();
    let n = ecad_electrical::pages::generated::sheets_of(&doc, page, Some(&ReportModels::build_with(&doc, &ecad_engine::styles::draw::LOOK)));
    assert!(n >= 2, "the plan runs onto several sheets ({n})");
    let (reply, files) = export(&mut h, json!({"scope": {"pages": format!("400-{}", 400 + n - 1)}}));
    assert_eq!(files.len(), n, "{reply}");
    let spec = ecad_model::document::sheet::sheet_of(&doc, page);
    for (i, (name, _, d)) in files.iter().enumerate() {
        assert!(name.contains(&format!(" {} ", 400 + i)), "sheet {} has its own number: {name}", i + 1);
        let e = d.extents();
        assert!(e.min.x >= -0.5 && e.max.x <= f64::from(spec.width) + 0.5, "{name} lies on its own sheet: {e:?}");
    }
}

#[test]
fn file_names_are_safe_everywhere() {
    let rows: &[(&str, &str, &str, &str)] = &[
        ("demo", "100", "Supply", "demo 100 Supply.dxf"),
        ("demo", "100", "", "demo 100.dxf"),
        ("", "100", "Supply", "100 Supply.dxf"),
        ("demo", "05", "Panel +CP1 (3D)", "demo 05 Panel _CP1 3D.dxf"),
        ("demo", "1", "a/b\\c:d*e?f\"g<h>i|j", "demo 1 a_b_c_d_e_f_g_h_i_j.dxf"),
        ("demo", "1", "=PLANT+CP1-K01, [x] {y}", "demo 1 _PLANT_CP1-K01_ x y.dxf"),
        ("Pläne", "2", "Übersicht", "Pläne 2 Übersicht.dxf"),
        ("", "CON", "", "CON_.dxf"),
        ("", "con", "", "con_.dxf"),
        ("", "LPT1", "", "LPT1_.dxf"),
        ("", "CON.1", "", "CON_.1.dxf"),
        ("demo", "12", "Main.", "demo 12 Main.dxf"),
        ("demo", "12", "tab\there", "demo 12 tab here.dxf"),
        ("demo", "12", "a  __  b", "demo 12 a _ b.dxf"),
        ("", "", "", "page.dxf"),
        ("()", "", "", "page.dxf"),
    ];
    for (project, number, title, want) in rows {
        assert_eq!(file_name(project, number, title), *want, "{project:?} {number:?} {title:?}");
    }
    let long = file_name("demo", "1", &"x".repeat(500));
    assert_eq!(long.chars().count(), dxf::MAX_FILE_STEM + 4, "cut: {long}");
}

#[test]
fn sheet_numbers_are_padded_to_one_width() {
    let rows: &[(&[&str], &[&str])] = &[
        (&["1", "2", "10"], &["01", "02", "10"]),
        (&["1", "5"], &["01", "05"]),
        (&["100", "105", "5a"], &["100", "105", "005a"]),
        (&["A1", "3"], &["A1", "03"]),
        (&[], &[]),
    ];
    for (numbers, want) in rows {
        let numbers: Vec<String> = numbers.iter().map(|n| (*n).to_string()).collect();
        assert_eq!(dxf::padded_numbers(&numbers), *want, "{numbers:?}");
    }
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
    let tmp = tempfile::Builder::new().prefix("ecad-dxf-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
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
    // A file another program holds open (as a CAD program holds a drawing) refuses the export
    // before anything is replaced.
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        std::fs::write(dir.join("1 A.dxf"), b"old").unwrap();
        // Shared for reading only, as a program that has the drawing open shares it.
        let held = std::fs::OpenOptions::new().read(true).share_mode(1).open(dir.join("2 B.dxf")).unwrap();
        let new = |name: &str| DxfFile { bytes: b"0\nNEW\n".to_vec(), ..file(name) };
        let e = dxf::write_all(&dir.to_string_lossy(), &[new("1 A.dxf"), new("2 B.dxf")]).expect_err("2 B.dxf is held open");
        assert!(e.to_string().contains("2 B.dxf"), "names the file: {e}");
        drop(held);
        assert_eq!(std::fs::read(dir.join("1 A.dxf")).unwrap(), b"old", "the first file is not replaced");
        assert_eq!(std::fs::read(dir.join("2 B.dxf")).unwrap(), b"0\nEOF\n");
        let left = std::fs::read_dir(&dir).unwrap().count();
        assert_eq!(left, 2, "no temporary file is left");
    }
}

#[test]
fn exporting_into_a_folder_records_nothing() {
    let tmp = tempfile::Builder::new().prefix("ecad-dxf-folder-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let (mut h, _) = small(0x0D_0005);
    let before = h.head();
    let v = h.run("exportdxf", json!({"folder": dir.to_string_lossy()})).unwrap();
    assert_eq!(h.head(), before, "nothing recorded");
    let f = &v["files"][0];
    assert!(f["data"].is_null(), "written, not returned: {v}");
    let path = f["path"].as_str().unwrap();
    assert!(std::path::Path::new(path).is_file(), "{path}");
    assert!(v["message"].as_str().unwrap().starts_with("Exported 1 page as DXF 2018 to"), "{v}");
}

#[test]
fn a_page_number_that_matches_nothing_is_named() {
    let (mut h, _) = small(0x0D_0006);
    let v = h.run("exportdxf", json!({"scope": {"pages": "1, 999"}})).unwrap();
    assert_eq!(v["unknown"], json!(["999"]), "{v}");
    assert!(h.run("exportdxf", json!({"scope": {"pages": "999"}})).is_err(), "no page matches");
    assert!(h.run("exportdxf", json!({"version": "2005"})).is_err(), "not a version");
}

/// A note of several lines with a width is one MTEXT, broken where the page breaks it.
#[test]
fn a_note_with_a_width_is_one_mtext_broken_as_on_the_page() {
    let (mut h, page) = small(0x0D_0007);
    let says = "All conductors not marked are blue.\nControl voltage 24 V DC.";
    h.run("text", json!({"at": [30, 220], "text": says, "height": 2.5})).unwrap();
    let doc = h.doc();
    let is_it = |i: &ecad_model::Item| matches!(&i.kind, ItemKind::Primitive(ecad_model::Primitive::Text { value, .. }) if value == says);
    let t = doc.items_on(page).find(|(_, i)| is_it(i)).unwrap().0;
    h.run("modifytext", json!({"text": t.hex(), "width": 30, "align": "right"})).unwrap();
    let handle = h.handle_of(page, t);
    let d = h.s.doc().unwrap();
    let EntityKind::Paragraph(p) = &d.entity(handle).unwrap().kind else { panic!("a text with a width") };
    let on_page = ecad_canvas::text::broken(ecad_canvas::text::Fonts::shared(), d, p).value;
    assert!(on_page.lines().count() > 2);
    let v = h.run("exportdxf", json!({})).unwrap();
    let raw = String::from_utf8(b64(v["files"][0]["data"].as_str().unwrap())).unwrap();
    let mtext: Vec<&str> = raw.split("\nMTEXT").skip(1).filter(|m| m.contains("conductors")).collect();
    assert_eq!(mtext.len(), 1, "one text");
    assert!(mtext[0].contains(&on_page.replace('\n', "\\P")), "{}", &mtext[0][..mtext[0].len().min(600)]);
}
