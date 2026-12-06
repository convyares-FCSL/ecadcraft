//! `agentsession` through `execute`: the person's controls of the agent session are never an
//! agent's. Every form, its read included, is refused in its own words with writes on or off,
//! records nothing, and `list_commands` does not list it.

use ecad_engine::agent::policy;
use serde_json::json;

use crate::common::writer;
use crate::mcp_contracts::reader;

const SEED: u64 = 0x0E_CAD0_0258;

#[test]
fn agentsession_is_refused_to_an_agent_in_every_form_and_records_nothing() {
    let forms = [
        json!({}),
        json!({"do": "pause"}),
        json!({"do": "resume"}),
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
