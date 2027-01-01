Historical record (2026-12-30). Not current; see [user/panels.md](../../../user/panels.md), [user/plc.md](../../../user/plc.md).

# Three loose ends: Manage's lists, PLC marks, and two tests

Roadmap rows: CHK-64, TOOL-60.

1. **Manage's lists follow the setting.** In Panels ▸ Manage the lists Enclosures and Contents scroll whatever Settings ▸ Appearance ▸ Long lists says. The owner keeps Pages as the default, and no list is an exception: take out the switch made for these two, in the app, the guides and the row PAN-42. What was gained stays: Contents takes the room that is left (at least eight rows at 1920x1080 with the demo), Enclosures is as tall as its rows, five at most. With Pages, both show whole rows and the page bar only when there are more rows than fit.
   While there: a row picked from elsewhere (Go to, a check, a search, a command) turns its list to the page the row is on, in every list. If one does not, mend it in the shared table.
2. **CHK-64** as its row in `docs/roadmap.md` says: a PLC channel's red square and the count in `plcnodes` read the rows of Checks.
3. **TOOL-60.** The two tests of `window::bridge` in `ecad-mcp` that fail now and then. First find out whether the program can lose an answer or keep a window alive; if so mend that. If only the test is at fault, it waits for what it checks, with a limit, instead of looking once. Never loosen it. Run each 30 times with the machine busy and give the counts.
- Nothing new stored.
