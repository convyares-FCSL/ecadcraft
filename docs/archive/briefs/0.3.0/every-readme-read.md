Historical record (2026-12-28). Not current; see [README.md](../../../README.md).

# Every README read and brought up to date

Roadmap rows: TOOL-4.

The repository is public.
All 36: `git ls-files '*README.md'`. Read each once against what is there today, then correct it.

1. **The main README** is for an electrical engineer who has never seen ECAD: what it does, what it does not do yet, how to try it, on Windows and Linux. Say nothing that is not built. 0.3.0 is not released: do not say it is,
   nor that there is a download. Since the last pass: one top bar on both systems, Home, themes, a cabinet's sides and the SolidCraft link, comb busbars, device shapes, trunking types, the smaller file and its `.ecadproj` ending.
2. **Each crate, app and tool:** purpose, contents, what it must not depend on, how to test: check each named module, type, command and link against the code; take out what is gone; add what is missing, in one line each.
   Short is better: no history, no praise, no list the code already gives.
3. **Folder pages** (`docs/`, `docs/user/whats-new/`, `licenses/`, `tests/`, `examples/`, `assets/`): every file listed that has to be, nothing listed that is gone.
4. **Diagrams:** where the main README or `crates/README.md` explains how the parts fit together and has no diagram or an old one, a Mermaid diagram that matches the crates' real dependencies (`cargo metadata`), small enough to read.
