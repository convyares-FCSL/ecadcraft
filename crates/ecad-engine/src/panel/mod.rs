//! The engine half of the panel layout ([`ecad_electrical::panel`]): its page drawn from the records on
//! the locked layer [`ecad_electrical::panel::LAYER`], with the pictures from 3D it shows ([`views`]), and its click-based
//! forms (`interact`).

mod clear;
mod depth;
pub mod draw;
mod holes;
pub(crate) mod interact;
pub mod views;

pub use interact::{GLAND, HELD};
