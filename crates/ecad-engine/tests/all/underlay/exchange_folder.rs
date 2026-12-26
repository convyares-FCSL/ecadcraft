//! The exchange folder: each project's subfolder is its own and keeps being it, its names are ones Windows takes, the list of
//! waiting panels says what is there and nothing else, and a drawing is taken from the right project and only when it is whole.
//! Every folder here is a test's own; none is looked for in the home folder.

use super::mark;
use crate::common::{H, id, place};

use ecad_electrical::panel::exchange_names::from_home;
use ecad_engine::underlay::exchange_folder::{Folder, INDEX, Index};
use ecad_model::{EnclosureId, PageId, ProjectId};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use tempfile::TempDir;

/// A project titled `title` with `devices` devices in `+CP1`, and what the app does with the exchange folder at `root`.
struct Linked {
    h: H,
    folder: Folder,
    id: ProjectId,
    enclosure: EnclosureId,
    title: String,
}

fn linked(root: &Path, seed: u64, title: &str, devices: usize) -> Linked {
    let mut h = H::new(seed);
    for i in 0..devices {
        let d = place(&mut h, "coil", (100.0 + 40.0 * i as f64, 100.0))["device"].clone();
        h.run("setprop", json!({"device": d, "key": "location", "value": "+CP1"})).unwrap();
    }
    h.run("newpage", json!({"location": "+CP1"})).unwrap();
    let enclosure = *h.doc().enclosures().keys().next().unwrap();
    let mut p = Linked { id: h.p(|p| p.id), h, folder: Folder::at(root), enclosure, title: String::new() };
    p.rename(title);
    p
}

impl Linked {
    fn rename(&mut self, title: &str) {
        self.h.run("projectprops", json!({"title": title})).unwrap();
        self.title = title.to_string();
    }

    fn export_path(&self) -> PathBuf {
        self.folder.export_path(self.id, &self.title, self.enclosure, "+CP1")
    }

    /// Export for 3D; the file written.
    fn export(&mut self) -> PathBuf {
        let path = self.export_path();
        self.h.run("panelexport", json!({"location": "+CP1", "path": path.to_str().unwrap()})).unwrap();
        self.folder.write_index().unwrap();
        path
    }

    /// The map of `dxf`, as the 3D program makes it from the export.
    fn map(&mut self, dxf: &str) -> Value {
        let x = self.h.run("panelexport", json!({"location": "+CP1"})).unwrap()["exchange"].clone();
        json!({
            "format": "ecad.panel-drawing", "version": 3, "dxf": mark(dxf),
            "built_from": x["fingerprint"], "enclosure": x["enclosure"]["id"],
            "sheet": {"name": "Panel", "size": [420, 297]}, "views": [{"name": "Plate", "looks_at": "plate", "devices": []}]
        })
    }

    /// What the 3D program sends back for the export: the DXF, then its map.
    fn sent(&mut self, dxf: &str) -> PathBuf {
        let file = self.export_path().with_file_name("+CP1.dxf");
        std::fs::write(&file, dxf).unwrap();
        let map = self.map(dxf);
        std::fs::write(file.with_file_name("+CP1.map.json"), map.to_string()).unwrap();
        file
    }

    fn place(&mut self, file: &Path) -> Result<Value, String> {
        self.h.run("underlay", json!({"location": "+CP1", "path": file.to_str().unwrap()}))
    }
}

/// A line from 10,10 to `x`,10.
fn dxf(x: u32) -> String {
    format!("0\nSECTION\n2\nENTITIES\n0\nLINE\n8\nVISIBLE\n10\n10\n20\n10\n11\n{x}\n21\n10\n0\nENDSEC\n0\nEOF\n")
}

fn root() -> TempDir {
    tempfile::Builder::new().prefix("ecad 3D link ").tempdir().unwrap()
}

fn index(root: &Path) -> Index {
    serde_json::from_slice(&std::fs::read(root.join(INDEX)).unwrap()).unwrap()
}

fn subfolders(root: &Path) -> Vec<String> {
    ecad_store::disk::folders_in(root).unwrap().iter().map(|f| f.file_name().unwrap().to_string_lossy().into_owned()).collect()
}

#[test]
fn two_projects_of_one_title_have_a_subfolder_each_and_a_renamed_one_keeps_its_own() {
    let root = root();
    let mut a = linked(root.path(), 0x31, "Motor starter", 1);
    let mut b = linked(root.path(), 0x32, "Motor starter", 2);
    let (file_a, file_b) = (a.export(), b.export());
    assert_ne!(file_a.parent(), file_b.parent());
    for name in subfolders(root.path()) {
        assert!(name.starts_with("Motor starter "), "readable: {name}");
    }
    let waiting = index(root.path()).panels;
    let mut both: Vec<_> = waiting.iter().map(|w| (w.project.id.clone(), w.designation.as_str(), w.devices)).collect();
    both.sort_by_key(|x| x.2);
    let of = |p: ProjectId| format!("prj-{}", p.hex());
    assert_eq!(both, [(of(a.id), "+CP1", 1), (of(b.id), "+CP1", 2)]);
    for w in &waiting {
        assert!(root.path().join(&w.file).is_file() && !w.file.contains('\\'), "{}", w.file);
        assert_eq!(w.project.title.as_deref(), Some("Motor starter"));
        assert!(chrono::DateTime::parse_from_rfc3339(&w.exported).is_ok(), "{}", w.exported);
    }

    a.rename("Pump station");
    assert_eq!(a.export(), file_a, "found by the project's id");
    assert_eq!(subfolders(root.path()).len(), 2, "no second one");
    let titles: Vec<_> = index(root.path()).panels.into_iter().map(|w| w.project.title.unwrap_or_default()).collect();
    assert!(titles.contains(&"Pump station".to_string()), "the list has the new title: {titles:?}");
}

#[test]
fn a_deleted_subfolder_is_made_again_and_the_drawing_placed_before_is_found_in_it() {
    let root = root();
    let mut p = linked(root.path(), 0x33, "Motor starter", 1);
    let first = p.export();
    let file = p.sent(&dxf(200));
    let page: PageId = id(&p.place(&file).unwrap(), "page");
    std::fs::remove_dir_all(first.parent().unwrap()).unwrap();
    p.folder.write_index().unwrap();
    assert!(index(root.path()).panels.is_empty(), "nothing is waiting");
    assert_eq!(p.folder.drawing(p.id, p.enclosure), None);

    p.rename("Pump station");
    let again = p.export();
    assert_ne!(again.parent(), first.parent(), "a new one, under the new title");
    p.sent(&dxf(300));
    let s = p.h.run("underlayinfo", json!({"page": page})).unwrap();
    assert_eq!(s["status"], json!("changed"), "{s}");
    assert_eq!(p.h.run("reloadunderlay", json!({"page": page})).unwrap()["changed"], json!(true));
    assert_eq!(p.h.run("underlayinfo", json!({"page": page})).unwrap()["status"], json!("current"));
}

#[test]
fn the_list_says_what_is_there_whatever_it_said_before_and_leaves_out_what_it_cannot_read() {
    let root = root();
    let folder = Folder::at(root.path().join("made").join("when needed"));
    folder.ensure().unwrap();
    assert!(index(folder.root()).panels.is_empty(), "a list with nothing in it, not no list");

    let mut a = linked(folder.root(), 0x34, "Motor starter", 1);
    let mut b = linked(folder.root(), 0x35, "Pump station", 1);
    let (file_a, file_b) = (a.export(), b.export());
    let only = |p: &Linked| {
        p.folder.write_index().unwrap();
        let w = index(p.folder.root()).panels;
        w.len() == 1 && w[0].project.id == format!("prj-{}", p.id.hex())
    };
    // Half of a file.
    let whole = std::fs::read(&file_b).unwrap();
    std::fs::write(&file_b, &whole[..whole.len() / 2]).unwrap();
    assert!(only(&a), "a half-written export");
    // A whole one of another project, copied here by hand.
    std::fs::copy(&file_a, &file_b).unwrap();
    assert!(only(&a), "a file of another project");
    std::fs::write(&file_b, &whole).unwrap();

    // The list itself damaged, or half written, is made anew.
    for damaged in ["", "{\"format\":\"ecad.panel-index\",\"pan", "[]"] {
        std::fs::write(folder.root().join(INDEX), damaged).unwrap();
        folder.ensure().unwrap();
        assert_eq!(index(folder.root()).panels.len(), 2);
    }
    let left: Vec<_> =
        std::fs::read_dir(folder.root()).unwrap().map(|e| e.unwrap().file_name()).filter(|n| n.to_string_lossy().contains("tmp")).collect();
    assert!(left.is_empty(), "no temporary file is left: {left:?}");
}

/// Two exports of one enclosure (its location renamed between them) are one panel; the newest comes first.
#[test]
fn the_newest_export_is_first_and_one_enclosure_is_listed_once() {
    let root = root();
    let mut a = linked(root.path(), 0x36, "Motor starter", 1);
    let mut b = linked(root.path(), 0x37, "Pump station", 1);
    let (file_a, file_b) = (a.export(), b.export());
    let at = |file: &Path, secs: u64| {
        let t = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_900_000_000 + secs);
        std::fs::File::options().write(true).open(file).unwrap().set_modified(t).unwrap();
    };
    let old = file_a.with_file_name("+OLD.panel.json");
    std::fs::copy(&file_a, &old).unwrap();
    at(&old, 10);
    at(&file_a, 20);
    at(&file_b, 30);
    let files: Vec<_> = a.folder.waiting().into_iter().map(|w| root.path().join(w.file)).collect();
    assert_eq!(files, [file_b.clone(), file_a.clone()]);
    at(&old, 40);
    let files: Vec<_> = a.folder.waiting().into_iter().map(|w| root.path().join(w.file)).collect();
    assert_eq!(files, [old, file_b]);
}

#[test]
fn a_title_windows_refuses_becomes_a_name_it_takes() {
    let root = root();
    let folder = Folder::at(root.path());
    let (project, enclosure) = (ProjectId(0xabcd_ef01_2345 << 80), EnclosureId(7));
    let name =
        |title: &str| folder.export_path(project, title, enclosure, "+CP1").parent().unwrap().file_name().unwrap().to_string_lossy().into_owned();
    let long = "x".repeat(300);
    for (title, want) in [
        ("Motor starter", "Motor starter abcdef012345"),
        ("A/B: \"line 3\" <new>|?*\\", "A-B- -line 3- -new----- abcdef012345"),
        ("  Pump \t station.  ", "Pump station abcdef012345"),
        ("", "Project abcdef012345"),
        ("...", "Project abcdef012345"),
        ("nul", "_nul abcdef012345"),
        ("Com1.old", "_Com1.old abcdef012345"),
        ("CON", "_CON abcdef012345"),
        ("Aux\u{202e}.x", "_Aux.x abcdef012345"),
        ("Schaltschrank Süd ⚡", "Schaltschrank Süd ⚡ abcdef012345"),
        (&long, &format!("{} abcdef012345", "x".repeat(60))),
    ] {
        assert_eq!(name(title), want, "{title:?}");
        std::fs::create_dir_all(root.path().join(name(title))).unwrap();
        std::fs::remove_dir(root.path().join(name(title))).unwrap();
    }
    // A code that cannot be a file name keeps apart from the one it would look like.
    let file = |e: u128, code: &str| folder.export_path(project, "x", EnclosureId(e), code).file_name().unwrap().to_string_lossy().into_owned();
    assert_eq!(file(7, "+CP1+A"), "+CP1+A.panel.json");
    assert_ne!(file(7 << 100, "+CP1/A"), file(8 << 100, "+CP1:A"));
    assert!(file(7 << 100, "+CP1/A").starts_with("+CP1-A "));
}

#[test]
fn a_drawing_is_taken_from_the_project_and_enclosure_it_was_sent_for() {
    let root = root();
    let mut a = linked(root.path(), 0x38, "Motor starter", 1);
    let mut b = linked(root.path(), 0x39, "Motor starter", 1);
    a.export();
    b.export();
    assert_eq!(a.folder.drawing(a.id, a.enclosure), None, "none yet");
    let expected = a.folder.expected_drawing(a.id, &a.title, a.enclosure, "+CP1");
    let e = a.place(&expected).unwrap_err();
    assert!(e.contains("No drawing at"), "{e}");
    let file = b.sent(&dxf(200));
    assert_eq!((a.folder.drawing(a.id, a.enclosure), b.folder.drawing(b.id, b.enclosure)), (None, Some(file)));
    let file = a.sent(&dxf(250));
    assert_eq!(file, expected);
    assert_eq!(a.folder.drawing(a.id, a.enclosure), Some(file));
    assert_eq!(a.folder.drawing(a.id, EnclosureId(0x99)), None, "of another enclosure");
}

/// Between the 3D program's two files, or after a run that stopped there, there is a new DXF beside no map or an old one, and
/// a DXF written in place may be half there. None of them is placed, and nothing is recorded.
#[test]
fn a_drawing_that_is_not_whole_is_refused_in_words() {
    let root = root();
    let mut p = linked(root.path(), 0x3a, "Motor starter", 1);
    p.export();
    let whole = dxf(200);
    let file = p.sent(&whole);
    let map_file = file.with_file_name("+CP1.map.json");
    let map = std::fs::read(&map_file).unwrap();
    let before = p.h.p(|p| p.ledger.log().len());
    let mut refused = |what: &str, words: &str| {
        let e = p.place(&file).expect_err(what);
        assert!(e.contains(words) && e.contains("Send the drawing again"), "{what}: {e}");
        assert_eq!(p.h.p(|p| p.ledger.log().len()), before, "{what}: nothing recorded");
    };
    std::fs::remove_file(&map_file).unwrap();
    refused("no map yet", "has no map beside it");
    std::fs::write(&map_file, &map).unwrap();
    std::fs::write(&file, dxf(300)).unwrap();
    refused("a new DXF of the same length beside an old map", "do not belong together");
    std::fs::write(&file, &whole[..whole.len() / 2]).unwrap();
    refused("half of a DXF", "do not belong together");

    // A map that gives only the length must not be older than its DXF.
    let mut by_length: Value = serde_json::from_slice(&map).unwrap();
    by_length["dxf"].as_object_mut().unwrap().remove("sha256");
    std::fs::write(&map_file, by_length.to_string()).unwrap();
    std::fs::write(&file, dxf(300)).unwrap();
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
    std::fs::File::options().write(true).open(&file).unwrap().set_modified(later).unwrap();
    refused("a DXF newer than the map that gives its length", "do not belong together");
    std::fs::File::options().write(true).open(&map_file).unwrap().set_modified(later).unwrap();
    p.place(&file).unwrap();
}

/// What a project keeps of a drawing in the exchange folder names no person: the path from the home folder.
#[test]
fn the_kept_path_starts_at_the_home_folder() {
    let project = ProjectId(0xabcd_ef01_2345 << 80);
    let home = Path::new("/home/someone");
    let folder = Folder::in_home(home);
    assert_eq!(folder.root(), home.join("ECADCraft").join("3D link"));
    let file = folder.expected_drawing(project, "Motor starter", EnclosureId(7), "+CP1");
    assert_eq!(from_home(&file, project, Some(home)).as_deref(), Some("~/ECADCraft/3D link/Motor starter abcdef012345/+CP1.dxf"));
    assert_eq!(from_home(&file, project, Some(Path::new("/home/other"))), None, "elsewhere: kept as given");
    assert_eq!(from_home(&home.join("+CP1.dxf"), project, Some(home)), None, "only the exchange folder's");

    // Through the command, wherever the test's folder is on this computer.
    let root = root();
    let mut p = linked(root.path(), 0x3b, "Motor starter", 1);
    p.export();
    let file = p.sent(&dxf(200));
    let v = p.place(&file).unwrap();
    let u = p.h.doc().underlays().values().next().unwrap().clone();
    let kept = u.source.unwrap().to_string();
    let want = from_home(&file, p.id, ecad_engine::home().as_deref()).unwrap_or_else(|| file.to_str().unwrap().to_string());
    assert_eq!(kept, want);
    assert_eq!(u.map_source.unwrap().to_string(), want.replace("+CP1.dxf", "+CP1.map.json"));
    assert_eq!(p.h.run("underlayinfo", json!({"page": v["page"]})).unwrap()["status"], json!("current"), "read from there");
}
