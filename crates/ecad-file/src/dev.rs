//! Test hooks of `ecad-file`: files of an older version, and the upgrades to go with them.
//!
//! No file of an older version exists while `21` is the first one, so tests make both up: [`older::as_older`] writes a project as an earlier
//! version would have, and [`older::know`] has the files of one folder opened as if the program had the upgrades for it. Only with the
//! `fault-injection` feature, which no program is built with.
//!
//! This module is the only place in the crate where that feature is read (`cargo xtask layers` enforces it).

use std::path::Path;

use crate::update::Upgrades;

#[cfg(feature = "fault-injection")]
pub mod older;

/// The upgrades for the project file at `path`: those of the program, or a test's own.
pub(crate) fn upgrades_for(path: &Path) -> Upgrades {
    #[cfg(feature = "fault-injection")]
    if let Some(own) = older::of(path) {
        return own;
    }
    let _ = path;
    Upgrades::SHIPPED
}
