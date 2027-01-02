//! The libraries of a computer: opened, read on a thread of their own, kept as copies, and what of them is offered.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use ecad_engine::cables::views::Settings;
use ecad_engine::dev::test_library::MadeUp;
use ecad_engine::libraries::parts::PartQuery;
use ecad_engine::libraries::{COPIES, FILE_NAME, Group, Holds, Shelf, State, Why};
use tempfile::TempDir;

/// Long enough for any of these on a busy machine.
pub(crate) const LONG: Duration = Duration::from_secs(120);

pub(crate) struct Computer {
    pub(crate) dir: TempDir,
}

impl Computer {
    pub(crate) fn new() -> Computer {
        Computer { dir: tempfile::tempdir().unwrap() }
    }

    pub(crate) fn settings(&self) -> Settings {
        Settings::at(self.dir.path().join("settings"))
    }

    /// A made-up library in the file `name`.
    pub(crate) fn file(&self, name: &str, made_up: &MadeUp) -> PathBuf {
        let file = self.dir.path().join(name);
        made_up.write(&file).unwrap();
        file
    }

    fn copies(&self) -> usize {
        std::fs::read_dir(self.dir.path().join("settings").join(COPIES)).map_or(0, Iterator::count)
    }

    /// The shelf of a program just started, its files read.
    pub(crate) fn started(&self) -> Arc<Shelf> {
        let shelf = Shelf::new(self.settings());
        look(&shelf);
        shelf
    }
}

pub(crate) fn look(shelf: &Arc<Shelf>) {
    shelf.look();
    assert!(shelf.wait(LONG));
}

pub(crate) fn open(shelf: &Arc<Shelf>, file: &Path) {
    shelf.open(file).unwrap();
    assert!(shelf.wait(LONG));
}

/// The state of each library but ISO.
fn states(shelf: &Shelf) -> Vec<State> {
    shelf.listed().iter().skip(1).map(|l| l.state.clone()).collect()
}

#[test]
fn a_new_computer_has_iso_alone_with_its_groups_counted() {
    let shelf = Computer::new().started();
    let listed = shelf.listed();
    assert_eq!(listed.len(), 1);
    let (iso, read) = (&listed[0], listed[0].read.as_ref().unwrap());
    assert_eq!((iso.name().as_str(), &iso.state, iso.file.clone()), ("ISO", &State::UpToDate, None));
    assert_eq!(read.with.as_ref().unwrap().name, "Base", "the base has no row of its own");
    let symbols = read.groups.iter().find(|(g, _)| *g == Group::Symbols).unwrap();
    assert!(symbols.1.contains(&(Holds::Symbols, ecad_iso::symbols().len())));
    assert!(read.groups.iter().any(|(g, _)| *g == Group::Terminals) && read.groups.iter().any(|(g, _)| *g == Group::Reports));
}

#[test]
fn an_opened_library_is_listed_and_still_there_after_a_restart() {
    let c = Computer::new();
    let file = c.file("example.ecadlib", &MadeUp { parts: 2, ..MadeUp::default() });
    let shelf = c.started();
    open(&shelf, &file);
    open(&shelf, &file);
    for shelf in [shelf, c.started()] {
        let listed = shelf.listed();
        assert_eq!(listed.len(), 2, "opened twice, it is there once");
        let l = &listed[1];
        assert_eq!((l.name().as_str(), &l.state), ("Example Works", &State::UpToDate));
        assert_eq!(l.read.as_ref().unwrap().groups, [(Group::Symbols, vec![(Holds::Symbols, 3)]), (Group::Parts, vec![(Holds::Parts, 2)])]);
        assert_eq!(shelf.find("").len(), 3);
    }
    assert_eq!(c.copies(), 1);
}

#[test]
fn a_file_is_taken_apart_again_only_when_it_changed() {
    let c = Computer::new();
    let file = c.file("example.ecadlib", &MadeUp::default());
    let shelf = c.started();
    open(&shelf, &file);
    look(&shelf);
    shelf.try_again(&file);
    assert!(shelf.wait(LONG));
    assert_eq!(shelf.work().0, 1, "the same bytes are not taken apart again");
    let serial = shelf.serial();
    c.file("example.ecadlib", &MadeUp { version: "1.5", symbols: 4, ..MadeUp::default() });
    look(&shelf);
    assert_eq!((shelf.work().0, shelf.find("").len()), (2, 4));
    assert!(shelf.serial() > serial);
    assert_eq!(c.copies(), 1, "the older copy is gone");
}

#[test]
fn a_drive_that_is_away_leaves_the_last_good_copy_in_use() {
    let c = Computer::new();
    let file = c.file("example.ecadlib", &MadeUp::default());
    let shelf = c.started();
    open(&shelf, &file);
    std::fs::remove_file(&file).unwrap();
    look(&shelf);
    let later = c.started();
    for shelf in [&shelf, &later] {
        assert_eq!(states(shelf), [State::Away]);
        assert_eq!(shelf.find("gadget").len(), 3);
    }
    c.file("example.ecadlib", &MadeUp::default());
    look(&later);
    assert_eq!(states(&later), [State::UpToDate]);
}

#[test]
fn a_file_that_is_no_library_says_why_and_stops_nothing_else() {
    let c = Computer::new();
    let bad = c.dir.path().join("old.ecadlib");
    std::fs::write(&bad, "no library at all").unwrap();
    let good = c.file("example.ecadlib", &MadeUp::default());
    let shelf = c.started();
    open(&shelf, &bad);
    open(&shelf, &good);
    assert!(matches!(&states(&shelf)[..], [State::Unreadable(Why::Said(_)), State::UpToDate]), "{:?}", states(&shelf));
    assert_eq!(shelf.listed()[1].name(), "old.ecadlib");
    assert_eq!((shelf.find("").len(), c.copies()), (3, 1));
    open(&shelf, &c.dir.path().join("nowhere.ecadlib"));
    assert_eq!(states(&shelf)[2], State::Unreadable(Why::Gone));
}

#[test]
fn a_second_file_with_the_same_id_is_not_used() {
    let c = Computer::new();
    let (one, two) = (c.file("one.ecadlib", &MadeUp::default()), c.file("two.ecadlib", &MadeUp { version: "2.0", ..MadeUp::default() }));
    let shelf = c.started();
    open(&shelf, &one);
    open(&shelf, &two);
    assert_eq!(states(&shelf), [State::UpToDate, State::Unreadable(Why::SameAs("Example Works".into()))]);
    shelf.remove(&one).unwrap();
    shelf.try_again(&two);
    assert!(shelf.wait(LONG));
    assert_eq!(states(&shelf), [State::UpToDate]);
}

#[test]
fn what_is_wrong_in_a_library_is_left_out_and_named() {
    let c = Computer::new();
    let shelf = c.started();
    open(&shelf, &c.file("example.ecadlib", &MadeUp { faults: true, ..MadeUp::default() }));
    let l = shelf.listed()[1].clone();
    assert_eq!((l.state.clone(), shelf.find("").len()), (State::UpToDate, 3));
    assert_eq!(l.read.as_ref().unwrap().left_out_count, 1, "two with one number are told once");
    assert!(l.left_out().iter().any(|f| f.to_string().contains("900002")), "{:?}", l.left_out());
}

#[test]
fn a_group_that_is_not_offered_stays_so_after_a_restart() {
    let c = Computer::new();
    let file = c.file("example.ecadlib", &MadeUp { parts: 1, ..MadeUp::default() });
    let shelf = c.started();
    open(&shelf, &file);
    shelf.offer(Some(&file), Group::Symbols, false, true).unwrap();
    shelf.offer(None, Group::Symbols, false, true).unwrap();
    shelf.offer(Some(&file), Group::Parts, false, true).unwrap();
    assert!(shelf.offer(Some(&file), Group::Terminals, false, true).is_err(), "nothing is picked from it yet");
    for shelf in [&shelf, &c.started()] {
        assert!(shelf.find("").is_empty() && !shelf.offers_iso_symbols(true));
        assert!(shelf.find_parts(&PartQuery::default()).is_empty());
    }
    shelf.offer(Some(&file), Group::Symbols, true, true).unwrap();
    assert_eq!(shelf.find("").len(), 3);
}

#[test]
fn a_removed_library_is_off_the_list_and_its_file_stays() {
    let c = Computer::new();
    let file = c.file("example.ecadlib", &MadeUp::default());
    let shelf = c.started();
    open(&shelf, &file);
    shelf.remove(&file).unwrap();
    assert!(shelf.remove(&file).is_err());
    assert!(file.exists() && states(&shelf).is_empty() && shelf.find("").is_empty());
    assert_eq!((c.copies(), states(&c.started()).len()), (0, 0));
}

/// Two windows of one computer each open one: neither loses the other's.
#[test]
fn two_windows_keep_each_others_libraries() {
    let c = Computer::new();
    let one = c.file("one.ecadlib", &MadeUp::default());
    let two = c.file("two.ecadlib", &MadeUp { id: 'b', name: "Other Works", short: "other", ..MadeUp::default() });
    let (a, b) = (c.started(), c.started());
    open(&a, &one);
    open(&b, &two);
    assert_eq!(c.started().listed().len(), 3);
}

/// A list from a later program is left as it is.
#[test]
fn a_list_that_cannot_be_read_is_never_written_over() {
    let c = Computer::new();
    let at = c.dir.path().join("settings").join(FILE_NAME);
    std::fs::create_dir_all(at.parent().unwrap()).unwrap();
    std::fs::write(&at, "{\"format\": \"ecad-libraries/9\"}").unwrap();
    let shelf = Shelf::new(c.settings());
    assert!(shelf.take_said().unwrap().contains(FILE_NAME));
    assert!(shelf.open(&c.file("example.ecadlib", &MadeUp::default())).is_err());
    assert_eq!(std::fs::read_to_string(&at).unwrap(), "{\"format\": \"ecad-libraries/9\"}");
}

/// A library of 2,000 parts and 500 symbols: a query goes through its symbols once, however often it is asked for.
#[test]
fn a_search_of_a_large_library_goes_through_it_once() {
    let c = Computer::new();
    let shelf = c.started();
    open(&shelf, &c.file("large.ecadlib", &MadeUp { symbols: 500, parts: 2_000, ..MadeUp::default() }));
    let before = shelf.work().1;
    for _ in 0..50 {
        assert_eq!((shelf.find("").len(), shelf.find("part 37").len()), (500, 11));
    }
    assert_eq!(shelf.work().1 - before, 2);
}
