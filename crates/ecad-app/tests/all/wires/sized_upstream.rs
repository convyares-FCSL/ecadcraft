//! What a wire is sized for by what is upstream of it, on pages added to the demo, each case worked by hand
//! (docs/user/checks/ratings.md, "Wire or cable rated below what feeds it").

use ecad_model::{PageId, WireId};
use serde_json::{Value, json};

use super::fed_by_supply::manual;
use super::rating::H;
use super::volt_drop::{demo, device, length, rows, run};
use super::ways_to_a_load::{clamps, line};
use crate::cables::worst_line::pin;
use crate::canvas::mouse::{Deltas, doc};

pub(super) fn set(h: &mut H, tag: &str, key: &str, value: Value) {
    let c = device(h, tag);
    run(h, "setprop", json!({"device": c.hex(), "key": key, "value": value}));
}

/// A new page with `devices` on it, each a symbol, a tag and a place, all at the location +CP1.
pub(super) fn page(h: &mut H, devices: &[(&str, &str, [f64; 2])]) -> PageId {
    let page: PageId = serde_json::from_value(run(h, "newpage", json!({"title": "Upstream"}))["page"].clone()).unwrap();
    run(h, "openpage", json!({"page": page.hex()}));
    for (symbol, tag, at) in devices {
        run(h, "place", json!({"symbol": symbol, "at": at, "tag": tag}));
        set(h, tag, "location", json!("+CP1"));
    }
    page
}

/// What `ratings` says wire `w` is sized for.
pub(super) fn sized(h: &mut H, w: WireId) -> Value {
    run(h, "ratings", json!({"wire": w.hex()}))["ratings"][0]["sized_for"].clone()
}

pub(super) fn amps(h: &mut H, w: WireId) -> f64 {
    let v = sized(h, w);
    v["amps"].as_f64().unwrap_or_else(|| panic!("{v}"))
}

/// The rows of check `kind` that name `tag`.
pub(super) fn of(h: &mut H, kind: &str, tag: &str) -> Vec<String> {
    rows(h, kind).into_iter().filter(|r| r.contains(tag)).collect()
}

/// The results kept through the edits are those worked out afresh.
pub(super) fn same_afresh(h: &mut H) {
    let d = doc(h);
    let t = h.state_mut();
    let p = t.project().unwrap().clone();
    let kept = p.configure(&mut t.cad.session, |p| p.rating().results.clone()).unwrap();
    assert!(kept == ecad_electrical::circuits::kept::Kept::build(&d).results);
}

/// The 40 A supply -G95 feeds the terminal -X92:1, and that the 6 A breakers -F95 and -F96. The wires: to the terminal,
/// and to each breaker.
fn breakers(h: &mut H) -> (PageId, [WireId; 3], [f64; 2]) {
    let page = page(h, &[("psu", "G95", [100.0, 240.0]), ("mcb1", "F95", [60.0, 170.0]), ("mcb1", "F96", [90.0, 170.0])]);
    let ([fed, out], _) = clamps(h, page, "terminal_block_disconnect", [75.0, 205.0]);
    set(h, "X92", "location", json!("+CP1"));
    set(h, "G95", "rating.current", json!("40 A"));
    for f in ["F95", "F96"] {
        set(h, f, "rating", json!("C6"));
    }
    let (plus, one, two) = (pin(h, page, "G95", "+"), pin(h, page, "F95", "1"), pin(h, page, "F96", "1"));
    let main = line(h, &[plus, [plus[0], 225.0], [fed[0], 225.0], fed], Some("24V")).unwrap();
    let a = line(h, &[out, [out[0], 190.0], [one[0], 190.0], one], None).unwrap();
    let b = line(h, &[out, [out[0], 188.0], [two[0], 188.0], two], None).unwrap();
    (page, [main, a, b], out)
}

/// 6 + 6 = 12 A, not the 40 A the supply can give, while all it feeds is breakers with a known In within its location.
#[test]
fn a_wire_from_a_supply_to_breakers_only_is_sized_for_them() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let (_, [main, a, b], _) = breakers(h);
    assert_eq!([main, a, b].map(|w| amps(h, w)), [12.0, 6.0, 6.0]);
    assert_eq!(sized(h, main)["breakers"], json!(["-F95", "-F96"]));

    // Each 10 A: under the 12 A, and enough for one breaker. An error names what it is fed to.
    let under = of(h, "rating-under", "-G95");
    assert_eq!(under.len(), 1, "{under:?}");
    assert!(under[0].ends_with("carries 10 A; the breakers it feeds from -G95 are 12 A together: -F95, -F96"), "{under:?}");
    manual(h, main, "12");
    assert!(of(h, "rating-under", "-G95").is_empty());
    // Never silent, and one row for the supply however many wires.
    assert_eq!(
        of(h, "rating-fed-breakers", "-G95"),
        ["Wires from -G95 are sized for the breakers they feed, 12 A together, not for its 40 A output; keep them short."]
    );
    // Its length plays no part.
    length(h, main, Some("50"));
    assert_eq!(amps(h, main), 12.0);

    // Never more than the supply can give; then it is the supply's own current, and there is nothing to note.
    set(h, "G95", "rating.current", json!("5 A"));
    assert_eq!([main, a, b].map(|w| amps(h, w)), [5.0; 3]);
    assert!(of(h, "rating-fed-breakers", "-G95").is_empty());
    same_afresh(h);
}

/// Each condition that fails gives the supply's 40 A back to the wires it is true of, and to no other.
#[test]
fn a_wire_to_anything_else_is_sized_for_all_the_supply_gives() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let (page, wires, out) = breakers(h);
    let all = |h: &mut H| wires.map(|w| amps(h, w));

    // A breaker with no known In.
    set(h, "F96", "rating", Value::Null);
    assert_eq!(all(h), [40.0, 6.0, 40.0]);
    assert!(of(h, "rating-under", "-G95").iter().any(|r| r.ends_with("carries 10 A; -G95 is 40 A")));
    same_afresh(h);
    set(h, "F96", "rating", json!("C6"));
    assert_eq!(all(h), [12.0, 6.0, 6.0]);

    // A breaker at another location: the way to it leaves the supply's.
    set(h, "F96", "location", json!("+FIELD"));
    assert_eq!(all(h), [40.0, 6.0, 40.0]);
    set(h, "F96", "location", json!("+CP1"));
    // The terminal between at another location: all of them go by it.
    set(h, "X92", "location", json!("+FIELD"));
    assert_eq!(all(h), [40.0; 3]);
    set(h, "X92", "location", json!("+CP1"));
    // A supply with no location: what is inside is not known.
    set(h, "G95", "location", Value::Null);
    assert_eq!(all(h), [40.0; 3]);
    set(h, "G95", "location", json!("+CP1"));
    assert_eq!(all(h), [12.0, 6.0, 6.0]);

    // A lamp straight on the terminal.
    run(h, "place", json!({"symbol": "lamp", "at": [130.0, 170.0], "tag": "H95"}));
    set(h, "H95", "location", json!("+CP1"));
    let x1 = pin(h, page, "H95", "X1");
    let to_lamp = line(h, &[out, [x1[0], out[1]], x1], None).unwrap();
    assert!(wires.iter().all(|w| doc(h).wires().contains_key(w)), "drawing it kept the other wires");
    assert_eq!(all(h), [40.0, 6.0, 6.0]);
    assert_eq!(amps(h, to_lamp), 40.0);
    same_afresh(h);
    // The wire's rating, and the wire.
    run(h, "undo", json!({}));
    run(h, "undo", json!({}));
    assert_eq!(all(h), [12.0, 6.0, 6.0]);

    // A core of a cable, however short.
    let at = pin(h, page, "G95", "+");
    let v = run(h, "cableslash", json!({"from": [at[0] - 2.0, 230.0], "to": [at[0] + 2.0, 230.0], "tag": "-W95"}));
    run(h, "rating", json!({"cable": v["cable"], "basis": "manual", "manual": 10}));
    let r = run(h, "ratings", json!({"cable": v["cable"]}))["ratings"][0].clone();
    assert_eq!(r["sized_for"]["amps"], json!(40.0), "{r}");
}

/// 240 VA at 24 V is 10 A: in full, though only a 2 A breaker follows, and it limits nothing.
#[test]
fn a_wire_from_a_transformer_is_sized_for_its_secondary_current() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let page = page(h, &[("trafo", "T95", [100.0, 240.0]), ("mcb1", "F95", [100.0, 170.0])]);
    set(h, "F95", "rating", json!("C2"));
    let secondary = {
        let (d, t) = (doc(h), device(h, "T95"));
        let out = d.connection_points_of(t).find(|(_, p)| p.role == Some(ecad_model::PointRole::Output));
        out.and_then(|(_, p)| p.label.as_deref().map(str::to_string)).unwrap()
    };
    let (from, to) = (pin(h, page, "T95", &secondary), pin(h, page, "F95", "1"));
    let w = line(h, &[from, [from[0], 200.0], [to[0], 200.0], to], None).unwrap();
    manual(h, w, "3");
    // Not known yet: one row says which values are missing.
    assert!(of(h, "rating-under", "-T95").is_empty());
    assert!(of(h, "rating-device-unread", "-T95").iter().any(|r| r.contains("secondary current is not known")));
    let unprotected = rows(h, "rating-no-device").len();

    set(h, "T95", "rating.voltages", json!("400/24 V"));
    set(h, "T95", "rating.apparent_power", json!("240 VA"));
    assert!(of(h, "rating-device-unread", "-T95").is_empty());
    let under = of(h, "rating-under", "-T95");
    assert!(under.len() == 1 && under[0].ends_with("carries 3 A; -T95 is 10 A"), "{under:?}");
    assert_eq!(sized(h, w)["breakers"], Value::Null, "no exception for a transformer");
    assert_eq!(rows(h, "rating-no-device").len(), unprotected, "the transformer protects nothing: the note stays");
    assert!(of(h, "rating-fed-breakers", "-T95").is_empty());

    // Its way back is not judged, and is once its potential is a line.
    run(h, "potential", json!({"wire": w.hex(), "value": "0V"}));
    assert!(of(h, "rating-under", "-T95").is_empty());
    let mut table = run(h, "wiresettings", json!({}))["potentials"].clone();
    for r in table.as_array_mut().unwrap() {
        let r = r.as_object_mut().unwrap();
        r.retain(|_, v| !v.is_null());
        r.entry("prefix").or_insert(json!(""));
        if r["name"] == json!("0V") {
            r.insert("kind".into(), json!("dc_plus"));
        }
    }
    run(h, "wiresettings", json!({"potentials": table}));
    assert_eq!(of(h, "rating-under", "-T95").len(), 1);

    // As typed on its nameplate.
    set(h, "T95", "rating.current", json!("2 A"));
    assert_eq!(amps(h, w), 2.0);
    // 240 VA over three phases: 240 / (24 x 1.732) = 5.77 A.
    set(h, "T95", "rating.current", Value::Null);
    set(h, "T95", "rating.phases", json!("3~"));
    assert!((amps(h, w) - 5.7735).abs() < 1e-3);
    same_afresh(h);
}

/// Two wires between the terminals -X92:1 and -X92:2, a clamp each, share the supply's 40 A: equally, until the size and
/// length of both are known.
#[test]
fn wires_between_the_same_two_places_share_the_current() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let page = page(h, &[("psu", "G95", [100.0, 250.0]), ("lamp", "H95", [70.0, 130.0])]);
    set(h, "G95", "rating.current", json!("40 A"));
    let ([in1, out1], _) = clamps(h, page, "terminal_block_disconnect", [70.0, 215.0]);
    let ([in2, out2], _) = clamps(h, page, "terminal_block_disconnect", [70.0, 180.0]);
    let (plus, x1) = (pin(h, page, "G95", "+"), pin(h, page, "H95", "X1"));
    let feed = line(h, &[plus, [plus[0], 235.0], [in1[0], 235.0], in1], Some("24V")).unwrap();
    let one = line(h, &[out1, in2], None).unwrap();
    assert_eq!(amps(h, one), 40.0);
    assert_eq!(sized(h, one)["in_parallel"], Value::Null);
    let two = line(h, &[in1, [40.0, in1[1]], [40.0, out2[1]], out2], None).unwrap();
    let on = line(h, &[out2, x1], None).unwrap();
    assert_eq!([feed, one, two, on].map(|w| amps(h, w)), [40.0, 20.0, 20.0, 40.0]);
    let under = of(h, "rating-under", "20 A");
    assert!(
        under.iter().any(|r| r.ends_with("its share of -G95's 40 A is 20 A, 2 in parallel taken as equal: a size or a length is not known")),
        "{under:?}"
    );

    // 1.5 mm2 over 1 m beside 2.5 mm2 over 1 m: 40 x 1.5 / 4 = 15 A and 40 x 2.5 / 4 = 25 A.
    for (w, size) in [(one, "1.5"), (two, "2.5")] {
        run(h, "setprop", json!({"wire": w.hex(), "key": "size", "value": size}));
        length(h, w, Some("1"));
    }
    assert_eq!([one, two].map(|w| amps(h, w)), [15.0, 25.0]);
    assert_eq!(sized(h, one)["taken_as_equal"], Value::Null);
    // The first twice as long: 0.75 to 2.5, so 40 x 0.75 / 3.25 = 9.23 A and 30.77 A. The other goes by it too.
    length(h, one, Some("2"));
    assert!((amps(h, one) - 9.2308).abs() < 1e-3 && (amps(h, two) - 30.7692).abs() < 1e-3);
    same_afresh(h);
    crate::wires::volt_drop::erase(h, one);
    assert_eq!(amps(h, two), 40.0);
}

/// A wire to a fuse bank is sized for its outputs added up: 2 + 4 = 6 A. An output with no fuse rating counts once it has a
/// wire, and then the sum is not known.
#[test]
fn a_wire_to_a_fuse_bank_is_sized_for_its_outputs_together() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let page = page(h, &[("psu", "G95", [60.0, 240.0]), ("fusebank4", "F95", [120.0, 170.0]), ("lamp", "H95", [240.0, 110.0])]);
    set(h, "G95", "rating.current", json!("40 A"));
    set(h, "F95", "rating.1", json!("2 A"));
    set(h, "F95", "rating.2", json!("4 A"));
    let (plus, fed) = (pin(h, page, "G95", "+"), pin(h, page, "F95", "L+"));
    let w = line(h, &[plus, [plus[0], 215.0], [fed[0], 215.0], fed], Some("24V")).unwrap();
    assert_eq!(amps(h, w), 6.0);
    let (third, x1) = (pin(h, page, "F95", "3"), pin(h, page, "H95", "X1"));
    line(h, &[third, [third[0], 140.0], [x1[0], 140.0], x1], None).unwrap();
    assert_eq!(amps(h, w), 40.0);
    same_afresh(h);
}

/// What `power` says of source `-T95`: what it may give, and what it runs.
fn transformer(h: &mut H) -> (Option<f64>, f64) {
    let v = run(h, "power", json!({"source": "-T95"}));
    let r = v["sources"].as_array().unwrap().iter().find(|r| r["source"] == json!("-T95")).unwrap_or_else(|| panic!("{v}")).clone();
    (r["capacity"].as_f64(), r["current_drawn"].as_f64().unwrap())
}

/// Power holds a transformer to the secondary current its wires are sized for: worked out, for three phases, or as typed. A
/// wire from it with no rating of its own is counted, as is one from the incoming supply once that is protected at something.
#[test]
fn power_and_the_count_of_unrated_wires_know_a_transformer() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let page = page(
        h,
        &[("trafo", "T95", [100.0, 240.0]), ("lamp", "H95", [60.0, 150.0]), ("lamp", "H96", [160.0, 150.0]), ("mcb1", "F97", [220.0, 170.0])],
    );
    let out: Vec<String> = {
        let (d, t) = (doc(h), device(h, "T95"));
        let of = d.connection_points_of(t).filter(|(_, p)| p.role == Some(ecad_model::PointRole::Output) && !p.protective_earth);
        of.filter_map(|(_, p)| p.label.as_deref().map(str::to_string)).collect()
    };
    let mut wires = Vec::new();
    for (i, (tag, amps)) in [("H95", "8 A"), ("H96", "3 A")].into_iter().enumerate() {
        set(h, tag, "rating.current", json!(amps));
        let (from, to) = (pin(h, page, "T95", &out[i]), pin(h, page, tag, "X1"));
        let y = 200.0 + 5.0 * i as f64;
        wires.push(line(h, &[from, [from[0], y], [to[0], y], to], None).unwrap());
    }
    set(h, "T95", "rating.voltages", json!("400/24 V"));
    set(h, "T95", "rating.apparent_power", json!("240 VA"));
    assert_eq!(transformer(h), (Some(10.0), 11.0), "one phase: all its loads together");
    assert_eq!(of(h, "power-over", "-T95").len(), 1);
    set(h, "T95", "rating.phases", json!("3~"));
    let (gives, runs) = transformer(h);
    assert!((gives.unwrap() - 5.7735).abs() < 1e-3 && runs == 8.0, "its most loaded line: {gives:?} {runs}");
    set(h, "T95", "rating.current", json!("9 A"));
    assert_eq!(transformer(h), (Some(9.0), 8.0));
    assert!(of(h, "power-over", "-T95").is_empty());
    assert_eq!(amps(h, wires[0]), 9.0, "its wires go by the same");

    let count = |h: &mut H| rows(h, "rating-no-data").iter().filter_map(|r| r.split(' ').next()?.parse::<usize>().ok()).sum::<usize>();
    manual(h, wires[0], "10");
    let rated = count(h);
    run(h, "rating", json!({"wire": wires[0].hex(), "basis": null, "manual": null}));
    assert_eq!(count(h), rated + 1, "the wire from the transformer has none");
    same_afresh(h);
}

/// Two cables side by side between the same two clamps: with no size and length for each, nobody knows how they share, so each is
/// sized for all of it (docs/user/cables.md, "Cables side by side").
#[test]
fn cores_side_by_side_have_no_share_that_is_not_known() {
    let (_tmp, mut h) = demo(Deltas::default());
    let h = &mut h;
    let page = page(h, &[("psu", "G95", [100.0, 250.0]), ("lamp", "H95", [70.0, 130.0])]);
    set(h, "G95", "rating.current", json!("40 A"));
    let ([in1, out1], _) = clamps(h, page, "terminal_block_disconnect", [70.0, 215.0]);
    let ([in2, out2], _) = clamps(h, page, "terminal_block_disconnect", [70.0, 180.0]);
    let (plus, x1) = (pin(h, page, "G95", "+"), pin(h, page, "H95", "X1"));
    line(h, &[plus, [plus[0], 235.0], [in1[0], 235.0], in1], Some("24V")).unwrap();
    line(h, &[out1, in2], None).unwrap();
    line(h, &[out2, x1], None).unwrap();
    let mid = (out1[1] + in2[1]) / 2.0;
    let beside = json!({"points": [out1, [out1[0], mid + 4.0], [40.0, mid + 4.0], [40.0, mid - 4.0], [in2[0], mid - 4.0], in2]});
    run(h, "wire", beside);
    run(h, "cableslash", json!({"from": [out1[0] - 3.0, mid], "to": [out1[0] + 3.0, mid], "tag": "-W95"}));
    run(h, "cableslash", json!({"from": [37.0, mid], "to": [43.0, mid], "tag": "-W96"}));
    let d = doc(h);
    let core = |tag: &str| d.cables().values().find(|c| c.tag_shown().is_some_and(|t| t.contains(tag))).and_then(|c| c.cores[0].wire()).unwrap();
    let cores = ["W95", "W96"].map(core);
    assert_ne!(cores[0], cores[1]);
    for w in cores {
        assert_eq!((amps(h, w), sized(h, w)["in_parallel"].clone()), (40.0, Value::Null));
    }
    same_afresh(h);
}
