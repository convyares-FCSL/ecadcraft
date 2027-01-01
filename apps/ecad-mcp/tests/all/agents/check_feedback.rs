//! An agent is told what it left wrong (docs/agents/mcp.md, "What the agent is told"): on the demo, a terminal
//! given a tag of its own makes a strip of one terminal, and the `place` reply names that new Checks warning in
//! `new_checks`; a second terminal with the same tag is that strip's next position, and its reply names nothing.

use ecad_mcp::{EcadMcp, Options};
use serde_json::{Value, json};

fn execute(mcp: &mut EcadMcp, command: &str, params: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
        "params": {"name": "execute", "arguments": {"command": command, "params": params}}});
    let r: Value = serde_json::from_str(&mcp.handle_line(&line.to_string()).unwrap()).unwrap();
    assert_ne!(r["result"]["isError"], json!(true), "{command}: {r}");
    serde_json::from_str(r["result"]["content"][0]["text"].as_str().unwrap()).unwrap()
}

fn new_checks(reply: &Value) -> Vec<String> {
    reply["new_checks"].as_array().map_or_else(Vec::new, |a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
}

#[test]
fn a_reply_names_the_checks_warning_it_leaves_and_a_second_terminal_joins_the_strip() {
    let (_folder, mut mcp) = crate::common::on_the_demo();
    warmed(&mut mcp);
    execute(&mut mcp, "newpage", json!({"title": "Spare terminals"}));
    let r = execute(&mut mcp, "place", json!({"symbol": "terminal_block", "at": [300, 100], "tag": "X9"}));
    let left = new_checks(&r);
    assert!(left.iter().any(|l| l.starts_with("Warning") && l.contains("-X09 has one terminal")), "{r}");
    let r = execute(&mut mcp, "place", json!({"symbol": "terminal_block", "at": [305, 100], "tag": "X9"}));
    assert!(!new_checks(&r).iter().any(|l| l.contains("-X09")), "the same tag adds the strip's next position: {r}");
    let rows = execute(&mut mcp, "checks", json!({"kinds": ["strip-one-position"]}));
    assert!(!rows.to_string().contains("-X09"), "{rows}");
}

fn counts<R>(mcp: &mut EcadMcp, read: impl FnOnce(&mut ecad_engine::Project) -> R) -> R {
    mcp.with_session(|s, p| p.configure(s, read).unwrap()).unwrap()
}

/// A session whose Checks list is built: the first replies of any other say that it is not there yet.
fn in_memory(name: &str, seed: u64, options: Options) -> EcadMcp {
    let mut mcp = EcadMcp::in_memory(name, seed, options).unwrap();
    warmed(&mut mcp);
    mcp
}

/// Wait until the Checks list is built, so that a reply can name what it leaves.
fn warmed(mcp: &mut EcadMcp) {
    assert!(counts(mcp, |p| p.warm.wait(std::time::Duration::from_secs(60)) && p.pump_checks()));
}

/// A line that ends nowhere, which Checks lists.
fn loose_wire(mcp: &mut EcadMcp, y: f64) -> Value {
    execute(mcp, "wire", json!({"points": [[40, y], [90, y]]}))
}

fn is_loose(l: &str) -> bool {
    l.contains("Loose wire")
}

/// The first command does not wait for the Checks list: its reply says that the checks are still being worked out, and what it
/// changed is on the list once that is there.
#[test]
fn a_command_before_the_list_is_built_says_so_and_waits_for_nothing() {
    let mut mcp = EcadMcp::in_memory("p", 0xDE34, Options { write: false, ..Options::default() }).unwrap();
    // Opened without writes, nothing was started: the first command that changes something finds no list.
    assert!(counts(&mut mcp, |p| p.kept_checks().is_none() && p.warm.running() == 0));
    let mut mcp = EcadMcp::in_memory("p", 0xDE35, Options { write: true, ..Options::default() }).unwrap();
    let r = loose_wire(&mut mcp, 100.0);
    let named = new_checks(&r).iter().any(|l| is_loose(l));
    assert!(named || r["checks_pending"].is_string(), "{r}");
    let rows = execute(&mut mcp, "checks", json!({}));
    assert!(rows.to_string().contains("Loose wire"), "{rows}");
}

/// A command's reply is worked out from the check rows the command changed. Going through every row of the project for
/// it made each command on a large project take seconds.
#[test]
fn what_a_reply_goes_through_does_not_grow_with_the_project() {
    let compared = |pages: usize| {
        let mut mcp = in_memory("p", 0xDE32, Options { write: true, ..Options::default() });
        for n in 0..pages {
            execute(&mut mcp, "newpage", json!({"title": format!("Page {n}")}));
            // Each is named, though the last one on the page before reads the same.
            assert!(new_checks(&loose_wire(&mut mcp, 100.0)).iter().any(|l| is_loose(l)));
        }
        let mut steps = Vec::new();
        loose_wire(&mut mcp, 150.0);
        steps.push(counts(&mut mcp, |p| p.counts.checks_compared));
        execute(&mut mcp, "u", json!({}));
        steps.push(counts(&mut mcp, |p| p.counts.checks_compared));
        let refused = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
            "params": {"name": "execute", "arguments": {"command": "wire", "params": {"points": []}}}});
        mcp.handle_line(&refused.to_string()).unwrap();
        steps.push(counts(&mut mcp, |p| p.counts.checks_compared));
        (steps, counts(&mut mcp, |p| p.checks().len()))
    };
    let ((few, _), (many, rows)) = (compared(2), compared(12));
    assert_eq!(few, many, "the wire, its undo and the refusal");
    assert!(many[0] > 0 && many[0] < rows, "{many:?} of {rows} rows");
    assert_eq!(many[2], 0, "a refused command changes no row");
}

/// Rows can come and go without their subject being touched: a check turned on again, and the whole list built again.
#[test]
fn a_check_turned_on_again_is_named_and_a_list_built_again_names_only_what_is_new() {
    let mut mcp = in_memory("p", 0xDE33, Options { write: true, ..Options::default() });
    loose_wire(&mut mcp, 100.0);
    let off = execute(&mut mcp, "checkrule", json!({"check": "loose-wire", "on": "no"}));
    assert!(new_checks(&off).is_empty(), "{off}");
    assert!(!new_checks(&loose_wire(&mut mcp, 120.0)).iter().any(|l| is_loose(l)), "the check is off");
    let on = execute(&mut mcp, "checkrule", json!({"check": "loose-wire", "on": "yes"}));
    assert!(new_checks(&on).iter().any(|l| is_loose(l)), "{on}");
    let built = counts(&mut mcp, |p| p.kept_checks().map(|c| c.len()));
    let again = execute(&mut mcp, "wiresettings", json!({"scheme": "page", "digits": 3}));
    assert_eq!(counts(&mut mcp, |p| p.kept_checks().map(|c| c.len())), built, "{again}");
    assert!(new_checks(&again).is_empty(), "{again}");
}
