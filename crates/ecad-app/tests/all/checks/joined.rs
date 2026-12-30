//! Two potentials joined on a terminal strip (docs/user/checks/nets.md, "Net joins two potentials"), drawn on a new
//! page of the demo: a short circuit is one error at the bar, the bridge or the terminal; a join that may be meant is a
//! warning; two terminals of one potential, an unnamed net and two 0V are quiet.

use ecad_electrical::checks::{Kind, Object};
use serde_json::{Value, json};

use super::miswired::Drawn;
use crate::pages::project_panel::doc;

/// What the new page's rows of each kind that speaks of potentials say. The demo itself has none on its strips.
#[derive(Debug, PartialEq)]
struct Said {
    errors: Vec<String>,
    warnings: Vec<String>,
    notes: usize,
}

fn said(d: &mut Drawn) -> Said {
    let to_check = Kind::ALL.into_iter().find(|k| k.name() == "potentials-to-check");
    Said {
        errors: d.rows(Kind::JoinsPotentials),
        warnings: to_check.map(|k| d.rows(k)).unwrap_or_default(),
        notes: d.rows(Kind::MixedPotentials).len(),
    }
}

/// Every row of the Checks list, whatever its kind.
fn all(d: &mut Drawn) -> Vec<String> {
    ecad_engine::checks::all(&doc(&mut d.h), 0.01).iter().map(|c| c.which()).collect()
}

/// A line down the page at `x` between two lamps, carrying `potential` (none: unnamed).
fn line(d: &mut Drawn, x: f64, potential: Option<&str>) {
    d.place("lamp", &format!("H{x}1"), [x, 260.0]);
    d.place("lamp", &format!("H{x}2"), [x, 200.0]);
    let points = [[x, 255.0], [x, 205.0]];
    match potential {
        Some(p) => d.live(&points, p),
        None => d.wire(&points),
    };
}

/// A strip with a terminal on a line of each of `potentials`, 1, 2, …
pub(super) fn strip(d: &mut Drawn, potentials: &[Option<&str>]) -> Value {
    for (i, p) in potentials.iter().enumerate() {
        line(d, 100.0 + 30.0 * i as f64, *p);
    }
    let to = 100.0 + 30.0 * (potentials.len() - 1) as f64;
    d.run("terminalblocks", json!({"from": [95, 230], "to": [to + 5.0, 230]}))["strip"].clone()
}

/// Rows added to the project's potentials table.
fn potentials(d: &mut Drawn, more: Value) {
    let mut table: Vec<Value> =
        doc(&mut d.h).settings().wiring.potentials.iter().map(|p| json!({"name": p.name, "prefix": p.prefix, "kind": p.kind})).collect();
    table.extend(more.as_array().unwrap().iter().cloned());
    d.run("wiresettings", json!({"potentials": table}));
}

#[test]
fn a_bar_across_two_phases_is_one_error_at_the_bar() {
    let mut d = Drawn::new("joined-phases");
    let x = strip(&mut d, &[Some("L1"), None, Some("L3")]);
    let before = said(&mut d);
    d.run("jumperbar", json!({"strip": x, "positions": "1, 3"}));
    let after = said(&mut d);
    assert_eq!(after.errors.len(), before.errors.len() + 1, "{after:?}");
    assert_eq!((after.warnings.len(), after.notes), (before.warnings.len(), before.notes), "{after:?}");
    let tag = ecad_electrical::devices::tags::tag_words(&doc(&mut d.h), serde_json::from_value(x).unwrap());
    let of_strip: Vec<String> = all(&mut d).into_iter().filter(|r| r.contains(&tag)).collect();
    assert_eq!(of_strip.len(), 1, "one row for the bar: {of_strip:?}");
    let row = after.errors.iter().find(|r| !before.errors.contains(r)).unwrap();
    for word in [tag.as_str(), "1 (L1)", "3 (L3)", "jumper bar"] {
        assert!(row.contains(word), "{word} in {row}");
    }
    // Go to: the terminal on its page.
    let m = doc(&mut d.h);
    let c = ecad_engine::checks::all(&m, 0.01).into_iter().find(|c| c.which() == *row).unwrap();
    assert!(matches!(c.object, Object::ConnectionPoint(_)) && c.page.is_some() && c.at.is_some(), "{c:?}");
    d.run("u", json!({}));
    assert_eq!(said(&mut d), before, "the bar gone, the row goes");
}

/// Bars that meet are one conductor; two apart are two places to put right.
#[test]
fn bars_that_meet_are_one_row_and_two_bars_are_two() {
    let mut d = Drawn::new("joined-bars");
    let x = strip(&mut d, &[Some("L1"), None, Some("L3"), Some("L1"), Some("L3")]);
    let before = said(&mut d).errors.len();
    d.run("jumperbar", json!({"strip": x, "positions": "1-2"}));
    assert_eq!(said(&mut d).errors.len(), before, "a potential on an unnamed net");
    d.run("jumperbar", json!({"strip": x, "positions": "2-3"}));
    let rows = said(&mut d).errors;
    assert_eq!(rows.len(), before + 1, "{rows:?}");
    d.run("jumperbar", json!({"strip": x, "positions": "4-5"}));
    let rows = said(&mut d).errors;
    assert_eq!(rows.len(), before + 2, "{rows:?}");
}

#[test]
fn a_wire_bridge_and_a_link_between_levels_are_errors_too() {
    let mut d = Drawn::new("joined-bridge");
    let x = strip(&mut d, &[Some("L1"), Some("N")]);
    let before = said(&mut d);
    let m = doc(&mut d.h);
    let c: ecad_model::DeviceId = serde_json::from_value(x).unwrap();
    let at = |l: &str| m.connection_points_of(c).find(|(_, t)| t.label.as_deref() == Some(l)).unwrap().0.hex();
    d.run("bridge", json!({"from": at("1"), "to": at("2")}));
    let after = said(&mut d);
    assert_eq!((after.errors.len(), after.notes), (before.errors.len() + 1, before.notes), "{after:?}");
    assert!(after.errors.iter().any(|r| r.contains("wire bridge") && r.contains("1 (L1)") && r.contains("2 (N)")), "{after:?}");

    for (ty, joined) in [("x2", false), ("x2B", true)] {
        let mut d = Drawn::new("joined-levels");
        let before = said(&mut d);
        line(&mut d, 100.0, Some("L1"));
        line(&mut d, 130.0, Some("L3"));
        let x = d.run("terminalblocks", json!({"type": ty, "level": "1", "from": [95, 230], "to": [105, 230]}))["strip"].clone();
        d.run("terminalblocks", json!({"strip": x, "type": ty, "level": "2", "from": [125, 230], "to": [135, 230]}));
        if !joined {
            assert_eq!(said(&mut d), before, "two levels are two conductors");
            d.run("jumperbar", json!({"strip": x, "positions": "1.1-1.2"}));
        }
        let after = said(&mut d);
        assert_eq!((after.errors.len(), after.notes), (before.errors.len() + 1, before.notes), "{ty}: {after:?}");
        assert!(after.errors.iter().any(|r| r.contains("(L1)") && r.contains("(L3)")), "{ty}: {after:?}");
    }
}

#[test]
fn one_potential_or_two_returns_joined_are_no_fault() {
    let mut d = Drawn::new("joined-quiet");
    potentials(&mut d, json!([{"name": "0V-B", "prefix": "0VB-", "kind": "dc_0v"}]));
    let x = strip(&mut d, &[Some("24V"), Some("24V"), Some("0V"), Some("0V-B"), Some("PE")]);
    let before = said(&mut d);
    d.run("jumperbar", json!({"strip": x, "positions": "1-2"}));
    assert_eq!(said(&mut d), before, "one potential");
    // Two supplies' 0V, and an earthed one: a note, as they are often meant.
    d.run("jumperbar", json!({"strip": x, "positions": "3-4"}));
    let after = said(&mut d);
    assert_eq!((&after.errors, &after.warnings, after.notes), (&before.errors, &before.warnings, before.notes + 1));
    d.run("jumperbar", json!({"strip": x, "positions": "4-5"}));
    let after = said(&mut d);
    assert_eq!((&after.errors, &after.warnings, after.notes), (&before.errors, &before.warnings, before.notes + 1));
}

/// Two lines that the table or the circuit shows may be one supply: a warning.
#[test]
fn two_lines_that_may_be_one_supply_are_a_warning() {
    // Two DC supplies of one voltage; then of two.
    for (volts, errors, warnings) in [(24.0, 0, 1), (48.0, 1, 0)] {
        let mut d = Drawn::new("joined-dc");
        let dc = |v: f64| json!({"system": "dc", "nominal": v});
        potentials(
            &mut d,
            json!([{"name": "P1", "prefix": "P1-", "kind": "dc_plus", "supply": dc(24.0)}, {"name": "P2", "prefix": "P2-", "kind": "dc_plus", "supply": dc(volts)}]),
        );
        let x = strip(&mut d, &[Some("P1"), Some("P2")]);
        let before = said(&mut d);
        d.run("jumperbar", json!({"strip": x, "positions": "1-2"}));
        let after = said(&mut d);
        assert_eq!((after.errors.len() - before.errors.len(), after.warnings.len() - before.warnings.len()), (errors, warnings), "{after:?}");
        assert_eq!(after.notes, before.notes);
    }
}

/// What joins two DC lines makes no difference to what is said: a bar, a wire or an arrow's name.
#[test]
fn two_dc_lines_are_judged_alike_however_they_are_joined() {
    for (volts, want) in [(24.0, (0, 1)), (48.0, (1, 0)), (-24.0, (1, 0))] {
        for by in ["bar", "wire", "arrow"] {
            let mut d = Drawn::new(&format!("joined-{by}"));
            let dc = |v: f64| json!({"system": "dc", "nominal": v});
            potentials(
                &mut d,
                json!([{"name": "P1", "prefix": "P1-", "kind": "dc_plus", "supply": dc(24.0)}, {"name": "P2", "prefix": "P2-", "kind": "dc_plus", "supply": dc(volts)}]),
            );
            let x = strip(&mut d, &[Some("P1"), Some("P2")]);
            let before = said(&mut d);
            match by {
                "bar" => drop(d.run("jumperbar", json!({"strip": x, "positions": "1-2"}))),
                "wire" => drop(d.wire(&[[100.0, 220.0], [130.0, 220.0]])),
                _ => {
                    d.run("place", json!({"symbol": "continuation", "at": [170.0, 220.0], "name": "P1"}));
                    d.wire(&[[130.0, 220.0], [170.0, 220.0]]);
                }
            }
            let after = said(&mut d);
            let more = (after.errors.len() - before.errors.len(), after.warnings.len() - before.warnings.len());
            assert_eq!((more, after.notes), (want, before.notes), "24 V and {volts} V by {by}: {after:?}");
        }
    }
}

/// Two outputs of one line, each behind a breaker of its own: joining them bypasses the breakers and shorts nothing. The
/// same bar with the breakers on two phases is a short circuit.
#[test]
fn two_branches_of_one_line_are_a_warning_and_of_two_phases_an_error() {
    let mut d = Drawn::new("joined-branches");
    potentials(&mut d, json!([{"name": "24V.1", "prefix": "241-", "kind": "dc_plus"}, {"name": "24V.2", "prefix": "242-", "kind": "dc_plus"}]));
    let x = strip(&mut d, &[Some("24V.1"), Some("24V.2")]);
    for (i, x) in [100.0, 130.0].into_iter().enumerate() {
        d.place("mcb1", &format!("Q8{i}"), [x + 10.0, 250.0]);
        d.live(&[[x + 10.0, 245.0], [x + 10.0, 240.0], [x, 240.0]], if i == 0 { "24V.1" } else { "24V.2" });
    }
    let bar = json!({"strip": x, "positions": "1-2"});
    let before = said(&mut d);
    d.run("jumperbar", bar.clone());
    assert_eq!(said(&mut d).errors.len(), before.errors.len() + 1, "nothing shows they are one supply");
    // The breakers' line sides joined, away from the bar: the row follows.
    d.live(&[[110.0, 260.0], [110.0, 275.0], [140.0, 275.0], [140.0, 260.0]], "24V");
    let after = said(&mut d);
    assert_eq!((after.errors.len(), after.warnings.len()), (before.errors.len(), before.warnings.len() + 1), "{after:?}");
    assert!(after.warnings.iter().any(|r| r.contains("1 (24V.1)") && r.contains("2 (24V.2)")), "{after:?}");
    d.run("u", json!({}));
    assert_eq!(said(&mut d).errors.len(), before.errors.len() + 1);
}

/// A reversing starter's motor side: each phase behind a contactor of its own, so the two never meet.
#[test]
fn phases_behind_contactors_of_their_own_are_a_warning() {
    for (tags, errors, warnings) in [(["K81", "K82"], 0, 1), (["K81", "K81"], 1, 0)] {
        let mut d = Drawn::new("joined-reversing");
        let x = strip(&mut d, &[Some("L1"), Some("L3")]);
        for (i, x) in [100.0, 130.0].into_iter().enumerate() {
            d.place("no", tags[i], [x + 10.0, 250.0]);
            d.live(&[[x + 10.0, 245.0], [x + 10.0, 240.0], [x, 240.0]], if i == 0 { "L1" } else { "L3" });
        }
        let before = said(&mut d);
        d.run("jumperbar", json!({"strip": x, "positions": "1-2"}));
        let after = said(&mut d);
        assert_eq!(
            (after.errors.len() - before.errors.len(), after.warnings.len() - before.warnings.len()),
            (errors, warnings),
            "{tags:?} {after:?}"
        );
    }
}

/// Lines a plain wire joins, with no strip: two phases are an error, two branches of one line a warning, as at a jumper bar.
#[test]
fn two_lines_joined_by_a_wire_alone_are_judged_as_at_a_bar() {
    for (one_feed, errors, warnings) in [(false, 1, 0), (true, 0, 1)] {
        let mut d = Drawn::new("joined-wire");
        for (x, i, p) in [(100.0, 1, "L1"), (150.0, 2, "L3")] {
            line(&mut d, x, Some(p));
            d.place("mcb1", &format!("Q8{i}"), [x + 10.0, 250.0]);
            d.live(&[[x + 10.0, 245.0], [x + 10.0, 240.0], [x, 240.0]], p);
        }
        if one_feed {
            d.live(&[[110.0, 260.0], [110.0, 275.0], [160.0, 275.0], [160.0, 260.0]], "L1");
        }
        let before = said(&mut d);
        d.wire(&[[100.0, 220.0], [150.0, 220.0]]);
        let after = said(&mut d);
        let more = (after.errors.len() - before.errors.len(), after.warnings.len() - before.warnings.len());
        assert_eq!((more, after.notes), ((errors, warnings), before.notes), "{after:?}");
        let rows = if one_feed { &after.warnings } else { &after.errors };
        assert!(rows.iter().any(|r| r.contains("L1, L3") && r.contains("wire")), "in the order a person reads: {rows:?}");
        d.run("u", json!({}));
        assert_eq!(said(&mut d), before, "the wire gone, the row goes");
    }
}

/// Two lines, each from a fuse bank of its own. The banks' minus on one 0V says nothing of where the lines come from: a short
/// circuit. Both banks fed from one line: a warning.
#[test]
fn lines_from_two_fuse_banks_are_one_supply_by_their_feeds_only() {
    let mut d = Drawn::new("joined-banks");
    potentials(&mut d, json!([{"name": "24V.1", "prefix": "241-", "kind": "dc_plus"}, {"name": "24V.2", "prefix": "242-", "kind": "dc_plus"}]));
    let x = strip(&mut d, &[Some("24V.1"), Some("24V.2")]);
    let page = doc(&mut d.h).page_order().last().copied().unwrap();
    let mut banks = Vec::new();
    for (tag, at, line, potential) in [("F81", 60.0, 100.0, "24V.1"), ("F82", 160.0, 130.0, "24V.2")] {
        d.place("fusebank4", tag, [at, 300.0]);
        let [plus, minus, way] = ["L+", "M", "1"].map(|l| crate::cables::worst_line::pin(&mut d.h, page, tag, l));
        d.live(&[way, [way[0], 240.0], [line, 240.0]], potential);
        banks.push((plus, minus));
    }
    let (a, b) = (banks[0], banks[1]);
    d.live(&[a.1, [a.1[0], 280.0], [b.1[0], 280.0], b.1], "0V");
    let before = said(&mut d);
    d.run("jumperbar", json!({"strip": x, "positions": "1-2"}));
    let after = said(&mut d);
    assert_eq!((after.errors.len(), after.warnings.len()), (before.errors.len() + 1, before.warnings.len()), "{after:?}");
    d.live(&[a.0, [a.0[0], 320.0], [b.0[0], 320.0], b.0], "24V");
    let after = said(&mut d);
    assert_eq!((after.errors.len(), after.warnings.len()), (before.errors.len(), before.warnings.len() + 1), "{after:?}");
}
