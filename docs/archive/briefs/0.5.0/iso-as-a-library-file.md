Historical record (2027-01-01). Not current; see [design/library-file.md](../../../design/library-file.md), [user/library.md](../../../user/library.md).

# ISO in the program as a real library file

Roadmap rows: SYM-4, SYM-37.

The owner decided: ISO is laid out in the app as if it were any `.ecadlib`, opened by the same code, with no path of its own.

1. `ecad-iso` as chapter 6 has it: builds `library/iso` into a real library file at build time, by the same Build as the command, and holds its bytes. A mistake in the source stops the build and names the file.
2. The program reads its symbols from that file by the reader of any library: list, letters, one symbol when it is wanted, kept after. The table `ISO` and its maker in `build.rs` go, and nothing else makes a second path. What `ecad-electrical` decides while it compiles from the table today (a row for each key it knows) becomes a test that fails as clearly.
3. Nothing a project holds changes: the record of all 170 (number, version, hash, name, letter, points: `symbols/iso.txt`) passes untouched. The library's own ID stays.
4. Nothing is read at the program's start that is not needed for its first picture. Time, before and after, release build, at least 20 readings each, median and worst: start to the first picture as far as it can be taken here (the start-up marks), first list of symbols, first placing, later placings. Expected: 2 ms for the list, 0.1 ms a symbol.
5. A library file that can't be read in the program is a failed test, never a panic in front of a person.
