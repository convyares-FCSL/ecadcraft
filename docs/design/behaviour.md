# What a device does in a circuit

What a drawing says of how its devices work: which kind of device each is, what its points are for, its contacts and its figures.
The [simulation](../user/simulation.md) reads it. How it is written in the file is in
[file format](../reference/file-format.md); the types are in `crates/ecad-model/src/objects/behaviour.rs`.

## Who says what

| Who | Says | Why there |
| --- | --- | --- |
| The symbol | the kind, what each point is for, the contacts and poles, the figures | it has the points |
| The part | a kind and figures | two parts drawn alike can be a relay and a timer |
| The device | a kind and figures | one device can be set otherwise: a dial, a time |

- **The device comes first, then its main part, then its symbol**, each value by itself. A symbol says "timer, 5 s", its part says
  nothing, the device says "8 s": it is a timer of 8 s.
- **A part and a symbol that say different kinds** are a Note in [Checks](../user/checks/devices.md#part-and-symbol-say-different-kinds),
  until the device says which it is.
- **Only a symbol says points and contacts.** A part and a device have none, so neither can name one that is not there. Where one of
  them says another kind than the symbol, the symbol's contacts move as that kind's do: a relay said to be a timer moves them after its time.
  A device drawn with a timer's symbols has contacts of both sorts: the delayed ones say so themselves, and the plain ones move with the coil.
  A timer that gives a pulse or flashes has plain contacts only, and they follow the pulse or the flash.
- A device can have **further functions**: the lamp in a push button, the shunt release in a breaker. Each has a key of its own on
  the symbol, and a part or a device says its figures by that key.
- The built-in symbols say it the same way as the ones a person draws. No table in the program says what a symbol does.

## What nobody has said

A kind that is left out is one that nobody has said. The device lets nothing through, is grey, and says so. That is not the
same as **Passthrough**, which joins its points and is always written.

A kind that lacks what it cannot do without, as a safety relay on a symbol with two points, does not fit. The device is grey then too.
It is never read as half of one kind and half of another.

## Each figure once

The type of a device has fields for many of its figures already: a coil's voltage, a breaker's rated current and curve, a sensor's
signal, what a power supply gives. Such a figure stands there and nowhere else. The same figure is refused in what the symbol, the part or
the device says beside it, so no object can hold two that differ. What has no field there, as a timer's time or how a safety relay is
reset, stands here.

## Points by their keys

A symbol's points are named by their keys, which stay when a label is changed. A person and an agent give a kind by labels, as
those are what they see. They are turned into keys once, when the kind is stored; a label that stands on two points of the symbol is refused.
A new version of a symbol that lacks a point loses what named it.

## States

A symbol can be drawn in **states**: a switch shown closed, a lamp shown lit, a breaker shown tripped. A state is of one function, and
holds while that function is worked, has tripped, or stands in a position.

- **No two states of one function can hold at once.** That is checked when they are stored, so there is never a question which to draw.
- **A graphic says itself in which states it is not drawn.** It is never named by its place in the list, as a graphic drawn in
  before it would then hide another one.
- What is drawn only in a state stands apart from the symbol's graphics, so no page, print or export can show it.
- Pages, prints and exports draw the symbol at rest. States are for a trial.

## What is never stored

A run, its clicks, its faults and its result. A trial changes nothing in the project.
