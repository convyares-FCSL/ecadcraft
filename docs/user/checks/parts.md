# Checks: parts and the BOM

What each check on parts and the BOM means, in the order of the [list](../checks.md#parts-and-the-bom). How the BOM is made is in
[Reports](../reports.md#the-bom). Every part number in the examples is made up.

## Required fields left blank

**What it means.** The project says that a field has to be filled in, and some objects leave it blank. The drawing or the BOM goes out
with a gap.

**The rule.** For each field set as **Required**, the objects that leave it blank are counted. One row for each field, with the number:
`3 devices have no Location`. For the project's own details: `The project has no Site`.

**Exceptions.** A cable with no length has [a row of its own](cables.md#cable-with-no-length). Some objects are counted in a way of their
own: [Required fields](../checks.md#required-fields) says which.

**What it leaves out.** A field that is not required. A value that is there and wrong: only blanks are counted.

**Fine.** Every device has a Manufacturer Part No, or the field is not required. **Not fine.** Seven part lines without one, with the
field shown as Article No: `7 part lines have no Article No`.

**To put it right.** **Show** opens the list where the objects are. Fill the field in, or clear its **Required** switch if the project
does not need it. **Require none** clears them all.

**Settings.** **Settings ▸ Checks ▸ Required fields**: the **Required** switch and the name each field is shown by.

## Value does not fit its field

**What it means.** A [field of your own](../properties.md#user-fields) is a number or one of a list, and something else is typed in it. The
value is kept and prints as it is, so a list sorted or counted by it can mislead.

**The rule.** Each value in a field whose **Kind** is **Number** that is not a number is a row, and so is each value in a field that is **One
of a list** and is not one of its values. The row says whose it is, the field and the value: `-M1: Torque "tight" is not a number`.

**Exceptions.** A number may have a comma or a point. Capitals count: `shop` is not the `Shop` of the list.

**What it leaves out.** A blank. A field whose kind is **Text**, which anything fits. A field with no name, which is out of sight.

**Fine.** Torque is a number, and says `2,5`. **Not fine.** Fitted is one of `Shop; Site`, and a wire says `Yard`:
`Wire 12: Fitted "Yard" is not in its list`.

**To put it right.** Type or pick a value that fits, add the value to the list, or make the field's **Kind** Text. If it is meant, ignore the
row.

**Settings.** **Settings ▸ Your own fields**: the field's **Kind** and **List values**.

## Typed value differs from the part

**What it means.** The device has a [part taken from a library](../library.md#parts), and a value typed on it is not what the library says of
that part. The typed value is the one that counts. If the part is right, the drawing says something that the panel will not have.

**The rule.** Each rating, size, mounting, hole, heat loss, current, supplier, address or list of contacts that the device and its part both
say, and say differently, is a row: `-Q02: Rated current is 6 A, and its part EX-M04 says 4 A`.

**Exceptions.** None.

**What it leaves out.** A value that the library leaves blank, and one that the device leaves blank. A part that was typed by hand and came from
no library. A part of another kind than the symbol has its own row, [Part and symbol say different kinds](devices.md#part-and-symbol-say-different-kinds).

**Fine.** -Q02 has the part EX-M04, whose setting range goes to 4 A, and nothing else was typed. **Not fine.** Somebody typed 6 A on it later.

**To put it right.** Clear the value: the part's own comes back. Or choose the part that has the value you need. If the value is meant, such as
a device that is set lower than it can go, ignore the row.

**Settings.** None.

## Fuses without an insert

**What it means.** The fuse holder is on the BOM and the fuse that goes in it is not. The panel arrives with empty holders.

**The rule.** The fuses of fuse banks and of terminal strips are counted that no part line serves (**For** names the fuses a line is for),
and the fuse terminals that are devices of their own and have no part line for the insert. One row with the number.

**Exceptions.** It starts with the first insert: while no part line in the project is one, there is no row. A project that lists none
buys them another way.

**What it leaves out.** Whether the insert's rating suits the fuse. A fuse that is a device of one part, holder and insert together.

**Fine.** Bank -F11 of 4 fuses with a part line for `1-4`. **Not fine.** The line is for `1-3`: `1 fuse has no insert`.

**To put it right.** Add an accessory for the insert to the bank or the strip, or add the fuse to the **For** of the line there is.

**Settings.** None of its own.

## One part, two Supplier Part Nos

**What it means.** One manufacturer's part is ordered under two of the supplier's numbers. One of them is likely wrong, or the same thing
is bought twice at two prices.

**The rule.** Everything bought with the same manufacturer and manufacturer part number is compared: the parts of devices, of
panels and of cable glands, and loose parts. More than one supplier part number is a row, with each number and how often it is used.

**What it leaves out.** A part with no manufacturer part number, and entries with no supplier part number. Terminals, connector halves, wires
and cables are not compared.

**Fine.** Contact block AB-1NO with A-0110 on every device. **Not fine.** Four with A-0110 and one with A-0111: `AB-1NO has two supplier
part numbers: A-0110 (4), A-0111 (1)`.

**To put it right.** The row's button uses one number for all of them (**Use A-0110 for all**). Or type the right one where it is wrong.

**Settings.** None of its own.

## Part line names a fuse or position the device lacks

**What it means.** A part is bought for a fuse or a terminal that is not there. Its quantity is wrong, and the fuse it was meant for may
have none.

**The rule.** The names in a part line's **For** are looked up among the fuses of the bank or the terminals of the strip. Those that are
not there make one row for the line.

**What it leaves out.** A line with nothing in **For**.

**Fine.** A line for `1-4` on bank -F11 of 4 fuses. **Not fine.** The bank was changed to 2 fuses: `-F11 line 1 names fuses 3, 4, which -F11 does
not have`.

**To put it right.** **Remove** takes the missing names out of the line. Or type the right ones in **For**.

**Settings.** None of its own.

## Same part listed twice on one device

**What it means.** One part is on two lines of a device. It is bought twice, or it is one line typed twice.

**The rule.** The lines of a device, its main part among them, are compared by manufacturer and manufacturer part number, whatever their
capital letters. Two or more that are the same for the same purpose are a row. Two of a part belong on one line with quantity 2.

**Exceptions.** Lines for other fuses or positions, another half of a connector or another kit are not repeats.

**What it leaves out.** Lines with no manufacturer part number. Lengths: two cuts of a rail are two lines.

**Fine.** -K01 with one line AB-1NO, quantity 2. **Not fine.** Two lines AB-1NO of quantity 1: `-K01 lists AB-1NO on 2 lines: keep one line with
Qty 2`, or 1 if one of them is a repeat.

**To put it right.** **Merge, Qty 2** makes them one line with the quantities added up. **Remove the repeat** keeps one line with its own
quantity. The line kept is the main part when it is one of them, else the first, and its blank fields are filled from the others. When
the lines give a different supplier, supplier part number, description or contacts there is no button: the row says what differs, and you
choose.

**Settings.** None of its own.

## Part on a whole connector and on its halves

**What it means.** The connector has a part, and a half of it has one too. If the first is the complete connector, the halves are bought
twice.

**The rule.** The connector's own part names something to buy, and so does at least one of its halves.

**What it leaves out.** Which of the two is right. A housing on the connector and the inserts on its halves is a good way to list one:
ignore the row.

**Fine.** -X10 with a part for each half and none of its own. **Not fine.** -X10 with CN-16-SET and halves CN-16-S and CN-16-P: `-X10 has a part for the
whole connector (CN-16-SET) and for its halves (CN-16-S, CN-16-P): it may be bought twice`.

**To put it right.** Clear the part of the connector or those of its halves, whichever is not bought.

**Settings.** None of its own.

## No part chosen

**What it means.** The object is on the drawing and names nothing to buy, so the BOM leaves it out.

**The rule.** A device, a connector half, an enclosure, a rail, a trunking run, a busbar or the gland at a cable's end has no part that can
be bought. One row for each.

**Exceptions.** A connector with a part of its own needs none on its halves.

**What it leaves out.** Anything taken off the BOM with **Include in BOM**: that is a choice. A PLC node, which is only its slots. A
terminal strip, whose terminals have their part by their type.

**Fine.** -K01 with a Manufacturer Part No. **Not fine.** -K01 with none: the row names it.

**To put it right.** **Type its part…** opens the object where its part is typed. For a gland, **Open in Settings** opens the gland types: the
part is the type's. If it is not bought on this job, clear **Include in BOM**.

**Settings.** None of its own.

## Cut longer than its stock length

**What it means.** The rail or trunking is sold in lengths shorter than the piece the panel needs. It cannot be made in one piece, and ECAD
never joins two.

**The rule.** A part counted in metres with a **Stock length** is compared with its cut: a rail or a trunking run as long as it is drawn, a
comb busbar as long as the devices it spans, a part line or a loose part by its quantity. A cut longer than the stock length is a row.

**What it leaves out.** A part with no stock length. The [saw cut's loss](../reports.md#parts-cut-from-stock).

**Fine.** A cut of 1.2 m from a stock length of 2 m. **Not fine.** Trunking of 2.4 m drawn, sold in 2 m: `… a cut of 2.4 m is longer than its stock
length, 2 m`. The BOM buys 2 pieces for it, which cover the 2.4 m and are used for nothing else.

**To put it right.** Buy it in a longer length and change the **Stock length**, or draw it as two runs that meet.

**Settings.** None of its own.

## Order qty typed for another Qty

**What it means.** Somebody typed what to order, and the design has changed since. The order may now be too small or too large.

**The rule.** An **Order qty** typed by hand remembers the Qty it was typed for. When the row's Qty is another one now, or the BOM has no
such row any more, it is a row.

**What it leaves out.** An order ECAD works out, and a pack size you picked: both follow the Qty. An order typed for a wire or a cable that
is no longer listed.

**Fine.** `14` typed for a Qty of 12, which is still 12. **Not fine.** The design now needs 15: `…: Order qty 14 was typed for Qty 12; Qty is
15 now`.

**To put it right.** **Show** opens the Parts list. Type the order again to keep it, or pick **Order as worked out** in its list.

**Settings.** None of its own.
