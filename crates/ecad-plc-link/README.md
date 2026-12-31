# ecad-plc-link

Layer: Core

## Purpose
Talking to a PLC by the names of its variables, so that a circuit being tried can play the machine for a real program: it writes the
inputs of the program and reads its outputs. It says what a way to a PLC must offer, and works one beside the caller. Nothing is
written to a PLC that a person did not approve, and a PLC can't be started, stopped or loaded through it. At its end a session can
write 0 to all it wrote, and it measures how fast the program of the PLC goes.

## What it is not
- **Not a way to any PLC.** It says what one must offer (`plc::PlcDriver`). The real ones are `twincat-ads`, joined on in `ecad-desktop`, and
  `ecad-opcua`.
- **Not the match of channel and variable.** Which input of the drawing is which name in the program is the engine's (`simulation/plc/`).
- **Not the simulation.** It carries values and does not know what they stand for.
- **Not a safety function.** It asks for a person's yes and writes no more than was planned. What the machine does with that is not in its hands.

## How it works together
**A circuit is tried with a real PLC.**

1. A person says yes to one address. Only that makes an `Approved`, and nothing can be written without one.
2. `Plan::new` holds the names to write and to read, and how often.
3. `Session::start` begins a thread of its own. It connects, looks the names up, then goes round every 100 ms: it writes the values given and reads
   all the others.
4. The simulation gives its values with `give` and takes what was read last with `latest`. Neither waits for the PLC, so a slow network never holds up
   the window.
5. If the connection is lost the thread waits, connects and starts over by itself, unless the trouble is one only a person can put right
   (`Trouble::needs_a_person`).
6. At the end one last round can write 0 to all that was written, and `Ending` says whether it did.

**Only looking** is `watch::Watch`: it gets a `PlcReader`, which has no way to write, so nobody has to say yes.

## Contents
- `src/lib.rs`: the crate doc, with what is left out and an example.
- `src/access.rs`: how an OPC UA server is connected to: the protection, the login, and the certificate it shows.
- `src/address.rs`: where a PLC is, and a person's yes to it.
- `src/value.rs`: the types that can be used and their values.
- `src/plc.rs`: what a way to a PLC must offer, and what can go wrong on it.
- `src/plan.rs`: the names to write and to read, how often, and which of them the PLC has.
- `src/session.rs`: the thread that writes, reads and starts over.
- `src/watch.rs`: the thread that only looks whether the program runs, and which names it has.
- `src/pace.rs`: how fast the program of a PLC goes, by its own count of cycles.
- `src/time.rs`: the time a session goes by, from the caller.
- `src/fake.rs`: a PLC in memory and a time that a test moves.

## Must not depend on
Core rules: no canvas, no UI, no OS access (no files, network, clock or environment: the caller gives the time and the way to the
PLC). It uses no other crate of ours, and knows nothing of a project, its drawing or the simulation.

## Key types
`plc::PlcDriver` and `plc::PlcConnection` (a way to a PLC), `plc::PlcReader` (a connection that can only read, for which nobody has to approve the PLC), `plc::Trouble` (what went wrong), `address::Approved` (the only address
that is connected to), `plan::Plan` (what is written and read), `session::Session` (a PLC being worked), `watch::Watch` (a PLC that is only looked at), `session::Ending` (how it ended, for whoever outlives it), `value::Value`.

## How to test
```bash
cargo test -p ecad-plc-link
```
The integration tests are one executable, `tests/all/main.rs`. They use `fake::FakePlc`; no PLC is needed and nothing waits.
