Historical record (2026-12-27). Not current; see [design/ui.md](../../../design/ui.md), [user/reports.md](../../../user/reports.md).

# No dead buttons

Roadmap rows: UI-2.

The owner has said yes to all of this.
**The rule:** a control that is not built is not shown. Its roadmap row brings it back when it is built. Nothing on the ribbon, Home, the left panels, a wheel or the title bar is greyed with "comes later". A control greyed because it does not apply just now (nothing picked, the wrong page) stays greyed with its reason: that is not a dead button.

1. **Take off the ribbon** (commands/ribbon.rs, `off(...)`): Terminals > Import (TER-43 stays, 0.5.0); Parts list > On the sheet (for good: Add to project does it); Editors > Detach, New window (UI-4); Panels > 3D > Send, Open 3D (PAN-18); Library > Open .ecadlib (SYM-4); Library > Parts > Part; the greyed + at the end of the tabs (UI-25). A group or tab left empty goes too, unless it still shows something useful.
2. **Look for the rest**: `not_in_release`, `Run::Off`, `App::Coming`, `Keeping::Coming`, home.rs, left.rs. The same rule. When nothing uses the "not built" machinery any more, delete it (with its words in the three languages), and let a test hold the rule: no ribbon entry without something it runs.
3. **Build Row of this line**: on a report page in the book, pointing at a line lights it, a click picks it, and Row of this line (ribbon, and the page's wheel or right-click, whichever that page has now) opens the report's list at that very row, picked and scrolled into view. A double-click on the line does the same. The line must know its row from what the report was made of, never by matching text. A line with no row of its own (a heading, a total) is not picked. Works for every report page that has a list; name in your report any that has none. Look at how REP rows and 'Its manager' do it; use the one list-and-page mechanism there is.
Tests on a page of the demo: pick a line on two different reports and land on the right row; the no-dead-button test.
