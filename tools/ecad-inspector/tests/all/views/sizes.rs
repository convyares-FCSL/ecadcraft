//! What a file is made of: the sizes are the file's to the byte, every kind of record is counted, and a damaged file shows
//! what reads and says what does not.

use std::path::Path;
use std::time::Duration;

use ecad_file::schema::{BranchId, CHUNKS, NAMES, TRANSACTIONS};
use ecad_file::{Store, journal};
use ecad_inspector::sizes::{self, FREE, INDEX, Kind, Sizes, UNREACHED};
use ecad_inspector::source::{FileSource, Source};
use ecad_model::{Author, ObjectRef, Op};
use redb::ReadableTable;
use serde_json::{Value, json};

use crate::common::*;

fn of(path: &Path) -> Sizes {
    sizes::of_file(path, true, &|| false).unwrap().unwrap()
}

fn kind<'a>(s: &'a Sizes, name: &str) -> &'a Kind {
    s.kinds.iter().find(|k| k.name == name).unwrap_or_else(|| panic!("no {name}: {s:#?}"))
}

/// The kinds are the file, the largest first, and the parts are the steps and the snapshots.
fn adds_up(s: &Sizes, path: &Path) {
    assert_eq!(s.file, std::fs::metadata(path).unwrap().len());
    assert_eq!(s.kinds.iter().map(|k| k.stored).sum::<u64>(), s.file, "{s:#?}");
    assert!(s.kinds.is_sorted_by(|a, b| a.stored >= b.stored), "{s:#?}");
    assert_eq!(s.kinds.iter().filter_map(|k| k.json).sum::<u64>(), s.json);
}

/// A history of 90 steps, the first 64 of them in a block, with a picture.
fn project(dir: &TempDir) -> std::path::PathBuf {
    let mut l = history();
    while l.head() < 90 {
        let key = format!("note{}", l.head());
        let op = Op::SetProperty { object: ObjectRef::Project, key: key.as_str().into(), before: None, after: Some("x".into()) };
        l.commit(Author::User, "Note", vec![op]).unwrap();
    }
    let path = written(dir, &l);
    let mut w = Store::open(&path, true).unwrap().writer().unwrap();
    w.put_asset("image/png", b"not much of a picture").unwrap();
    w.commit().unwrap();
    path
}

#[test]
fn the_sizes_add_up_to_the_file_and_count_every_record() {
    let dir = TempDir::new("sizes");
    let path = project(&dir);
    let s = of(&path);
    adds_up(&s, &path);
    assert!(s.not_read.is_empty() && s.journal.is_none(), "{s:#?}");

    // The records one by one, as the row views read them.
    let r = Store::open(&path, false).unwrap().reader().unwrap();
    let (mut keys, mut stored, mut json) = (0, std::collections::BTreeMap::new(), 0);
    r.raw_rows(|table, key, value| {
        keys += key.len() as u64;
        *stored.entry(table).or_insert(0) += value.len() as u64;
        let names = ecad_inspector::text::names_of(&r, table, key);
        let (_, decoded) = ecad_inspector::text::decode_raw(table, key, value, &names).unwrap();
        json += match table {
            "names" | "assets" => 0,
            "transactions" if decoded["steps"].is_array() => decoded["steps"].as_array().unwrap().iter().map(|s| s["record"].to_string().len()).sum(),
            "transactions" => decoded["record"].to_string().len(),
            _ => decoded.to_string().len(),
        };
        Ok(())
    })
    .unwrap();
    assert_eq!(s.json, json as u64);
    let stats = r.stats().unwrap();
    let rows = |t: &str| stats.iter().find(|s| s.name == t).unwrap().rows;
    let names = r.names(BranchId::main_of(PROJECT.0)).unwrap().len();
    for (table, name, count) in [
        ("transactions", "Steps of the history", 90),
        ("chunks", "Pieces of snapshots", rows("chunks")),
        ("versions", "List of versions and snapshots", rows("versions")),
        ("names", "Names and sessions the steps use", (names.0 + names.1) as u64),
        ("assets", "Pictures and other files", 1),
        ("branches", "Branches", 1),
        ("meta", "Facts about the file", rows("meta")),
    ] {
        let k = kind(&s, name);
        assert_eq!((k.count, k.stored), (Some(count), stored[table]), "{name}");
    }
    // The database's own count of the rows and pages says the same.
    assert_eq!(stats.iter().map(|t| t.stored_bytes).sum::<u64>(), keys + stored.values().sum::<u64>());
    assert_eq!(kind(&s, INDEX).stored, keys + stats.iter().map(|t| t.metadata_bytes).sum::<u64>());
    assert!(kind(&s, FREE).stored >= stats.iter().map(|t| t.fragmented_bytes).sum::<u64>());

    // By op and kind of object: the same again.
    for (part, name) in [("history ", "Steps of the history"), ("snapshot ", "Pieces of snapshots")] {
        let parts = || s.parts.iter().filter(|(k, _)| k.starts_with(part)).map(|(_, p)| p);
        assert_eq!(Some(parts().map(|p| p.json).sum()), kind(&s, name).json);
        assert!((parts().map(|p| p.stored).sum::<f64>() - kind(&s, name).stored as f64).abs() < 1.0);
    }
    assert_eq!(s.parts["history record"].count, 90);
    let o = path.to_str().unwrap();
    let text = run(&[o, "sizes"]).unwrap();
    assert!(text.contains("Steps of the history") && text.contains(&s.file.to_string()) && !text.contains("history record"), "{text}");
}

/// The page asks for the sizes until they are there, and nothing works them out before.
#[test]
fn the_page_gets_the_sizes_and_each_row_says_its_own_two() {
    let dir = TempDir::new("sizes-page");
    let path = project(&dir);
    for f in [FileSource::from_path(&path), FileSource::from_bytes("p.ecadproj", std::fs::read(&path).unwrap())] {
        let s = Some(&f as &dyn Source);
        let mut got = ask(s, json!({"op": "sizes"}))["ok"].clone();
        assert_eq!(got["state"], "running", "it starts when it is asked for");
        for _ in 0..3_000 {
            if got["state"] != "running" {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
            got = ask(s, json!({"op": "sizes"}))["ok"].clone();
        }
        assert_eq!(got["state"], "done", "{got}");
        let want = of(&path);
        assert_eq!((got["file"].as_u64(), got["json"].as_u64()), (Some(want.file), Some(want.json)));
        assert_eq!(got["kinds"].as_array().unwrap().len(), want.kinds.len());

        let rows = ask(s, json!({"op": "rows", "table": "transactions"}))["ok"]["rows"].clone();
        for row in [&rows[0], &rows[1]] {
            let view = |form: &str| ask(s, json!({"op": "row", "table": "transactions", "key": row["key"], "form": form}))["ok"].clone();
            let (raw, readable) = (view("raw"), view("readable"));
            assert_eq!((&raw["size"], &raw["json_size"]), (&readable["size"], &readable["json_size"]));
            assert!(raw["json_size"].as_u64() > raw["size"].as_u64(), "{raw}");
        }
        let log = ask(s, json!({"op": "log", "count": 90, "detail": true}))["ok"]["rows"].clone();
        let steps = log.as_array().unwrap();
        assert!(steps.iter().all(|r| r["json_size"] == r["record"].to_string().len()), "{log}");
        // The shares of the block's steps are the block.
        let shares: u64 = steps.iter().filter(|r| !r["block"].is_null()).map(|r| r["size"].as_u64().unwrap()).sum();
        assert!(shares.abs_diff(rows[0]["size"].as_u64().unwrap()) <= 32, "{shares}");
    }
}

#[test]
fn the_recovery_journal_is_counted_beside_the_file() {
    let dir = TempDir::new("sizes-journal");
    let path = project(&dir);
    let main = BranchId::main_of(PROJECT.0);
    let mut l = ecad_file::Project::open(Store::open(&path, false).unwrap(), 5, "tests").unwrap().ledger;
    let (names, chain) = {
        let r = Store::open(&path, false).unwrap().reader().unwrap();
        (r.names(main).unwrap(), r.chain(main, 90).unwrap().unwrap())
    };
    for i in 0..3 {
        let op = Op::SetProperty { object: ObjectRef::Project, key: format!("late{i}").as_str().into(), before: None, after: Some("y".into()) };
        l.commit(Author::User, "Late", vec![op]).unwrap();
    }
    let header = journal::Header { project: PROJECT, branch: main.0, base_seq: 90, base_chain: chain };
    let beside = journal::beside(&path);
    let late: Vec<_> = l.log().iter().filter(|t| t.seq > 90).cloned().collect();
    journal::Writer::create(&beside, &header, names).unwrap().append(&late).unwrap();

    let s = of(&path);
    adds_up(&s, &path);
    let f = FileSource::from_path(&path);
    let src = Some(&f as &dyn Source);
    let rows = ask(src, json!({"op": "rows", "table": "journal"}))["ok"]["rows"].clone();
    let rows = rows.as_array().unwrap();
    let journal = s.journal.unwrap();
    assert_eq!((journal.steps, rows.len(), journal.stored), (3, 3, std::fs::metadata(&beside).unwrap().len()));
    assert_eq!(ask(src, json!({"op": "tables"}))["ok"]["journal"]["rows"], 3);
    let view = |key: &Value, form: &str| ask(src, json!({"op": "row", "table": "journal", "key": key, "form": form}))["ok"].clone();
    let mut json = 0;
    for (row, tx) in rows.iter().zip(&late) {
        let (raw, readable) = (view(&row["key"], "raw"), view(&row["key"], "readable"));
        assert_eq!(ecad_file::record::decode_tx(&readable["decoded"]["record"]).unwrap(), ecad_file::record::recorded(tx).unwrap());
        assert_eq!((&raw["size"], &raw["json_size"]), (&readable["size"], &readable["json_size"]));
        assert_eq!(raw["size"], unhex(raw["hex"].as_str().unwrap()).len());
        json += raw["json_size"].as_u64().unwrap();
    }
    assert_eq!(json, journal.json);

    // A damaged second step: the first is still counted.
    let mut bytes = std::fs::read(&beside).unwrap();
    let at = bytes.len() - rows[2]["size"].as_u64().unwrap() as usize - 1;
    bytes[at] ^= 1;
    std::fs::write(&beside, bytes).unwrap();
    let s = of(&path);
    assert_eq!(s.journal.as_ref().unwrap().steps, 1);
    assert!(s.not_read.iter().any(|t| t.contains("recovery journal from transaction 92")), "{s:#?}");
}

#[test]
fn a_damaged_file_shows_what_reads_and_says_what_does_not() {
    let dir = TempDir::new("sizes-damage");
    let path = project(&dir);
    let good = of(&path);
    let bytes = std::fs::read(&path).unwrap();

    // Damaged rows: the block of steps and a piece of a snapshot.
    let db = redb::Database::open(&path).unwrap();
    let w = db.begin_write().unwrap();
    {
        let mut t = w.open_table(TRANSACTIONS).unwrap();
        let (k, mut v) = t.iter().unwrap().next().unwrap().map(|(k, v)| (k.value(), v.value().to_vec())).unwrap();
        *v.last_mut().unwrap() ^= 1;
        t.insert(k, v.as_slice()).unwrap();
        let mut t = w.open_table(CHUNKS).unwrap();
        let (k, mut v) = t.iter().unwrap().next().unwrap().map(|(k, v)| (k.value(), v.value().to_vec())).unwrap();
        *v.last_mut().unwrap() ^= 1;
        t.insert(k, v.as_slice()).unwrap();
    }
    w.commit().unwrap();
    drop(db);
    let s = of(&path);
    adds_up(&s, &path);
    let steps = kind(&s, "Steps of the history");
    let whole = kind(&good, "Steps of the history");
    assert_eq!((steps.count, steps.stored), (whole.count, whole.stored));
    assert!(steps.json.unwrap() > 0 && steps.json < whole.json);
    assert_eq!(s.not_read.len(), 2, "{s:#?}");
    assert!(s.not_read[0].starts_with("Steps 1 to 64 of main: ") && s.not_read[1].starts_with("Piece "), "{s:#?}");

    // The names of the branch gone: its steps are counted, and one line says why no more is known.
    std::fs::write(&path, &bytes).unwrap();
    let db = redb::Database::open(&path).unwrap();
    let w = db.begin_write().unwrap();
    w.open_table(NAMES).unwrap().retain(|_, _| false).unwrap();
    w.commit().unwrap();
    drop(db);
    let s = of(&path);
    adds_up(&s, &path);
    assert_eq!((kind(&s, "Steps of the history").count, s.not_read.len()), (Some(90), 1), "{s:#?}");
    assert!(s.not_read[0].starts_with("90 steps of main: the names"), "{s:#?}");

    // Damaged pages, wherever they are: the sizes still add up, and rows that are missing are never kept quiet.
    let mut lost = 0;
    for at in (4096..bytes.len()).step_by(4096) {
        let mut b = bytes.clone();
        b[at..at + 64].fill(0xA5);
        std::fs::write(&path, &b).unwrap();
        let Ok(Some(s)) = sizes::of_file(&path, false, &|| false) else { continue };
        adds_up(&s, &path);
        let counts = |s: &Sizes| {
            let mut all: Vec<_> = s.kinds.iter().filter(|k| k.count.is_some()).map(|k| (k.name, k.count, k.json)).collect();
            all.sort();
            all
        };
        if counts(&s) != counts(&good) {
            lost += 1;
            assert!(!s.not_read.is_empty(), "page at {at}: {s:#?}");
        }
        assert!(!s.kinds.iter().any(|k| k.name == UNREACHED) || !s.not_read.is_empty());
    }
    assert!(lost > 0, "some page held rows");
}
