Historical record (2026-12-27). Not current; see [design/ui.md](../../../design/ui.md), [reference/tokens.md](../../../reference/tokens.md).

# Three themes on paper

Roadmap rows: UI-1.

Row: "Three themes done properly, every colour from the theme, each checked in light, dark and full dark". The owner agrees a look from pictures before it is built.

1. **What there is.** How a colour gets on the screen today: the theme's colours, and every colour written straight into code (count them per crate, list the worst). Where light or dark fails today: words that can't be read, greys that vanish, a picked row, warnings, the page's own paper colour and the wire colours on it.
2. **The proposal.** Three themes: light, dark (today's blue-grey) and full dark (near black). The same roles in each (background, panel, raised, line, text, quiet text, accent, picked, good, warning, error), each with its value. The page: paper white in light; in dark and full dark, white paper or dark paper, as the person sets it. Print and PDF never change with the theme.
   Contrast worked out, not judged by eye: text at least 4.5 to 1, large text and lines that carry meaning 3 to 1, for every pair of roles that meet; a small table. Wire and potential colours stay the colours the person set.
   Pictures of the proposal of the same screens, all three themes, from a throwaway view or a patched colour table; never committed.
3. **What it costs:** which files, how many written-in colours go, and the guard that keeps new ones out (a lint or a test that counts).
4. **At most five questions for the owner**, each with your recommendation: for example does Auto follow the computer's setting, which accent, white or dark paper to begin with in full dark.
Independent design only: no other product's palette is copied.
