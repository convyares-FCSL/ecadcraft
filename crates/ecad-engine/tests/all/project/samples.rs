//! The sample projects: one opened to look round is never written to, and each project made from one is a project of its
//! own.

use std::path::{Path, PathBuf};

use crate::common::{H, close_all, small_project, tmp_dir};
use crate::images::pictures::logo;
use ecad_canvas::Session;
use ecad_engine::cables::views::Settings;
use ecad_engine::samples::{self, LIST, REFUSAL, Sample};
use ecad_engine::template::start_from;
use ecad_engine::{Persistence, ProjectHandle};
use ecad_model::Document;
use serde_json::json;

/// A folder of samples with one in it, which has a picture, a point in its history and a second branch's worth of steps.
fn folder(tag: &str, seed: u64) -> (PathBuf, PathBuf, Document) {
    let dir = tmp_dir(tag);
    let path = dir.join("starter.ecadproj");
    let (mut h, ..) = small_project(seed);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.run("saveas", json!({"path": path})).unwrap();
    let picture = dir.join("logo.png");
    std::fs::write(&picture, logo(300, 120)).unwrap();
    h.run("addimage", json!({"path": picture})).unwrap();
    std::fs::remove_file(&picture).unwrap();
    h.run("checkpoint", json!({"name": "First"})).unwrap();
    h.run("wire", json!({"points": [[0, 200], [30, 200]], "join": false})).unwrap();
    let doc = h.doc();
    close_all(&mut h.s);
    drop(h);
    let list = json!({"format": "ecad-samples/1", "samples": [
        {"file": "starter.ecadproj", "name": "Motor starter", "about": "One motor."},
        {"file": "not-there.ecadproj", "name": "Not there"},
        {"file": "../starter.ecadproj", "name": "Outside"},
    ]});
    std::fs::write(dir.join(LIST), list.to_string()).unwrap();
    (dir, path, doc)
}

fn names(dir: &Path) -> Vec<String> {
    let mut n: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    n.sort();
    n
}

fn held(s: Session, project: ProjectHandle) -> H {
    H { s, project, trail: Vec::new() }
}

#[test]
fn the_list_names_the_samples_whose_files_are_in_its_folder() {
    let (dir, path, _) = folder("sample list", 611);
    assert_eq!(samples::list(&dir), Ok(vec![Sample { path, name: "Motor starter".into(), about: "One motor.".into() }]));
    std::fs::write(dir.join(LIST), r#"{"format": "ecad-samples/1", "samples": []}"#).unwrap();
    assert_eq!(samples::list(&dir), Ok(vec![]));
    std::fs::write(dir.join(LIST), r#"{"format": "other", "samples": []}"#).unwrap();
    assert!(samples::list(&dir).unwrap_err().to_string().contains("other"));
    std::fs::remove_file(dir.join(LIST)).unwrap();
    assert_eq!(samples::list(&dir), Ok(vec![]), "no list is no samples");
}

/// The samples given with ECAD. One that no longer opens is written again: the demo with
/// `cargo xtask demo samples/demo.ecadproj --force`, any other with `cargo xtask sample <name> --force`.
#[test]
fn every_sample_given_with_ecad_opens_whole() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples");
    let named = serde_json::from_slice::<serde_json::Value>(&std::fs::read(folder.join(LIST)).unwrap()).unwrap();
    let all = samples::list(&folder).unwrap();
    assert!(!all.is_empty() && all.len() == named["samples"].as_array().unwrap().len(), "every file listed is there");
    for sample in all {
        let mut s = Session::empty();
        let (project, said) = samples::open(&sample.path.display().to_string(), 93).unwrap().attach(&mut s).unwrap();
        let mut h = held(s, project);
        assert!(h.p(|p| p.storage.open_plain), "{}: {said}", sample.name);
        close_all(&mut h.s);
    }
}

#[test]
fn a_sample_looked_round_in_is_the_same_file_and_takes_no_change() {
    let (dir, path, doc) = folder("sample open", 612);
    let (before, beside) = (std::fs::read(&path).unwrap(), names(&dir));
    let mut s = Session::empty();
    let (project, said) = samples::open(&path.display().to_string(), 92).unwrap().attach(&mut s).unwrap();
    let mut h = held(s, project);
    assert_eq!(h.doc(), doc);
    assert!(!said.contains('\n') && h.p(|p| p.storage.open_plain), "nothing to answer: {said}");
    assert!(h.p(|p| p.file_status().read_only.is_some()));
    // Looked round: another page, an undo, and changes by the person and by drawing, all refused in words.
    for (command, params) in [
        ("wire", json!({"points": [[0, 300], [30, 300]], "join": false})),
        ("newpage", json!({"title": "More"})),
        ("line", json!({"points": [[0, 0], [10, 10]]})),
        ("setdefault", json!({"key": "wiring.number_auto", "value": "yes"})),
        ("checkpoint", json!({"name": "Mine"})),
    ] {
        let refused = h.run(command, params).unwrap_err();
        assert!(refused.contains("This is a sample"), "{command}: {refused}");
    }
    assert!(h.run("u", json!(null)).is_err());
    assert_eq!(h.doc(), doc, "nothing changed on the screen either");
    let other = dir.join("copy.ecadproj");
    assert!(h.run("saveas", json!({"path": other})).unwrap_err().contains(REFUSAL), "a copy would keep the sample's ID");
    assert_eq!(names(&dir), beside, "no lock and no journal while it is open");
    close_all(&mut h.s);
    drop(h);
    assert_eq!(names(&dir), beside);
    assert!(std::fs::read(&path).unwrap() == before, "byte for byte");
}

#[test]
fn each_project_made_from_a_sample_is_one_of_its_own() {
    let (dir, path, doc) = folder("sample use", 613);
    let before = std::fs::read(&path).unwrap();
    let sample = ecad_engine::recents::looks::project_at(&path).unwrap();
    let mut ids = vec![sample];
    for (name, seed) in [("Mine", 1), ("Yours", 2)] {
        let mut s = Session::empty();
        let project = start_from(&mut s, &path.display().to_string(), name, seed, &Settings::none()).unwrap();
        let mut h = held(s, project);
        assert_eq!(h.p(|p| (p.name.clone(), p.path.clone())), (name.to_string(), None));
        let made = h.doc();
        assert!(made.versions().is_empty() && !doc.versions().is_empty(), "the sample's history stays with it");
        assert_eq!((made.pages(), made.items(), made.wires(), made.images()), (doc.pages(), doc.items(), doc.wires(), doc.images()));
        assert_eq!(made.settings(), doc.settings());
        let file = dir.join(format!("{name}.ecadproj"));
        h.run("saveas", json!({"path": file})).unwrap();
        h.run("wire", json!({"points": [[0, 300], [30, 300]], "join": false})).unwrap();
        let now = h.doc();
        close_all(&mut h.s);
        drop(h);
        // It opens as any project does, with its picture.
        let mut h = crate::common::reopen(&file.display().to_string(), 7);
        assert_eq!(h.doc(), now);
        let picture = now.images().values().next().unwrap().hash;
        assert!(h.project.picture(&mut h.s, &picture).unwrap().is_ok());
        assert_eq!(h.p(|p| p.ledger.head()), 2, "the start and one step");
        ids.push(h.p(|p| p.id));
        close_all(&mut h.s);
    }
    let different: std::collections::BTreeSet<_> = ids.iter().collect();
    assert_eq!(different.len(), 3, "the sample and the two made from it: {ids:?}");
    assert!(std::fs::read(&path).unwrap() == before);
}

/// The samples given with the program: each listed one is there, opens and makes a project.
#[test]
fn every_sample_of_the_program_opens_and_makes_a_project() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../samples");
    let listed: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join(LIST)).unwrap()).unwrap();
    let all = samples::list(&dir).unwrap();
    assert_eq!(all.len(), listed["samples"].as_array().unwrap().len(), "an entry without its file in {}", dir.display());
    ecad_engine::install();
    for sample in all {
        let path = sample.path.display().to_string();
        let mut s = Session::empty();
        samples::open(&path, 1).unwrap_or_else(|e| panic!("{path}: {e}")).attach(&mut s).unwrap();
        start_from(&mut Session::empty(), &path, "Mine", 2, &Settings::none()).unwrap_or_else(|e| panic!("{path}: {e}"));
        assert!(!sample.about.is_empty(), "{path}: say what it holds");
    }
}
