# The symbol builder and smart symbols

How a person draws a symbol, and how one symbol stands for many sizes of the same thing. The code is in `crates/ecad-app/src/library`.

## Three sides

A symbol has three sides, picked at the top of the builder: **Symbol**, **Panel** and **How it works**. A plain symbol needs the first only,
and nothing of the other two is asked of it.

| Side | What it holds | Where it is kept |
| --- | --- | --- |
| Symbol | The drawing, its connection points and texts, and the smart options | The symbol |
| Panel | How it mounts, its real size, and where each terminal is | The draft alone |
| How it works | What it is in a circuit, its positions, and where each contact closes | The symbol, as its [behaviour](behaviour.md) |

## Smart options

They stand at the right of Symbol, each a button until it is added. A symbol with none is drawn as it always was.

**Contacts** are ready drawn. Each is open or closed at rest, and its numbers follow from that and from its place: `13 14`, `23 24`, or `11 12`, `21 22`.
Contacts are a list: one is added at the end and taken away from the end, never from the middle. The link between them draws itself.

**Repeat** draws a part of the person's own drawing many times. What a line, a text or a connection point does is one of these:

| It | When there are more |
| --- | --- |
| is drawn once | It stays as it is. This is what every part does until something else is picked |
| Repeats | Drawn again for each, one spacing further on |
| Between | Drawn from each to the next; not at all when there is only one |
| Stretches | Its far side moves out: a box or a busbar that grows |
| Goes to the end | Moves out by as much as was added |

With it go the direction (across or down), the spacing, how many there may be (`1-12`, or only `9, 15, 25`), how many it starts with, and how its
terminals are numbered: counting on, by tens (`13`, `23`), with a number behind (`L1`, `L2`), or all alike. What joins one to the next, and a box round
them, are found by the program when Repeat is added, and a person changes what is wrong.

**A terminal is known by its place, never by its printed number.** Its key is made of the key it was drawn with and which one of the repeats it is in, so a wire stays on
its terminal when more are added, and when a contact is changed from open to closed.

## Positions

Positions are part of How it works. They are said once, for the drawing and for the simulation. A person picks a position and clicks a contact, which closes or opens there;
no table is filled in. One position is at rest: pages and prints draw the symbol in that one. A contact clicked there becomes one that is closed at rest.

- A switch of two positions that springs back is a push button, and one that stays is a switch. One of three or more is a selector.
- A breaker has off, on and tripped; a coil and a sensor have at rest and worked. Their positions are fixed.
- The position at rest is stored as position 0, and the others follow in the order they stand in.

## What is not stored yet

A project keeps the symbol as it is drawn with the number it was saved with. That it is smart, and its panel side, are kept in the draft only, and
the builder says so. Changing the number of a placed symbol needs both in the file.
