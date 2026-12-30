//! A file of any other record version is refused in one sentence that says which it is, and is left as it was;
//! "damaged" is said only of a file of this build's version.

use crate::common::*;
use crate::container::files::{TempDir, craft_head_record, deep};
use ecad_file::ReadOnly;
use ecad_file::SCHEMA_VERSION;
use ecad_file::disk::DiskProject;
use ecad_file::schema::META;

/// A saved project at `p` whose `schema_version` meta is `version`.
fn with_version(p: &std::path::Path, version: u64) {
    let mut f = fixture();
    let (d, _) = DiskProject::create(p, PROJECT, &mut f.ledger, None, None, WRITER).unwrap();
    drop(d);
    let db = redb::Database::open(p).unwrap();
    let w = db.begin_write().unwrap();
    w.open_table(META).unwrap().insert("schema_version", version.to_string().as_bytes()).unwrap();
    w.commit().unwrap();
}

/// The version is read before anything else of the file: what this build cannot read in it (its `meta.cache` in another
/// shape) is never called damage.
#[test]
fn a_file_of_another_version_is_refused_in_one_sentence_and_left_untouched() {
    for (file, age) in [(1, "an older"), (SCHEMA_VERSION - 1, "an older"), (SCHEMA_VERSION + 1, "a newer")] {
        for cache in [None, Some(br#"{"revision":{"every":64}}"#.as_slice())] {
            let dir = TempDir::new("format-other");
            let p = dir.path("p.ecadproj");
            with_version(&p, file);
            if let Some(cache) = cache {
                let db = redb::Database::open(&p).unwrap();
                let w = db.begin_write().unwrap();
                w.open_table(META).unwrap().insert("cache", cache).unwrap();
                w.commit().unwrap();
            }
            let bytes = std::fs::read(&p).unwrap();
            let modified = std::fs::metadata(&p).unwrap().modified().unwrap();
            let want = format!(
                "could not open {}: it was saved by {age} ECAD in file version {file}, and this ECAD opens only file version {SCHEMA_VERSION}",
                p.display()
            );
            for open in [DiskProject::open, DiskProject::open_read_only] {
                match open(&p, SEED ^ 1, WRITER) {
                    Ok(o) => panic!("a file of version {file} opened: {}", o.report.describe()),
                    Err(e) => assert_eq!(e.to_string(), want),
                }
            }
            assert!(std::fs::read(&p).unwrap() == bytes, "the bytes are kept");
            assert_eq!(std::fs::metadata(&p).unwrap().modified().unwrap(), modified, "the modified time is kept");
            assert!(!p.with_extension("ecad.lock").exists(), "no writer lock is left beside it");
        }
    }
}

#[test]
fn a_file_of_this_version_with_a_broken_record_is_damaged() {
    let dir = TempDir::new("d2-damage");
    let (p, reference) = deep(&dir, 20);
    craft_head_record(&p, reference.head(), |v| v.stack_cap = 2);
    let o = DiskProject::open(&p, SEED ^ 1, WRITER).unwrap();
    assert!(o.report.damage.is_some());
    assert_eq!(o.project.read_only(), Some(&ReadOnly::Damaged));
    assert!(!o.project.read_only().unwrap().to_string().contains("file version"));
}

#[test]
fn a_file_without_a_schema_version_is_refused() {
    let dir = TempDir::new("d2-noversion");
    let p = dir.path("p.ecadproj");
    with_version(&p, 0);
    assert!(DiskProject::open(&p, SEED ^ 1, WRITER).is_err());
}

/// A row with a field this build does not know, in a file of this build's version, is damage.
#[test]
fn a_row_with_an_unknown_field_is_damage() {
    let dir = TempDir::new("format-unknown-field");
    let p = dir.path("p.ecadproj");
    with_version(&p, SCHEMA_VERSION);
    {
        let db = redb::Database::open(&p).unwrap();
        let w = db.begin_write().unwrap();
        {
            let mut t = w.open_table(ecad_file::schema::VERSIONS).unwrap();
            let rows: Vec<(Vec<u8>, Vec<u8>)> =
                redb::ReadableTable::iter(&t).unwrap().map(|r| r.unwrap()).map(|(k, v)| (k.value().to_vec(), v.value().to_vec())).collect();
            assert!(!rows.is_empty());
            for (k, v) in rows {
                let mut row: serde_json::Value = serde_json::from_slice(&v).unwrap();
                row["no_such_field"] = 1.into();
                t.insert(k.as_slice(), serde_json::to_vec(&row).unwrap().as_slice()).unwrap();
            }
        }
        w.commit().unwrap();
    }
    let said = match DiskProject::open(&p, SEED ^ 1, WRITER) {
        Ok(o) => o.project.read_only().map(ToString::to_string).unwrap_or_default(),
        Err(e) => e.to_string(),
    };
    assert!(said.contains("damaged") && !said.contains("file version"), "{said}");
}

/// A file that came under the name meanwhile is left as it is, and nothing is left beside it.
#[test]
fn a_new_project_replaces_no_file() {
    let dir = TempDir::new("name-taken");
    let p = dir.path("Untitled.ecadproj");
    std::fs::write(&p, b"somebody else's").unwrap();
    let mut f = fixture();
    let refused = DiskProject::create_new(&p, PROJECT, &mut f.ledger, None, WRITER).err();
    assert!(matches!(refused, Some(ecad_file::disk::DiskError::NameTaken(_))), "{refused:?}");
    assert_eq!(std::fs::read(&p).unwrap(), b"somebody else's");
    assert_eq!(std::fs::read_dir(p.parent().unwrap()).unwrap().count(), 1);
}
