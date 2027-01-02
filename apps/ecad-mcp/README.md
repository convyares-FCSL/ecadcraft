# ecad-mcp

Layer: Programs

## Purpose
ECAD for agents over the Model Context Protocol (craft-libs' `craft-mcp-server`), with the ECAD
commands installed and one ECAD project open, behind a write gate and with agent authorship. It is
read-only by default; with `--write`, an agent's edits go through `execute`, so they are the same
checked transactions a person gets, recorded as `Author::Agent(<client name>)`.

## What it is not
- **Not a second set of commands.** An agent runs the commands a person runs, from the same registry.
- **Not the gate itself.** What an agent may do is decided in `ecad_engine::agent`, for this program and for the window alike.
- **Not a server on the network.** It talks over its standard input and output, and to a window on this computer.

## How it works together
**An agent draws a wire.**

1. The client sends a call of the tool `execute` with the command `wire` and its parameters.
2. If the program was started with `--connect`, the call goes on to the window that is open, whose own gate answers. Without it the project is open
   here, with no window.
3. The gate (`ecad_engine::agent`) asks: is this only reading? If not, are writes on, is the command one that is offered, may this file be touched? A
   dry run goes as far as the answer and changes nothing.
4. The command runs as it does for a person, with the agent as its author. A call may make one step of the history. One that makes more is taken back.
5. The answer goes back, with the problems the edit made in the drawing.

**A script** (`--script`) is a list of such calls from a file, one after the other, with no client.

**Work on a library** opens no project and serves nobody: it checks (`--check-library`), makes one file of a source folder (`--build-library`) or
writes a file out as text (`--write-library`), prints what is wrong and ends.

## Contents
- `src/lib.rs`: `EcadMcp` (the server: the protocol, with the ECAD gate, tools and resources behind it), `Options`,
  and the caps (`MAX_REQUEST_BYTES`, `MAX_BATCH`).
- `bridge`: the bridged mode that sends calls to a running ECAD window (`--connect PORT`), over `craft-control`.
- `args`, `launch`: command-line options, and starting the window (`--launch`).
- `print_file`: `printbook` with a `path`: the PDF in a file of the write folder ([the gate](../../docs/agents/mcp.md#the-gate)).
- `script`: a list of commands from a file or stdin, run without a client (`--script`, [scripts](../../docs/agents/scripts.md)).
- `library`: libraries checked, built and written out from the command line ([how](../../docs/agents/libraries.md)). The rules and
  the file are `ecad-library`'s.
- `demo`, `src/bin/ecad-demo.rs`: builds the demo project from [`examples/`](../../examples/README.md) (`cargo xtask demo`).
- `src/bin/ecad-sample.rs`: builds a sample project from its list of commands with the same module
  (`cargo xtask sample <name>`, [how to add one](../../docs/developer/build.md#profiles)).

The gate itself is `ecad_engine::agent`, shared with the desktop app's live bridge: `drawing` (the drawing tools'
definitions and reads), `channel` (the window's listening end and its token file), `policy` (what is read-only,
what is never offered), `gate` (one `execute` call, its transaction cap `MAX_TRANSACTIONS_PER_CALL` and the agent
as author, and dry runs), `tools` (`ecad_connection`, `ecad_project`, `ecad_history`, `ecad_inspect`, `describe_command`, `save`) and `agent_name`.

## Must not depend on
Programs rule: `ecad-engine`, `ecad-canvas` without its view, and for checking a library the Core crates `ecad-library`, `ecad-iso` and `ecad-drawing-style`; no
Dev crate. Left out on purpose: several agents writing at once, proposals held outside the log,
library tools, and anything beyond loopback on this machine.

## Key types
`EcadMcp`, `Options`; from `ecad_engine::agent`: `policy::check`, `agent_name`.

## How to test
```bash
cargo test -p ecad-mcp
```
Tests are in `tests/all/`, one folder per feature; `mcp_contracts.rs` drives commands through `execute`.
Every generic command that may edit has a row in `generic_commands_contracts.rs` (refused with writes
off, one transaction by the agent with writes on); a new or changed session command gets a test of
its own. To set it up and try it, see [`docs/agents/mcp.md`](../../docs/agents/mcp.md).
