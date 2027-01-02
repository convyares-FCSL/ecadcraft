//! A source folder: its header, its files and what must not be followed.

use ecad_library::With;
use ecad_library::contents::GoesWith;
use ecad_library::source::{MAX_ALL, MAX_CSV};
use ecad_model::objects::device_front::{DeviceEdge, Seat};
use ecad_model::objects::devices::{DeviceGroup, OperatorKind};
use ecad_model::objects::panel::Mounting;
use ecad_model::objects::parts::PartType;
use ecad_model::{DeviceType, Language};

use crate::common::{Memory, PARTS, checked, empty, example, found, header, symbol};

#[test]
fn the_made_up_library_reads_whole() {
    let read = checked(&[&example()], &With::default()).remove(0);
    assert_eq!(crate::common::lines(&read), ["note: defaults.toml: its values are not checked here: nothing says what each may be."]);
    let c = &read.contents;
    let h = c.header.as_ref().unwrap();
    assert_eq!((h.short.as_str(), h.language, h.may_be_shared), ("example", Language::English, Some(true)));
    assert_eq!((c.symbols.len(), c.terminal_types.len(), c.parts.len(), c.part_terminals.len()), (1, 3, 6, 4));
    let part = |no: &str| &c.parts.iter().find(|p| p.is.line.manufacturer_part_no() == Some(no)).unwrap().is;
    let breaker = part("EX-B106");
    assert_eq!(breaker.device_type.as_ref().unwrap().rating().unwrap(), "curve B, 6 A, 6 kA, 1P, 230 V AC");
    assert_eq!(breaker.width.unwrap().0, 17.5);
    assert_eq!(breaker.symbols.iter().map(ToString::to_string).collect::<Vec<_>>(), ["mcb1", "standard:mcb1"]);
    let drive = part("EX-F5");
    assert_eq!((drive.width.unwrap().0, drive.depth.unwrap().0), (50.8, 63.5));
    assert_eq!(drive.device_type.as_ref().unwrap().rating().unwrap(), "5 W, 24 V DC");
    let written = |word: &str| (drive.written[word].text.as_str(), drive.written[word].unit.unwrap().written);
    assert_eq!((written("width"), written("depth")), (("2", "in"), ("2.5", "in")), "a figure stays as it was written");
    assert_eq!((written("rated_voltage"), written("rated_power")), (("24", "V DC"), ("5", "W")));
    assert_eq!(drive.descriptions[&Language::German], "Klappenantrieb");
    assert_eq!(drive.datasheet.power.heat_loss.unwrap().0, 1.5);
    let relay = part("EX-R24").device_type.as_ref().unwrap();
    assert!(matches!(relay, DeviceType::Switching(s) if s.operator_kind() == OperatorKind::Coil));
    assert_eq!(relay.group(), DeviceGroup::Switching);
    assert_eq!(part("EX-S2").device_type, None);
    let goes = |of: &[GoesWith]| of.iter().map(|g| (g.count, g.number.to_string())).collect::<Vec<_>>();
    let relay = part("EX-R24");
    assert_eq!((goes(&relay.comes_with), goes(&relay.accessories)), (vec![(1, "EX-S2".into())], vec![(2, "EX-D1".into())]));
    assert_eq!((relay.datasheet.mounting, part("EX-D1").part_type.clone()), (Some(Mounting::Rail), Some(PartType::Suppressor)));
    let a2 = c.part_terminals.iter().find(|t| t.is.terminal == "A2").unwrap();
    assert_eq!(a2.is.seat, Seat::new(DeviceEdge::Bottom, 1, 1));
    assert_eq!((c.terminal_types[2].is.levels.len(), &c.terminal_types[2].is.bridged), (2, &vec![vec![1, 2]]));
    assert_eq!(c.symbols[0].is.about.names[&Language::French], "Servomoteur de volet");
}

#[test]
fn a_header_that_does_not_say_who_the_library_is_refuses_it() {
    let good = header('a', PARTS);
    for (from, to, want) in [
        ("format = 1", "format = 2", "library.toml, line 1: it is written in format 2, and this program knows 1. Open it with a newer ECADCraft."),
        ("format = 1", "", "library.toml: there is no `format`, or it is not a number that is known. Write format = 1."),
        ("id = \"aaaa", "id = \"xaaa", "library.toml, line 2: `id`: `xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa` is not an ID."),
        ("short = \"made_up\"", "", "library.toml: there is no `short`. Write short = \"example\"."),
        ("short = \"made_up\"", "short = \"Made up\"", "library.toml, line 3: `short`: `Made up` is not a key."),
        ("version = \"1.0\"", "version = \"1.x\"", "library.toml, line 5: `version`: `1.x` is not numbers with dots."),
        ("version = \"1.0\"", "version = 1", "library.toml, line 5: `version` is not a text. Write version = \"1.0\"."),
        ("name = \"Made up\"", "name = \"Made up", "library.toml, line 4: "),
    ] {
        let got = found(&Memory::default().with("library.toml", &good.replace(from, to)));
        assert!(got.iter().any(|l| l.starts_with(&format!("refused: {want}"))), "{to}: {got:#?}");
    }
    assert_eq!(found(&Memory::default()), ["refused: library.toml: it is not there. Write one: it says who the library is."]);
}

#[test]
fn what_else_a_header_says_wrong_leaves_out_that_value() {
    let more = "language = \"klingon\"\nkind = \"parts\"\n\
                [source]\nmay_be_shared = \"perhaps\"\n[uses]\nstandard = \"cccccccccccccccccccccccccccccccc\"\nshort = \"12\"\n";
    let got = found(&Memory::default().with("library.toml", &header('a', more)));
    for want in [
        "note: library.toml, line 8: `kind` is not a word of a header.",
        "left out: library.toml, line 10: `may_be_shared`: `perhaps` is not yes or no.",
        "note: library.toml: nothing says where its data comes from.",
        "left out: library.toml, line 12: `uses`: `standard` stands for the standard of the project.",
        "left out: library.toml, line 13: `uses`: `12` is not an ID.",
        "left out: library.toml, line 7: `language`: `klingon` is not known, and english is taken.",
    ] {
        assert!(got.iter().any(|l| l.starts_with(want)), "{want}\n{got:#?}");
    }
    assert_eq!(got.len(), 6, "{got:#?}");
}

#[test]
fn a_link_or_a_way_out_of_the_folder_refuses_the_library_and_nothing_is_read() {
    let mut linked = empty().with("parts/a.csv", "manufacturer_part_no\nEX-1\n");
    linked.links.insert("parts/a.csv".into());
    assert_eq!(found(&linked), ["refused: parts/a.csv: it is a link, and may lead out of the folder. Put the file itself there."]);
    assert_eq!(linked.reads.get(), 0);
    for name in ["parts\\..\\..\\a.csv", "C:a.csv", ".."] {
        let out = empty().with(name, "");
        assert_eq!(found(&out), [format!("refused: {name}: its name leads out of the folder. Give it another name.")]);
        assert_eq!(out.reads.get(), 0);
    }
}

#[test]
fn what_is_too_large_is_not_read() {
    let mut one = empty().with("parts/a.csv", "manufacturer_part_no\nEX-1\n").with("parts/b.csv", "manufacturer_part_no\nEX-2\n");
    one.said.insert("parts/a.csv".into(), MAX_CSV + 1);
    assert_eq!(found(&one), ["left out: parts/a.csv: it has more than 32768 kB. Make it smaller, or two of it."]);
    assert_eq!(one.reads.get(), 2, "the header and the other file");
    // A size that grew after the folder was listed.
    let mut grown = empty().with("symbols/a.toml", &"#".repeat(300 << 10));
    grown.said.insert("symbols/a.toml".into(), 10);
    assert_eq!(found(&grown), ["left out: symbols/a.toml: it has more than 256 kB. Make it smaller, or two of it."]);
    let mut all = empty().with("images/a.png", "");
    all.said.insert("images/a.png".into(), MAX_ALL);
    assert_eq!(found(&all), ["refused: the folder: its files have more than 256 MB together. Make two libraries of it."]);
    let many = (0..10_001).fold(empty(), |m, i| m.with(&format!("images/{i}.png"), ""));
    assert_eq!(found(&many), ["refused: the folder: it has more than 10000 files. Make two libraries of it."]);
    assert_eq!((all.reads.get(), many.reads.get()), (0, 0));
}

#[test]
fn a_bad_file_does_not_stop_the_others() {
    let mut l = empty()
        .with(".git/config", "")
        .with("LICENSE", "")
        .with("Parts/a.csv", "")
        .with("rails.toml", "not = settled yet")
        .with("parts/a.xlsx", "")
        .with("parts/c.csv", "manufacturer_part_no\nEX-1\n")
        .with("glands.csv", "key,size,weight (stone)\nm20,M20,1\nm20,M20,1\n")
        .with("snippets/a.toml", "a = \n")
        .with("images/logo.png", "GIF89a..");
    l.files.insert("parts/b.csv".into(), b"description\nK\xfchler\n".to_vec());
    let got = found(&l);
    let want = [
        "note: Parts: it is not one of a library's files, and is not read.",
        "left out: parts/a.xlsx: a file of this kind is not read here. Save it as .csv.",
        "note: rails.toml: it has its place in a library, and is not read yet.",
        "left out: glands.csv, column 3: weight: `stone` is not a unit that is known. Write another unit.",
        "left out: images/logo.png: it is no PNG or JPEG picture, and no PDF. Save it as one of them.",
        "left out: parts/b.csv: it is not in UTF-8. Save it as UTF-8 (a spreadsheet calls it CSV UTF-8).",
        "left out: snippets/a.toml, line 1: ",
        "note: glands.csv: only its form is checked: the program does not use what stands in it yet.",
        "note: snippets: only its form is checked: the program does not use what stands in it yet.",
        "left out: glands.csv, row 3: the key `m20` is in glands.csv, row 2 already, and neither is used. Take one out, or change its key.",
    ];
    assert_eq!(got.len(), want.len(), "{got:#?}");
    assert!(got.iter().zip(want).all(|(g, w)| g.starts_with(w)), "{got:#?}");
    assert_eq!(checked(&[&l], &With::default())[0].contents.parts.len(), 1);
}

#[test]
fn a_symbol_with_a_fault_is_left_out_whole_and_its_line_is_named() {
    let good = symbol("a", 1, &["1"], "");
    for (from, to, want) in [
        ("joins = \"device\"", "joins = \"device\"\npanels = 2", "symbols/a.toml, line 8: `panels` is not a word of a symbol's file."),
        (
            "joins = \"device\"",
            "joins = \"device\"\nrepeat = { spacing = 0, allowed = [2], count = 2 }",
            "symbols/a.toml: what repeats is not above 0",
        ),
        (
            "{ line = [0, 0, 0, 5] }",
            "{ line = [0, 0, 0, 5], more = \"repeats\" }",
            "symbols/a.toml: a piece of it says what it does when there are more",
        ),
        ("joins = \"device\"", "joins = \"device\"\nlettr = \"K\"", "symbols/a.toml, line 8: `lettr` is not a word of a symbol's file."),
        ("joins = \"device\"", "joins = \"devices\"", "symbols/a.toml, line 7: `joins`: `devices` is not known. Write one of: device, part"),
        ("key = \"a\"", "key = \"b\"", "symbols/a.toml, line 2: its key is `b`, and the file is named after it. Call the file b.toml."),
        ("group = \"other\"", "group = \"others\"", "symbols/a.toml: `group`: `others` is not known. Write one of contacts"),
        ("{ line = [0, 0, 0, 5] }", "{ line = [0, 0, 0] }", "symbols/a.toml, line 10: "),
        ("{ line = [0, 0, 0, 5] }", "{ at = [0, 0] }", "symbols/a.toml, line 10: each entry of `drawing` is one line"),
        ("terminals", "size_of = \"No key\"\nterminals", "symbols/a.toml, line 9: `size_of`: `No key` is not a key"),
        ("terminals", "needs_wire = [\"2\"]\nterminals", "symbols/a.toml: `needs_wire` names `2`, and it has no such terminal."),
        ("}]\ndrawing", "}, { key = \"1\", at = [0, 1] }]\ndrawing", "symbols/a.toml: two terminals have the key `1`."),
    ] {
        assert!(good.contains(from), "{from}");
        let got = found(&empty().with("symbols/a.toml", &good.replace(from, to)));
        assert_eq!(got.len(), 1, "{to}: {got:#?}");
        assert!(got[0].starts_with(&format!("left out: {want}")), "{to}: {got:#?}");
    }
    assert_eq!(found(&empty().with("symbols/a.toml", &good)), Vec::<String>::new());
}
