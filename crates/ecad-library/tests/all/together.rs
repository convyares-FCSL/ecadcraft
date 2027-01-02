//! How the things of a library fit together, and libraries with each other.

use ecad_library::{ISO, With};
use ecad_model::Word;

use crate::common::{Memory, PARTS, checked, empty, example, found, header, lines, symbol};

fn standard(id: char, more: &str) -> Memory {
    Memory::default().with("library.toml", &header(id, &format!("{more}{PARTS}")))
}

fn on(id: char) -> String {
    format!("stands_on = \"{}\"\n", id.to_string().repeat(32))
}

#[test]
fn two_things_with_one_key_are_both_left_out() {
    let l = empty()
        .with("parts/a.csv", "manufacturer,manufacturer_part_no\nExample Works,EX-1\nExample Works,EX-2\n")
        .with("parts/b.csv", "manufacturer,manufacturer_part_no\nEXAMPLE WORKS,ex-1\nOther Works,EX-1\n")
        .with("symbols/a/x.toml", &symbol("x", 1, &["1"], ""))
        .with("symbols/b/x.toml", &symbol("x", 2, &["1"], ""))
        .with("symbols/y.toml", &symbol("y", 3, &["1"], ""))
        .with("symbols/z.toml", &symbol("z", 3, &["1"], ""));
    let read = checked(&[&l], &With::default()).remove(0);
    assert_eq!(
        lines(&read),
        [
            "left out: symbols/b/x.toml: the symbol `x` is in symbols/a/x.toml already, and neither is used. Take one out, or change its key.",
            "left out: symbols/z.toml: the number 0x3 is in symbols/y.toml already, and neither is used. Take one out, or change its key.",
            "left out: parts/b.csv, row 2: EXAMPLE WORKS ex-1 is in parts/a.csv, row 2 already, and neither is used. \
             Take one out, or change its key.",
        ]
    );
    assert_eq!((read.contents.symbols.len(), read.contents.parts.len()), (0, 2));
    // Without a manufacturer the description tells two apart.
    let text = "manufacturer_part_no,description\n1,Rail\n1,Duct\n1,rail\n";
    assert_eq!(checked(&[&empty().with("parts/a.csv", text)], &With::default())[0].contents.parts.len(), 1);
}

#[test]
fn a_link_to_what_is_not_there_is_a_note_said_once() {
    let uses = format!("{PARTS}[uses]\nplugs = \"{}\"\n", "b".repeat(32));
    let l = Memory::default()
        .with("library.toml", &header('a', &uses))
        .with(
            "parts/a.csv",
            "manufacturer_part_no,symbol\n1,standard:coil\n2,coil\n3,coil\n4,plugs:round\n5,sockets:round\n6,standard:coil9\n7,Coil!\n",
        )
        .with("part_terminals/a.csv", "manufacturer_part_no,terminal,point\n1,A1,A1\n1,A2,B2\n9,1,1\n9,2,2\n");
    let gone = "note: library.toml: the library it calls `plugs` is not open, and what is named in it is not looked for.";
    let want = [
        "left out: parts/a.csv, row 8, column 2: symbol: `Coil!` can't be read.",
        gone,
        "note: parts/a.csv, row 3: there is no symbol `coil`; 2 name it, this one the first. A person will have to pick one.",
        "note: parts/a.csv, row 7: there is no symbol `standard:coil9`. A person will have to pick one.",
        "note: parts/a.csv, row 6: `sockets:round`: [uses] has no `sockets`. Write its ID there.",
        "note: part_terminals/a.csv, row 3: the symbol `standard:coil` has no point `B2`. Write one of A1, A2.",
        "note: part_terminals/a.csv, row 4: its part is not in this library. Correct the number, or add the part.",
    ];
    let got = found(&l);
    assert_eq!(got.len(), want.len(), "{got:#?}");
    assert!(got.iter().zip(want).all(|(g, w)| g.starts_with(w)), "{got:#?}");
    // With the other library open, what is named in it is looked for.
    let plugs = Memory::default().with("library.toml", &header('b', PARTS)).with("symbols/round.toml", &symbol("round", 1, &["1"], ""));
    let both = lines(&checked(&[&l, &plugs], &With::default())[0]);
    assert_eq!(both.len(), want.len() - 1, "{both:#?}");
    assert!(!both.iter().any(|l| l.contains("plugs")), "{both:#?}");
}

#[test]
fn what_stands_over_a_library_says_what_it_replaces() {
    let iso = format!("stands_on = \"{:032x}\"\n", ISO.0);
    let l = standard('a', &iso)
        .with("symbols/coil.toml", &symbol("coil", 1, &["A1", "A2"], ""))
        .with("symbols/coil_us.toml", &symbol("coil_us", 2, &["A1"], "replaces = \"coil\""))
        .with("symbols/lamp_us.toml", &symbol("lamp_us", 3, &["1"], "replaces = \"no_such\""))
        .with("symbols/new.toml", &symbol("new", 4, &["1"], ""));
    let read = checked(&[&l], &With::default()).remove(0);
    assert_eq!(
        lines(&read),
        [
            "left out: symbols/coil.toml: a library below has the symbol `coil`, which stays in use. \
             Write `replaces` with that key, or give it another key.",
            "note: symbols/coil_us.toml: it replaces `coil`, and lacks its terminals A2. Add them, or wires on them have nowhere to go.",
            "note: symbols/lamp_us.toml: `replaces`: no library below has the symbol `no_such`.",
        ]
    );
    assert_eq!(read.contents.symbols.len(), 3);
    let below = standard('b', "").with("terminal_types.csv", "key,name,levels,pe_level\nfeed,Feed,\"1,2\",3\n");
    let over = standard('c', &on('b')).with("terminal_types.csv", "key,name\nfeed,Feed\n");
    let read = checked(&[&below, &over], &With::default());
    assert_eq!(lines(&read[0]), ["left out: terminal_types.csv, row 2: pe_level: it has 2 levels, and another is named. Correct it."]);
    assert!(lines(&read[1])[0].starts_with("left out: terminal_types.csv, row 2: a library below has the terminal type `feed`"));
}

#[test]
fn libraries_that_can_not_be_told_apart_or_stand_on_each_other_are_refused() {
    let all = |l: &[&Memory]| -> Vec<Vec<String>> { checked(l, &With::default()).iter().map(lines).collect() };
    let same = "refused: library.toml: another library that is open has the same ID. A library made from another needs an ID of its own.";
    assert_eq!(all(&[&empty(), &empty()]), [[same], [same]]);
    let of_iso = header('a', PARTS).replace(&"a".repeat(32), &format!("{:032x}", ISO.0));
    let got = all(&[&Memory::default().with("library.toml", &of_iso)]);
    assert_eq!(got, [["refused: library.toml: its ID is that of ISO. A library made from another needs an ID of its own."]]);
    let ring = all(&[&standard('a', &on('b')), &standard('b', &on('a'))]);
    let back = "refused: library.toml: the libraries it stands on lead back to one of them. Correct `stands_on`.";
    assert_eq!(ring, [[back], [back]]);
    let chain: Vec<Memory> = ('0'..='9').map(|i| if i == '9' { standard(i, "") } else { standard(i, &on(char::from(i as u8 + 1))) }).collect();
    let got = all(&chain.iter().collect::<Vec<_>>());
    assert_eq!(got[0], ["refused: library.toml: it stands on more than 8 others. Correct `stands_on`."]);
    assert_eq!(got[1..].concat(), Vec::<String>::new());
    let alone = all(&[&standard('a', &on('b'))]);
    assert!(alone[0][0].starts_with("note: library.toml: the library with the ID bbbb"), "{alone:?}");
}

#[test]
fn what_is_blank_is_said_only_when_asked_for() {
    let with = With { missing: true, ..With::default() };
    let said = lines(&checked(&[&example()], &with)[0]);
    let missing: Vec<&String> = said.iter().filter(|l| l.starts_with("note: parts/")).collect();
    assert_eq!(
        missing,
        [
            "note: parts/other.csv, row 2: 2 parts, this one the first, have no device_type.",
            "note: parts/other.csv, row 2: 2 parts, this one the first, have no height.",
            "note: parts/other.csv, row 2: 2 parts, this one the first, have no symbol.",
            "note: parts/other.csv, row 2: 2 parts, this one the first, have no width.",
            "note: parts/protection_mcb.csv, row 2: 2 parts, this one the first, have no height.",
        ]
    );
}

/// A part names its symbols in order. Each is looked for, and a point has to be in each that is there.
#[test]
fn every_symbol_of_a_part_is_looked_for() {
    let l = empty()
        .with("symbols/own.toml", &symbol("own", 1, &["1"], ""))
        .with("parts/a.csv", "manufacturer_part_no,symbol\n1,\"none, own, standard:coil\"\n")
        .with("part_terminals/a.csv", "manufacturer_part_no,terminal,point\n1,1,1\n");
    assert_eq!(
        found(&l),
        [
            "note: parts/a.csv, row 2: there is no symbol `none`. A person will have to pick one.",
            "note: part_terminals/a.csv, row 2: the symbol `standard:coil` has no point `1`. Write one of A1, A2.",
        ]
    );
}

#[test]
fn values_of_a_library_that_is_no_layer_are_noted() {
    let count = |l: &[&Memory]| lines(&checked(l, &With::default())[0]).iter().filter(|l| l.contains("its values never count")).count();
    let l = empty().with("defaults.toml", "[values]\n\"symbol.coil.prefix\" = \"K\"\n");
    assert_eq!((count(&[&l]), count(&[&l, &standard('b', &on('a'))])), (1, 0));
}

/// The words a message lists are those the reader takes.
#[test]
fn every_group_of_symbols_can_be_written() {
    for g in <ecad_model::SymbolFamily as Word>::WORDS {
        let text = symbol("x", 1, &["1"], "").replace("\"other\"", &format!("\"{g}\""));
        assert_eq!(found(&empty().with("symbols/x.toml", &text)), Vec::<String>::new());
    }
}

/// What is said of the terminal types `rows`.
fn of_types(rows: &str, more: &[(&str, String)]) -> Vec<String> {
    let l = empty().with("terminal_types.csv", &format!("key,name,code,symbol,levels,decks,bridged,pe_level\n{rows}"));
    found(&more.iter().fold(l, |l, (file, text)| l.with(file, text)))
}

#[test]
fn a_terminal_type_has_its_own_code_and_levels_that_are_there() {
    let three = symbol("three", 1, &[".1.1", ".2.1", ".3.1"], "");
    let own = |n: u32| symbol(&format!("three.{n}"), n + 1, &["1"], "");
    let drawn = [("symbols/three.toml", three), ("symbols/three.1.toml", own(1)), ("symbols/three.2.toml", own(2)), ("symbols/three.3.toml", own(3))];
    assert_eq!(of_types("a,A,X3,three,\"1,2,3\",,,3\n", &drawn), Vec::<String>::new());
    // Two decks of `1,2,3` have six levels.
    let decks = of_types("a,A,X3,three,\"1,2,3\",2,\"1,6\",6\n", &drawn);
    assert_eq!(
        decks,
        ["note: terminal_types.csv, row 2: it has 6 levels, and its symbol `three` draws 3. Correct `levels`, or name another symbol."]
    );
    let past = of_types("a,A,,,\"1,2,3\",2,,7\n", &[]);
    assert!(past[0].starts_with("left out: terminal_types.csv, row 2: pe_level: it has 6 levels"), "{past:?}");
    let alone = of_types("a,A,X3,three,\"1,2,3\",,,\n", &drawn[..3]);
    assert_eq!(alone, ["note: terminal_types.csv, row 2: there is no symbol `three.3`, which would draw a level of it alone. Add it."]);
    let same = of_types("a,A,x2,,,,,\nb,B,X2,,,,,\nc,C,,,,,,\nd,D,,,,,,\n", &[]);
    assert_eq!(same.len(), 1, "a blank code is no code: {same:?}");
    assert!(same[0].starts_with("left out: terminal_types.csv, row 3: the code `X2` is in terminal_types.csv, row 2 already"), "{same:?}");
    let many = of_types("a,A,,,\"1,2\",200,,\n", &[]);
    assert_eq!(many, ["left out: terminal_types.csv, row 2: it has 400 levels on its decks, and 255 is the most. Correct it."]);
}

/// A type of a library of the program is below one that stands on it.
#[test]
fn a_terminal_type_of_the_program_is_not_taken_over_unsaid() {
    let iso = format!("stands_on = \"{:032x}\"\n", ISO.0);
    let l = standard('a', &iso).with("terminal_types.csv", "key,name,replaces\nterminal_block2,Two,\nours,Ours,terminal_block3\n");
    let said = lines(&checked(&[&l], &With::default())[0]);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("left out: terminal_types.csv, row 2: a library below has the terminal type `terminal_block2`"), "{said:?}");
}
