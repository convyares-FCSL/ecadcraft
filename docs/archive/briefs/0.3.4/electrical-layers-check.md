Historical record (2026-12-30). Not current; see [developer/guards.md](../../../developer/guards.md), [design/electrical-modules.md](../../../design/electrical-modules.md).

# The check on the layers of the electrical crate, then the words

Roadmap rows: TOOL-51.

1. **The check** in `cargo xtask layers`, in a file of its own, with the table of layers, today's list and its length, and tests that show it fails for a later layer, for a file with no layer, for an entry nobody needs and for a longer list. It must add no more than a few seconds to `cargo xtask layers`. It reads sources only and builds nothing. What it can't see is said in its module text and in `docs/developer/guards.md`.
2. **Words**: the moves of step 2, only moves. Paths used by other crates stay as they are through a `pub use` inside the crate. Show that nothing but places changed (`git diff --color-moved` or a count of lines that are neither moved nor a path). The list gets shorter by what the plan says.
If the compiler shows that the plan is wrong somewhere, mend the plan's text in the same commit.
