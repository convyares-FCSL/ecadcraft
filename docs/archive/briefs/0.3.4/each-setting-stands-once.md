Historical record (2026-12-30). Not current; see [design/defaults.md](../../../design/defaults.md), [user/workspace.md](../../../user/workspace.md).

# What does nothing goes, and each setting stands once

Roadmap rows: SET-13.

1. Take out `plc.references.table`, `print.continuation_numbers` and `print.missing_mark`, each after you have made sure yourself that nothing reads it (macros and generated names too). A test that fails when a default has no reader: it must see the ones read through a function or a macro, and say which default it means.
2. The settings that stand twice on one page stand once: the four of the row, and the eight on Text styles.
