# Examples

**What it is.** Projects kept as the commands that draw them. The demo project: a small motor control panel with made-up tags, kept as the list of commands that draws it.

**What it is not.** Not a finished `.ecadproj` file: the project is built from the list, so it always has the current format. Not
a template for real work, and never real or customer material.

## What is in it

- `demo/commands.jsonl`: one command per line. Its first lines, and `apps/ecad-mcp/src/demo.rs`, say how a line is written.
- `script/small-page.txt`: a small page as a [script](../docs/agents/scripts.md) for `ecad-mcp --script`.

## What it may depend on

Only commands an agent can run through `ecad-mcp`.

## Test or change it

`cargo xtask demo` builds the project and says where it put it. Tests of `ecad-mcp` and `ecad-app` build it too, so run both
after a change. When the pages look different, retake the pictures with `cargo xtask readme-shots` and
`cargo xtask guide-pictures`.
