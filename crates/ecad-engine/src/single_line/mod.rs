//! Single-line pages: the command that puts a device's symbol down, and the tool that draws symbols, lines and busbars. The
//! rules are [`ecad_electrical::single_line`].

pub mod commands;
pub mod next;
pub(crate) mod tool;
