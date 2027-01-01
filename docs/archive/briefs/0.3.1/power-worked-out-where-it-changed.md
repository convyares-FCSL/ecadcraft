Historical record (2026-12-29). Not current; see [design/checks.md](../../../design/checks.md).

# Power worked out only where it changed

Roadmap rows: CHK-40.

An edit works out power and currents only for the circuits it reaches: the device or wire changed, what feeds it and what it feeds. A device that feeds and draws nothing works out none.

- First a test that counts the devices worked out for one edit, on a project of 40 and one of 400: it fails now, and holds the count the same after. No clock in a test.
- What is kept must equal a full working-out: a test makes many random edits and undoes, and compares both after each.
- The benchmark (`tools/ecad-bench`) times placing and changing a device, one that draws current and one that does not.
- A command is the edit and its record; this follows after it, for what changed.
