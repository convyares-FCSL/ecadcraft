# ecad-simulation

Layer: Core

## Purpose
Trying the circuit of an ECAD project before anyone builds it: which devices move, what is live and what goes wrong when a button
is pressed, a wire is cut or a supply is lost. It finds faults in a circuit's logic and in its drawing, and is no exact picture of
the electricity. It reads a `Document` and returns plain data.

## What it is not
- **Not a proof.** What the drawing does not say stays **unknown** and is shown so. Where a line could be fed in more than one way, one is taken and
  named (`supposed`), for a person to check.
- **Not the rules of the drawing.** Which points a wire joins, and what a built-in symbol is, it asks `ecad-electrical`.
- **Not the trial in the window.** Start, pause, the pace of time and what an edit does meanwhile are the engine's (`simulation/`); the tiles and the
  panel are `ecad-app`'s.
- **Not the program of a PLC.** It does not run PLC code. A real PLC can take part through `ecad-plc-link`, which this crate does not know: the engine
  stands between them.

## How it works together
**A button is pressed.**

1. **Read.** `read::read` goes through the document and makes a `model::Circuit`: points, what joins them, devices with their kinds and ways, and what
   feeds them. Beside it stands what is unfed, supposed or in doubt.
2. **Begin.** `run::Run::new` takes the circuit and how each thing stands at the start.
3. **Act.** `Run::act` presses the button. Volts and amps follow at once: `solve` works them out for the parts of the circuit that changed.
4. **Let time pass.** `Run::advance` goes on in steps of 5 ms at most. In each, coils that have their volts pull in, timers run out, and what carries
   too much trips. If anything moved, the volts are worked out again, and so on.
5. **Tell.** The run keeps what it noticed, with the reason. `page` says where on a page each thing stands and what a click there does.

The caller hands over the time, so the same presses at the same times always give the same result. **A test** (`script::Script`) is that written down:
what to do, when, and what must then be true.

A trial leaves nothing behind in the project. What a person gives because the drawing does not say it is stored only by a command: `givekind` keeps
what kind of thing a device is.

## Contents
- `src/lib.rs`: the crate doc, with what is left out.
- `src/read.rs`, `src/read/`: a drawing read into a circuit: its points, wires, devices and potentials, and what is not known of it.
- `src/model.rs`: the circuit: devices with their kinds and ways. `src/kinds.rs`: what the symbol of a device says, and its name.
- `src/solve.rs`, `src/solve/`: the volts and amps of a circuit at one moment.
- `src/run.rs`, `src/run/`: the circuit over time: what is pressed, what moves, trips and faults, what is noticed, and why.
- `src/script.rs`, `src/script/`: tests of a circuit, their JSON and how they run. `src/setup.rs`, `src/setup/`: what a person gives that
  the drawing does not say.
- `src/page.rs`, `src/page/`: what stands where on a page, and what a click there can do.
- `src/names.rs`, `src/held.rs`, `src/said.rs`, `src/printed.rs`: what a thing and a position of a selector are called, how a test keeps them, and sentences in words.
- `src/signals.rs`, `src/record.rs`, `src/gaps.rs`: analogue values, what things did over time, and devices nothing is known of.
- `src/command.rs`: the `simulate` command. `src/give.rs`: `givekind`, which stores a kind with a symbol, a device or a part.
- `src/pulses.rs`: the test pulses of a safety output, as the drawing gives them.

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
