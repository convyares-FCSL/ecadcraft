//! Every integration test of this crate in one test executable, filed by feature: a feature's
//! folder holds its contract tests (`plc::nodes_contracts`), so `cargo test -p ecad-mcp plc` runs one
//! feature's tests. `mcp_contracts` (the server's own tools, with the helpers the others share) and
//! `generic_commands_contracts` (every generic command's row) cover the whole server. One executable
//! links the dependencies once instead of once per file.

mod accessories;
mod agents;
mod aids;
mod cables;
mod common;
mod connectors;
mod continuations;
mod devices;
mod history;
mod library;
mod locations;
mod pages;
mod panel;
mod plc;
mod power;
mod printing;
mod ratings;
mod references;
mod reports;
mod simulation;
mod styles;
mod terminal_strips;
mod title_blocks;
mod window;
mod wires;

mod generic_commands_contracts;
mod mcp_contracts;
