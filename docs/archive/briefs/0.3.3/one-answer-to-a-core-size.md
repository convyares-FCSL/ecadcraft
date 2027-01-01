Historical record (2026-12-30). Not current; see [design/cables.md](../../../design/cables.md), [design/wires.md](../../../design/wires.md).

# One answer to what size a core is

Cores can have a size of their own since WIR-104. The points below were seen by reading the code and not tested. For each: a test that shows it first. If it is no fault, say so and leave it.

1. **Rating and volt drop** take the cable type's size before the cable's own cores; `docs/design/wires.md` says the core's own comes first. The core's own size wins in every calculation, check, list and label, through ONE function that all of them call. Name the places that had a way of their own.
2. **A core taken from a cable** such as `4G1.5` seems to lose the size of the cable. Taking a core away changes nothing on the others.
3. **A cable with no type** whose cores have names (`BN, BK, GY`), or pairs beside single cores, is rated when its sizes and what loads it are known. What is missing is named, never guessed.
4. **One size typed for the whole cable.** With `4G2.5+2x1.5` in the box Cores, typing `6G4` today leaves `4G4+2x1.5`. A person who types the whole cable means the whole cable: every core gets 4 mm². Look at the test that holds today's way: if it is about a cable TYPE set on a cable whose core has its own size, that stays as it is and only the typed box changes; if it is about this box, change the test.
5. **The refusal** of what cannot be read in that box: in German and French too, and readable in the narrow panel (the whole sentence on a second line or in the hint on hover, as the panel does elsewhere).

- Nothing new stored. Two sizes in a cable TYPE is not in it (that comes with the storage work).
