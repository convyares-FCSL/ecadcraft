//! Test pulses that meet, a pulse at the wrong input or at a standard one, and an input fed with none (docs/user/checks/wiring.md,
//! "Two test pulses joined", "Test pulse at the wrong input", "Safety input fed with no test pulse" and "Test pulse at a
//! standard input"): the two channels of an emergency stop, drawn on a new page of the demo. A right one has no row,
//! and each way to wire it wrong has the rows that name both ends.

use ecad_electrical::checks::Kind;
use serde_json::json;

use super::miswired::Drawn;
use crate::common::ById;

/// Safety relay `tag`, a box with its points `labels` 20 mm apart along its lower edge, from `x` at 200.
fn relay(d: &mut Drawn, tag: &str, x: f64, labels: &[&str]) {
    let right = x + 20.0 * labels.len() as f64 - 10.0;
    let v = d.run("line", json!({"points": [[x - 10.0, 200.0], [right, 200.0], [right, 220.0], [x - 10.0, 220.0], [x - 10.0, 200.0]]}));
    let points: Vec<_> = labels.iter().enumerate().map(|(i, l)| json!({"key": l, "label": l, "at": [x + 20.0 * i as f64, 200.0]})).collect();
    let key = tag.to_lowercase();
    let made = d.run(
        "makesymbol",
        json!({"handles": v["handles"], "name": key, "key": key, "defaults": {"prefix": "K"}, "points": points,
            "slots": [{"text": "tag", "at": [x, 210.0]}]}),
    );
    d.run("setprop", json!({"device": made["device"], "key": "tag", "value": format!("-{tag}")}));
}

fn pulse(d: &mut Drawn, device: &str, point: &str, says: &str, name: &str, from: &str) {
    d.run("testpulse", json!({"device": device, "point": point, "use": says, "name": name, "from": from}));
}

/// Relay -K91: S11 gives T1, S21 gives T2, S12 expects T1, S22 expects T2; and stop -S91 with a block under each output.
/// The lower side of the first block is at (100, 165), of the second at (120, 165).
fn stop(d: &mut Drawn) {
    relay(d, "K91", 100.0, &["S11", "S21", "S12", "S22"]);
    for (point, says, name) in [("S11", "gives", "T1"), ("S21", "gives", "T2"), ("S12", "expects", "T1"), ("S22", "expects", "T2")] {
        pulse(d, "-K91", point, says, name, "-K91");
    }
    for x in [100.0, 120.0] {
        d.place("pbnc", "S91", [x, 170.0]);
        d.wire(&[[x, 200.0], [x, 175.0]]);
    }
}

/// The first channel back to S12, and the second to S22.
fn right(d: &mut Drawn) {
    d.wire(&[[100.0, 165.0], [100.0, 150.0], [140.0, 150.0], [140.0, 200.0]]);
    d.wire(&[[120.0, 165.0], [120.0, 160.0], [160.0, 160.0], [160.0, 200.0]]);
}

fn both(d: &mut Drawn) -> (Vec<String>, Vec<String>) {
    (d.rows(Kind::PulsesJoined), d.rows(Kind::PulseUnexpected))
}

fn none() -> (Vec<String>, Vec<String>) {
    (Vec::new(), Vec::new())
}

#[test]
fn two_channels_wired_right_have_no_row_and_crossed_at_the_stop_one_at_each_input() {
    let mut d = Drawn::new("pulses-stop");
    assert_eq!(both(&mut d), none(), "the demo is wired right");
    stop(&mut d);
    assert_eq!(both(&mut d), none(), "nothing comes back yet");
    right(&mut d);
    assert_eq!(both(&mut d), none());
    d.run("u", json!({}));
    d.run("u", json!({}));
    d.wire(&[[100.0, 165.0], [100.0, 150.0], [160.0, 150.0], [160.0, 200.0]]);
    d.wire(&[[120.0, 165.0], [120.0, 160.0], [140.0, 160.0], [140.0, 200.0]]);
    let (joined, wrong) = both(&mut d);
    assert_eq!(joined, Vec::<String>::new(), "no two meet");
    assert_eq!(wrong.len(), 2, "{wrong:?}");
    assert!(wrong[0].starts_with("-K91:S12 expects T1 of -K91 and gets T2 from -K91:S21, through -S91:"), "{wrong:?}");
    assert!(wrong[1].starts_with("-K91:S22 expects T2 of -K91 and gets T1 from -K91:S11, through -S91:"), "{wrong:?}");
}

/// The lower terminals of the two channels, 1 and 2 of -X91, wired on to the inputs.
fn strip(d: &mut Drawn) {
    for x in [140.0, 160.0] {
        d.place("terminal_block", "X91", [x, 180.0]);
        d.wire(&[[x, 180.0], [x, 200.0]]);
    }
}

#[test]
fn two_channels_crossed_at_a_terminal_strip_are_a_row_at_each_input() {
    let mut d = Drawn::new("pulses-strip");
    stop(&mut d);
    strip(&mut d);
    d.wire(&[[100.0, 165.0], [100.0, 150.0], [160.0, 150.0], [160.0, 180.0]]);
    let (joined, wrong) = both(&mut d);
    assert_eq!((joined.len(), wrong.len()), (0, 1), "one channel so far: {wrong:?}");
    d.wire(&[[120.0, 165.0], [120.0, 160.0], [140.0, 160.0], [140.0, 180.0]]);
    let (joined, wrong) = both(&mut d);
    assert_eq!((joined.len(), wrong.len()), (0, 2), "{wrong:?}");
    assert!(wrong.iter().all(|r| r.contains("through -S91:")), "{wrong:?}");
}

#[test]
fn two_channels_shorted_together_are_one_row_that_says_where() {
    let mut d = Drawn::new("pulses-short");
    stop(&mut d);
    strip(&mut d);
    d.wire(&[[100.0, 165.0], [100.0, 150.0], [140.0, 150.0], [140.0, 180.0]]);
    d.wire(&[[120.0, 165.0], [120.0, 160.0], [160.0, 160.0], [160.0, 180.0]]);
    assert_eq!(both(&mut d), none());
    // Past the contacts, by a jumper bar.
    d.run("jumperbar", json!({"strip": "-X91", "positions": "1-2"}));
    let (joined, wrong) = both(&mut d);
    assert_eq!((joined.len(), wrong.len()), (1, 0), "{joined:?} {wrong:?}");
    let by_bar = joined[0].starts_with("Two test pulses are joined by a jumper bar, -X91:1 to -X91:2: ")
        || joined[0].starts_with("Two test pulses are joined by a jumper bar, -X91:2 to -X91:1: ");
    assert!(by_bar && joined[0].contains("T1 from -K91:S11 and T2 from -K91:S21, through -S91:"), "{joined:?}");
    d.run("u", json!({}));
    // By a wire between the two terminals.
    d.wire(&[[140.0, 180.0], [160.0, 180.0]]);
    let (joined, wrong) = both(&mut d);
    assert_eq!((joined.len(), wrong.len()), (1, 0), "{joined:?} {wrong:?}");
    assert!(joined[0].contains("joined between -X91:") && joined[0].contains("through -S91:"), "{joined:?}");
    d.run("u", json!({}));
    assert_eq!(both(&mut d), none());
    // Before the contacts: no contact lies between.
    d.wire(&[[100.0, 175.0], [120.0, 175.0]]);
    let (joined, wrong) = both(&mut d);
    assert_eq!((joined.len(), wrong.len()), (1, 0), "{joined:?} {wrong:?}");
    assert!(joined[0].contains("joined between -S91:") && !joined[0].contains("through"), "{joined:?}");
}

/// Two blocks of one stop with the same markings are two contacts.
#[test]
fn contact_blocks_marked_alike_are_not_taken_for_one() {
    let mut d = Drawn::new("pulses-alike");
    relay(&mut d, "K91", 100.0, &["S11", "S21", "S12", "S22"]);
    for (point, says, name) in [("S11", "gives", "T1"), ("S21", "gives", "T2"), ("S12", "expects", "T1"), ("S22", "expects", "T2")] {
        pulse(&mut d, "-K91", point, says, name, "-K91");
    }
    let made = d.run("place", json!({"symbol": "pbnc", "tag": "S91", "at": [100.0, 170.0], "contacts": "1/2 NC, 1/2 NC"}));
    d.run("place", json!({"symbol": "pbnc", "device": made["device"], "at": [120.0, 170.0]}));
    let labels: Vec<String> = points(&mut d, "-S91").into_iter().map(|(l, _)| l).collect();
    assert_eq!(labels.iter().filter(|l| *l == "1").count(), 2, "{labels:?}");
    for x in [100.0, 120.0] {
        d.wire(&[[x, 200.0], [x, 175.0]]);
    }
    right(&mut d);
    assert_eq!(both(&mut d), none());
}

/// T1 through one block of each of two stops, to an input of its own relay and to one of another that expects it.
#[test]
fn one_pulse_used_for_two_stops_is_right() {
    let mut d = Drawn::new("pulses-shared");
    stop(&mut d);
    right(&mut d);
    relay(&mut d, "K92", 200.0, &["S12"]);
    d.place("pbnc", "S92", [80.0, 170.0]);
    d.wire(&[[80.0, 175.0], [80.0, 185.0], [100.0, 185.0]]);
    d.wire(&[[80.0, 165.0], [80.0, 140.0], [200.0, 140.0], [200.0, 200.0]]);
    pulse(&mut d, "-K92", "S12", "expects", "T1", "-K91");
    assert_eq!(both(&mut d), none());
    // T1 of its own relay is another pulse.
    pulse(&mut d, "-K92", "S12", "expects", "T1", "-K92");
    let (joined, wrong) = both(&mut d);
    assert_eq!((joined.len(), wrong.len()), (0, 1), "{wrong:?}");
    assert!(wrong[0].starts_with("-K92:S12 expects T1 of -K92 and gets T1 from -K91:S11, through -S92:"), "{wrong:?}");
}

/// The stop and a gate switch in series, in the first channel; then the pair goes to the second channel's input.
#[test]
fn a_pulse_goes_through_two_contacts_in_series() {
    let mut d = Drawn::new("pulses-series");
    stop(&mut d);
    d.place("interlocknc", "B91", [100.0, 140.0]);
    d.wire(&[[100.0, 165.0], [100.0, 145.0]]);
    d.wire(&[[100.0, 135.0], [100.0, 120.0], [140.0, 120.0], [140.0, 200.0]]);
    assert_eq!(both(&mut d), none());
    d.run("u", json!({}));
    d.wire(&[[100.0, 135.0], [100.0, 120.0], [160.0, 120.0], [160.0, 200.0]]);
    let (joined, wrong) = both(&mut d);
    assert_eq!((joined.len(), wrong.len()), (0, 1), "{wrong:?}");
    let (stop, gate) = (wrong[0].find("-S91:"), wrong[0].find("-B91:"));
    assert!(stop.is_some() && gate.is_some() && stop != gate, "{wrong:?}");
}

/// Nothing said is no pulse; one input nothing comes to has no row; and a pulse is not looked for on a supply.
#[test]
fn what_is_not_known_has_no_row() {
    let mut d = Drawn::new("pulses-unknown");
    stop(&mut d);
    d.wire(&[[100.0, 165.0], [100.0, 150.0], [160.0, 150.0], [160.0, 200.0]]);
    assert_eq!(both(&mut d).1.len(), 1);
    d.run("testpulse", json!({"device": "-K91", "point": "S11"}));
    assert_eq!(both(&mut d), none(), "S11 says nothing");
    d.place("terminal_block", "X92", [180.0, 180.0]);
    d.live(&[[180.0, 180.0], [180.0, 190.0], [140.0, 190.0], [140.0, 200.0]], "24V");
    assert_eq!(both(&mut d), none(), "S12 is fed from the supply");
}

/// A pulse of a safety potential, for an output that is not drawn.
#[test]
fn a_pulse_of_a_potential_comes_to_the_wrong_input() {
    let mut d = Drawn::new("pulses-potential");
    relay(&mut d, "K91", 100.0, &["S12"]);
    pulse(&mut d, "-K91", "S12", "expects", "T1", "-K91");
    let mut table = d.run("wiresettings", json!({}))["potentials"].clone();
    table.as_array_mut().unwrap().push(json!({"name": "SAFE2", "prefix": "SAFE2", "kind": "safety", "test_pulse": {"name": "T2", "from": "-K91"}}));
    d.run("wiresettings", json!({"potentials": table}));
    d.place("terminal_block", "X91", [100.0, 150.0]);
    d.place("pbnc", "S91", [100.0, 175.0]);
    d.live(&[[100.0, 150.0], [100.0, 170.0]], "SAFE2");
    d.wire(&[[100.0, 180.0], [100.0, 200.0]]);
    let (joined, wrong) = both(&mut d);
    assert_eq!((joined.len(), wrong.len()), (0, 1), "{wrong:?}");
    assert!(wrong[0].contains("gets T2 from potential SAFE2, through -S91:"), "{wrong:?}");
}

/// A change follows again the pulses of the circuits it reaches, and no other.
#[test]
fn an_edit_follows_only_the_pulses_it_reaches() {
    let mut d = Drawn::new("pulses-counts");
    stop(&mut d);
    right(&mut d);
    for (i, x) in [200.0, 240.0, 280.0].into_iter().enumerate() {
        let tag = format!("K{}", 94 + i);
        relay(&mut d, &tag, x, &["S11"]);
        pulse(&mut d, &format!("-{tag}"), "S11", "gives", "T1", &format!("-{tag}"));
    }
    let followed = |d: &mut Drawn| {
        let t = d.h.state_mut();
        let p = t.project().unwrap().clone();
        p.configure(&mut t.cad.session, |p| p.checks().pulses_followed()).unwrap()
    };
    let before = followed(&mut d);
    d.place("lamp", "H91", [60.0, 100.0]);
    d.wire(&[[60.0, 95.0], [60.0, 80.0]]);
    assert_eq!(followed(&mut d), before, "a wire of no safety circuit");
    d.place("terminal_block", "X93", [100.0, 130.0]);
    d.wire(&[[100.0, 130.0], [100.0, 150.0]]);
    let after = followed(&mut d);
    assert!((before + 1..=before + 2).contains(&after), "-K91's alone, once for each command: {before} then {after}");
}

#[test]
fn turned_off_or_ignored_the_row_goes() {
    let mut d = Drawn::new("pulses-off");
    stop(&mut d);
    d.wire(&[[100.0, 175.0], [120.0, 175.0]]);
    assert_eq!(d.rows(Kind::PulsesJoined).len(), 1);
    let listed = |d: &mut Drawn| {
        let v = d.run("checks", json!({"kinds": [Kind::PulsesJoined.name()]}));
        (v["checks"].as_array().cloned().unwrap_or_default(), v["ignored"].as_array().map_or(0, Vec::len))
    };
    let finding = listed(&mut d).0[0]["finding"].clone();
    d.run("ignorecheck", json!({"finding": finding, "reason": "Joined on purpose"}));
    // Another name for the relay is the same finding.
    let relay = crate::pages::project_panel::doc(&mut d.h).components_tagged("-K91")[0];
    d.run("setprop", json!({"device": relay.hex(), "key": "tag", "value": "-K99"}));
    let (open, ignored) = listed(&mut d);
    assert_eq!((open.len(), ignored), (0, 1));
    d.run("checkrule", json!({"check": Kind::PulsesJoined.name(), "on": "no"}));
    let (open, ignored) = listed(&mut d);
    assert_eq!((open.len(), ignored), (0, 0));
}

/// Where the points of device `tag` stand on the page, by their labels and keys.
fn points(d: &mut Drawn, tag: &str) -> Vec<(String, [f64; 2])> {
    let m = crate::pages::project_panel::doc(&mut d.h);
    let c = m.components_tagged(tag)[0];
    let page = m.representations_of(ecad_model::Subject::Device(c)).next().unwrap().1.page;
    let at = |t| ecad_model::connectivity::derive::connection_point_position(&m, page, t);
    m.connection_points_of(c).filter_map(|(t, x)| at(t).map(|p| (x.label.as_deref().unwrap_or("").to_string(), [p.x, p.y]))).collect()
}

/// S11 goes to the common of a change-over and S21 to one way out; the other way out goes on to an input.
#[test]
fn the_two_ways_out_of_a_change_over_are_not_joined() {
    let mut d = Drawn::new("pulses-change-over");
    relay(&mut d, "K91", 100.0, &["S11", "S21", "S12"]);
    pulse(&mut d, "-K91", "S11", "gives", "T1", "-K91");
    pulse(&mut d, "-K91", "S21", "gives", "T2", "-K91");
    pulse(&mut d, "-K91", "S12", "expects", "T1", "-K91");
    d.place("co", "K93", [60.0, 100.0]);
    let at = points(&mut d, "-K93");
    let of = |l: &str| at.iter().find(|(x, _)| x == l).unwrap_or_else(|| panic!("{l}: {at:?}")).1;
    let (common, closed, open) = (of("11"), of("12"), of("14"));
    // Each on a lane of its own, out to the side it stands on.
    let to = |d: &mut Drawn, from: [f64; 2], lane: f64, x: f64| {
        let out = if from[1] < 100.0 { 85.0 - lane } else { 115.0 + lane };
        d.wire(&[from, [from[0], out], [x, out], [x, 200.0]]);
    };
    to(&mut d, closed, 0.0, 100.0);
    to(&mut d, open, 10.0, 120.0);
    assert_eq!(both(&mut d), none(), "T1 on one way out and T2 on the other: never closed together");
    to(&mut d, common, 0.0, 140.0);
    assert_eq!(both(&mut d).0, Vec::<String>::new());
    d.run("u", json!({}));
    d.run("u", json!({}));
    // T2 on the common instead: joined through the closed side.
    to(&mut d, common, 0.0, 120.0);
    let (joined, _) = both(&mut d);
    assert_eq!(joined.len(), 1, "{joined:?}");
    assert!(joined[0].starts_with("Two test pulses are joined through -K93:11-12: T1 from -K91:S11 and T2 from -K91:S21"), "{joined:?}");
}

/// The channels of a safety input and a safety output slot say it too. The demo's node takes the two in, so they show as
/// its slots 5 and 6.
#[test]
fn a_plc_input_that_expects_another_pulse_and_an_output_that_meets_one() {
    let mut d = Drawn::new("pulses-plc");
    relay(&mut d, "K91", 60.0, &["S21"]);
    pulse(&mut d, "-K91", "S21", "gives", "T2", "-K91");
    d.place("plcdi", "A91", [60.0, 60.0]);
    d.run("plcchannels", json!({"slot": "-A91", "rest": true, "at": [40.0, 150.0]}));
    d.run("testpulse", json!({"device": "-A91", "channel": 0, "use": "expects", "name": "T1", "from": "-K91"}));
    d.place("pbnc", "S91", [60.0, 180.0]);
    d.wire(&[[60.0, 200.0], [60.0, 185.0]]);
    d.wire(&[[60.0, 175.0], [60.0, 165.0], [40.0, 165.0], [40.0, 155.0]]);
    let (joined, wrong) = both(&mut d);
    assert_eq!((joined.len(), wrong.len()), (0, 1), "{joined:?} {wrong:?}");
    assert!(wrong[0].starts_with("-N11S05:1 expects T1 of -K91 and gets T2 from -K91:S21, through -S91:"), "{wrong:?}");
    d.run("testpulse", json!({"device": "-A91", "channel": 0, "use": "expects", "name": "T2", "from": "-K91"}));
    assert_eq!(both(&mut d), none());
    d.place("terminal_block", "X91", [80.0, 165.0]);
    d.wire(&[[60.0, 165.0], [80.0, 165.0]]);
    d.place("plcdq", "A92", [260.0, 60.0]);
    d.run("plcchannels", json!({"slot": "-A92", "rest": true, "at": [40.0, 230.0]}));
    d.run("testpulse", json!({"device": "-A92", "channel": 0, "use": "gives", "name": "T7"}));
    d.wire(&[[40.0, 235.0], [20.0, 235.0], [20.0, 165.0], [40.0, 165.0]]);
    let (joined, wrong) = both(&mut d);
    assert_eq!((joined.len(), wrong.len()), (1, 0), "{joined:?} {wrong:?}");
    assert!(joined[0].contains("T7 from -N11S06:1") && joined[0].contains("T2 from -K91:S21"), "{joined:?}");
}

/// The two halves of a connector pin carry one pulse, so a wire between the pins past it joins the two outputs.
#[test]
fn a_pulse_goes_through_a_plug_and_a_cable() {
    let mut d = Drawn::new("pulses-plug");
    relay(&mut d, "K91", 100.0, &["S11", "S21"]);
    pulse(&mut d, "-K91", "S11", "gives", "T1", "-K91");
    pulse(&mut d, "-K91", "S21", "gives", "T2", "-K91");
    // A pin's halves stand side by side, 5 mm each way from its middle.
    for (pin, x, y) in [("1", 100.0, 170.0), ("2", 120.0, 150.0)] {
        d.run("place", json!({"symbol": "pinpair", "tag": "X95", "pin": pin, "at": [140.0, y], "rotation": 90}));
        d.wire(&[[x, 200.0], [x, y], [135.0, y]]);
    }
    assert_eq!(both(&mut d), none());
    let wire = d.wire(&[[145.0, 170.0], [160.0, 170.0], [160.0, 150.0], [145.0, 150.0]]);
    let wire = wire["wire"].as_str().map(str::to_string).unwrap_or_else(|| panic!("{wire}"));
    d.run("cableadd", json!({"wires": [wire], "tag": "W91"}));
    let (joined, _) = both(&mut d);
    assert_eq!(joined.len(), 1, "{joined:?}");
    assert!(joined[0].starts_with("Two test pulses are joined between -X95:"), "{joined:?}");
}

/// Pictures of the rows and of their topics in Help, when `ECAD_TESTER_SHOTS` names a folder.
#[test]
fn pictures_of_the_rows_and_their_help() {
    let Some(out) = std::env::var_os("ECAD_TESTER_SHOTS").map(std::path::PathBuf::from) else { return };
    let deltas = crate::canvas::mouse::Deltas::default();
    let mut d = Drawn::pictured("pulses-pictures", deltas.clone());
    stop(&mut d);
    strip(&mut d);
    d.wire(&[[100.0, 165.0], [100.0, 150.0], [160.0, 150.0], [160.0, 180.0]]);
    d.wire(&[[120.0, 165.0], [120.0, 160.0], [140.0, 160.0], [140.0, 180.0]]);
    relay(&mut d, "K92", 220.0, &["S11", "S21"]);
    pulse(&mut d, "-K92", "S11", "gives", "T1", "-K92");
    pulse(&mut d, "-K92", "S21", "gives", "T2", "-K92");
    for x in [220.0, 240.0] {
        d.place("terminal_block", "X92", [x, 170.0]);
        d.wire(&[[x, 200.0], [x, 170.0]]);
    }
    d.run("jumperbar", json!({"strip": "-X92", "positions": "1-2"}));
    d.run("zoom", json!({"mode": "extents"}));
    crate::inspector::tabs::only(&mut d.h, ecad_app::shell::cards::Card::Checks);
    d.h.run_steps(8);
    let _ = crate::canvas::mouse::shot(&d.h, &deltas, &out.join("page.png"));
    let others = Kind::ALL.iter().copied().filter(|k| !matches!(k, Kind::PulsesJoined | Kind::PulseUnexpected));
    d.h.state_mut().panel.checks.hidden.extend(others);
    d.h.state_mut().show_checks();
    d.h.run_steps(8);
    let _ = crate::canvas::mouse::shot(&d.h, &deltas, &out.join("checks.png"));
    for (kind, name) in [(Kind::PulsesJoined, "help-joined.png"), (Kind::PulseUnexpected, "help-wrong-input.png")] {
        d.h.state_mut().open_help_on(kind);
        d.h.run_steps(8);
        let _ = crate::canvas::mouse::shot(&d.h, &deltas, &out.join(name));
    }
}

fn missing(d: &mut Drawn) -> Vec<String> {
    d.rows(Kind::PulseMissing)
}

fn at_standard(d: &mut Drawn) -> Vec<String> {
    d.rows(Kind::PulseAtStandardInput)
}

/// The first channel of the stop fed from `potential`, not from S11, and back to S12.
fn stop_fed_from(d: &mut Drawn, potential: &str) {
    relay(d, "K91", 100.0, &["S11", "S12"]);
    pulse(d, "-K91", "S11", "gives", "T1", "-K91");
    pulse(d, "-K91", "S12", "expects", "T1", "-K91");
    d.place("pbnc", "S91", [60.0, 170.0]);
    d.place("terminal_block", "X91", [60.0, 190.0]);
    d.live(&[[60.0, 190.0], [60.0, 175.0]], potential);
    d.wire(&[[60.0, 165.0], [60.0, 150.0], [120.0, 150.0], [120.0, 200.0]]);
}

/// An input that expects a pulse, fed from the plain 24 V through the stop.
#[test]
fn an_input_that_expects_a_pulse_and_is_fed_from_the_supply_is_a_row() {
    let deltas = crate::canvas::mouse::Deltas::default();
    let mut d = Drawn::pictured("pulses-plain", deltas.clone());
    stop_fed_from(&mut d, "24V");
    let rows = missing(&mut d);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].starts_with("-K91:S12 expects T1 of -K91 and is fed from 24V with no test pulse, through -S91:"), "{rows:?}");
    assert_eq!(both(&mut d), none(), "no pulse is at the wrong place");
    let k91 = crate::pages::project_panel::doc(&mut d.h).components_tagged("-K91")[0];
    d.h.state_mut().show_list(ecad_app::shell::ListsView::Checks);
    d.h.run_steps(8);
    crate::pages::project_panel::take(&d.h, &deltas, "check-fed-with-none.png");
    // The relay's points, with a pulse picked at one.
    let m = crate::pages::project_panel::doc(&mut d.h);
    let rep = m.representations_of(ecad_model::Subject::Device(k91)).next().unwrap().0;
    d.h.state_mut().choose_workspace(ecad_app::shell::Workspace::Draw);
    d.h.state_mut().goto_symbols(&[rep]).unwrap();
    d.h.state_mut().open_inspector();
    crate::inspector::tabs::only(&mut d.h, ecad_app::shell::cards::Card::Symbol);
    d.h.state_mut().settings.inspector.folded.set_folded("texts", false, true);
    d.h.run_steps(6);
    crate::pages::project_panel::take(&d.h, &deltas, "relay-points.png");
    d.h.get_by_id("ecad.inspector.points.S12").click();
    d.h.run_steps(6);
    crate::pages::project_panel::take(&d.h, &deltas, "relay-points.png");
    d.h.get_by_id("ecad.inspector.points.S12.test_pulse").click();
    d.h.run_steps(6);
    crate::pages::project_panel::take(&d.h, &deltas, "relay-points-list.png");
    d.h.key_press(eframe::egui::Key::Escape);
    d.h.run_steps(3);
    // It expects nothing: nobody knows.
    d.run("testpulse", json!({"device": "-K91", "point": "S12"}));
    assert_eq!(missing(&mut d), Vec::<String>::new());
}

#[test]
fn an_input_wired_straight_to_the_supply_is_a_row() {
    let mut d = Drawn::new("pulses-straight");
    relay(&mut d, "K91", 100.0, &["S12"]);
    pulse(&mut d, "-K91", "S12", "expects", "T1", "-K91");
    d.place("terminal_block", "X91", [100.0, 150.0]);
    d.live(&[[100.0, 150.0], [100.0, 200.0]], "24V");
    assert_eq!(missing(&mut d), ["-K91:S12 expects T1 of -K91 and is fed from 24V with no test pulse"]);
}

/// Wired right there is no row, nor for a supply past the output that gives the pulse.
#[test]
fn an_input_fed_by_its_pulse_has_no_row() {
    let mut d = Drawn::new("pulses-fed-right");
    stop(&mut d);
    right(&mut d);
    // The output's own side has a way on to the supply, past the pulse it gives.
    d.place("no", "K95", [60.0, 170.0]);
    d.place("terminal_block", "X95", [60.0, 140.0]);
    d.live(&[[60.0, 140.0], [60.0, 165.0]], "24V");
    d.wire(&[[60.0, 175.0], [60.0, 190.0], [100.0, 190.0]]);
    assert_eq!((missing(&mut d), both(&mut d)), (Vec::new(), none()));
}

#[test]
fn an_input_that_goes_to_0_v_is_not_fed() {
    let mut d = Drawn::new("pulses-fed-0v");
    stop_fed_from(&mut d, "0V");
    assert_eq!(missing(&mut d), Vec::<String>::new());
}

#[test]
fn a_supply_left_out_of_the_checks_feeds_no_input() {
    let mut d = Drawn::new("pulses-fed-left-out");
    stop_fed_from(&mut d, "24V");
    assert_eq!(missing(&mut d).len(), 1);
    let mut table = d.run("wiresettings", json!({}))["potentials"].clone();
    for p in table.as_array_mut().unwrap().iter_mut().filter(|p| p["name"] == "24V") {
        p["checked"] = json!(false);
    }
    d.run("wiresettings", json!({"potentials": table}));
    assert_eq!(missing(&mut d), Vec::<String>::new());
}

/// Relay -K91 whose S21 gives T2, through a block of -S91 to the first channel of input slot -A91, which the demo's node
/// takes in and shows as -N11S05.
fn to_a_slot(d: &mut Drawn) {
    relay(d, "K91", 60.0, &["S21"]);
    pulse(d, "-K91", "S21", "gives", "T2", "-K91");
    d.place("plcdi", "A91", [60.0, 60.0]);
    d.run("plcchannels", json!({"slot": "-A91", "rest": true, "at": [40.0, 150.0]}));
    d.place("pbnc", "S91", [60.0, 180.0]);
    d.wire(&[[60.0, 200.0], [60.0, 185.0]]);
    d.wire(&[[60.0, 175.0], [60.0, 165.0], [40.0, 165.0], [40.0, 155.0]]);
}

/// The slot is not where the pulse comes from: what is stated of its channel is read by the pulse that comes to it.
#[test]
fn a_pulse_at_an_input_stated_to_be_a_standard_one_is_a_row() {
    let deltas = crate::canvas::mouse::Deltas::default();
    let mut d = Drawn::pictured("pulses-standard", deltas.clone());
    to_a_slot(&mut d);
    assert_eq!(at_standard(&mut d), Vec::<String>::new(), "nobody says what the input is");
    let safety = |d: &mut Drawn, v: &str| d.run("plcchannel", json!({"slot": "-A91", "channel": 0, "safety": v}));
    safety(&mut d, "standard");
    let rows = at_standard(&mut d);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert!(rows[0].starts_with("-N11S05:1 is a standard input and gets T2 from -K91:S21, through -S91:"), "{rows:?}");
    d.h.state_mut().show_list(ecad_app::shell::ListsView::Checks);
    d.h.run_steps(8);
    crate::pages::project_panel::take(&d.h, &deltas, "check-standard-input.png");
    safety(&mut d, "safety");
    assert_eq!(at_standard(&mut d), Vec::<String>::new());
    safety(&mut d, "standard");
    d.run("testpulse", json!({"device": "-A91", "channel": 0, "use": "expects", "name": "T2", "from": "-K91"}));
    assert_eq!((at_standard(&mut d), missing(&mut d)), (Vec::new(), Vec::new()), "it expects it");
}

/// What is said of a slot follows again the pulses that come to that slot, and no other.
#[test]
fn a_change_of_a_slot_follows_only_the_pulses_that_come_to_it() {
    let mut d = Drawn::new("pulses-slot-counts");
    to_a_slot(&mut d);
    d.place("plcdi", "A92", [260.0, 60.0]);
    let followed = |d: &mut Drawn| {
        let t = d.h.state_mut();
        let p = t.project().unwrap().clone();
        p.configure(&mut t.cad.session, |p| p.checks().pulses_followed()).unwrap()
    };
    let before = followed(&mut d);
    d.run("plcchannel", json!({"slot": "-A92", "channel": 0, "safety": "standard"}));
    assert_eq!(followed(&mut d), before, "no pulse comes to it");
    d.run("plcchannel", json!({"slot": "-A91", "channel": 0, "safety": "standard"}));
    assert_eq!(followed(&mut d), before + 1, "the one of -K91");
}

#[test]
fn each_of_the_two_is_turned_off_and_ignored_by_itself() {
    let mut d = Drawn::new("pulses-two-off");
    stop_fed_from(&mut d, "24V");
    d.place("plcdi", "A91", [260.0, 60.0]);
    d.run("plcchannels", json!({"slot": "-A91", "rest": true, "at": [200.0, 150.0]}));
    d.run("plcchannel", json!({"slot": "-A91", "channel": 0, "safety": "standard"}));
    d.wire(&[[100.0, 200.0], [100.0, 185.0], [200.0, 185.0], [200.0, 155.0]]);
    for kind in [Kind::PulseMissing, Kind::PulseAtStandardInput] {
        let listed = |d: &mut Drawn| {
            let v = d.run("checks", json!({"kinds": [kind.name()]}));
            (v["checks"].as_array().cloned().unwrap_or_default(), v["ignored"].as_array().map_or(0, Vec::len))
        };
        let (open, _) = listed(&mut d);
        assert_eq!(open.len(), 1, "{open:?}");
        d.run("ignorecheck", json!({"finding": open[0]["finding"], "reason": "As agreed"}));
        assert_eq!((listed(&mut d).0.len(), listed(&mut d).1), (0, 1));
        d.run("checkrule", json!({"check": kind.name(), "on": "no"}));
        assert_eq!((listed(&mut d).0.len(), listed(&mut d).1), (0, 0));
    }
}
