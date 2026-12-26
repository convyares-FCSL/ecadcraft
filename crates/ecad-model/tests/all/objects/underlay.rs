//! Underlays: a DXF as a page's background. Each op is undone by its inverse, the invariant keeps one underlay per page and
//! its page real, and the stored form is read strictly.

use ecad_model::objects::panel::{Scale, Size2, Size3};
use ecad_model::objects::underlay::AssetHash;
use ecad_model::{Author, Enclosure, EnclosureId, IdAllocator, Ledger, ListCode, Location, Op, Page, PageId, PageKind, Pt, Underlay, UnderlayId};

/// A drawn page and an enclosure's layout page.
struct Fx {
    l: Ledger,
    ids: IdAllocator,
    page: PageId,
    layout: PageId,
}

fn fx() -> Fx {
    let mut ids = IdAllocator::seeded(31);
    let mut l = Ledger::new(31);
    let (cp1, page, layout, enclosure): (_, _, _, EnclosureId) = (ids.fresh(), ids.fresh(), ids.fresh(), ids.fresh());
    let before = l.document().project().clone();
    let mut after = before.clone();
    after.locations.push(Location::new(cp1, ListCode::new("+CP1").unwrap()));
    let panel = Page { kind: PageKind::PanelLayout { enclosure, scale: Scale::S4, view: Default::default() }, ..Page::titled("2").unwrap() };
    l.commit(
        Author::User,
        "setup",
        [
            Op::of_project(&before, &after),
            vec![
                Op::CreateEnclosure { id: enclosure, enclosure: Enclosure::new(cp1, Size3::new(600.0, 800.0, 250.0), Size2::new(530.0, 730.0)) },
                Op::AddPage { id: page, page: Page::titled("1").unwrap(), index: 0 },
                Op::AddPage { id: layout, page: panel, index: 1 },
            ],
        ]
        .concat(),
    )
    .unwrap();
    Fx { l, ids, page, layout }
}

fn underlay(page: PageId) -> Underlay {
    Underlay { page, source: Some("C:/Plans/room.dxf".parse().unwrap()), dxf: AssetHash([1; 32]), at: Pt::new(5.0, 5.0), scale: 0.5 }
}

#[test]
fn an_underlay_is_created_changed_and_undone_on_any_kind_of_page() {
    let mut f = fx();
    for page in [f.page, f.layout] {
        let id: UnderlayId = f.ids.fresh();
        let u = underlay(page);
        f.l.commit(Author::User, "add", vec![Op::CreateUnderlay { id, underlay: Box::new(u.clone()) }]).unwrap();
        assert_eq!(f.l.document().underlay_on(page).map(|(i, _)| i), Some(id));
        let after = Underlay { scale: 1.0, ..u.clone() };
        f.l.commit(Author::User, "scale", vec![Op::ModifyUnderlay { id, before: Box::new(u.clone()), after: Box::new(after) }]).unwrap();
        assert_eq!(f.l.document().underlays()[&id].scale, 1.0);
        f.l.undo(Author::User).unwrap();
        assert_eq!(f.l.document().underlays()[&id], u);
        f.l.undo(Author::User).unwrap();
        assert!(f.l.document().underlays().is_empty());
    }
}

#[test]
fn the_invariant_refuses_what_does_not_hold_together() {
    let mut f = fx();
    let u = underlay(f.page);
    f.l.commit(Author::User, "add", vec![Op::CreateUnderlay { id: f.ids.fresh(), underlay: Box::new(u.clone()) }]).unwrap();
    let before = f.l.document().clone();
    // A second underlay on the same page.
    let r = f.l.commit(Author::User, "again", vec![Op::CreateUnderlay { id: f.ids.fresh(), underlay: Box::new(u) }]);
    assert!(r.unwrap_err().to_string().contains("more than one underlay"));
    // Its page removed on its own, and one on a page that is not there.
    let p = f.l.document().pages()[&f.page].clone();
    let r = f.l.commit(Author::User, "rm", vec![Op::RemovePage { id: f.page, page: p, index: 0 }]);
    assert!(r.unwrap_err().to_string().contains("missing page"));
    let r = f.l.commit(Author::User, "lost", vec![Op::CreateUnderlay { id: f.ids.fresh(), underlay: Box::new(underlay(PageId(99))) }]);
    assert!(r.unwrap_err().to_string().contains("missing page"));
    assert_eq!(f.l.document(), &before);
}

#[test]
fn an_underlay_that_is_not_well_formed_is_refused() {
    let f = fx();
    for (what, at, scale) in [
        ("scale", Pt::new(5.0, 5.0), 0.0),
        ("scale", Pt::new(5.0, 5.0), f64::NAN),
        ("scale", Pt::new(5.0, 5.0), 1000.0),
        ("position", Pt::new(20_000.0, 0.0), 1.0),
    ] {
        let u = Underlay { at, scale, ..underlay(f.page) };
        let p = u.problem().unwrap_or_else(|| panic!("{what}: no problem found"));
        assert!(p.contains(what), "{what}: {p}");
        let mut doc = f.l.document().clone();
        assert!(Op::CreateUnderlay { id: UnderlayId(5), underlay: Box::new(u) }.apply(&mut doc).is_err(), "{what}");
    }
}

#[test]
fn the_stored_form_is_read_strictly() {
    let u = underlay(PageId(1));
    let text = serde_json::to_string(&u).unwrap();
    assert_eq!(serde_json::from_str::<Underlay>(&text).unwrap(), u);
    let mut v: serde_json::Value = serde_json::from_str(&text).unwrap();
    v["extra"] = serde_json::json!(1);
    assert!(serde_json::from_value::<Underlay>(v).is_err());
    // One placed from data has no file to name.
    let v = serde_json::to_value(Underlay { source: None, ..u }).unwrap();
    assert!(v.get("source").is_none());
}
