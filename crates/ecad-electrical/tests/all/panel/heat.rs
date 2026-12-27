//! An enclosure's heat budget, worked from made-up values: a heat-transfer entry, the enclosure's
//! installation and conditions, a fan, a heater and devices with heat losses. Follows "Heat" in
//! `docs/user/power.md`. Its Checks rows.

use ecad_electrical::checks::Kind;
use ecad_electrical::circuits::heat_command::check_word;
use ecad_electrical::panel::heat::{EnclosureBudget, NotCounted, budgets};
use ecad_model::geometry::units::{Celsius, Watts};
use ecad_model::objects::panel::{Datasheet, Size2, Size3};
use ecad_model::objects::power::{Climate, ClimateFigure, ClimateKind, CoolingPower, EnclosureHeat, HeatTransfer, HeaterNeed, PowerValues};
use ecad_model::objects::styles::{HeatTransferEntry, StyleBody};
use ecad_model::{
    Device, DeviceId, Document, Enclosure, EnclosureId, ListTag, Location, LocationId, Op, StyleCatalogue, StyleLayer, StyleRecord, StyleRef,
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
        p.project.locations = vec![Location::new(LOC, ListTag::new("+CAB1").unwrap())];
        let mut e = Enclosure::new(LOC, Size3::new(800.0, 1200.0, 300.0), Size2::new(730.0, 1130.0));
        e.heat = Some(EnclosureHeat {
            ambient: Some(Celsius(35.0)),
            inside_limit: Some(Celsius(40.0)),
            transfer: Some(HeatTransfer::Entry(id)),
            ..EnclosureHeat::default()
        });
        p.enclosures.insert(ENC, e);
    });
    device(&mut doc, DeviceId(1), PowerValues { heat_loss: Some(Watts(20.0)), ..PowerValues::default() });
    device(&mut doc, DeviceId(2), PowerValues { climate: Some(Climate::Fan { airflow: Some(100.0) }), ..PowerValues::default() });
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
    assert_eq!(b.climate.len(), 1);
    assert!(close(b.climate[0].per_kelvin.unwrap(), 33.5), "fan {:?}", b.climate);
    assert!(close(b.capacity().unwrap(), 226.9), "capacity {:?}", b.capacity());
    assert!(close(b.heat_loss, 20.0), "heat in {}", b.heat_loss);
    assert!(close(b.inside().unwrap(), 35.0 + 20.0 / (11.88 + 33.5)), "inside {:?}", b.inside());
    assert_eq!((b.no_heat_loss(), b.not_placed()), (1, 2), "the fan has no heat loss typed; nothing is placed");
    assert_eq!(check_word(b, 0.8), "ok");
}

#[test]
fn without_the_fan_only_the_surface_loses_heat() {
    let mut doc = project();
    doc.edit_parts(|p| {
        p.devices.remove(&DeviceId(2));
    });
    let b = &budgets(&doc)[0];
    assert!(close(b.capacity().unwrap(), 59.4), "capacity {:?}", b.capacity());
    assert_eq!(check_word(b, 0.8), "ok");
    device(&mut doc, DeviceId(3), PowerValues { heat_loss: Some(Watts(40.0)), ..PowerValues::default() });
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
    device(&mut doc, DeviceId(4), PowerValues { climate: Some(Climate::Heater { power: Some(Watts(150.0)) }), ..PowerValues::default() });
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
    assert_eq!((b.ua.is_none(), b.capacity()), (true, None));
    assert_eq!(check_word(b, 0.8), "no heat transfer");
    doc.edit_parts(|p| {
        if let Some(h) = p.enclosures.get_mut(&ENC).and_then(|e| e.heat.as_mut()) {
            h.inside_limit = Some(Celsius(30.0));
        }
    });
    assert_eq!(check_word(&budgets(&doc)[0], 0.8), "limit not above ambient");
}

/// The Checks rows of `doc` of kind `k`, in words.
fn rows(doc: &Document, k: Kind) -> Vec<String> {
    ecad_electrical::circuits::power_checks::checks(doc).into_iter().filter(|c| c.kind == k).map(|c| c.what()).collect()
}

#[test]
fn the_heat_rows_name_the_enclosure_in_words() {
    let mut doc = project();
    assert!(rows(&doc, Kind::HeatOver).is_empty());
    assert_eq!(rows(&doc, Kind::HeatNoLoss), vec!["+CAB1: 1 device has no heat loss typed".to_string()], "the fan");
    // 220 W against a capacity of 226.9 W: above the 80 % warn level.
    device(&mut doc, DeviceId(3), PowerValues { heat_loss: Some(Watts(200.0)), ..PowerValues::default() });
    assert_eq!(rows(&doc, Kind::HeatAboveWarn), vec!["+CAB1's heat loss is 97 % of its capacity".to_string()]);
    device(&mut doc, DeviceId(3), PowerValues { heat_loss: Some(Watts(300.0)), ..PowerValues::default() });
    assert_eq!(rows(&doc, Kind::HeatOver), vec!["+CAB1's heat loss is 320 W; its capacity is 226.9 W at 40 °C".to_string()]);
    doc.edit_parts(|p| {
        if let Some(h) = p.enclosures.get_mut(&ENC).and_then(|e| e.heat.as_mut()) {
            h.heater = Some(HeaterNeed { min_ambient: Celsius(-10.0), min_inside: Celsius(5.0) });
            h.inside_limit = Some(Celsius(35.0));
        }
    });
    assert_eq!(rows(&doc, Kind::HeatLimitBelowAmbient), vec!["+CAB1's limit 35 °C is not above its 35 °C ambient".to_string()]);
    assert!(rows(&doc, Kind::HeatOver).is_empty(), "no budget without a rise");
    assert_eq!(rows(&doc, Kind::HeatHeaterShort), vec!["+CAB1 needs 178.2 W of heating; no heater is located there".to_string()]);
}

#[test]
fn an_enclosure_with_no_heat_conditions_has_no_heat_rows() {
    let mut doc = project();
    doc.edit_parts(|p| {
        if let Some(e) = p.enclosures.get_mut(&ENC) {
            e.heat = None;
        }
    });
    let all = ecad_electrical::circuits::power_checks::checks(&doc);
    assert!(all.iter().all(|c| !c.kind.name().starts_with("heat-")), "{all:?}");
}

#[test]
fn a_power_supply_with_no_roles_and_a_fed_by_that_is_gone_are_rows() {
    let mut doc = project();
    doc.edit_parts(|p| {
        p.devices.insert(DeviceId(9), Device { device_type: ecad_model::DeviceType::PowerSupply(Default::default()), ..Device::default() });
        if let Some(pot) = p.settings.wiring.potentials.first_mut() {
            pot.fed_by = Some(DeviceId(0x77));
        }
    });
    assert_eq!(rows(&doc, Kind::PowerNoSupplySide).len(), 1);
    let gone = rows(&doc, Kind::PowerFedByMissing);
    assert!(gone.len() == 1 && gone[0].ends_with("is fed by a device that is no longer in the project"), "{gone:?}");
}

/// What the person typed as another load is heat like a device's, and what the temperature rests on is said with the
/// temperature its wires are rated at.
#[test]
fn an_other_load_counts_whole_and_the_higher_temperature_is_the_one_used() {
    use ecad_electrical::circuits::load_tree;
    use ecad_electrical::panel::heat_facts;
    use ecad_model::objects::power::OtherLoad;
    let mut doc = project();
    doc.edit_parts(|p| {
        p.devices.remove(&DeviceId(2));
        if let Some(h) = p.enclosures.get_mut(&ENC).and_then(|e| e.heat.as_mut()) {
            h.other_loads =
                vec![OtherLoad { what: Some("Modem".parse().unwrap()), heat_loss: Watts(30.0) }, OtherLoad { what: None, heat_loss: Watts(9.4) }];
        }
    });
    let b = &budgets(&doc)[0];
    assert!(close(b.heat_loss, 59.4), "20 W of a device and 39.4 W typed: {}", b.heat_loss);
    assert_eq!(b.other_loads, [("Modem".to_string(), 30.0), (String::new(), 9.4)]);
    // 35 + 59.4 / 11.88 = 40 °C, which is not above the 40 °C the project gives.
    let facts = |doc: &Document| heat_facts::of(doc, &load_tree::tree(doc), ENC).unwrap();
    let f = facts(&doc);
    assert_eq!((f.inside(), f.typed.celsius, f.typed.on_box, f.rated_at_worked_out()), (Some(40.0), 40.0, false, false));
    assert_eq!(
        (f.tag.as_str(), f.transfer.as_str(), f.entries.as_slice()),
        ("+CAB1", "Test steel (made up)", ["Test steel (made up)".to_string()].as_slice())
    );
    device(&mut doc, DeviceId(3), PowerValues { heat_loss: Some(Watts(11.88)), ..PowerValues::default() });
    let f = facts(&doc);
    assert_eq!((f.inside(), f.rated_at_worked_out()), (Some(41.0), true));
}

/// The budget of +CAB1 with `heat` W of devices and `coolers` in it in place of the fan; `with` changes its conditions.
fn cooled(heat: f64, coolers: &[Climate], with: impl Fn(&mut EnclosureHeat)) -> EnclosureBudget {
    let doc = cooled_doc(heat, coolers, with);
    budgets(&doc).remove(0)
}

fn cooled_doc(heat: f64, coolers: &[Climate], with: impl Fn(&mut EnclosureHeat)) -> Document {
    let mut doc = project();
    doc.edit_parts(|p| {
        p.devices.remove(&DeviceId(2));
        with(p.enclosures.get_mut(&ENC).and_then(|e| e.heat.as_mut()).unwrap());
    });
    device(&mut doc, DeviceId(1), PowerValues { heat_loss: Some(Watts(heat)), ..PowerValues::default() });
    for (k, is) in coolers.iter().enumerate() {
        device(&mut doc, DeviceId(20 + k as u128), PowerValues { climate: Some(is.clone()), ..PowerValues::default() });
    }
    doc
}

/// An air conditioner of `watts` stated at `inside` and `ambient`.
fn conditioner(watts: f64, inside: f64, ambient: f64) -> Climate {
    Climate::AirConditioner { cooling: CoolingPower { power: Some(Watts(watts)), inside: Some(Celsius(inside)), ambient: Some(Celsius(ambient)) } }
}

#[test]
fn a_filter_fan_and_a_heat_exchanger_remove_heat_by_the_kelvin() {
    // 11.88 + 20 = 31.88 W/K: 35 + 100 / 31.88 = 38.14 °C, and 31.88 × 5 = 159.4 W at the limit.
    let b = cooled(100.0, &[Climate::HeatExchanger { per_kelvin: Some(20.0) }], |_| {});
    assert!(close(b.inside().unwrap(), 38.14) && close(b.capacity().unwrap(), 159.4), "{b:?}");
    // The air of a filter fan counts as a fan's: 100 m³/h are 33.5 W/K.
    let b = cooled(100.0, &[Climate::FilterFan { airflow: Some(100.0) }], |_| {});
    assert!(close(b.capacity().unwrap(), 226.9), "{b:?}");
}

#[test]
fn an_air_conditioner_takes_its_power_out_as_it_runs_all_the_time() {
    let ac = [conditioner(800.0, 35.0, 35.0)];
    // 920 W, 800 of them taken out: 35 + 120 / 11.88 = 45.10 °C. At 40 °C it can lose 11.88 × 5 + 800 = 859.4 W.
    let b = cooled(920.0, &ac, |_| {});
    assert!(close(b.inside().unwrap(), 45.10) && !b.or_below() && close(b.capacity().unwrap(), 859.4), "{b:?}");
    assert_eq!(check_word(&b, 0.8), "over");
    // 500 W: the balance is below the 35 °C its power is stated at, and what it gives there is not known.
    let b = cooled(500.0, &ac, |_| {});
    assert_eq!((b.inside(), b.or_below(), check_word(&b, 0.8)), (Some(35.0), true, "ok".to_string()));
    // Stated at 50 °C inside, it says nothing of the 35 + 20 / 11.88 = 36.68 °C there are without it.
    let b = cooled(20.0, &[conditioner(800.0, 50.0, 35.0)], |_| {});
    assert!(close(b.inside().unwrap(), 36.68) && b.or_below(), "{b:?}");
    // Nor of a limit of 40 °C: without it the capacity is the surface's.
    assert!(close(b.capacity().unwrap(), 59.4) && b.stated_above_limit().count() == 1, "{b:?}");
}

#[test]
fn an_air_conditioner_holds_a_limit_below_the_ambient() {
    let below = |h: &mut EnclosureHeat| h.inside_limit = Some(Celsius(30.0));
    // The surface lets 11.88 × 5 = 59.4 W in, which it takes out too: 300 − 59.4 = 240.6 W.
    let doc = cooled_doc(100.0, &[conditioner(300.0, 30.0, 35.0)], below);
    let b = budgets(&doc).remove(0);
    assert!(close(b.capacity().unwrap(), 240.6), "{b:?}");
    assert_eq!(check_word(&b, 0.8), "ok");
    assert!(rows(&doc, Kind::HeatLimitBelowAmbient).is_empty());
    // 50 W do not make up for what comes in.
    let doc = cooled_doc(100.0, &[conditioner(50.0, 30.0, 35.0)], below);
    assert_eq!(check_word(&budgets(&doc)[0], 0.8), "limit not above ambient");
    assert_eq!(rows(&doc, Kind::HeatLimitBelowAmbient).len(), 1);
}

#[test]
fn what_is_not_typed_is_not_counted_and_says_so() {
    use ClimateFigure as F;
    let plain = cooled(20.0, &[], |_| {});
    let power = |power, inside, ambient| CoolingPower { power, inside, ambient };
    let (w, t) = (Some(Watts(800.0)), Some(Celsius(35.0)));
    let custom = |per_kelvin, cooling| Climate::Custom { name: None, per_kelvin, cooling };
    let cases = [
        (Climate::new(ClimateKind::Fan), vec![F::Airflow]),
        (Climate::new(ClimateKind::FilterFan), vec![F::Airflow]),
        (Climate::new(ClimateKind::Heater), vec![F::HeaterPower]),
        (Climate::new(ClimateKind::HeatExchanger), vec![F::CoolingPerKelvin]),
        (Climate::new(ClimateKind::AirConditioner), vec![F::CoolingPower, F::CoolingInside, F::CoolingAmbient]),
        (Climate::AirConditioner { cooling: power(None, t, t) }, vec![F::CoolingPower]),
        (Climate::AirConditioner { cooling: power(w, None, t) }, vec![F::CoolingInside]),
        (Climate::AirConditioner { cooling: power(w, t, None) }, vec![F::CoolingAmbient]),
        (Climate::new(ClimateKind::Custom), vec![F::CoolingPerKelvin, F::CoolingPower]),
        (custom(None, power(w, t, None)), vec![F::CoolingAmbient]),
    ];
    for (is, blank) in cases {
        let b = cooled(20.0, std::slice::from_ref(&is), |_| {});
        assert_eq!(b.climate[0].not_counted, Some(NotCounted::NotTyped(blank)), "{is:?}");
        assert_eq!((b.inside(), b.capacity(), b.heating()), (plain.inside(), plain.capacity(), 0.0), "{is:?}");
    }
    // Something of one's own needs one of its two figures, and may have both.
    let b = cooled(20.0, &[custom(Some(20.0), CoolingPower::default())], |_| {});
    assert!(b.climate[0].not_counted.is_none() && close(b.capacity().unwrap(), 159.4), "{b:?}");
    let b = cooled(20.0, &[custom(Some(20.0), power(w, t, t))], |_| {});
    assert!(close(b.capacity().unwrap(), 959.4), "{b:?}");
}

#[test]
fn a_cooling_power_stated_for_cooler_surroundings_is_not_counted() {
    let hot = |h: &mut EnclosureHeat| {
        h.ambient = Some(Celsius(45.0));
        h.inside_limit = Some(Celsius(50.0));
    };
    let b = cooled(20.0, &[conditioner(800.0, 35.0, 35.0)], hot);
    assert_eq!(b.climate[0].not_counted, Some(NotCounted::WarmerAmbient(35.0)));
    assert!(close(b.capacity().unwrap(), 59.4), "{b:?}");
    // Its power at 50 °C ambient holds for 45 °C.
    let b = cooled(20.0, &[conditioner(600.0, 35.0, 50.0)], hot);
    assert!(b.climate[0].not_counted.is_none() && close(b.capacity().unwrap(), 659.4), "{b:?}");
}

#[test]
fn a_heater_with_no_power_typed_is_named_where_heating_is_needed() {
    let heated = |h: &mut EnclosureHeat| h.heater = Some(HeaterNeed { min_ambient: Celsius(-10.0), min_inside: Celsius(5.0) });
    let doc = cooled_doc(20.0, &[Climate::new(ClimateKind::Heater)], heated);
    let said = rows(&doc, Kind::HeatHeaterShort);
    assert!(
        matches!(said.as_slice(), [r] if r.starts_with("+CAB1 needs 178.2 W of heating; ") && r.ends_with(" has no heater power typed")),
        "{said:?}"
    );
}
