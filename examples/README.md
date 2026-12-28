# Examples

**What it is.** Projects kept as the commands that draw them. The main one is the demo: a small motor control panel with made-up tags.

**What it is not.** Not a finished `.ecadproj` file: the project is built from the list, so it always has the current format. Not
a template for real work, and never real or customer material. The sample projects Home offers are files of their own, in `samples/`
([how to add one](../docs/developer/build.md#profiles)).

## What is in it

- `demo/commands.jsonl`: one command per line. Its first lines, and [`demo.rs`](../apps/ecad-mcp/src/demo.rs), say how a line is written.
- `script/small-page.txt`: a small page as a [script](../docs/agents/scripts.md) for `ecad-mcp --script`.

## What it may depend on

Only commands an agent can run through `ecad-mcp`.

## Test or change it

`cargo xtask demo` builds the project and says where it put it. Tests of `ecad-mcp` and `ecad-app` build it too, so run both
after a change. When the pages look different, retake the pictures with `cargo xtask readme-shots` and
`cargo xtask guide-pictures`.
