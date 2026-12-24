//! Importing a device list or an I/O list a person has as a spreadsheet.
//!
//! - `file`: the bytes of a `.csv` or `.xlsx` as rows of text cells, bounded.
//! - [`columns`]: which column is which field.
//! - `devices`: a device list's rows as devices.
//! - [`commands`]: `importlist`, whose `dry_run` is the preview.
//!
//! Excludes: tags onto the channels that exist, one way (`plcimport`, [`crate::plc::exchange`]).

pub mod columns;
pub mod commands;
pub(crate) mod devices;
pub(crate) mod file;
pub(crate) mod io;
