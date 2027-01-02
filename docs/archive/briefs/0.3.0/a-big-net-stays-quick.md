Historical record (2026-12-25). Not current; see [design/nets.md](../../../design/nets.md), [reference/benchmarks.md](../../../reference/benchmarks.md).

# A big net must not make an edit slow

Roadmap rows: WIR-72.

Measured (release, one wire drawn off the net): 4.6 / 14.8 / 52.9 / 118 ms with 50 / 100 / 200 / 300 terminals landed on one 0V net; unwired 1.7 to 9.6.
Cause, sampled: `project_page_kept` in the page redraw reads the whole net again for every route and label on it. `cables_drawn`/`cables_on_page` -> `wire_of_route`
(25 of 58 samples); `labels_measured` -> `wire_number` -> `units` -> `split_at_terminals` (8+); `style_routes`/`colour_routes` -> `wires_of_route` (6); and
`neighbours` in `wire_order` during the edit (about 5).
Mend: work out a net's wires once per redraw (and once per edit) and look the rest up in it. Kept for that one redraw only: no new store that has to be kept up to date.
Guard: a test that counts net readings (or steps) on two small projects, one twice the other, and fails on more than about twice the work. No clock.
