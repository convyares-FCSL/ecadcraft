Historical record (2026-12-27). Not current; see [reference/file-format.md](../../../reference/file-format.md).

# The project's own compact form

Roadmap rows: FIL-5.

It is slice 2 of [the compact project file](the-compact-file-built.md).
**Slice 2 only:** steps, snapshot chunks and the recovery journal in the own form, about 17 MB for the large project.
Settled since the first brief:

- **The format version goes from 14 to 15.** Wave 7 (14, records in JSON) is on its way into dev, and files made with it are refused by name, not read wrongly.
- **FIL-6** (snapshots kept apart from the program's own types) touches the same code. Do it here only if the own form gives it almost for nothing. If not, the
  owner decides on it, from what it would still give a person and what it costs.
- Readable in the inspector must go on showing every record as JSON, for every op: it may not break between slice 2 and slice 3. Sizes and papers beyond the format page are slice 3.
