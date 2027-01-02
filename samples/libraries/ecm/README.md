# ECM

The library of a manufacturer that does not exist, as a source folder. Every part, number and figure in it is made up; nothing comes from a real
manufacturer. The samples draw with its parts, the lessons teach with them, and the program's own tests use them. It also shows how a
manufacturer's library is written: [Libraries](../../../library/README.md) has every file and column.

- `parts/`: a row for each part, with what it is, its ratings, contacts, size, mounting and hole, what is bought with it and what fits it.
- `cables.csv`: its two cables, with their cores, colours and diameter. Type a number in a cable's **Manufacturer Part No**.
- `part_terminals/`: each terminal, the point of the symbol it is, and where it is on the front.
- The symbols are those of the project's standard (`standard:coil`), so the library has none of its own.

Check it, or make the library file of it:

```
cargo run -p ecad-mcp --bin ecad-mcp -- --check-library samples/libraries/ecm
cargo run -p ecad-mcp --bin ecad-mcp -- --build-library samples/libraries/ecm ecm.ecadlib
```

Open the file in **Library ▸ Libraries**.
