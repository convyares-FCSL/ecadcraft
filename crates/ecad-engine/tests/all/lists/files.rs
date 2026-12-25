//! The files a list comes in: `.csv` as programs save it, `.xlsx`, and files that are broken or hostile.

use serde_json::json;

use super::devices::{device, import};
use super::xlsx;
use crate::common::{H, tmp_dir};

fn import_file(h: &mut H, name: &str, bytes: &[u8], sheet: Option<&str>) -> Result<serde_json::Value, String> {
    let path = tmp_dir("lists").join(name);
    std::fs::write(&path, bytes).unwrap();
    h.run("importlist", json!({"path": path.to_string_lossy(), "sheet": sheet}))
}

#[test]
fn a_book_with_two_sheets_reads_the_one_that_is_picked() {
    let motors: &[&[&str]] = &[&["Tag", "Description", "Type", "Power (kW)"], &["M1", "Pump", "motor3", "0.75"]];
    let sensors: &[&[&str]] = &[&["Tag", "Description"], &["B1", "Level"], &["B2", "12"]];
    let book = xlsx::book(&[("Motors", motors), ("Sensors", sensors)]);
    let mut h = H::new(11);
    let r = import_file(&mut h, "two.xlsx", &book, None).unwrap();
    assert_eq!((&r["sheets"], &r["sheet"]), (&json!(["Motors", "Sensors"]), &json!("Motors")));
    assert_eq!(h.doc().devices().len(), 1);
    import_file(&mut h, "two.xlsx", &book, Some("sensors")).unwrap();
    let doc = h.doc();
    assert_eq!(doc.devices().len(), 3);
    assert_eq!(device(&doc, "-B02").description.as_ref().unwrap().to_string(), "12", "a number is as it is shown");
    let none = import_file(&mut h, "two.xlsx", &book, Some("Valves")).unwrap_err();
    assert!(none.contains("Motors, Sensors"), "{none}");
}

#[test]
fn a_csv_is_read_in_each_encoding_excel_saves() {
    let text = "Tag\tBeschreibung\r\nM1\tRührwerk\r\n";
    let utf16: Vec<u8> = [0xFF, 0xFE].into_iter().chain(text.encode_utf16().flat_map(u16::to_le_bytes)).collect();
    let windows: Vec<u8> = text.replace('\t', ";").chars().map(|c| c as u8).collect();
    for (i, bytes) in [text.as_bytes().to_vec(), utf16, windows].iter().enumerate() {
        let mut h = H::new(12);
        import_file(&mut h, &format!("{i}.csv"), bytes, None).unwrap();
        assert_eq!(device(&h.doc(), "-M01").description.as_ref().unwrap().to_string(), "Rührwerk");
    }
}

#[test]
fn a_broken_or_hostile_file_is_refused_in_words_and_changes_nothing() {
    let rows: &[&[&str]] = &[&["Tag"], &["M1"]];
    let book = xlsx::book(&[("A", rows)]);
    let bomb = xlsx::zip(&xlsx::files(&[("A", rows)]), Some(u32::MAX));
    let long = format!("Tag\n{}", "K1\n".repeat(20_001));
    let mut far = xlsx::files(&[("A", rows)]);
    far[0].1 = far[0].1.replace("</sheetData>", r#"<row r="1048576"><c r="XFD1048576"><v>1</v></c></row></sheetData>"#);
    let mut h = H::new(13);
    let before = h.doc();
    for (name, bytes, says) in [
        ("cut.xlsx", book[..book.len() / 2].to_vec(), "could not be read"),
        ("bomb.xlsx", bomb, "unpacks"),
        ("old.xls", vec![0xD0, 0xCF, 0x11, 0xE0, 0, 0], ".xlsx"),
        ("picture.csv", b"\x89PNG\0\0\0".to_vec(), ".csv"),
        ("quote.csv", b"Tag,Description\nK1,\"never closed\nK2,\n".to_vec(), "Row 2"),
        ("empty.csv", b"\n\n;;\n".to_vec(), "nothing"),
        ("long.csv", long.into_bytes(), "20000 rows"),
    ] {
        let e = import_file(&mut h, name, &bytes, None).unwrap_err();
        assert!(e.contains(says), "{name}: {e}");
    }
    // Any byte wrong: an answer or a refusal, never a crash.
    for i in (0..book.len()).step_by(7) {
        let mut bytes = book.clone();
        bytes[i] ^= 0x55;
        let path = tmp_dir("lists").join("flipped.xlsx");
        std::fs::write(&path, &bytes).unwrap();
        let _ = h.run("importlist", json!({"path": path.to_string_lossy(), "dry_run": true}));
    }
    assert_eq!(h.doc(), before);
    // A cell in the last corner of a sheet costs no more than any other.
    import_file(&mut h, "far.xlsx", &xlsx::zip(&far, None), None).unwrap();
    let words = "w".repeat(100_000);
    let r = import(&mut h, &format!("Tag,Description\nK7,{words}\n"), json!({})).unwrap();
    assert_eq!(r["counts"]["cells"], 1, "a cell too long is said, and its row goes in");
}

#[test]
fn a_long_list_takes_time_in_step_with_its_length() {
    let time = |n: usize| {
        let rows: String = (1..=n).map(|i| format!("M{i},Motor {i},+HALL{},Acme,motor3,4 kW\n", i % 40)).collect();
        let mut h = H::new(14);
        let start = std::time::Instant::now();
        let r = import(&mut h, &format!("Tag,Description,Location,Manufacturer,Type,Power\n{rows}"), json!({})).unwrap();
        assert_eq!(r["counts"]["new"], n);
        start.elapsed()
    };
    let channels = |n: usize| {
        let rows: String = (0..n).map(|i| format!("A{},{},{},DI,B{i},Signal {i},Var_{i}\n", i / 256 + 1, i / 16 % 16 + 1, i % 16)).collect();
        let nodes: String = (0..n.div_ceil(256)).map(|i| format!("A{},,,CPU,,,\n", i + 1)).collect();
        let mut h = H::new(15);
        let start = std::time::Instant::now();
        let list = format!("Node,Slot,Channel,PLC type,Tag,Description,PLC variable\n{nodes}{rows}");
        let r = import(&mut h, &list, json!({"kind": "io"})).unwrap();
        assert_eq!((r["counts"]["new"].as_u64(), r["counts"]["cells"].as_u64()), (Some((n + n.div_ceil(256)) as u64), Some(0)));
        start.elapsed()
    };
    time(100);
    for (what, time) in [("devices", &time as &dyn Fn(usize) -> std::time::Duration), ("channels", &channels)] {
        let (short, long) = (time(1_000), time(5_000));
        println!("{what}: 1000 rows {short:?}, 5000 rows {long:?}");
        assert!(long < short * 12, "{what}: five times the rows took {long:?} after {short:?}");
    }
}
