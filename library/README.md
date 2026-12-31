# Libraries

The symbols the program comes with, one text file each. [`ecad-library`](../crates/ecad-library/README.md) reads them while the program is
built, so nothing here is looked for on the computer it runs on.

```text
library/iso/library.toml                    who the library is
library/iso/symbols/<group>/<key>.toml      one symbol, named after its key
```

## One symbol

The files are [TOML](https://toml.io). Lengths are millimetres on paper, x to the right and y up. A word that is not in these tables stops the
build, and so does a key or a number used twice.

| Word | What it says |
| --- | --- |
| `format` | How the file is written: `1` |
| `key` | Its short name, typed at a prompt; the file has the same name |
| `number` | Its own for good. A project finds the symbol by the library's `id` and this number, so it is never changed or used again |
| `version` | Goes up by one when the symbol changes, and a project is offered the newer one |
| `name`, `search`, `group` | What a list shows, the other words that find it, and where it is listed |
| `letter` | What its tag starts with; left out for one with no tag |
| `joins` | How it joins a device: see below |
| `poles` | The contacts it draws: `"no"`, `"nc"`, `"co"`, and `"no power"` for a main one. Left out for a single contact |
| `may_stay_unwired`, `needs_wire` | Every point may stay without a wire, or all but these |
| `part`, `device`, `defaults`, `bridges` | What is stored with it: its part in its device, the kind of device, and the points joined inside |
| `terminals` | Where wires join: the `key` of each, `at` its place, and `label` where another name is printed (`""`: none) |
| `drawing` | What is drawn, in order |
| `texts` | Where texts of its device stand, for the few symbols that say it |
| `works`, `also_works.<name>` | What it does in the [simulation](../docs/design/behaviour.md) |

`joins` is `device` (the one main symbol of a device), `part` (one beside others), `contact that closes`, `contact that opens`,
`change-over contact`, `terminal`, `slot terminal`, `channel` with the type of a PLC channel (`di`, `dq`, `ai`, `ao`, `rtd`,
`thermocouple`, `iol`), `socket half`, `plug half`, `both halves`, `cable` (a mark on its cores), or `nothing` (a reference arrow).

Each entry of `drawing` is one of these:

| Entry | Draws |
| --- | --- |
| `{ line = [x1, y1, x2, y2] }` | A line |
| `{ path = [[x, y], ...] }` | Lines from point to point |
| `{ shape = [[x, y], ...] }` | The same, closed |
| `{ circle = [x, y, radius] }` | A circle |
| `{ dashed = [x1, y1, x2, y2] }` | A link, level or upright. `dash` and `gap` set its lengths, 0.75 and 0.5 when left out |
| `{ text = "M", at = [x, y], height = 1.5 }` | A text |

`repeat` and `panel` are kept for symbols with a set number of ways and for the front on a panel. Neither is built, and a file with one is
refused.

## Changing a symbol

1. Change its file, and add one to `version` if what is drawn, its points, its texts or what it does changes.
2. Run `cargo test -p ecad-library -p ecad-electrical symbols`. The test that holds the content of each symbol names yours.
3. Look at it in the program, then put the new line the test gives in `crates/ecad-electrical/tests/all/symbols/iso.txt`.
