//! Enclosures and panel items are kept in their own `model:enclosure:` and `model:panel_item:` chunks; they, the
//! panel layout page, the footprint and the datasheet values come back the same when the project is opened, from
//! the snapshot and from the log.

use crate::common::*;
use crate::container::files::TempDir;
use ecad_file::{Project, Store};
use ecad_model::geometry::units::Mm;
use ecad_model::objects::panel::{PanelItemKind, Scale};
use ecad_model::objects::panel_labels::{LabelKey, LabelLook, LabelPlace, LabelShows, Labelled, Offset};
use ecad_model::*;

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
    for (name, every) in [("snap.ecad", lo), ("log.ecad", hi)] {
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
