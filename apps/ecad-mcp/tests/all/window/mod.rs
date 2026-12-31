//! The agent bridge against the real window: the MCP server (`ecad_mcp::EcadMcp`) and the app's window
//! in one process.

pub(crate) mod agent_panel;
pub(crate) mod bridge;
pub(crate) mod common;
pub(crate) mod control;
mod folders;
pub(crate) mod ui;
