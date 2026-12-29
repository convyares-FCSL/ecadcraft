# ecad-mcp

Layer: Programs

## Purpose
ECAD for agents over the Model Context Protocol (craft-libs' `craft-mcp-server`), with the ECAD
commands installed and one ECAD project open, behind a write gate and with agent authorship. It is
read-only by default; with `--write`, an agent's edits go through `execute`, so they are the same
checked transactions a person gets, recorded as `Author::Agent(<client name>)`.

## Contents
- `src/lib.rs`: `EcadMcp` (the server: the protocol, with the ECAD gate, tools and resources behind it), `Options`,
  and the caps (`MAX_REQUEST_BYTES`, `MAX_BATCH`).
- `bridge`: the bridged mode that sends calls to a running ECAD window (`--connect PORT`), over `craft-control`.
- `args`, `launch`: command-line options, and starting the window (`--launch`).
- `print_file`: `printbook` with a `path`: the PDF in a file of the write folder ([the gate](../../docs/agents/mcp.md#the-gate)).
- `script`: a list of commands from a file or stdin, run without a client (`--script`, [scripts](../../docs/agents/scripts.md)).
- `demo`, `src/bin/ecad-demo.rs`: builds the demo project from [`examples/`](../../examples/README.md) (`cargo xtask demo`).

The gate itself is `ecad_engine::agent`, shared with the desktop app's live bridge: `drawing` (the drawing tools'
definitions and reads), `channel` (the window's listening end and its token file), `policy` (what is read-only,
what is never offered), `gate` (one `execute` call, its transaction cap `MAX_TRANSACTIONS_PER_CALL` and the agent
as author, and dry runs), `tools` (`ecad_connection`, `ecad_project`, `ecad_history`, `ecad_inspect`, `describe_command`, `save`) and `agent_name`.

## Must not depend on
Programs rule: `ecad-engine`, and `ecad-canvas` without its view; no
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
