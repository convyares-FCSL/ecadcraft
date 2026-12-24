//! The engine half of the panel layout ([`ecad_electrical::panel`]): its page drawn from the records on
//! the locked layer [`ecad_electrical::panel::LAYER`], and its click-based forms (`interact`).

mod clear;
pub mod draw;
pub(crate) mod interact;
pub mod prototype;
