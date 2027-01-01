//! The panel layout's commands: `enclosure` makes and changes the enclosure of a location; sizes are read
//! as typed.

use ecad_electrical::panel::commands::{EnclosureParams, plan_enclosure};
use ecad_model::objects::panel::{CutOutShape, Size2, Size3};
use ecad_model::{Document, IdAllocator, ListTag, Location, LocationId, Op};

fn project() -> Document {
    let mut doc = Document::default();
    doc.edit_parts(|p| p.project.locations = vec![Location::new(LocationId(0x10), ListTag::new("+CP1").unwrap())]);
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
            plate: None,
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
                draws: Default::default(),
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
        let _ = (Fix::Panel(PanelFix::Delete(rail)), Kind::DimensionOrphan);
    }

    #[test]
    fn each_button_of_a_panel_fix_says_what_it_runs() {
        let (item, device, page) = (ecad_model::PanelItemId(0x40), ecad_model::DeviceId(0x50), ecad_model::PageId(0x30));
        let (i, d, p) = (item.hex(), device.hex(), page.hex());
        let of =
            |f: PanelFix| -> Vec<(String, String)> { f.labels().into_iter().enumerate().map(|(k, l)| (l, f.line(k).unwrap())).collect::<Vec<_>>() };
        let said = |all: &[(&str, String)]| all.iter().map(|(l, c)| (l.to_string(), c.clone())).collect::<Vec<_>>();
        assert_eq!(of(PanelFix::CloseUp(item)), said(&[("Close up", format!("closeup {{\"item\":\"{i}\"}}"))]));
        let scale = format!("pageprops {{\"page\":\"{p}\",\"scale\":\"1:5\"}}");
        assert_eq!(of(PanelFix::UseScale(page, ecad_model::Scale::S5)), said(&[("Use 1:5", scale)]));
        let moved = format!("panelmove {{\"by\":[0,0],\"device\":\"{d}\",\"location\":\"move\"}}");
        let removed = format!("removefootprint {{\"device\":\"{d}\"}}");
        assert_eq!(of(PanelFix::FootprintLocation(device)), said(&[("Move to this panel", moved), ("Remove from panel", removed)]));
        assert_eq!(of(PanelFix::Delete(item)), said(&[("Delete", format!("deletepanelitem {{\"item\":\"{i}\"}}"))]));
        let shown = format!("pageprops {{\"page\":\"{p}\",\"show\":[\"plate\"]}}");
        assert_eq!(of(PanelFix::ShowFace(page, ecad_model::Face::Plate)), said(&[("Show it on the layout page", shown)]));
    }
}
