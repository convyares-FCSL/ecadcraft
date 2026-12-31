# twincat-ads

Layer: System

## Purpose
Reads and writes the variables of a TwinCAT PLC by their names, tells whether its program runs, and lists the names it has. It does this
through `TcAdsDll.dll`, the library that TwinCAT itself installs on Windows. It knows nothing of ECADCraft: which PLC may be written to, and
which names, is decided by whoever uses it.

**What it can do to a PLC.** Read its state, its list of variables and their values, and write values into variables by name. It can't start,
stop, reset or load a PLC: those calls are not declared here. A value is written only when its size is that of the variable in the PLC.

**What a person needs.**
- Windows, with TwinCAT 3 installed and its system service running.
- A PLC program that runs, with the licence it needs.
- For a PLC on another computer, a route to it, made in TwinCAT, and one from it back to this computer. The PLC knows this computer by its
  AMS NetId, which `TwinCat::local_net_id` tells.
- For a user-mode runtime on the same PC, its window left in sight. While the window is minimised, or hidden behind others, the program runs about ten times too slowly:
  a task of 10 ms was measured at 10 cycles a second, against 94 with the window in sight.

**When TwinCAT is not there.** Everything builds and runs. `TwinCat::find` gives `NotFound`, which says what is missing: another system than
Windows, no entry in the registry, or no library. When TwinCAT is installed and its router does not run, `TwinCat::find` succeeds, and both
`TwinCat::local_net_id` and `TwinCat::connect` give `Fault::NoRouter`.

## What it is not
- **Not the session.** How often values go to and fro, and starting over, is `ecad-plc-link`'s. The two do not know each other:
  `apps/ecad-desktop/src/twincat.rs` joins them.
- **Not who decides what is written.** See above: that is the caller's.
- **Not a TwinCAT.** It brings no router, no licence and no library of its own.

## How it works together
**A variable is written.**

1. `TwinCat::find` reads the registry for the folder TwinCAT is in, and loads its library from there.
2. `TwinCat::connect` opens a `Connection` to one program of one PLC, with a limit on how long an answer may take.
3. The first time a name is used the PLC is asked for its handle and its size, and the connection keeps both. A value of another size is refused here,
   before anything is sent.
4. The value is sent. Many names go together, up to 500 in a request, and each has its own answer.
5. Every call ends in `dll.rs`, on Windows. On another system `elsewhere.rs` stands in its place, and step 1 has already said that there is no
   TwinCAT.

## Why there is `unsafe` code
A TwinCAT on the same PC can't be reached by plain TCP, which safe Rust could do: its router refuses loopback connections. Its own library gets
through, and calling such a library is `unsafe` in Rust.

- **Where it is:** all of it is in `src/dll.rs`, each block with the reason why it is sound. What that module offers the rest of the crate is safe.
- **What keeps it there:** the lints in `Cargo.toml` deny `unsafe` in every other module, and an `unsafe` block without its reason. The guard
  `tools/xtask/src/unsafe_guards.rs`, part of `cargo xtask layers`, refuses `unsafe`, or lifting that lint, in every other file; its tests try
  a second file and a second module of this crate. Every other crate of the workspace forbids `unsafe`.

## What is loaded, and from where
One file: `Common64\TcAdsDll.dll` in the folder that TwinCAT's entry in the registry names (`HKLM\SOFTWARE\WOW6432Node\Beckhoff\TwinCAT3`,
`TwinCATDir`). It is loaded by its full path when `TwinCat::find` is called, not when the program starts. No search path, environment variable
or working folder is used.

Nothing of Beckhoff's is in this repository or shipped with the program: no library and no text of its headers. The functions are declared
from the public documentation, whose page is named beside each.

## Contents
- `src/lib.rs`: the crate doc, finding TwinCAT, the address of this computer, and connecting.
- `src/connection.rs`: a connection: the state, the list, reading and writing by name, and what can go wrong. Its tests are in
  `src/connection/tests.rs`.
- `src/variables.rs`: the list of names a PLC sends, taken apart into single variables.
- `src/installed.rs`: where TwinCAT is installed (Windows).
- `src/dll.rs`: the calls into the library (Windows).
- `src/elsewhere.rs`: in place of the library on other systems.

## Must not depend on
Any crate of ours, or a UI toolkit. Only `ecad-desktop` uses this one. `cargo xtask layers` checks both, tests included.

## Key types
`TwinCat` (the TwinCAT of this computer), `Connection` (one program of a PLC, owned by one thread), `AmsAddress`, `Variable`, `Kind` and
`Elementary` (what a PLC has), `State`, `Fault` and `NotFound` (what went wrong).

## How to test
```bash
cargo test -p twincat-ads
```
These tests need no TwinCAT and talk to no PLC: a PLC in memory answers the requests byte by byte, with broken answers too.

Two tests need the real thing and are ignored by default. One asks the router of this computer for its address:
```bash
cargo test -p twincat-ads -- --ignored
```
The other is a test of the desktop program, against a TwinCAT that runs the program described in `apps/ecad-desktop/tests/all/twincat.rs`. It
writes only to the PLC whose AMS NetId is in `ECAD_TEST_PLC`; without that it does nothing, says `NOT RUN` and proves nothing:
```bash
ECAD_TEST_PLC=<AMS NetId> cargo test -p ecad-desktop twincat -- --ignored --nocapture
```
