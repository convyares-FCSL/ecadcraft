//! Importing a device, I/O, cable or wire list a person has as a spreadsheet, and writing any list as one.
//!
//! - `file`: the bytes of a `.csv` or `.xlsx` as rows of text cells, bounded.
//! - [`columns`]: which column is which field.
//! - `devices`: a device list's rows as devices.
//! - `wiring`: a cable list's rows as cables, and a wire list's on the drawn wires.
//! - `wire_types`: a manufacturer's table of wire as the sizes of wire types.
//! - [`xlsx`]: lists as an Excel workbook.
//! - [`commands`]: `importlist`, whose `dry_run` is the preview.
//!
//! Excludes: tags onto the channels that exist, one way (`plcimport`, [`crate::plc::exchange`]).

pub mod columns;
pub mod commands;
pub(crate) mod devices;
pub(crate) mod file;
pub(crate) mod io;
pub(crate) mod sheet;
pub(crate) mod wire_types;
pub(crate) mod wiring;
pub mod xlsx;
