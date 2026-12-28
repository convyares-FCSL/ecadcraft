//! Enclosures and panel items are kept in their own `model:enclosure:` and `model:panel_item:` chunks; they, the
//! panel layout page, the footprint and the datasheet values come back the same when the project is opened, from
//! the snapshot and from the log.

use crate::common::*;
use crate::container::files::TempDir;
use ecad_file::disk::DiskProject;
use ecad_file::{Project, Store};
use ecad_model::geometry::units::Mm;
use ecad_model::objects::panel::{PanelItemKind, Scale};
use ecad_model::objects::panel_labels::{LabelKey, LabelLook, LabelPlace, LabelShows, Labelled, Offset};
use ecad_model::objects::underlay::AssetHash;
use ecad_model::*;

const ASSETS: redb::TableDefinition<[u8; 32], &[u8]> = redb::TableDefinition::new("assets");

fn views() -> [AssetHash; 3] {
    [DEVICE_VIEW, PLATE_VIEW, DOOR_VIEW].map(|bytes| AssetHash(ecad_file::schema::asset_hash(bytes)))
}

#[test]
fn panel_records_come_back_from_the_snapshot_and_the_log() {
    let dir = TempDir::new("panel-records");
    let mut f = fixture();
    let doc = f.ledger.document().clone();
    let (e, enclosure) = doc.enclosures().iter().next().map(|(k, v)| (*k, v.clone())).expect("the fixture's enclosure");
    let overview = |p: &Page| matches!(&p.kind, PageKind::PanelLayout { enclosure, view, .. } if *enclosure == e && *view == Default::default());
    let (page, page_v) = doc.pages().iter().find(|(_, p)| overview(p)).map(|(k, v)| (*k, v.clone())).expect("its overview page");
    let (rail, rail_v) = doc.panel_items().iter().find(|(_, it)| it.is_rail()).map(|(k, v)| (*k, v.clone())).expect("its rail");
    let mut longer = rail_v.clone();
    if let PanelItemKind::Rail { length, .. } = &mut longer.kind {
        *length = Mm(520.0);
    }
    // Balloons for the BOM refs, the enclosure's dragged and the rail's deleted.
    let mut panel_labels = PanelLabels { tag: None, bom_ref: Some(LabelLook::Balloon), ..page_v.panel_labels.clone() };
    let bom_ref = |of| LabelKey { of, shows: LabelShows::BomRef };
    let dragged = LabelPlace::ByHand(Offset { x: Mm(-12.5), y: Mm(30.0) });
    panel_labels.set(bom_ref(Labelled::Enclosure), Some((LabelLook::Leader, dragged)));
    panel_labels.set(bom_ref(Labelled::Item(rail)), None);
    let kind = PageKind::PanelLayout { enclosure: e, scale: Scale::S5, view: Default::default() };
    let scaled = Page { kind, panel_labels, ..page_v.clone() };
    f.ledger
        .commit(
            Author::User,
            "panel edits",
            vec![
                Op::ModifyEnclosure { id: e, before: enclosure.clone(), after: Enclosure { door: None, ..enclosure } },
                Op::ModifyPanelItem { id: rail, before: rail_v, after: longer },
                Op::ModifyPage { id: page, before: page_v, after: scaled },
            ],
        )
        .unwrap();
    let (lo, hi) = ecad_file::schema::SNAPSHOT_EVERY_RANGE;
    for (name, every) in [("snap.ecadproj", lo), ("log.ecadproj", hi)] {
        let p = dir.path(name);
        Project::create(Store::create(&p).unwrap(), PROJECT, &f.ledger, Some(1), WRITER, every).unwrap();
        let opened = Project::open(Store::open(&p, true).unwrap(), SEED ^ 1, WRITER).unwrap();
        assert!(opened.project.read_only().is_none(), "{name}: {:?}", opened.project.read_only());
        let (a, b) = (opened.ledger.document(), f.ledger.document());
        assert_eq!(a.enclosures(), b.enclosures(), "{name}");
        assert_eq!(a.panel_items(), b.panel_items(), "{name}");
        assert_eq!(a.pages(), b.pages(), "{name}");
        assert_eq!(a.representations(), b.representations(), "{name}");
        assert_eq!(a.devices(), b.devices(), "{name}");
    }
}

/// The part views are written with the step that names them and copied by Save As, are not read on opening, and stay
/// through a clean-up once the footprint and the enclosure that named them are undone.
#[test]
fn part_views_are_kept_with_the_panel_and_read_only_when_asked_for() {
    let dir = TempDir::new("panel-views");
    let (p, q) = (dir.path("p.ecadproj"), dir.path("q.ecadproj"));
    let mut f = fixture();
    assert_eq!(f.ledger.document().part_views(), views().into_iter().collect());
    drop(DiskProject::create(&p, PROJECT, &mut f.ledger, None, None, WRITER).unwrap());
    let mut o = DiskProject::open(&p, SEED ^ 1, WRITER).unwrap();
    for view in views() {
        assert!(o.ledger.kept_asset(&view).is_none(), "opening reads no view");
        assert!(o.ledger.asset(&view).is_some(), "read when asked for");
    }
    o.project.save_as(&q, &mut o.ledger, None, WRITER).unwrap();
    drop(o);
    let mut again = DiskProject::open(&q, SEED ^ 2, WRITER).unwrap();
    while !again.ledger.document().part_views().is_empty() {
        again.ledger.undo(Author::User).unwrap();
    }
    again.project.save(&mut again.ledger).unwrap();
    assert_eq!(again.project.project_mut().remove_unused_assets().unwrap().count, 0);
    for view in views() {
        assert!(again.project.project().has_asset(&view).unwrap(), "an earlier step still names it");
    }
}

/// A project whose part views are gone from the file opens for writing, shows the same panel, takes a change, and is
/// copied.
#[test]
fn a_file_without_its_part_views_opens_saves_and_is_copied() {
    let dir = TempDir::new("panel-views-gone");
    let (p, q) = (dir.path("p.ecadproj"), dir.path("q.ecadproj"));
    let mut f = fixture();
    drop(DiskProject::create(&p, PROJECT, &mut f.ledger, None, None, WRITER).unwrap());
    let db = redb::Database::open(&p).unwrap();
    let w = db.begin_write().unwrap();
    for view in views() {
        w.open_table(ASSETS).unwrap().remove(view.0).unwrap();
    }
    w.commit().unwrap();
    drop(db);
    let mut o = DiskProject::open(&p, SEED ^ 1, WRITER).unwrap();
    assert!(o.project.read_only().is_none(), "{:?}", o.project.read_only());
    assert_eq!(o.ledger.document(), f.ledger.document());
    // A step that names the lost views itself: the enclosure's record before and after.
    let (e, before) = o.ledger.document().enclosures().iter().find(|(_, e)| e.in_3d.is_some()).map(|(k, v)| (*k, v.clone())).unwrap();
    let after = Enclosure { door: None, ..before.clone() };
    o.ledger.commit(Author::User, "No door", vec![Op::ModifyEnclosure { id: e, before, after }]).unwrap();
    o.project.save(&mut o.ledger).unwrap();
    o.project.save_as(&q, &mut o.ledger, None, WRITER).unwrap();
    let kept = o.ledger.document().clone();
    drop(o);
    let again = DiskProject::open(&q, SEED ^ 2, WRITER).unwrap();
    assert!(again.project.read_only().is_none(), "{:?}", again.project.read_only());
    assert_eq!(again.ledger.document(), &kept);
}
