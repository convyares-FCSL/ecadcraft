//! Tag marks: a snapshot's `model:meta` tag marks are a cache of what the history gives, cable tags
//! and deleted tags included; Verify fails a snapshot whose marks differ.

use std::path::Path;

use crate::common::*;
use crate::container::files::TempDir;
use ecad_file::chain;
use ecad_file::chunks::{META_KEY, ModelMeta};
use ecad_file::compact::{self, Names};
use ecad_file::schema::{self, BranchId, RowKind};
use ecad_file::{Project, Store};
use ecad_model::naming::tag::{HighWater, note_ops};
use ecad_model::*;

fn cable(tag: &str) -> Cable {
    Cable { tag: ecad_model::naming::tag::TagSlot::of_text(Some(tag), Default::default()), cores: Vec::new(), ..Default::default() }
}

/// Cables `-W01` and `-W02`, then `-W02` deleted, then lines: the snapshot (every 16) is after the
/// deletion.
fn history() -> Ledger {
    let mut f = fixture();
    let (w1, w2): (CableId, CableId) = (f.ids.fresh(), f.ids.fresh());
    f.commit("Cables", vec![Op::CreateCable { id: w1, cable: cable("-W01") }, Op::CreateCable { id: w2, cable: cable("-W02") }]);
    f.commit("Delete", vec![Op::DeleteCable { id: w2, cable: cable("-W02") }]);
    for i in 0..20 {
        let id: ItemId = f.ids.fresh();
        let kind = ItemKind::Primitive(Primitive::Line { a: Pt::new(f64::from(i), 0.0), b: Pt::new(0.0, 1.0) });
        f.commit("LINE", vec![Op::AddItem { id, item: Item::new(f.page, style(f.layer), kind) }]);
    }
    f.ledger
}

fn create(path: &Path, ledger: &Ledger) {
    let store = Store::create(path).unwrap();
    Project::create(store, PROJECT, ledger, Some(1), WRITER, 16).unwrap();
}

/// Each snapshot row of main and its `model:meta`.
fn snapshots(path: &Path) -> Vec<(schema::VersionRecord, ModelMeta)> {
    let s = Store::open(path, false).unwrap();
    let r = s.reader().unwrap();
    let main = BranchId::main_of(PROJECT.0);
    let mut out = Vec::new();
    for k in [RowKind::VERSION, RowKind::REVISION, RowKind::Auto] {
        for v in r.versions(main, k).unwrap() {
            let h = chain::parse_hex(&v.chunks[META_KEY]).unwrap();
            let meta: ModelMeta = compact::read(&r.chunk_body(&h).unwrap(), &Names::default()).unwrap();
            out.push((v, meta));
        }
    }
    out
}

#[test]
fn a_save_caches_the_marks_the_history_gives_with_cable_tags() {
    let dir = TempDir::new("tag-marks-new");
    let p = dir.path("p.ecadproj");
    let l = history();
    create(&p, &l);
    let mut with_cables = 0;
    for (v, meta) in snapshots(&p) {
        let mut want = HighWater::new();
        for tx in l.log().iter().take(v.point.seq as usize) {
            note_ops(&mut want, &tx.ops);
        }
        assert_eq!(meta.tag_high, want, "{}", v.name);
        with_cables += usize::from(meta.tag_high.get("W") == Some(&2));
    }
    assert!(with_cables > 0, "a snapshot after the deletion counts -W02");
    let o = Project::open(Store::open(&p, false).unwrap(), 1, WRITER).unwrap();
    assert!(o.report.snapshot_seq > 0, "opened from a snapshot");
    assert_eq!(o.project.base_tag_high().get("W"), Some(&2), "-W02 was deleted before the snapshot: its number stays used");
}

#[test]
fn verify_fails_a_snapshot_whose_marks_differ_from_the_history() {
    let dir = TempDir::new("tag-marks-verify");
    let p = dir.path("p.ecadproj");
    let l = history();
    create(&p, &l);
    assert!(ecad_file::verify::verify(&Store::open(&p, false).unwrap()).ok);
    // Every automatic snapshot's marks without the cables, where the history gives -W02.
    let mut stale = Vec::new();
    {
        let store = Store::open(&p, true).unwrap();
        let main = BranchId::main_of(PROJECT.0);
        let rows = store.reader().unwrap().versions(main, RowKind::Auto).unwrap();
        let mut w = store.writer().unwrap();
        for mut rec in rows {
            let mut high = HighWater::new();
            for tx in l.log().iter().take(rec.point.seq as usize) {
                let kept: Vec<Op> = tx.ops.iter().filter(|op| !matches!(op, Op::CreateCable { .. } | Op::DeleteCable { .. })).cloned().collect();
                note_ops(&mut high, &kept);
            }
            let body = compact::write(&ModelMeta { tag_high: high }, &mut Names::default(), 0).unwrap();
            let h = schema::chunk_hash(&body);
            w.put_chunk(&h, &body).unwrap();
            rec.chunks.insert(META_KEY.into(), chain::hex(&h));
            w.put_version(main, &rec).unwrap();
            stale.push(rec.name.clone());
        }
        w.commit().unwrap();
    }
    let v = ecad_file::verify::verify(&Store::open(&p, false).unwrap());
    assert!(!v.ok && stale.iter().all(|n| v.failures.iter().any(|f| f.contains(n.as_str()) && f.contains("tag numbers"))), "{:#?}", v.lines);
}
