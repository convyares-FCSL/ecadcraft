//! Underlays: a drawing from another program on a drawn page. Each op is undone by its inverse, the
//! invariant keeps one underlay per drawn page and its enclosure real, and the stored form and the drawing
//! map are read strictly.

use ecad_model::objects::panel::{Scale, Size2, Size3};
use ecad_model::objects::underlay::{AssetHash, DrawingMap, LooksAt, MapDevice, MapSheet, MapView};
use ecad_model::{
    Author, Device, DeviceId, Enclosure, EnclosureId, IdAllocator, Ledger, ListCode, Location, Op, Page, PageId, PageKind, Pt, Underlay, UnderlayId,
};

struct Fx {
    l: Ledger,
    ids: IdAllocator,
    page: PageId,
    enclosure: EnclosureId,
    k1: DeviceId,
}

fn fx() -> Fx {
    let mut ids = IdAllocator::seeded(31);
    let mut l = Ledger::new(31);
    let (cp1, page, enclosure, k1) = (ids.fresh(), ids.fresh(), ids.fresh(), ids.fresh());
    let before = l.document().project().clone();
    let mut after = before.clone();
    after.locations.push(Location::new(cp1, ListCode::new("+CP1").unwrap()));
    l.commit(
        Author::User,
        "setup",
        [
            Op::of_project(&before, &after),
            vec![
                Op::AddPage { id: page, page: Page::titled("1").unwrap(), index: 0 },
                Op::CreateDevice { id: k1, device: Device::default() },
                Op::CreateEnclosure { id: enclosure, enclosure: Enclosure::new(cp1, Size3::new(600.0, 800.0, 250.0), Size2::new(530.0, 730.0)) },
            ],
        ]
        .concat(),
    )
    .unwrap();
    Fx { l, ids, page, enclosure, k1 }
}

fn map(e: EnclosureId, d: DeviceId) -> DrawingMap {
    DrawingMap {
        made_by: Some("A 3D program 1.0".parse().unwrap()),
        built_from: AssetHash([7; 32]),
        enclosure: e,
        sheet: MapSheet { name: "Panel +CP1".parse().unwrap(), size: [420.0, 297.0], drawing_area: Some([[10.0, 10.0], [410.0, 250.0]]) },
        views: vec![MapView {
            name: "Front".parse().unwrap(),
            looks_at: LooksAt::Plate,
            devices: vec![MapDevice { id: d, tag: Some("-K01".parse().unwrap()), outline: vec![[0.0, 0.0], [10.0, 0.0], [10.0, 20.0], [0.0, 20.0]] }],
            scale: None,
        }],
        devices: Vec::new(),
    }
}

fn underlay(f: &Fx) -> Underlay {
    Underlay {
        page: f.page,
        enclosure: Some(f.enclosure),
        source: Some("C:/Panels/+CP1.dxf".parse().unwrap()),
        map_source: None,
        dxf: AssetHash([1; 32]),
        map: Some(map(f.enclosure, f.k1)),
        at: Pt::new(5.0, 5.0),
        scale: 0.5,
        crop: true,
    }
}

#[test]
fn an_underlay_is_created_changed_and_undone() {
    let mut f = fx();
    let id: UnderlayId = f.ids.fresh();
    let u = underlay(&f);
    f.l.commit(Author::User, "add", vec![Op::CreateUnderlay { id, underlay: Box::new(u.clone()) }]).unwrap();
    assert_eq!(f.l.document().underlay_on(f.page).map(|(i, _)| i), Some(id));
    let mut after = u.clone();
    after.scale = 1.0;
    f.l.commit(Author::User, "scale", vec![Op::ModifyUnderlay { id, before: Box::new(u.clone()), after: Box::new(after) }]).unwrap();
    assert_eq!(f.l.document().underlays()[&id].scale, 1.0);
    f.l.undo(Author::User).unwrap();
    assert_eq!(f.l.document().underlays()[&id], u);
    f.l.undo(Author::User).unwrap();
    assert!(f.l.document().underlays().is_empty());
}

#[test]
fn the_invariant_refuses_what_does_not_hold_together() {
    let mut f = fx();
    let id: UnderlayId = f.ids.fresh();
    let u = underlay(&f);
    f.l.commit(Author::User, "add", vec![Op::CreateUnderlay { id, underlay: Box::new(u.clone()) }]).unwrap();
    let before = f.l.document().clone();

    // A second underlay on the same page.
    let r = f.l.commit(Author::User, "again", vec![Op::CreateUnderlay { id: f.ids.fresh(), underlay: Box::new(u.clone()) }]);
    assert!(r.unwrap_err().to_string().contains("more than one underlay"));
    // The enclosure it names deleted on its own.
    let e = f.l.document().enclosures()[&f.enclosure].clone();
    let r = f.l.commit(Author::User, "del", vec![Op::DeleteEnclosure { id: f.enclosure, enclosure: e }]);
    assert!(r.unwrap_err().to_string().contains("missing enclosure"));
    // Its page removed on its own.
    let p = f.l.document().pages()[&f.page].clone();
    let r = f.l.commit(Author::User, "rm", vec![Op::RemovePage { id: f.page, page: p, index: 0 }]);
    assert!(r.unwrap_err().to_string().contains("missing page"));
    // On a page that is not a drawn page.
    let panel: PageId = f.ids.fresh();
    let page =
        Page { kind: PageKind::PanelLayout { enclosure: f.enclosure, scale: Scale::S4, view: Default::default() }, ..Page::titled("2").unwrap() };
    let mut on_panel = u.clone();
    on_panel.page = panel;
    let r = f.l.commit(
        Author::User,
        "panel",
        vec![Op::AddPage { id: panel, page, index: 1 }, Op::CreateUnderlay { id: f.ids.fresh(), underlay: Box::new(on_panel) }],
    );
    assert!(r.unwrap_err().to_string().contains("not a drawn page"));
    assert_eq!(f.l.document(), &before);
}

#[test]
fn an_underlay_that_is_not_well_formed_is_refused() {
    let f = fx();
    let cases: Vec<(&str, Box<dyn Fn(&mut Underlay)>)> = vec![
        ("scale", Box::new(|u| u.scale = 0.0)),
        ("scale", Box::new(|u| u.scale = f64::NAN)),
        ("position", Box::new(|u| u.at = Pt::new(20_000.0, 0.0))),
        ("enclosure", Box::new(|u| u.enclosure = Some(EnclosureId(99)))),
        ("sheet size", Box::new(|u| u.map.as_mut().unwrap().sheet.size = [0.0, 297.0])),
        ("outline", Box::new(|u| u.map.as_mut().unwrap().views[0].devices[0].outline.truncate(2))),
        ("view 1's scale", Box::new(|u| u.map.as_mut().unwrap().views[0].scale = Some(0.0))),
        ("view 1's scale", Box::new(|u| u.map.as_mut().unwrap().views[0].scale = Some(5.0))),
        ("view 1's scale", Box::new(|u| u.map.as_mut().unwrap().views[0].scale = Some(f64::NAN))),
        ("outside", Box::new(|u| u.map.as_mut().unwrap().views[0].devices[0].outline[0] = [f64::INFINITY, 0.0])),
        (
            "twice",
            Box::new(|u| {
                let v = &mut u.map.as_mut().unwrap().views[0];
                let d = v.devices[0].clone();
                v.devices.push(d);
            }),
        ),
        (
            "views",
            Box::new(|u| {
                let m = u.map.as_mut().unwrap();
                let v = m.views[0].clone();
                m.views = vec![v; 65];
            }),
        ),
    ];
    for (what, change) in cases {
        let mut u = underlay(&f);
        change(&mut u);
        let p = u.problem().unwrap_or_else(|| panic!("{what}: no problem found"));
        assert!(p.contains(what), "{what}: {p}");
        let mut doc = f.l.document().clone();
        assert!(Op::CreateUnderlay { id: UnderlayId(5), underlay: Box::new(u) }.apply(&mut doc).is_err(), "{what}");
    }
}

#[test]
fn the_stored_form_is_read_strictly() {
    let f = fx();
    let u = underlay(&f);
    let text = serde_json::to_string(&u).unwrap();
    assert_eq!(serde_json::from_str::<Underlay>(&text).unwrap(), u);
    let mut v: serde_json::Value = serde_json::from_str(&text).unwrap();
    v["extra"] = serde_json::json!(1);
    assert!(serde_json::from_value::<Underlay>(v).is_err());
    let mut m = serde_json::to_value(map(f.enclosure, f.k1)).unwrap();
    m["views"][0]["looks_at"] = serde_json::json!("roof");
    assert!(serde_json::from_value::<DrawingMap>(m).is_err());
    // An underlay with no map, source or crop writes none of them.
    let lines = Underlay { enclosure: None, source: None, map: None, crop: false, ..u };
    let v = serde_json::to_value(&lines).unwrap();
    for k in ["enclosure", "source", "map_source", "map", "crop"] {
        assert!(v.get(k).is_none(), "{k}");
    }
}

#[test]
fn a_map_finds_a_device_by_its_outline() {
    let f = fx();
    let m = map(f.enclosure, f.k1);
    assert_eq!(m.device_entries(), 1);
    let (view, d) = m.first_view_of(f.k1).unwrap();
    assert_eq!(view, 0);
    assert!(d.contains([5.0, 10.0]));
    assert!(!d.contains([15.0, 10.0]));
    assert!(m.first_view_of(DeviceId(12345)).is_none());
}
