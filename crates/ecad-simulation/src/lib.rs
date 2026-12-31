//! ecad-simulation: trying a circuit before anyone builds it: which devices move, what is live and what goes wrong when a button is
//! pressed, a wire is cut or a supply is lost.
//!
//! # Semantics
//! - **What it is for:** finding faults in a circuit's logic and in its drawing. It is no exact picture of the electricity:
//!   a load is a resistance, times are round figures, and wave forms, starting currents and leakage to earth are left out.
//! - A drawing is read once into a [`model::Circuit`]: numbered points, the wires between them (each can be cut) and the
//!   devices, each with its [`model::Kind`] and its [`model::Way`]s. Nothing is guessed: what the drawing does not say is
//!   a [`model::Unknown`], and a device with no kind lets nothing through.
//! - Trying it changes nothing in the project. Switch positions, cut wires and faults are never stored with it.
//! - The rules know no clock: the caller hands them each step of time.
//! - Beside the drawing a person can give a [`setup::Setup`], build tests of it ([`script`]) and watch things over time
//!   ([`record::Record`]).
//!
//! What things are electrically it asks [`ecad_electrical`], which knows nothing of it. It contains **no** drawing engine, **no** UI and
//! **no** OS access (no files, clock, environment or process).
//!
//! Excluded: how it looks on the page, and the program that runs in a PLC.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

pub mod command;
mod gaps;
pub mod give;
pub mod held;
pub(crate) mod kinds;
pub mod model;
pub mod names;
pub mod page;
pub mod printed;
pub mod pulses;
pub mod read;
pub mod record;
pub mod run;
pub mod said;
pub mod script;
pub mod setup;
pub mod signals;
pub mod solve;
