Historical record (2026-12-26). Not current; see [user/checks.md](../../../user/checks.md), [user/power.md](../../../user/power.md).

# A wire between two cabinets, breakers in a row, and a DC motor

Roadmap rows: CHK-38, CHK-37, CHK-34, CHK-15.

1. CHK-38: breakers fed one from the next: 0.11 s for 500, 0.5 s for 1000, 2.2 s for 2000. That is n squared and is never accepted. Find the walk that is made again for each breaker, make it once, and hold it with a test that counts the work done (steps, not seconds) at two sizes. Then time 500, 1000 and 2000 again and give the figures. Look at the neighbours for the same fault: load_drop, returns, load_tree.
2. CHK-37 (owner: "you should not really use wires between cabinets, that's the job for cables"): a wire whose two ends are in two cabinets and that is in no cable is a row in Checks, a warning. The row names the wire, both ends with their cabinets, and what to do (put it in a cable, or correct a location).
   A cabinet: the location with an enclosure, found upwards from the device's own, so a door and a mounting plate are their cabinet's; read how Heat and the roll-up find it and use the same one. An end with no location, or whose locations have no enclosure anywhere above, is not judged by guesswork: say in the topic what is left out. Wires on a busbar or a connector that joins two bays: see what the demo and the starter project give; a row there that is wrong is worse than none.
   Turned off and ignored like any other. Help topic with a worked example. O(n) over the wires, changed rows only.
3. CHK-34: a DC motor is a type of its own: symbol library data and the device type's fields as the AC motor's are (rated voltage, current, power), its protection and heat worked out as DC, and no warning for being on DC. An AC motor on DC still gets the warning. Custom stays offered; a blank field asks for nothing.
4. CHK-15: read the row and the code; build what is missing (kind of a potential: DC with its signed voltage, AC with its line, or earth; filled in from the name and free to change; + on a higher voltage than -; blank not checked). Say in the row what was there already. Keep the words of docs/reference/glossary.md.
5. Small, one commit: DEV-79 (the logo in the every-setting test). DEV-81: find out why Checks answered no row once in three runs; a wait that is too short in the test is a mend, a row that can be lost in the app is a fault: mend that one with a test. The glossary's Capacity: "what a conductor can carry, or a source can give", since the rating tables use it so. The Panels list's heat column reads "Heat load (%)", in the glossary too, French and German as drafts.
Tests: failing first where a fault is mended. The areas touched; ALL of ecad-app once at the end.
