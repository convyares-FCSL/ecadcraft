Historical record (2026-12-27). Not current; see [developer/guards.md](../../../developer/guards.md), [developer/commands.md](../../../developer/commands.md).

# A licence check on every dependency

Roadmap rows: TOOL-6.

1. `cargo xtask licences` reads `cargo metadata --locked --offline` and checks every package that goes into the shipped programs, and apart from them those used only to build or test, for every platform we ship (Linux, Windows). No new dependency and no new tool to install. Each licence expression is read properly: `A OR B` needs one that is allowed, `A AND B` needs both, `WITH` exceptions by name.
2. The allowed list is a short file in the repository: MIT, Apache-2.0, BSD, ISC, Zlib, Unicode, CC0, BSL-1.0 and the like, each only if a package needs it. Anything else (MPL-2.0 is known: `option-ext`) is an exception by package name with its reason, and stands in the list as **waiting for the owner's yes**: do not decide it. A package with no licence, or an unknown one, fails and names who brings it in. GPL, LGPL, AGPL always fail.
3. Fonts, icons and other copied things: check that each one in ATTRIBUTION.md has its notice file, if a check does not do so already.
4. Tests on made-up metadata for each case above. Run on the real workspace.
