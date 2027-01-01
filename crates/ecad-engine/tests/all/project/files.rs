//! Project files on disk through the adapter (persistence stage 2a): Save As, Save, close and
//! reopen keep connectivity, IDs and history; a second opener is read-only; paths are checked.

use crate::common;

use std::path::PathBuf;

use crate::common::close_all;
use common::{H, pts, small_project};
use ecad_canvas::Session;
use ecad_engine::{Persistence, ProjectFileError, ProjectHandle, normalize};
use ecad_model::Pt;
use serde_json::{Value, json};

/// A fresh folder under the system temp folder, removed when dropped.
struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("ecad-engine-{name}-{}", ecad_store::disk::unique()));
        std::fs::create_dir_all(&p).unwrap();
        TempDir(p)
    }
    fn path(&self, name: &str) -> String {
        self.0.join(name).display().to_string()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn save_close_and_reopen_keep_connectivity_ids_and_history() {
    let d = TempDir::new("reopen");
    let (mut h, c1, _c2, w) = small_project(31);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    let first = h.first_page();
    h.run("newpage", json!({"title": "2"})).unwrap();
    h.run("wire", json!({"points": pts(&[(0.0, 0.0), (30.0, 0.0)])})).unwrap();
    h.activate(first);

    // Save before the project has a file: refused, nothing written.
    let e = h.write().unwrap_err();
    assert!(e.contains("no file yet"), "{e}");
    assert!(h.p(|p| p.unsaved()));

    // Save As with a bare name: `.ecadproj` is added, the project and its pages are bound to it.
    let r = h.run("saveas", json!({"path": d.path("demo")})).unwrap();
    let path = d.path("demo.ecadproj");
    assert_eq!(r["path"], path);
    assert!(!h.p(|p| p.unsaved()));
    assert_eq!(h.p(|p| p.name.clone()), "demo");
    let i = h.page_index(first).unwrap();
    assert_eq!(h.s.docs[i].path.as_deref(), Some(path.as_str()));
    assert!(h.s.docs[i].title.starts_with("demo - page"), "{}", h.s.docs[i].title);
    assert!(!h.s.doc_unsaved(i));

    // Connected movement, then Save to the same file.
    let before_move = h.doc();
    let handles = h.rep_handles(first, c1);
    h.run("move", json!({"handles": handles, "delta": [0, 5]})).unwrap();
    assert!(h.p(|p| p.unsaved()));
    h.write().unwrap();
    assert!(!h.p(|p| p.unsaved()));
    h.check();
    let live = h.doc();
    let log = h.p(|p| p.ledger.full_log().unwrap());
    let wire_end = h.route_ends(first, w).0;
    assert!(wire_end.near(Pt::new(40.0, 15.0), 1e-9), "the wire end followed the move");

    // Closing the project lets go of the file: another session could now write it.
    close_all(&mut h.s);
    let probe = ecad_file::disk::DiskProject::open(std::path::Path::new(&path), 1, "probe").unwrap();
    assert!(probe.project.read_only().is_none(), "the writer lock was released on close");
    drop(probe);

    // Reopen in a fresh session.
    let mut s = Session::empty();
    let (project, summary) = ProjectHandle::open_file(&mut s, &path, 77).unwrap();
    assert!(summary.starts_with(&format!("Opened {path}")), "{summary}");
    assert!(!summary.contains("read-only"), "{summary}");
    let mut h2 = H { s, project, trail: Vec::new() };
    assert_eq!(h2.doc(), live, "the same objects, IDs, connections and pages");
    assert_eq!(h2.p(|p| p.ledger.full_log().unwrap()), log, "the same history");
    assert!(!h2.p(|p| p.unsaved()));
    assert_eq!(h2.doc().page_order().len(), 2);
    h2.check();
    // Connectivity survives: moving the component again still drags the wire end.
    let handles = h2.rep_handles(first, c1);
    h2.run("move", json!({"handles": handles, "delta": [0, 5]})).unwrap();
    assert!(h2.route_ends(first, w).0.near(Pt::new(40.0, 20.0), 1e-9));
    h2.check();
    // History survives: undo steps back through the move made before saving.
    h2.run("u", Value::Null).unwrap();
    assert_eq!(h2.doc(), live);
    h2.run("u", Value::Null).unwrap();
    assert_eq!(h2.doc(), before_move);
    h2.run("redo", Value::Null).unwrap();
    assert_eq!(h2.doc(), live);
    assert!(h2.p(|p| p.unsaved()), "undo and redo are new transactions to save");
    h2.write().unwrap();
    assert!(!h2.p(|p| p.unsaved()));
}

#[test]
fn a_second_session_opens_read_only_and_can_save_a_copy() {
    let d = TempDir::new("second");
    let (mut h, ..) = small_project(32);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    let path = d.path("shared.ecadproj");
    h.run("saveas", json!({"path": path})).unwrap();

    let mut s = Session::empty();
    let (project, summary) = ProjectHandle::open_file(&mut s, &path, 78).unwrap();
    assert!(summary.contains("Opened read-only") && summary.contains("another window has this project open"), "{summary}");
    let mut h2 = H { s, project, trail: Vec::new() };
    assert!(h2.p(|p| p.file_status().read_only.is_some()));
    h2.run("newpage", json!({"title": "mine"})).unwrap();
    let before = std::fs::read(&path).unwrap();
    let e = h2.write().unwrap_err();
    assert!(e.contains("another window has this project open") && e.contains("Save As"), "{e}");
    assert_eq!(std::fs::read(&path).unwrap(), before, "the other session's file is untouched");
    // Save As to another file keeps the work and the project ID.
    let id = h.p(|p| p.id);
    let copy = d.path("mine.ecadproj");
    h2.run("saveas", json!({"path": copy})).unwrap();
    assert!(!h2.p(|p| p.unsaved()));
    assert_eq!(h2.p(|p| p.id), id);
    assert!(h2.p(|p| p.file_status().read_only.is_none()));
}

#[test]
fn file_names_are_checked_and_completed() {
    assert!(normalize("  ").is_err());
    assert!(normalize("plan.dxf").unwrap_err().to_string().contains(".ecadproj"));
    assert_eq!(normalize("a/b").unwrap(), "a/b.ecadproj");
    assert_eq!(normalize("a/B.ECADPROJ").unwrap(), "a/B.ECADPROJ");
    // The program's own name is no ending of a project file: refused like any other, never kept or completed.
    let typed = format!("plan.{}", "ecad");
    assert_eq!(normalize(&typed).unwrap_err().to_string(), format!("ECAD projects are saved as .ecadproj files, not .{} ({typed})", "ecad"));
    // `~` is the home folder from the user profile, not `HOME` (see `crates/ecad-app/tests/all/paths_contracts.rs`).
    if let Some(home) = ecad_engine::home() {
        assert_eq!(normalize("~/p").unwrap(), format!("{}.ecadproj", home.join("p").display()));
    }
    let (mut h, ..) = small_project(33);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    assert!(h.run("saveas", json!({"path": ""})).unwrap_err().contains("needs a file name"));
    assert!(h.run("saveas", json!({"path": "x.dwg"})).unwrap_err().contains(".ecadproj"));
    let d = TempDir::new("missing");
    let missing = d.0.join("missing-folder").join("p.ecadproj").display().to_string();
    let e = h.run("saveas", json!({"path": missing})).unwrap_err();
    assert!(e.contains("not saved") && e.contains("unchanged"), "{e}");
    assert!(h.p(|p| p.unsaved() && p.path.is_none()));
}

#[test]
fn opening_a_file_that_is_not_a_project_reports_why() {
    let d = TempDir::new("notproject");
    let p = d.path("notes.ecadproj");
    std::fs::write(&p, b"hello\n").unwrap();
    let mut s = Session::empty();
    let e = ProjectHandle::open_file(&mut s, &p, 1).err().unwrap();
    assert!(matches!(e, ProjectFileError::NotAProject(_)), "{e:?}");
    let e = e.to_string();
    assert!(e.contains("could not open") && e.contains("not an ECAD project file"), "{e}");
    assert!(s.docs.is_empty());
    let e = ProjectHandle::open_file(&mut s, &d.path("missing"), 1).err().unwrap();
    assert!(matches!(e, ProjectFileError::NotFound(_)) && e.to_string().contains("there is no file there"), "{e:?}");
    let e = ProjectHandle::open_file(&mut s, &d.path("plan.dxf"), 1).err().unwrap();
    assert!(matches!(e, ProjectFileError::Path(_)) && e.to_string().contains(".ecadproj files, not .dxf"), "{e:?}");
}

/// Each way opening, saving or switching a branch fails reaches the caller as the variant the person's choice
/// rests on, in the file layer's own words.
#[test]
fn file_failures_are_told_apart_by_variant_in_unchanged_words() {
    use ecad_file::binding::BindingError as B;
    use ecad_file::disk::{DiskError as D, OpenFailure as F};
    use ecad_file::project::OtherVersion;
    use ecad_file::{BranchError, FileError, OpenError, SaveError, StoreError as S};
    let open = |error: F| B::Disk(D::Open { path: "p.ecadproj".into(), error });
    type Is = fn(&ProjectFileError) -> bool;
    let rows: Vec<(B, Is)> = vec![
        (B::NotAProject("p.ecadproj".into()), |e| matches!(e, ProjectFileError::NotAProject(_))),
        (B::NoFileYet, |e| matches!(e, ProjectFileError::NoFileYet(_))),
        (open(F::NoFile), |e| matches!(e, ProjectFileError::NotFound(_))),
        (open(F::Store(S::Halted("a damaged page".into()))), |e| matches!(e, ProjectFileError::Damaged(_))),
        (open(F::Project(OpenError::Store(S::Halted("a damaged page".into())))), |e| matches!(e, ProjectFileError::Damaged(_))),
        (open(F::Project(OpenError::Damaged(FileError::SnapshotPoint))), |e| matches!(e, ProjectFileError::Damaged(_))),
        (open(F::Project(OtherVersion::new(1, None).into())), |e| matches!(e, ProjectFileError::OtherVersion { which: Some(w), .. } if w.file == 1)),
        (open(F::Project(OpenError::Unsupported("another form".into()))), |e| matches!(e, ProjectFileError::OtherVersion { which: None, .. })),
        (open(F::Store(S::Busy)), |e| matches!(e, ProjectFileError::Locked(_))),
        (open(F::Store(S::Denied("Access is denied.".into()))), |e| matches!(e, ProjectFileError::Denied(_))),
        (open(F::Store(S::Engine("I/O error".into()))), |e| matches!(e, ProjectFileError::Io(_))),
        (B::Disk(D::TargetLocked { path: "p.ecadproj".into() }), |e| matches!(e, ProjectFileError::Locked(_))),
        (B::Disk(D::ReadOnly("it is damaged".into())), |e| matches!(e, ProjectFileError::ReadOnly(_))),
        (B::Disk(D::Save(SaveError::ReadOnly("it is damaged".into()))), |e| matches!(e, ProjectFileError::ReadOnly(_))),
        (B::Disk(D::Replaced("p.ecadproj".into())), |e| matches!(e, ProjectFileError::Replaced(_))),
        (B::Disk(D::Save(SaveError::ExternalChange("p.ecadproj".into()))), |e| matches!(e, ProjectFileError::Replaced(_))),
        (B::Disk(D::Unconfirmed("no flush".into())), |e| matches!(e, ProjectFileError::Unconfirmed(_))),
        (B::Disk(D::BeforeReplacement { error: "busy".into() }), |e| matches!(e, ProjectFileError::Io(_))),
    ];
    for (b, is) in rows {
        let words = b.to_string();
        let e = ProjectFileError::from(b);
        assert!(is(&e), "{words}: {e:?}");
        assert_eq!(e.to_string(), words);
    }
    for (b, is) in [
        (BranchError::ReadOnly("it is damaged".into()), (|e| matches!(e, ProjectFileError::ReadOnly(_))) as Is),
        (BranchError::Refused("That branch does not exist.".into()), |e| matches!(e, ProjectFileError::Refused(_))),
        (BranchError::Store(S::Halted("a damaged page".into())), |e| matches!(e, ProjectFileError::Damaged(_))),
    ] {
        let words = b.to_string();
        let e = ProjectFileError::from(b);
        assert!(is(&e), "{words}: {e:?}");
        assert_eq!(e.to_string(), words);
    }
    let e = ProjectFileError::from(B::Disk(D::Replaced("p.ecadproj".into()))).not_saved("demo");
    assert!(matches!(&e, ProjectFileError::Replaced(m) if m.starts_with("demo was not saved: the file at p.ecadproj")), "{e:?}");
}

/// The read-only open (an agent with writes off) refuses a file that is not a project in the
/// same words.
#[test]
fn opening_a_non_project_read_only_reports_why() {
    let d = TempDir::new("notproject-ro");
    let p = d.path("notes.ecadproj");
    std::fs::write(
        &p, b"hello
",
    )
    .unwrap();
    let e = ecad_file::binding::Binding::open_read_only(&p, 1, "test").err().unwrap().to_string();
    assert!(e.contains("could not open") && e.contains("not an ECAD project file"), "{e}");
}

/// A strip `-X01` of four terminals on four wires, saved as `name` in `d`.
fn strip_project(d: &TempDir, name: &str, seed: u64) -> (H, String, String) {
    let mut h = H::new(seed);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.first_page();
    for x in [50.0, 90.0, 130.0, 170.0] {
        h.run("wire", json!({"points": pts(&[(x, 220.0), (x, 100.0)])})).unwrap();
    }
    let v = h.run("terminalblocks", json!({"from": [30, 160], "to": [190, 160]})).unwrap();
    let strip = v["strip"].as_str().unwrap().to_string();
    h.run("strip", json!({"strip": strip, "offer": "8+1PE"})).unwrap();
    h.run("saveas", json!({"path": d.path(name)})).unwrap();
    (h, d.path(&format!("{name}.ecadproj")), strip)
}

/// Reopen `path` in a fresh session.
fn reopen(h: &mut H, path: &str, seed: u64) -> H {
    close_all(&mut h.s);
    let mut s = Session::empty();
    let (project, _) = ProjectHandle::open_file(&mut s, path, seed).unwrap();
    H { s, project, trail: Vec::new() }
}

/// Accessories, parts and links save and reopen with the same document and log; the plan and BOM
/// read the same.
#[test]
fn accessories_and_links_survive_save_and_reopen() {
    let d = TempDir::new("acc-reopen");
    let (mut h, path, strip) = strip_project(&d, "acc", 0x30_a8);
    h.run("strippart", json!({"project": true, "item": "end_stop", "manufacturer_part_no": "ES-1"})).unwrap();
    h.run("strip", json!({"project": true, "bar_length": 4})).unwrap();
    h.run("accessory", json!({"strip": strip, "at": "start", "items": ["end_stop", "strip_label"]})).unwrap();
    h.run("accessory", json!({"strip": strip, "at": "2", "add": ["partition"]})).unwrap();
    h.run("accessory", json!({"strip": strip, "at": "all", "on": true, "items": ["marker"]})).unwrap();
    h.run("jumperbar", json!({"strip": strip, "positions": "1-2"})).unwrap();
    h.run("jumperbar", json!({"strip": strip, "positions": "3, 5, 7", "skip": true})).unwrap();
    h.run("strippart", json!({"strip": strip, "jumper_bar": 2, "manufacturer_part_no": "JB-BU"})).unwrap();
    h.write().unwrap();
    let (doc, log) = (h.doc(), h.p(|p| p.ledger.full_log().unwrap()));
    let plan = h.run("stripplan", json!({})).unwrap();
    let bom = h.run("bom", json!({})).unwrap();
    let mut h2 = reopen(&mut h, &path, 0x30_a9);
    assert_eq!(h2.doc(), doc, "the same document");
    assert_eq!(h2.p(|p| p.ledger.full_log().unwrap()), log, "the same log");
    assert_eq!(h2.run("stripplan", json!({})).unwrap(), plan);
    assert_eq!(h2.run("bom", json!({})).unwrap(), bom);
    assert!(!h2.p(|p| p.unsaved()));
    h2.check();
}

/// A strip project with no accessory, part or link keys opens with no new transaction and the same
/// document, and shows no accessories or links.
#[test]
fn a_strip_project_without_accessory_keys_opens_unchanged() {
    let d = TempDir::new("acc-028");
    let (mut h, path, _) = strip_project(&d, "old", 0x30_aa);
    let (doc, log, head) = (h.doc(), h.p(|p| p.ledger.full_log().unwrap()), h.head());
    let mut h2 = reopen(&mut h, &path, 0x30_ab);
    assert_eq!(h2.head(), head, "no transaction on open");
    assert_eq!(h2.doc(), doc);
    assert_eq!(h2.p(|p| p.ledger.full_log().unwrap()), log);
    assert!(!h2.p(|p| p.unsaved()));
    let plan = h2.run("stripplan", json!({})).unwrap();
    let s0 = &plan["strips"][0];
    assert!(s0["rows"].as_array().unwrap().iter().all(|r| r["kind"] == "terminal_block"), "{plan}");
    assert_eq!(s0["jumper_bars"], json!([]));
    let bom = h2.run("bom", json!({})).unwrap();
    assert!(bom["rows"].as_array().unwrap().iter().all(|r| r.get("accessory").is_none()), "{bom}");
    // The store's own pages (session and lock records) change on any open; the project's log
    // and document are what must not.
}

/// A justified text is recorded, saved and reopened centred, and draws centred; a plain text keeps
/// no alignment fields.
#[test]
fn a_justified_text_saves_and_reopens_aligned() {
    let d = TempDir::new("justify");
    let mut h = H::new(0x31_04);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    h.first_page();
    h.run("text", json!({"at": [100, 100], "text": "MID", "height": 2.5, "justify": "MC"})).unwrap();
    h.run("text", json!({"at": [100, 80], "text": "LEFT", "height": 2.5})).unwrap();
    h.run("saveas", json!({"path": d.path("justify")})).unwrap();
    let before = h.doc();
    let mut h = reopen(&mut h, &d.path("justify.ecadproj"), 0x31_05);
    let after = h.doc();
    assert_eq!(after.items(), before.items(), "the items reopen as saved");
    let align = |v: &str| {
        after.items().values().find_map(|i| match &i.kind {
            ecad_model::ItemKind::Primitive(ecad_model::Primitive::Text { value, halign, valign, .. }) if value == v => Some((*halign, *valign)),
            _ => None,
        })
    };
    assert_eq!(align("MID"), Some((ecad_model::TextHAlign::Center, ecad_model::TextVAlign::Middle)));
    assert_eq!(align("LEFT"), Some((ecad_model::TextHAlign::Left, ecad_model::TextVAlign::Baseline)));
    // The left text's record has no alignment fields.
    let plain = serde_json::to_string(&ecad_model::Primitive::Text {
        at: Pt::new(0.0, 0.0),
        height: 1.0,
        rotation: ecad_model::geometry::units::Radians(0.0),
        value: "a".into(),
        halign: Default::default(),
        valign: Default::default(),
        width: None,
    })
    .unwrap();
    assert!(!plain.contains("halign") && !plain.contains("valign"), "{plain}");
    let page = h.first_page();
    h.activate(page);
    let centred = h.pv(|p, pg| pg.entities_of(p, page)).iter().any(|e| {
        matches!(&e.kind, ecad_canvas::doc::EntityKind::Text(t) if t.value == "MID" && t.halign == ecad_canvas::doc::HAlign::Center && t.valign == ecad_canvas::doc::VAlign::Middle)
    });
    assert!(centred, "drawn centred after reopening");
}

#[test]
fn save_project_as_refuses_another_existing_file_unless_replace_and_saves_the_own_file() {
    use ecad_engine::file::{SaveAsError, SaveAsRefused};
    let d = TempDir::new("saveprojectas");
    let (mut h, ..) = small_project(32);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    let other = d.0.join("other.ecadproj");
    std::fs::write(&other, b"not the project").unwrap();

    // Another file is there: refused, and it is left as it was.
    let e = ecad_engine::save_project_as(&mut h.s, &other, None, false).unwrap_err();
    assert_eq!(e, SaveAsError::Refused(SaveAsRefused::Exists(other.clone())));
    assert_eq!(std::fs::read(&other).unwrap(), b"not the project");

    // `replace` overwrites it, and the project is now bound to it.
    ecad_engine::save_project_as(&mut h.s, &other, None, true).unwrap();
    assert_ne!(std::fs::read(&other).unwrap(), b"not the project");

    // The project's own file saves again without `replace`.
    ecad_engine::save_project_as(&mut h.s, &other, Some(&other), false).unwrap();

    // A path with nothing there saves too.
    let fresh = d.0.join("fresh.ecadproj");
    ecad_engine::save_project_as(&mut h.s, &fresh, Some(&other), false).unwrap();
    assert!(fresh.exists());
}
