Historical record (2027-01-01). Not current; see [design/library-file.md](../../../design/library-file.md), [design/defaults.md](../../../design/defaults.md).

# The default values and the terminal types out of the code

Roadmap rows: SYM-37.

1. **The 281 default values in TOML files** (`defaults/` of `ecad-electrical`, `ecad-model`, `ecad-drawing-style`) move to the library source: to ISO or to the neutral base, each where chapter 3 and 5 put it. If the base now has something in it, it becomes a library file in the program by the same way as ISO (chapter 6). The program reads every value from the library file by the one reader. The `include_str!` lists go; no second path stays. The kind, range and levels of a value stay in the code (chapter 12, "What stays").
2. **The 11 terminal types** (`TYPES`) become things of ISO, each a row or file as chapter 5 says, read by the same reader. What a rule is written for stays a word in the code.
3. Nothing a person or a project sees changes: first a record of every value and terminal type as it is now (as `iso.txt` is for symbols), held by a test that passes before and after. A project file made before opens the same. No record version moves: what a project stores of them is step 5.
4. The checker knows them: a value out of its range, an unknown key, a missing one and a terminal type with a wrong level are named with file and line, and stop the build.
5. Values are read all the time: as now, each is kept after its first read. Time start to first picture, first page drawn and first placing, before and after, release, 20 readings or more, median and worst. First placing has grown 5 ms with the file of symbols: look whether the two together can be read cheaper.
