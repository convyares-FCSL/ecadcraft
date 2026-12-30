# ecad-simulation

Layer: Core

## Purpose
Trying the circuit of an ECAD project before anyone builds it: which devices move, what is live and what goes wrong when a button
is pressed, a wire is cut or a supply is lost. It finds faults in a circuit's logic and in its drawing, and is no exact picture of
the electricity. It reads a `Document` and returns plain data; it changes nothing in the project.

## Contents
- `src/lib.rs`: the crate doc, with what is left out.
- `src/read.rs`, `src/read/`: a drawing read into a circuit: its points, wires, devices and potentials, and what is not known of it.
- `src/model.rs`: the circuit: devices with their kinds and ways. `src/kinds.rs`: what the symbol of a device says, and its name.
- `src/solve.rs`, `src/solve/`: the volts and amps of a circuit at one moment.
- `src/run.rs`, `src/run/`: the circuit over time: what is pressed, what moves, trips and faults, what is noticed, and why.
- `src/script.rs`, `src/script/`: tests of a circuit, their JSON and how they run. `src/setup.rs`, `src/setup/`: what a person gives that
  the drawing does not say.
- `src/page.rs`, `src/page/`: what stands where on a page, and what a click there can do.
- `src/names.rs`, `src/held.rs`, `src/said.rs`, `src/printed.rs`: what a thing is called, how a test keeps it, and sentences in words.
- `src/signals.rs`, `src/record.rs`, `src/gaps.rs`: analogue values, what things did over time, and devices nothing is known of.
- `src/command.rs`: the `simulate` command.

## Must not depend on
Core rules: no canvas, no UI, no OS access (no files, clock, environment or process: the caller hands over each step of time). It
uses only `ecad-model` and `ecad-electrical`, and `ecad-electrical` never uses it. What a built-in symbol is it asks
`ecad_electrical::symbols::built_in`, never the symbol catalogue.

## Key types
`read::read` (a document into a `model::Circuit`), `run::Run` (a circuit being tried), `script::Script` (a test),
`setup::Setup` (what a person gives), `record::Record` (what was watched) and `command::Simulate` (the command).

## How to test
```bash
cargo test -p ecad-simulation
```
The integration tests are one executable, `tests/all/main.rs`: circuits built by hand (`tests/all/engine/`), the reading of
drawings (`tests/all/reader/`), and drawings tried. A trial in an open project is covered by `ecad-engine`'s tests, and `simulate`
as an agent runs it by `ecad-mcp`'s.
