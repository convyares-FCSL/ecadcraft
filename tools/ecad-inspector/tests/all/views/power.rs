//! Power's stored values are shown in the Readable view of their transactions and the Raw view is the
//! stored bytes: a potential's kind and fed by, the project's diversity groups, a device's power values
//! (part of its datasheet values), an enclosure's heat conditions, a heat-transfer entry and a connection
//! point's role, set and changed. Every number is made up.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::connectivity::wiring::PotentialKind;
use ecad_model::geometry::units::{Amps, Celsius, Mm, Percent, Watts};
use ecad_model::naming::text::Text;
use ecad_model::objects::panel::{Datasheet, Enclosure, Size2, Size3};
use ecad_model::objects::power::{
    Climate, Derating, DiversityGroup, EnclosureHeat, HeatTransfer, HeaterNeed, Installation, OnAtOnce, OtherLoad, PowerValues, SideFit, Stand,
};
use ecad_model::objects::styles::{HeatTransferEntry, StyleBody};
use ecad_model::{
    Author, ConnectionPoint, ConnectionPointId, Device, DeviceEdge, DeviceId, DeviceShape, EnclosureId, IdAllocator, ListTag, Location, LocationId,
    Op, PointRole, Polarity, Seat, StyleCatalogue, StyleLayer, StyleRecord, StyleRef,
};

use crate::common::*;

#[test]
fn power_values_are_shown_raw_and_readable() {
    let dir = TempDir::new("power-values");
    let mut l = history();
    let mut ids = IdAllocator::seeded(0x9a25);
    let (loc, e, g, t): (LocationId, EnclosureId, DeviceId, ConnectionPointId) = (ids.fresh(), ids.fresh(), ids.fresh(), ids.fresh());
    let project_before = l.document().project().clone();
    let mut project_after = project_before.clone();
    project_after.locations.push(Location::new(loc, ListTag::new("+CP1").unwrap()));
    let settings_before = l.document().settings().clone();
    let mut settings_after = settings_before.clone();
    settings_after.power.groups.push(DiversityGroup { name: Text::new("Valves").unwrap(), on: OnAtOnce::Count(4) });
    if let Some(p) = settings_after.wiring.potentials.iter_mut().find(|p| p.name.as_str() == "24V") {
        p.kind = Some(PotentialKind::DcPlus);
        p.fed_by = Some(g);
    }
    let mut enclosure = Enclosure::new(loc, Size3::new(800.0, 1200.0, 300.0), Size2::new(730.0, 1130.0));
    enclosure.heat = Some(EnclosureHeat {
        installation: Installation { stand: Stand::Wall, left: SideFit::Against, right: SideFit::Free },
        ambient: Some(Celsius(35.0)),
        inside_limit: Some(Celsius(40.0)),
        transfer: Some(HeatTransfer::Typed(11.88)),
        heater: Some(HeaterNeed { min_ambient: Celsius(-10.0), min_inside: Celsius(5.0) }),
        other_loads: vec![OtherLoad { what: Some(Text::new("Modem").unwrap()), heat_loss: Watts(40.0) }],
    });
    let power = PowerValues {
        heat_loss: Some(Watts(12.0)),
        current_drawn: Some(Amps(1.1)),
        inrush: Some(Amps(1.2)),
        boost: Some(Amps(15.0)),
        derating: Some(Derating { from: Celsius(40.0), slope: Percent(2.5) }),
        climate: Some(Climate::Fan { airflow: Some(100.0) }),
        diversity_group: Some(Text::new("Valves").unwrap()),
    };
    let point = ConnectionPoint {
        owner: g.into(),
        label: Some("L1".parse().unwrap()),
        key: None,
        accepts: Default::default(),
        polarity: None,
        protective_earth: false,
        not_used: false,
        heading: None,
        seat: None,
        test_pulse: None,
        role: Some(PointRole::Supply),
    };
    l.commit(
        Author::User,
        "power",
        [
            Op::of_project(&project_before, &project_after),
            vec![
                Op::CreateDevice {
                    id: g,
                    device: Device {
                        datasheet: Box::new(Datasheet {
                            power,
                            shape: Some(DeviceShape::Stepped { nose: Some(Mm(45.0)), shoulder: Some(Mm(44.0)) }),
                            ..Datasheet::default()
                        }),
                        has_polarity: Some(false),
                        ..Device::default()
                    },
                },
                Op::SetProjectSettings { before: settings_before, after: settings_after },
                Op::CreateEnclosure { id: e, enclosure },
                Op::SetStyle {
                    layer: StyleLayer::Project,
                    catalogue: StyleCatalogue::HeatTransfer,
                    id: StyleRef::builtin("steel").unwrap(),
                    before: None,
                    after: Some(StyleRecord::new(
                        "Test steel (made up)",
                        StyleBody::HeatTransfer(HeatTransferEntry { k: Some(5.5), source: Some(Text::new("made up").unwrap()) }),
                    )),
                },
                Op::AddConnectionPoint { id: t, connection_point: point.clone() },
                Op::ModifyConnectionPoint {
                    id: t,
                    before: point.clone(),
                    after: ConnectionPoint {
                        role: Some(PointRole::Output),
                        polarity: Some(Polarity::Minus),
                        seat: Seat::new(DeviceEdge::Top, 2, 3),
                        ..point
                    },
                },
            ],
        ]
        .concat(),
    )
    .unwrap();
    let path = written(&dir, &l);

    let f = FileSource::from_path(&path);
    assert!(matches!(f.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&f as &dyn Source);
    let rows = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let key = rows["ok"]["rows"].as_array().and_then(|r| r.last()).and_then(|r| r["key"].as_str()).map(str::to_string).expect("the last transaction");
    let readable = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    let text = readable["ok"]["decoded"].to_string();
    for want in [
        "\"kind\":\"dc_plus\"",
        &format!("\"fed_by\":\"{}\"", g.hex()),
        "\"groups\":[{\"name\":\"Valves\",\"on\":{\"count\":4}}]",
        "\"heat_loss\":12",
        "\"current_drawn\":1.1",
        "\"inrush\":1.2",
        "\"boost\":15",
        "\"shape\":{\"stepped\":{\"nose\":45,\"shoulder\":44}}",
        "\"field\":[\"seat\"],\"to\":{\"edge\":\"top\",\"place\":3,\"row\":2}",
        "\"derating\":{\"from\":40",
        "\"climate\":{\"fan\":{\"airflow\":100",
        "\"diversity_group\":\"Valves\"",
        "\"stand\":\"wall\"",
        "\"left\":\"against\"",
        "\"ambient\":35",
        "\"inside_limit\":40",
        "\"transfer\":{\"typed\":11.88}",
        "\"min_ambient\":-10",
        "\"other_loads\":[{\"heat_loss\":40,\"what\":\"Modem\"}]",
        "\"heattransfer\"",
        "\"k\":5.5",
        "\"source\":\"made up\"",
        "\"role\":\"supply\"",
        r#"{"field":["role"],"from":"supply","to":"output"}"#,
        r#"{"field":["polarity"],"to":"minus"}"#,
        "\"has_polarity\":false",
    ] {
        assert!(text.contains(want), "{want} in the readable record: {text}");
    }
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    assert!(raw["ok"]["hex"].as_str().is_some_and(|h| !h.is_empty()), "the raw row");
}
