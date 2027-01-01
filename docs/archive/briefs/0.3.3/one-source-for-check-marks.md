Historical record (2026-12-30). Not current; see [design/checks.md](../../../design/checks.md), [user/checks.md](../../../user/checks.md).

# The Checks column never says all is well when it is not

Roadmap rows: CHK-43.

Seen in Wiring ▸ Wires: a wire with no colour and no size has a green tick under **Checks**, while its own panel lists two checks ("No colour, and its wire type gives none", "No cross-section, ...") and the line over the list says "5 with a check".

1. A failing test first: for every kind of row that has the column, what the column says, what the row's panel lists under Checks, what the count over the list says and what Release ▸ Checks holds for that row are the same. Run it over the demo and over a project that has a row of each kind with a check.
2. Find every place with a source of its own (the wire list's own flags are one) and let all of them read the one the column reads. If a remark in a panel is no row in Checks, decide by `docs/design/checks.md`: either it becomes one, of the right severity and able to be ignored and turned off like the others, or the panel does not call it a check. Never two answers. A check that names many things in one row ("22 wires have no rating data") counts for each of them, as today's rule says, or the rule is written down.
3. A tick means: checked, and nothing found. A row that no check looks at has no tick.
- An edit still renews only the rows it reaches; keep the test that counts this. Nothing in a command itself runs a check.
