//! ecad-electrical: the electrical rules of an ECAD project, decided from the document alone.
//!
//! It reads [`ecad_model`]'s document and returns plain data
//! (positions in mm, texts, styles, model ids) or ops; `ecad-engine` turns that into drawing entities and runs it
//! inside commands. The crate is divided into ten parts, from words to commands, each using only those before it: its
//! README says what each is for, and what it may never know. One folder per feature area:
//!
//! - [`cables`]: the cable planning model, cable slash and cable layout.
//! - [`checks`]: the Checks list (open ends, loose wires, single-point nets, number and potential conflicts).
//! - [`circuits`]: wire and cable sizing (Ib ≤ In ≤ Iz, volt drop), each result a Checks row.
//! - [`commands`]: the generic command runner and the typed command input shared by every area.
//! - [`connectors`]: plug and socket pairs drawn as one mating device.
//! - [`continuations`]: continuation arrows and where their other ends are.
//! - [`defaults`]: the defaults registry, one entry per project default and its levels.
//! - [`devices`]: devices and tags, device kinds, ratings, the device list and placing.
//! - `dev` (the `test-counts` feature only): counters the engine's update-map tests read.
//! - [`error`]: the crate's error type and the refusals said in more than one place.
//! - [`fields`]: the grammars of text typed into a field, each refusing with a named error (a
//!   command's JSON parameters are read in [`commands::input`]).
//! - [`images`]: the images kept in the project, where they are used and placed.
//! - [`lists`]: importing a device list or an I/O list from a spreadsheet.
//! - [`locations`]: device locations and functions, location boxes and designations.
//! - [`merge`]: what a value typed in a merge conflict is stored as.
//! - [`numbering`]: renumbering, fixed and provisional tags.
//! - `phrases`: small pieces of a sentence, such as a text cut to a length and a list of names.
//! - [`pages`]: page types, folders, frames, generated pages and the cover.
//! - [`plc`]: PLC nodes, slots and channels, and the PLC lists and sheets.
//! - [`properties`]: the ECAD section of the Properties palette and the edits its rows write.
//! - [`references`]: device and cable references.
//! - [`releases`]: revisions, issue, release and the pre-release check.
//! - [`reports`]: the report models: BOM, wire report and cable report.
//! - [`single_line`]: single-line diagrams, drawn on the project's own devices and cables.
//! - [`styles`]: the wire, page, cable and rating table catalogues, and what spans every catalogue.
//! - [`symbols`]: the starter symbols, the symbol builder and symbol offers.
//! - [`template`]: what a project made from another one, or from a sample, holds of it.
//! - [`terminal_strips`]: terminal strips, terminal blocks, jumper bars, accessories and cable cores.
//! - [`title_blocks`]: what a title block's fields show, what an op changes of the frames, and the checks.
//! - [`views`]: the one update pipeline for every derived view.
//! - [`wires`]: wires on the page: conductor labels, routes, joins and continuation texts.
//!
//! It contains **no** drawing engine (no canvas, no entities or handles), **no** UI, **no** OS access
//! (no files, clock, environment or process: callers pass the time in) and **no** font lookup: text is measured
//! through [`ecad_model::look::Look`], which the caller supplies.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

pub use crate::error::{CmdError, ErrorKind, FolderExists, TagTaken, msg};

pub mod cables;
pub mod checks;
pub mod circuits;
pub mod commands;
pub mod connectors;
pub mod continuations;
pub mod defaults;
#[cfg(feature = "test-counts")]
pub mod dev;
pub mod devices;
pub(crate) mod error;
pub mod fields;
pub mod hover;
pub mod images;
pub mod language;
pub mod libraries;
pub mod lists;
pub mod locations;
pub mod merge;
pub mod numbering;
pub mod pages;
pub mod panel;
pub(crate) mod phrases;
pub mod plc;
pub mod properties;
pub mod references;
pub mod releases;
pub mod reports;
pub mod required_fields;
pub mod single_line;
pub mod styles;
pub mod symbols;
pub mod template;
pub mod terminal_strips;
pub mod title_blocks;
pub mod user_fields;
pub mod views;
pub mod wires;
