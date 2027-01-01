Historical record (2026-12-28). Not current; see [developer/architecture.md](../../../developer/architecture.md), [developer/testing.md](../../../developer/testing.md).

# The code follow-ups

Roadmap rows: TOOL-5.

First find out what is still open, by reading the code, and list it with one line of proof each. A quick search found no `Result<_, String>` in the src of ecad-model, ecad-store, ecad-file, ecad-electrical,
ecad-engine and ecad-app; ecad-canvas, ecad-widgets, ecad-drawing-style, apps/ and tools/ were not searched, nor other shapes of an untyped error. Then do what is open:

1. Typed errors in every crate: only where a caller loses something it needs. Words a person sees stay word for word.
2. The crates kept apart: DECIDED 28 Dec: `definition_hash` stays in ecad-file (the move gives ecad-model two dependencies and ecad-electrical would still use ecad-file). Only take it off the list in the brief, with that reason.
3. The seed of a new branch is passed in, not taken inside `create_branch`.
4. The agent server's window tests free their window; the wheel's screenshot helper runs again.
5. The cable reference end of the tests, only if a command that draws a cable on two pages exists today; if not, leave it in the list.
