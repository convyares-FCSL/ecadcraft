# Checks: wiring that can't work

What each check on short circuits and on wiring that can't work means, in the order of the
[list](../checks.md#wiring-that-cant-work). They read the circuit: which points share a net, and what each device is.
Nothing is read from a tag or a description. **No row here does not mean the wiring is right**: each topic says what it
does not see.

Two things hold for all of them. A net on a potential whose **Check** is cleared in **Wiring ▸ Potentials** has no row.
Two points that a symbol joins inside itself are one point of the device, never a fault.

## Load with both sides on one net

**What it means.** Both sides of a coil, a lamp or another load are joined, so it has no voltage across it and can never
work. If the net comes to be fed from both sides of the supply, it is a short circuit.

**The rule.** The points of the load that share a net are looked at, the earth point left out:

| The device | What has a row |
| --- | --- |
| A coil, a lamp or another load with two points | Both on one net |
| A motor with three winding points | Any two on one net |
| A load with more points, each marked with a letter and `1` or `2` | Both ends of one coil or winding, such as `A1` and `A2` of a valve with coils `A` and `B` |
| A motor with more points marked so | The same, and two of its line ends, such as `U1` and `V1` |
| Any of them with more than two points | All of its points on one net |

**Exceptions.** Where a terminal strip joins a line to a return or an earth on that net, the strip has the row ([Net
joins two potentials](nets.md#net-joins-two-potentials)) and the load has none: it only follows from it.

**What it leaves out.** Two points of a load with more than two that may belong together, such as two colours of a lamp
that share a feed. ECAD knows a coil or a winding by its marking, a letter with 1 and 2; with any other marking only all
points joined has a row. The contacts of a relay are not its coil: they have [a check of their
own](#contact-with-both-sides-on-one-net). Sensors, PLC slots and general devices are not looked at.

**Fine.** Coil -K01 has `A1` on a wire from a push button and `A2` on 0V. A motor started star-delta has `U2`, `V2` and
`W2` joined in star. **Not fine.** `A1` and `A2` both on 0V: `-K01: A1 and A2 are on one net, so it can never work`.
`-M01: U1 and V1 are on one net`.

**To put it right.** Move one of the two wires to the point it was meant for. Select the net with the wheel's **Show
net** to see what joins them: often a T drawn on the wrong line, or an arrow with the wrong name.

**Settings.** None of its own.

## Contact with both sides on one net

**What it means.** Both sides of one pole are joined, so opening the contact, breaker or fuse changes nothing: what is
after it stays live.

**The rule.** Each pole of a contact, a switch, a breaker, a fuse or an overload relay is taken by itself
([which points are one](../power.md#which-points-are-a-contact)). It has a row
when its two sides are on one net; a change-over when its common is on the net of either way out. Two outputs of a fuse
bank or of an electronic circuit protector are no pole.

**What it leaves out.** Poles in series or in parallel: they share the net between them, never the two sides of one
pole. A pole bypassed through another device, such as a second contact or a fuse across it: that is how a start button
is held in or a drive bypassed, so the check can't tell it from a mistake.

**Fine.** The contact -K01:13-14 across the start button -S01:13-14 holds it in: the two are in parallel, with -S01:13
and -K01:13 on one net and -S01:14 and -K01:14 on another. **Not fine.** A wire from -Q01:1 to -Q01:2: `-Q01:1-2 is
bypassed: both sides are on one net`.

**To put it right.** Delete the wire or the jumper bar that goes round the pole. When a pole is linked out on purpose,
ignore the row with the reason.

**Settings.** None of its own.

## Coil with one side open

**What it means.** One side of a relay's or contactor's coil is wired and the other is not. No current can flow, so it never pulls in
and nothing it switches works.

**The rule.** The coil, or the input of a solid-state relay, has a wire or a line on one side and nothing on the other. The two sides are
A1 and A2, or the two ends of each coil of a device with more (B1 and B2). The row is at the open side.

**Exceptions.** No row when the open side is marked **not used** ([Wires](../wires.md#draw-a-wire)), or when its symbol joins it inside to
a point that is wired.

**What it leaves out.** A coil with nothing on either side: it is still being drawn, and its points are listed as [Connection point not
connected](nets.md#connection-point-not-connected). A lamp, a valve or another load with one side open is listed there too.

**Fine.** -K05 with 24V switched to A1 and 0V on A2. **Not fine.** The 0V wire was forgotten: `-K05:A2 has no wire and the other side of the
coil, A1, has: it can never pull in`.

**To put it right.** Draw the wire to the point the row names.

**Settings.** None of its own.

## Supply that goes nowhere

**What it means.** A supply is wired to one side of a pole, and nothing is on the other. A phase, or a whole circuit,
was forgotten.

**The rule.** All of these hold:

- the pole has a wire on one side and nothing on the other, not even a line on its way somewhere;
- another pole of the same device is wired on both sides;
- the wired side is on a line or a return potential, or is traced back through terminals, plugs and contacts to a
  supply, a fuse or a breaker;
- for an auxiliary contact: that line feeds no load anywhere else either.

A main pole (a breaker's or a contactor's) has the row whatever else its line feeds, as
the main poles of a device switch together and one left open is a lost phase.

**What it leaves out.**

- A device with no pole wired through: it looks like one still being drawn, or a spare. Its open points are listed as
  [Connection point not connected](nets.md#connection-point-not-connected).
- An auxiliary contact whose line also feeds something else: spare contacts are often commoned.
- A line that also ends in a free line, in an arrow with no partner or in a plug with no mate, or comes to a sensor's or
  PLC slot's signal or to a general device. ECAD can't tell what those need.

**Fine.** Contactor -K01 has its poles 1–2, 3–4 and 5–6 all wired. **Not fine.** L3 comes to -K01:5 and nothing is on 6:
`The line into -K01:5 stops there: -K01:6 has no wire`.

**To put it right.** Draw the wire from the point the row names, or take the supply off the pole when it is a spare.

**Settings.** None of its own.

## Terminals of one potential not joined

**What it means.** Two groups of terminals on one strip are both called 24V, but nothing joins them. One is fed; the
other goes to loads that will have no supply. A jumper bar was forgotten.

**The rule.** The terminals of a strip on one potential are put in groups, each what is joined through wires, bars,
terminals, plugs and contacts. A group has a row when another group is fed (a supply's output, or a fuse or breaker, is
on it), nothing feeds this one, and it comes to a load. The + and - of a sensor and of a PLC slot count as loads. A line
with a free end does not count as a feed.

**Exceptions.** Two groups whose wire numbers are fixed by hand and differ are two circuits on purpose. A fuse or a
breaker of its own makes a group fed.

**What it leaves out.** An earth. A net that carries two potentials. A group that comes to a general device or to a
signal of a sensor or a PLC slot, and terminals with no wire or no potential. Groups on two different strips.

A second supply of the same potential that comes in from outside and is drawn straight to the terminals looks the same,
and has a row though it is right. Give the two supplies different potential names.

**Fine.** Terminals 1 to 6 of -X1 are on 24V with a jumper bar over all six. **Not fine.** The bar covers 1 to 4, and 5
and 6 go to two valves: `-X1: 5, 6 (24V) are not joined to the strip's other 24V terminals; nothing feeds them`.

**To put it right.** Lengthen the jumper bar, or add one or a wire bridge ([Terminal strips](../terminal-strips.md)).

**Settings.** None of its own.

## Supply with its outputs joined

**What it means.** The two outputs of a power supply, a battery or a transformer are joined: a short circuit at the
supply.

**The rule.** The points whose **Side** is the output are looked at, by their markings. With two markings, such as `+`
and `-`, a row comes when one of each is on one net, whether or not the wires name a potential. With more, when a point
marked + in the symbol shares a net with one marked -, or when all of them are on one net.

**Exceptions.** Joined on a terminal strip with its potentials named, the bar has the row instead ([Net joins two
potentials](nets.md#net-joins-two-potentials)).

**What it leaves out.** Two points with one marking, such as two `+` terminals. Two taps of one transformer winding.
With more than two outputs, two that are not + and -: some supplies are meant to have outputs joined, and where their
wires carry a line and a return, **Net joins two potentials** says it.

**Fine.** -G01 has `+` on 24V and `-` on 0V, with 0V earthed. **Not fine.** A line from `+` lands on the 0V line: `-G01:
its outputs + and - are joined`.

**To put it right.** Take the wire off one of them.

**Settings.** **Side** of each point, in **Symbol properties ▸ Connection points**.

## DC device connected the wrong way round

**What it means.** A device that works one way round only has its + on 0V, its - on 24V, or its + on a lower voltage than its -. It does not work, or it is
damaged when switched on.

**The rule.** Only a device that [has a polarity](../wires.md#which-points-are--and--) is looked at, by the sign stored
for each point, never by its marking. What a point is on is the potential its net names, else the one it comes to
through terminals, plugs, fuses and breakers. A row comes when a + point is on a return, or a - point on a line, by
**Kind** in the potentials table; and when the + point is on a lower DC voltage than the - point, by the **Supply** of the two
lines. One device has one row, with both points in it when both are wrong.

**Exceptions.**

- On a line with a negative supply, such as `-15 V DC`, it is the other way round: a - point belongs there, with the + on
  0V. Type the **Supply** of that potential with its minus.
- A - on one line with the + on another, such as a supply standing on another one, is no fault while the + is on the higher
  voltage: + on 48V and - on 24V is right.
- When the two points are joined to each other, that row stands alone ([Load with both sides on one
  net](#load-with-both-sides-on-one-net), [Supply with its outputs joined](#supply-with-its-outputs-joined)).

**What it leaves out.** A device with no polarity: a plain coil or lamp works either way. A device with a contact or a
switch between it and its supply, as what a contact switches may be reversed on purpose. A potential with no **Kind**,
an earth, one with an AC supply typed, two lines of which one has no voltage typed, and a net that comes to both a line and a return.

**Fine.** A proximity switch -B01 with its + on 24V and its - on 0V. **Not fine.** The two swapped: `-B01 is reversed: 1
(+) is on 0V and 3 (-) is on 24V`. Only the first one wrong: `-B01: 1 is a + point, but it is on 0V`. A
device with its + on 24V and its - on 48V is reversed too, and so is one with its + on -10V and its - on 0V.

**To put it right.** Swap the two wires, or correct the potential's **Kind** or **Supply**.

**Settings.** **Has polarity** for a device, in **Symbol properties ▸ Connection points**; the signs are the symbol's.
**Kind** and **Supply** are in **Wiring ▸ Potentials**.

## Signal between supplies with no common 0 V

**What it means.** A signal runs between two devices on two supplies, and the 0 V of the two are joined nowhere. The
current of the signal has no way back to the supply it came from, so a PLC input reads nothing from a sensor that works.

**The rule.** Each signal of a PLC slot is followed through terminals, plugs, contacts, fuses and breakers to what it
ends at: a sensor, an output of another slot, a general device with a point marked -, and for an output a coil, a lamp or
another load. The 0 V of each end is the potential of **Kind** return its - comes to; of a channel it is the channel's own
return point where one is wired, else the common that serves it, else the slot's -. A row comes when the two are different
potentials and nothing in the project joins them: no wire, terminal, jumper bar, plug, fuse or breaker, no power supply
with a - on both, and no earth that both are bonded to.

All the signals between the same two supplies are one row, which names up to six of them and how many more there are.

**Exceptions.** The names of the potentials play no part: 0V and M are one where they are joined, and two where they are not.

**What it leaves out.**

- A device whose - has no wire, or comes to no named potential: its supply is not known. Name the 0 V of each supply to
  have its signals checked.
- A channel whose common is not drawn, and a slot fed only through its node's supply.
- A volt-free contact, such as a push button, fed from the + of another supply.
- A relay output, a thermocouple and a resistance thermometer, which have no supply of their own.
- Signals on a neutral, and a potential left out of the checks.

**Fine.** -B01 is on 24V2 and 0V2, the input slot -A1 on 24V and 0V, and a wire joins 0V2 to 0V at the terminals. **Not
fine.** The same without that wire: `0V and 0V2 are not joined, so this signal between the two supplies has no way back:
-B01:4 to -A1:1`.

**To put it right.** Join the two 0 V at one place, feed both devices from one supply, or put a relay or an isolator between
them where the supplies are kept apart on purpose.

**Settings.** None of its own. **Kind** is in **Wiring ▸ Potentials**.

## Two test pulses joined

**What it means.** A safety relay or a safety output sends a test pulse of its own down each channel, so that it sees when
two channels touch. Where two different pulses are joined, it sees a fault and will not start, or stops as soon as the
contacts between them close.

**The rule.** Each pulse is followed from the point or PLC channel that **gives** it. It goes along wires, cable cores and
arrows, through terminals, jumper bars, fuse terminals and plugs, and through every drawn contact, open or closed: an
emergency stop, a gate switch, a contactor's feedback, a switch-disconnector. A row comes when it meets another pulse. Two pulses are different when
their names are, or the devices they come from: `T1` of -K3 and `T1` of -K5 are two.

The row names both sources. It says where they are joined: the jumper bar, or the middle of the way between them, which is
one point or two. Contacts on the way are named by their two points. With one contact between the two sources, or any odd
number, there is no middle to name, and the row names only the contacts.

**Exceptions.** One pulse used for several buttons is one pulse, wherever it meets itself. A change-over joins its common
point to one way out at a time, so its two ways out are not joined. Nor are a normally open and a normally closed contact of
one device, which are never closed together.

**What it leaves out.**

- A point or a channel that nobody said gives a pulse. ECAD does not guess it from a label such as `S11`.
- A pulse on a supply, a return or an earth: it is not followed through a contact onto one.
- Two safety potentials with a pulse each and no output drawn. Joined without a contact between them, they are [a net that
  joins two potentials](nets.md#net-joins-two-potentials).
- A potential's own pulse, on a net where an output that gives one is drawn.
- A net on a potential left out of the checks, and what is past it.
- Contacts on a page whose type has checks off, and contacts drawn as a plain box. The poles of a breaker, an RCD and an
  overload relay.
- What lies past 256 nets, for a pulse that goes to more.

**Fine.** -K3 gives `T1` at `S11` and `T2` at `S21`. `S11` goes through contact 11-12 of -S1 to `S12`, and `S21` through 21-22
to `S22`. **Not fine.** The same with a jumper bar on terminals 1 and 2, where the two channels come back: `Two test pulses
are joined by a jumper bar, -X1:1 to -X1:2: T1 from -K3:S11 and T2 from -K3:S21, through -S1:11-12, -S1:21-22`.

**To put it right.** Take away the jumper bar or the wire named, or move the wire to the terminal of its own channel. If the
drawing is right, correct what the point or the channel gives, in its **Test pulse** ([Test pulses](../wires.md#test-pulses)).

**Settings.** None of its own. A point's pulse is set in **Symbol properties ▸ Connection points**, a PLC channel's in the
channels' **Test pulse** column or its slot's Properties, and a safety potential's in **Wiring ▸ Potentials**.

## Test pulse at the wrong input

**What it means.** An input of a safety relay or of a safety input slot expects the pulse of its own channel, and another one comes
back to it. The two channels of an emergency stop crossed are the usual cause. The relay sees a fault and will not start.

**The rule.** From each point or PLC channel that **expects** a pulse, the way is followed back as for [two test pulses
joined](#two-test-pulses-joined), to the nearest pulse on each way. A row comes when that pulse has another name than the one
expected, or comes from another device. It names the input, what it expects, what it gets and from where, and the contacts
between the two, from the source to the input.

**Exceptions.** Where two different pulses come to the input, the row is at [the place they
meet](#two-test-pulses-joined), and the input has none.

**What it leaves out.**

- An input that no pulse comes to. Fed from plain 24 V, it has [a row of its own](#safety-input-fed-with-no-test-pulse).
- An input that nobody said expects a pulse. A PLC input stated to be a standard one has [a row of its
  own](#test-pulse-at-a-standard-input).
- Where the device a pulse comes from is not said, or is no longer in the project, only the names are compared.
- The same contacts, nets and distances as for two test pulses joined.

**Fine.** `S12` of -K3 expects `T1` and is wired through contact 11-12 of -S1 to `S11`, which gives it. A second relay whose input
expects `T1` of -K3 may share that output. **Not fine.** Contact 11-12 goes to `S22` and 21-22 to `S12`, which makes two rows:
`-K3:S12 expects T1 of -K3 and gets T2 from -K3:S21, through -S1:21-22` and `-K3:S22 expects T2 of -K3 and gets T1 from
-K3:S11, through -S1:11-12`.

**To put it right.** Swap the two wires at the contact, the terminals or the inputs, wherever they are crossed. If the
drawing is right, correct what the input expects, in its **Test pulse** ([Test pulses](../wires.md#test-pulses)).

**Settings.** None of its own. A point's pulse is set in **Symbol properties ▸ Connection points**, a PLC channel's in the
channels' **Test pulse** column or its slot's Properties, and a safety potential's in **Wiring ▸ Potentials**.

## Safety input fed with no test pulse

**What it means.** An input of a safety relay or of a safety input slot expects a test pulse, and is fed from a supply that has
none. The relay waits for a pulse that never comes: it sees a fault and will not start. Where the pulse comes too, by another way,
the supply hides it, and a short circuit to 24 V is no longer seen.

**The rule.** From each point or PLC channel that **expects** a pulse, the way is followed back as for [two test pulses
joined](#two-test-pulses-joined). A row comes when it reaches a potential of the kind phase, DC + or DC −, with no pulse given
between. That an input is a safety input is what it says itself: that it expects a pulse. The row names the input, what
it expects, the potential, and the contacts between the two, from the supply to the input.

**Exceptions.** A way that comes to a pulse stops there, so a supply behind the output that gives the pulse is none of the
input's.

**What it leaves out.**

- An input that nobody said expects a pulse, however it is called, and a safety-rated channel that says nothing of one.
- A potential whose kind is not said, or is control, signal or safety: nobody knows that it has no pulse.
- A net where the supply is joined to a return or an earth, which has [a row of its own](nets.md#net-joins-two-potentials).
- The same contacts, nets and distances as for two test pulses joined.

**Fine.** `S12` of -K3 expects `T1` and is wired through contact 11-12 of -S1 to `S11`, which gives it. **Not fine.** Contact
11-12 is wired to terminal 3 on `24V` instead of `S11`: `-K3:S12 expects T1 of -K3 and is fed from 24V with no test pulse,
through -S1:11-12`.

**To put it right.** Move the wire from the supply to the output that gives the pulse. If the relay is set to work without
test pulses, the input expects none: pick **None** in its **Test pulse** ([Test pulses](../wires.md#test-pulses)).

**Settings.** A potential's **Kind** and **Check** are in **Wiring ▸ Potentials**. What the input expects is set in **Symbol properties ▸
Connection points**, a PLC channel's in the channels' **Test pulse** column or its slot's Properties.

## Test pulse at a standard input

**What it means.** The test pulse of a safety relay or of a safety output comes to a PLC input that is no safety input. The
input switches off for a moment with each pulse, so the program reads a signal that flickers, and nothing watches the channel.

**The rule.** Each pulse is followed from the point or PLC channel that **gives** it, as for [two test pulses
joined](#two-test-pulses-joined). A row comes at each input of a PLC channel it reaches whose **Safety** says **Standard** and
that expects no pulse. The row names the input, the pulse and where it comes from, and the contacts between the two. A channel
has one row, however many ways lead to it.

**Exceptions.** A standard input that says it expects a pulse has no row: it is meant. Where the pulse meets another one, the row
is at [the place they meet](#two-test-pulses-joined).

**What it leaves out.**

- A channel whose **Safety** is blank. Blank is not known, not "standard", so nothing is said of it.
- A point of any other device: ECAD has no place to say that it is an input, or that it is no safety input.
- The pulse of a safety potential where no output that gives it is drawn.
- The same contacts, nets and distances as for two test pulses joined.

**Fine.** `T2` from `S21` of -K3 goes through contact 21-22 of -S1 to `S22`, and a second block of -S1, fed from 24 V, tells the PLC that
the stop is pressed. **Not fine.** Contact 21-22 goes to channel 0 of -A1, a standard one: `-A1:1 is a standard input and gets T2
from -K3:S21, through -S1:21-22`.

**To put it right.** Wire the pulse to the safety input it belongs to, and take the PLC's signal from a contact of its own or
from the relay's signal output. If the slot is a safety one, tick **Safety-rated** in its Properties, or pick **Safety** for the channel.

**Settings.** A channel's **Safety** is a column of the channels in the PLC workspace, and what it expects is the **Test pulse** column beside it.
