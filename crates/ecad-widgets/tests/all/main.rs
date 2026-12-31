//! `ecad-widgets` tests (one test executable). Headless: no renderer, no wgpu.

// Lanes in flight add their modules in `lanes/`, not to the list below (see `lanes/mod.rs`).
mod common;
mod control;
mod fonts_embedded;
mod i18n;
mod icons;
mod primitives;
mod style;
mod table;
mod table_chips;
mod table_columns;
mod table_not_applicable;
mod table_row_menu;
mod tokens;
mod wheel;
