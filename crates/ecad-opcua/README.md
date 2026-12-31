# ecad-opcua

Layer: System

## Purpose
The way to the OPC UA server of a PLC, for a session of `ecad-plc-link`: Siemens, CODESYS, Beckhoff and others have such a server. It connects, lists the
variables, reads and writes them, and tells whether the server runs. It is over the library [async-opcua](https://github.com/FreeOpcUa/async-opcua),
used unmodified.

**It is not in the usual program.** `ecad-desktop` takes it with its feature `opcua` alone, which is off by default: two security fixes of the library are made
and not released yet (roadmap, SIM-14). A program without the feature has nothing of this crate, of the library or of `tokio` in it.

**The library is held to one version,** `=0.20.1`, and all of its crates with it in `Cargo.lock`. `cargo xtask layers` says so when one moves. To take
another, read its changelog and run this crate's tests.

**What it can do to a PLC.** Read, and write values into variables by name. It has no call that starts, stops or loads one.

**What is safe, and what is not.** A password goes over a signed and encrypted connection only. A server is trusted by a person, by its certificate. A
connection that is not protected can be read and changed by anybody on the way, and nobody knows who answers.

## What it is not
- **Not the session.** How often values go to and fro, and what happens when a connection is lost, is `ecad-plc-link`'s. A connection here ends once,
  and does not come back by itself.
- **Not who decides.** A person's yes, and which server is trusted, come from the caller.
- **Not where the certificate is kept.** The caller keeps it (`Keeper`); in the program that is `ecad-desktop`.

## How it works together
**A session connects and reads.**

1. `ecad-desktop` makes an `OpcUaDriver` with its `Keeper` and hands it to the session.
2. The driver looks at the certificate the server shows. If no person trusts it yet, it stops and tells them what it says.
3. The library works with `async` code and the rest of ECADCraft does not, so each connection has one thread for it (`own_thread.rs`). A call hands
   its work over and waits, for a limited time: 5 s to connect, 2 s for a request. A panic in the library becomes `Trouble::GoneAway`.
4. `names.rs` finds each variable by its path in the server's tree. Reading and writing then go by what it found.
5. `pulse.rs` says whether the program runs, by a variable that keeps changing: after 3 s without a change it stands still.

## Contents
- `src/lib.rs`: the crate doc.
- `src/connection.rs`: the driver and a connection: connecting, the state, reading and writing.
- `src/names.rs`: the variables of a server, by their paths, with their types.
- `src/pulse.rs`: whether the program runs, by a variable that it keeps changing.
- `src/identity.rs`: ECADCraft's own certificate, and what a person is told of that of a server.
- `src/own_thread.rs`: the thread the library runs on, with the time limits, and what becomes of a panic.
- `src/trouble.rs`: what the numbers of a server mean.

## Must not depend on
Any crate of ours but `ecad-plc-link`, whose driver it is, or a UI toolkit. Only `ecad-desktop` uses it. It is the one crate that may use `tokio` and
`async-opcua`. `cargo xtask layers` checks all of it.

## Key types
`OpcUaDriver` (the way), `Keeper` (who keeps the certificates: the caller), `Identity` (ECADCraft's own).

## How to test
```bash
cargo test -p ecad-opcua
```
The tests run the library's own server on 127.0.0.1, on a free port. No PLC and no network is needed. A real PLC has not been tried.
