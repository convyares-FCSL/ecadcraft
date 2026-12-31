//! The files of the built-in library as the crate hands them on.

use std::collections::BTreeSet;
use std::path::Path;

use ecad_library::ISO;

#[test]
fn every_file_reads_and_says_what_the_table_says() {
    assert_eq!((ISO.key, ISO.version), ("iso", 1));
    for s in ISO.symbols {
        let d = s.definition().unwrap();
        assert_eq!(d.name.as_str(), s.name, "{}", s.file);
        assert!(!d.graphics.is_empty() && d.origin.is_none(), "{}", s.file);
        let keys: BTreeSet<String> = d.connection_points.iter().map(|p| p.key.to_string()).collect();
        assert_eq!(keys.len(), d.connection_points.len(), "{}: a key twice", s.file);
        if let ecad_library::Unwired::AllBut(needed) = s.unwired {
            assert!(needed.iter().all(|n| keys.contains(*n)), "{}: needs_wire names a point it has not", s.file);
        }
    }
}

#[test]
fn every_file_stands_in_the_folder_of_its_group() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    for s in ISO.symbols {
        let group = <ecad_model::SymbolFamily as ecad_model::Word>::word(s.group);
        assert_eq!(s.file, format!("library/iso/symbols/{group}/{}.toml", s.key));
        assert!(root.join(s.file).is_file(), "{}", s.file);
    }
}
