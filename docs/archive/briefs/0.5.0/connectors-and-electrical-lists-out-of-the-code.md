Historical record (2027-01-01). Not current; see [design/library-file.md](../../../design/library-file.md).

# Connectors, colours, supplies and the electrical lists out of the code

Roadmap rows: SYM-37.

1. **The TOML files left in the program:** connector families (41), usual supplies (9), core schemes (4), wire types (1), points of each slot wiring (7), conductor colours (14) with the colours they are drawn in and those offered first. Each a row or a file of ISO or of the base as chapters 3 and 5 say, read by the one reader; the old files and their `include_str!` go.
2. **The electrical lists in code:** tag letters of cables and busbars, the potentials of a new project, supplies offered for a simulation, names read as a phase, neutral or earth (one list, not two), wire sizes offered, what stands between terminals and what a strip buys, the length of a jumper bar, at how many times its rating a device trips, and what is taken when nothing is said. Before each: is it a value a library would want other, or a rule the program is written for? A rule stays, with its reason in chapter 12's second table. Don't force one in.
3. Checks on or off for each standard: not now, it needs step 5.
4. Nothing a person or a project sees changes: first a record of every one as it is now, held by a test that passes before and after. Old projects open the same; no record version moves.
5. The checker names a wrong one with file and line (an unknown colour, a family with no pins, a supply with a wrong voltage), and it stops the build or a test. **No build script above `ecad-iso`**: it compiled `ecad-electrical` twice and was taken out; a test checks what only the crates above know.
