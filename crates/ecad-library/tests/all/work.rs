//! What reading and checking cost, counted.

use std::fmt::Write;

use ecad_library::With;

use crate::common::{Memory, checked, empty, lines};

/// `files` files of ten parts, each part with two terminals.
fn library(files: usize) -> Memory {
    (0..files).fold(empty(), |l, f| {
        let (mut parts, mut terminals) = (String::from("manufacturer_part_no,symbol\n"), String::from("manufacturer_part_no,terminal,point\n"));
        for p in 0..10 {
            let _ = writeln!(parts, "EX-{f:04}-{p},standard:coil");
            let _ = write!(terminals, "EX-{f:04}-{p},A1,A1\nEX-{f:04}-{p},A2,A2\n");
        }
        l.with(&format!("parts/{f:04}.csv"), &parts).with(&format!("part_terminals/{f:04}.csv"), &terminals)
    })
}

/// Twice the parts cost twice the reads and no more, and each file is read once.
#[test]
fn twice_the_parts_cost_twice_the_reads() {
    let cost = |files: usize| {
        let l = library(files);
        let read = checked(&[&l], &With::default()).remove(0);
        assert_eq!(lines(&read), Vec::<String>::new());
        assert_eq!(read.contents.parts.len(), files * 10);
        assert_eq!((read.tally.files, read.tally.bytes), (l.reads.get(), l.bytes.get() as u64));
        let header = l.files["library.toml"].len();
        (l.lists.get(), l.reads.get() - 1, l.bytes.get() - header, read.tally.rows)
    };
    let (once, twice) = (cost(20), cost(40));
    assert_eq!(once.1, 40, "each file once");
    assert_eq!((twice.0, twice.1, twice.2, twice.3), (once.0, once.1 * 2, once.2 * 2, once.3 * 2));
}

/// A file with the same fault in every row does not fill the memory with messages.
#[test]
fn many_findings_are_counted_and_the_first_are_kept() {
    let rows = (0..3000).fold(String::from("manufacturer_part_no,width (mm)\n"), |t, i| t + &format!("EX-{i},x\n"));
    let read = checked(&[&empty().with("parts/a.csv", &rows)], &With::default()).remove(0);
    assert_eq!(read.findings.kept().len(), ecad_library::findings::MOST);
    assert_eq!(read.findings.count(ecad_library::findings::Weight::LeftOut), 3000);
    assert_eq!(read.contents.parts.len(), 3000);
}
