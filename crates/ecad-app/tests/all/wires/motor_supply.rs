//! A motor is held against the supply that feeds it, through what stands between them (docs/user/checks/ratings.md, "Rating
//! differs from its supply").

use ecad_electrical::checks::Kind;
use serde_json::json;

use super::rating::H;
use super::volt_drop::{all_supplies, demo, device, run};
use super::ways_to_a_load::{line, page};
use crate::cables::worst_line::pin;
use crate::canvas::mouse::{Deltas, doc};

fn rate(h: &mut H, tag: &str, volts: &str) {
    let c = device(h, tag);
    run(h, "setprop", json!({"device": c.hex(), "key": "rating.voltage", "value": volts}));
}

/// The wires on the nets of `points` name no potential.
fn unnamed(h: &mut H, points: &[&str]) {
    let d = doc(h);
    let conn = d.connectivity();
    for p in points {
        let (tag, label) = p.split_once(':').unwrap();
        let c = device(h, tag);
        let (t, _) = d.connection_points_of(c).find(|(_, x)| x.label.as_deref() == Some(label)).unwrap();
        for w in &conn.net(conn.net_of_connection_point(t).unwrap()).unwrap().wires {
            run(h, "potential", json!({"wire": w.hex(), "value": null}));
        }
    }
}

/// The motor rows of the kept list, which are those of a list built afresh.
fn rows(h: &mut H) -> Vec<String> {
    let d = doc(h);
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    let of = |ch: &ecad_electrical::checks::kept::Checks| {
        ch.sorted(&d).iter().filter(|c| c.kind == Kind::SupplyMismatch).map(|c| c.which().to_string()).collect::<Vec<_>>()
    };
    p.configure(&mut t.cad.session, |p| {
        let kept = of(p.checks());
        assert_eq!(kept, of(ecad_engine::project::engine_views().checks(&d, p.tolerance)));
        kept
    })
    .unwrap()
}

/// -M01 is fed from the lines through the breaker -Q11, the contactor -K01, the overload relay -F11, the cable -W01 and the
/// terminals of -X02, and only the wires before the contactor name a potential. At 230 V it does not suit their 400 V, at 415 V it does: 15 V off, within 5 %, 20 V.
#[test]
fn a_motor_past_its_starter_is_held_against_the_lines() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    unnamed(h, &["K01:2", "K01:4", "K01:6", "F11:2", "F11:4", "F11:6", "M01:U1", "M01:V1", "M01:W1"]);
    rate(h, "M01", "230 V");
    assert!(rows(h).is_empty(), "no supply is typed");
    all_supplies(h);
    let said = rows(h);
    assert!(
        matches!(said.as_slice(), [r] if r.starts_with("-M01 is rated 230 V; its supply gives 400 V line-to-line, L1 (400/230 V 3~")),
        "{said:?}"
    );
    rate(h, "M01", "415 V");
    assert_eq!(rows(h), [""; 0]);
}

/// The 110 V motor -M91 is on L1, 230 V to the neutral, through a breaker and a contact. With a soft starter's output on it
/// as well the contact is its bypass: what the motor sees is not known, and nothing is said.
#[test]
fn a_soft_starter_ends_the_way_back_though_it_has_a_bypass() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let (page, one) = page(h);
    run(h, "place", json!({"symbol": "no", "at": [60.0, 200.0], "tag": "K91"}));
    let (a, b) = (pin(h, page, "K91", "13"), pin(h, page, "K91", "14"));
    line(h, &[one, a], None).unwrap();
    run(h, "place", json!({"symbol": "motor1", "at": [60.0, 140.0], "tag": "M91"}));
    let (u, n) = (pin(h, page, "M91", "U1"), pin(h, page, "M91", "U2"));
    line(h, &[b, [b[0], u[1] + 10.0], [u[0], u[1] + 10.0], u], None).unwrap();
    let up = [n[0] + 15.0, n[1] + 10.0];
    run(h, "place", json!({"symbol": "terminal_block", "at": up}));
    line(h, &[up, [n[0], up[1]], n], Some("N")).unwrap();
    rate(h, "M91", "110 V");
    let said = rows(h);
    assert!(said.iter().any(|r| r.starts_with("-M91 is rated 110 V; its supply gives 230 V line-to-neutral, L1")), "{said:?}");

    // Its current is worked out at that voltage while none is typed.
    let motor = device(h, "M91").hex();
    let typed = |h: &mut H, key: &str, value: Option<&str>| run(h, "setprop", json!({"device": motor, "key": key, "value": value}));
    for (key, value) in [("rating.power", "1.1 kW"), ("rating.power_factor", "0.8"), ("rating.efficiency", "80 %")] {
        typed(h, key, Some(value));
    }
    let current = |h: &mut H| {
        typed(h, "rating.voltage", None);
        let read = run(h, "deviceprops", json!({"device": motor}));
        typed(h, "rating.voltage", Some("110 V"));
        read["rating_fields"].as_array().unwrap().iter().find(|f| f["key"] == "rating.current").unwrap()["worked_out"].clone()
    };
    assert_eq!(current(h), json!("7.47 A"), "1100 W / (230 V x 0.8 x 0.8)");

    let side = [[-5.0, -10.0], [5.0, -10.0], [5.0, 10.0], [-5.0, 10.0]];
    run(
        h,
        "symbolnew",
        json!({
            "name": "Soft starter", "key": "softstarter",
            "graphics": [{"kind": "polyline", "vertices": side, "closed": true}],
            "points": [{"key": "L", "label": "L", "at": [0, 10]}, {"key": "T", "label": "T", "at": [0, -10]}],
            "slots": [{"text": "tag", "at": [-8, 0]}],
            "defaults": {"prefix": "T"},
        }),
    );
    run(h, "place", json!({"symbol": "softstarter", "at": [100.0, 200.0], "tag": "T91"}));
    let t = pin(h, page, "T91", "T");
    line(h, &[t, [t[0], u[1] + 5.0], [u[0], u[1] + 5.0], u], None).unwrap();
    assert_eq!(rows(h), [""; 0]);
    assert_eq!(current(h), json!(null), "nor is there a figure at a voltage it may not see");
}
