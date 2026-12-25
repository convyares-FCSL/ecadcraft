//! Every integration test of this crate in one test executable, one module per file in the
//! feature folder of what it checks, so its tests are named `<module path>::<test>` and
//! `cargo test -p ecad-bench <module>` runs one folder's or one file's tests. One executable links
//! the dependencies once instead of once per file.

mod generator;
mod growth;
mod options_and_report;
mod probes;
mod timings;
mod translate;
mod views;
