//! The libraries installed with the program: a folder beside it that is listed, read and never written.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ecad_engine::dev::test_library::MadeUp;
use ecad_engine::libraries::{COPIES, Group, INSTALLED, INSTALLED_FOLDER, Shelf, State, installed_with};

use super::shelf::{Computer, LONG, look, open};

const FILE: &str = "example.ecadlib";

/// A computer with the folder of what was installed.
struct Here {
    c: Computer,
    folder: PathBuf,
}

impl Here {
    fn new() -> Here {
        let c = Computer::new();
        let folder = c.dir.path().join("program").join(INSTALLED_FOLDER);
        std::fs::create_dir_all(&folder).unwrap();
        Here { c, folder }
    }

    fn install(&self, version: &'static str) -> PathBuf {
        let file = self.folder.join(FILE);
        MadeUp { version, ..MadeUp::default() }.write(&file).unwrap();
        file
    }

    /// Says that what is installed is offered only when somebody turns it on.
    fn off_at_first(&self) {
        std::fs::write(self.folder.join(INSTALLED), r#"{"format": "ecad-installed-libraries/1", "offered": false}"#).unwrap();
    }

    fn started(&self) -> Arc<Shelf> {
        let shelf = Shelf::with_installed(self.c.settings(), Some(self.folder.clone()));
        look(&shelf);
        shelf
    }

    fn in_folder(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(&self.folder).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }
}

/// Each library but ISO: its version, whether the installed one is used, and the version passed over.
fn seen(shelf: &Shelf) -> Vec<(String, bool, Option<String>)> {
    let version = |l: &ecad_engine::libraries::Listed| l.header().map(|h| h.version.to_string()).unwrap_or_default();
    shelf.listed().iter().skip(1).map(|l| (version(l), l.installed, l.instead_of.as_ref().map(|o| o.version.clone()))).collect()
}

fn one(version: &str, installed: bool, passed_over: Option<&str>) -> Vec<(String, bool, Option<String>)> {
    vec![(version.into(), installed, passed_over.map(Into::into))]
}

#[test]
fn what_is_installed_is_listed_and_offered_and_nothing_is_written_there() {
    let here = Here::new();
    let file = here.install("1.4");
    let shelf = here.started();
    assert_eq!(seen(&shelf), one("1.4", true, None));
    assert_eq!((shelf.listed()[1].state.clone(), shelf.find("").len()), (State::UpToDate, 3));
    assert!(shelf.remove(&file).is_err(), "the installer takes it away");
    shelf.offer(Some(&file), Group::Symbols, false, true).unwrap();
    for shelf in [shelf, here.started()] {
        assert!(shelf.find("").is_empty());
    }
    assert_eq!(here.in_folder(), [FILE]);
    assert!(!here.c.dir.path().join("settings").join(COPIES).exists(), "it is not kept twice");
}

/// A package with no page to choose on has every library in it, and ISO alone is offered.
#[test]
fn one_that_came_turned_off_is_offered_when_somebody_says_so_and_an_update_keeps_that() {
    let here = Here::new();
    here.off_at_first();
    let file = here.install("1.4");
    let shelf = here.started();
    assert_eq!(seen(&shelf), one("1.4", true, None));
    assert!(shelf.find("").is_empty());
    shelf.offer(Some(&file), Group::Symbols, true, true).unwrap();
    assert_eq!(shelf.find("").len(), 3);
    here.install("1.5");
    let later = here.started();
    assert_eq!((seen(&later), later.find("").len()), (one("1.5", true, None), 3));
}

#[test]
fn one_that_was_opened_too_is_listed_once_in_the_newer_version() {
    let here = Here::new();
    here.off_at_first();
    here.install("1.4");
    let by_hand = here.c.file("mine.ecadlib", &MadeUp { version: "1.10", symbols: 4, ..MadeUp::default() });
    let shelf = here.started();
    open(&shelf, &by_hand);
    assert_eq!(seen(&shelf), one("1.10", false, Some("1.4")));
    assert_eq!(shelf.find("").len(), 4, "what was opened by hand is offered");

    // The next program brings a newer one: it is used, and offered as the opened one was.
    let file = here.install("2.0");
    let later = here.started();
    assert_eq!((seen(&later), later.find("").len()), (one("2.0", true, Some("1.10")), 3));
    later.offer(Some(&file), Group::Symbols, false, true).unwrap();
    assert!(later.find("").is_empty() && here.started().find("").is_empty());
    later.offer(Some(&file), Group::Symbols, true, true).unwrap();
    assert_eq!(later.find("").len(), 3);

    // Remove takes the opened one off, and what was said stays.
    later.remove(&file).unwrap();
    assert_eq!((seen(&later), later.find("").len()), (one("2.0", true, None), 3));
    assert!(by_hand.exists() && file.exists());
}

#[test]
fn as_new_as_the_opened_one_the_installed_one_is_used() {
    let here = Here::new();
    here.install("1.4");
    let by_hand = here.c.file("mine.ecadlib", &MadeUp::default());
    let shelf = here.started();
    open(&shelf, &by_hand);
    assert_eq!(seen(&shelf), one("1.4", true, Some("1.4")));
    // Opened out of the folder itself, it is the installed one.
    let only = Here::new();
    let file = only.install("1.4");
    let shelf = only.started();
    open(&shelf, &file);
    assert_eq!(seen(&shelf), one("1.4", true, None));
}

#[test]
fn the_installer_may_add_one_or_take_one_away_and_a_damaged_one_stops_nothing() {
    let here = Here::new();
    let shelf = here.started();
    assert!(seen(&shelf).is_empty());
    let file = here.install("1.4");
    look(&shelf);
    assert_eq!(seen(&shelf), one("1.4", true, None));
    std::fs::write(&file, "no library").unwrap();
    shelf.try_again(&file);
    assert!(shelf.wait(LONG));
    assert!(matches!(shelf.listed()[1].state, State::Unreadable(_)) && shelf.listed()[0].state == State::UpToDate);
    std::fs::remove_file(&file).unwrap();
    look(&shelf);
    assert!(seen(&shelf).is_empty());
    std::fs::write(here.folder.join(INSTALLED), "{}").unwrap();
    look(&shelf);
    assert!(shelf.take_said().unwrap().contains(INSTALLED));
}

#[test]
fn the_folder_is_beside_the_program_or_in_share_of_a_linux_package() {
    let dir = tempfile::tempdir().unwrap();
    let make = |at: &str| {
        let folder = at.split('/').fold(dir.path().to_path_buf(), |p, part| p.join(part));
        std::fs::create_dir_all(&folder).unwrap();
        folder
    };
    let program = |folder: &Path| folder.join("ecad-desktop");
    let packed = make("usr/lib/ecadcraft");
    assert_eq!(installed_with(&program(&packed)), None);
    let shared = make("usr/share/ecadcraft/libraries");
    assert_eq!(installed_with(&program(&packed)), Some(shared));
    let beside = make("unpacked/libraries");
    assert_eq!(installed_with(&program(beside.parent().unwrap())), Some(beside));
}
