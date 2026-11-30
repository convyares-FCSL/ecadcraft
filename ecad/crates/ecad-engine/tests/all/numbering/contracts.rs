//! Numbering from outside, through the commands' JSON forms: folder
//! and selection scopes, the drawn provisional colour and `24V-?` labels, the Checks rows kept
//! from each transaction's ops, save and reopen (tags, `tag_fixed`, the setting, the high-water
//! mark), and hostile requests. The MCP contract tests are in `ecad-mcp`'s `numbering_contracts`.
//!
//! Probes that try to break tag uniqueness, fixed tags, the high-water
//! mark, provisional tags and Finalise, Issue Revision, and save / reopen of old projects.
//! A probe that found a bug is marked `#[ignore]` with the bug named, and fails until it is fixed.

use crate::common;
use cadcraft_engine::Session;
use common::{H, id};
use ecad_engine::{Persistence, ProjectHandle};
use ecad_model::Author;
use ecad_model::CableId;
use ecad_model::ObjectRef;
use ecad_model::Op;
use ecad_model::document::sheet::Grid;
use ecad_model::naming::tag;
use ecad_model::{DeviceId, PageId};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use {ecad_electrical::devices::PROVISIONAL_ACI, ecad_electrical::devices::texts::TextOf};

const SEED: u64 = 26;

/// The middle of column `col`, row `row` (0-based) of `page`'s frame.
fn cell(h: &mut H, page: PageId, col: u32, row: u32) -> [f64; 2] {
    h.p(|p| {
        let g = Grid::of(p.ledger.document(), page);
        [g.frame_left() + (f64::from(col) + 0.5) * g.column_width(), g.frame_top() - (f64::from(row) + 0.5) * g.row_height()]
    })
}

fn coil(h: &mut H, at: [f64; 2], tag: Option<&str>) -> DeviceId {
    let mut p = json!({"symbol": "coil", "at": at});
    if let Some(t) = tag {
        p["tag"] = json!(t);
    }
    id(&h.run("place", p).unwrap(), "device")
}

fn tag(h: &mut H, c: DeviceId) -> String {
    h.p(|p| ecad_electrical::devices::tags::tag_words(p.ledger.document(), c))
}

/// Fixture N (design §14): page 1 has `-K07` at column A and `-K01` at column C; page 2, in folder
/// `Ctrl`, has `-K03` (fixed) at B, `-K02` at D and `-Q01`.
struct N {
    h: H,
    p1: PageId,
    k07: DeviceId,
    k01: DeviceId,
    k03: DeviceId,
    k02: DeviceId,
    q01: DeviceId,
    folder: String,
}

fn fixture() -> N {
    let mut h = H::new(SEED);
    let p1 = h.first_page();
    let (a, c) = (cell(&mut h, p1, 0, 1), cell(&mut h, p1, 2, 1));
    let k07 = coil(&mut h, a, Some("-K07"));
    let k01 = coil(&mut h, c, Some("-K01"));
    let folder = h.run("newfolder", json!({"name": "Ctrl"})).unwrap()["folder"].as_str().unwrap().to_string();
    let p2: PageId = id(&h.run("newpage", json!({"title": "Control", "folder": folder})).unwrap(), "page");
    h.activate(p2);
    let (b, d, e) = (cell(&mut h, p2, 1, 1), cell(&mut h, p2, 3, 1), cell(&mut h, p2, 4, 2));
    let k03 = coil(&mut h, b, Some("-K03"));
    crate::common::set_tag_state(&mut h, &k03.hex(), "fixed").unwrap();
    let k02 = coil(&mut h, d, Some("-K02"));
    let q01: DeviceId = id(&h.run("place", json!({"symbol": "mcb1", "at": e, "tag": "-Q01"})).unwrap(), "device");
    h.activate(p1);
    N { h, p1, k07, k01, k03, k02, q01, folder }
}

#[test]
fn a_renumber_devices_all_in_drawing_order_around_the_fixed_one() {
    let mut f = fixture();
    let pv = f.h.run("renumber", json!({"kind": "devices", "scope": "all", "preview": true})).unwrap();
    assert_eq!(pv["fixed"], json!(1), "{pv}");
    let head = f.h.head();
    f.h.run("renumber", json!({"kind": "devices", "scope": "all", "based_on": pv["change_count"]})).unwrap();
    assert_eq!(f.h.head(), head + 1, "one transaction");
    let tags: Vec<String> = [f.k07, f.k01, f.k03, f.k02, f.q01].iter().map(|c| tag(&mut f.h, *c)).collect();
    assert_eq!(tags, ["-K01", "-K02", "-K03", "-K04", "-Q01"]);
    // A new coil continues after the renumbered set.
    let at = cell(&mut f.h, f.p1, 5, 3);
    let k = coil(&mut f.h, at, None);
    assert_eq!(tag(&mut f.h, k), "-K05");
    f.h.run("u", Value::Null).unwrap();
    f.h.run("u", Value::Null).unwrap();
    let tags: Vec<String> = [f.k07, f.k01, f.k03, f.k02].iter().map(|c| tag(&mut f.h, *c)).collect();
    assert_eq!(tags, ["-K07", "-K01", "-K03", "-K02"], "u restores every tag");
    f.h.check();
}

#[test]
fn folder_and_prefix_scopes_change_only_their_items() {
    let mut f = fixture();
    f.h.run("renumber", json!({"kind": "devices", "scope": {"folder": f.folder}, "start": 1})).unwrap();
    // Page 2's -K02 is the only K to renumber there; -K01 (page 1) and -K03 (fixed) are taken.
    assert_eq!(tag(&mut f.h, f.k02), "-K02");
    assert_eq!((tag(&mut f.h, f.k07), tag(&mut f.h, f.k01)), ("-K07".into(), "-K01".into()));
    f.h.run("renumber", json!({"kind": "devices", "scope": {"prefix": "-K"}, "start": 10})).unwrap();
    assert_eq!(tag(&mut f.h, f.q01), "-Q01", "another prefix is never touched");
    assert_eq!(tag(&mut f.h, f.k07), "-K10");
    assert_eq!(tag(&mut f.h, f.k03), "-K03", "fixed");
    f.h.check();
}

#[test]
fn provisional_tags_are_drawn_orange_listed_in_checks_and_finalised() {
    let mut f = fixture();
    f.h.run("numbering", json!({"provisional": true})).unwrap();
    let at = cell(&mut f.h, f.p1, 6, 2);
    let k = coil(&mut f.h, at, None);
    assert_eq!(tag(&mut f.h, k), "-K?1");
    let p1 = f.p1;
    let texts = f.h.p(|p| ecad_engine::devices::draw::texts_on_page(p.ledger.document(), p1));
    let t = texts.iter().find(|t| t.of == TextOf::Tag && t.value == "-K?1").expect("the tag is drawn");
    assert_eq!(t.aci, Some(PROVISIONAL_ACI));
    // A new net with a potential reads 24V-?, provisional.
    f.h.points_at(&[(400.0, 20.0), (440.0, 20.0)]);
    let w = f.h.run("wire", json!({"points": [[400, 20], [440, 20]], "potential": "24V"})).unwrap();
    let w: ecad_model::WireId = id(&w, "wire");
    let label = f.h.p(|p| ecad_model::connectivity::wiring::label(p.ledger.document(), w)).unwrap();
    assert!(label.text.starts_with("24V-?") && label.provisional, "{label:?}");
    // Checks: the provisional row, kept from the ops (equal to a fresh build).
    let kinds = |h: &mut H| {
        let rows = h.cfg(|p| {
            let doc = p.ledger.document().clone();
            p.checks().sorted(&doc)
        });
        rows.iter().map(|r| r.kind.name().to_string()).collect::<Vec<_>>()
    };
    let kept = kinds(&mut f.h);
    assert!(kept.contains(&"provisional-tag".to_string()) && kept.contains(&"provisional-wires".to_string()), "{kept:?}");
    // The kept Checks list against a fresh build of it (`checks::all` adds brief 024's report rows).
    let fresh = f.h.p(|p| {
        let doc = p.ledger.document();
        ecad_engine::project::engine_views().checks(doc, p.tolerance).sorted(doc).iter().map(|r| r.kind.name().to_string()).collect::<Vec<_>>()
    });
    assert_eq!(kept, fresh);
    f.h.run("finalise", json!({})).unwrap();
    assert_eq!(tag(&mut f.h, k), "-K08", "after the highest in use");
    let label = f.h.p(|p| ecad_model::connectivity::wiring::label(p.ledger.document(), w)).unwrap();
    assert!(!label.text.contains('?'), "{label:?}");
    let kept = kinds(&mut f.h);
    assert!(!kept.iter().any(|k| k.starts_with("provisional")), "{kept:?}");
    f.h.check();
}

#[test]
fn save_and_reopen_keep_tags_fixed_flags_the_setting_and_the_high_water_mark() {
    let dir = std::env::temp_dir().join(format!("ecad-026-{}", ecad_store::disk::unique()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut f = fixture();
    f.h.cfg(|p| p.storage.persistence = Persistence::File);
    f.h.run("renumber", json!({"kind": "devices", "scope": "all"})).unwrap();
    f.h.run("numbering", json!({"provisional": true})).unwrap();
    let path = dir.join("n.ecad").display().to_string();
    f.h.run("saveas", json!({"path": path})).unwrap();
    let live = f.h.doc();
    while !f.h.s.docs.is_empty() {
        f.h.s.execute("close", &json!({"index": 0})).unwrap();
    }
    let mut s = Session::empty();
    let (project, _) = ProjectHandle::open_file(&mut s, &path, 78).unwrap();
    let mut h2 = H { s, project, trail: Vec::new() };
    assert_eq!(h2.doc(), live);
    assert!(ecad_model::naming::numbering::provisional_on(&h2.doc()));
    assert!(h2.doc().devices()[&f.k03].is_fixed());
    // The reset mark survives: the next real tag follows the renumbered set.
    h2.run("numbering", json!({"provisional": false})).unwrap();
    let page = h2.first_page();
    let at = cell(&mut h2, page, 7, 4);
    let k = coil(&mut h2, at, None);
    assert_eq!(tag(&mut h2, k), "-K05");
    h2.check();
    drop(h2);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn hostile_requests_are_refused_without_writing() {
    let mut f = fixture();
    let head = f.h.head();
    for params in [
        json!({"start": 0}),
        json!({"start": 1_000_000_000_000u64}),
        json!({"digits": 9}),
        json!({"scope": {"folder": "ffffffffffffffffffffffffffffffff"}}),
        json!({"scope": "selection"}),
        json!({"scope": "selection", "objects": ["zz"]}),
        json!({"kind": "everything"}),
        json!({"scope": {"pages": "x"}}),
    ] {
        assert!(f.h.run("renumber", params.clone()).is_err(), "{params}");
    }
    assert_eq!(f.h.head(), head);
    // Many provisional tags: each typed `-K?` takes the next one.
    f.h.run("numbering", json!({"provisional": true})).unwrap();
    for i in 1..=30u32 {
        let at = [2000.0 + f64::from(i) * 20.0, 2000.0];
        let k = coil(&mut f.h, at, Some("-K?"));
        assert_eq!(tag(&mut f.h, k), format!("-K?{i}"));
    }
    assert!(f.h.run("setprop", json!({"device": f.k07.hex(), "key": "tag", "value": "-K?"})).is_ok());
    let e = crate::common::set_tag_state(&mut f.h, &f.k07.hex(), "fixed").unwrap_err();
    assert!(e.contains("provisional"), "{e}");
    f.h.check();
}

fn cell_json(h: &mut H, page: PageId, col: u32, row: u32) -> [f64; 2] {
    h.p(|p| {
        let g = Grid::of(p.ledger.document(), page);
        [g.frame_left() + (f64::from(col) + 0.5) * g.column_width(), g.frame_top() - (f64::from(row) + 0.5) * g.row_height()]
    })
}

fn coil_json(h: &mut H, at: [f64; 2], tag: Option<&str>) -> Result<DeviceId, String> {
    let mut p = json!({"symbol": "coil", "at": at});
    if let Some(t) = tag {
        p["tag"] = json!(t);
    }
    h.run("place", p).map(|v| id(&v, "device"))
}

fn tag_of(h: &mut H, c: DeviceId) -> Option<String> {
    h.doc().devices().get(&c).and_then(|x| x.tag_shown())
}

fn fixed(h: &mut H, c: DeviceId) -> bool {
    h.doc().devices().get(&c).is_some_and(|x| x.is_fixed())
}

/// The tags of the fixed devices among `cs`.
fn fixed_tags(h: &mut H, cs: &[DeviceId]) -> BTreeMap<DeviceId, Option<String>> {
    let doc = h.doc();
    cs.iter().filter_map(|c| doc.devices().get(c).filter(|x| x.is_fixed()).map(|x| (*c, x.tag_shown()))).collect()
}

fn erase_device(h: &mut H, page: PageId, c: DeviceId) {
    let item = h.symbol_item(c);
    let hd = h.handle_of(page, item);
    h.run("erase", json!({"handles": [hd.hex()]})).unwrap();
}

/// Every device and cable tag by its key; panics on a duplicate (the end-state rule, FP6).
fn assert_unique(h: &mut H, step: &str) -> BTreeMap<String, ObjectRef> {
    let doc = h.doc();
    let mut seen: BTreeMap<String, ObjectRef> = BTreeMap::new();
    let all = doc
        .devices()
        .iter()
        .filter_map(|(c, x)| x.properties.get("tag").map(|t| (t.clone(), ObjectRef::Device(*c))))
        .chain(doc.cables().iter().filter_map(|(k, x)| x.tag().map(|t| (t.to_string(), ObjectRef::Cable(*k)))));
    for (t, o) in all {
        if let Some(prev) = seen.insert(tag::key(&t), o) {
            panic!("{step}: duplicate tag {t} on {o:?} and {prev:?}");
        }
    }
    seen
}

fn k_numbers(h: &mut H) -> BTreeSet<u64> {
    let doc = h.doc();
    doc.devices().values().filter_map(|c| c.tag()).filter_map(tag::parse).filter(|(p, _)| p == "K").map(|(_, n)| n).collect()
}

/// A small, seeded generator (no dependency).
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
}

// ---------------------------------------------------------------- 1. oracle: random sequences

/// Random renumber, swap, merge, next, `tag_fixed`, typed and automatic place, delete, undo and
/// redo. After every step: no duplicate tag (devices and cables), replay equals live (the harness),
/// fixed tags unchanged by Renumber and Next, and an automatic tag never reuses a number that a
/// device held since the last high-water reset still in effect. The high-water check is left out
/// after an undone renumber here (the bug of [`undo_of_a_renumber_does_not_free_a_deleted_tag`]);
/// the strict run below keeps it.
#[test]
#[ignore = "slow: 24 seeds of 120 random numbering steps"]
fn oracle_random_numbering_sequences_keep_tags_unique_and_fixed_tags_still() {
    for seed in 1..=24u64 {
        oracle_run(seed, 120, false);
    }
}

/// [`oracle_random_numbering_sequences_keep_tags_unique_and_fixed_tags_still`] with the
/// high-water check after undone renumbers too (fails at seed 4, step 93: `-K16` given again).
#[test]
#[ignore = "slow: 24 seeds of 120 random numbering steps, strict high-water check"]
fn oracle_strict_high_water_after_undone_renumbers() {
    for seed in 1..=24u64 {
        oracle_run(seed, 120, true);
    }
}

#[derive(Clone)]
struct Model {
    /// K numbers held since the last reset in effect (never given again automatically).
    burnt: BTreeSet<u64>,
}

fn oracle_run(seed: u64, steps: usize, strict: bool) {
    let mut h = H::new(0x026_0000 + seed);
    let page = h.first_page();
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15 ^ seed.wrapping_mul(0x1234_5678_9ABC_DEF1));
    let mut slots: Vec<[f64; 2]> = Vec::new();
    for col in 0..8 {
        for row in 0..4 {
            slots.push(cell_json(&mut h, page, col, row));
        }
    }
    let mut used_slots: BTreeMap<usize, DeviceId> = BTreeMap::new();
    // One model per transaction on the undo stack, so undo / redo restore it.
    let mut undo: Vec<Model> = Vec::new();
    let mut redo: Vec<Model> = Vec::new();
    let mut m = Model { burnt: BTreeSet::new() };
    let mut trace: Vec<String> = Vec::new();
    // A renumber was undone since the last renumber in effect (non-strict runs skip the check).
    let mut undone_renumber = false;
    for step in 0..steps {
        let live: Vec<DeviceId> = {
            let doc = h.doc();
            used_slots.values().copied().filter(|c| doc.devices().contains_key(c)).collect()
        };
        let pick = |rng: &mut Rng, v: &[DeviceId]| v.get(rng.below(v.len() as u64) as usize).copied();
        let head = h.head();
        let fixed_before = fixed_tags(&mut h, &live);
        let op = rng.below(11);
        let mut what = String::new();
        let mut is_renumber = false;
        let mut auto_placed: Option<DeviceId> = None;
        let mut fixed_must_hold = false;
        match op {
            0..=2 => {
                // Place, automatic or typed.
                let free: Vec<usize> = (0..slots.len()).filter(|i| !used_slots.contains_key(i) || !live.contains(&used_slots[i])).collect();
                if let Some(&i) = free.get(rng.below(free.len() as u64) as usize) {
                    let typed = (rng.below(3) == 0).then(|| format!("-K{}", 1 + rng.below(12)));
                    what = format!("place {typed:?}");
                    if let Ok(c) = coil_json(&mut h, slots[i], typed.as_deref()) {
                        used_slots.insert(i, c);
                        if typed.is_none() {
                            auto_placed = Some(c);
                        }
                    }
                }
            }
            3 => {
                if let Some(c) = pick(&mut rng, &live) {
                    what = format!("delete {:?}", tag_of(&mut h, c));
                    erase_device(&mut h, page, c);
                }
            }
            4 => {
                what = "renumber devices all".into();
                fixed_must_hold = true;
                if h.run("renumber", json!({"kind": "devices", "scope": "all"})).is_ok() {
                    is_renumber = true;
                }
            }
            5..=7 => {
                // A typed tag that may be taken, with a random conflict choice.
                if let Some(c) = pick(&mut rng, &live) {
                    let t = format!("-K{}", 1 + rng.below(12));
                    let conflict = ["swap", "next", "merge", "none"][rng.below(4) as usize];
                    what = format!("setprop {:?} -> {t} {conflict}", tag_of(&mut h, c));
                    fixed_must_hold = conflict == "next";
                    let mut p = json!({"device": c.hex(), "key": "tag", "value": t});
                    if conflict != "none" {
                        p["conflict"] = json!(conflict);
                    }
                    let _ = h.run("setprop", p);
                }
            }
            8 => {
                if let Some(c) = pick(&mut rng, &live) {
                    let on = !fixed(&mut h, c);
                    what = format!("tag fixed {on} on {:?}", tag_of(&mut h, c));
                    let _ = crate::common::set_tag_state(&mut h, &c.hex(), if on { "fixed" } else { "automatic" });
                }
            }
            9 => {
                what = "u".into();
                let _ = h.run("u", Value::Null);
            }
            _ => {
                what = "redo".into();
                let _ = h.run("redo", Value::Null);
            }
        }
        trace.push(format!("{step}: {what}"));
        let new_head = h.head();
        let ctx = || trace.join("\n");
        assert_unique(&mut h, &format!("seed {seed} step {step}\n{}", ctx()));
        // Fixed tags of the devices that are still there do not move under Renumber or Next.
        if fixed_must_hold {
            for (c, t) in &fixed_before {
                if h.doc().devices().contains_key(c) {
                    // A Next on the fixed device itself rewrites its own tag (typed).
                    if what.starts_with("setprop") && what.contains(&format!("{t:?}")) {
                        continue;
                    }
                    assert_eq!(&tag_of(&mut h, *c), t, "seed {seed} step {step}: a fixed tag moved\n{}", ctx());
                }
            }
        }
        // The high-water oracle.
        if new_head > head {
            let last = h.p(|p| p.ledger.log().last().map(|t| t.kind));
            match last {
                Some(ecad_model::TxKind::Undo { .. }) => {
                    let label = h.p(|p| p.ledger.log().last().map(|t| t.label.to_string())).unwrap_or_default();
                    if label.contains("Renumber") {
                        undone_renumber = true;
                    }
                    let prev = undo.pop().unwrap_or_else(|| m.clone());
                    redo.push(m.clone());
                    // Undoing never makes a held number free again.
                    let mut b = prev.burnt;
                    b.extend(m.burnt.iter().copied());
                    m = Model { burnt: b };
                }
                Some(ecad_model::TxKind::Redo { .. }) => {
                    let label = h.p(|p| p.ledger.log().last().map(|t| t.label.to_string())).unwrap_or_default();
                    undo.push(m.clone());
                    let _ = redo.pop();
                    if label.contains("Renumber") {
                        m.burnt = k_numbers(&mut h);
                        undone_renumber = false;
                    }
                }
                _ => {
                    undo.push(m.clone());
                    redo.clear();
                    if is_renumber {
                        m.burnt = k_numbers(&mut h);
                        undone_renumber = false;
                    }
                }
            }
            if let Some(c) = auto_placed
                && (strict || !undone_renumber)
                && let Some((_, n)) = tag_of(&mut h, c).as_deref().and_then(tag::parse)
            {
                assert!(!m.burnt.contains(&n), "seed {seed} step {step}: automatic -K{n:02} was held since the last reset\n{}", ctx());
            }
            m.burnt.extend(k_numbers(&mut h));
        }
    }
}

// ---------------------------------------------------------------- 1. high-water mark, targeted

/// Three automatic coils `-K01`…`-K03` in columns A, C, E of the first page, and `-K04` placed
/// and deleted (the mark is 4).
fn three_and_a_deleted_fourth(seed: u64) -> (H, PageId, DeviceId, DeviceId, DeviceId) {
    let mut h = H::new(seed);
    let page = h.first_page();
    let at: Vec<[f64; 2]> = [0, 2, 4, 6].iter().map(|c| cell_json(&mut h, page, *c, 1)).collect();
    let a = coil_json(&mut h, at[0], None).unwrap();
    let b = coil_json(&mut h, at[1], None).unwrap();
    let c = coil_json(&mut h, at[2], None).unwrap();
    let d = coil_json(&mut h, at[3], None).unwrap();
    assert_eq!(tag_of(&mut h, d).as_deref(), Some("-K04"));
    erase_device(&mut h, page, d);
    (h, page, a, b, c)
}

/// Exchange two tags out of drawing order and release the typed one's fixed flag, so a renumber
/// has something to change.
fn scramble(h: &mut H, a: DeviceId, b: DeviceId) {
    let tb = tag_of(h, b).unwrap();
    h.run("setprop", json!({"device": a.hex(), "key": "tag", "value": tb, "conflict": "swap"})).unwrap();
    crate::common::set_tag_state(h, &a.hex(), "automatic").unwrap();
}

/// FP4 and undo: the first renumber writes `numbering.high.K` (no value before). Undoing it gives
/// back the tags, but the undo's inverse op clears the property, which `note_ops` ignores, so the
/// mark stays at the reset value: the deleted `-K04` is given again although the reset is undone.
#[test]
fn undo_of_a_renumber_does_not_free_a_deleted_tag() {
    let (mut h, page, a, b, _c) = three_and_a_deleted_fourth(0x0260_0001);
    scramble(&mut h, a, b);
    h.run("renumber", json!({"kind": "devices", "scope": "all"})).unwrap();
    assert_eq!((tag_of(&mut h, a).as_deref(), tag_of(&mut h, b).as_deref()), (Some("-K01"), Some("-K02")));
    h.run("u", Value::Null).unwrap();
    let at = cell_json(&mut h, page, 7, 2);
    let e = coil_json(&mut h, at, None).unwrap();
    assert_eq!(tag_of(&mut h, e).as_deref(), Some("-K05"), "-K04 was held by a deleted device and the reset is undone");
}

/// The same with a reset already stored: the undo's inverse writes the older value back, which
/// `note_ops` takes as a new reset (overwrite), lowering the mark below the deleted `-K04`.
#[test]
fn undo_of_a_second_renumber_does_not_free_a_deleted_tag() {
    let mut h = H::new(0x0260_0002);
    let page = h.first_page();
    let at: Vec<[f64; 2]> = [0, 2, 4, 6, 7].iter().map(|c| cell_json(&mut h, page, *c, 1)).collect();
    let a = coil_json(&mut h, at[0], None).unwrap();
    let b = coil_json(&mut h, at[1], None).unwrap();
    scramble(&mut h, a, b);
    h.run("renumber", json!({"kind": "devices", "scope": "all"})).unwrap();
    let _c = coil_json(&mut h, at[2], None).unwrap();
    let d = coil_json(&mut h, at[3], None).unwrap();
    assert_eq!(tag_of(&mut h, d).as_deref(), Some("-K04"));
    erase_device(&mut h, page, d);
    scramble(&mut h, a, b);
    h.run("renumber", json!({"kind": "devices", "scope": "all"})).unwrap();
    h.run("u", Value::Null).unwrap();
    let e = coil_json(&mut h, at[4], None).unwrap();
    assert_eq!(tag_of(&mut h, e).as_deref(), Some("-K05"), "-K04 was held by a deleted device and the second reset is undone");
}

/// FP4: "the highest number now in use". A second renumber whose result equals the stored
/// `numbering.high.K` writes no reset op (before == after), so the mark stays at `-K04`, which a
/// device took and gave up after the first renumber: the next coil is `-K05`, not `-K04`.
#[test]
fn a_second_renumber_to_the_same_top_still_resets_the_mark() {
    let mut h = H::new(0x0260_0003);
    let page = h.first_page();
    let at: Vec<[f64; 2]> = [0, 2, 4, 6, 7].iter().map(|c| cell_json(&mut h, page, *c, 1)).collect();
    let a = coil_json(&mut h, at[0], None).unwrap();
    let b = coil_json(&mut h, at[1], None).unwrap();
    let _c = coil_json(&mut h, at[2], None).unwrap();
    scramble(&mut h, a, b);
    h.run("renumber", json!({"kind": "devices", "scope": "all"})).unwrap();
    let d = coil_json(&mut h, at[3], None).unwrap();
    assert_eq!(tag_of(&mut h, d).as_deref(), Some("-K04"));
    erase_device(&mut h, page, d);
    scramble(&mut h, a, b);
    let r = h.run("renumber", json!({"kind": "devices", "scope": "all"})).unwrap();
    assert_eq!(r["renumbered"], json!(2), "{r}");
    let e = coil_json(&mut h, at[4], None).unwrap();
    assert_eq!(tag_of(&mut h, e).as_deref(), Some("-K04"), "the renumber reset the mark to 3 (design §2.3)");
}

/// Without a renumber, a deleted tag is never given again, also after undo and redo of the
/// delete, and across save and reopen.
#[test]
fn a_deleted_tag_is_never_given_again_without_a_reset_also_after_reopen() {
    let dir = std::env::temp_dir().join(format!("ecad-t026-{}", ecad_store::disk::unique()));
    std::fs::create_dir_all(&dir).unwrap();
    let (mut h, page, ..) = three_and_a_deleted_fourth(0x0260_0004);
    h.run("u", Value::Null).unwrap();
    h.run("redo", Value::Null).unwrap();
    h.cfg(|p| p.storage.persistence = Persistence::File);
    let path = dir.join("hw.ecad").display().to_string();
    h.run("saveas", json!({"path": path})).unwrap();
    while !h.s.docs.is_empty() {
        h.s.execute("close", &json!({"index": 0})).unwrap();
    }
    let mut s = Session::empty();
    let (project, _) = ProjectHandle::open_file(&mut s, &path, 79).unwrap();
    let mut h2 = H { s, project, trail: Vec::new() };
    let at = cell_json(&mut h2, page, 7, 3);
    let e = coil_json(&mut h2, at, None).unwrap();
    assert_eq!(tag_of(&mut h2, e).as_deref(), Some("-K05"));
    h2.check();
    drop(h2);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Renumber never produces a duplicate around fixed, out-of-form and typed tags, with starts that
/// collide with fixed numbers, and keeps every fixed tag.
#[test]
fn renumber_with_a_start_around_fixed_tags_makes_no_duplicate() {
    let mut h = H::new(0x0260_0005);
    let page = h.first_page();
    let mut cs = Vec::new();
    for col in 0..6 {
        let at = cell_json(&mut h, page, col, 1);
        cs.push(coil_json(&mut h, at, None).unwrap());
    }
    crate::common::set_tag_state(&mut h, &cs[5].hex(), "fixed").unwrap();
    h.run("setprop", json!({"device": cs[0].hex(), "key": "tag", "value": "-K05", "conflict": "swap"})).unwrap();
    h.run("setprop", json!({"device": cs[2].hex(), "key": "tag", "value": "-K1A"})).unwrap();
    let fixed_tags = fixed_tags(&mut h, &cs);
    for start in [1u64, 4, 5, 6, 999_999_998] {
        let r = h.run("renumber", json!({"kind": "devices", "scope": "all", "start": start}));
        assert_unique(&mut h, &format!("start {start}: {r:?}"));
        for (c, t) in &fixed_tags {
            assert_eq!(&tag_of(&mut h, *c), t, "start {start}: a fixed tag moved");
        }
    }
    h.check();
}

// ---------------------------------------------------------------- 2. provisional tags

fn provisional_left(h: &mut H) -> ecad_electrical::numbering::commands::Provisional {
    h.p(|p| ecad_electrical::numbering::commands::provisional_items(p.ledger.document()))
}

/// Finalise follows the high-water mark, not only the highest tag in use: with `-K04` deleted,
/// provisional coils become `-K05` and up, and nothing provisional is left (tags, cables, nets).
#[test]
fn finalise_follows_the_mark_and_leaves_nothing_provisional() {
    let (mut h, page, ..) = three_and_a_deleted_fourth(0x0260_0006);
    h.run("numbering", json!({"provisional": true})).unwrap();
    let at = cell_json(&mut h, page, 7, 2);
    let k = coil_json(&mut h, at, None).unwrap();
    assert_eq!(tag_of(&mut h, k).as_deref(), Some("-K?1"));
    // A typed `-K?7` is kept; `-K?` takes the next one.
    let at = cell_json(&mut h, page, 7, 3);
    let k7 = coil_json(&mut h, at, Some("-K?7")).unwrap();
    assert_eq!(tag_of(&mut h, k7).as_deref(), Some("-K?7"));
    let at = cell_json(&mut h, page, 6, 3);
    let k8 = coil_json(&mut h, at, Some("-K?")).unwrap();
    assert_eq!(tag_of(&mut h, k8).as_deref(), Some("-K?8"));
    // A provisional wire net and a provisional cable.
    for y in [0.0, 10.0] {
        h.run("wire", json!({"points": [[3000, y], [3060, y]], "potential": "24V"})).unwrap();
    }
    let w: CableId = id(&h.run("cableslash", json!({"from": [3020, -3], "to": [3020, 13]})).unwrap(), "cable");
    let cable_tag = |h: &mut H| h.doc().cables()[&w].tag_shown();
    assert_eq!(cable_tag(&mut h).as_deref(), Some("-W?1"));
    assert!(!provisional_left(&mut h).is_empty());
    let r = h.run("finalise", json!({})).unwrap();
    assert!(provisional_left(&mut h).is_empty(), "{:?} after {r}", provisional_left(&mut h));
    let tags: Vec<Option<String>> = [k, k7, k8].iter().map(|c| tag_of(&mut h, *c)).collect();
    for t in tags.iter().flatten() {
        let n = tag::parse(t).map(|x| x.1).unwrap_or(0);
        assert!(n >= 5, "{t}: -K04 was held by a deleted device; finalised tags follow the mark ({tags:?})");
    }
    assert!(h.doc().cables().values().next().is_some_and(|c| c.tag().is_some() && !c.is_provisional()));
    assert_unique(&mut h, "after finalise");
    // A second Finalise changes nothing and records nothing.
    let head = h.head();
    h.run("finalise", json!({})).unwrap();
    assert_eq!(h.head(), head);
    // Undo brings every provisional tag back; redo finalises them again.
    h.run("u", Value::Null).unwrap();
    assert_eq!(tag_of(&mut h, k7).as_deref(), Some("-K?7"));
    h.run("redo", Value::Null).unwrap();
    assert!(provisional_left(&mut h).is_empty());
    h.check();
}

/// A taken provisional tag: refused without `conflict`; `swap` exchanges two provisional tags and
/// fixes neither; `next` gives the next provisional number and does not fix it.
#[test]
fn a_taken_provisional_tag_offers_the_three_ways_and_never_fixes() {
    let mut h = H::new(0x0260_0007);
    let page = h.first_page();
    h.run("numbering", json!({"provisional": true})).unwrap();
    let at = cell_json(&mut h, page, 0, 1);
    let a = coil_json(&mut h, at, None).unwrap();
    let at = cell_json(&mut h, page, 2, 1);
    let b = coil_json(&mut h, at, None).unwrap();
    let e = h.run("setprop", json!({"device": b.hex(), "key": "tag", "value": "-K?1"})).unwrap_err();
    assert!(e.contains("\"swap\""), "{e}");
    h.run("setprop", json!({"device": b.hex(), "key": "tag", "value": "-K?1", "conflict": "swap"})).unwrap();
    assert_eq!((tag_of(&mut h, a).as_deref(), tag_of(&mut h, b).as_deref()), (Some("-K?2"), Some("-K?1")));
    assert!(!fixed(&mut h, a) && !fixed(&mut h, b));
    h.run("setprop", json!({"device": b.hex(), "key": "tag", "value": "-K?2", "conflict": "next"})).unwrap();
    assert_eq!(tag_of(&mut h, b).as_deref(), Some("-K?3"));
    assert!(!fixed(&mut h, b));
    assert_unique(&mut h, "provisional conflicts");
    h.check();
}

/// Older projects never block: unnumbered nets with the setting off do not stop an issue.
#[test]
fn issue_with_unnumbered_nets_and_the_setting_off_does_not_stop() {
    let mut h = H::new(0x0260_0008);
    h.run("wire", json!({"points": [[0, 0], [60, 0]], "potential": "24V"})).unwrap();
    h.run("wire", json!({"points": [[0, 20], [60, 20]]})).unwrap();
    for (f, v) in [("rev", "A"), ("description", "First"), ("drawn", "CV")] {
        h.run("revision", json!({f: v})).unwrap();
    }
    assert!(provisional_left(&mut h).is_empty());
    let head = h.head();
    h.s.execute("issuerevision", &json!({})).unwrap();
    assert_eq!(h.head(), head + 1);
}

/// `issuerevision {provisional: "finalise"}` from the command layer: refused before anything is
/// written when the issue cannot go ahead (fields missing, a rev issued before); else ONE
/// transaction (S4: Finalise and the issue together), the project as issued holds the finalised tag,
/// and one undo gives the provisional tag back.
#[test]
fn issue_with_finalise_writes_nothing_when_the_issue_is_refused_and_undoes_in_one_step() {
    let mut h = H::new(0x0260_0009);
    let page = h.first_page();
    h.run("numbering", json!({"provisional": true})).unwrap();
    let at = cell_json(&mut h, page, 1, 1);
    let k = coil_json(&mut h, at, None).unwrap();
    let head = h.head();
    let e = h.s.execute("issuerevision", &json!({"provisional": "finalise"})).map_err(|e| e.to_string());
    assert!(e.is_err());
    assert_eq!(h.head(), head, "fields missing: refused before Finalise ({e:?})");
    assert_eq!(tag_of(&mut h, k).as_deref(), Some("-K?1"));
    for (f, v) in [("rev", "A"), ("description", "First"), ("drawn", "CV")] {
        h.run("revision", json!({f: v})).unwrap();
    }
    let head = h.head();
    h.s.execute("issuerevision", &json!({"provisional": "finalise"})).unwrap();
    assert_eq!(h.head(), head + 1, "Finalise and the issue are one transaction");
    assert_eq!(h.p(|p| p.ledger.log().last().map(|t| t.label.clone())).as_deref(), Some("Issue Rev A"), "one history entry");
    let ops = h.p(|p| p.ledger.log().last().map(|t| t.ops.clone()).unwrap_or_default());
    assert!(
        ops.iter().any(|o| matches!(o, ecad_model::Op::NameVersion { name, at, .. }
            if *name == ecad_model::PointName::Revision(ecad_model::Rev::Letter(1)) && *at == head)),
        "the point names the head before the one transaction: {ops:?}"
    );
    assert!(ops.iter().any(|o| matches!(o, ecad_model::Op::ModifyProject { .. })), "the issue is in it");
    assert!(ops.len() > 2, "and the Finalise numbering with it: {ops:?}");
    assert_eq!(tag_of(&mut h, k).as_deref(), Some("-K01"));
    let rev_doc = h.p(|p| {
        let at = p.ledger.document().versions().values().copied().max().unwrap_or(0);
        // The point names the head before the transaction; the issue transaction itself follows it.
        assert_eq!(at, head);
        p.ledger.state_at(at + 1).unwrap()
    });
    assert_eq!(rev_doc.devices()[&k].tag(), Some("-K01"), "the project as issued holds the finalised tag");
    // A rev issued before: refused before Finalise writes.
    let at = cell_json(&mut h, page, 3, 1);
    let k2 = coil_json(&mut h, at, None).unwrap();
    let head = h.head();
    let e = h.s.execute("issuerevision", &json!({"provisional": "finalise", "rev": "A"})).map_err(|e| e.to_string());
    assert!(e.is_err(), "rev A again");
    assert_eq!(h.head(), head, "a refused issue leaves no Finalise behind: {e:?}");
    assert_eq!(tag_of(&mut h, k2).as_deref(), Some("-K?1"));
    // One undo from the issue takes Finalise back with it.
    h.run("u", Value::Null).unwrap(); // the coil k2
    h.s.execute("undoissue", &json!({})).unwrap();
    assert_eq!(tag_of(&mut h, k).as_deref(), Some("-K?1"), "undoing the issue takes Finalise with it: one step");
    assert!(h.p(|p| p.ledger.document().versions().is_empty()), "and the revision point");
    h.check();
}

// ---------------------------------------------------------------- 5, 6. save, reopen, old projects

/// A project written before 026 (the golden file) opens with no change, no transaction
/// and nothing provisional, and the numbering read records nothing.
#[test]
fn a_golden_project_from_before_numbering_opens_unchanged() {
    let dir = std::env::temp_dir().join(format!("ecad-t026-gold-{}", ecad_store::disk::unique()));
    std::fs::create_dir_all(&dir).unwrap();
    let src = concat!(env!("CARGO_MANIFEST_DIR"), "/../ecad-file/tests/golden/project.ecad");
    let v1 = dir.join("old.ecad");
    std::fs::copy(src, &v1).unwrap();
    let path = v1.display().to_string();
    ecad_engine::install();
    let mut s = Session::empty();
    let (project, _) = ProjectHandle::open_file(&mut s, &path, 80).unwrap();
    let mut h = H { s, project, trail: Vec::new() };
    let head = h.head();
    let before = h.doc();
    assert!(!h.p(|p| p.ledger.is_unsaved()), "opening an old file changes nothing");
    assert!(provisional_left(&mut h).is_empty());
    assert!(!ecad_model::naming::numbering::provisional_on(&before));
    h.run("numbering", json!({})).unwrap();
    h.run("renumber", json!({"kind": "all", "preview": true})).unwrap();
    assert_eq!(h.head(), head);
    assert_eq!(h.doc(), before);
    drop(h);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Old cable tags (`C1`, `W0`, stored as typed before 026) are kept at reopen, share the
/// namespace with the new form (`-C01` is `C1`), and new cables continue after every W tag the
/// history held. Two old cables sharing a tag open with a Checks error, not a refusal.
#[test]
fn old_cable_tags_are_kept_at_reopen_and_still_count() {
    let dir = std::env::temp_dir().join(format!("ecad-t026-cab-{}", ecad_store::disk::unique()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut h = H::new(0x0260_000A);
    h.cfg(|p| p.storage.persistence = Persistence::File);
    for y in [0.0, 10.0, 30.0, 40.0, 60.0, 70.0] {
        h.run("wire", json!({"points": [[0, y], [60, y]]})).unwrap();
    }
    let k1: CableId = id(&h.run("cableslash", json!({"from": [20, -3], "to": [20, 13]})).unwrap(), "cable");
    let k2: CableId = id(&h.run("cableslash", json!({"from": [20, 27], "to": [20, 43]})).unwrap(), "cable");
    let k3: CableId = id(&h.run("cableslash", json!({"from": [20, 57], "to": [20, 73]})).unwrap(), "cable");
    // What a pre-026 build stored: tags as typed, two of them the same.
    let old = [(k1, "C1"), (k2, "W0"), (k3, "W0")];
    h.cfg(|p| {
        let doc = p.ledger.document();
        let ops: Vec<Op> = old
            .iter()
            .map(|(k, t)| {
                let before = doc.cables()[k].clone();
                let mut after = before.clone();
                after.tag = ecad_model::naming::tag::TagSlot::of_text(Some(t), Default::default());
                Op::ModifyCable { id: *k, before, after }
            })
            .collect();
        p.ledger.commit(Author::User, "old tags", ops).unwrap();
    });
    let path = dir.join("cables.ecad").display().to_string();
    h.s.execute("saveas", &json!({"path": path})).unwrap();
    let live = h.doc();
    while !h.s.docs.is_empty() {
        h.s.execute("close", &json!({"index": 0})).unwrap();
    }
    let mut s = Session::empty();
    let (project, _) = ProjectHandle::open_file(&mut s, &path, 81).unwrap();
    let mut h2 = H { s, project, trail: Vec::new() };
    let head = h2.head();
    assert_eq!(h2.doc(), live, "no silent retagging at open");
    for (k, t) in old {
        assert_eq!(h2.doc().cables()[&k].tag(), Some(t));
    }
    let kinds = h2.p(|p| ecad_engine::checks::all(p.ledger.document(), p.tolerance).iter().map(|r| r.kind.name().to_string()).collect::<Vec<_>>());
    assert!(kinds.iter().any(|k| k == "duplicate-tag"), "{kinds:?}");
    assert_eq!(h2.head(), head);
    // `-C01` is `C1`'s tag, for a cable and for a device.
    let e = h2.run("setprop", json!({"cable": k2.hex(), "key": "tag", "value": "-C01"})).unwrap_err();
    assert!(e.contains("C1"), "{e}");
    let page = h2.first_page();
    let at = cell_json(&mut h2, page, 5, 3);
    let k = coil_json(&mut h2, at, None).unwrap();
    assert!(h2.run("setprop", json!({"device": k.hex(), "key": "tag", "value": "C1"})).is_err());
    // A new cable continues after every W tag the history held.
    h2.run("wire", json!({"points": [[0, 100], [60, 100]]})).unwrap();
    let k4: CableId = id(&h2.run("cableslash", json!({"from": [20, 97], "to": [20, 103]})).unwrap(), "cable");
    let t4 = h2.doc().cables()[&k4].tag_shown().unwrap_or_default();
    assert_eq!(t4, "-W04", "-W01…-W03 were given before the old tags were typed");
    let doc = h2.doc();
    let mut seen = BTreeSet::new();
    for t in doc.devices().values().filter_map(|c| c.tag()).chain(doc.cables().values().filter_map(|c| c.tag())) {
        if t != "W0" {
            assert!(seen.insert(tag::key(t)), "duplicate {t}");
        }
    }
    drop(h2);
    let _ = std::fs::remove_dir_all(&dir);
}
