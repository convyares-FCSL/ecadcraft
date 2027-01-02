//! Every integration test of this crate in one test executable: each former
//! `tests/<name>.rs` is the module `<name>`, so its tests are named `<name>::<test>` and
//! `cargo test -p ecad-engine <name>` still runs one file's tests. One executable links the
//! dependencies once instead of once per file.

mod background;
mod cables;
mod canvas_commands;
mod circuits;
mod commands;
mod common;
mod connectors;
mod continuations;
mod defaults;
mod dev;
mod devices;
mod export;
mod from_3d;
mod history;
mod images;
mod interact;
mod libraries;
mod lists;
mod locations;
mod numbering;
mod pages;
mod panel;
mod plc;
mod pointer;
mod project;
mod properties;
mod references;
mod releases;
mod reports;
mod simulation;
mod single_line;
mod styles;
mod symbols;
mod terminal_strips;
mod title_blocks;
mod translate;
mod underlay;
mod views;
mod wires;
