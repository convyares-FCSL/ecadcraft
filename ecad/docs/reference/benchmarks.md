# Speed: the recorded figures

How fast each release does each step, by version. The figures here are the targets: nobody makes one up, and
`cargo xtask bench-gate` holds a new build against them. A figure higher than the list stands only when the value it brings
is written down on its row and the owner has said yes.

## What is measured

Two generated projects, **medium** (100 pages, 1,000 devices, 5,000 wires, 500 cables) and **large** (500 pages, 5,000
devices, 25,000 wires, 2,500 cables), each with a long history of changes (`churned`). Times are in ms.

- **The steps by themselves**, without the program around them: an edit with its page drawn again, a page opened, a list
  worked out, a merge. The median of 5 runs. What each name times is in the documentation of `dev/ecad-bench/src/`, in the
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
cargo xtask bench-gate windows-pc --results <file.json>  # compares a run made before (ecad/target/bench/)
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
