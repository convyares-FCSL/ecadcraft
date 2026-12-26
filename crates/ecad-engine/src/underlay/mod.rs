//! The link to a 3D program: the panel exchange file written out ([`export`]'s `panelexport`) and the drawing
//! that comes back placed as an underlay ([`commands`], drawn by [`draw`] from the read copies of [`cache`]).
//!
//! # Semantics
//! - `panelexport` writes one enclosure as a panel exchange file
//!   ([`ecad_electrical::panel::exchange`]), to a file a person names or, without one, as data in its reply
//!   (an agent's form). It records nothing.
//! - `underlay`, `reloadunderlay`, `modifyunderlay` and `deleteunderlay` place, read again, change and delete a
//!   drawing from 3D; `underlayinfo` says its status and records nothing.
//! - The app exports to and places from one folder per computer ([`exchange_folder`]); the commands only see its paths.
//!
//! This module excludes the exchange file's content and fingerprint (ecad-electrical's
//! `panel::exchange`), the drawing map file (`panel::drawing_map`) and the underlay's rules (`panel::underlay`).

pub mod cache;
pub mod commands;
pub mod draw;
pub mod exchange_folder;
pub mod export;

use ecad_canvas::CommandSpec;
use ecad_electrical::commands::request::Request;

use crate::commands::input::Typed;

/// The commands of this module with a typed input.
pub(crate) const TYPED: &[Typed] = &[
    Typed::of::<export::Panelexport>(),
    Typed::of::<commands::Place>(),
    Typed::of::<commands::Reloadunderlay>(),
    Typed::of::<commands::Modifyunderlay>(),
    Typed::of::<commands::Deleteunderlay>(),
    Typed::of::<commands::Underlayinfo>(),
];

/// The commands this module adds.
pub(crate) fn specs() -> Vec<CommandSpec> {
    use crate::commands::input::typed;
    vec![
        CommandSpec::new(export::Panelexport::ID, "Export for 3D", typed::<export::Panelexport>).noundo(),
        CommandSpec::new(commands::Place::ID, "Place drawing from 3D", typed::<commands::Place>),
        CommandSpec::new(commands::Reloadunderlay::ID, "Reload drawing from 3D", typed::<commands::Reloadunderlay>),
        CommandSpec::new(commands::Modifyunderlay::ID, "Change drawing from 3D", typed::<commands::Modifyunderlay>),
        CommandSpec::new(commands::Deleteunderlay::ID, "Delete drawing from 3D", typed::<commands::Deleteunderlay>),
        CommandSpec::new(commands::Underlayinfo::ID, "Drawing from 3D status", typed::<commands::Underlayinfo>).noundo(),
    ]
}
