# Documents for agents

**What it is.** How an agent, or any program, works with ECADCraft: which tools there are, how to connect and what it may do.

**What it is not.** Not the rules for agents that change this repository's code: those are in
[`AGENTS.md`](../../AGENTS.md). Not the guide for the person who turns agent access on: that is
[Agent access](../user/agent-access.md).

## What is in it

- [`mcp.md`](mcp.md): the agent server `ecad-mcp`, its tools, and what is refused.
- [`control-protocol.md`](control-protocol.md): the channel between the agent server and the open app.
- [`scripts.md`](scripts.md): `ecad-mcp --script`, a list of commands run from a file or stdin, its answers and exit codes.
- [`libraries.md`](libraries.md): `ecad-mcp --check-library`, `--build-library` and `--write-library`: what is wrong in a library and what to write, one file made of its folder, and the file as text again.
- [`commands.md`](commands.md): how to ask the running program for its commands and their parameters.

## What it may depend on

Only documents, no code. These pages describe `apps/ecad-mcp` and the `agent` module of `crates/ecad-engine`.

## Test or change it

Change the page in the same commit as the behaviour it describes. The contract tests in `apps/ecad-mcp/tests/all/` hold the
server to what it promises.
