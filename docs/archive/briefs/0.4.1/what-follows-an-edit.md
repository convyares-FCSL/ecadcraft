Historical record (2027-01-01). Not current; see [design/views.md](../../../design/views.md), [reference/benchmarks.md](../../../reference/benchmarks.md).

# What follows an edit costs what changed

Roadmap rows: TOOL-72.

**Found:** `ecad-bench --power` on the large project with supplies (`tools/ecad-bench/src/power.rs`, `placed`) gives about 1,485 ms for a lamp placed and as much for one value of it changed, each with `catch_up`. The commit alone is well under 1 ms. Another measure (PLC edit, large project) gave 300 to 370 ms for the catch-up. It was so before TOOL-70.

1. **Measure where it goes:** by part of the catch-up (each view and check), for one value changed, one symbol placed, one PLC edit; on the medium and the large project, so that one sees what grows with the project and what with the edit. Say whether the window waits for it or it runs beside (`catch_up`, who calls it, on which thread): that is what a person feels.
2. **Mend what is worked out again though nothing in it changed.** The rule of the house: an edit works out the changed rows only; cost grows with what changed, at worst in step with the project, never faster. Use the views' own notes and the kept models that exist (`docs/design/views.md`); no second way of keeping, no timer, no skipping a check.
3. The kept answer equals the one from scratch: the existing tests hold it, and each part you mend gets a case in them. And a test that counts the work (not milliseconds) after one edit, so that it does not come back.
