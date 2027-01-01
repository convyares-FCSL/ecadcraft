Historical record (2026-12-27). Not current; see [design/ui.md](../../../design/ui.md), [reference/tokens.md](../../../reference/tokens.md), [user/workspace.md](../../../user/workspace.md).

# The three themes built

Roadmap rows: UI-1.

It follows [the three themes on paper](three-themes-on-paper.md).
The owner's answers: 1 Auto follows the computer, full dark only by choice: yes. 2 Dark starts with a white page, full dark with a dark one, each remembered: yes, and the choice is in the **bottom bar** (the page's colour is there today) as well as in Settings. 3 True white now; a cream page and high contrast come later as themes of their own (UI-37), so the tables must take a further theme as one more set of values, with no code beside it. 4 Outlined fields: yes. 5 One blue: yes.
Build:

1. One set of names, three sets of values. The boxes by the pointer take the window's colours; the 39 second colours go. The page's fixed grey goes.
2. The setting (Auto, Light, Dark, Full dark) in Settings, and quickly from the bottom bar beside the page's colour. Both show what is chosen; Auto says what it follows now, and changes with the computer while the app runs. If the window library can't tell on some system, say so in words and use light.
3. Fields and tick boxes outlined, the bar on a picked row, our own tick boxes in place of the plain ones.
4. What the pictures left wrong: dialogs, Settings and Home stand out in full dark; a switch that is off can be seen in light; cable cores can be seen on a dark page and in the dark cable view, still the colour the person set; the "Polar" box; plain buttons look like ours; the bottom bar says White, not Paper.
5. The guard: written-in colours fail `cargo xtask layers` in ecad-widgets and ecad-canvas too, but for the tables, and what it misses today. The contrast test runs over all three sets, lines included. No existing guard is loosened.
Print, PDF and DXF do not change: a test shows the same bytes, or the same drawing list, under each theme.
**Changed by the owner, 27 December (wins over step 2 and answer 2's place):** the bottom bar has ONE button, the theme, in place of the page's colour; its list holds Auto, Light, Dark, Full dark, and under a line White page / Dark page while a dark theme is on. The top right light/dark button stays and switches between the Default light and Default dark set in Settings; Auto follows the computer between the same two.
**Corrected by the owner, 27 December (wins over the lines above):** the switch has only Auto, Light, Dark, in the bottom bar and top right. Full dark is an extra like cream or high contrast: picked in Settings as the Dark theme (Light theme likewise), never in the bottom bar's list.
**FINAL, the owner, 27 December (wins over both notes above):** bottom bar: one button listing ALL themes (Auto, Light, Dark, Full dark, later ones), page colour under a line. Top right: light/dark only, between the default light and default dark set in Settings. Auto uses the same two defaults.
**And (owner):** no separate page colour. It belongs to the theme: Light white, Dark white, Full dark dark. The Paper/Dark choice is removed everywhere. Full dark is a theme like any other, no special case in code.
