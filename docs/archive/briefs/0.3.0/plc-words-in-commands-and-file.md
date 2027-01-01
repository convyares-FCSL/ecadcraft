Historical record (2026-12-25). Not current; see [design/plc.md](../../../design/plc.md), [reference/glossary.md](../../../reference/glossary.md).

# The PLC words in commands, keys and the file

Roadmap rows: PLC-18.

docs/design/plc.md is the definition, all of it settled by the owner: read it first. A node is a collection of slots; a slot is what stands in it, a CPU or coupler included; what a slot
is, is its `plc_type`; a channel has a PLC variable. Everything a person reads already says so. Now command names, their keys and answers, the file's keys and Rust names say it too:
rack -> node, card -> slot, function (where it means what a slot is) -> plc_type, tag (where it means the program's variable) -> the PLC variable's key.
A device's own tag stays `tag`. A structure's function stays `function`. A SIM or memory card is not a slot.
Only names change: how a CPU is kept, and any new behaviour in plc.md that is not built yet, is not this item.
No aliases, no old keys read.
The guards that refuse old words (such as field_names.rs) get the new pairs, so the old ones cannot come back.
