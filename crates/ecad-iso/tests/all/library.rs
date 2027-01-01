//! The library file inside the program, held to the text it was made of.

use std::collections::BTreeMap;
use std::path::Path;

use ecad_library::contents::Symbol;
use ecad_library::disk::Disk;
use ecad_library::file::Work;
use ecad_library::{ISO, With, check, source};

/// The file opens and reads whole, with nothing wrong in it, and says what the text in `library/iso` says.
#[test]
fn the_file_in_the_program_says_what_its_text_says() {
    let folder = Disk::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../library/iso")).unwrap();
    let mut both = [source::read(&folder), ecad_iso::library().unwrap().read()];
    for one in &mut both {
        check(std::slice::from_mut(one), &With::default());
        assert_eq!(one.findings.kept(), []);
    }
    let [text, file] = both;
    assert_eq!(file.contents.header, text.contents.header);
    assert_eq!(file.contents.header.unwrap().id, ISO);
    let by_key = |all: Vec<ecad_library::contents::Placed<Symbol>>| -> BTreeMap<String, Symbol> {
        all.into_iter().map(|s| (s.is.about.key.clone(), s.is)).collect()
    };
    let (text, file) = (by_key(text.contents.symbols), by_key(file.contents.symbols));
    assert!(!text.is_empty());
    assert_eq!(file.keys().collect::<Vec<_>>(), text.keys().collect::<Vec<_>>());
    for (key, s) in &text {
        assert_eq!(&file[key], s, "{key}");
        assert!(!s.definition.graphics.is_empty() && s.definition.origin.is_none(), "{key}");
    }
}

/// The list and each symbol read alone say the same as the library read whole.
#[test]
fn every_symbol_is_listed_and_reads_alone() {
    let whole = ecad_iso::library().unwrap().read().contents.symbols;
    let list = ecad_iso::symbols();
    assert_eq!(list.len(), whole.len());
    for about in list {
        let alone = ecad_iso::symbol(&about.key).unwrap().unwrap();
        assert_eq!(&alone.about, about);
        assert_eq!(alone, whole.iter().find(|s| s.is.about.key == about.key).unwrap().is, "{}", about.key);
    }
    assert!(ecad_iso::symbol("no_such_symbol").unwrap().is_none());
}

/// Opening reads no symbol.
#[test]
fn opening_the_library_reads_nothing_of_its_symbols() {
    let fresh = ecad_library::file::LibraryFile::in_program(include_bytes!(concat!(env!("OUT_DIR"), "/iso.ecadlib"))).unwrap();
    assert_eq!((fresh.header().id, fresh.work()), (ISO, Work::default()));
}

/// Each file stands in the folder of its group.
#[test]
fn every_file_stands_in_the_folder_of_its_group() {
    let folder = Disk::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../library/iso")).unwrap();
    for s in source::read(&folder).contents.symbols {
        let group = <ecad_model::SymbolFamily as ecad_model::Word>::word(s.is.about.group);
        assert_eq!(&*s.file, format!("symbols/{group}/{}.toml", s.is.about.key));
    }
}
