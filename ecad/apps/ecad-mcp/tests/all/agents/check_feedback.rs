//! An agent is told what it left wrong (docs/agents/mcp.md, "What the agent is told"): on the demo, a terminal
//! given a tag of its own makes a strip of one terminal, and the `place` reply names that new Checks warning in
//! `new_checks`; a second terminal with the same tag is that strip's next position, and its reply names nothing.

use ecad_mcp::{EcadMcp, Options, demo};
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
    let mut mcp = EcadMcp::in_memory("demo", 0xDE31, Options { write: true, agent: None }).unwrap();
    demo::run(&mut mcp, demo::COMMANDS).unwrap_or_else(|e| panic!("{e}"));
    execute(&mut mcp, "newpage", json!({"title": "Spare terminals"}));
    let r = execute(&mut mcp, "place", json!({"symbol": "terminal_block", "at": [300, 100], "tag": "X9"}));
    let left = new_checks(&r);
    assert!(left.iter().any(|l| l.starts_with("Warning") && l.contains("-X09 has one terminal")), "{r}");
    let r = execute(&mut mcp, "place", json!({"symbol": "terminal_block", "at": [305, 100], "tag": "X9"}));
    assert!(!new_checks(&r).iter().any(|l| l.contains("-X09")), "the same tag adds the strip's next position: {r}");
    let rows = execute(&mut mcp, "checks", json!({"kinds": ["strip-one-position"]}));
    assert!(!rows.to_string().contains("-X09"), "{rows}");
}
