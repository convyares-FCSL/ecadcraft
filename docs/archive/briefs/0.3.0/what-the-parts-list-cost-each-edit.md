Historical record (2026-12-27). Not current; see [design/views.md](../../../design/views.md), [reference/benchmarks.md](../../../reference/benchmarks.md).

# What the parts list cost each edit

Roadmap rows: CHK-39.

1. Since REP-10 step 4 (commit f772e321b, against its parent) one edit on the large project takes 2 to 4 ms more: one device 9.6-9.9 -> 12.2-14.3 ms, one item added 9.1-10.4 -> 13.5-14.0. Find what is worked out again on an edit that touches no part (count the calls, don't guess), and make it work out only what changed or only when it is read. A command is the edit and its record; lists follow after. The same for the wire, cable and other reports if the cause is shared. Guard it by counting work, never by a clock.
2. CHK-39: a thousand breakers or more in true series: the sums go down one level each and the program stops. Work it out without going down a level for each (a list of what is left to do), the same answers as now. A test with 5,000.
