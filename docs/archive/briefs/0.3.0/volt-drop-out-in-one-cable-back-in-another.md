Historical record (2026-12-25). Not current; see [user/cables.md](../../../user/cables.md), [user/circuits.md](../../../user/circuits.md).

# Volt drop out in one cable and back in another, and a cable type typed

Roadmap rows: WIR-74, WIR-29.

WIR-74: in the drop from the supply (ecad-electrical/src/circuits/from_supply.rs), a line that goes out in one cable and comes back in another counts one way of each; today each counts its own there and
 back. Say in the test's comment how the figure is worked by hand. The cases to hold: out and back in one cable (once: right today), out, back and out again (twice: right today), out in W1 and back
 in W2 (half of each), a three-phase cable (each time passed: right today). A cable's own two-wire figure does not change.
WIR-29: a cable has one type, picked or made from what you type. The Cables table refuses a type name it does not know; it should offer to make the type, with the name filled in, and set it on the
 cable when it is made, as the type field in Properties does. Typing the name of an existing type in other case or spacing finds that type. Esc or a click elsewhere leaves the cable as it was. Look
 first at how Properties and the wire type field do it and use the same component. Works by keyboard.
