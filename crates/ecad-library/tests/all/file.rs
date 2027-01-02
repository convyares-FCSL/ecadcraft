//! A library as one file: text to file to text, file to text to file, one thing read alone, and files that are damaged or something else.

use std::path::{Path, PathBuf};

use ecad_library::With;
use ecad_library::contents::Contents;
use ecad_library::file::{LibraryFile, Work, build};
use ecad_library::findings::Weight;
use ecad_library::source::Opened;
use ecad_model::{Ledger, ProjectId};

use crate::common::{Memory, PARTS, base, built_in, checked, disk, empty, example, header, iso, lines, symbol};

pub(crate) const WRITER: &str = "a test";
/// The start of a PNG and of a PDF, with something after it.
const PNG: &[u8] = b"\x89PNG\r\n\x1a\nnot a whole picture";
const PDF: &[u8] = b"%PDF-1.7 not a whole sheet, but the same words again and again, again and again, again and again";

fn read_one(folder: &Memory) -> Opened {
    checked(&[folder], &With::default()).remove(0)
}

/// The library `folder` as a file of the folder `dir`.
pub(crate) fn file_of(dir: &Path, name: &str, folder: &Memory) -> PathBuf {
    let path = dir.join(name);
    build(folder, &read_one(folder), &path, WRITER).unwrap();
    path
}

/// The made-up library with one of everything that no fields are agreed for.
const REPORT: &str = "format = 1\nkey = \"fuses\"\nname = \"The fuses\"  # kept as it is written\norder = 1\nin_release = true\n\n\
                      lists = \"fuses\"\ncolumns = [\"fuse\", \"location\"]\n";

/// A fuse bank and a switch 1-0-2, each drawn once.
const BANK: &str = r#"format = 1
key = "bank"
number = 0x2
version = 1
name = "Fuse bank"
group = "other"
letter = "F"
joins = "device"
repeat = { allowed = { fewest = 1, most = 12 }, count = 4, spacing = 10 }
contacts = { at = [60, 0], spacing = 10, worked_by = "turn" }
terminals = [
  { key = "1", label = "L", at = [0, 10] },
  { key = "2", at = [0, -5], more = "repeats" },
]
drawing = [
  { line = [0, 5, 0, -5], more = "repeats" },
  { line = [0, 5, 10, 5], more = "between" },
]

[works]
figures = { position_names = ["1", "0", "2"], rest = 1 }
kind = "selector"
ways = [{ closed_in = [0], points = ["c1-1", "c1-2"], pole = "no" }, { closed_in = [2], points = ["c2-1", "c2-2"], pole = "no" }]
"#;

fn whole_example() -> Memory {
    let mut l = example()
        .with("symbols/other/bank.toml", BANK)
        .with("wire_types.csv", WIRES)
        .with("cables.csv", CABLES)
        .with("snippets/ex_start.toml", "# Kept with its comments.\n[ex_scheme]\ncores = [\"BN\",   \"BU\"]\n")
        .with("papers.csv", "name,long (mm),short (mm),columns,rows,series,also,print_name,order\nEx 1,600,300,6,4,iso_a,Example,ex_1_300x600mm,1\n")
        .with("reports/fuses.toml", REPORT)
        .with("title_blocks/ex_a4.toml", TITLE_BLOCK);
    l.files.insert("images/relay.png".into(), PNG.to_vec());
    l.files.insert("images/sheets/relay.pdf".into(), PDF.to_vec());
    l
}

/// The lines of a text file that say something.
fn said(bytes: &[u8]) -> Vec<String> {
    let without = |l: &str| {
        let mut quoted = false;
        let end = l.char_indices().find(|(_, c)| {
            quoted ^= *c == '"';
            *c == '#' && !quoted
        });
        l.get(..end.map_or(l.len(), |(i, _)| i)).unwrap().trim_end().to_string()
    };
    String::from_utf8_lossy(bytes).lines().map(without).filter(|l| !l.is_empty()).collect()
}

/// The lists, which are written out in the program's own way.
const LISTS: [&str; 11] = [
    "terminal_types.csv",
    "connector_families.csv",
    "supplies.csv",
    "potentials.csv",
    "conductor_colours.csv",
    "core_schemes.csv",
    "wire_sizes.csv",
    "channel_points.csv",
    "papers.csv",
    "cables.csv",
    "wire_types.csv",
];

const WIRES: &str = "key,name,description,insulation,conductor_class,rated_voltage,max_temperature (°C),allowance (m),order\n\
    ex_wire,EX-V,Example wire,pvc,5,450/750 V,70,0.15,1\n";

const CABLES: &str = "key,name,name.german,manufacturer,manufacturer_part_no,cores,core_colours,shield,armoured,outer_diameter (mm),rated_voltage,rated_current (A)\n\
    ex_control,Control cable,Steuerleitung,Example Works,EX-C3,3G1.5,\"BN,BU,GN/YE\",overall,no,7.2,300/500 V,18\n";

const TITLE_BLOCK: &str = "format = 1\nkey = \"ex_a4\"\nname = \"Example A4\"\nframe = \"ex_a4\"\nsize = [190, 20.50]\n\
    items = [{ kind = \"line\", a = [0, 20.5], b = [190, 20.5] }]\n";

/// Whether two folders say the same, line for line, comments and blank lines apart. Names the first line that differs.
fn same_text(from: &Memory, back: &Memory) {
    let for_people = |name: &str| name.ends_with(".md");
    let names = |l: &Memory| l.files.keys().filter(|n| !for_people(n)).cloned().collect::<Vec<_>>();
    assert_eq!(names(from), names(back));
    for name in names(from) {
        let (a, b) = (&from.files[&name], &back.files[&name]);
        let agreed =
            name == "library.toml" || name == "defaults.toml" || LISTS.contains(&name.as_str()) || name.contains("symbols/") || name.contains("part");
        if !agreed {
            assert!(a == b, "{name} is not as it was read");
            continue;
        }
        let (a, b) = (said(a), said(b));
        let first = (0..a.len().max(b.len())).find(|i| a.get(*i) != b.get(*i));
        if let Some(i) = first {
            panic!("{name}, line {} that says something:\n  was  {:?}\n  is   {:?}", i + 1, a.get(i), b.get(i));
        }
    }
}

/// Everything of a library, without the places it was read from.
fn plain(mut c: Contents) -> Contents {
    fn at<T: Clone>(list: &mut [ecad_library::contents::Placed<T>], by: impl Fn(&T) -> String) {
        list.iter_mut().for_each(|p| {
            p.file = "".into();
            p.place = ecad_library::findings::Place::File;
        });
        list.sort_by_key(|p| by(&p.is));
    }
    at(&mut c.symbols, |s| s.about.key.clone());
    at(&mut c.terminal_types, |t| t.key.clone());
    at(&mut c.connector_families, |f| f.row.key.clone());
    at(&mut c.supplies, |s| s.row.key.clone());
    at(&mut c.potentials, |p| p.row.key.clone());
    at(&mut c.conductor_colours, |c| c.row.key.clone());
    at(&mut c.core_schemes, |s| s.row.key.clone());
    at(&mut c.wire_sizes, |s| s.row.key.clone());
    at(&mut c.channel_points, |p| p.row.key.clone());
    at(&mut c.papers, |p| p.row.key.clone());
    at(&mut c.parts, |p| format!("{:?}", p.line));
    at(&mut c.part_terminals, |t| format!("{:?}{:?}{}", t.manufacturer, t.manufacturer_part_no, t.terminal));
    at(&mut c.defaults, |d| d.key.clone());
    at(&mut c.others, |o| format!("{:?}", o.key));
    c.kept.sort_by(|a, b| a.file.cmp(&b.file));
    c.pictures.sort_by(|a, b| a.file.cmp(&b.file));
    c
}

fn round_trip(from: &Memory) {
    let dir = tempfile::tempdir().unwrap();
    let first = LibraryFile::open(&file_of(dir.path(), "a.ecadlib", from)).unwrap();
    let out = dir.path().join("out");
    assert_eq!(first.write_out(&out).unwrap().kept(), []);
    let back = disk(&out);
    same_text(from, &back);
    let again = LibraryFile::open(&file_of(dir.path(), "b.ecadlib", &back)).unwrap();
    assert_eq!(first.hashes().unwrap(), again.hashes().unwrap());
    // The checker finds the same in the file as in the folder, and takes the same out of it.
    let (of_folder, mut of_file) = (read_one(from), [first.read()]);
    ecad_library::check(&mut of_file, &With { built_in: built_in(), ..With::default() });
    let [of_file] = of_file;
    assert_eq!(of_file.contents.header, of_folder.contents.header);
    assert_eq!(plain(of_file.contents.clone()), plain(of_folder.contents.clone()));
    let without_people = |o: &Opened| lines(o).into_iter().filter(|l| !l.contains(".md")).count();
    assert_eq!(without_people(&of_file), without_people(&of_folder), "{:#?}\n{:#?}", lines(&of_file), lines(&of_folder));
}

#[test]
fn the_made_up_library_is_the_same_as_a_file_and_as_text_again() {
    round_trip(&whole_example());
}

#[test]
fn the_libraries_of_the_program_are_the_same_as_a_file_and_as_text_again() {
    round_trip(&iso());
    round_trip(&base());
}

/// A folder in another order, in other units and with other files gives the same library once it was written out.
#[test]
fn text_in_another_order_is_the_same_library() {
    let one = empty()
        .with("parts/z.csv", "manufacturer_part_no;width (in);note;manufacturer\nEX-2;0,5;\"a, \"\"b\"\"\";Example Works\n")
        .with("parts/a.csv", "manufacturer,manufacturer_part_no,width (mm),description.german,wide\nExample Works,EX-1,12.50 mm,Schütz,no\n,7,1,,\n")
        .with(
            "part_terminals/z.csv",
            "manufacturer_part_no,manufacturer,terminal\nEX-2,EXAMPLE WORKS,A1\nEX-2,Example Works,A2\nEX-9,Example Works,1\n",
        )
        .with("defaults.toml", "[styles.text.tag]\nheight = 3.0\n[values]\n\"symbol.coil.prefix\" = \"Q\"\n");
    let dir = tempfile::tempdir().unwrap();
    let file = LibraryFile::open(&file_of(dir.path(), "a.ecadlib", &one)).unwrap();
    let out = dir.path().join("out");
    file.write_out(&out).unwrap();
    let back = disk(&out);
    let text = |name: &str| String::from_utf8(back.files[name].clone()).unwrap();
    assert_eq!(
        text("parts/other.csv"),
        "manufacturer,manufacturer_part_no,description.german,width (mm),note\n,7,,1,\nExample Works,EX-1,Schütz,12.5,\n\
         Example Works,EX-2,,0.5 in,\"a, \"\"b\"\"\"\n"
    );
    assert_eq!(
        text("part_terminals/other.csv"),
        "manufacturer,manufacturer_part_no,terminal\nEXAMPLE WORKS,EX-2,A1\nExample Works,EX-2,A2\nExample Works,EX-9,1\n"
    );
    assert_eq!(text("defaults.toml"), "[values]\n\"symbol.coil.prefix\" = \"Q\"\n\n[styles.text.tag]\nheight = 3\n");
    let again = LibraryFile::open(&file_of(dir.path(), "b.ecadlib", &back)).unwrap();
    assert_eq!(file.hashes().unwrap(), again.hashes().unwrap());
}

/// `parts` parts with two terminals each, and as many symbols.
fn library(parts: u32) -> Memory {
    let (mut rows, mut of) = (String::from("manufacturer,manufacturer_part_no\n"), String::from("manufacturer,manufacturer_part_no,terminal\n"));
    for p in 0..parts {
        rows += &format!("Example Works,EX/{p}\n");
        of += &format!("Example Works,EX/{p},A1\nExample Works,EX/{p},A2\n");
    }
    let l = empty().with("parts/a.csv", &rows).with("part_terminals/a.csv", &of);
    (0..parts).fold(l, |l, n| l.with(&format!("symbols/other/s{n}.toml"), &symbol(&format!("s{n}"), n, &["1"], "")))
}

/// What is read is counted: one thing costs its own two rows however large the library is, and a list reads no drawing.
#[test]
fn one_thing_costs_its_own_rows() {
    let dir = tempfile::tempdir().unwrap();
    let cost = |parts: u32| {
        let path = file_of(dir.path(), &format!("{parts}.ecadlib"), &library(parts));
        let since = |f: &dyn Fn(&LibraryFile)| {
            let l = LibraryFile::open(&path).unwrap();
            f(&l);
            l.work()
        };
        let one = since(&|l| assert_eq!(l.symbol("s3").unwrap().unwrap().about.number, 3));
        let part = since(&|l| assert_eq!(l.part("EXAMPLE works", "ex/3", "").unwrap().unwrap().1.len(), 2));
        let none = since(&|l| assert!(l.symbol("s99999").unwrap().is_none() && l.part("Example Works", "EX", "").unwrap().is_none()));
        let list = since(&|l| assert_eq!(l.symbols().unwrap().0.len(), parts as usize));
        (one, part, none, list)
    };
    let (few, many) = (cost(5), cost(50));
    assert_eq!((few.0, few.1, few.2), (many.0, many.1, Work::default()));
    assert_eq!((few.0.listed, few.0.things, few.1.listed, few.1.things), (1, 1, 1, 1));
    assert_eq!(((few.3.listed, few.3.things), (many.3.listed, many.3.things)), ((5, 0), (50, 0)));
}

#[test]
fn a_library_in_the_program_is_read_from_its_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let path = file_of(dir.path(), "a.ecadlib", &example());
    let bytes: &'static [u8] = std::fs::read(&path).unwrap().leak();
    let (on_disk, l) = (LibraryFile::open(&path).unwrap(), LibraryFile::in_program(bytes).unwrap());
    assert_eq!((l.header(), l.work()), (on_disk.header(), Work::default()));
    assert_eq!(l.hashes().unwrap(), on_disk.hashes().unwrap());
    let (listed, findings) = l.symbols().unwrap();
    assert!(!listed.is_empty() && findings.kept().is_empty());
    for s in listed {
        assert_eq!(l.symbol(&s.key).unwrap().unwrap().about, s);
    }
}

#[test]
fn a_file_is_replaced_by_the_same_library_only() {
    let dir = tempfile::tempdir().unwrap();
    let path = file_of(dir.path(), "a.ecadlib", &example());
    let before = std::fs::read(&path).unwrap();
    let to = |l: &Memory, path: &Path| build(l, &read_one(l), path, WRITER).map_err(|e| e.to_string());
    assert_eq!(to(&empty(), &path).unwrap_err(), "the file that is there is another library, Example Works, and is not replaced");
    let text = dir.path().join("notes.txt");
    std::fs::write(&text, "words").unwrap();
    assert!(to(&example(), &text).unwrap_err().starts_with("the file that is there is not replaced: it is no library file"));
    let refused = Memory::default().with("library.toml", "format = 2");
    assert_eq!(to(&refused, &path).unwrap_err(), "the library is refused, so no file is made of it");
    let held = ecad_store::disk::WriterLock::try_acquire(&path, "somebody").unwrap();
    assert!(to(&example(), &path).unwrap_err().contains("another process"));
    drop(held);
    assert_eq!(std::fs::read(&path).unwrap(), before);
    to(&example().with("cables.csv", "key,name\nx,Example\n").with("glands.csv", "key\nx\n"), &path).unwrap();
    let hashes = LibraryFile::open(&path).unwrap().hashes().unwrap();
    assert!(hashes.contains_key("cable_type/x") && hashes.contains_key("file/glands.csv"));
    // Nothing of a refusal or of the lock stays behind.
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
    assert!(LibraryFile::open(&path).unwrap().write_out(dir.path()).unwrap_err().to_string().starts_with("the folder has something in it"));
}

#[test]
fn a_library_is_no_project_and_a_project_no_library() {
    let dir = tempfile::tempdir().unwrap();
    let library = file_of(dir.path(), "a.ecadlib", &example());
    let store = ecad_file::Store::open(&library, false).unwrap();
    let said = ecad_file::Project::open(store, 0, WRITER).map(|_| ()).unwrap_err().to_string();
    assert_eq!(said, "it is an ECAD library file, not an ECAD project file");
    let project = dir.path().join("a.ecadproj");
    let mut ledger = Ledger::new(7);
    drop(ecad_file::disk::DiskProject::create(&project, ProjectId(7), &mut ledger, None, None, WRITER).unwrap());
    assert_eq!(LibraryFile::open(&project).unwrap_err().to_string(), "it is an ECAD project file, not an ECAD library file");
}

/// Reads all that `bytes` give, and says whether something was wrong with them.
fn read_all(path: &Path, bytes: &[u8]) -> Result<Opened, String> {
    std::fs::write(path, bytes).unwrap();
    let l = LibraryFile::open(path).map_err(|e| e.to_string())?;
    let _ = (l.symbols(), l.symbol("flap_drive"), l.part("Example Works", "EX-R24", ""), l.hashes());
    Ok(l.read())
}

#[test]
fn a_file_that_is_no_library_is_refused_in_words() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("x.ecadlib");
    let sound = std::fs::read(file_of(dir.path(), "a.ecadlib", &example())).unwrap();
    let mut foreign: Vec<Vec<u8>> = vec![Vec::new(), b"key,name\n".to_vec(), PNG.repeat(1000), vec![0; 100_000], sound[..64].repeat(500)];
    foreign.extend([1, 100, 511, 4096].map(|n| sound[..n].to_vec()));
    for bytes in foreign {
        let said = read_all(&path, &bytes).map(|_| ()).unwrap_err();
        assert!(said.starts_with("it is no library file, or a damaged one: "), "{} bytes: {said}", bytes.len());
    }
    assert!(LibraryFile::open(&dir.path().join("none.ecadlib")).is_err());
    // Of another version.
    let db = ecad_store::db::Database::open(&path_with(&path, &sound), true).unwrap();
    let mut change = ecad_file::container::Change::of(&db).unwrap();
    change.put_meta("schema_version", &9.into()).unwrap();
    change.commit().unwrap();
    drop(db);
    let said = LibraryFile::open(&path).unwrap_err().to_string();
    assert_eq!(said, "it is a library in version 9, and this ECADCraft reads only version 1");
}

fn path_with(path: &Path, bytes: &[u8]) -> PathBuf {
    std::fs::write(path, bytes).unwrap();
    path.to_path_buf()
}

/// Bytes changed all over the file, and the file cut short: each time it is refused, or what differs from the sound library is named.
#[test]
fn a_damaged_file_says_what_is_lost() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("x.ecadlib");
    let sound = std::fs::read(file_of(dir.path(), "a.ecadlib", &whole_example())).unwrap();
    let whole = plain(read_all(&path, &sound).unwrap().contents);
    let (mut refused, mut named, mut same) = (0, 0, 0);
    let changed = |at: usize| {
        let mut bytes = sound.clone();
        // A few bytes together, so that a length or a hash is hit too.
        bytes.iter_mut().skip(at).take(3).for_each(|b| *b ^= 0x5a);
        bytes
    };
    let all_over = (0..sound.len()).step_by(sound.len() / 400).map(|at| (at, changed(at)));
    let cut = (1..20).map(|n| sound.len() * n / 20).chain([sound.len() - 1]).map(|at| (at, sound[..at].to_vec()));
    for (at, bytes) in all_over.chain(cut) {
        match read_all(&path, &bytes) {
            Err(said) => {
                assert!(!said.is_empty());
                refused += 1;
            }
            Ok(read) => {
                let lost = read.findings.count(Weight::LeftOut) + read.findings.count(Weight::Refused);
                let mut now = plain(read.contents);
                now.header = whole.header.clone();
                assert!(now == whole || lost > 0, "damage at byte {at} is lost without a word");
                if lost > 0 { named += 1 } else { same += 1 }
            }
        }
    }
    assert!(refused > 0 && named > 0 && same > 0, "refused {refused}, named {named}, same {same}");
}

/// Rows that a sound database holds and no library writes.
#[test]
fn rows_nobody_wrote_are_named_and_lead_nowhere() {
    let dir = tempfile::tempdir().unwrap();
    let path = file_of(dir.path(), "a.ecadlib", &empty().with("symbols/other/ok.toml", &symbol("ok", 1, &["1"], "")));
    let db = ecad_store::db::Database::open(&path, true).unwrap();
    let mut change = ecad_file::container::Change::of(&db).unwrap();
    let list = ecad_file::container::TextTable::new("list");
    let things = ecad_file::container::TextTable::new("things");
    for key in ["file/../out.csv", "picture/images/x.png", "nothing", "symbol/bad"] {
        change.put_text(list, key, &[7; 40]).unwrap();
    }
    change.put_text(list, "part/short", b"").unwrap();
    change.put_text(things, "symbol/lost", b"\0").unwrap();
    change.put_text(ecad_file::container::TextTable::new("values"), "styles.a]\n[b.c", &[0; 50]).unwrap();
    change.commit().unwrap();
    drop(db);
    let l = LibraryFile::open(&path).unwrap();
    let read = l.read();
    assert_eq!(read.contents.symbols.len(), 1);
    let said = lines(&read);
    for key in ["file/../out.csv", "picture/images/x.png", "nothing", "symbol/bad", "part/short", "symbol/lost", "value/styles.a"] {
        assert!(said.iter().any(|l| l.starts_with(&format!("left out: {key}"))), "{key}: {said:#?}");
    }
    let out = dir.path().join("out");
    assert_eq!(l.write_out(&out).unwrap().count(Weight::LeftOut), 7);
    assert_eq!(disk(&out).files.keys().collect::<Vec<_>>(), ["library.toml", "symbols/other/ok.toml"]);
}

/// What the checker leaves out does not go into the file, and what it does not know is not lost in silence.
#[test]
fn only_what_was_read_goes_into_the_file() {
    let l = Memory::default()
        .with("library.toml", &header('a', &format!("colour = \"red\"\n{PARTS}")))
        .with("parts/a.csv", "manufacturer_part_no,width (mm),wide (mm)\n1,x,2\n")
        .with("terminal_types.csv", "key,name,levels,pe_level,wire_sizes\nfeed,Feed,\"1,2\",3,0.14-4\nslim,Slim,1,,thin\n");
    let read = read_one(&l);
    let said = lines(&read);
    for word in ["`colour`", "width", "`wide`", "pe_level", "wire_sizes"] {
        assert!(said.iter().any(|l| l.contains(word)), "{word}: {said:#?}");
    }
    let dir = tempfile::tempdir().unwrap();
    let file = LibraryFile::open(&file_of(dir.path(), "a.ecadlib", &l)).unwrap();
    file.write_out(&dir.path().join("out")).unwrap();
    let back = disk(&dir.path().join("out"));
    assert_eq!(back.files["parts/other.csv"], b"manufacturer_part_no\n1\n");
    assert_eq!(back.files["terminal_types.csv"], b"key,name,levels,wire_sizes\nfeed,Feed,\"1,2\",0.14-4\nslim,Slim,1,\n");
    assert!(!String::from_utf8_lossy(&back.files["library.toml"]).contains("colour"));
}

/// The front on a panel, and the drawing a symbol is made for, are the same in the file made of the text.
#[test]
fn a_symbol_says_how_its_device_stands_on_a_panel() {
    let more = "drawn_for = \"panel\"\npanel = { size = { width = 28, height = 35.5 }, mounting = \"door\", rail_at = 12.5, shape = { custom = { blocks = [{ at = { x = 0, y = 0 }, size = { width = 28, height = 35.5 }, depth = 9 }] } }, cut_out = { round = { diameter = 22.5 } }, seats = { 1 = { edge = \"left\", row = 1, place = 2 } } }\n";
    let l = Memory::default()
        .with("library.toml", &header('a', PARTS))
        .with("symbols/other/bank.toml", &BANK.replacen("terminals", &format!("{more}terminals"), 1));
    let read = read_one(&l);
    let side = |read: &Opened| {
        let s = read.contents.symbols.iter().map(|s| &s.is).find(|s| s.about.key == "bank").unwrap_or_else(|| panic!("{:?}", read.findings));
        ((*s.definition.panel).clone(), s.definition.drawn_for)
    };
    let (panel, drawn_for) = side(&read);
    assert_eq!(drawn_for, ecad_model::DrawnFor::Panel);
    assert_eq!((panel.size.map(|s| s.typed()).as_deref(), panel.seats.len()), (Some("28x35.5"), 1));
    assert_eq!(
        (panel.rail_at.map(|r| r.0), panel.shape.as_ref().map(ecad_model::DeviceShape::kind)),
        (Some(12.5), Some(ecad_model::ShapeKind::Custom))
    );
    let dir = tempfile::tempdir().unwrap();
    let file = LibraryFile::open(&file_of(dir.path(), "a.ecadlib", &l)).unwrap();
    file.write_out(&dir.path().join("out")).unwrap();
    assert_eq!(side(&read_one(&disk(&dir.path().join("out")))), (panel, drawn_for));
}

/// It is read whole, from text and from the file made of it, and what its file says stays what was drawn once.
#[test]
fn a_symbol_that_draws_itself_is_read_whole() {
    let l = whole_example();
    let read = read_one(&l);
    let bank = read.contents.symbols.iter().map(|s| &s.is).find(|s| s.about.key == "bank").unwrap_or_else(|| panic!("{:?}", read.findings));
    let labels: Vec<String> = bank.definition.connection_points.iter().filter_map(|p| p.label.as_ref().map(ToString::to_string)).collect();
    assert_eq!(labels, ["L", "1", "2", "3", "4", "13", "14", "23", "24"]);
    let once = bank.definition.smart.as_ref().expect("it draws itself");
    assert_eq!((once.points.len(), once.graphics.len()), (2, 2));
}

/// A bar of earth points says so at each, and a repeated point takes it along.
#[test]
fn a_symbol_says_which_points_are_earth() {
    let text = BANK.replacen("more = \"repeats\" },\n]", "earth = true, more = \"repeats\" },\n]", 1);
    assert_ne!(text, BANK);
    let read = read_one(&Memory::default().with("library.toml", &header('a', PARTS)).with("symbols/other/bank.toml", &text));
    let bank = read.contents.symbols.iter().map(|s| &s.is).find(|s| s.about.key == "bank").unwrap_or_else(|| panic!("{:?}", read.findings));
    let earth: Vec<_> = bank.definition.connection_points.iter().map(|p| p.earth == Some(true)).collect();
    assert_eq!(earth, [false, true, true, true, true, false, false, false, false]);
}
