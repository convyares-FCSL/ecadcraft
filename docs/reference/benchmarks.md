# Speed: the recorded figures

How fast each release does each step, by version. The figures here are the targets: nobody makes one up, and
`cargo xtask bench-gate` holds a new build against them. A figure higher than the list stands only when the value it brings
is written down on its row and the owner has said yes.

## What is measured

Two generated projects, **medium** (100 pages, 1,000 devices, 5,000 wires, 500 cables) and **large** (500 pages, 5,000
devices, 25,000 wires, 2,500 cables), each with a long history of changes (`churned`). Times are in ms.

- **The steps by themselves**, without the program around them: an edit with its page drawn again, a page opened, a list
  worked out, a merge. The median of 5 runs. What each name times is in the documentation of `tools/ecad-bench/src/`, in the
  module of its group (`strips.…`, `plc.…`, `history.…`; `measure.rs` for a name without one).
- **`calls.…`, an agent's whole call**: from the request to the real `ecad-mcp` program until its answer. `first` (the first
  command of a session, a wire), `wire`, `undo`, `move` (a symbol by 5 mm) and `refused` (a wire without points). The median of
  10, and the worst of them as `…_worst`.
- **`by_hand.…`, a wire drawn by hand**: `frame` is the longest frame of the window, from the command until five frames after
  it; the median of 10 and the worst. `parts` is what that time went on.

## How to run it

On the machine the list belongs to, with nothing else building, testing or writing to its disk (a busy disk makes a whole call
take seconds instead of milliseconds):

```sh
cargo xtask bench-gate windows-pc                        # times both projects, then compares; long
cargo xtask bench-gate windows-pc --record 0.2.8         # and writes the figures here, as the column 0.2.8
cargo xtask bench-gate windows-pc --results <file.json>  # compares a run made before (target/bench/)
```

- Times from two machines cannot be compared. Each machine has a list of its own under **Machine:**, with its system. The gate
  is told which machine it is on, says which list it used, and refuses results from another system. A machine without a
  list is never judged against another's: it gets a section of its own, with two tables that have only **Step** and **Reason**,
  and its first figures with `--record`.
- A step's target is the lowest figure on its row. It is above it when it is more than 1.2 times and 0.3 ms over; less is what
  two runs of one build differ by.
- **Reason** is empty unless a higher figure stands. It then starts with the version whose figure does, `0.2.7: ` and the value
  it brings; figures before that version no longer count.
- `–` is a figure nobody recorded.

## Why steps are slower than they were

What the steps above their lowest figure do more of than before, found by counting the instructions of each step of the large
project and what they went on. Shares are of that count, not of time. A cause here moves no target: only a **Reason** on the row
does, and that takes the owner's yes. The steps marked mended have no new figure yet.

**Mended**

| Steps | What was repeated | Now |
| --- | --- | --- |
| Every edit, `switch`, `goto`, `preview`, `plc.…`, `release.prerelrev` | The order of the book was worked out from all pages and folders 2 to 6 times for a page or an edit, 16 times for an export, over 1,000 times for a new revision | The document keeps it until a page or a folder is added, removed or put elsewhere |
| Every step that draws a page | How each cable of the project is drawn was read for each page | Only the cables on the page |
| Every edit | The list of connectors was made again from every device | Only the devices the edit touched |
| `plc.chfence`, `plc.iolistupd`, `plc.plcframeupd`, `plc.plcstyle`, `plc.slotmove`, `plc.plcbuild` | The checks of a slot went through all that its page shows, twice for each slot on it | Once for a page |
| `release.prerelease` | The Checks list worked out a row's place each time it compared two rows, four fifths of the step | Once for a row |
| `history.brswitch` | The project left was freed before the other was shown, half of the step or more | Freed beside it |
| `bom.bomart`, `bom.bomkit`, `bom.bomline`, `finalise`, `renum`, `renumu`, `renumprev`, `strips.trenum`, `strips.acc.lvltrenum`, `strips.spage.…`, `tbupd` | See the linux-arm list: mended between 0.2.7 and 79f8cecd2, and not yet timed on windows-pc | |

Together the first four take a fifth to three tenths off the count of a small edit (`place`, `join`, `tag`, `draw_…`), a fifth
off a page opened, and a fifth to two fifths off a PLC edit.

**Slower for what they now do**

| Steps | What takes it |
| --- | --- |
| `draw_…`, `place`, `join`, `tag`, `swap`, `pnum`, `goto`, `switch`, `text.…`, `x…`, `strips.…`, `reports.boxmove`, `reports.plainmove`, `wires.ccont` | The page is drawn again, 60 to 85 % of a small edit. Since 0.2.0 a page places its tags and wire labels clear of each other and of the lines, draws its cables with their cores, and shows its reference tables |
| `edit`, `wires.lnet`, `wires.leach` | The wires of the lines an edit touches are worked out again, in the order they are drawn, as part of the edit |
| `rail` | The Checks list follows the edit: one net of very many wires is cut, and all its wires are read again as one net. The checks are four fifths of the step |
| `netupd`, `netcut` | The Checks list follows the edit, and with it power and currents: over a quarter of `netupd` and nearly half of `netcut`. Working these out only for the circuits an edit reaches is CHK-40 in the roadmap, not in these figures |
| `nets`, `open`, `v2_open`, `v2_open_x10`, `v2_crash_open`, `first_page` | Opening reads one snapshot, makes the nets and the lists of what refers to what (a third of `first_page`), and checks that all of it agrees. The nets also hold jumper bars and potentials |
| `history.merge`, `history.restore`, `history.pointshow`, `history.pointstep`, `revopen` | Each makes a second whole project from the history, nets included, and compares the two. About a quarter of `history.merge` is the plan of the merge |
| `renum`, `renumu`, `strips.trenum`, `finalise` (what is left) | Each device or terminal renamed is a change of its own in the step, and the nets settle after them |
| `strips.stripbuild`, `strips.stripupd`, `strips.acc.…` | A strip plans its tags, accessories, levels and jumper bars |
| `gridchange`, `reports.reportfirst`, `reports.locset` | Not looked into: no cause is claimed |
| `devices` | Each row also has its next symbol, its description and the place of each of its symbols |
| `bom.bomcols`, `bom.bomitem` | The rise from 0.2.7 to c37a6e22a on windows-pc is not explained; on linux-arm both are below their 0.2.7 figure |
| `release.prerelrev` | A new revision makes the whole Checks list for the project as it would be issued |
| `save`, `v2_save` | A save waits until the disk has the data, so that a power cut loses nothing. The work of the save itself is under a millisecond; the rest is that wait. Why it is longer on windows-pc than in 0.2.0, which waited too, is not known |
| `verify`, `verify_chain` | Not looked into: no cause is claimed |

## The project file by kind of record

`ecad-bench --part sizes <file>` prints how much of a project file each kind of record takes. These are the large project's,
when a change of an object was stored as the whole object before and after, and since it is stored as the fields it changed. In
kB; **text** is the records as written, **file** is their share of the compressed rows.

| Records | How many | Text, whole objects | Text, changed fields | File, whole objects | File, changed fields |
| --- | ---: | ---: | ---: | ---: | ---: |
| ModifyWire | 50,000 | 25,106 | 6,756 | 14,081 | 5,826 |
| ModifyItem | 11,996 | 7,636 | 1,859 | 4,005 | 1,583 |
| ModifyCable | 5,000 | 7,716 | 661 | 2,587 | 574 |
| ModifyPage | 998 | 121 | 128 | 105 | 112 |
| Objects made and removed | 430,439 | 128,421 | 128,421 | 65,719 | 65,719 |
| The records around them, one for each step | 169,986 | 38,587 | 38,587 | 20,666 | 25,212 |
| The whole history | | 207,587 | 176,412 | 107,163 | 99,025 |
| Snapshots | | 41,060 | 41,060 | 7,374 | 7,374 |

The file on the disk is 134,746 kB both ways: the database grows in large pieces, so what is saved is free room in it. These
are the figures with each step compressed by itself; packed in blocks the file is smaller (below).

The steps that read or write the history, on the Arm Linux workstation, in ms. The median of three rounds, before and after in
turn. **The machine was not quiet** (a load of 5 to 24 on 14 cores), so these are no targets and are not in the lists below;
differences under a fifth are uncertain, and a save's time on the disk (2 to 36 ms, both ways) says nothing.

| Step | Whole objects | Changed fields |
| --- | ---: | ---: |
| v2_open | 242 | 282 |
| v2_crash_open | 384 | 335 |
| v2_undo | 0.00 | 0.00 |
| v2_undo_past_cap | 17.2 | 22.4 |
| One change made ready to save | 0.24 | 0.32 |
| 1,000 changes made ready to save | 52.2 | 48.1 |
| verify_chain | 5274 | 4889 |
| verify | 8311 | 9184 |
| history.pointshow | 240 | 262 |
| history.brswitch | 424 | 399 |
| history.restore | 220 | 217 |
| history.mergeprev | 578 | 697 |
| history.merge | 308 | 290 |

One of the three `v2_open` figures with changed fields was 3847, while the disk was busy; the others were 232 and 282.
`history.mergeprev` and `verify` were slower in every round: a change is read whole from the state it applies to, so the steps
since the fork are applied in turn.

### Steps packed in blocks

The large project with each step compressed by itself, and with [64 to a block](file-format.md#blocks-of-steps), on the Arm Linux
workstation. The files were in memory, so waiting for the disk is not in it. Two rounds in turn, at a load of 5 to 9 on 14 cores; both
are given where they differ by more than a tenth. No targets either.

| | By themselves | In blocks |
| --- | ---: | ---: |
| The file, MB | 134.7 | 33.7 |
| The file after ten times the history, MB | 1,079 | 269 |
| v2_open, ms | 186 to 215 | 178 to 192 |
| v2_crash_open, ms | 285 to 297 | 296 to 330 |
| v2_save (one change), ms | 0.9 | 0.7 |
| 1,000 changes saved, ms | 47 to 55 | 45 to 48 |
| v2_undo_past_cap, ms | 18.3 | 7.6 |
| verify_chain, ms | 4,855 | 4,354 |
| verify, ms | 9,005 | 8,567 |
| Save As, ms | 1,498 | 741 |
| Most memory in Save As, MB | 1,082 to 1,119 | 742 to 791 |

The slowest save measured, 1,000 changes with a snapshot and the packing of the 2,000 steps up to it, took 138 ms, 79 of them on the window's
thread (84 before); an ordinary save of 1,000 is 45 to 48. The rest is the writer's thread.

### The compact form

The same project and workstation, in blocks, with the records as JSON and in [the compact form](file-format.md#the-compact-form). The files
were in memory. One round in turn, at a load of 4 to 8 on 14 cores, so differences under a fifth say nothing. No targets either.

| | JSON | Compact form |
| --- | ---: | ---: |
| The file, MB | 33.7 | 16.8 |
| In it, the history and the snapshots, MB | 15.5 and 7.4 | 6.0 and 2.6 |
| v2_open, ms | 170 | 183 |
| v2_crash_open, ms | 294 | 262 |
| v2_save (one change), ms | 0.7 | 0.5 |
| One change saved, by `--saves`, ms | 0.5 | 1.0 |
| 1,000 changes saved, ms | 50 | 35 |
| 1,000 changes in the recovery journal, ms | 35 | 18 |
| v2_undo_past_cap, ms | 7.7 | 6.9 |
| verify_chain, ms | 3,914 to 4,327 | 3,969 to 4,465 |
| verify, ms | 8,040 to 8,178 | 7,797 to 8,567 |
| Save As, ms | 729 | 739 |
| Most memory in Save As, MB | 753 | 649 |
| Most memory in Verify, MB | 1,216 | 1,180 |

Reading the history is no faster: a step is still read by way of a JSON value, which carries the checks on what a record may hold, and the
replay takes the rest.

## Machine: windows-pc

System: windows

- The owner's Windows PC. One round, a release build of each version, 5 runs of each step, the versions one
  after another; the machine was 4 to 17 % busy before each. Small differences are uncertain.
- `c37a6e22a` is a build between 0.2.7 and 0.2.8.
- Each version was timed with the benchmark and the generated project of its own, so a step can have come to include more under the
  same name. `rail` looks like that: since 0.2.5 it keeps the Checks list as well.
- Not recorded: `calls.…` and `by_hand.…`, and the steps that were left out of the list as they had not risen: `plc.plcexport`,
  `plc.plcimport`, `plc.iolist`, `plc.plcrack`, `plc.plcstrip`, `plc.plcframe`, `plc.drives`, `reference`, `v2_undo`, `panel`, `frame` and
  some others.

### medium

| Step | 0.2.0 | 0.2.5 | 0.2.6 | 0.2.7 | c37a6e22a | Reason |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| bom.bomart | 4.68 | 4.65 | 5.13 | 17.2 | 18.6 | |
| bom.bomcols | 43.0 | 2.16 | 2.21 | 0.66 | 1.53 | |
| bom.bomitem | 0.06 | 0.13 | 0.15 | 0.15 | 0.31 | |
| bom.bomkit | 1.87 | 2.33 | 2.63 | 13.6 | 13.9 | |
| bom.bomline | 0.03 | 0.16 | 0.17 | 10.7 | 11.0 | |
| derive | 1.48 | 1.49 | 1.45 | 1.49 | 1.46 | |
| devices | 2.10 | 2.54 | 2.50 | 2.42 | 3.03 | |
| devupd | 0.02 | 0.02 | 0.02 | 0.02 | 0.02 | |
| draw_move | 1.19 | 1.45 | 1.70 | 1.85 | 2.13 | |
| draw_window | 1.35 | 1.63 | 2.00 | 2.13 | 2.39 | |
| draw_wire | 1.99 | 1.41 | 1.62 | 1.77 | 2.00 | |
| edit | 0.02 | 0.15 | 0.14 | 0.18 | 0.20 | |
| finalise | 3.96 | 3.87 | 6.03 | 20.8 | 23.1 | |
| first_page | 44.0 | 27.9 | 28.2 | 29.7 | 35.8 | |
| goto | 1.12 | 1.13 | 1.48 | 1.57 | 1.78 | |
| gridchange | 2.58 | 4.52 | 4.79 | 5.29 | 5.59 | |
| history.brswitch | 37.0 | 46.1 | 48.1 | 49.3 | 79.5 | |
| history.histsel | 4.14 | 3.97 | 4.14 | 4.04 | 4.02 | |
| history.histshow | 11.7 | 11.6 | 11.7 | 11.7 | 11.6 | |
| history.histupd | 12.8 | 12.8 | 13.5 | 13.2 | 13.8 | |
| history.merge | 17.0 | 21.5 | 23.0 | 23.0 | 36.8 | |
| history.mergeprev | 69.9 | 70.8 | 73.1 | 73.1 | 74.2 | |
| history.pointshow | 19.0 | 26.5 | 26.5 | 27.0 | 27.3 | |
| history.pointstep | 4.89 | 6.91 | 7.04 | 6.97 | 7.26 | |
| history.restore | 19.0 | 22.1 | 24.1 | 23.6 | 37.2 | |
| join | 1.31 | 1.47 | 1.84 | 2.15 | 2.49 | |
| netcut | 0.11 | 0.15 | 0.15 | 0.19 | 0.77 | |
| nets | 4.33 | 10.3 | 10.6 | 9.91 | 10.4 | |
| netupd | 0.40 | 0.98 | 1.30 | 1.48 | 2.50 | |
| open | 36.0 | 26.1 | 26.7 | 26.4 | 32.6 | |
| place | 1.26 | 1.42 | 1.82 | 1.96 | 2.27 | |
| plc.chfence | 2.80 | 4.40 | 4.82 | 7.19 | 8.52 | |
| plc.iolistupd | 1.42 | 2.93 | 3.26 | 5.52 | 6.61 | |
| plc.plcbuild | 1.95 | 1.46 | 1.44 | 3.28 | 7.12 | |
| plc.plcframeupd | 1.93 | 3.62 | 4.05 | 6.46 | 7.77 | |
| plc.plcstyle | 1.75 | 2.98 | 3.42 | 5.56 | 6.91 | |
| plc.slotmove | 1.96 | 3.05 | 3.71 | 5.80 | 6.70 | |
| pnum | 1.22 | 1.51 | 1.77 | 2.01 | 2.31 | |
| preview | 2.61 | 2.69 | 2.99 | 3.10 | 2.56 | |
| rail | 0.02 | 23.1 | 28.5 | 34.8 | 40.1 | |
| release.orphanupd | 1.28 | 1.60 | 1.89 | 2.09 | 5.59 | |
| release.prerelease | 8.31 | 10.3 | 10.1 | 12.5 | 12.0 | |
| release.prereleaseui | – | 1.50 | 1.30 | 1.95 | 2.02 | |
| release.prerelrev | – | 148 | 155 | 161 | 213 | |
| renum | 6.33 | 7.54 | 8.12 | 26.7 | 27.1 | |
| renumprev | 6.34 | 4.83 | 4.79 | 15.8 | 15.1 | |
| renumu | 4.00 | 5.29 | 5.53 | 12.4 | 13.7 | |
| renumw | 21.2 | 36.1 | 37.7 | 31.0 | 31.9 | |
| reports.bomupd | – | 0.24 | 0.28 | 0.41 | 0.57 | |
| reports.boxmove | – | 1.42 | 1.72 | 1.83 | 2.17 | |
| reports.locset | – | 7.26 | 8.70 | 8.86 | 13.8 | |
| reports.mergebench | – | 34.9 | 38.3 | 40.8 | 52.8 | |
| reports.plainmove | – | 1.32 | 1.65 | 1.73 | 2.10 | |
| reports.renamebench | – | 32.8 | 35.8 | 34.8 | 48.4 | |
| reports.reportfirst | – | 68.8 | 76.1 | 66.4 | 84.6 | |
| reports.symin | – | 1.71 | 2.09 | 2.58 | 6.25 | |
| reports.wireupd | – | 1.48 | 1.87 | 1.92 | 2.45 | |
| revopen | 4.77 | 6.66 | 6.89 | 7.13 | 7.25 | |
| save | 2.02 | 32.1 | 30.2 | 29.9 | 33.1 | |
| strips.acc.accmany | 2.29 | 2.55 | 3.62 | 4.38 | 5.19 | |
| strips.acc.accproj | 6.45 | 0.37 | 0.38 | 6.87 | 8.00 | |
| strips.acc.accset | 2.16 | 2.45 | 3.45 | 4.53 | 5.60 | |
| strips.acc.linkset | 2.64 | 2.65 | 4.11 | 7.43 | 7.07 | |
| strips.acc.lvlfence | 5.23 | 5.59 | 7.73 | 8.85 | 10.2 | |
| strips.acc.lvlplace | 3.49 | 3.75 | 5.29 | 6.26 | 14.2 | |
| strips.acc.lvlsep | 3.50 | 3.67 | 5.28 | 5.86 | 7.39 | |
| strips.acc.lvltrenum | 6.24 | 6.43 | 11.4 | 39.7 | 45.2 | |
| strips.acc.toposition | 5.07 | 3.73 | 5.06 | 5.94 | 7.24 | |
| strips.attach | 3.05 | 2.61 | 3.50 | 4.59 | 12.0 | |
| strips.relocate | 3.50 | 3.96 | 6.08 | 7.65 | 9.46 | |
| strips.spage.spageall | – | 2.28 | 2.15 | 2.64 | 2.70 | |
| strips.spage.spageoff | 0.31 | 0.51 | 0.67 | 0.94 | 0.92 | |
| strips.spage.spagetype | 3.24 | 1.87 | 2.27 | 3.05 | 9.72 | |
| strips.spage.spageupd | 2.31 | 1.97 | 1.81 | 2.34 | 2.21 | |
| strips.stripbuild | 21.0 | 13.0 | 23.9 | 27.6 | 28.4 | |
| strips.stripupd | 3.31 | 2.52 | 3.42 | 4.09 | 4.88 | |
| strips.tfence | 4.88 | 5.23 | 8.16 | 9.74 | 10.8 | |
| strips.tplace | 3.10 | 2.82 | 4.14 | 5.14 | 12.7 | |
| strips.trenum | 3.23 | 3.28 | 6.58 | 32.8 | 31.8 | |
| swap | 1.15 | 1.29 | 1.58 | 1.80 | 2.03 | |
| switch | 1.14 | 1.18 | 1.52 | 1.64 | 1.81 | |
| tag | 1.35 | 1.39 | 1.80 | 2.08 | 2.42 | |
| tbupd | 1.10 | 4.38 | 4.62 | 5.16 | 5.65 | |
| text.propredraw | 1.06 | 1.14 | 2.01 | 1.57 | 1.89 | |
| text.textstyle | 2.69 | 1.30 | 2.16 | 1.67 | 2.01 | |
| v2_crash_open | 24.5 | 28.5 | 27.8 | 28.9 | 47.7 | |
| v2_open | 34.1 | 26.6 | 27.3 | 27.4 | 34.2 | |
| v2_open_x10 | 44.4 | 39.4 | 40.1 | 41.0 | 61.1 | |
| v2_save | 1.92 | 29.3 | 30.8 | 27.5 | 32.1 | |
| verify | 840 | 1103 | 1107 | 1120 | 1131 | |
| verify_chain | 655 | 810 | 810 | 834 | 827 | |
| wires.ccont | 1.67 | 1.84 | 1.84 | 1.99 | 2.25 | |
| wires.leach | 0.18 | 0.26 | 0.61 | 0.59 | 0.77 | |
| wires.lnet | 0.09 | 0.14 | 0.48 | 0.53 | 0.66 | |
| xbuild | 2.91 | 3.19 | 3.06 | 3.24 | 3.36 | |
| xmirror | 6.44 | 5.05 | 7.08 | 14.7 | 26.0 | |
| xmove | 3.68 | 3.94 | 4.87 | 7.97 | 12.4 | |
| xrenum | 1.38 | 1.74 | 1.74 | 2.13 | 3.23 | |

### large

| Step | 0.2.0 | 0.2.5 | 0.2.6 | 0.2.7 | c37a6e22a | Reason |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| bom.bomart | 7.58 | 7.37 | 8.47 | 84.8 | 74.7 | |
| bom.bomcols | 997 | 12.2 | 12.1 | 2.41 | 7.61 | |
| bom.bomitem | 0.23 | 0.89 | 0.96 | 0.99 | 2.19 | |
| bom.bomkit | 3.28 | 3.99 | 4.95 | 79.3 | 68.9 | |
| bom.bomline | 0.03 | 0.92 | 0.92 | 76.4 | 66.1 | |
| derive | 9.14 | 9.68 | 9.72 | 10.1 | 9.82 | |
| devices | 14.6 | 17.2 | 16.6 | 15.7 | 19.1 | |
| devupd | 0.11 | 0.11 | 0.12 | 0.12 | 0.12 | |
| draw_move | 2.26 | 2.24 | 3.02 | 3.19 | 3.59 | |
| draw_window | 2.46 | 2.72 | 3.31 | 3.64 | 3.91 | |
| draw_wire | 8.88 | 2.53 | 2.97 | 3.45 | 3.51 | |
| edit | 0.03 | 0.09 | 0.14 | 0.24 | 0.27 | |
| finalise | 16.5 | 13.8 | 21.0 | 124 | 114 | |
| first_page | 122 | 161 | 166 | 176 | 214 | |
| goto | 2.40 | 1.94 | 2.53 | 2.88 | 2.99 | |
| gridchange | 15.2 | 26.0 | 27.3 | 27.2 | 27.4 | |
| history.brswitch | 204 | 279 | 294 | 312 | 427 | |
| history.histsel | 8.82 | 8.33 | 8.77 | 8.63 | 8.53 | |
| history.histshow | 24.5 | 23.6 | 24.7 | 24.3 | 24.1 | |
| history.histupd | 26.3 | 26.5 | 27.5 | 28.0 | 27.7 | |
| history.merge | 97.6 | 138 | 144 | 158 | 244 | |
| history.mergeprev | 384 | 393 | 407 | 433 | 442 | |
| history.pointshow | 102 | 158 | 163 | 174 | 169 | |
| history.pointstep | 35.5 | 47.3 | 49.0 | 51.2 | 48.6 | |
| history.restore | 93.4 | 113 | 119 | 125 | 219 | |
| join | 2.41 | 2.36 | 3.18 | 3.56 | 4.15 | |
| netcut | 0.16 | 0.53 | 0.53 | 0.67 | 2.37 | |
| nets | 31.7 | 73.4 | 72.3 | 74.7 | 75.4 | |
| netupd | 0.56 | 2.03 | 2.67 | 3.02 | 5.62 | |
| open | 95.6 | 154 | 162 | 163 | 206 | |
| place | 2.33 | 2.30 | 2.98 | 3.49 | 3.70 | |
| plc.chfence | 4.59 | 6.86 | 8.18 | 12.5 | 14.8 | |
| plc.iolistupd | 2.46 | 5.11 | 5.49 | 10.3 | 10.4 | |
| plc.plcbuild | 4.99 | 2.55 | 2.59 | 5.11 | 8.78 | |
| plc.plcframeupd | 3.26 | 5.52 | 7.03 | 11.0 | 13.0 | |
| plc.plcstyle | 3.26 | 4.85 | 5.79 | 9.80 | 11.1 | |
| plc.slotmove | 3.98 | 5.17 | 6.24 | 10.2 | 10.8 | |
| pnum | 3.00 | 3.25 | 3.92 | 4.22 | 4.43 | |
| preview | 3.75 | 3.30 | 3.96 | 4.20 | 3.65 | |
| rail | 0.02 | 23.4 | 30.7 | 36.4 | 39.8 | |
| release.orphanupd | 2.57 | 3.64 | 4.13 | 5.09 | 21.9 | |
| release.prerelease | 51.9 | 70.4 | 72.2 | 90.6 | 79.8 | |
| release.prereleaseui | – | 8.94 | 9.11 | 14.9 | 13.2 | |
| release.prerelrev | – | 1408 | 1513 | 1567 | 1858 | |
| renum | 40.6 | 48.8 | 50.8 | 216 | 212 | |
| renumprev | 26.7 | 28.3 | 27.0 | 94.5 | 88.5 | |
| renumu | 24.3 | 31.3 | 33.1 | 127 | 128 | |
| renumw | 159 | 238 | 256 | 224 | 225 | |
| reports.bomupd | – | 1.23 | 1.27 | 2.05 | 3.26 | |
| reports.boxmove | – | 2.76 | 3.34 | 3.72 | 5.25 | |
| reports.locset | – | 30.2 | 30.6 | 36.4 | 54.8 | |
| reports.mergebench | – | 67.6 | 74.3 | 86.3 | 114 | |
| reports.plainmove | – | 2.62 | 3.24 | 3.73 | 4.99 | |
| reports.renamebench | – | 63.2 | 68.6 | 71.6 | 100 | |
| reports.reportfirst | – | 445 | 499 | 433 | 537 | |
| reports.symin | – | 3.18 | 4.24 | 7.30 | 25.1 | |
| reports.wireupd | – | 3.07 | 3.86 | 4.35 | 5.69 | |
| revopen | 35.2 | 43.7 | 46.7 | 47.8 | 47.3 | |
| save | 2.03 | 31.0 | 27.7 | 27.5 | 31.5 | |
| strips.acc.accmany | 4.28 | 4.77 | 6.52 | 9.29 | 9.44 | |
| strips.acc.accproj | 15.8 | 1.36 | 1.31 | 15.8 | 17.0 | |
| strips.acc.accset | 4.07 | 4.50 | 6.67 | 9.14 | 10.1 | |
| strips.acc.linkset | 5.30 | 5.06 | 7.04 | 11.9 | 11.2 | |
| strips.acc.lvlfence | 8.60 | 9.46 | 12.6 | 17.5 | 17.9 | |
| strips.acc.lvlplace | 6.60 | 6.56 | 8.60 | 13.7 | 38.5 | |
| strips.acc.lvlsep | 6.30 | 6.11 | 8.36 | 12.2 | 13.3 | |
| strips.acc.lvltrenum | 9.64 | 9.97 | 16.6 | 137 | 147 | |
| strips.acc.toposition | 20.3 | 6.68 | 9.14 | 11.8 | 12.8 | |
| strips.attach | 12.2 | 5.43 | 6.64 | 11.4 | 35.7 | |
| strips.relocate | 6.12 | 6.96 | 9.07 | 14.5 | 16.4 | |
| strips.spage.spageall | – | 4.64 | 5.59 | 9.43 | 33.5 | |
| strips.spage.spageoff | 0.68 | 1.69 | 1.86 | 3.97 | 3.88 | |
| strips.spage.spagetype | 17.2 | 3.89 | 4.35 | 8.01 | 32.1 | |
| strips.spage.spageupd | 4.14 | 3.62 | 4.73 | 8.29 | 32.3 | |
| strips.stripbuild | 62.1 | 36.5 | 66.4 | 80.8 | 84.4 | |
| strips.stripupd | 13.2 | 5.06 | 6.98 | 7.90 | 8.20 | |
| strips.tfence | 7.94 | 9.17 | 13.5 | 18.9 | 18.5 | |
| strips.tplace | 5.31 | 5.07 | 7.52 | 12.0 | 36.8 | |
| strips.trenum | 5.31 | 5.80 | 10.1 | 129 | 114 | |
| swap | 2.56 | 2.67 | 3.17 | 3.63 | 4.00 | |
| switch | 2.42 | 1.92 | 2.53 | 2.90 | 2.96 | |
| tag | 2.62 | 2.44 | 3.14 | 3.76 | 3.93 | |
| tbupd | 2.24 | 24.7 | 25.2 | 26.5 | 27.2 | |
| text.propredraw | 2.45 | 2.00 | 2.57 | 3.01 | 3.32 | |
| text.textstyle | 15.2 | 2.15 | 3.07 | 3.24 | 3.74 | |
| v2_crash_open | 111 | 157 | 163 | 166 | 303 | |
| v2_open | 102 | 156 | 178 | 179 | 213 | |
| v2_open_x10 | 110 | 187 | 190 | 182 | 319 | |
| v2_save | 2.55 | 25.9 | 29.2 | 26.1 | 27.0 | |
| verify | 4505 | 5954 | 5989 | 6089 | 6022 | |
| verify_chain | 3301 | 4129 | 4179 | 4218 | 4116 | |
| wires.ccont | 3.42 | 3.18 | 3.25 | 3.68 | 4.11 | |
| wires.leach | 0.21 | 0.30 | 0.87 | 0.87 | 1.07 | |
| wires.lnet | 0.11 | 0.16 | 0.78 | 0.84 | 0.98 | |
| xbuild | 4.89 | 9.25 | 6.57 | 6.95 | 6.77 | |
| xmirror | 4.89 | 4.17 | 5.59 | 9.86 | 16.0 | |
| xmove | 3.30 | 3.71 | 4.04 | 5.01 | 5.88 | |
| xrenum | 1.71 | 2.31 | 2.35 | 2.63 | 3.31 | |

## Machine: linux-arm

System: linux

- An Arm Linux workstation with 14 cores, and the machine the targets are held on. One round, a release build of each version, 5 runs of
  each step, the versions one after another with nothing else running. Small differences are uncertain.
- `79f8cecd2` is a build between 0.2.7 and 0.2.8.
- Each version was timed with the benchmark and the generated project of its own, so a step can have come to include more under the
  same name. `plc.iolistupd` does: since the reports are worked out when they are read and no longer in each edit, it holds the whole of
  that. From 0.3.0 it is the edit and the I/O list alone, every row of it (24 ms on the large project), and `plc.reportsupd` is every report
  worked out after that edit (141 ms). `plc.plcimport` now matches the channels of one CPU, and matched all of them before.
- The first figure of 0.2.6 on the medium project was started right after a build, and can read a little high.
- Not recorded for 0.2.6 and 0.2.7: `calls.…` and `by_hand.…`, which their benchmark did not have.

### medium

| Step | 0.2.6 | 0.2.7 | 79f8cecd2 | Reason |
| --- | ---: | ---: | ---: | --- |
| bom.bomart | 7.49 | 32.6 | 5.91 | |
| bom.bomcols | 4.54 | 0.73 | 0.45 | |
| bom.bomitem | 0.21 | 0.18 | 0.06 | |
| bom.bomkit | 3.43 | 27.7 | 3.00 | |
| bom.bomline | 0.21 | 24.1 | 0.07 | |
| derive | 1.97 | 2.04 | 2.35 | |
| devices | 3.64 | 3.60 | 4.40 | |
| devupd | 0.06 | 0.07 | 0.03 | |
| draw_move | 2.43 | 2.68 | 4.69 | |
| draw_window | 2.78 | 3.12 | 4.24 | |
| draw_wire | 2.19 | 2.49 | 3.21 | |
| edit | 0.08 | 0.09 | 0.14 | |
| finalise | 8.43 | 39.7 | 10.2 | |
| first_page | 81.3 | 83.5 | 52.3 | |
| frame | 0.06 | 0.06 | 0.07 | |
| goto | 2.14 | 2.39 | 2.28 | |
| gridchange | 6.14 | 6.17 | 6.63 | |
| history.brswitch | 95.6 | 95.1 | 71.9 | |
| history.histsel | 5.92 | 5.84 | 5.77 | |
| history.histshow | 24.8 | 16.9 | 22.7 | |
| history.histupd | 18.9 | 18.8 | 18.7 | |
| history.merge | 128 | 54.0 | 51.8 | |
| history.mergeprev | 236 | 139 | 132 | |
| history.pointshow | 54.2 | 53.9 | 46.5 | |
| history.pointstep | 18.7 | 18.4 | 17.6 | |
| history.restore | 44.6 | 44.1 | 40.6 | |
| join | 2.46 | 2.78 | 3.00 | |
| netcut | 0.20 | 0.30 | 0.76 | |
| nets | 11.8 | 15.1 | 10.1 | |
| netupd | 1.52 | 2.23 | 3.04 | |
| open | 72.7 | 77.8 | 47.7 | |
| panel | 0.12 | 0.13 | 0.11 | |
| place | 2.60 | 2.77 | 2.92 | |
| plc.chfence | 6.63 | 8.12 | 9.28 | |
| plc.drives | 0.61 | 0.61 | 0.70 | |
| plc.iolist | 0.47 | 0.53 | 0.56 | |
| plc.iolistupd | 4.54 | 6.13 | 65.2 | |
| plc.plcbuild | 1.58 | 3.31 | 6.99 | |
| plc.plcexport | 0.63 | 0.64 | 0.72 | |
| plc.plcframe | 0.05 | 0.06 | 0.06 | |
| plc.plcframeupd | 5.52 | 7.25 | 8.39 | |
| plc.plcimport | 7.26 | 6.42 | 6.51 | |
| plc.plcrack | 3.05 | 2.73 | 2.36 | |
| plc.plcstrip | 0.14 | 0.14 | 0.14 | |
| plc.plcstyle | 4.38 | 6.08 | 2.99 | |
| plc.slotmove | 4.47 | 6.16 | 3.11 | |
| pnum | 2.21 | 2.27 | 2.41 | |
| preview | 4.11 | 4.28 | 3.54 | |
| rail | 38.5 | 46.1 | 49.8 | |
| reference | 2.40 | 2.37 | 2.81 | |
| release.orphanupd | 2.66 | 2.44 | 2.17 | |
| release.orphanwork | 0.00 | 0.00 | 0.00 | |
| release.prerelease | 10.3 | 12.0 | 6.41 | |
| release.prereleaseui | 1.14 | 1.53 | 0.73 | |
| release.prerelrev | 349 | 209 | 217 | |
| release.prerelrevui | 46.2 | 17.9 | 16.4 | |
| renum | 12.4 | 47.2 | 15.1 | |
| renumprev | 8.12 | 33.1 | 7.02 | |
| renumu | 8.88 | 16.3 | 11.6 | |
| renumw | 54.6 | 52.8 | 25.0 | |
| reports.bomupd | 0.39 | 0.47 | 0.17 | |
| reports.boxmove | 2.40 | 2.12 | 2.08 | |
| reports.locset | 10.9 | 9.98 | 6.67 | |
| reports.mergebench | 59.7 | 45.3 | 12.7 | |
| reports.plainmove | 2.31 | 2.02 | 2.02 | |
| reports.projloc | 10.8 | 9.24 | 9.46 | |
| reports.renamebench | 51.9 | 38.8 | 6.76 | |
| reports.reportfirst | 121 | 71.8 | 72.7 | |
| reports.symin | 3.11 | 3.03 | 2.38 | |
| reports.wireupd | 2.57 | 2.25 | 2.38 | |
| revopen | 18.4 | 18.2 | 16.5 | |
| save | 2.06 | 1.83 | 1.97 | |
| strips.acc.accmany | 5.09 | 5.03 | 5.34 | |
| strips.acc.accproj | 0.53 | 8.40 | 4.95 | |
| strips.acc.accset | 5.08 | 4.99 | 5.36 | |
| strips.acc.linkpage | 0.10 | 0.16 | 0.18 | |
| strips.acc.linkset | 5.94 | 7.62 | 7.44 | |
| strips.acc.lvlfence | 12.5 | 11.1 | 10.2 | |
| strips.acc.lvlplace | 8.01 | 7.88 | 7.29 | |
| strips.acc.lvlsep | 7.69 | 7.04 | 6.65 | |
| strips.acc.lvltrenum | 16.2 | 66.8 | 15.4 | |
| strips.acc.toposition | 8.00 | 7.09 | 7.51 | |
| strips.attach | 5.10 | 5.48 | 5.65 | |
| strips.relocate | 8.98 | 9.39 | 9.50 | |
| strips.spage.spage | 0.20 | 0.18 | 0.12 | |
| strips.spage.spageall | 3.33 | 3.11 | 0.07 | |
| strips.spage.spageoff | 0.89 | 1.03 | 0.06 | |
| strips.spage.spagetype | 3.57 | 3.63 | 0.79 | |
| strips.spage.spageupd | 3.14 | 2.96 | 0.07 | |
| strips.spage.spbuild | 0.29 | 0.17 | 0.25 | |
| strips.stripbuild | 30.0 | 29.8 | 40.8 | |
| strips.stripupd | 4.95 | 4.83 | 5.57 | |
| strips.tfence | 13.3 | 11.8 | 11.3 | |
| strips.tplace | 6.04 | 6.27 | 6.30 | |
| strips.tplan | 0.18 | 0.19 | 0.14 | |
| strips.trenum | 9.27 | 59.0 | 8.70 | |
| swap | 2.09 | 2.14 | 2.22 | |
| switch | 2.60 | 2.92 | 2.53 | |
| tag | 2.51 | 2.70 | 2.82 | |
| tbupd | 5.91 | 5.93 | 2.08 | |
| text.propredraw | 2.05 | 1.81 | 2.02 | |
| text.textplace | 0.24 | 0.24 | 0.28 | |
| text.textstyle | 2.13 | 1.89 | 2.15 | |
| v2_crash_open | 93.3 | 72.5 | 74.5 | |
| v2_open | 49.3 | 48.5 | 44.9 | |
| v2_open_x10 | 110 | 64.6 | 78.5 | |
| v2_save | 1.92 | 1.70 | 1.76 | |
| v2_undo | 0.00 | 0.00 | 0.00 | |
| v2_undo_past_cap | 17.8 | 14.9 | 18.3 | |
| verify | 1772 | 1433 | 1439 | |
| verify_chain | 1075 | 997 | 1024 | |
| wires.ccont | 3.04 | 2.40 | 2.91 | |
| wires.jjoin | 0.34 | 0.31 | 0.31 | |
| wires.leach | 0.87 | 0.72 | 0.82 | |
| wires.lnet | 0.72 | 0.60 | 0.70 | |
| wires.wmerge | 0.41 | 0.37 | 0.36 | |
| wires.wopen | 0.41 | 0.34 | 0.38 | |
| xbuild | 4.17 | 4.07 | 4.13 | |
| xmirror | 7.57 | 14.6 | 9.34 | |
| xmove | 5.93 | 8.81 | 7.34 | |
| xrenum | 1.80 | 2.20 | 2.22 | |
| by_hand.frame | – | – | 5.99 | |
| by_hand.frame_worst | – | – | 8.12 | |
| by_hand.parts.checks | – | – | 0.65 | |
| by_hand.parts.edit | – | – | 0.59 | |
| by_hand.parts.journal | – | – | 0.02 | |
| by_hand.parts.next | – | – | 3.60 | |
| by_hand.parts.page | – | – | 2.33 | |
| by_hand.parts.views | – | – | 0.12 | |
| by_hand.parts.window | – | – | 2.96 | |
| calls.first | – | – | 26.9 | |
| calls.first_worst | – | – | 30.4 | |
| calls.move | – | – | 7.71 | |
| calls.move_worst | – | – | 11.6 | |
| calls.refused | – | – | 0.16 | |
| calls.refused_worst | – | – | 0.31 | |
| calls.undo | – | – | 4.12 | |
| calls.undo_worst | – | – | 5.80 | |
| calls.wire | – | – | 4.85 | |
| calls.wire_worst | – | – | 6.87 | |

### large

| Step | 0.2.6 | 0.2.7 | 79f8cecd2 | Reason |
| --- | ---: | ---: | ---: | --- |
| bom.bomart | 10.5 | 138 | 8.45 | |
| bom.bomcols | 20.5 | 2.36 | 1.02 | |
| bom.bomitem | 1.13 | 1.15 | 0.29 | |
| bom.bomkit | 5.77 | 131 | 4.34 | |
| bom.bomline | 1.17 | 124 | 0.31 | |
| derive | 12.8 | 12.4 | 15.0 | |
| devices | 26.3 | 25.1 | 61.1 | |
| devupd | 0.19 | 0.18 | 0.19 | |
| draw_move | 5.53 | 3.99 | 9.96 | |
| draw_window | 4.25 | 4.62 | 8.97 | |
| draw_wire | 3.57 | 3.89 | 7.31 | |
| edit | 0.06 | 0.13 | 0.27 | |
| finalise | 33.8 | 200 | 38.3 | |
| first_page | 285 | 284 | 402 | |
| frame | 0.16 | 0.17 | 0.15 | |
| goto | 3.15 | 3.43 | 6.36 | |
| gridchange | 37.3 | 36.7 | 39.9 | |
| history.brswitch | 497 | 507 | 372 | |
| history.histsel | 12.6 | 12.6 | 12.0 | |
| history.histshow | 34.4 | 34.3 | 33.9 | |
| history.histupd | 40.0 | 40.7 | 39.0 | |
| history.merge | 295 | 292 | 280 | |
| history.mergeprev | 712 | 701 | 555 | |
| history.pointshow | 285 | 282 | 202 | |
| history.pointstep | 106 | 103 | 102 | |
| history.restore | 211 | 204 | 198 | |
| join | 3.74 | 4.24 | 6.56 | |
| netcut | 0.66 | 0.82 | 1.75 | |
| nets | 98.4 | 94.0 | 96.8 | |
| netupd | 3.29 | 3.38 | 6.03 | |
| open | 269 | 277 | 327 | |
| panel | 0.73 | 0.73 | 1.51 | |
| place | 3.73 | 4.04 | 6.35 | |
| plc.chfence | 9.25 | 15.1 | 16.0 | |
| plc.drives | 1.18 | 1.19 | 1.27 | |
| plc.iolist | 0.51 | 0.51 | 0.55 | |
| plc.iolistupd | 6.22 | 11.3 | 416 | |
| plc.plcbuild | 2.43 | 5.30 | 8.55 | |
| plc.plcexport | 1.20 | 1.22 | 1.28 | |
| plc.plcframe | 0.06 | 0.07 | 0.08 | |
| plc.plcframeupd | 7.31 | 12.8 | 13.8 | |
| plc.plcimport | 6.50 | 6.52 | 7.25 | |
| plc.plcrack | 7.59 | 7.71 | 7.31 | |
| plc.plcstrip | 0.64 | 0.63 | 0.60 | |
| plc.plcstyle | 6.12 | 11.2 | 4.71 | |
| plc.slotmove | 6.33 | 11.3 | 4.80 | |
| pnum | 4.95 | 5.35 | 4.92 | |
| preview | 5.03 | 5.19 | 7.15 | |
| rail | 38.9 | 46.4 | 49.5 | |
| reference | 14.1 | 13.4 | 18.6 | |
| release.orphanupd | 4.80 | 5.77 | 3.62 | |
| release.orphanwork | 0.00 | 0.00 | 0.01 | |
| release.prerelease | 58.8 | 76.9 | 37.4 | |
| release.prereleaseui | 8.02 | 13.6 | 6.29 | |
| release.prerelrev | 1617 | 1636 | 1439 | |
| release.prerelrevui | 99.5 | 96.7 | 92.8 | |
| renum | 89.0 | 333 | 111 | |
| renumprev | 46.9 | 186 | 39.0 | |
| renumu | 55.0 | 167 | 76.8 | |
| renumw | 374 | 340 | 169 | |
| reports.bomupd | 1.88 | 3.36 | 0.54 | |
| reports.boxmove | 3.76 | 4.17 | 3.33 | |
| reports.locset | 39.4 | 44.9 | 35.4 | |
| reports.mergebench | 92.7 | 105 | 46.8 | |
| reports.plainmove | 3.69 | 4.12 | 3.26 | |
| reports.projloc | 68.1 | 65.3 | 61.0 | |
| reports.renamebench | 86.7 | 88.7 | 36.7 | |
| reports.reportfirst | 560 | 516 | 486 | |
| reports.symin | 4.58 | 8.27 | 3.76 | |
| reports.wireupd | 5.56 | 6.00 | 4.02 | |
| revopen | 102 | 100 | 93.5 | |
| save | 1.84 | 2.25 | 3.10 | |
| strips.acc.accmany | 7.66 | 10.8 | 8.44 | |
| strips.acc.accproj | 1.55 | 20.1 | 7.89 | |
| strips.acc.accset | 7.48 | 11.0 | 8.54 | |
| strips.acc.linkpage | 0.11 | 0.22 | 0.24 | |
| strips.acc.linkset | 8.40 | 13.7 | 11.2 | |
| strips.acc.lvlfence | 16.4 | 21.8 | 16.4 | |
| strips.acc.lvlplace | 10.8 | 16.8 | 10.9 | |
| strips.acc.lvlsep | 10.0 | 14.7 | 10.2 | |
| strips.acc.lvltrenum | 19.1 | 212 | 21.5 | |
| strips.acc.toposition | 11.3 | 15.1 | 12.4 | |
| strips.attach | 8.06 | 12.6 | 9.44 | |
| strips.relocate | 12.2 | 18.4 | 14.3 | |
| strips.spage.spage | 0.22 | 0.36 | 0.21 | |
| strips.spage.spageall | 6.56 | 10.9 | 0.50 | |
| strips.spage.spageoff | 1.97 | 4.18 | 0.29 | |
| strips.spage.spagetype | 5.57 | 10.0 | 1.83 | |
| strips.spage.spageupd | 5.98 | 10.7 | 0.53 | |
| strips.spage.spbuild | 0.53 | 0.54 | 0.56 | |
| strips.stripbuild | 79.5 | 102 | 128 | |
| strips.stripupd | 7.67 | 9.32 | 9.47 | |
| strips.tfence | 17.4 | 22.5 | 17.5 | |
| strips.tplace | 8.48 | 14.1 | 9.41 | |
| strips.tplan | 0.25 | 0.35 | 0.23 | |
| strips.trenum | 12.0 | 202 | 12.9 | |
| swap | 4.42 | 4.48 | 4.45 | |
| switch | 3.54 | 3.76 | 7.02 | |
| tag | 3.74 | 4.44 | 6.62 | |
| tbupd | 35.8 | 35.5 | 4.00 | |
| text.propredraw | 3.05 | 3.37 | 5.53 | |
| text.textplace | 0.46 | 0.47 | 0.75 | |
| text.textstyle | 3.23 | 3.57 | 5.87 | |
| v2_crash_open | 287 | 450 | 340 | |
| v2_open | 284 | 273 | 212 | |
| v2_open_x10 | 276 | 287 | 251 | |
| v2_save | 2.23 | 2.08 | 2.17 | |
| v2_undo | 0.00 | 0.00 | 0.00 | |
| v2_undo_past_cap | 15.2 | 15.3 | 19.6 | |
| verify | 7646 | 7625 | 7624 | |
| verify_chain | 4913 | 4966 | 5037 | |
| wires.ccont | 3.83 | 4.21 | 5.28 | |
| wires.jjoin | 0.74 | 0.95 | 0.93 | |
| wires.leach | 1.22 | 1.13 | 1.26 | |
| wires.lnet | 0.95 | 0.99 | 1.04 | |
| wires.wmerge | 0.89 | 1.12 | 1.09 | |
| wires.wopen | 0.88 | 1.11 | 1.09 | |
| xbuild | 9.79 | 9.55 | 15.3 | |
| xmirror | 6.08 | 10.5 | 7.97 | |
| xmove | 4.47 | 5.50 | 5.45 | |
| xrenum | 2.33 | 2.58 | 2.83 | |
| by_hand.frame | – | – | 9.11 | |
| by_hand.frame_worst | – | – | 11.0 | |
| by_hand.parts.checks | – | – | 1.14 | |
| by_hand.parts.edit | – | – | 1.09 | |
| by_hand.parts.journal | – | – | 0.02 | |
| by_hand.parts.next | – | – | 6.43 | |
| by_hand.parts.page | – | – | 3.44 | |
| by_hand.parts.views | – | – | 0.39 | |
| by_hand.parts.window | – | – | 4.17 | |
| calls.first | – | – | 128 | |
| calls.first_worst | – | – | 143 | |
| calls.move | – | – | 8.36 | |
| calls.move_worst | – | – | 22.1 | |
| calls.refused | – | – | 0.34 | |
| calls.refused_worst | – | – | 0.54 | |
| calls.undo | – | – | 5.46 | |
| calls.undo_worst | – | – | 8.01 | |
| calls.wire | – | – | 6.84 | |
| calls.wire_worst | – | – | 10.8 | |
