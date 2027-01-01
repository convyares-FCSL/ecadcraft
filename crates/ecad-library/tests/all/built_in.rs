//! The files of the built-in library as the crate hands them on.

use std::path::Path;

use ecad_library::{ISO, With, check};

use crate::common::{disk, lines};

/// The checker reads the built-in library as it reads any other, and finds nothing. The table made by the build says the same.
#[test]
fn the_built_in_library_has_nothing_wrong_and_reads_as_the_table_says() {
    let folder = disk(&Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("library").join("iso"));
    let mut read = [ecad_library::source::read(&folder)];
    check(&mut read, &With::default());
    let [iso] = read;
    assert_eq!(lines(&iso), Vec::<String>::new());
    let header = iso.contents.header.unwrap();
    assert_eq!((header.short.as_str(), header.name.as_str(), header.id.0), (ISO.short, ISO.name, ISO.id));
    assert_eq!(header.version.to_string(), ISO.version);
    assert_eq!(iso.contents.symbols.len(), ISO.symbols.len());
    for s in ISO.symbols {
        let file = s.file.strip_prefix("library/iso/").unwrap();
        let of = &iso.contents.symbols.iter().find(|p| &*p.file == file).unwrap().is;
        let (of, definition) = (&of.about, &of.definition);
        assert_eq!((of.key.as_str(), of.number, of.version, of.group), (s.key, s.number, s.version, s.group), "{file}");
        assert_eq!((of.letter.as_str(), of.joins, of.poles.as_slice()), (s.letter, s.joins, s.poles), "{file}");
        assert_eq!(*definition, s.definition().unwrap(), "{file}");
        assert_eq!(definition.name.as_str(), s.name, "{file}");
        assert!(!definition.graphics.is_empty() && definition.origin.is_none(), "{file}");
    }
}

#[test]
fn every_file_stands_in_the_folder_of_its_group() {
    for s in ISO.symbols {
        let group = <ecad_model::SymbolFamily as ecad_model::Word>::word(s.group);
        assert_eq!(s.file, format!("library/iso/symbols/{group}/{}.toml", s.key));
    }
}
