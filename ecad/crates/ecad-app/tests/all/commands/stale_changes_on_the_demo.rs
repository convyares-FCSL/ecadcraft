//! Guard: no command plans two changes to one object from the document as it was before the call. The ledger refuses
//! such an edit ("… differs from the recorded value"): within one session nothing changes the document between a
//! command's plan and its commit, so that refusal always means the planner built a later change from a stale view (a
//! wire teed onto two split leads, a card's body after its cells). This runs every ECAD command's JSON form with its
//! defaults on the demo, then the forms that change several objects in one call, and names each command refused so.

use crate::canvas::mouse::{doc, harness_with, ok};
use crate::checks::ui::demo_file;
use serde_json::{Value, json};

type H = egui_kittest::Harness<'static, ecad_app::shell::app::App>;

/// Commands left out: they write or read files, or open, close or switch the project or its branches.
const SKIP: &[&str] = &[
    "exportdxf",
    "plcexport",
    "panelexport",
    "printbook",
    "plcimport",
    "titleblockimport",
    "twofiles",
    "underlay",
    "reloadunderlay",
    "merge",
    "undomerge",
    "branch",
    "switchbranch",
    "renamebranch",
    "archivebranch",
    "reopenbranch",
    "release",
    "prerelease",
    "restore",
    "recoverjournal",
    "discardjournal",
    "agentsession",
    "agentaccess",
];

/// The refusal a stale planned change gets.
fn stale(e: &str) -> bool {
    e.contains("differs from the recorded value")
}

/// Run `cmd`; a stale refusal is noted against it.
fn run(h: &mut H, found: &mut Vec<String>, cmd: &str, p: Value) -> Option<Value> {
    let r = h.state_mut().cad.run(cmd, p.clone());
    h.run_steps(2);
    match r {
        Ok(v) => Some(v),
        Err(e) if stale(&e.to_string()) => {
            found.push(format!("{cmd} {p}: {e}"));
            None
        }
        Err(_) => None,
    }
}

/// A new page with leads at x = 100, 120, 140 and 160, the first two joined by a wire teed onto both at `y`, the
/// last two likewise; a line across them runs at y = 150.
fn teed_leads(h: &mut H, y: i32) {
    ok(h, r#"newpage {"title":"Guard"}"#);
    let page = *doc(h).page_order().last().unwrap();
    h.state_mut().show_page(page).unwrap();
    h.run_steps(2);
    for x in [100, 120, 140, 160] {
        ok(h, &format!(r#"wire {{"points":[[{x},220],[{x},80]]}}"#));
    }
    ok(h, &format!(r#"wire {{"points":[[100,{y}],[120,{y}]]}}"#));
    ok(h, &format!(r#"wire {{"points":[[140,{y}],[160,{y}]]}}"#));
}

#[test]
fn no_command_plans_a_change_from_a_stale_view_of_the_document() {
    let tmp = tempfile::Builder::new().prefix("ecad-stale-guard-").tempdir().unwrap();
    let mut h = harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&demo_file(tmp.path())).unwrap();
    h.run_steps(3);
    let mut found = Vec::new();

    // The forms that change several objects in one call, across leads a wire tees onto (on either side of the line).
    let across = [
        ("terminalblocks", json!({"from": [90, 150], "to": [170, 150]})),
        ("plcchannels", json!({"type": "DI", "from": [90, 150], "to": [170, 150]})),
        ("connector", json!({"layout": "pins", "line": [[95, 150], [165, 150]]})),
        ("cableslash", json!({"from": [90, 150], "to": [170, 150]})),
    ];
    for (cmd, p) in &across {
        for y in [200, 110] {
            teed_leads(&mut h, y);
            run(&mut h, &mut found, cmd, p.clone());
        }
    }
    // A card made on wires by its cells, then its body.
    teed_leads(&mut h, 200);
    if let Some(r) = run(&mut h, &mut found, "plcchannels", json!({"type": "DI", "from": [90, 150], "to": [170, 150]})) {
        run(&mut h, &mut found, "place", json!({"symbol": "plcdi", "device": r["card"], "at": [250, 250]}));
    }
    // A strip's terminals across the leads, then jumper bars over them and a level no page draws.
    teed_leads(&mut h, 200);
    if let Some(r) = run(&mut h, &mut found, "terminalblocks", json!({"from": [90, 150], "to": [170, 150], "type": "x3", "level": "1"})) {
        for p in ["1-4", "2.1-2.3", "1-2, 2.1-2.2"] {
            run(&mut h, &mut found, "jumper", json!({"strip": r["strip"], "positions": p}));
        }
    }

    // Every ECAD command's JSON form with its defaults, on the demo as the forms above left it.
    let ids: Vec<String> = ecad_engine::commands::specs().iter().map(|s| s.id.to_string()).filter(|id| !SKIP.contains(&id.as_str())).collect();
    for id in &ids {
        run(&mut h, &mut found, id, json!({}));
    }
    assert!(found.is_empty(), "planned from a stale view of the document:\n{}", found.join("\n"));
}
