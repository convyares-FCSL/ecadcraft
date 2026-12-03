//! An enclosure's heat budget, worked from made-up values: a heat-transfer entry, the enclosure's
//! installation and conditions, a fan, a heater and devices with dissipations. Follows "Heat" in
//! `docs/user/power.md`.

use ecad_electrical::circuits::heat_command::check_word;
use ecad_electrical::panel::heat::budgets;
use ecad_model::geometry::units::{Celsius, Watts};
use ecad_model::objects::panel::{Datasheet, Size2, Size3};
use ecad_model::objects::power::{Climate, EnclosureHeat, HeatTransfer, HeaterNeed, PowerValues};
use ecad_model::objects::styles::{HeatTransferEntry, StyleBody};
use ecad_model::{
    Device, DeviceId, Document, Enclosure, EnclosureId, ListCode, Location, LocationId, Op, StyleCatalogue, StyleLayer, StyleRecord, StyleRef,
};

const LOC: LocationId = LocationId(0x10);
const ENC: EnclosureId = EnclosureId(0x20);

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.05
}

/// `Test steel (made up)` at 5.5 W/m²K; +CAB1 800 × 1200 × 300 on a wall with that entry, 35 °C
/// outside and a 40 °C limit; a 20 W device and fan `-E10` of 100 m³/h located there.
fn project() -> Document {
    let mut doc = Document::default();
    let id = StyleRef::builtin("steel").unwrap();
    let entry = HeatTransferEntry { k: Some(5.5), source: None };
    Op::SetStyle {
        layer: StyleLayer::Project,
        catalogue: StyleCatalogue::HeatTransfer,
        id: id.clone(),
        before: None,
        after: Some(StyleRecord::new("Test steel (made up)", StyleBody::HeatTransfer(entry))),
    }
    .apply(&mut doc)
    .unwrap();
    doc.edit_parts(|p| {
        p.project.locations = vec![Location::new(LOC, ListCode::new("+CAB1").unwrap())];
        let mut e = Enclosure::new(LOC, Size3::new(800.0, 1200.0, 300.0), Size2::new(730.0, 1130.0));
        e.heat = Some(EnclosureHeat {
            ambient: Some(Celsius(35.0)),
            inside_limit: Some(Celsius(40.0)),
            transfer: Some(HeatTransfer::Entry(id)),
            ..EnclosureHeat::default()
        });
        p.enclosures.insert(ENC, e);
    });
    device(&mut doc, DeviceId(1), PowerValues { dissipation: Some(Watts(20.0)), ..PowerValues::default() });
    device(&mut doc, DeviceId(2), PowerValues { climate: Some(Climate::Fan { airflow: 100.0 }), ..PowerValues::default() });
    doc
}

/// Device `d` at +CAB1 with `power`.
fn device(doc: &mut Document, d: DeviceId, power: PowerValues) {
    doc.edit_parts(|p| {
        let datasheet = Datasheet { power, ..Datasheet::default() };
        p.devices.insert(
            d,
            Device { location: ecad_model::document::book::Place::manual(Some(LOC)), datasheet: Box::new(datasheet), ..Device::default() },
        );
    });
}

#[test]
fn an_enclosure_on_a_wall_with_a_fan_can_lose_what_its_surface_and_fan_remove() {
    let doc = project();
    let all = budgets(&doc);
    let [b] = all.as_slice() else { panic!("one enclosure: {}", all.len()) };
    assert!(close(b.area, 2.16), "free surface {}", b.area);
    assert!(close(b.ua.as_ref().unwrap().0, 11.88), "UA {:?}", b.ua);
    assert_eq!(b.fans.len(), 1);
    assert!(close(b.fans[0].2, 33.5), "fan {:?}", b.fans);
    assert!(close(b.can_lose().unwrap(), 226.9), "can lose {:?}", b.can_lose());
    assert!(close(b.heat_in, 20.0), "heat in {}", b.heat_in);
    assert!(close(b.inside().unwrap(), 35.0 + 20.0 / (11.88 + 33.5)), "inside {:?}", b.inside());
    assert_eq!((b.no_loss(), b.not_placed()), (1, 2), "the fan has no loss typed; nothing is placed");
    assert_eq!(check_word(b, 0.8), "ok");
}

#[test]
fn without_the_fan_only_the_surface_loses_heat() {
    let mut doc = project();
    doc.edit_parts(|p| {
        p.devices.remove(&DeviceId(2));
    });
    let b = &budgets(&doc)[0];
    assert!(close(b.can_lose().unwrap(), 59.4), "can lose {:?}", b.can_lose());
    assert_eq!(check_word(b, 0.8), "ok");
    device(&mut doc, DeviceId(3), PowerValues { dissipation: Some(Watts(40.0)), ..PowerValues::default() });
    assert_eq!(check_word(&budgets(&doc)[0], 0.8), "over");
}

#[test]
fn a_heated_enclosure_needs_its_surface_times_the_rise_and_names_a_short_heater() {
    let mut doc = project();
    doc.edit_parts(|p| {
        if let Some(h) = p.enclosures.get_mut(&ENC).and_then(|e| e.heat.as_mut()) {
            h.heater = Some(HeaterNeed { min_ambient: Celsius(-10.0), min_inside: Celsius(5.0) });
        }
    });
    device(&mut doc, DeviceId(4), PowerValues { climate: Some(Climate::Heater { power: Watts(150.0) }), ..PowerValues::default() });
    let b = &budgets(&doc)[0];
    assert!(close(b.heater_needed().unwrap(), 178.2), "needed {:?}", b.heater_needed());
    assert!(close(b.heating(), 150.0));
    assert_eq!(check_word(b, 0.8), "heater short");
}

#[test]
fn no_heat_transfer_and_a_limit_not_above_ambient_have_no_budget() {
    let mut doc = project();
    doc.edit_parts(|p| {
        if let Some(h) = p.enclosures.get_mut(&ENC).and_then(|e| e.heat.as_mut()) {
            h.transfer = None;
        }
    });
    let b = &budgets(&doc)[0];
    assert_eq!((b.ua.is_none(), b.can_lose()), (true, None));
    assert_eq!(check_word(b, 0.8), "no heat transfer");
    doc.edit_parts(|p| {
        if let Some(h) = p.enclosures.get_mut(&ENC).and_then(|e| e.heat.as_mut()) {
            h.inside_limit = Some(Celsius(30.0));
        }
    });
    assert_eq!(check_word(&budgets(&doc)[0], 0.8), "limit not above ambient");
}
