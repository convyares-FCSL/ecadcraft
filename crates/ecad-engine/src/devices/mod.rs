//! Devices.

pub mod commands;
pub mod draw;
pub(crate) mod interact;
pub(crate) mod link_interact;
pub(crate) mod network_page;
pub(crate) mod point_interact;

pub use interact::{CONTACTS, GIVE_TAG, NO_SYMBOL, ONE_SYMBOL, PART, WITH_CONTACTS};
