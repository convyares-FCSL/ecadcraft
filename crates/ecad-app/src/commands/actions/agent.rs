//! The Agent panel, and the commands that are for agents.

use super::*;

/// The Agent panel, found by Ctrl+Space.
pub(crate) const ACTIONS: &[Action] =
    &[group_app("agent.panel", "", App::AgentPanel, "Agent panel", Icon::Agent, None, &["agent", "ai", "assistant"], ok)];

/// Its commands that no action shows, each with the reason.
pub(crate) const PROGRAMMATIC_ONLY: &[(&str, &str)] = &[
    // What an agent reads first and how it wires two points without drawing; a person draws with Wire.
    ("project", "None: agents and commands read the project at a glance"),
    ("connectpoints", "None: agents and commands wire two connection points; a person draws with Wire"),
    ("agentaccess", "Settings ▸ Agent access"),
    ("agentsession", "the Agent panel"),
    ("ecadinspect", "developer tools"),
];
