//! The database handle on a file: opened for writing and closed without a write, the file is untouched (not its
//! bytes, not its modified time); the first write opens it for writing and lands.

use std::path::PathBuf;

use ecad_store::db::Database;
use redb::TableDefinition;

const T: TableDefinition<&str, &str> = TableDefinition::new("t");

/// A folder of its own for one test (removed when it is dropped) and the database file in it.
fn temp(name: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::Builder::new().prefix(&format!("ecad-store-db-{name}-")).tempdir().unwrap();
    let path = dir.path().join("f.redb");
    (dir, path)
}

fn put(db: &Database, k: &str, v: &str) {
    let w = db.write().unwrap();
    w.open_table(T).unwrap().insert(k, v).unwrap();
    w.commit().unwrap();
}

#[test]
fn opening_for_writing_and_closing_without_a_write_leaves_the_file_untouched() {
    let (_dir, path) = temp("untouched");
    put(&Database::create(&path).unwrap(), "a", "1");
    let stamp = || (std::fs::read(&path).unwrap(), std::fs::metadata(&path).unwrap().modified().unwrap());
    let before = stamp();
    std::thread::sleep(std::time::Duration::from_millis(1100));
    {
        let db = Database::open(&path, true).unwrap();
        assert!(db.writable(), "it may write");
        let r = db.read().unwrap();
        assert_eq!(r.open_table(T).unwrap().get("a").unwrap().map(|v| v.value().to_string()).as_deref(), Some("1"), "and reads");
    }
    assert!(stamp() == before, "opened for writing and closed: not a byte or the time changed");
    // The first write opens it for writing and lands.
    {
        let db = Database::open(&path, true).unwrap();
        put(&db, "b", "2");
        let r = db.read().unwrap();
        assert_eq!(r.open_table(T).unwrap().get("b").unwrap().map(|v| v.value().to_string()).as_deref(), Some("2"));
    }
    let db = Database::open(&path, false).unwrap();
    assert_eq!(db.read().unwrap().open_table(T).unwrap().get("b").unwrap().map(|v| v.value().to_string()).as_deref(), Some("2"), "kept");
    drop(db);
}

/// The file's handle changes at the first write and after a save; whoever reads meanwhile on another thread never
/// loses the view it holds.
#[test]
fn a_view_stays_good_while_another_thread_writes() {
    let (_dir, path) = temp("views");
    put(&Database::create(&path).unwrap(), "a", "1");
    let db = Database::open(&path, true).unwrap();
    std::thread::scope(|s| {
        let writes = s.spawn(|| {
            for _ in 0..20 {
                put(&db, "b", "2");
                db.settle();
            }
        });
        let mut reads = 0;
        while reads < 200 || !writes.is_finished() {
            let r = db.read().unwrap();
            std::thread::sleep(std::time::Duration::from_micros(200));
            // Another view while the first is held, as a read that asks for more does.
            let again = db.read().unwrap();
            for v in [&r, &again] {
                assert!(v.open_table(T).unwrap().get("a").unwrap().is_some());
            }
            reads += 1;
        }
    });
}

/// Readers that never pause: between them a view is always open. A save is not refused, as a new reader goes after it.
#[test]
fn a_save_gets_its_turn_among_readers_that_never_pause() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;
    let (_dir, path) = temp("turns");
    put(&Database::create(&path).unwrap(), "a", "1");
    let db = Database::open(&path, true).unwrap();
    let done = AtomicBool::new(false);
    let saved = std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| {
                while !done.load(Ordering::Relaxed) {
                    let r = db.read().unwrap();
                    std::thread::sleep(Duration::from_millis(2));
                    let again = db.read().unwrap();
                    for v in [&r, &again] {
                        assert!(v.open_table(T).unwrap().get("a").unwrap().is_some());
                    }
                }
            });
        }
        // Caught, so that the readers stop when a save is refused.
        let saved = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            for _ in 0..5 {
                std::thread::sleep(Duration::from_millis(20));
                put(&db, "b", "2");
                db.settle();
            }
        }));
        done.store(true, Ordering::Relaxed);
        saved
    });
    assert!(saved.is_ok(), "a save was refused");
}

/// A read that failed makes the engine refuse the handle, and the file is opened again. Reading it does not write it
/// then either: it may be a damaged file, which is kept as it is.
#[cfg(unix)]
#[test]
fn a_file_opened_again_after_a_failed_read_is_not_written() {
    let (_dir, path) = temp("failed-read");
    put(&Database::create(&path).unwrap(), "a", "1");
    let whole = std::fs::read(&path).unwrap();
    let db = Database::open(&path, true).unwrap();
    std::fs::write(&path, &whole[..4096]).unwrap();
    assert!(db.read().is_err() || db.read().unwrap().open_table(T).is_err(), "the page is not there");
    std::fs::write(&path, &whole).unwrap();
    let r = db.read().unwrap();
    assert!(r.open_table(T).unwrap().get("a").unwrap().is_some(), "opened again");
    drop(r);
    assert!(std::fs::read(&path).unwrap() == whole, "not a byte changed");
    put(&db, "b", "2");
    assert!(db.read().unwrap().open_table(T).unwrap().get("b").unwrap().is_some(), "and it can still be written");
}
