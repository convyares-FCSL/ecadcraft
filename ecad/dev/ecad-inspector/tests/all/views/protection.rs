//! A motor circuit breaker's and an overload relay's ratings are shown in the Readable view of the transaction that
//! creates them, and the Raw view is the stored bytes: a current setting range, a breaking capacity and a trip class.
//! Every number is made up.

use std::time::Duration;

use ecad_inspector::source::{FileSource, Source, VerifyState};
use ecad_model::geometry::units::{Amps, KiloAmps};
use ecad_model::objects::devices::{CurrentRange, MotorBreaker, Overload, Protection, TripClass};
use ecad_model::{Author, Device, DeviceId, DeviceType, IdAllocator, Op};

use crate::common::*;

#[test]
fn a_motor_breaker_and_an_overload_relay_are_shown_raw_and_readable() {
    let dir = TempDir::new("protection-kinds");
    let mut l = history();
    let mut ids = IdAllocator::seeded(0x0c3);
    let (q, f): (DeviceId, DeviceId) = (ids.fresh(), ids.fresh());
    let range = Some(CurrentRange { low: Amps(2.5), high: Amps(4.0) });
    let breaker = MotorBreaker { current_range: range, breaking: Some(KiloAmps(50.0)), contacts: Default::default() };
    let relay = Overload { current_range: range, trip_class: Some(TripClass::Class20), contacts: Default::default() };
    let device = |t: Protection| Device { device_type: DeviceType::Protection(t), ..Device::default() };
    l.commit(
        Author::User,
        "protection",
        vec![
            Op::CreateDevice { id: q, device: device(Protection::MotorBreaker(breaker)) },
            Op::CreateDevice { id: f, device: device(Protection::Overload(relay)) },
        ],
    )
    .unwrap();
    let path = written(&dir, &l);

    let src = FileSource::from_path(&path);
    assert!(matches!(src.wait_verified(Duration::from_secs(60)), VerifyState::Done { .. }));
    let s = Some(&src as &dyn Source);
    let rows = ask(s, serde_json::json!({"op": "rows", "table": "transactions", "count": 1000}));
    let key = rows["ok"]["rows"].as_array().and_then(|r| r.last()).and_then(|r| r["key"].as_str()).map(str::to_string).expect("the last transaction");
    let readable = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "readable"}));
    let text = readable["ok"]["decoded"].to_string();
    for want in
        ["\"motor_breaker\":{", "\"current_range\":{\"high\":4,\"low\":2.5}", "\"breaking\":50", "\"overload\":{", "\"trip_class\":\"class20\""]
    {
        assert!(text.contains(want), "{want} in the readable record: {text}");
    }
    let raw = ask(s, serde_json::json!({"op": "row", "table": "transactions", "key": key, "form": "raw"}));
    assert!(raw["ok"]["hex"].as_str().is_some_and(|h| !h.is_empty()), "the raw row");
    assert_eq!(raw["ok"]["truncated"], false);
}
