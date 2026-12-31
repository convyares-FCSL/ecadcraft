# Checks: PLC

What each check on PLC nodes, slots, channels and addresses means, in the order of the [list](../checks.md#plc). How they work is in
[PLC nodes, slots and signals](../plc.md). Every tag, address and pin in the examples is made up.

None of the checks on a channel is raised for one marked **Not used**.

## Slot number given twice in one node

**What it means.** Two modules are drawn in one place of the node. Only one can be plugged in there, and the automatic addresses of both
come out the same or follow on wrongly.

**The rule.** The slots of a node are grouped by their number. Where a number has two or more, each after the first is a row, which names
them all.

**What it leaves out.** A slot whose number the node does not have: [that is its own row](#slot-number-its-node-does-not-have). ECAD
refuses a number that is taken when you type it, so this comes from a merge or an import.

**Fine.** -N01 with slots 1, 2 and 3. **Not fine.** -A03 and -A04 both in slot 2: `-N01 slot 2 is given to -A03, -A04`.

**To put it right.** **Move to free slot** gives the later one the next free number, while the node has one. Or type its **Slot**.

**Settings.** None of its own.

## Two CPUs in one PLC node

**What it means.** The node has more than one CPU. A node is run by one: a second is most often a new PLC that was put in a node that
was there, and then its slots and addresses are counted with the wrong CPU.

**The rule.** The slots of PLC type CPU in each node are counted. A node with two or more is one row, at the second by slot number, which
names them all.

The **PLC** screen asks before it adds the second, when CPU is picked for a slot of a node that has one. Place Symbol gives a CPU a node of
its own. A command that puts one in the node is done, and its reply says how many CPUs the node has now.

**What it leaves out.** CPUs in different nodes, and a CPU in no node. A bus coupler is no CPU.

**Fine.** -N01 with one CPU and -N02 with another. **Not fine.** Both in -N01: `-N01 has 2 CPUs: -N01S00, -N01S05`.

**To put it right.** Give the second its own node (**Node**, in Properties). For a redundant pair, or a second CPU that is meant to share
the node, [ignore the row](../checks.md#ignoring-a-row).

**Settings.** None of its own.

## Slot names a node that is not in the project

**What it means.** The slot says which node it is in, and there is no such node. It has no automatic addresses and is on no node page.

**The rule.** The node stored on the slot is not in the project.

**What it leaves out.** A slot in no node: [that is counted on its own](#plc-slots-in-no-node). Deleting a node takes its slots out
of it, so this comes from a merge.

**Fine.** -N01S02 in -N01. **Not fine.** One branch deleted -N01 while the other gave it a slot: `… names a node that is not in the project`.

**To put it right.** **Put in node…** asks for the node. **Take out of node** leaves it in none.

**Settings.** None of its own.

## Slot number its node does not have

**What it means.** The slot is numbered past what the node can hold, or has no number. The node cannot be built as it is drawn.

**The rule.** The slot's number is compared with the node's first and last slot, which its **Slot limit** gives. One outside them is a row, and so
is a slot in a node with no number.

**What it leaves out.** Whether the slots before it are filled: a gap is right. What the backplane can supply:
[Power](power.md) has that.

**Fine.** Slot 5 in a node with slots 0 to 8. **Not fine.** Slot 9 in it: `-N01S09 has slot number 9; -N01 has slots 0–8`.

**To put it right.** **Raise slots** raises the node's limit to reach the slot, where the part allows more. **Move to free slot** gives the
slot the next free number, where there is one.

**Settings.** None of its own. The limit is the node's own **Slot limit**, in its Properties.

## PLC slots in no node

**What it means.** The slots belong to no node, so they have no slot number to go by, no automatic address and no tag by their node.

**The rule.** The PLC slots with no node are counted. One row with the number.

**What it leaves out.** A slot that names a node that is gone. A CPU and a bus coupler: they start a node of their own.

**Fine.** Every slot in -N01 or -N02. **Not fine.** Two placed with **Node** `None`: `2 PLC slots are in no node`.

**To put it right.** **Put in node…** asks for the node of each.

**Settings.** None of its own.

## Channel drawn twice

**What it means.** One channel of a module is on the drawing in two places. It has one set of terminals, so two circuits are planned onto one
input or output.

**The rule.** The cells that show a channel are counted over all pages. More than one is a row, which says where they are.

**What it leaves out.** A channel that is drawn nowhere.

**Fine.** Channel 3 of -N01S01 at 110/B4. **Not fine.** It is at 112/C2 too: `-N01S01 channel 3 is drawn twice (110/B4, 112/C2)`.

**To put it right.** **Move to free channel** gives the second one the next free channel of the slot. Or delete it, and use a
[reference arrow](../wires.md) to carry the wire to the other page.

**Settings.** None of its own.

## Channel beyond the slot's count

**What it means.** A channel is drawn that the module does not have.

**The rule.** The highest channel drawn is compared with the slot's **Channels**. Past them it is a row, one for each slot.

**What it leaves out.** Channels that are listed and not drawn.

**Fine.** Channel 15 on a slot of 16 whose first channel is 0. **Not fine.** Channel 16 on it: `-N01S01 has channel 16 drawn; it has 16
channels`.

**To put it right.** **Raise channels** gives the slot as many as are drawn, if the part has them. Otherwise draw the circuit on another slot. A slot
has at most 256.

**Settings.** None of its own.

## Channel drawn as another PLC type

**What it means.** The channel is an output and its cell on the page is an input's, or the like. The wiring drawn does not suit what the
module does.

**The rule.** The kind of the channel (DI, DQ, AI, AO, IO-Link, position, measurement) is compared with the kind its cell draws. A
difference is a row for each such cell.

**Exceptions.** Any signal of the same kind is right: a Pt100 and a 4..20 mA are both analogue inputs, and how it is wired is your
choice.

**What it leaves out.** A cell that can stand for any kind, and a channel whose kind is not known.

**Fine.** Channel 0 of a DI slot drawn as a digital input. **Not fine.** The same channel set to DQ after it was drawn: the row says what it is and what
it is drawn as.

**To put it right.** Set the right **Channel type** in the channels table, or delete the cell and draw the channel again with the right
one.

**Settings.** None of its own.

## Channel range with the same minimum and maximum

**What it means.** The range gives one value for the whole signal, so nothing can be read from it. One of the two was mistyped.

**The rule.** The **Min** and **Max** of a channel with a range are the same.

**Exceptions.** A range that runs downwards is right: `100..0 %`, for a signal that acts in reverse.

**What it leaves out.** A range with only one of them, or only a unit.

**Fine.** `0..10 bar`. **Not fine.** `10..10 bar`: `-N01S04 channel 0: the minimum and maximum of 10..10 bar are the same`.

**To put it right.** Type the right **Min** or **Max** in the channels table.

**Settings.** None of its own.

## PLC common with no wire

**What it means.** A channel's signal needs a way back. When nothing is wired to the common of a used input, the circuit is
never closed: the sensor switches and the input stays off. A relay output's common is where its supply comes in, so without
it the output switches nothing.

**The rule.** A slot's [terminals](../plc.md#terminals-of-a-slot) say which channels each common serves. When at least one of
them is used (a wire joins it to something else) and the common has no wire that joins it to something else, it is a row,
whether the common is drawn or not.

**What it leaves out.** A slot with no terminals given: ECAD does not guess that it has a common. A common whose channels
are all spare, reserved or marked not used. A return the slot gives at the channel itself, drawn as a point of its cell.

**Fine.** Common `9` serves channels 0-3, channel 0 has a sensor, and `9` is wired to 0V. **Not fine.** The same with nothing
on `9`: `-N01S01 common 9 has no wire; its channel 0 is used`.

**To put it right.** Draw the common if it is not drawn yet (**Draw them on this page** in the slot's Properties) and wire it.
Where the part joins the common inside to another terminal, take it out of the slot's terminals, or ignore the row.

**Settings.** None of its own.

## Address blocks overlap

**What it means.** Two slots of one CPU have the same bytes. The program would read one module's inputs as the other's.

**The rule.** Each slot takes a block of input bytes, of output bytes, or of both. The blocks of all the slots of a CPU, over all its nodes, are
compared, inputs with inputs and outputs with outputs. A slot whose block shares a byte with that of a slot before it is a row, which names the first
such slot.

**What it leaves out.** Slots of different CPUs. Inputs against outputs: `I2.0` and `Q2.0` are two addresses. A slot with no block.

**Fine.** -N01S01 with input bytes 0 and 1, and -N01S02 from byte 2. **Not fine.** -N01S02 with a **First input byte** of 1 typed: both have byte 1.

**To put it right.** **Move after the others** starts the slot after the last block in use. **Unpin** clears its typed first byte, and it
follows the slots before it again.

**Settings.** None of its own.

## Address given twice

**What it means.** Two channels of one CPU have one address. A command to one switches the other, or a sensor is read in the wrong place.

**The rule.** The addresses of all the channels of a CPU are compared, typed and automatic. Two or more that share one, with at least one of
them typed, are a row. `%I2.0` and `I2.0` are the same address.

**What it leaves out.** Two automatic addresses that meet: their blocks overlap, and [that row](#address-blocks-overlap) says it. Channels of
different CPUs.

**Fine.** `I2.3` typed on a channel, and no other has it. **Not fine.** Channel 3 of -N01S02 has it by itself: `I2.3 is the address of -N01S01
channel 0 (typed), -N01S02 channel 3`.

**To put it right.** **Clear the typed address** gives the channel its automatic one. Or type another.

**Settings.** None of its own.

## Address block past byte 65535

**What it means.** The slot's addresses run past the last byte ECAD gives, so none of its
channels gets one.

**The rule.** The slot's first byte and the bytes it needs go past byte 65535.

**What it leaves out.** The limit of your CPU, which is often much lower: ECAD does not know it.

**Fine.** A slot of 2 bytes from byte 65534: it ends at 65535. **Not fine.** The same slot from byte 65535: `…'s block passes byte 65535`.

**To put it right.** **Unpin** clears the typed first byte, and the slot follows those before it. Or type a lower one.

**Settings.** None of its own.

## Used channels with no address

**What it means.** Something is wired to these channels and the lists give no address for them. The programmer has to ask.

**The rule.** The used channels of the slots in nodes that have neither a typed address nor an automatic one are counted. One row with the
number.

**What it leaves out.** A project that gives no addresses: with its **Address style** at `none`, a slot at `none` is not counted. Slots in
no node, which have [a row of their own](#plc-slots-in-no-node). Spare and reserved channels.

**Fine.** The address style is `byte.bit`, and every channel has one. **Not fine.** The project gives addresses, one
node is set to `none`, no address is typed and 12 of its channels are used: `12 used channels have no address`.

**To put it right.** **Set address style** picks one for the node. If this project gives no addresses, set its own **Address
style** to `none`.

**Settings.** **Address style**, for the project in **Settings ▸ PLC ▸ Addresses**, for a node or a slot in its Properties.

## Wire runs through a PLC slot

**What it means.** A wire that starts at a channel goes on across the module's box. It looks as if the module joined the two, which it may not.

**The rule.** A wire joined to a point of a channel has a line that passes more than 0.5 mm inside the frame of the slot on that page, and
is joined at both ends.

**What it leaves out.** A wire of something else that crosses the box. A slot whose frame is hidden.

**Fine.** The wire of channel 2 leaves the box at its own point. **Not fine.** It goes down through the box to a terminal under it: `Wire 24V-07 runs
through -N01S01 channel 2 to -X1:4`.

**To put it right.** Draw the wire round the box. If the two are meant to be two wires, delete it and draw one to each.

**Settings.** None of its own.

## PLC texts too large for their cells

**What it means.** The texts on the page run into their neighbours, or into what is above and below them, and cannot be read.

**The rule.** An address, at the size set for it, is wider than its channel's cell less 2 mm. Or the point labels are higher than 4 mm, or
the addresses higher than 9 mm, which is more than the band of the box they are in has room for. One row for each of the three and for each
box on a page.

**What it leaves out.** The channel descriptions, which run upwards. Nothing is made smaller for you: the size is yours.

**Fine.** `I2.3` in a cell of 20 mm. **Not fine.** `%IX1023.15` at a height of 5 mm in it: the row gives the width of the cells and the height
of the text. Nor point labels of 5 mm: `-N01S01: point labels at 5 mm are too high for their band`.

**To put it right.** Make the text smaller, choose a shorter **Address style**, or draw the cells further apart.

**Settings.** The **address** and **point label** text styles, in **Settings ▸ Text and tags ▸ Texts**.

## No room for a wire's number at a PLC slot

**What it means.** The labels of the wires on a slot stand in one row. This wire is too short for its own, so it stands out of the row
or over what is next to it.

**The rule.** The line from the slot's terminal, up to its first corner or its end, is shorter than 5 mm and the length of the wire's
label together.

**What it leaves out.** A wire with no label. A label somebody moved or lined up. A wire that leaves the slot sideways. A busbar.

**Fine.** `24V-07 1.5 BU` is 22 mm long and its wire goes up 30 mm from the slot. **Not fine.** The wire turns after 20 mm.

**To put it right.** Move what the wire goes to further from the slot, or move the label by hand. A shorter label helps too: leave the
size or the colour out of it.

**Settings.** **Labels in one row at a PLC slot**, in **Settings ▸ Wires and cables ▸ Wire labels**: with no row there is no such note.
What a label shows is beside it, and its height is the **wire label** text style.

## PLC variable given twice in one PLC

**What it means.** Two channels of one PLC have one name in the program. The programming tool refuses the second, or takes both for one.

**The rule.** The PLC variables of all the channels of a CPU, over all its nodes, are compared without capital letters. Each of those that share
one is a row. The slots in no node are compared with each other.

**What it leaves out.** The same name in two PLCs. ECAD refuses a second one when it is typed, so this comes from a merge.

**Fine.** `Pump_Run` and `Pump_Fault`. **Not fine.** `Pump_Run` on two channels: `-N01S01 channel 0: "Pump_Run" is also the PLC variable of
-N01S02 channel 3`, and the same the other way round.

**To put it right.** **Go to its cell** opens the channel's PLC variable, ready to type another.

**Settings.** None of its own.

## PLC variable an export leaves out

**What it means.** The channel has a name the tag table cannot hold, so the exported file lacks it.

**The rule.** The name is longer than 128 characters, or holds a control character such as a line break.

**What it leaves out.** What your programming tool allows: many take fewer characters, and no spaces. Neither ECAD nor this check knows
which one you use.

**Fine.** `Pump_Run`. **Not fine.** A name pasted with a line break in it: the row names the slot and the channel.

**To put it right.** **Go to its cell** opens the channel's PLC variable. Type a shorter one, or without the break.

**Settings.** None of its own.
