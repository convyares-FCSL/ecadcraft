//! A panel layout page's labels: a merge keeps each person's changes, and a label changed on both sides is one conflict
//! in words; labels are refused where they make no sense.

use std::collections::BTreeMap;

use ecad_model::geometry::units::Mm;
use ecad_model::merge::apply;
use ecad_model::merge::state::{Inputs, Plan, Scope};
use ecad_model::naming::tag::{HighWater, TagState};
use ecad_model::objects::panel::{Enclosure, Face, FacePt, PanelPlacement, QuarterTurn, Scale, Size2, Size3};
use ecad_model::objects::panel_labels::{LabelKey, LabelLook, LabelPlace, LabelShows, Labelled, Offset, OwnLabel, PanelLabels};
use ecad_model::{
    Author, Device, DeviceId, Document, EnclosureId, Form, Ledger, ListCode, Location, LocationId, Op, Page, PageId, PageKind, Representation,
    RepresentationId, Role, Subject,
};

const PAGE: PageId = PageId(0x5e_30);

fn tag(n: u128) -> LabelKey {
    LabelKey { of: Labelled::Footprint(RepresentationId(0x5e_50 + n)), shows: LabelShows::Tag }
}

/// A panel layout page with -K1 and -K2 on it.
fn base() -> Ledger {
    let (loc, enc) = (LocationId(0x5e_10), EnclosureId(0x5e_20));
    let mut doc = Document::default();
    doc.edit_parts(|p| {
        p.project.locations = vec![Location::new(loc, ListCode::new("+CP1").unwrap())];
        p.enclosures.insert(enc, Enclosure::new(loc, Size3::new(600.0, 800.0, 250.0), Size2::new(530.0, 730.0)));
        let kind = PageKind::PanelLayout { enclosure: enc, scale: Scale::S4, view: Default::default() };
        p.pages.insert(PAGE, Page { kind, ..Page::titled("Panel").unwrap() });
        p.page_order.push(PAGE);
        for n in 1..=2 {
            let id = DeviceId(0x5e_00 + n);
            p.devices.insert(id, Device::default().with_tag(Some(format!("-K{n}").as_str()), TagState::Fixed));
            let at = FacePt::new(100.0 * n as f64, 300.0);
            p.representations.insert(
                RepresentationId(0x5e_50 + n),
                Representation {
                    texts: Default::default(),
                    description: None,
                    subject: Subject::Device(id),
                    page: PAGE,
                    form: Form::Footprint(PanelPlacement { face: Face::Plate, at, turn: QuarterTurn::R0, rail: None, in_3d: None }),
                    role: Role::Footprint,
                    items: Vec::new(),
                    connection_points: Default::default(),
                    locked: false,
                },
            );
        }
    });
    Ledger::from_checkpoint(doc, 0, Vec::new(), 7).unwrap()
}

fn change(d: &Document, edit: impl Fn(&mut PanelLabels)) -> Op {
    let before = d.pages()[&PAGE].clone();
    let mut after = before.clone();
    edit(&mut after.panel_labels);
    Op::ModifyPage { id: PAGE, before, after }
}

fn merge(t_edit: impl Fn(&mut PanelLabels), s_edit: impl Fn(&mut PanelLabels)) -> (Plan, Ledger) {
    let base = base();
    let a = base.document().clone();
    let (mut t, mut s) = (base.clone(), base.clone());
    let (t_op, s_op) = (change(&a, t_edit), change(&a, s_edit));
    let mut scope = Scope::default();
    scope.add_ops(std::slice::from_ref(&t_op));
    scope.add_ops(std::slice::from_ref(&s_op));
    t.commit(Author::User, "t", vec![t_op]).unwrap();
    s.commit(Author::User, "s", vec![s_op]).unwrap();
    let high = HighWater::default();
    let inp = Inputs {
        ancestor: &a,
        target: t.document(),
        source: s.document(),
        scope: &scope,
        target_name: "main",
        source_name: "branch",
        keep_project_key: &|_| true,
        high: &high,
        edit_rule: &|_, _, v| Ok(v.to_string()),
        join: &|_, _, _| Err("no".into()),
        meets: &|_, _, _| Vec::new(),
    };
    (apply::plan(&inp, &BTreeMap::new()), t)
}

const AT: LabelPlace = LabelPlace::ByHand(Offset { x: Mm(12.0), y: Mm(20.0) });

#[test]
fn a_merge_keeps_what_each_person_did_to_different_labels() {
    let (plan, mut t) = merge(
        |l| l.set(tag(1), Some((LabelLook::Leader, AT))),
        |l| {
            l.set(tag(2), None);
            l.bom_ref = Some(LabelLook::Balloon);
        },
    );
    assert!(plan.conflicts.is_empty(), "{:?}", plan.conflicts);
    t.commit(Author::User, "merge", plan.ops).unwrap();
    let l = &t.document().pages()[&PAGE].panel_labels;
    assert_eq!(l.shown(tag(1)), Some((LabelLook::Leader, AT)));
    assert_eq!(l.own.get(&tag(2)), Some(&OwnLabel::Removed));
    assert_eq!(l.bom_ref, Some(LabelLook::Balloon));
}

#[test]
fn a_label_changed_by_both_is_one_conflict_that_names_its_device() {
    let (plan, _) = merge(|l| l.set(tag(1), Some((LabelLook::Leader, AT))), |l| l.set(tag(1), None));
    assert_eq!(plan.conflicts.len(), 1, "{:?}", plan.conflicts);
    let words = format!("{:?}", plan.conflicts[0]);
    assert!(words.contains("the tag of -K1") && words.contains("deleted"), "{words}");
}

#[test]
fn a_place_that_is_no_number_and_labels_on_another_page_are_refused() {
    let mut l = base();
    let far = Offset { x: Mm(f64::NAN), y: Mm(0.0) };
    let op = change(l.document(), |l| {
        l.own.insert(tag(1), OwnLabel::Shown { look: LabelLook::Leader, place: LabelPlace::ByHand(far) });
    });
    assert!(l.commit(Author::User, "far", vec![op]).is_err());
    let page = Page { panel_labels: PanelLabels { tag: None, ..PanelLabels::default() }, ..Page::titled("Schematic").unwrap() };
    assert!(l.commit(Author::User, "page", vec![Op::AddPage { id: PageId(0x5e_31), page, index: 1 }]).is_err());
}
