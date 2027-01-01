Historical record (2026-12-26). Not current; see [user/checks.md](../../../user/checks.md), [user/circuits.md](../../../user/circuits.md).

# The return is sized as its line is

Roadmap rows: CHK-32, CHK-33, CHK-36.

CHK-32, agreed by the owner: a 0 V or neutral wire too thin for its circuit gets the same row as the line's.
 - A return of one circuit is sized for that circuit's protective device. A return several circuits share is sized for their SUM, and the row names them. The ceiling is what the supply can give: its rated output current (typed or worked out), so a 10 A supply never asks for a 40 A return.
   No ceiling known: the sum, and the row says so.
 - The same trace as the line's (circuits/upstream.rs), walked from the load back to the supply's own return point; the DC supply exception holds as it does for the line. Three-phase with a neutral: the neutral is sized as the largest line and no more is claimed (CHK-4 is balance); say so in the topic.
   An earth is never a return. A 0 V that is also bonded to earth stays a return.
 - A test on the demo first: 1.5 mm2 out and 0.75 mm2 back on 16 A gives one row today for neither, then one for the return. Another: four 6 A circuits on one 0 V of a 10 A supply is sized for 10 A.
 - O(n) over the net, never a walk for each load: time it on the large project. Checks run after the edit, changed rows only. Turned off and ignored like any other. Help topic with both examples worked, guide, settings. CHK-29's volt drop there and back uses the return's own size where it has one: see that it does.

Before those two, small, one commit: **Help's search puts the page about a word first.** With every check's topic in, "enclosure" lists so many of them that the Panel layout guide falls below the rows on show, and the test was changed to look for "cut-out" (tests/all/shell/home.rs). Order the finds: a guide with the word in its title, then guides with it in their text, then the checks' topics. Put "enclosure" back in the test, unchanged from before.
