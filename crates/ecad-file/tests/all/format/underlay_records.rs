//! Underlays are kept in their own `model:underlay:` chunks and their DXF in the `assets` table: both come back the
//! same when the project is opened, from the snapshot and from the log, and through Save As. A file that lacks an
//! underlay's DXF opens read-only, naming it; a save whose DXF was never kept is refused.

use crate::common::*;
use crate::container::files::TempDir;
use ecad_file::disk::DiskProject;
use ecad_file::{Project, Store};
use ecad_model::objects::underlay::{Asset, AssetHash, DXF_MEDIA};
use ecad_model::*;

const ASSETS: redb::TableDefinition<[u8; 32], &[u8]> = redb::TableDefinition::new("assets");

fn the_underlay(l: &Ledger) -> (UnderlayId, Underlay) {
    l.document().underlays().iter().next().map(|(k, v)| (*k, v.clone())).expect("the fixture's underlay")
}

#[test]
fn an_underlay_and_its_dxf_come_back_from_the_snapshot_and_the_log() {
    let dir = TempDir::new("underlay-records");
    let mut f = fixture();
    let (id, u) = the_underlay(&f.ledger);
    let mut moved = u.clone();
    moved.at = Pt::new(20.0, 15.0);
    f.ledger.commit(Author::User, "move", vec![Op::ModifyUnderlay { id, before: Box::new(u.clone()), after: Box::new(moved) }]).unwrap();
    let (lo, hi) = ecad_file::schema::SNAPSHOT_EVERY_RANGE;
    for (name, every) in [("snap.ecadproj", lo), ("log.ecadproj", hi)] {
        let p = dir.path(name);
        Project::create(Store::create(&p).unwrap(), PROJECT, &f.ledger, Some(1), WRITER, every).unwrap();
        let opened = Project::open(Store::open(&p, true).unwrap(), SEED ^ 1, WRITER).unwrap();
        assert!(opened.project.read_only().is_none(), "{name}: {:?}", opened.project.read_only());
        assert_eq!(opened.ledger.document().underlays(), f.ledger.document().underlays(), "{name}");
        let kept = opened.ledger.kept_asset(&u.dxf).expect("the DXF is kept on open");
        assert_eq!((kept.media.as_str(), &*kept.bytes), (DXF_MEDIA, DXF), "{name}");
    }
}

#[test]
fn save_as_of_an_opened_project_keeps_the_dxf() {
    let dir = TempDir::new("underlay-save-as");
    let (a, b) = (dir.path("a.ecadproj"), dir.path("b.ecadproj"));
    let mut f = fixture();
    let (d, _) = DiskProject::create(&a, PROJECT, &mut f.ledger, None, None, WRITER).unwrap();
    drop(d);
    let mut o = DiskProject::open(&a, SEED ^ 2, WRITER).unwrap();
    let (id, u) = the_underlay(&o.ledger);
    let mut scaled = u.clone();
    scaled.scale = 1.0;
    o.ledger.commit(Author::User, "scale", vec![Op::ModifyUnderlay { id, before: Box::new(u.clone()), after: Box::new(scaled) }]).unwrap();
    o.project.save_as(&b, &mut o.ledger, None, WRITER).unwrap();
    drop(o);
    let again = DiskProject::open(&b, SEED ^ 3, WRITER).unwrap();
    assert!(again.project.read_only().is_none(), "{:?}", again.project.read_only());
    assert_eq!(the_underlay(&again.ledger).1.scale, 1.0);
    assert!(again.ledger.kept_asset(&u.dxf).is_some());
}

#[test]
fn a_file_that_lacks_the_dxf_opens_read_only_and_names_it() {
    let dir = TempDir::new("underlay-missing");
    let p = dir.path("p.ecadproj");
    let mut f = fixture();
    let (d, _) = DiskProject::create(&p, PROJECT, &mut f.ledger, None, None, WRITER).unwrap();
    drop(d);
    let (_, u) = the_underlay(&f.ledger);
    let db = redb::Database::open(&p).unwrap();
    let w = db.begin_write().unwrap();
    w.open_table(ASSETS).unwrap().remove(u.dxf.0).unwrap();
    w.commit().unwrap();
    drop(db);
    let o = DiskProject::open(&p, SEED ^ 1, WRITER).unwrap();
    assert!(o.project.read_only().is_some());
    let why = o.report.damage.as_ref().expect("the damage is reported").detail.clone();
    assert!(why.contains("kept drawing of the underlay on page 1") && why.contains(&u.dxf.hex()), "{why}");
    assert_eq!(o.ledger.document().underlays().len(), 1, "the project is shown as it is");
}

#[test]
fn a_save_whose_dxf_was_never_kept_is_refused() {
    let dir = TempDir::new("underlay-unkept");
    let p = dir.path("p.ecadproj");
    let mut f = fixture();
    let (mut d, _) = DiskProject::create(&p, PROJECT, &mut f.ledger, None, None, WRITER).unwrap();
    let (id, u) = the_underlay(&f.ledger);
    let other = Underlay { dxf: AssetHash([0xAB; 32]), ..u.clone() };
    f.ledger.commit(Author::User, "swap", vec![Op::ModifyUnderlay { id, before: Box::new(u), after: Box::new(other) }]).unwrap();
    let e = d.save(&mut f.ledger).unwrap_err().to_string();
    assert!(e.contains(&"ab".repeat(32)), "{e}");
    // Kept under the wrong hash: refused too, never stored under a hash that is not its own.
    f.ledger.keep_asset(AssetHash([0xAB; 32]), Asset { media: DXF_MEDIA.into(), bytes: b"other".as_slice().into() });
    assert!(d.save(&mut f.ledger).is_err());
    drop(d);
    let o = DiskProject::open(&p, SEED ^ 1, WRITER).unwrap();
    assert!(o.project.read_only().is_none());
}

#[test]
fn undo_past_the_snapshot_finds_the_older_dxf_in_the_file_and_save_as_copies_it() {
    let dir = TempDir::new("underlay-undo-past");
    let (a, b) = (dir.path("a.ecadproj"), dir.path("b.ecadproj"));
    let mut f = fixture();
    let (id, u) = the_underlay(&f.ledger);
    // Another DXF in its place, then enough edits that the file's snapshot lies after it.
    let newer: &[u8] = b"0\nSECTION\n2\nENTITIES\n0\nLINE\n8\nVISIBLE\n10\n0\n20\n0\n11\n5\n21\n5\n0\nENDSEC\n0\nEOF\n";
    let hash = AssetHash(ecad_file::schema::asset_hash(newer));
    f.ledger.keep_asset(hash, Asset { media: DXF_MEDIA.into(), bytes: newer.into() });
    let swapped = Underlay { dxf: hash, ..u.clone() };
    f.ledger.commit(Author::User, "swap", vec![Op::ModifyUnderlay { id, before: Box::new(u.clone()), after: Box::new(swapped.clone()) }]).unwrap();
    let mut at = swapped;
    let (every, _) = ecad_file::schema::SNAPSHOT_EVERY_RANGE;
    for i in 0..every * 2 {
        let moved = Underlay { at: Pt::new(i as f64, 0.0), ..at.clone() };
        f.ledger.commit(Author::User, "move", vec![Op::ModifyUnderlay { id, before: Box::new(at), after: Box::new(moved.clone()) }]).unwrap();
        at = moved;
    }
    Project::create(Store::create(&a).unwrap(), PROJECT, &f.ledger, Some(1), WRITER, every).unwrap();
    let mut o = DiskProject::open(&a, SEED ^ 4, WRITER).unwrap();
    assert!(o.ledger.kept_asset(&u.dxf).is_none(), "the older DXF is not kept on open");
    while the_underlay(&o.ledger).1.dxf != u.dxf {
        o.ledger.undo(Author::User).unwrap();
    }
    let found = o.ledger.asset(&u.dxf).expect("read from the file's history");
    assert_eq!(&*found.bytes, DXF);
    o.project.save_as(&b, &mut o.ledger, None, WRITER).unwrap();
    drop(o);
    let again = DiskProject::open(&b, SEED ^ 5, WRITER).unwrap();
    assert!(again.project.read_only().is_none(), "{:?}", again.project.read_only());
    assert_eq!(again.ledger.kept_asset(&u.dxf).map(|a| &*a.bytes), Some(DXF));
}
