//! The link to a 3D program: the panel exchange file written out ([`export`]'s `panelexport`).
//!
//! # Semantics
//! - `panelexport` writes one enclosure as a panel exchange file
//!   ([`ecad_electrical::panel::exchange`]), to a file a person names or, without one, as data in its reply
//!   (an agent's form). It records nothing.
//!
//! This module excludes the exchange file's content and fingerprint (ecad-electrical's
//! `panel::exchange`).

pub mod export;

use cadcraft_engine::CommandSpec;
use ecad_electrical::commands::request::Request;

use crate::commands::input::Typed;

/// The commands of this module with a typed input.
pub(crate) const TYPED: &[Typed] = &[Typed::of::<export::Panelexport>()];

/// The commands this module adds.
pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![CommandSpec::new(export::Panelexport::ID, "Export for 3D", crate::commands::input::typed::<export::Panelexport>).noundo()]
}
