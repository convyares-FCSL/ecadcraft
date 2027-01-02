# 093: One safety relay symbol that is put together from blocks

**Status:** Draft. The requirements are the owner's (2027-01-01). Nothing is built. The questions at the end come first.

One symbol, not one for each type: a person picks the blocks (power, inputs, reset, feedback, outputs), and the drawing and the terminal
numbers follow. The PLC builder is the model: there a person picks what a card has, and its drawing and terminals follow. No maker is named. It also gives the expansion and the delayed expansion.

## The blocks

| Block | Choices | To start with | What is drawn |
| --- | --- | --- | --- |
| **Power** | none, DC, AC, AC/DC | DC | `A1` and `A2`, marked + and −, `~`, or `~/=`. None leaves them out |
| **Input** | none (bus), single, dual (2 NC), dual (NC and NO), OSSD, two-hand | dual (2 NC) | The terminals of that input. Bus draws a link at the side instead; two-hand adds a mark for both at once |
| **Reset** | none, auto, by hand on the press, by hand on the release | by hand on the release | The reset terminals. Auto is a closed loop; the two by hand show their edge (on the release is the monitored one) |
| **Feedback** | none, with the reset, its own | with the reset | Its own draws `Y1` and `Y2`; with the reset shares those terminals |
| **Safety contacts at once** (NO) | 0, 1, 2, 3, 4, 6, 8 | 3 | NO contacts, mechanically linked |
| **Delayed safety contacts** (NO) | 0 to 4 | 0 | The same, with the delay arc |
| **Delay** | off-delay, on-delay | off-delay | Which way the arc is |
| **Auxiliary contacts** | none, 1 NC, 2 NC, 1 NO, 1 NC and 1 NO | 1 NC | Set apart from the safety contacts |
| **Status outputs** (solid state) | none, 1, 2 | none | One terminal each, PNP |

## What is refused

1. No safety contact at all: at once and delayed together are 1 or more.
2. A delay with no delayed contact: the choice is hidden.
3. Feedback with the reset where there is no reset.

## Terminal numbers

Given by the blocks (EN 50005); a person can type over each.

| Use | Numbers |
| --- | --- |
| Power | `A1`, `A2` |
| Inputs | `S11`/`S12`, `S21`/`S22`; for OSSD `S12`, `S22` |
| Reset | `S33`/`S34`, or `S34`/`S35` |
| Feedback | `Y1`/`Y2` |
| Safety contacts at once | `13`/`14`, `23`/`24`, `33`/`34` … |
| Delayed safety contacts | `57`/`58`, `67`/`68`, `77`/`78` … |
| Auxiliary | After the safety contacts: NC `41`/`42`, `51`/`52`; NO ends in 3 and 4 |
| Status outputs | `Y32`, `Y35` |

## Drawing

- Every terminal is on the grid. The frame grows sideways with its contacts.
- From left to right: power; inputs, reset and feedback; the logic with `K1` and `K2`, and a timer or two-hand mark; safety contacts at once;
  delayed ones; auxiliary contacts and status outputs.
- Safety contacts have the bar of a mechanical link. A wider gap or a thin line sets the auxiliary ones apart.
- It is drawn whole in one frame, or as a head (power, inputs, reset, feedback, logic) with each contact placed by itself, joined by the tag.

## What it is tested with

| Relay | Power | Input | Reset | Feedback | Contacts |
| --- | --- | --- | --- | --- | --- |
| Emergency stop or guard | DC | dual (2 NC) | by hand on the release | with the reset | 3 at once, 1 NC |
| Expansion, wired | none | single | none | its own | 4 at once, 1 NC |
| Expansion, on the bus | none | none (bus) | none | none | 4 at once, 1 NC |
| Delayed expansion | DC | single | none | its own | 3 delayed (off-delay) |
| Two-hand | DC | two-hand | none | its own | 2 at once, 1 NC |

A large relay on the market, read from its front, asks for more than the blocks above can give:

- **7** safety contacts at once (`13`/`14` to `73`/`74`), which is not among the choices, and 2 NC after them (`81`/`82`, `91`/`92`).
- **A second pair for the supply,** `B1` and `B2` beside `A1` and `A2`, with `B2` and the earth on one terminal.
- **The same terminal twice:** `S11`, `S12` and `Y1` each stand there two times.
- **More names:** `S37`, `S52`, `Y30` and `Y31`.

## What stands in the way today

- A smart symbol has **one** thing that repeats ([how](../design/symbol-builder.md)). This needs several blocks that are chosen apart from each
  other, so what a placed symbol stores grows. That is a change of the stored form.
- In a simulation a safety relay needs a supply and one channel or more, so the two expansions without power can't be tried yet.

## The same for every device with contacts

The owner asks (2027-01-01) whether this goes further, for later: pick the **type** (push button, selector, relay and so on), then a row of
**contact positions**, each switched between NO, NC and change-over. A contact of a selector also says in which positions of the switch it is
closed (1, 0 or 2). One symbol would then do for what is now several: a relay or contactor, a push button, a selector, a key switch, an emergency
stop. It needs the same thing stored as the safety relay, several blocks chosen apart from each other, so both are designed together and
stored once.

Today a symbol grows by one kind of contact only. So the push button with NO and NC, the 3-position selector and the change-over switch have a
fixed number, and a plain NO, NC or change-over contact is placed one at a time, each where its circuit is.

## Decided

- **The plain NO, NC and change-over contacts stay** (the owner, 2027-01-02), simple and quick to place. The smart relay, contactor and safety
  relay use those same contacts, their drawing and what they do in the simulation, and do not draw them again.
- **The two symbols there are now go** (`safetyrelay` and `safetyhead`) once this one is in (the owner, 2027-01-01). A project holds its own
  copy of each symbol it uses. Before they go, a test opens a project that has both, and shows that it draws, lists and simulates as before.

## Open questions

1. Delayed contacts start at 5. With 6 or 8 contacts at once, `53`/`54` stands beside `57`/`58`: should the delayed ones then go on after the last one at once?
2. The wired expansion has no power and a single input. Is that input numbered `A1`/`A2`, as on most of them, or `S11`/`S12`?
3. May the safety contacts at once be any number from 0 to 8, so that 7 is there too?
4. Is a second supply pair a choice of its own under Power, and may a terminal be there twice?
