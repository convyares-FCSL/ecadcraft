# Checks: cables

What each check on cables means, in the order of the [list](../checks.md#cables). How cables are drawn and kept is in
[Cables](../cables.md). Every number in the examples is made up.

A cable's size, its protection and its volt drop are checked under [Ratings](ratings.md).

## More cores used than the cable offers

**What it means.** More wires are drawn on the cable than it has cores. It can't be made up as drawn.

**The rule.** Each core with a wire is matched by its label with the cores the cable offers, its own or its cable type's. A
core the offer does not have, and a second one with the same label, is over.

**What it leaves out.** A drain core: it is never one of the cores offered. A cable with no cores and no type: nothing
says how many it has.

**Fine.** Three wires on a `4G1.5`: 3 of 4. **Not fine.** Five wires on it: `-W01: 5 cores used, cable offers 4
(4G1.5)`.

**To put it right.** Take a wire off the cable, or choose a cable type with more cores. **Set cores…** in the row opens the
cable's cores.

**Settings.** **Cable type** and **Cores**, in the cable's Properties.

## Core used by two wires

**What it means.** Two wires are on one core. Both can't be, so whoever connects the cable lands one of them wrong.

**The rule.** Two placed cores of one cable have the same label, capital letters aside. The second has the row.

**What it leaves out.** One core drawn on over several pages, or through an arrow: it is one core. Cores with no label.

**Fine.** Wires 24V-05 and 24V-06 on cores 1 and 2 of -W01. **Not fine.** Both on core 1: `-W01: core 1 is used by two
wires`.

**To put it right.** **Next free core** in the row gives the second wire a free one. Or type its label in the cable's
**Cores**.

**Settings.** None of its own.

## Cable reference with no other end

**What it means.** The cable goes on to another page, and no page shows where it comes out. Beside it stands `/?`.

**The rule.** A reference is joined to the end it is linked to, and to those its cores run on to. One that has neither has the
row, whether it leaves (To) or arrives (From).

**What it leaves out.** Whether the partner is at the right place. A cable drawn with no reference at all.

**Fine.** -W01 leaves page 4 and goes on at page 9. **Not fine.** Only the one on page 4 is drawn: `-W01 /?`.

**To put it right.** Add the other end on its page and link it to this one, link the two in Properties, or delete the reference.

**Settings.** None of its own.

## Cable core not assigned (slash or add a wire, or mark it spare)

**What it means.** The cable has a core that nobody has said the use of. On site it is found loose, and nobody knows
whether a wire was forgotten.

**The rule.** The cable is drawn, and one of its cores is on no line and not marked spare. Each core has a row.

**What it leaves out.** A cable that is not drawn yet: it has [one row](#cable-not-in-the-drawing-yet) for all of it. A core
with one end landed: [the next check](#core-landed-at-one-end-only). It does not stop a release, as spare cores are
normal.

**Fine.** A `7G1.5` with five wires and two cores marked spare: 5 + 2 = 7. **Not fine.** Cores 5 and 6 not marked: `-W01 5`
and `-W01 6`.

**To put it right.** Draw the slash across the wire that belongs to the core, or press **Mark spare** in the row.

**Settings.** **Spare**, for each core in the cable's **Cores**.

## Cable not in the drawing yet

**What it means.** The cable is on the cable list and on no page. It is bought and pulled, and nothing says what it
connects.

**The rule.** None of its cores is on a line and it has no slash.

**Exceptions.** A cable that joins two network ports is on the network page and has no row.

**What it leaves out.** Its other checks on ends and cores: they come when it is drawn. A note while you work; the
release check has it as a warning.

**Fine.** A cable added in **Wiring ▸ Cables** and then slashed across three wires. **Not fine.** One added and left:
`-W12`.

**To put it right.** **Assign in the drawing…** in the row takes you to the page and starts the slash. **Remove** deletes
the cable.

**Settings.** None of its own.

## Cable with no length

**What it means.** You asked for the length of every cable, and this one has none. It is not in the metres to buy of its
type, and has no volt drop.

**The rule.** The project requires **Length** for cables, and the cable's is blank.

**What it leaves out.** Every cable while the project does not require it. Whether the length is right.

**Fine.** `12 m`. **Not fine.** Blank, with 12 m and 8 m on the two other cables of its type: 20 m to buy, and a row that
says `-W03`.

**To put it right.** Type **Length** in the cable's Properties.

**Settings.** The cable's **Length** among the [required fields](../checks.md#required-fields).

## Core landed at one end only

**What it means.** The core's line is on a connection point at one end and on nothing at the other. The core has no wire
yet, and is in no wire list.

**The rule.** The core is on a line of which one end is landed. It moves on to the wire when the other end lands.

**What it leaves out.** A line with both ends free. The line itself: it has [Open end](nets.md#open-end) as well.

**Fine.** Core 2 from -X1:2 to -B07:4. **Not fine.** Its line stops before the sensor: `-W01 core 2 is landed at -X1:2
only.`

**To put it right.** Draw the line on to its connection point.

**Settings.** None of its own.

## Cable slash does not meet a core it shows

**What it means.** The slash says the cable has a core that it no longer crosses. On paper the wire looks as if it were
in no cable.

**The rule.** A slash remembers the cores it was drawn across, and is drawn on in its own direction until it meets their
wires. A core whose line it can't meet that way is in the row, at the slash.

**What it leaves out.** Cables drawn as text: they have no slash. A wire that another slash of the same cable crosses, if
that slash does not show it.

**Fine.** A wire moved sideways, with the slash drawn on to it. **Not fine.** Core 3 moved past the end of the page's
circuit, where no slash can reach it: `-W01 core 3: its slash does not meet the wire. Move one back, or erase the slash
and draw it again.`

**To put it right.** Move the wire or the slash back, or erase the slash and draw it across the wires again.

**Settings.** None of its own.

## Core's stored place disagrees with the drawing

**What it means.** The file says the core is on one wire, and the drawing shows another. The cable list goes by the file,
so it is wrong for that core.

**The rule.** Where each core is kept is compared with where its line is now: on a wire that is gone, on a wire no line
carries, or on a line that has changed.

**What it leaves out.** A wire with no line drawn: there is nothing to compare it with. ECAD keeps the two in step as you
draw, so the row is for a file made or changed by another program.

**Fine.** Every cable drawn in ECAD. **Not fine.** A core kept on a wire that was deleted outside ECAD: `-W01 core 1:
stored on a wire, but its wire is gone.`

**To put it right.** Take the core off the cable and slash its wire again.

**Settings.** None of its own.

## Cable end drawn away from its plan

**What it means.** The cable was planned to go to one place and is drawn to another. Its label and its length may be for
the planned one.

**The rule.** The **Location** and **Function** planned for an end are compared with those of the devices its cores land on
there. A row comes when none of them has the planned one.

**What it leaves out.** An end with no plan, or with no device drawn. The two ends differing from each other: a cable
goes from one place to another.

**Fine.** Planned to +FIELD, and landing on -M01 in +FIELD. **Not fine.** Landing on -X3 in +JB1: `-W01's To end is planned
+FIELD but drawn at +JB1.`

**To put it right.** **Use the drawing** in the row takes the drawn place as the plan. Or land the cores where it was
planned.

**Settings.** **Location** and **Function** of each end, in the cable's Properties.

## Cable cores do not run between the same two places

**What it means.** A cable has two ends, and this one's cores go to three places or more. Often a wire was moved to
another device and its core left on the cable.

**The rule.** The places are the locations of the devices the cores land on. A row comes when the cores land in more
than one place at one end. With three cores or more, of which all but one run between the same two places, the row names
the odd one.

**What it leaves out.** Devices with no location. Two devices in one location: that is one place. A core whose line also
leads to both places, by a T or an arrow. Spare cores.

**Fine.** Four cores from +CP1 to +FIELD, on two motors there. **Not fine.** Core 1 moved to a lamp in +FIELD while the
others go to +JB1: the row names the core, where it runs and where the others do.

**To put it right.** Move the wire back, or take the core off the cable: erase the wire and draw it again. For a cable
that does branch, draw two cables with a box between them.

**Settings.** The **Location** of the devices.

## Line missing from the wire list

**What it means.** Two cables' cores or screens join the same two points, or cables join their points in a ring, and the wire
list has one line fewer than there are cores to connect. Whoever wires from the list leaves one end off.

**The rule.** The wire list has one line fewer than a net has points: three points joined together are two wires. A core that joins
two points which other wires join already is one more than that. A row comes for each such core or line, with the two points it runs
between:

- a cable's core on a line that closes a ring;
- a cable's core that the wire list has between other points than those its cable's other cores go to, where other cables' cores join
  its own two already;
- a second line between two points, or from a point to the line that ends on it, when the one wire there is a cable's core. Another
  cable's slash is refused on it.

**Exceptions.** A net whose [wire order](../wires.md#draw-a-wire) somebody chose: a core in it listed between other points has no row.

**What it leaves out.** Lines in a ring with no cable on them. Two cables whose screens hang from one shared line, when the second
cable's slash was refused there: its core has no wire at all, and is a row of
[Cable core not assigned](#cable-core-not-assigned-slash-or-add-a-wire-or-mark-it-spare). A second way between two points through arrows, with no core on it.

**Fine.** The screens of -W01 from -X01 to -X02 and of -W02 from -X02 to -X03: three shells, two lines in the list. **Not fine.** The
screens of -W01 and -W02 both from shell -X01:2 to shell -X02:2: two shells, so one line in the list where two are to be connected:
`The second line from -X01:2 to -X02:2 is not in the wire list: the one listed is -W01 SLD.`

**To put it right.** Give each screen or core a point of its own at one end, if the connector has one. If they do share both
points, write the missing one on the list by hand and ignore the row with that as its reason.

**Settings.** None of its own.

## Wire between two enclosures in no cable

**What it means.** What runs from one enclosure to another is a cable: it has a sheath, a type to buy, a length and a gland
at each end. This wire is on no cable list, so nobody buys it, brings it in or labels it as one.

**The rule.** Each end of a wire is in the enclosure its device is in: that of the device's location, or the nearest one
above it that has an enclosure, as Heat finds it. A row comes when the two ends are in different enclosures and the wire is
in no cable. A door or a mounting plate with a location of its own under the enclosure's is that enclosure.

**What it leaves out.** An end that is in no enclosure ECAD knows: its device has no location, or neither the location nor
any above it has an enclosure. Nothing is guessed there, so a wire to a motor in +FIELD has no row until +FIELD has an
enclosure. A busbar and the wires on it. A wire on a connector, unless that half of it has a location of its own: a connector
may be what joins two bays. A device with a part at another location.

**Fine.** Wire 24V-05 from -X01:3 in +CP1 to -S01:13 in +CP1+DOOR: the door has no enclosure of its own, so both ends are in
+CP1. **Not fine.** Wire 24V-06 from -X01:4 in +CP1 to -K05:A1 in +CP2, each with an enclosure: `24V-06 runs from -X01:4 in
+CP1 to -K05:A1 in +CP2 and is in no cable: put it in a cable, or correct a location`.

**To put it right.** Draw a cable's slash across the wire, or correct the location of the device that is in the wrong one.
Wires that do pass straight through between bays bolted together: ignore the row, or turn the check off.

**Settings.** The **Location** of the devices, and the locations that have an enclosure, in **Panel**.

## Cable end no gland type suits

**What it means.** No gland you have takes this cable, so none is on the BOM and the fitter has no way in for it.

**The rule.** The end is drawn and its gland is chosen by rule. The rule looks for a gland type whose diameters take the
cable's **Outer diameter** and whose two ticks are what the cable needs: for shielded cable, for armoured cable.

**Exceptions.** An end with **No gland at this end**. A shield connected inside the enclosure needs no gland for shielded
cable.

**What it leaves out.** A cable with no outer diameter: the end says so in Properties, and there is no row. A project where
no gland type gives diameters.

**Fine.** A cable of 9.5 mm and a gland type from 7 to 13 mm. **Not fine.** A shielded cable of 9.5 mm where that gland is
the only one, and is not for shielded cable: `-W01 has no gland at the To end: no gland type for shielded cable takes 9.5
mm.`

**To put it right.** **Set gland** in the row: pick one, or **No gland at this end**. Or add the gland type you buy.

**Settings.** **Settings ▸ Standards ▸ Gland types**; **Outer diameter**, **Shield** and **Armoured** of the cable type.

## Gland that does not suit its cable

**What it means.** You picked this gland, and it does not fit the cable as it is now. It won't seal, or the shield has
nothing to connect to.

**The rule.** A gland picked by hand is compared with the cable: too thin or too thick for its diameters, shielded cable in
a gland that is not for it, armoured cable in a gland that is not for it. Each reason has a row.

**Exceptions.** A shield connected inside the enclosure.

**What it leaves out.** A gland or a cable with no diameter typed is not judged on size. A gland for shielded cable on a
cable with no shield: it seals just as well.

**Fine.** A cable of 9.5 mm in a gland from 7 to 13 mm: 7 ≤ 9.5 ≤ 13. **Not fine.** One of 14.2 mm: `-W01 is 14.2 mm thick:
too thick for gland M20 at the To end, which takes 13 mm or less.`

**To put it right.** **Set gland** in the row, and pick another or let the rule choose.

**Settings.** **Settings ▸ Standards ▸ Gland types**.

## Cable value ECAD does not read

**What it means.** The file holds something in one of the cable's fields that is not a value for it. ECAD leaves it out,
so a length is missing from the metres to buy.

**The rule.** The length, the part's texts and the planned location and function of each end are read. One that is not a
value of its field, or is past its bounds, has the row.

**What it leaves out.** What is typed in ECAD: a wrong value is refused at the field, so the row is for a file made or
changed by another program.

**Fine.** `12`. **Not fine.** `about 12`: `-W01's length "about 12" is not a number of metres; it is ignored.`

**To put it right.** **Show** in the row opens the field. Type the value again, or clear it.

**Settings.** None of its own.

## Drain core on a cable with no shield

**What it means.** A drain is the bare core that touches a cable's shield. A cable with no shield has none, so one of the
two is wrong.

**The rule.** One of the cable's cores is marked **Drain**, and its **Shield**, its own or its cable type's, is none or
blank.

**Exceptions.** A **Custom** cable whose values do not say its shield.

**What it leaves out.** A shielded cable with no drain: many have none.

**Fine.** A `2x2x0.5` with an overall shield and core `SLD` as its drain. **Not fine.** The same with **Shield** blank:
`-W01's core SLD is its drain, but the cable has no shield.`

**To put it right.** **Show** in the row opens the **Shield**. Give it, or take the **Drain** tick off the core.

**Settings.** **Shield** of the cable type; **Drain** for each core in the cable's **Cores**.
