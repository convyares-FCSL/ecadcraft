//! Drawing aids and loose parts are kept in their own
//! `model:aid:` and `model:loose_part:` chunks and come back the same when the project is opened,
//! from the snapshot and from the log.

use crate::common::*;
use crate::container::files::TempDir;
use ecad_file::{Project, Store};
use ecad_model::objects::aid::{Caption, ContinuationName};
use ecad_model::*;

#[test]
fn aids_come_back_from_the_snapshot_and_the_log() {
    let dir = TempDir::new("072f-aids");
    let mut f = fixture();
    let (a, b): (AidId, AidId) = (f.ids.fresh(), f.ids.fresh());
    let arrow = Aid::Continuation {
        name: Some(ContinuationName::new("24V").unwrap()),
        caption: Some(Caption::new("To the PSU").unwrap()),
        direction: Some(ecad_model::objects::aid::ReferenceDirection::To),
        link: None,
    };
    let boxed = Aid::Box(LocationBox { panel_temperature: Some(geometry::units::Celsius(35.0)), ..LocationBox::default() });
    f.ledger.commit(Author::User, "aids", vec![Op::CreateAid { id: a, aid: arrow }, Op::CreateAid { id: b, aid: boxed.clone() }]).unwrap();
    let after = Aid::Box(LocationBox { panel_temperature: Some(geometry::units::Celsius(40.0)), ..LocationBox::default() });
    f.ledger.commit(Author::User, "warmer", vec![Op::ModifyAid { id: b, before: boxed, after }]).unwrap();
    // Snapshot every transaction for one file, never for the other: both open the same aids.
    let (lo, hi) = ecad_file::schema::SNAPSHOT_EVERY_RANGE;
    for (name, every) in [("snap.ecadproj", lo), ("log.ecadproj", hi)] {
        let p = dir.path(name);
        Project::create(Store::create(&p).unwrap(), PROJECT, &f.ledger, Some(1), WRITER, every).unwrap();
        let opened = Project::open(Store::open(&p, true).unwrap(), SEED ^ 1, WRITER).unwrap();
        assert_eq!(opened.ledger.document().aids(), f.ledger.document().aids(), "{name}");
    }
}

/// Loose parts come back the same from the snapshot and from the log.
#[test]
fn loose_parts_come_back_from_the_snapshot_and_the_log() {
    use ecad_model::objects::devices::PartText;
    use ecad_model::objects::loose_part::{ItemUnit, LoosePart, Qty};
    use ecad_model::objects::parts::PartDescription as Description;
    let dir = TempDir::new("072f-loose");
    let mut f = fixture();
    let (a, b, gone): (LoosePartId, LoosePartId, LoosePartId) = (f.ids.fresh(), f.ids.fresh(), f.ids.fresh());
    let mut rail = LoosePart {
        location: Some(LocationId(0xc1)),
        function: Some(FunctionId(0xf1)),
        ..LoosePart::new(Description::new("DIN rail").unwrap(), Qty(1500))
    };
    rail.part.manufacturer = Some(PartText::new("Phoenix").unwrap());
    rail.part.manufacturer_part_no = Some(PartText::new("NS 35/7,5").unwrap());
    rail.part.supplier = None;
    rail.part.supplier_part_no = Some(PartText::new("0801733").unwrap());
    rail.part.unit = Some(ItemUnit::Metres);
    let ties = LoosePart::new(Description::new("Cable ties").unwrap(), Qty(100_000));
    let before = f.ledger.document().loose_parts().len();
    f.ledger
        .commit(
            Author::User,
            "loose parts",
            vec![
                Op::CreateLoosePart { id: a, part: rail.clone() },
                Op::CreateLoosePart { id: b, part: ties.clone() },
                Op::CreateLoosePart { id: gone, part: ties.clone() },
            ],
        )
        .unwrap();
    let mut longer = rail.clone();
    longer.part.qty = Some(Qty(2250));
    f.ledger
        .commit(Author::User, "edit", vec![Op::ModifyLoosePart { id: a, before: rail, after: longer }, Op::DeleteLoosePart { id: gone, part: ties }])
        .unwrap();
    assert_eq!(f.ledger.document().loose_parts().len(), before + 2);
    let (lo, hi) = ecad_file::schema::SNAPSHOT_EVERY_RANGE;
    for (name, every) in [("snap.ecadproj", lo), ("log.ecadproj", hi)] {
        let p = dir.path(name);
        Project::create(Store::create(&p).unwrap(), PROJECT, &f.ledger, Some(1), WRITER, every).unwrap();
        let opened = Project::open(Store::open(&p, true).unwrap(), SEED ^ 1, WRITER).unwrap();
        assert!(opened.project.read_only().is_none(), "{name}: {:?}", opened.project.read_only());
        assert_eq!(opened.ledger.document().loose_parts(), f.ledger.document().loose_parts(), "{name}");
    }
}
