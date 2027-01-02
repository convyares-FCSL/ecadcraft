# Examples

**What it is.** Projects kept as the commands that draw them. The main one is the demo: a small motor control panel with a PLC,
and made-up tags, customer and numbers.

**What it is not.** Not a finished `.ecadproj` file: the project is built from the list, so it always has the current format. Not
a template for real work, and never real or customer material. The sample projects Home offers are in `samples/`, each a file with the list it is made from
([how to add one](../docs/developer/build.md#profiles)).

## What is in it

- `demo/commands.jsonl`: one command per line. Its first lines, and [`demo.rs`](../apps/ecad-mcp/src/demo.rs), say how a line is written.
- `demo/logo.png`, `demo/logo-black.png`: the logo the demo carries, and the one it prints in Black, made from `demo/logo.svg`. The list names them
  `$logo` and `$logo_black`. A new project has no logo.
- `demo/test-pump.json`: a test of the demo's circuit: the pump started, held, and stopped by its button and by its overload
  relay. Give what is in it to [`simulate`](../docs/agents/commands.md#trying-the-circuit) as `test`.
- `demo/tests-pump.json`: three tests of the same pump in one file, with the supply they share: started and stopped, the supply
  lost while it runs, and started with its motor breaker off. Give it to `simulate` as `test` too.
- `demo/tests-plc.json`: eight tests of the demo's PLC: the pump started and stopped by an output in Auto, by hand and in Auto kept apart,
  the stop button and the overload relay in Auto, the motor breaker off, the pressure and its wire cut, the speed setpoint read back, the
  sump level, and the start and stop buttons.
- `two-pumps/commands.jsonl`: one page with two pumps, the second started by an on-delay timer 5 s after the first, written as the demo is.
- `two-pumps/test-two-pumps.json`: a test of it for `simulate`.
- `script/small-page.txt`: a small page as a [script](../docs/agents/scripts.md) for `ecad-mcp --script`.

## What it may depend on

Only commands an agent can run through `ecad-mcp`.

## Test or change it

`cargo xtask demo` builds the project and says where it put it. Tests of `ecad-mcp` and `ecad-app` build it too, so run both
after a change. When the pages look different, retake the pictures with `cargo xtask readme-shots` and
`cargo xtask guide-pictures`.
