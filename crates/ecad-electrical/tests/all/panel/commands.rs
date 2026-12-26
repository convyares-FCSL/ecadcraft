//! The panel layout's commands: `enclosure` makes and changes the enclosure of a location; sizes are read
//! as typed.

use ecad_electrical::panel::commands::{EnclosureParams, plan_enclosure};
use ecad_model::objects::panel::{CutOutShape, Size2, Size3};
use ecad_model::{Document, IdAllocator, ListCode, Location, LocationId, Op};

fn project() -> Document {
    let mut doc = Document::default();
    doc.edit_parts(|p| p.project.locations = vec![Location::new(LocationId(0x10), ListCode::new("+CP1").unwrap())]);
    doc
}

fn params(size: Option<&str>) -> EnclosureParams {
    EnclosureParams { location: "+cp1".into(), size: size.map(Into::into), ..Default::default() }
}

#[test]
fn sizes_read_as_typed() {
    assert_eq!(Size3::read("600x800x250"), Some(Size3::new(600.0, 800.0, 250.0)));
    assert_eq!(Size3::read("600 × 800 × 250"), Some(Size3::new(600.0, 800.0, 250.0)));
    assert_eq!(Size2::read("530X730"), Some(Size2::new(530.0, 730.0)));
    assert_eq!(Size3::read("600x800"), None);
    assert!(matches!(CutOutShape::read("22.5"), Some(CutOutShape::Round { .. })));
    assert!(matches!(CutOutShape::read("92x92"), Some(CutOutShape::Rect { .. })));
}

#[test]
fn enclosure_makes_one_then_changes_it_and_a_default_plate_follows_the_size() {
    let mut doc = project();
    let mut ids = IdAllocator::seeded(7);
    let (id, op) = plan_enclosure(&doc, &mut ids, &params(None)).unwrap();
    let Some(Op::CreateEnclosure { enclosure, .. }) = op.clone() else { panic!("a new enclosure: {op:?}") };
    assert!(enclosure.door.is_some(), "a new enclosure has a door");
    doc.edit_parts(|p| {
        p.enclosures.insert(id, enclosure.clone());
    });
    let (again, op) = plan_enclosure(&doc, &mut ids, &params(Some("800x1000x300"))).unwrap();
    assert_eq!(again, id);
    let Some(Op::ModifyEnclosure { after, .. }) = op else { panic!("a change") };
    assert_eq!(after.size, Size3::new(800.0, 1000.0, 300.0));
    assert!(after.plate.width.0 > enclosure.plate.width.0, "the default plate follows the outer size");
    assert_eq!(after.door, Some(after.size.front()));
    assert!(plan_enclosure(&doc, &mut ids, &params(Some("big"))).is_err());
    assert!(plan_enclosure(&doc, &mut ids, &EnclosureParams { location: "+X9".into(), ..Default::default() }).is_err());
}

mod items {
    use ecad_electrical::panel::commands::plan_delete_panel_item;
    use ecad_model::geometry::units::Mm;
    use ecad_model::objects::panel::{Axis, Face, FacePt, RailProfile};
    use ecad_model::{
        DeviceId, EnclosureId, Form, Op, PageId, PanelItem, PanelItemId, PanelItemKind, PanelPlacement, Representation, RepresentationId, Role,
        Subject,
    };

    const RAIL: PanelItemId = PanelItemId(0x40);

    #[test]
    fn deleting_a_rail_takes_its_footprints_off_it_and_leaves_them_where_they_are() {
        let mut doc = super::project();
        let rail = PanelItem {
            enclosure: EnclosureId(0x20),
            face: Face::Plate,
            note: None,
            kind: PanelItemKind::Rail {
                from: FacePt::new(20.0, 600.0),
                length: Mm(500.0),
                axis: Axis::Horizontal,
                profile: RailProfile::Ts35x7_5,
                part: Default::default(),
            },
            in_3d: None,
        };
        let place = PanelPlacement { face: Face::Plate, at: FacePt::new(60.0, 600.0), rail: Some(RAIL), ..Default::default() };
        doc.edit_parts(|p| {
            p.panel_items.insert(RAIL, rail);
            let r = Representation {
                texts: Default::default(),
                description: None,
                subject: Subject::Device(DeviceId(0x50)),
                page: PageId(0x30),
                form: Form::Footprint(place.clone()),
                role: Role::Footprint,
                items: Vec::new(),
                connection_points: Default::default(),
                locked: false,
            };
            p.representations.insert(RepresentationId(0x60), r);
        });
        let ops = plan_delete_panel_item(&doc, RAIL).unwrap();
        assert_eq!(ops.len(), 2, "{ops:?}");
        let Op::ModifyRepresentation { after, .. } = &ops[0] else { panic!("the footprint first: {ops:?}") };
        let Form::Footprint(p) = &after.form else { panic!("a footprint") };
        assert_eq!((p.rail, p.at), (None, place.at));
        assert!(matches!(ops[1], Op::DeletePanelItem { id: RAIL, .. }));
        assert!(plan_delete_panel_item(&doc, PanelItemId(0x99)).is_err());
    }
}

mod fixes {
    use ecad_electrical::checks::{Fix, Kind};
    use ecad_electrical::panel::checks::PanelFix;

    #[test]
    fn each_panel_fix_runs_one_command_per_button() {
        let rail = ecad_model::PanelItemId(0x40);
        let d = ecad_model::DeviceId(0x50);
        let page = ecad_model::PageId(0x30);
        let cases = [
            (PanelFix::CloseUp(rail), vec!["closeup"]),
            (PanelFix::UseSize(rail, 60.0, 100.0), vec!["trunking"]),
            (PanelFix::UseScale(page, ecad_model::Scale::S5), vec!["pageprops"]),
            (PanelFix::FootprintLocation(d), vec!["panelmove", "removefootprint"]),
            (PanelFix::Delete(rail), vec!["deletepanelitem"]),
        ];
        for (f, commands) in cases {
            assert_eq!(f.labels().len(), commands.len(), "{f:?}");
            for (k, c) in commands.iter().enumerate() {
                assert_eq!(f.command(k).map(|x| x.0), Some(*c), "{f:?} button {k}");
            }
            assert!(f.command(commands.len()).is_none());
        }
        assert_eq!(PanelFix::UseSize(rail, 60.0, 100.0).labels(), vec!["Use 60 \u{d7} 100".to_string()]);
        let _ = (Fix::Panel(PanelFix::Delete(rail)), Kind::DimensionOrphan);
    }
}
