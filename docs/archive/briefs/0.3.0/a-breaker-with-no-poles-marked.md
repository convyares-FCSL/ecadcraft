Historical record (2026-12-26). Not current; see [user/checks.md](../../../user/checks.md), [design/saving.md](../../../design/saving.md).

# A breaker with no poles marked is never silent

Roadmap rows: FIL-44, CHK-25.

1. After CHK-28 a protective device whose points have no `role` protects nothing: a breaker placed before it, and one drawn from a person's OWN symbol. That must never be silent.
 - A symbol that is a protective device says which points are its poles when it is made or embedded (the symbol builder asks, with the usual pairs offered); placing takes them from the symbol.
 - A placed one without: where its embedded symbol gives the roles, take them from there when they are read (nothing stored, no old-file code beyond this one lookup). Where nothing gives them, a check row, an error: "-F01 has no poles marked: ECAD can't tell what it protects", with a fix
   button that offers the pairs and a Help topic. Test: a breaker with no roles, and one from an own symbol, is protected or reported, never neither.
2. FIL-44, as its row says (crates/ecad-store/src/db.rs, `unread`). A reader that already holds a view may open another while a save waits (else it deadlocks); a new reader waits. Test it with readers that never pause: the save lands in well under a second.
3. Three checks that don't match good practice: (a) two DC lines of one voltage joined by an arrow's name, a bar or a wire: the same row and severity each way; (b) "Colour code not defined" says what it means, more than two colours, or the check does what its name says: choose; (c) a supply
   of a negative voltage (-10 V, -15 V) isn't "reversed" when its output is marked negative.
   And motor_figures.rs uses the trace of CHK-31 past a soft starter.
