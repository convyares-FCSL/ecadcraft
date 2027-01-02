# Checks: devices, tags, locations and functions

What each check on devices, tags, locations and functions means, in the order of the
[list](../checks.md#devices-tags-locations-and-functions). How each works is in [Devices](../devices.md) and
[Locations and functions](../locations.md). Every tag and number in the examples is made up.

## Two cables share a tag

**What it means.** One tag names two things. A label, a line of the cable schedule or a fault report with that tag does not say which of
them it is about.

**The rule.** A cable's tag is compared with those of the other cables and of the devices. Two that are the same make a row on each of
them.

**What it leaves out.** Two devices with one tag: a second symbol given a device's tag is that device drawn again. A cable with no
tag.

**Fine.** Cables -W01 and -W02. **Not fine.** Two cables -W01: `Two cables share -W01`, twice, once for each. A device -W01 beside a
cable -W01: `A cable and a device share -W01`.

**To put it right.** Type another tag on one of them, or renumber the cables.

**Settings.** None of its own.

## Provisional tag

**What it means.** The tag is a placeholder, `-K?1`, until the numbering is finalised. A drawing that goes out with it cannot be used to
mark or order anything.

**The rule.** Each device and each cable whose tag is still provisional is a row.

**What it leaves out.** Wire numbers: [they have a row of their own](nets.md#wire-numbers-provisional).

**Fine.** -K01. **Not fine.** `-K?1`.

**To put it right.** Press **Finalise**: the provisional tags are numbered after the highest number in use, in drawing order. Or type the
tag.

**Settings.** **Provisional tags**, in **Settings ▸ Text and tags**: off, a new device has its number at once.

## Sub-part without its device

**What it means.** A [sub-part](../devices.md#sub-parts) is named by the device it belongs to. That device is gone, or the two belong to
each other, so it has no name that leads anywhere.

**The rule.** A sub-part is a row when the device it belongs to is not in the project, or belongs to the sub-part in turn, however many
steps away.

**What it leaves out.** Nothing you do in ECAD gives this: deleting a device deletes its sub-parts, and a loop is refused. It comes from
two branches merged, or from an import.

**Fine.** Connector -B07 X01 of sensor -B07. **Not fine.** One branch deleted -B07 while the other gave it X01: `… belongs to a device
that no longer exists`.

**To put it right.** Type the right device in **Part of** in the sub-part's Properties, clear it to make the sub-part a device of its own,
or delete it.

**Settings.** None of its own.

## Sub-part name used twice on one device

**What it means.** Two parts of one device have one printed name, so `-B07 X01` leads to either.

**The rule.** The names of a device's sub-parts are compared without capital letters. Each of those that share one is a row.

**What it leaves out.** The same name on two devices: each sensor can have its own X01. ECAD refuses a second one when it is typed, so
this too comes from a merge or an import.

**Fine.** -B07 X01 and -B08 X01. **Not fine.** Two parts X01 on -B07: `-B07 has two sub-parts named X01`.

**To put it right.** Type another **Name there** on one of them, or delete the one that is a repeat.

**Settings.** None of its own.

## Location used by none of its symbols

**What it means.** The device says it is in one place, and everything drawn of it is in another. Somebody looks for it in the wrong
cabinet, and the BOM lists it there.

**The rule.** A symbol's location is that of the innermost location box round it, else its page's, else the project's. When the
device has a location and none of its symbols has the same one, it is a row. A footprint on an enclosure's panel page has the
enclosure's location, and counts as a symbol.

**Exceptions.** One symbol at the device's location is enough: a contactor's coil in the panel and its contact drawn on another page is
right.

**What it leaves out.** A device whose symbols are all in no location: nothing drawn says it is elsewhere. A device with no location, and one
drawn nowhere. A sub-part that takes its device's location.

**Fine.** -K01 is +CP1, its coil in the +CP1 box and a contact in none. **Not fine.** -K01 is +CP2 and both are in the +CP1 box: `-K01 is
+CP2, but none of its symbols is in +CP2 (all of them are in +CP1)`.

**To put it right.** Press **Use it** when all of its symbols are in one place: the device takes that location. Otherwise type
its **Location**, or draw the box where it belongs.

**Settings.** None of its own.

## Function used by none of its symbols

**What it means.** The device says it serves one function, and everything drawn of it is under another. A list by function has it in the
wrong place.

**The rule.** As for [the location](#location-used-by-none-of-its-symbols), with functions: the innermost function box round each
symbol, else the page's function, else the project's. None of them is the device's own; a
symbol under no function at all counts as one that is not.

**Exceptions.** One symbol under the device's function is enough.

**What it leaves out.** A device with no function, and one drawn nowhere. A sub-part that takes its device's function.

**Fine.** Motor -M01 is =PUMP, on a page of =PUMP. **Not fine.** It is =FAN on that page: `-M01 is =FAN, but none of its symbols is in =FAN
(all of them are in =PUMP)`.

**To put it right.** Press **Use it** when all of its symbols are under one function, or type its **Function**.

**Settings.** None of its own.

## Symbol tied to multiple locations

**What it means.** A location was typed for the device, and one of its symbols is drawn inside a box of another. The drawing says two
things and ECAD does not choose.

**The rule.** The device's location is **fixed** (typed, not taken from a box or a page), and the innermost location box round
one of its symbols has another. Every symbol of the device has a row.

**What it leaves out.** A location the device took from a proposal. A symbol in no box: a page's or the project's location does not
count here.

**Fine.** -K01 typed as +CP1, with its symbols in the +CP1 box or in none. **Not fine.** One of them in a +CP2 box: `-K01: Symbol tied to
multiple locations`, for each of its symbols.

**To put it right.** Press **Set location** and choose the right one, or move the symbol out of the box.

**Settings.** None of its own.

## Symbol tied to multiple functions

**What it means.** A function was typed for the device, and one of its symbols is drawn inside a box of another.

**The rule.** As for [the location](#symbol-tied-to-multiple-locations): the device's function is fixed, and the innermost function box
round one of its symbols has another. Every symbol of the device has a row.

**What it leaves out.** A function the device took from a proposal, and a symbol in no function box.

**Fine.** -M01 typed as =PUMP in the =PUMP box. **Not fine.** The same motor drawn in the =FAN box: `-M01: Symbol tied to multiple
functions`.

**To put it right.** Press **Set function** and choose the right one, or move the symbol out of the box.

**Settings.** None of its own.

## Function or location no longer in the list

**What it means.** Something names a function or a location that the project's list no longer has. It prints no tag, and is in no list by
location.

**The rule.** The function and location stored on a device, a location box, a page, a cable's end, an enclosure, a loose part and the
project itself are looked up in the list. Each that is not there is a row.

**What it leaves out.** One left blank. ECAD refuses to remove an entry that is in use, so this comes from two branches merged: one
removed the entry, the other used it.

**Fine.** -K01 at +CP1, which is in the list. **Not fine.** +CP1 was removed on the other branch: `-K01's location is no longer in the
list`.

**To put it right.** Press **Set location** or **Set function** and choose one there is. For what has no such button press **Show in
Settings**, put the entry back in the list, and choose it again where it was used.

**Settings.** None of its own.

## A device with two heads

**What it means.** The device has two main symbols: two coils of one contactor, say. References and the contact table can follow only one
of them.

**The rule.** The main symbols of a device on drawn pages are counted. More than one is a row, which says where each is.

**What it leaves out.** An [additional main symbol](../devices.md#additional-main-symbols), which says that it is one. Placing a
second main symbol makes one of those, so this comes from a merge only.

**Fine.** -K01 with one coil and four contacts. **Not fine.** Each of two branches drew the coil: `-K01 has two coils (105/B3, 107/C2)`.

**To put it right.** Delete the one that is a repeat.

**Settings.** None of its own.

## A second coil under one tag

**What it means.** The coil of one relay or contactor is drawn twice. Most often the second coil belongs to another device and was given
a tag that was taken: the drawing then says that one contactor does the work of two, the BOM has one too few, and the contacts of both
hang under one coil.

**The rule.** A coil is drawn as an [additional main symbol](../devices.md#additional-main-symbols) of a relay or contactor and shows the
same connection points as another of its coils (A1 and A2 again). One row for the device, at the second coil; it says where each is.

**Exceptions.** No row for the set and the reset coil of a latching relay, also when they share a point. None for a coil with connection points
of its own: the two coils of a reversing contactor in one body, drawn as A1–A2 and B1–B2.

**What it leaves out.** Other symbols drawn more than once, such as a CPU, an earth bar or a heater and its sensor. Two coils of which
neither is the additional one: that is [A device with two heads](#a-device-with-two-heads).

**Fine.** -K05 with its coil at 101/B3. **Not fine.** A coil at 107/C2 given the tag -K05 too: `-K05 has its coil drawn 2 times (101/B3,
107/C2): one may be another device's`.

**To put it right.** Give the second coil a tag of its own, or delete the one that is a repeat. When the device truly has two coils, or its
coil is shown again on purpose, **Ignore** the row and say why: it stays ignored until another coil is drawn.

**Settings.** None of its own.

## Additional main symbol without a main symbol

**What it means.** The device's main symbol was deleted, and the ones drawn beside it are left. Its contacts and references have nothing
to lead to.

**The rule.** The device has at least one additional main symbol and no main symbol.

**What it leaves out.** A device of which only contacts are drawn: its main symbol may come later.

**Fine.** Heater -E01 with its main symbol and its sensor drawn apart. **Not fine.** The heater's symbol is deleted and the sensor
stays: `-E01 has additional main symbols but no main symbol`.

**To put it right.** Press **Make main symbol**: the first one left becomes the main symbol. Or draw the main symbol again.

**Settings.** None of its own.

## Contacts that nothing works

**What it means.** The drawing has the contacts of a relay or contactor, but not its coil. The contacts will never change over, so
whatever they switch stays on or stays off. Most often the coil has another tag by mistake, or was never drawn.

**The rule.** The device is a relay, a contactor or a solid-state relay, at least one of its contacts is drawn, and no page has its
coil (or the input of a solid-state relay). One row for the device, at its first contact.

**Exceptions.** What works its contacts some other way has no row:

- a device worked by hand: a push button, a selector, a switch-disconnector;
- a breaker, a motor breaker or an overload, whose auxiliary contacts follow it;
- a sensor, a limit switch or a door switch;
- a [sub-part](../devices.md) of a device whose coil is drawn;
- an auxiliary block with a link of the kind **auxiliary block** to a device whose coil is drawn, which is made with a
  [command](../scripts.md#properties).

**What it leaves out.** A coil on another page counts, whatever kind of page that is. Whether the coil is wired is another check.

**Fine.** -K05 has its coil on page 101 and three contacts on page 104. **Not fine.** Page 104 has the three contacts of -K05 and the coil
on page 101 is tagged -K06: `-K05 has contacts but no coil: nothing drawn works them`.

**To put it right.** Draw the coil with the device's tag, or give the contacts the tag of the coil that works them.

**Settings.** None of its own.

## Busbar not drawn

**What it means.** A [busbar](../wires.md#busbars) is bought and is on no page, so nobody can see what it joins.

**The rule.** A busbar with no run drawn is a row.

**What it leaves out.** How much of it is drawn: one run is enough.

**Fine.** Comb busbar -WB1 with its runs over three breakers. **Not fine.** The runs were deleted: `-WB1 has no runs drawn`.

**To put it right.** Draw its runs, or delete the busbar.

**Settings.** None of its own.

## Part and symbol say different kinds

**What it means.** The part of a device says it is one kind of thing, a timer, and its symbol says another, a relay. The
[simulation](../simulation.md) takes the part's, so the page can show something else than what is tried.

**The rule.** A device is a row when its main part says a kind, a symbol of it says another, and the device itself says none.

**What it leaves out.** A part or a symbol that says no kind, and figures that differ: a part of 8 s on a symbol of 5 s is 8 s.

**Fine.** -K3 with a timer's part on a timer's symbol. **Not fine.** The same part on a relay's symbol: `-K3: its part says Timer, its symbol
Coil with contacts; the part's holds`.

**To put it right.** Draw it with a symbol of its kind, or choose another part. If one of the two is right for this device, say its kind on
the device: that comes before both.

**Settings.** None of its own.

## Delayed contact that does not fit its timer

**What it means.** The sign on a contact tells the reader when it moves. One with the sign of another timer, or on a device that is no timer, tells it wrong, and the
wrong relay is ordered or a fault is looked for in the wrong place.

**The rule.** One row for each delayed contact that is drawn for something else than the **Timer function** of its device: an off-delay contact on an on-delay coil, or any
delayed contact on a plain or latching relay, or on a timer that gives a pulse or flashes: those have plain contacts. One row too for such a device when its list has a
contact that is `delayed` and not drawn.

**What it leaves out.** Plain contacts on a timer: they move with its coil. And a contact that has the numbers of a delayed one, 17/18, and is drawn plain: numbers say
nothing of a delay.

**Fine.** -K01 with an on-delay coil and **NO contact, on-delay**. **Not fine.** The same coil with **NO contact, off-delay**:
`-K01: contact 27/28 is drawn off-delay, and its timer is on-delay`.

**To put it right.** Choose the right **Timer function** in Device properties: the contacts are drawn anew. Or delete the contact and place the right one, or give it to
the timer it belongs to. For a relay that is a timer, choose its **Timer function**.

**Settings.** None of its own.

## Outline of a device that is gone

**What it means.** A frame on a page was drawn round one device, and that device is no longer in the project. Its label
is `?`, so the page shows a frame that says nothing.

**The rule.** The device a **Device or PLC outline** names is not in the project.

**What it leaves out.** What stands inside the outline: it is not compared with the device.

**Fine.** The outline of `-A01` after its tag became `-A05`: it is the same device. **Not fine.** The outline of `-A01` after `-A01` was
deleted.

**To put it right.** Select the outline and type the tag of the device it belongs to in **Device**, or delete the outline.

**Settings.** None of its own.

## Location box outline crosses itself

**What it means.** The outline is a figure of eight, so it is not clear what is inside it.

**The rule.** Two sides of the box's outline that are not neighbours cross.

**What it leaves out.** Nothing. A box drawn by two corners never crosses itself; an outline drawn point by point can.

**Fine.** An L-shaped outline round two rows of devices. **Not fine.** An outline whose third and fourth corners were clicked the
wrong way round: the row names its location, `+CP1`.

**To put it right.** Move its corners, or delete the box and draw it again.

**Settings.** None of its own.

## Location boxes overlap without nesting

**What it means.** Two boxes share a part of the page and neither is inside the other. A symbol in that part goes to the smaller of
the two, which may not be what the drawing seems to say.

**The rule.** The outlines of two boxes on one page cross. One row for each such pair, at the place where they do.

**Exceptions.** A box wholly inside another is right: the inner one wins. Two that only touch along a side do not cross.

**What it leaves out.** Boxes on different pages.

**Fine.** A box +CP1+DOOR inside the box +CP1. **Not fine.** A box +CP2 that runs 20 mm into the box +CP1: `+CP1 and +CP2`.

**To put it right.** Move or shrink one, so that they stand apart or one is inside the other.

**Settings.** None of its own.

## Location box inside a box of another branch

**What it means.** The drawing puts a cabinet in one room and the list of locations puts it in another.

**The rule.** A box is compared with the smallest box that holds the whole of it. When the location of neither is above the
other's, it is a row, one for each box.

**Exceptions.** Locations with none above or under them are a plain list, so two of those say nothing: a +FIELD box in a +CP1 box is
right.

**What it leaves out.** A box that carries only a function.

**Fine.** A box +R2+CP4 inside a box +R2. **Not fine.** The same box inside one of +R1: `+R2+CP4 is drawn inside +R1, which is not
above it`.

**To put it right.** **Show in Settings** opens the list: move the location under the right one there. Or draw the box where it belongs.

**Settings.** None of its own.

## More contacts than the part offers

**What it means.** The drawing uses a contact the part does not have. It cannot be wired, and it is found at the bench.

**The rule.** The contacts drawn of a device are counted by kind, power and auxiliary apart, against its **Contacts offered**: what is
typed on the device, else what its parts have together. Each kind drawn more often than it is offered is a row, at the first contact
too many.

**What it leaves out.** A device whose contacts offered are not known, and one whose main symbol is not drawn.

**Fine.** -K01 offers `3P+1NO+1NC`; its three power contacts, one NO and one NC are drawn. **Not fine.** Two auxiliary NO contacts:
`-K01: 2 auxiliary NO drawn, part offers 1 (3P+1NO+1NC)`.

**To put it right.** Add an auxiliary contact block as an accessory with its contacts, choose a part with more, or use a contact of
another relay.

**Settings.** None of its own.

## Data differs from its symbol

**What it means.** What is stored for the device and what its symbol draws do not agree, so a list and the drawing say two things.

**The rule.** One row for each of these:

- a fuse bank's main symbol draws another number of ways than the bank has;
- an electronic circuit protector has a channel drawn that is past its **Channels**;
- a connection point is marked as a protective earth and its symbol draws none there, or the other way round.

**What it leaves out.** Any other field. A device whose main symbol is not drawn has no ways to compare.

**Fine.** Fuse bank -F11 of 4 ways, drawn with the symbol of 4. **Not fine.** The same bank with 6 ways stored: `-F11 has 6 ways; its
symbol draws 4`.

**To put it right.** Change the field to what the symbol draws, or change the symbol to one that draws what the part has.

**Settings.** None of its own.

## Contact table over the title block

**What it means.** The table that lists a relay's contacts prints over the title block, and neither can be read there.

**The rule.** A contact table reaches into the title block's strip at the foot of the page, whether you placed it by hand or it stands under its coil.

**What it leaves out.** Tables that run over a symbol or a wire.

**Fine.** The table under coil -K01, 30 mm above the title block. **Not fine.** The same table under a coil 20 mm above the title block: `The contact table of -K01 overlaps
the title block on page 105.`

**To put it right.** Press **Move table…** and click a free place, or move the coil up.

**Settings.** [Contact table below its coil](../references.md#contacts-and-coils), the distance for the whole project.

## Network address given twice

**What it means.** Two [network connections](../devices.md#network-connections) have one address on one network. On site only one
of the two devices answers, or neither does.

**The rule.** Two connections are on one network when their network and its name are the same, capital letters aside. Each
address is given once there.

**What it leaves out.** A connection with no address, and one with neither a network nor a name. The same address on two
networks is right: `Line 1` and `Line 2` each have their own.

**Fine.** `-N01S00` at `192.168.0.10` on PROFINET Line 1 and `-T01` at `192.168.0.10` on PROFINET Line 2. **Not fine.** Both on
PROFINET Line 1: `-T01: 192.168.0.10 on PROFINET Line 1 is also the address of -N01S00`, and the same the other way round.

**To put it right.** Type another address on one of them, or name the networks if they are two.

**Settings.** None of its own.

## Network port with two cables

**What it means.** A network port is one socket and takes one plug. With two cables drawn to it, one of them cannot be plugged
in, and nobody on site can tell where it should go.

**The rule.** The ends of the project's cables at each port of a device's [network
connections](../devices.md#network-connections) are counted. More than one is a row, which names the port and the cables. A port's
name is compared without capital letters.

**What it leaves out.** A port with no cable: it may be free. A bus joined by wires on a schematic, which are not at a port. A
device with no ports named.

**Fine.** `-W01` goes from `-N01S00 X1 P2` to `-T01 X1 P1`, and `-W02` from `-T01 X1 P2` to `-T02 X1 P1`: 1 cable at each port.
**Not fine.** `-W02` from `-T01 X1 P1` too: `-T01 X1 P1 has 2 cables: -W01, -W02`.

**To put it right.** Move one cable to the port it is plugged into, in **Network connections** in the device's Properties. Where
one plug does take two cables (a PROFIBUS connector), name the port twice, as `X2 in` and `X2 out`.

**Settings.** None of its own.

## Cable at a network port that is gone

**What it means.** A cable says it plugs into a port that its device does not have. The network page and the cable schedule then
send somebody to a socket that is not there.

**The rule.** Each end of a cable that is at a network port is looked up in the ports of that device's [network
connections](../devices.md#network-connections). A port none of them has is a row, and so is a port of a device that was deleted. A
port's name is compared without capital letters.

**What it leaves out.** An end at no port: it may not be decided yet. A port given another name, as its cable goes with it. A
cable drawn by its cores only.

**Fine.** `-T01` has the ports `X1 P1` and `X1 P2`, and `-W01` ends at `X1 P2`. **Not fine.** The ports of `-T01` are typed again as
`X1 P1` alone: `-W01 is at port X1 P2 of -T01, which has no such port`.

**To put it right.** Type the port again in the device's **Network connections**. Or, in those of the device at the cable's other
end, pick the port the cable goes to now, or **No cable**.

**Settings.** None of its own.

## Address its network does not have

**What it means.** The address typed cannot be a device's on a network of that type.

**The rule.** PROFINET, EtherNet/IP, Modbus TCP and Ethernet have IP addresses. The others have whole numbers:

| Network | From | To |
| --- | --- | --- |
| EtherCAT | 1 | 65535 |
| PROFIBUS | 0 | 125 |
| Modbus RTU | 1 | 247 |
| CANopen | 1 | 127 |
| DeviceNet | 0 | 63 |
| CC-Link | 1 | 64 |
| POWERLINK | 1 | 240 |
| AS-Interface | 1 | 31 |

An IP address starting with 0, 127, or 224 and above is no device's.

**What it leaves out.** IO-Link, RS-232, RS-422, RS-485 and custom networks, a connection with no network, and one with no address.

**Fine.** `125` on PROFIBUS. **Not fine.** `126`: `-T01: 126 is not an address on PROFIBUS, which has numbers from 0 to 125`.

**To put it right.** Type the right address, or choose the right network.

**Settings.** None of its own.
