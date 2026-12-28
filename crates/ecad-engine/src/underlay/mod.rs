//! The folder and the file that take a panel to a 3D program ([`exchange_folder`], [`export`]'s `panelexport`), and a DXF as a
//! page's background ([`commands`], drawn by [`draw`] from the read copies of [`cache`]).
//!
//! # Semantics
//! - `panelexport` writes one enclosure as a panel exchange file
//!   ([`ecad_electrical::panel::exchange`]), to a file a person names or, without one, as data in its reply
//!   (an agent's form). It records nothing.
//! - `underlay`, `modifyunderlay` and `deleteunderlay` place, change and take away a background drawing; `underlayinfo`
//!   says what it is and records nothing. It has nothing to do with the 3D program.
//! - The app exports to one folder per computer ([`exchange_folder`]); the commands only see its paths.
//!
//! This module excludes the exchange file's content and fingerprint (ecad-electrical's `panel::exchange`), the panel as it
//! comes back from 3D ([`crate::from_3d`]) and the background's rules (`panel::underlay`).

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
    Typed::of::<commands::Modifyunderlay>(),
    Typed::of::<commands::Deleteunderlay>(),
    Typed::of::<commands::Underlayinfo>(),
];

/// The commands this module adds.
pub(crate) fn specs() -> Vec<CommandSpec> {
    use crate::commands::input::typed;
    vec![
        CommandSpec::new(export::Panelexport::ID, "Export for 3D", typed::<export::Panelexport>).noundo(),
        CommandSpec::new(commands::Place::ID, "Place background drawing", typed::<commands::Place>),
        CommandSpec::new(commands::Modifyunderlay::ID, "Change background drawing", typed::<commands::Modifyunderlay>),
        CommandSpec::new(commands::Deleteunderlay::ID, "Delete background drawing", typed::<commands::Deleteunderlay>),
        CommandSpec::new(commands::Underlayinfo::ID, "Background drawing info", typed::<commands::Underlayinfo>).noundo(),
    ]
}
