Historical record (2026-12-27). Not current; see [user/recovery.md](../../../user/recovery.md), [reference/benchmarks.md](../../../reference/benchmarks.md).

# Why undo and redo after a power cut took 90 s

Roadmap rows: FIL-48.

The row: "Undoing and redoing over a thousand steps after a power cut is as quick as it was. The test undo_and_redo_across_the_stack_cap_after_a_power_cut (crates/ecad-file, container::recovery) takes 90 s, also alone, and took about 10 s on 24 and 25 December."

1. Find the cause, not a guess: which commit, and which part (a profile with perf or timers). Did the test itself change?
2. Say what it means for a PERSON: does undo, redo, opening or recovering a real project take longer, and by how much? Measure one undo and one redo on the large project now and at the good commit.
3. Mend the cause in the product if it is there. Never by weakening the test, skipping it or making it smaller. If it is only the test's own set-up (debug build, a check on every step), say so and make the set-up quicker without testing less.
4. While there: list the ten slowest tests of ecad-file and ecad-engine with one line each on why, no mending.
