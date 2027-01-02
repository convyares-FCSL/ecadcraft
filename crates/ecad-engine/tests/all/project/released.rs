//! A project each released version wrote opens in this one with everything in it: its pages, devices, wires, cables, bill of materials
//! and history (`tests/released/`, and "A project of each released version" in `docs/developer/testing.md`).

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use crate::common::{H, close_all};
use ecad_canvas::Session;
use ecad_electrical::reports::{EndCell, Group};
use ecad_engine::ProjectHandle;
use ecad_file::Store;
use ecad_file::dev::older as dev;
use ecad_file::update::{Row, Upgrade, Upgrades};
use ecad_model::document::book::page_number;
use ecad_model::objects::parts::PartLine;
use serde_json::{Value, json};

const RELEASED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/released");
/// The demo as this version writes it, the one its installer brings.
const TODAY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../samples/demo.ecadproj");

/// What a person knows of a project, one line for each thing, whatever its file looks like.
fn contents(h: &mut H) -> String {
    let doc = h.doc();
    let mut out = String::new();
    let mut section = |name: &str, mut lines: Vec<String>, sorted: bool| {
        if sorted {
            lines.sort();
        }
        writeln!(out, "{name}: {}", lines.len()).unwrap();
        lines.iter().for_each(|l| writeln!(out, "  {}", l.trim_end()).unwrap());
    };
    let pages = doc.page_order().iter().map(|p| format!("{} | {}", page_number(&doc, *p), doc.pages()[p].title));
    section("Pages", pages.collect(), false);

    let part = |p: &PartLine| [&p.manufacturer, &p.manufacturer_part_no].map(|t| t.as_ref().map(ToString::to_string).unwrap_or_default()).join(" ");
    let devices = doc.devices().iter().map(|(id, d)| {
        let description = d.description.as_ref().map(ToString::to_string).unwrap_or_default();
        let parts: Vec<String> = d.main.iter().map(|p| part(p)).chain(d.accessories.iter().map(|a| part(&a.line))).collect();
        format!("{} | {description} | {}", ecad_electrical::devices::tags::tag_words(&doc, *id), parts.join(", "))
    });
    section("Devices", devices.collect(), true);

    let (wires, cables, bom) = h.cfg(|p| {
        let r = p.reports();
        (r.wires().into_iter().cloned().collect::<Vec<_>>(), r.cables().into_iter().cloned().collect::<Vec<_>>(), r.bom_with(Group::Part, false))
    });
    let or_blank = |t: &Option<String>| t.clone().unwrap_or_default();
    let wires = wires.iter().map(|w| {
        let mut ends = [&w.from, &w.to].map(|e: &EndCell| or_blank(&e.name));
        ends.sort();
        let [a, b] = ends;
        let (size, colour) = (w.cross_section.as_ref().or(w.as_core.size.as_ref()), w.colour.as_ref().or(w.as_core.colour.as_ref()));
        let said = [&w.wire_number, &Some(a), &Some(b), &size.cloned(), &colour.cloned(), &w.potential].map(or_blank).join(" | ");
        format!("{said} | {} {}", w.cable, w.as_core.core)
    });
    section("Wires", wires.collect(), true);
    let cables = cables.iter().map(|c| {
        let said = [&c.tag, &c.kind, &c.from_location, &c.to_location, &c.manufacturer_part_no, &c.length].map(or_blank).join(" | ");
        format!("{said} | {} cores", c.cores)
    });
    section("Cables", cables.collect(), true);
    let bom = bom.iter().map(|b| {
        let said = [&b.manufacturer, &b.manufacturer_part_no, &b.description].map(or_blank).join(" | ");
        format!("{} | {said} | {}", b.qty_text(), b.tags.join(", "))
    });
    section("BOM", bom.collect(), true);
    section("Named points", doc.versions().iter().map(|(name, at)| format!("{name:?} at step {at}")).collect(), true);
    section("Steps", vec![h.p(|p| p.ledger.head()).to_string()], false);
    out
}

fn open(path: &Path) -> H {
    ecad_engine::install();
    let mut s = Session::empty();
    let (project, _) = ProjectHandle::open_file(&mut s, &path.display().to_string(), 7).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    H { s, project, trail: Vec::new() }
}

fn same(now: &str, was: &str, of: &str) {
    let missing: Vec<&str> = was.lines().filter(|l| !now.lines().any(|n| n == *l)).collect();
    let new: Vec<&str> = now.lines().filter(|l| !was.lines().any(|w| w == *l)).collect();
    assert!(now == was, "{of}\nit had: {missing:#?}\nit has: {new:#?}");
}

/// The project at `from` opens from a folder of its own and holds `was`; so it does after a change, its undo and a second opening.
fn opens_whole(from: &Path, was: &str) {
    let dir = tempfile::Builder::new().prefix("released-").tempdir().unwrap();
    let path = dir.path().join("demo.ecadproj");
    std::fs::copy(from, &path).unwrap();
    still_whole(&path, was);
}

fn still_whole(path: &Path, was: &str) {
    let of = path.display().to_string();
    let mut h = open(path);
    assert!(h.p(|p| p.storage.file.status().read_only.is_none()), "{of} can be worked on");
    same(&contents(&mut h), was, &of);
    h.run("newpage", json!({"title": "One more"})).unwrap();
    h.run("undo", json!({})).unwrap();
    close_all(&mut h.s);
    drop(h);
    let found = ecad_file::verify::verify(&Store::open(path, false).unwrap());
    assert!(found.ok, "{of}: {:#?}", found.lines);
    let mut h = open(path);
    let but_steps = |t: &str| t.split("\nSteps").next().unwrap_or_default().to_string();
    same(&but_steps(&contents(&mut h)), &but_steps(was), &of);
    close_all(&mut h.s);
}

/// Every folder of `tests/released`. `ECAD_ADD_RELEASED=<version>` makes the one of the version being released first, from the demo its
/// installer brings; it never changes one that is there.
#[test]
#[ignore = "slow: several seconds for each released version"]
fn a_project_of_every_released_version_opens_with_all_it_had() {
    if let Ok(version) = std::env::var("ECAD_ADD_RELEASED") {
        let to = Path::new(RELEASED).join(version);
        std::fs::create_dir(&to).expect("a version is added once");
        std::fs::copy(TODAY, to.join("demo.ecadproj")).unwrap();
        let dir = tempfile::Builder::new().prefix("released-").tempdir().unwrap();
        let copy = dir.path().join("demo.ecadproj");
        std::fs::copy(TODAY, &copy).unwrap();
        let mut h = open(&copy);
        std::fs::write(to.join("demo.txt"), contents(&mut h)).unwrap();
        close_all(&mut h.s);
    }
    let mut folders: Vec<PathBuf> = std::fs::read_dir(RELEASED).unwrap().map(|e| e.unwrap().path()).filter(|p| p.is_dir()).collect();
    folders.sort();
    for folder in folders {
        let was = std::fs::read_to_string(folder.join("demo.txt")).unwrap().replace("\r\n", "\n");
        opens_whole(&folder.join("demo.ecadproj"), &was);
    }
}

fn rename(v: &mut Value, from: &str, to: &str) {
    let fields = v.as_object_mut().unwrap();
    let value = fields.remove(from).unwrap();
    fields.insert(to.into(), value);
}

/// The demo of today, as a made-up earlier version would have written it, comes through the same comparison: what a released one will be
/// put to when the file changes for the first time.
#[test]
#[ignore = "slow: opens the demo five times, about 12 s"]
fn the_demo_of_an_earlier_file_version_has_all_it_had() {
    const OLD: u64 = ecad_file::SCHEMA_VERSION - 1;
    let dir = tempfile::Builder::new().prefix("released-").tempdir().unwrap();
    let path = dir.path().join("demo.ecadproj");
    std::fs::copy(TODAY, &path).unwrap();
    let mut h = open(&path);
    let was = contents(&mut h);
    close_all(&mut h.s);
    drop(h);
    for part in ["Pages", "Devices", "Wires", "Cables", "BOM"] {
        assert!(was.lines().any(|l| l.starts_with(&format!("{part}: ")) && !l.ends_with(": 0")), "the demo has none: {part}");
    }
    let back = |row: Row, v: &mut Value| {
        if row == Row::Step {
            rename(v, "label", "title");
        }
    };
    let old = dev::as_older(&Store::from_bytes(std::fs::read(TODAY).unwrap()).unwrap(), OLD, back, "ecad 0.6.0").unwrap();
    std::fs::write(&path, &old).unwrap();
    let forward = |row: Row, v: &mut Value| {
        if row == Row::Step {
            rename(v, "title", "label");
        }
        Ok(())
    };
    dev::know(dir.path(), Upgrades { first: OLD, list: Box::leak(Box::new([Upgrade { from: OLD, change: forward }])) });
    still_whole(&path, &was);
    assert!(std::fs::read(dir.path().join("demo (as saved by ECADCraft 0.6.0).ecadproj")).unwrap() == old);
}
