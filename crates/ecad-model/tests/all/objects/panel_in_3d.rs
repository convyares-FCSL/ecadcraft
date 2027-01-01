//! What 3D last said of a panel, kept beside ECAD's own values: it reads strictly, is refused where it makes no sense,
//! names its part views, and a merge keeps a hand move on one branch and an update from 3D on the other.

use std::collections::BTreeMap;

use ecad_model::geometry::units::Mm;
use ecad_model::merge::apply;
use ecad_model::merge::state::{Inputs, Plan, Scope};
use ecad_model::naming::tag::{HighWater, TagState};
use ecad_model::objects::panel::in_3d::*;
use ecad_model::objects::panel::*;
use ecad_model::objects::underlay::AssetHash;
use ecad_model::{
    Author, Device, DeviceId, Document, EnclosureId, Form, Ledger, ListTag, Location, LocationId, Op, Page, PageId, PageKind, PanelItemId,
    Representation, RepresentationId, Role, Subject,
};

const ENC: EnclosureId = EnclosureId(0x5f_20);
const PAGE: PageId = PageId(0x5f_30);
const RAIL: PanelItemId = PanelItemId(0x5f_40);
const K1: RepresentationId = RepresentationId(0x5f_50);

fn device_in_3d(x: f64, view: u8) -> DeviceIn3d {
    DeviceIn3d {
        face: Face::Plate,
        at: FacePt::new(x, 596.5),
        turn: QuarterTurn::R0,
        part_no: Some("CON-45-A".parse().unwrap()),
        shape: Some(ShapeIn3d {
            size: DeviceSize::new(45.0, 90.0, Some(75.0)),
            front: Mm(82.5),
            picture: Picture { view: AssetHash([view; 32]), fits: Size2::new(45.0, 90.0) },
            from_left: Some(Picture { view: AssetHash([view + 0x10; 32]), fits: Size2::new(75.0, 90.0) }),
        }),
    }
}

fn enclosure_in_3d(drawing: u8, name: &str) -> EnclosureIn3d {
    EnclosureIn3d {
        link: LinkTo3d::Follows,
        taken: DrawingFingerprint(AssetHash([drawing; 32])),
        size: Size3::new(600.0, 800.0, 250.0),
        plate: SheetIn3d { size: Size2::new(530.0, 730.0), view: AssetHash([0xA0; 32]) },
        door: Some(SheetIn3d { size: Size2::new(598.0, 798.0), view: AssetHash([0xA1; 32]) }),
        room: Some(Mm(180.0)),
        left_out: vec![LeftOut { name: name.parse().unwrap(), why: WhyLeftOut::OffFace }],
    }
}

fn rail_in_3d(length: f64) -> ItemIn3d {
    ItemIn3d::Rail {
        face: Face::Plate,
        from: FacePt::new(20.0, 600.0),
        axis: Axis::Horizontal,
        length: Mm(length),
        profile: RailProfile::Ts35x7_5,
        part_no: None,
    }
}

/// A panel layout page with a rail and -K1 on it, made in ECAD.
fn base() -> Ledger {
    let loc = LocationId(0x5f_10);
    let mut doc = Document::default();
    doc.edit_parts(|p| {
        p.project.locations = vec![Location::new(loc, ListTag::new("+CP1").unwrap())];
        p.enclosures.insert(ENC, Enclosure::new(loc, Size3::new(600.0, 800.0, 250.0), Size2::new(530.0, 730.0)));
        let kind = PageKind::PanelLayout { enclosure: ENC, scale: Scale::S4, view: Default::default() };
        p.pages.insert(PAGE, Page { kind, ..Page::titled("Panel").unwrap() });
        p.page_order.push(PAGE);
        let kind = PanelItemKind::Rail {
            from: FacePt::new(20.0, 600.0),
            length: Mm(500.0),
            axis: Axis::Horizontal,
            profile: RailProfile::Ts35x7_5,
            part: Default::default(),
        };
        p.panel_items.insert(RAIL, PanelItem { enclosure: ENC, face: Face::Plate, kind, note: None, plate: None, in_3d: None });
        let device = DeviceId(0x5f_01);
        p.devices.insert(device, Device::default().with_tag(Some("-K1"), TagState::Fixed));
        let place = PanelPlacement { at: FacePt::new(100.0, 600.0), rail: Some(RAIL), ..Default::default() };
        p.representations.insert(
            K1,
            Representation {
                texts: Default::default(),
                description: None,
                subject: Subject::Device(device),
                page: PAGE,
                form: Form::Footprint(place),
                role: Role::Footprint,
                items: Vec::new(),
                connection_points: Default::default(),
                locked: false,
                draws: Default::default(),
            },
        );
    });
    Ledger::from_checkpoint(doc, 0, Vec::new(), 7).unwrap()
}

fn placement(d: &Document) -> PanelPlacement {
    d.representations()[&K1].form.footprint().unwrap().clone()
}

fn place(d: &Document, edit: impl Fn(&mut PanelPlacement)) -> Op {
    let before = d.representations()[&K1].clone();
    let mut place = placement(d);
    edit(&mut place);
    Op::ModifyRepresentation { id: K1, after: Representation { form: Form::Footprint(place), ..before.clone() }, before }
}

fn item(d: &Document, edit: impl Fn(&mut PanelItem)) -> Op {
    let before = d.panel_items()[&RAIL].clone();
    let mut after = before.clone();
    edit(&mut after);
    Op::ModifyPanelItem { id: RAIL, before, after }
}

fn enclosure(d: &Document, edit: impl Fn(&mut Enclosure)) -> Op {
    let before = d.enclosures()[&ENC].clone();
    let mut after = before.clone();
    edit(&mut after);
    Op::ModifyEnclosure { id: ENC, before, after }
}

/// One update from 3D: drawing `n`, in which -K1 stands at `x`.
fn update(d: &Document, n: u8, x: f64) -> Vec<Op> {
    vec![
        place(d, |p| {
            p.at = FacePt::new(x, 596.5);
            p.in_3d = Some(Box::new(device_in_3d(x, n)));
        }),
        item(d, |i| i.in_3d = Some(rail_in_3d(500.0))),
        enclosure(d, |e| e.in_3d = Some(Box::new(enclosure_in_3d(n, "Fan")))),
    ]
}

/// The merge of a branch that did `s` into one that did `t`, both from [`base`]; and the target, to commit it to.
fn merge(t: impl Fn(&Document) -> Vec<Op>, s: impl Fn(&Document) -> Vec<Op>) -> (Plan, Ledger) {
    let base = base();
    let a = base.document().clone();
    let (mut target, mut source) = (base.clone(), base);
    let (t, s) = (t(&a), s(&a));
    let mut scope = Scope::default();
    scope.add_ops(&t);
    scope.add_ops(&s);
    target.commit(Author::User, "t", t).unwrap();
    source.commit(Author::User, "s", s).unwrap();
    let high = HighWater::default();
    let inp = Inputs {
        ancestor: &a,
        target: target.document(),
        source: source.document(),
        scope: &scope,
        target_name: "main",
        source_name: "branch",
        keep_project_key: &|_| true,
        high: &high,
        edit_rule: &|_, _, v| Ok(v.to_string()),
        join: &|_, _, _| Err("no".into()),
    };
    (apply::plan(&inp, &BTreeMap::new()), target)
}

fn merged((plan, mut target): (Plan, Ledger)) -> Document {
    assert!(plan.conflicts.is_empty(), "{:?}", plan.conflicts);
    if !plan.ops.is_empty() {
        target.commit(Author::User, "merge", plan.ops).unwrap();
    }
    target.document().clone()
}

#[test]
fn a_move_by_hand_and_an_update_from_3d_on_two_branches_are_both_kept() {
    // 3D sends a new picture and says where the device stands, which ECAD already has; the other branch moves it.
    let pictures = |d: &Document| {
        vec![
            place(d, |p| p.in_3d = Some(Box::new(device_in_3d(100.0, 7)))),
            item(d, |i| i.in_3d = Some(rail_in_3d(500.0))),
            enclosure(d, |e| e.in_3d = Some(Box::new(enclosure_in_3d(7, "Fan")))),
        ]
    };
    let by_hand = |d: &Document| {
        vec![
            place(d, |p| p.at = FacePt::new(200.0, 600.0)),
            item(d, |i| i.note = Some("Starters".parse().unwrap())),
            enclosure(d, |e| e.size = Size3::new(600.0, 900.0, 250.0)),
        ]
    };
    for d in [merged(merge(pictures, by_hand)), merged(merge(by_hand, pictures))] {
        let p = placement(&d);
        assert_eq!((p.at, p.in_3d.as_deref()), (FacePt::new(200.0, 600.0), Some(&device_in_3d(100.0, 7))));
        let i = &d.panel_items()[&RAIL];
        assert_eq!((i.note.as_ref().map(ToString::to_string).as_deref(), &i.in_3d), (Some("Starters"), &Some(rail_in_3d(500.0))));
        let e = &d.enclosures()[&ENC];
        assert_eq!((e.size.height, e.in_3d.as_deref()), (Mm(900.0), Some(&enclosure_in_3d(7, "Fan"))));
    }
}

#[test]
fn one_drawing_taken_on_two_branches_asks_nothing() {
    let d = merged(merge(|d| update(d, 7, 110.0), |d| update(d, 7, 110.0)));
    assert_eq!(placement(&d).in_3d.as_deref(), Some(&device_in_3d(110.0, 7)));
}

#[test]
fn two_drawings_taken_on_two_branches_ask_in_words() {
    let (plan, _) = merge(|d| update(d, 7, 110.0), |d| update(d, 8, 120.0));
    // The rail was the same in both.
    assert_eq!(plan.conflicts.len(), 2, "{:?}", plan.conflicts);
    let words = format!("{:?}", plan.conflicts);
    for want in [
        "the last update from 3D",
        "follows 3D, drawing 07070707…",
        "follows 3D, drawing 08080808…",
        "left out: Fan (on no face)",
        "on the plate at 110, 596.5; in 3D on the plate at 110, 596.5",
        "in 3D on the plate at 120, 596.5, 45 × 90 × 75, part CON-45-A, front 82.5 mm",
    ] {
        assert!(words.contains(want), "{want} in {words}");
    }
    assert!(!words.contains("size and parts"), "ECAD's own size is no question: {words}");
}

#[test]
fn what_3d_said_is_refused_where_it_makes_no_sense() {
    let mut l = base();
    let start = l.document().clone();
    let cut = ItemIn3d::CutOut { face: Face::DoorOutside, at: FacePt::new(1.0, 1.0), shape: CutOutShape::Round { diameter: Mm(22.5) } };
    let flat = |mut e: EnclosureIn3d| {
        e.plate.size = Size2::new(0.0, 730.0);
        e
    };
    let shaped = |f: &dyn Fn(&mut ShapeIn3d)| {
        let mut d = device_in_3d(1.0, 7);
        d.shape.iter_mut().for_each(f);
        d
    };
    let cases: Vec<(&str, Op)> = vec![
        ("a rail that is a cut-out in 3D", item(&start, |i| i.in_3d = Some(cut.clone()))),
        ("a rail of no length", item(&start, |i| i.in_3d = Some(rail_in_3d(0.0)))),
        ("a device at no number", place(&start, |p| p.in_3d = Some(Box::new(device_in_3d(f64::NAN, 7))))),
        ("a front that is no number", place(&start, |p| p.in_3d = Some(Box::new(shaped(&|s| s.front = Mm(f64::INFINITY)))))),
        ("a size of nothing", place(&start, |p| p.in_3d = Some(Box::new(shaped(&|s| s.size.width = Mm(0.0)))))),
        ("an outline of nothing", place(&start, |p| p.in_3d = Some(Box::new(shaped(&|s| s.from_left.as_mut().unwrap().fits.width = Mm(0.0)))))),
        ("a flat plate", enclosure(&start, |e| e.in_3d = Some(Box::new(flat(enclosure_in_3d(7, "Fan")))))),
    ];
    for (what, op) in cases {
        assert!(l.commit(Author::User, "refused", vec![op]).is_err(), "{what}");
        assert_eq!(l.document(), &start, "{what}: a refused step changes nothing");
    }
}

/// Every part view a step names, before and after, is one a save puts in the file and that may be lost.
#[test]
fn a_step_names_its_part_views() {
    let mut l = base();
    let ops = update(l.document(), 7, 110.0);
    let named = |op: &Op| op.assets().iter().map(|h| h.0[0]).collect::<Vec<_>>();
    assert_eq!(ops.iter().map(named).collect::<Vec<_>>(), [vec![7, 0x17], vec![], vec![0xA0, 0xA1]]);
    l.commit(Author::User, "update", ops).unwrap();
    let ops = update(l.document(), 8, 110.0);
    assert_eq!(ops.iter().map(named).collect::<Vec<_>>(), [vec![7, 0x17, 8, 0x18], vec![], vec![0xA0, 0xA1]]);
    for op in &ops {
        assert_eq!(op.pictures(), op.assets());
    }
    assert_eq!(l.document().part_views().iter().map(|h| h.0[0]).collect::<Vec<_>>(), [7, 0x17, 0xA0, 0xA1]);
}

#[test]
fn the_records_read_only_as_they_are_written() {
    let hex = |n: u8| format!("{n:02x}").repeat(32);
    let placed = PanelPlacement { in_3d: Some(Box::new(device_in_3d(102.5, 7))), ..Default::default() };
    let text = serde_json::to_string(&placed).unwrap();
    let want = format!(
        r#""in_3d":{{"face":"plate","at":{{"x":102.5,"y":596.5}},"part_no":"CON-45-A","shape":{{"size":{{"width":45.0,"height":90.0,"depth":75.0}},"front":82.5,"picture":{{"view":"{}","fits":{{"width":45.0,"height":90.0}}}},"from_left":{{"view":"{}","fits":{{"width":75.0,"height":90.0}}}}}}}}"#,
        hex(7),
        hex(0x17)
    );
    assert!(text.contains(&want), "{text}");
    assert_eq!(serde_json::from_str::<PanelPlacement>(&text).unwrap(), placed);
    assert!(serde_json::from_str::<PanelPlacement>(&text.replace("\"front\"", "\"depth\"")).is_err());

    // A stand-in box has a place and nothing else.
    let stand_in = DeviceIn3d { shape: None, ..device_in_3d(102.5, 7) };
    let text = serde_json::to_string(&stand_in).unwrap();
    assert_eq!(text, r#"{"face":"plate","at":{"x":102.5,"y":596.5},"part_no":"CON-45-A"}"#);
    assert_eq!(serde_json::from_str::<DeviceIn3d>(&text).unwrap(), stand_in);
    assert_eq!(stand_in.words(), "on the plate at 102.5, 596.5, no size, part CON-45-A");
    let placed = PanelPlacement { in_3d: Some(Box::new(stand_in)), ..Default::default() };
    assert_eq!(ecad_model::Form::Footprint(placed).views().count(), 0, "it has no picture");

    let e = enclosure_in_3d(7, "Fan");
    let text = serde_json::to_string(&e).unwrap();
    assert!(!text.contains("link"), "following is the default: {text}");
    assert!(text.contains(r#""left_out":[{"name":"Fan","why":"off_face"}]"#), "{text}");
    assert_eq!(serde_json::from_str::<EnclosureIn3d>(&text).unwrap(), e);
    assert!(serde_json::from_str::<EnclosureIn3d>(&text.replace("\"off_face\"", "\"on_face\"")).is_err());
    let detached = EnclosureIn3d { link: LinkTo3d::Detached, door: None, room: None, left_out: Vec::new(), ..e };
    let text = serde_json::to_string(&detached).unwrap();
    assert!(text.contains(r#""link":"detached""#) && !text.contains("door") && !text.contains("room") && !text.contains("left_out"), "{text}");

    let text = serde_json::to_string(&rail_in_3d(450.0)).unwrap();
    assert_eq!(text, r#"{"rail":{"face":"plate","from":{"x":20.0,"y":600.0},"axis":"horizontal","length":450.0,"profile":"ts35x7.5"}}"#);
    assert!(serde_json::from_str::<ItemIn3d>(&text.replace("}}", ",\"width\":35.0}}")).is_err());

    // How devices are drawn is left out while it is by scale, and leaves a page the overview.
    assert_eq!(serde_json::to_string(&PanelView::default()).unwrap(), "{}");
    let view = PanelView { device_detail: DeviceDetail::Off, ..Default::default() };
    assert_eq!(serde_json::to_string(&view).unwrap(), r#"{"device_detail":"off"}"#);
    assert!(view.is_overview() && !view.is_default());
    assert!(serde_json::from_str::<PanelView>(r#"{"device_detail":"some"}"#).is_err());
}
