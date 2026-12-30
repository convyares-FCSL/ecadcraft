//! Images: their bytes are one `assets` row however many images have them, are not read on opening, are copied by Save
//! As, and stop nothing when they are gone from the file.

use ecad_file::disk::DiskProject;
use ecad_model::ImageId;
use ecad_model::objects::image::AssetHash;

use crate::common::*;
use crate::container::files::TempDir;

const ASSETS: redb::TableDefinition<[u8; 32], &[u8]> = redb::TableDefinition::new("assets");

fn picture() -> AssetHash {
    AssetHash(ecad_file::schema::asset_hash(PICTURE))
}

#[test]
fn a_picture_two_images_share_is_kept_once_and_opening_reads_neither() {
    let dir = TempDir::new("image-records");
    let (p, q) = (dir.path("p.ecadproj"), dir.path("q.ecadproj"));
    let mut f = fixture();
    drop(DiskProject::create(&p, PROJECT, &mut f.ledger, None, None, WRITER).unwrap());
    let mut o = DiskProject::open(&p, SEED ^ 1, WRITER).unwrap();
    assert_eq!(o.ledger.document(), f.ledger.document());
    let images: Vec<ImageId> = o.ledger.document().images().keys().copied().collect();
    assert_eq!(images.len(), 2);
    assert!(o.ledger.kept_asset(&picture()).is_none(), "opening reads no picture");
    assert_eq!(&*o.ledger.asset(&picture()).expect("read when asked for").bytes, PICTURE);
    o.project.save_as(&q, &mut o.ledger, None, WRITER).unwrap();
    drop(o);
    let again = DiskProject::open(&q, SEED ^ 2, WRITER).unwrap();
    assert!(again.project.project().has_asset(&picture()).unwrap(), "Save As took it along");
    let v = ecad_file::verify::verify(again.project.project().store());
    assert!(v.ok, "{:#?}", v.lines);
}

#[test]
fn a_file_without_the_picture_opens_saves_and_is_copied() {
    let dir = TempDir::new("image-gone");
    let (p, q) = (dir.path("p.ecadproj"), dir.path("q.ecadproj"));
    let mut f = fixture();
    drop(DiskProject::create(&p, PROJECT, &mut f.ledger, None, None, WRITER).unwrap());
    let db = redb::Database::open(&p).unwrap();
    let w = db.begin_write().unwrap();
    w.open_table(ASSETS).unwrap().remove(picture().0).unwrap();
    w.commit().unwrap();
    drop(db);
    let mut o = DiskProject::open(&p, SEED ^ 1, WRITER).unwrap();
    assert!(o.project.read_only().is_none(), "{:?}", o.project.read_only());
    assert!(!o.project.project().has_asset(&picture()).unwrap());
    o.ledger.undo(ecad_model::Author::User).unwrap();
    o.project.save(&mut o.ledger).unwrap();
    o.project.save_as(&q, &mut o.ledger, None, WRITER).unwrap();
    drop(o);
    let again = DiskProject::open(&q, SEED ^ 2, WRITER).unwrap();
    assert!(again.project.read_only().is_none(), "{:?}", again.project.read_only());
}

/// The rows of the history name the picture, so a clean-up leaves it, whether or not an image still has it.
#[test]
fn a_clean_up_leaves_every_picture_the_history_names() {
    let dir = TempDir::new("image-unused");
    let p = dir.path("p.ecadproj");
    let mut f = fixture();
    let (mut d, _) = DiskProject::create(&p, PROJECT, &mut f.ledger, None, None, WRITER).unwrap();
    let before = d.project_mut().remove_unused_assets().unwrap();
    assert_eq!((before.count, before.left), (0, 7), "the picture, the drawing from 3D, the panel's three part views, a test and the setup of tests");
    while !f.ledger.document().images().is_empty() {
        f.ledger.undo(ecad_model::Author::User).unwrap();
    }
    d.save(&mut f.ledger).unwrap();
    assert_eq!(d.project_mut().remove_unused_assets().unwrap(), before);
    assert!(d.project().has_asset(&picture()).unwrap());
}
