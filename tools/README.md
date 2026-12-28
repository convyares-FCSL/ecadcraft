# Developer tools

**What it is.** Tools for the people who work on ECADCraft: they check, measure and look inside.

**What it is not.** Never shipped, and never used by the programs or the crates they are made of. There is no folder of
scripts either: a script is a command of `xtask`, so it is the same on Windows and Linux and has tests.

## What is in it

| Folder | What it does |
| --- | --- |
| [`xtask/`](xtask/README.md) | The project's own commands, run as `cargo xtask <command>`: checks, tests of what changed, the demo, the release build |
| [`ecad-bench/`](ecad-bench/README.md) | Measures opening, drawing, editing and saving on made-up projects of three sizes |
| [`ecad-inspector/`](ecad-inspector/README.md) | Shows what an `.ecadproj` file holds, as text or in a web page. It never writes one |

## What it may depend on

Any crate and any program. A crate may use a tool only as an optional dependency, switched on by its `dev` feature; no crate
may read a file from this folder. `cargo xtask layers` checks this.

## Test or change it

`cargo xtask` lists the commands. `cargo test -p ecad-xtask -p ecad-bench -p ecad-inspector` runs the fast tests. Tools are
Rust, except that a developer page, such as the inspector's, may use HTML, CSS and JavaScript.
