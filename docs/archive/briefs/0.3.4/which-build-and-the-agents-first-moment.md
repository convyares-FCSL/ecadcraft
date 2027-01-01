Historical record (2026-12-30). Not current; see [agents/mcp.md](../../../agents/mcp.md), [developer/build.md](../../../developer/build.md).

# Which build, and the agent's first moment

1. **TOOL-47**: an agent that connects in the first moment after a window opens is let in; token files that no running window owns are cleared by the next window of that port and by any start of the app. A file of a window that still runs is never touched, also when its process number was used again by another program. A failing test first. The token's rights on disk (its owner only) stay as they are.
2. **TOOL-46**: `ecad-mcp --version` says which build it is, as **About** does. One way to get it for both programs.
3. **TOOL-65**: find why the test sometimes takes another project for the newest. If the program can open the wrong project at the start, mend the program; if only the test is loose, mend the test. Prove the cause with a test that fails each time before.

4. **`cargo xtask test-changed` on Windows** failed when xtask itself had changed, since a program can't replace itself while it runs. It was to be mended in a way that works on Linux and Windows.
