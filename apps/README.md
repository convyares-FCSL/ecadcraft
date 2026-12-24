# Programs

**What it is.** The programs a person or an agent starts. Each is a thin start: it reads its command line and hands over to
the libraries in [`crates/`](../crates/README.md).

**What it is not.** Not the place for features, panels or electrical rules: those are in the crates. A tool only developers
use goes in [`tools/`](../tools/README.md), and an add-on for another program in [`plugins/`](../plugins/README.md).

## What is in it

| Folder | Program |
| --- | --- |
| [`ecad-desktop/`](ecad-desktop/README.md) | The desktop app: command line, window and start-up |
| [`ecad-mcp/`](ecad-mcp/README.md) | The agent server: read a project, and change it when that is allowed, over MCP. Also builds the demo project |

## What it may depend on

Any crate in `crates/`, and each other. No crate may depend on a program. `cargo xtask layers` checks both.

## Test or change it

`cargo run --release -p ecad-desktop` starts the app. `cargo test -p ecad-desktop -p ecad-mcp` runs the tests.
