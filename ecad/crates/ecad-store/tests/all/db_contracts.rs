//! The database handle on a file: opened for writing and closed without a write, the file is untouched (not its
//! bytes, not its modified time); the first write opens it for writing and lands.

use std::path::PathBuf;

use ecad_store::db::Database;
use redb::TableDefinition;

const T: TableDefinition<&str, &str> = TableDefinition::new("t");

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ecad-store-db-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("f.redb")
}

fn put(db: &Database, k: &str, v: &str) {
    let w = db.write().unwrap();
    w.open_table(T).unwrap().insert(k, v).unwrap();
    w.commit().unwrap();
}

#[test]
fn opening_for_writing_and_closing_without_a_write_leaves_the_file_untouched() {
    let path = temp("untouched");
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
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}
