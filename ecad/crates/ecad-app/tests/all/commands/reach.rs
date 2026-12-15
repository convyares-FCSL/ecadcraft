//! Reach: every window action, in the action table and on the ribbon, is one an agent can do too, says why
//! only the window does it, or is a listed gap.

use ecad_app::commands::actions::{self, ACTIONS};
use ecad_app::commands::reach::{self, GAPS, Reach, WINDOW_ONLY};
use ecad_app::commands::ribbon;

/// Whether agents are offered command `c`.
fn offered(c: &str) -> bool {
    ecad_engine::agent::policy::offered(c).is_some()
}

/// Why a reach fails, or `None` when an agent is offered its command, the window says why it alone does it,
/// or it is a listed gap.
fn fault(r: Reach) -> Option<String> {
    match r {
        Reach::Command("") => Some("names no command and is not in WINDOW_ONLY or GAPS".into()),
        Reach::Command(c) => (!offered(c)).then(|| format!("`{c}` is not offered to agents")),
        Reach::Window(why) | Reach::Gap(why) => why.trim().is_empty().then(|| "listed with no reason".into()),
    }
}

/// Every action and every ribbon button reaches a command an agent may run, or is listed with its reason. A new
/// action whose command agents cannot run fails here until it names one, or WINDOW_ONLY or GAPS says why.
#[test]
fn every_window_action_reaches_an_agent_command_or_says_why_not() {
    ecad_engine::install();
    let mut faults: Vec<String> = Vec::new();
    for a in ACTIONS {
        if let Some(f) = fault(reach::of_action(a)) {
            faults.push(format!("action {}: {f}", a.id));
        }
    }
    for b in ribbon::all().flat_map(|g| g.buttons) {
        for r in reach::of_run(b.run) {
            if let Some(f) = fault(r) {
                faults.push(format!("ribbon {}: {f}", b.label));
            }
        }
    }
    faults.sort();
    faults.dedup();
    assert!(faults.is_empty(), "{} unreached:\n{}", faults.len(), faults.join("\n"));
}

/// A WINDOW_ONLY or GAPS row names an action whose command agents still cannot run: once a command reaches
/// it, the row is stale and fails.
#[test]
fn listed_actions_are_still_out_of_reach() {
    ecad_engine::install();
    for (id, _) in WINDOW_ONLY.iter().chain(GAPS) {
        let a = actions::find(id).unwrap_or_else(|| panic!("`{id}` is listed but is no action"));
        assert!(!offered(a.command), "`{id}` is listed but agents run `{}`: drop its row", a.command);
    }
}
