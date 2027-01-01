# ecad-bench

Layer: Dev

## Purpose
The load benchmark. It builds synthetic projects, writes them as `.ecadproj` files, and times opening,
deriving, the first page and saving one change. It is a developer tool and is never shipped.

## What it is not
- **Not a test.** It says how long something took. Whether that is too long is asked by `cargo xtask bench-gate`, and whether the answer is right by
  the tests.
- **Not a real project.** What it builds has the size and the mix of one, and no meaning.

## How it works together
`cargo xtask bench` builds this program and `ecad-mcp` in release and runs it. For each size (**tier**) it builds a project in memory, writes it to a
file and opens that as the program does, several times. `measure` times each step: opening, nets, lists, the first page, one change and its save.
`report` prints a table and writes the same as JSON.

A **part** is one subject timed alone on a file written before (`--write`, then `--part`), for work on that subject.

## Contents
- `generate`: builds a project of a given tier (`small`, `medium`, `large`; `PRINT_TIER` for print tests).
- `pages`, `cables`, `strips`, `ratings`, `bom`, `reports`, `wires_nets`, `symbols`, `styles`, `text`, `title_blocks`, `plc`, `panel`, `power`, `underlay`, `connectors`, `history`, `release`, `views`, `container`: one module per area, each building or timing that area.
- `rich`: a project of a tier with the domain's other objects too. `supplied`: one with supplies, breakers and loads. `saves`, `save_as`: what writing changes to a file, and Save As, cost.
- `per_edit`: the per-edit cost of `setstyle`, `wire` and `wiretype` as landed wires accumulate, 40 to a page
  (`--per-edit <file|new> 100,200,400`), what every generic command copies to put back on a refusal
  (`--refusal <file>`), and `wire` on a page of free wires 0.01 mm apart against one 5 mm apart (`--stacked`), and one step of a drag
  and its drop with Move and with Grab (`--drag <file>`). Run them on a project written with `--write <tier> lean <file>`, in release
  (`cargo run --release -p ecad-bench -- …`), verify off unless `ECAD_VERIFY_INVARIANTS=1`.
- `calls`: a session's first command, a wire, its undo, a move and a refused command as an agent waits for them, through the
  real `ecad-mcp` program. Alone on a written project: `--part calls <file>`.
- `power`: the load tree, its sums and heat, and a device placed and changed, one that draws current and one that does not.
  Alone: `--power <file>`. The projects of the tiers have no source, so write one with `supplied` for it, which has a supply,
  its breakers and their loads for each page:
  `cargo run --release -p ecad-bench -- --write medium supplied <file>`, then `-- --power <file>`.
- `simulation`: a circuit that is tried: its start, a step of 5 ms and a frame of 16 ms at rest, after a button is pressed, and with one
  and twenty relays that chatter, each as median and worst. `tried` makes its project, which has supplies, breakers, buttons, relays and
  lamps that work. Run it alone on the machine, on both tiers, so that the growth is seen:
  `cargo run --release -p ecad-bench -- --write large tried <file>`, then `-- --part simulation <file>`.
- What a file is made of, by the inspector's `sizes`, with each op and each kind of object: `--part sizes <file>`.
- `one_key`: which devices have two symbols with the same keys, and which lines are joined to the other one's point. It reads the file and changes
  nothing: `--part one-key <file>`.
- `release` also prints one whole book of any size, with the most memory it took: `--part print <file>`.
- `compare`: an issued revision read and compared with the project 500 steps later. Alone: `--part compare <file>`.
- `follow`: the edit, and apart from it what follows it (`Project::catch_up`, which the window waits for), for a value changed,
  a symbol placed and a text on a PLC channel. Only alone, on a written project: `--part follow <file>`.
- `window`: the longest frame of the window for a wire drawn by hand, and its parts. Alone: `--part window <file>`.
- `template`: a project made from another one, the whole of it and the longest frame of the window meanwhile, made beside the window and waited for, and the longest frame when that project is opened. Alone: `--part template <file>`.
- `measure`, `report`: the timings, the printed table and the JSON written under `target/bench/`.
- `src/main.rs`: the command that `cargo xtask bench` runs.

## Must not depend on
Dev may use any crate, but this one has no file format, op or document code of its own: it uses the
product crates. Nothing in the product may depend on it. It sets no budgets; it fails only if a
project does not open cleanly. The gate against the [recorded figures](../../docs/reference/benchmarks.md) is
`cargo xtask bench-gate`.

## Key types
`Tier`, `TIERS`, `Generated`, `generate`.

## How to test
```bash
cargo xtask bench
```
This is a release build and is not part of `cargo xtask ci` or the pull-request checks. While
building, bench the medium tier; run the large tier once, when a change is finished. `cargo test -p
ecad-bench` runs only the small tests of the generator's shape. `translate_differential` (randomised
edits on the small project) is in the slow set.
