//! The library file inside the program, held to the text it was made of.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use ecad_library::contents::Symbol;
use ecad_library::disk::Disk;
use ecad_library::file::Work;
use ecad_library::findings::Finding;
use ecad_library::source::Opened;
use ecad_library::{ISO, NO_REGISTRY, With, check, source};

fn folder(name: &str) -> Disk {
    Disk::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../library").join(name)).unwrap()
}

/// Each file opens and reads whole, with nothing wrong in it, and says what its text in `library/` says.
#[test]
fn the_files_in_the_program_say_what_their_text_says() {
    let mut text = ["iso", "base"].map(|n| source::read(&folder(n)));
    let mut file: Vec<_> = ecad_iso::libraries().unwrap().iter().map(|l| l.read()).collect();
    for all in [&mut text[..], &mut file[..]] {
        check(all, &With::default());
        let found = all.iter().flat_map(|l| l.findings.kept()).filter(|f| f.what != NO_REGISTRY);
        assert_eq!(found.collect::<Vec<_>>(), Vec::<&Finding>::new());
    }
    for (text, file) in text.iter().zip(&file) {
        let values = |l: &Opened| l.contents.defaults.iter().map(|d| d.is.key.clone()).collect::<BTreeSet<_>>();
        assert!(!values(text).is_empty());
        assert_eq!(values(file), values(text));
        assert_eq!(file.contents.header, text.contents.header);
    }
    let rows = |l: &Opened| {
        let c = &l.contents;
        let mut all = Vec::new();
        all.extend(c.connector_families.iter().map(|f| format!("{:?}", f.is)));
        all.extend(c.supplies.iter().map(|s| format!("{:?}", s.is)));
        all.extend(c.potentials.iter().map(|p| format!("{:?}", p.is)));
        all.extend(c.conductor_colours.iter().map(|c| format!("{:?}", c.is)));
        all.extend(c.core_schemes.iter().map(|s| format!("{:?}", s.is)));
        all.extend(c.wire_sizes.iter().map(|s| format!("{:?}", s.is)));
        all.extend(c.channel_points.iter().map(|p| format!("{:?}", p.is)));
        all.extend(c.papers.iter().map(|p| format!("{:?}", p.is)));
        all
    };
    for (text, file) in text.iter().zip(&file) {
        assert!(rows(text).len() > 9);
        assert_eq!(rows(file), rows(text), "the rows stand in one order in both");
    }
    let [text, _] = text;
    let file = file.swap_remove(0);
    let types = |l: &Opened| l.contents.terminal_types.iter().map(|t| (t.is.key.clone(), t.is.clone())).collect::<BTreeMap<_, _>>();
    assert_eq!(types(&file), types(&text));
    let listed: BTreeMap<_, _> = ecad_iso::terminal_types().iter().map(|t| (t.key.clone(), t.clone())).collect();
    assert_eq!(listed, types(&text));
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
    for s in source::read(&folder("iso")).contents.symbols {
        let group = <ecad_model::SymbolFamily as ecad_model::Word>::word(s.is.about.group);
        assert_eq!(&*s.file, format!("symbols/{group}/{}.toml", s.is.about.key));
    }
}

/// What a file of values says, in lines: `5` and `5.0` are one number.
fn said(value: toml::Value) -> Vec<String> {
    match value {
        toml::Value::Table(t) => t.into_iter().flat_map(|(k, v)| said(v).into_iter().map(move |l| format!("{k}: {l}"))).collect(),
        toml::Value::Integer(x) => vec![format!("{:?}", x as f64)],
        toml::Value::Float(x) => vec![format!("{x:?}")],
        other => vec![format!("{other:?}")],
    }
}

/// The values read as text are those of the folders, and the nearest layer stands first.
#[test]
fn the_default_values_are_those_of_the_folders() {
    let read = ecad_iso::values();
    assert_eq!(read.iter().map(|(name, _)| *name).collect::<Vec<_>>(), ["library/iso/defaults.toml", "library/base/defaults.toml"]);
    for (name, text) in read {
        let of_folder = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").join(name)).unwrap();
        assert_eq!(said(text.parse::<toml::Table>().unwrap().into()), said(of_folder.parse::<toml::Table>().unwrap().into()), "{name}");
    }
}

/// The types of terminal stand in the order a list shows them, each with a place of its own.
#[test]
fn the_terminal_types_stand_in_their_order() {
    let order: Vec<_> = ecad_iso::terminal_types().iter().map(|t| t.order.map(usize::from)).collect();
    assert_eq!(order, (1..=order.len()).map(Some).collect::<Vec<_>>());
}

/// The colours, the potentials, the papers and the reports that the model reads from the text by itself are those of the library files.
#[test]
fn the_model_reads_its_lists_as_the_library_does() {
    use ecad_model::connectivity::potential_names;
    use ecad_model::geometry::colour::{COLOURS, ConductorColour, load};
    let [iso, base] = ecad_iso::libraries().unwrap() else { panic!("there are two libraries") };
    let (colours, findings) = base.conductor_colours().unwrap();
    assert!(findings.kept().is_empty());
    let mut of_model = load(COLOURS).to_vec();
    of_model.sort_by_key(|r| r.colour.map(ConductorColour::key));
    assert_eq!(colours.into_iter().map(|c| c.is).collect::<Vec<_>>(), of_model);
    let (potentials, findings) = iso.potentials().unwrap();
    assert!(findings.kept().is_empty());
    assert_eq!(potentials.into_iter().map(|p| p.is).collect::<Vec<_>>(), potential_names::table());
    let (papers, findings) = base.papers().unwrap();
    assert!(findings.kept().is_empty());
    let mut of_model = ecad_model::document::papers::papers().to_vec();
    of_model.sort_by(|a, b| a.name.cmp(&b.name));
    let mut papers: Vec<_> = papers.into_iter().map(|p| p.is).collect();
    papers.sort_by(|a, b| a.name.cmp(&b.name));
    assert_eq!(papers, of_model);
    // The program has each report of the folder, as the folder says it, and none beside them.
    let read = source::read(&folder("base"));
    let kept = read.contents.kept.iter().filter(|k| k.file.starts_with("reports/"));
    let mut reports: Vec<_> = kept.map(|k| ecad_model::objects::shipped_reports::read(&k.is.text).unwrap()).collect();
    reports.sort_by_key(|r| r.order);
    let of_model = ecad_model::objects::shipped_reports::shipped();
    assert_eq!(reports, of_model.iter().map(|(_, r)| r.clone()).collect::<Vec<_>>());
    assert_eq!(reports.len(), ecad_model::objects::shipped_reports::KEYS.len());
}

/// A symbol is written from what it is, not from its file: each built-in one comes back as it was, also one that draws itself.
#[test]
fn every_symbol_can_be_written_from_its_definition() {
    for about in ecad_iso::symbols() {
        let s = ecad_iso::symbol(&about.key).unwrap().unwrap();
        let made = Symbol::of(&s.about, &s.definition).unwrap_or_else(|e| panic!("{}: {e}", about.key));
        assert_eq!((&made.about, &made.definition), (&s.about, &s.definition), "{}", about.key);
    }
}
