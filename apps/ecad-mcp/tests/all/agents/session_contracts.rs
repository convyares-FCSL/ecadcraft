//! `agentsession` through `execute`: the person's controls of the agent session are never an
//! agent's. Every form, its read included, is refused in its own words with writes on or off,
//! records nothing, and `list_commands` does not list it.

use ecad_engine::agent::control::TAKEN_BACK;
use ecad_engine::agent::policy;
use serde_json::json;

use crate::common::writer;
use crate::mcp_contracts::reader;

const SEED: u64 = 0x0E_CAD0_0258;

#[test]
fn agentsession_is_refused_to_an_agent_in_every_form_and_records_nothing() {
    let forms = [
        json!({}),
        json!({"do": "take_back"}),
        json!({"do": "go_on"}),
        json!({"do": "disconnect"}),
        json!({"do": "dismiss"}),
        json!({"do": "undo"}),
        json!({"do": "undo", "from": 1}),
    ];
    for mut c in [writer(SEED), reader()] {
        let before = c.log();
        for params in &forms {
            let said = c.refused("execute", json!({"command": "agentsession", "params": params}));
            assert!(said.contains(policy::AGENT_SESSION), "{params}: {said}");
        }
        assert_eq!(c.log(), before, "nothing recorded");
        let listed = c.ok("list_commands", json!({"filter": "agent"}));
        assert!(!listed.as_array().unwrap().iter().any(|i| i["id"] == "agentsession"), "{listed}");
    }
}

/// Without a window the agent goes by the same rule: its first change takes control, `hand_back` gives it up, and control
/// taken back refuses its next change with a kind that says stop.
#[test]
fn a_headless_agent_takes_control_with_its_first_change_and_hands_it_back() {
    let mut c = writer(SEED);
    let control = |c: &mut crate::common::Client| c.ok("ecad_connection", json!({}))["control"].clone();
    c.exec("project", json!({}));
    c.ok("execute", json!({"command": "newfolder", "params": {"name": "A"}, "dry_run": true}));
    assert_eq!(control(&mut c), json!("person"), "reads and dry runs take nothing");
    c.exec("newfolder", json!({"name": "A"}));
    assert_eq!(control(&mut c), json!("you"));
    assert_eq!(c.ok("hand_back", json!({})), json!({"control": "person"}));
    c.exec("newfolder", json!({"name": "B"}));
    c.s.with_session(|s, p| p.read(s, |p, _| p.caller.control.take_back()).unwrap()).unwrap();
    let before = c.log();
    let r = c.call("execute", json!({"command": "newfolder", "params": {"name": "C"}}));
    assert_eq!(r["structuredContent"], json!({"error": TAKEN_BACK, "kind": "read_only"}), "{r}");
    assert_eq!((control(&mut c), c.log()), (json!("taken_back"), before));
    let project = c.ok("ecad_project", json!({}));
    assert_eq!((&project["writes"], &project["control"]), (&json!(false), &json!("taken_back")));
}
