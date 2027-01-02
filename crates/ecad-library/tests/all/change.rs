//! A library file that a person changes: what goes in, what gives way to it, and what stays as it was.

use ecad_library::contents::{About, Cells, Header, Symbol, Version, Written};
use ecad_library::file::{LibraryError, LibraryFile, Put, change, make};
use ecad_model::{Bulges, Definition, Graphic, Primitive, Pt};

use crate::common::example;
use crate::file::{WRITER, file_of};

fn version(text: &str) -> Version {
    Version::new(text).unwrap()
}

/// The first symbol of the library, called `key` and drawn with every kind of line.
fn drawn(file: &LibraryFile, key: &str, number: u32) -> Symbol {
    let first = file.symbols().unwrap().0.remove(0).key;
    let s = file.symbol(&first).unwrap().unwrap();
    let bulges = Bulges::from_values([0.0, 0.5, 0.0]);
    let corners = vec![Pt::new(0.0, 0.0), Pt::new(5.0, 0.0), Pt::new(5.0, 2.5)];
    let mut definition: Definition = s.definition;
    definition.graphics.extend(
        [
            Primitive::Arc { center: Pt::new(0.0, 1.25), radius: 2.5, start: 0.3, end: 1.7 },
            Primitive::Polyline { vertices: corners, closed: true, bulges },
            Primitive::Point { at: Pt::new(1.0, 1.0) },
        ]
        .map(Graphic::from),
    );
    let about = About { key: key.into(), number, ..s.about };
    Symbol::of(&about, &definition).unwrap()
}

fn put(path: &std::path::Path, all: Vec<Put>, to: &str) -> Result<(), LibraryError> {
    change(path, WRITER, |_| Ok((all, version(to))))
}

#[test]
fn a_symbol_goes_in_and_nothing_else_of_the_file_changes() {
    let dir = tempfile::tempdir().unwrap();
    let path = file_of(dir.path(), "a.ecadlib", &example());
    let before = LibraryFile::open(&path).unwrap();
    let (hashes, new) = (before.hashes().unwrap(), drawn(&before, "own", 0x4001));
    drop(before);
    put(&path, vec![Put::Symbol(Box::new(new.clone()))], "9.1").unwrap();
    let after = LibraryFile::open(&path).unwrap();
    assert_eq!(after.header().version, version("9.1"));
    assert_eq!(after.symbol("own").unwrap().unwrap().definition, new.definition, "arcs, bends and points too");
    let mut now = after.hashes().unwrap();
    assert!(now.remove("symbol/own").is_some());
    assert_eq!(now, hashes);

    // One of its key gives way to it, also from another group.
    let mut other = new.clone();
    other.about.version += 1;
    other.about.group = ecad_model::SymbolFamily::Sensors;
    let other = Symbol::of(&other.about, &other.definition).unwrap();
    put(&path, vec![Put::Symbol(Box::new(other.clone()))], "9.2").unwrap();
    let after = LibraryFile::open(&path).unwrap();
    assert_eq!(after.symbol("own").unwrap().unwrap().about, other.about);
    assert_eq!(after.hashes().unwrap().len(), hashes.len() + 1);
}

#[test]
fn a_type_of_cable_and_a_type_of_terminal_take_their_rows() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("new.ecadlib");
    let header = Header { version: version("1.0"), ..LibraryFile::open(&file_of(dir.path(), "a.ecadlib", &example())).unwrap().header().clone() };
    make(&path, &header, WRITER).unwrap();
    assert!(make(&path, &header, WRITER).unwrap_err().to_string().contains("already"));
    let cells = |all: &[(&str, &str)]| -> Cells { all.iter().map(|(k, v)| (k.to_string(), Written { text: v.to_string(), unit: None })).collect() };
    let cable = |cores| Put::CableType(cells(&[("key", "ex"), ("name", "Example cable"), ("cores", cores), ("size", "1.5")]));
    put(&path, vec![cable("3G"), Put::TerminalType(cells(&[("key", "two"), ("name", "Two"), ("levels", "1,2")]))], "1.1").unwrap();
    put(&path, vec![cable("4G")], "1.2").unwrap();
    let file = LibraryFile::open(&path).unwrap();
    let (cables, wrong) = file.cable_types().unwrap();
    assert!(wrong.kept().is_empty());
    assert_eq!(cables.iter().map(|c| c.fields["cores"].as_str()).collect::<Vec<_>>(), ["4G"]);
    assert_eq!(file.terminal_types().unwrap().0[0].levels, ["1", "2"]);

    // What can't be read is refused, and the file stays as it was.
    let bytes = std::fs::read(&path).unwrap();
    assert!(put(&path, vec![Put::CableType(cells(&[("key", "no name")]))], "1.3").is_err());
    let held = ecad_store::disk::WriterLock::try_acquire(&path, "somebody").unwrap();
    assert!(put(&path, vec![cable("5G")], "1.3").unwrap_err().to_string().contains("another process"));
    drop(held);
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
}
