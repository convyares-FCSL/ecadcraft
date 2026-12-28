# Shared test files

**What it is.** Test files that more than one crate reads.

**What it is not.** No tests: each crate's own are in its `tests/all/`. A file only one crate reads stays with that crate.

## What is in it

- [`fixtures/plc/`](fixtures/plc/README.md): PLC tag tables, read by the tests of `ecad-engine` and `ecad-app`.

## What it may depend on

Nothing. Only tests read these files, never the programs.

## Test or change it

Every file is written for this project: no customer data and nothing exported from another product. Say what a new file holds
in the README beside it, and run the tests of the crates that read it.
