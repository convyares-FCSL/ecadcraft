## Wires

- A new wire keeps clear of the page: it never runs along another wire or through a symbol, and goes round what is in its way with as few corners as it can.
- A wire leaves a connection point straight out; where a wire already leaves it that way, the new one joins that wire a step out with a junction.
- `connectpoints` without `via` takes the same run.
- The first wire to land on a continuation arrow that points at it turns the arrow to face away, so the wire comes straight onto it; an arrow already wired or turned by hand keeps its direction.
- `connectpoints` reaches a terminal across its row, on the top or bottom facing the other end, never along the row.
