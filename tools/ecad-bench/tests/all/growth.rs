//! What an edit costs may grow in step with the project, never faster: the same edits on two generated projects, the
//! second four times the first, counting what is gone through ([`ecad_electrical::views::Work`]) and not the time. And an
//! edit does no report work at all.

use std::time::Duration;

use ecad_bench::generate::{Tier, Variant};
use ecad_engine::project::Project;
use ecad_mcp::{EcadMcp, Options};
use ecad_model::Subject;
use serde_json::{Value, json};

const TIMES: usize = 4;
const SMALL: Tier = Tier { name: "growth", pages: 2, devices: 20, wires: 60, cables: 4 };

fn larger(t: Tier) -> Tier {
    Tier { pages: t.pages * TIMES, devices: t.devices * TIMES, wires: t.wires * TIMES, cables: t.cables * TIMES, ..t }
}

struct Bench {
    server: EcadMcp,
    _folder: tempfile::TempDir,
}

impl Bench {
    /// A project of `tier` with a parts list and a contents page in it, a drawn page in front, its Checks list built.
    fn new(tier: Tier) -> Bench {
        // The checks of verify mode go through the whole project: not what is counted here.
        ecad_model::document::ledger::set_verify_every(10_000);
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("growth.ecadproj");
        ecad_bench::container::write(&ecad_bench::generate(tier, Variant::Lean).unwrap(), &path).unwrap();
        let (server, _) = EcadMcp::open(path.to_str().unwrap(), Options { write: true, agent: Some("bench".into()), ..Options::default() }).unwrap();
        let mut b = Bench { server, _folder: folder };
        let page = b.read(|p| p.ledger.document().page_order()[0]);
        b.call("newpage", json!({"report": "Parts list"}), true);
        b.call("newpage", json!({"generated": "contents"}), true);
        b.call("openpage", json!({"page": page.hex()}), true);
        b.read(|p| {
            p.pump_checks();
            assert!(p.warm.wait(Duration::from_secs(60)));
            assert!(p.pump_checks(), "the Checks list is built");
            p.catch_up();
            p.reports();
        });
        b
    }

    fn read<R>(&mut self, f: impl FnOnce(&mut Project) -> R) -> R {
        self.server.with_session(|s, p| p.configure(s, f).unwrap()).unwrap()
    }

    fn call(&mut self, command: &str, params: Value, works: bool) -> Value {
        let line = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "execute", "arguments": {"command": command, "params": params}}});
        let answer: Value = serde_json::from_str(&self.server.handle_line(&line.to_string()).unwrap()).unwrap();
        let failed = answer.get("error").is_some() || answer.pointer("/result/isError") == Some(&json!(true));
        assert_eq!(failed, !works, "{command}: {answer}");
        let said = answer.pointer("/result/content/0/text").and_then(Value::as_str);
        said.and_then(|t| serde_json::from_str(t).ok()).unwrap_or_default()
    }

    /// Everything counted so far.
    fn work(&mut self) -> u64 {
        self.read(|p| {
            let w = p.derived().work();
            w.checks + w.wires + w.rated + w.traced + w.walked + w.slots + w.fed + p.counts.projections
        })
    }

    /// The handles, on the page in front, of a device with wires on it and of a wire's line.
    fn drawn(&mut self) -> (String, String) {
        self.read(|p| {
            let (d, page) = (p.ledger.document(), p.active_page().unwrap());
            let handle = |item| p.pages[&page].map.item(item).unwrap().hex();
            let device = d
                .representations_on(page)
                .find(|(_, r)| matches!(r.subject, Subject::Device(c) if d.connection_points_of(c).any(|(t, _)| !d.ends_at(t).is_empty())))
                .map(|(_, r)| r.items[0])
                .unwrap();
            let line = d.representations_on(page).find(|(_, r)| matches!(r.subject, Subject::Route(_))).map(|(_, r)| r.items[0]).unwrap();
            (handle(device), handle(line))
        })
    }
}

/// Another smallest size on each potential a generated project has, larger than its wires.
fn minimums(b: &mut Bench) {
    let mut rows = b.call("wiresettings", json!({}), true)["potentials"].take();
    for row in rows.as_array_mut().unwrap() {
        row.as_object_mut().unwrap().retain(|_, v| !v.is_null());
        row["smallest_size"] = json!(6);
    }
    b.call("wiresettings", json!({"potentials": rows}), true);
    b.read(|p| p.catch_up());
}

/// What each edit went through, by name; `minimum`: with a minimum size on every potential.
fn edits(tier: Tier, minimum: bool) -> Vec<(&'static str, u64)> {
    let mut b = Bench::new(tier);
    if minimum {
        minimums(&mut b);
    }
    let (device, line) = b.drawn();
    // As many new devices as the project has: with it, this step is four times as large too.
    let list: String = std::iter::once("Tag,Description\n".into()).chain((0..tier.devices).map(|i| format!("G{},Pump\n", 5000 + i))).collect();
    let steps = [
        ("a wire drawn", "wire", json!({"points": [[600, 40], [600, 60]]}), true),
        ("a wire undone", "u", json!({}), true),
        ("a wire moved", "move", json!({"handles": [line], "delta": [0, 5]}), true),
        ("a wire moved back", "u", json!({}), true),
        ("a device moved", "move", json!({"handles": [device], "delta": [0, 5]}), true),
        ("a device moved back", "u", json!({}), true),
        ("a refused wire", "wire", json!({"points": []}), false),
        ("a list of devices brought in", "importlist", json!({"text": list}), true),
        ("the list taken back", "u", json!({}), true),
    ];
    let mut out = Vec::new();
    for (name, command, params, works) in steps {
        let before = b.work();
        b.call(command, params, works);
        out.push((name, b.work() - before));
    }
    out
}

#[test]
fn an_edit_goes_through_no_more_than_the_project_grew() {
    for minimum in [false, true] {
        no_faster_than_the_project(edits(SMALL, minimum), edits(larger(SMALL), minimum));
    }
}

fn no_faster_than_the_project(small: Vec<(&'static str, u64)>, large: Vec<(&'static str, u64)>) {
    println!("{small:?}\n{large:?}");
    for ((name, few), (_, many)) in small.into_iter().zip(large) {
        // A handful is allowed where the small project had nothing to go through.
        assert!(many <= few.max(5) * TIMES as u64, "{name}: {few} on the small project, {many} on one {TIMES} times larger");
        if name == "a refused wire" {
            assert_eq!((few, many), (0, 0), "a refused command changed nothing, so nothing is gone through for it");
        }
    }
}

/// With a minimum size on every potential, one wire more redraws its own page and looks for the minimum of as few nets
/// whatever the size of the project.
#[test]
fn a_wire_redraws_its_own_page_alone_with_a_minimum_size_set() {
    let drawn = |tier: Tier| {
        let mut b = Bench::new(tier);
        minimums(&mut b);
        for at in [[600, 40], [600, 60], [620, 40], [620, 60]] {
            b.call("place", json!({"symbol": "terminal_block", "at": at}), true);
        }
        let mut fed = Vec::new();
        for (command, params) in [
            ("wire", json!({"points": [[600, 40], [600, 60]], "potential": "24V"})),
            ("wire", json!({"points": [[620, 40], [620, 60]]})),
            ("u", json!({})),
            ("u", json!({})),
        ] {
            let (n, before) = b.read(|p| (p.change_count(), p.derived().work().fed));
            b.call(command, params, true);
            let (front, pages, now) = b.read(|p| (p.active_page().unwrap(), p.changes_since(n), p.derived().work().fed));
            assert_eq!(pages, Some([front].into()), "{command}: its own page alone");
            fed.push(now - before);
        }
        fed
    };
    let (few, many) = (drawn(SMALL), drawn(larger(SMALL)));
    assert_eq!(few, many);
    assert!(few.iter().all(|n| (1..=5).contains(n)), "{few:?}");
}

#[test]
fn an_edit_does_no_report_work() {
    let mut b = Bench::new(SMALL);
    let built = b.read(|p| p.last_reports().map(|o| o.rows.build_id));
    assert!(built.is_some());
    let (device, line) = b.drawn();
    for (command, params) in [
        ("wire", json!({"points": [[600, 40], [600, 60]]})),
        ("move", json!({"handles": [line], "delta": [0, 5]})),
        ("move", json!({"handles": [device], "delta": [0, 5]})),
        ("u", json!({})),
        ("redo", json!({})),
    ] {
        b.call(command, params, true);
        let (now, current) = b.read(|p| (p.last_reports().map(|o| o.rows.build_id), p.derived().reports_current()));
        assert_eq!(now, built, "{command} worked the reports out");
        assert!(!current, "{command}: they are behind, for whoever reads them next");
    }
    b.read(|p| {
        p.reports();
        assert!(p.derived().reports_current(), "reading brings them up to date");
    });
}

#[test]
fn a_wire_taken_off_a_rail_has_only_itself_read_again() {
    let cut = |wires| ecad_bench::measure::rail_cut(1, wires, false).unwrap().1;
    let (few, many) = (cut(50), cut(50 * TIMES));
    assert_eq!(few, many, "the other wires of the rail say what they said, however many they are");
}

#[test]
fn a_rail_is_not_gone_through_again_for_each_of_its_wires() {
    let walked = |wires| {
        let before = ecad_model::connectivity::wire_order::nets_walked();
        ecad_bench::measure::rail_cut(1, wires, false).unwrap();
        ecad_model::connectivity::wire_order::nets_walked() - before
    };
    let (few, many) = (walked(50), walked(50 * TIMES));
    assert!(few > 0 && many <= few * (TIMES as u64) * 2, "{TIMES} times the wires: {few} gone through, then {many}");
}

#[test]
fn what_protects_a_rail_is_looked_for_once_not_from_each_wire() {
    let cut = |wires| ecad_bench::measure::rail_cut(1, wires, true).unwrap().1;
    let (few, many) = (cut(50), cut(50 * TIMES));
    assert!(few.rated > 0, "the wires are rated");
    assert_eq!(few.traced, many.traced, "each look goes through every point of the rail");
}
