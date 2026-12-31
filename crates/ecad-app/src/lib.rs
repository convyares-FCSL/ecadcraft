//! ecad-app: the ECAD user interface around the page.
//!
//! Screens, panels, lists, editors and UI state. It turns what a person does into commands and shows their
//! results; everything about a project goes through `ecad-engine`. No rules, no disk, no OS access and no
//! parsing of domain values: the program that opens the window and supplies the OS is `ecad-desktop`. One
//! folder per screen area:
//!
//! - [`shell`]: the frame and the [`shell::app::App`] struct: top bar, panels, status bar, tool strip, keys,
//!   layout, file dialogs, the close flow, and what the program supplies ([`shell::host`]).
//! - [`commands`]: the action table, what the app runs, and the tools.
//! - [`canvas`]: the page canvas: the sheet, its surround and grid, and the marks over the drawing.
//! - [`inspector`]: the right panel.
//! - [`pages`]: the Project panel's page list and page previews.
//! - [`workspace`]: the workspaces and their tabs.
//! - [`devices`], [`cables`], [`wires`], [`terminal_strips`], [`plc`], [`references`]: the lists and editors
//!   of each electrical area.
//! - [`checks`], [`reports`], [`publish`]: the Checks list, the reports, and printing and export.
//! - [`simulation`]: the circuit working on the pages.
//! - [`plc_link`]: a person's own PLC program, connected for [`plc`] and [`simulation`].
//! - [`title_blocks`], [`library`]: the title-block editor and the symbol library.
//! - [`history`]: the History tab, merge and the Release dialog.
//! - [`settings`]: project and app settings.
//! - [`languages`]: the interface languages a person can choose; [`text`]: the messages, by id, in the
//!   language shown (`locales/*.json`).
//! - [`agent`]: live agent access (off by default), its top-bar icon and popup, and the Agent panel.
//! - [`developer`]: the Developer section and the read-only debugger.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

pub mod agent;
pub mod cables;
pub mod canvas;
pub mod checks;
pub mod commands;
pub mod developer;
pub mod devices;
mod error;
pub mod history;
pub mod inspector;
pub mod languages;
pub mod library;
pub mod lists;
pub mod pages;
pub mod panels;
pub mod plc;
pub mod plc_link;
pub mod power;
pub mod publish;
pub(crate) mod references;
pub mod reports;
pub mod settings;
pub mod shell;
pub mod simulation;
pub mod sketch;
pub mod terminal_strips;
pub mod text;
pub mod title_blocks;
pub mod wires;
pub mod workspace;

pub use crate::error::AppError;
