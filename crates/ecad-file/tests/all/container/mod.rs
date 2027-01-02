//! The file as a container: writing, crash and recovery, format versions, strict `meta`.

mod blocks;
mod crash;
mod damaged_pages;
pub(crate) mod files;
mod format_version;
mod names;
mod older;
mod recovery;
mod salvage;
mod strict_meta;
