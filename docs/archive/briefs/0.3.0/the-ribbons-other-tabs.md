Historical record (2026-12-27). Not current; see [design/ui.md](../../../design/ui.md), [user/workspace.md](../../../user/workspace.md).

# The ribbon's other tabs

Roadmap rows: UI-31, UI-14.

The owner has agreed (27 December): 1 the Jumper bars tab goes; 2 Split stands only on View; 3 Peak is called Inrush; 4 the rarely used buttons of Terminals > Strips and Panels > Layout go into the panel under their group, as the paper's tables say.
Build the paper's tables as they stand, with these calls of the overseer:

- One order on every list: Rows, Go to, the tab's own, Show, Data, Report. The same button stands in the same place.
- Buttons that can never be pressed on their tab come off (the paper's last table).
- "Its manager" becomes **Open its list**; Parts list's "Item" becomes **Add item**.
- Library > Parts stays empty until SYM-10.
- Draw > Check keeps Loads and Heat.
- Jumper bars: everything the tab did is still reached from Strips; a saved workspace that names the tab opens on Strips. No old names left in code, tests, guides or translations.

- Nothing about how a drawing tool works changes: that is a round of its own after 0.3.0.
Tests say which command stands on which tab, not where its pixels are.
**Added after the guides got their pictures:**

- The guides name the window as it is. `docs/user/quick-start.md` still tells of a tool strip on the left, of workspaces Draw / Project / Library / Release, and of a Standards menu; look for the same in every guide (`grep` for tool strip, Inspector, Book, and each button and tab this job moves or renames). Do every step of Quick start in the app as a person would (headless), and write down what is really there. Do not describe how drawing tools ought to work: only what they do now.
