Historical record (2026-12-31). Not current; see [design/electrical-modules.md](../../../design/electrical-modules.md).

# The library's things in their own files, and four changes

Roadmap rows: TOOL-51.

1. **Step 3**, moves only, one commit for each feature. Paths used by other crates stay through a `pub use`. Show that only places changed, and how far the list gets.
2. **Step 4**, the four changes, one commit each, each with a test that holds what the program does now: written first, passing before and after. The two about the kept list of checks are measured before and after on the large sample (an edit, and the list opened).
3. The plan's part "What needs the owner's word" is settled: yes to the crate `ecad-library`, and to a feature's folder in both crates. Say it as a decision in the plan and in `docs/design/decisions.md` and `layout.md`; the crate itself is step 7, not this job.
