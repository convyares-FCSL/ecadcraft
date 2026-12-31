# Checks: terminal strips

What each check on terminal strips means, in the order of the [list](../checks.md#terminal-strips). How strips are drawn and
kept is in [Terminal strips](../terminal-strips.md). Every number in the examples is made up.

Two potentials joined on a strip is a wiring fault, not one of these: see [Net joins two
potentials](nets.md#net-joins-two-potentials).

## More terminals than the strip offers

**What it means.** More terminals are drawn than the strip has. The BOM and the terminal plan go by the strip's offer, so
the panel builder is short of terminals.

**The rule.** The positions drawn are counted for each terminal type and compared with **Terminals offered**. A position
with several levels counts once. When the offer has only feed-through and PE terminals, and only those are drawn, the
two are counted together.

**What it leaves out.** A strip with no offer: it has as many as are drawn. A strip with fewer drawn than offered: the
others are spares.

**Fine.** `12+2PE` offered, 10 feed-through and 2 PE drawn: 12 of 14. **Not fine.** 16 drawn on the same strip: `-X1: 16
terminals drawn, strip offers 14`.

**To put it right.** **Offer drawn** in the row raises the offer to what is drawn. Or delete the terminals that do not
belong, or move them to another strip.

**Settings.** **Terminals offered**, in the strip's Properties.

## Terminal strip with one terminal

**What it means.** A strip of one is seldom meant. Often each terminal got a tag of its own (-X1, -X2, -X3) where one
strip was wanted, and each then has its own plan and end stops.

**The rule.** The strip has one position drawn, PE terminals counted in.

**What it leaves out.** Spares in the offer: a strip with one terminal drawn and 11 spare has the row too, until a
second is drawn.

**Fine.** -X1 with terminals 1 to 6. **Not fine.** -X4 with terminal 1 alone: `-X4 has one terminal; a terminal placed
with the same tag is the strip's next position`.

**To put it right.** Give it the tag of the strip it belongs to and choose **Make it the same device** ([One strip out
of two](../terminal-strips.md#one-strip-out-of-two)). Ignore the row where one terminal is right, such as a single
earth terminal.

**Settings.** None of its own.

## Terminal drawn twice

**What it means.** Two terminals on the page have one number on one strip. Only one is in the panel, and the wires of
both are listed at it.

**The rule.** Two symbols of one strip have the same position. It is looked at for terminals with one level and no
break; the others are [Terminal level drawn twice](#terminal-level-drawn-twice).

**What it leaves out.** One number on two strips: -X1:3 and -X2:3 are two terminals.

**Fine.** -X1:3 and -X1:4. **Not fine.** Two symbols numbered 3 on -X1: `-X1:3 is drawn twice`.

**To put it right.** Type another number on one of them, or delete it. **Renumber strip** in the row opens the strip's
numbering, which counts them again.

**Settings.** None of its own.

## Terminal level drawn twice

**What it means.** One level of a terminal with several levels, or one fuse or disconnect terminal, is on the drawing
twice. The block has it once.

**The rule.** Two symbols show the same level of one position of one strip.

**What it leaves out.** The levels of one position drawn apart, each once: that is how they are drawn on several pages.

**Fine.** -X1:2.1 on one page and -X1:2.2 on another. **Not fine.** Both numbered 2.1: `-X1:2.1 is drawn twice`.

**To put it right.** **Move to next free** in the row gives the second one the next free level. Or type its number, or
delete it.

**Settings.** None of its own.

## Terminal level with one clamp

**What it means.** A level has two clamps, one for each side of the strip. This one is drawn with a single point, so
ECAD can't tell which side a wire is on.

**The rule.** The points drawn for one level are on fewer than two clamps.

**What it leaves out.** A clamp with no wire: the point is there, and [Connection point not
connected](nets.md#connection-point-not-connected) says it.

**Fine.** The terminals in ECAD's library: each has a clamp at both ends. **Not fine.** An own symbol with one point:
`-X1:5 is drawn with one clamp; draw it with a symbol that has two`.

**To put it right.** Change the symbol to one with two clamps, or add the second point in the [symbol
builder](../library.md#draw-a-new-symbol).

**Settings.** None of its own.

## Position mixes terminal types

**What it means.** The symbols at one position are of two terminal types. One position is one block, so one of them is
wrong, and the BOM buys the wrong block.

**The rule.** The first symbol gives the position its type. A symbol of another type at that position has the row.

**What it leaves out.** The other levels of one type, drawn apart. A part chosen for the terminal: the types of the
symbols are compared, not the parts.

**Fine.** Position 4 with the two levels of a two-level terminal. **Not fine.** Position 4 with a feed-through terminal
on one page and a level of a two-level terminal on another: the row names the position and both types.

**To put it right.** **Move to new position** in the row makes the second one a terminal of its own. Or change its
symbol to the type of the first.

**Settings.** None of its own.

## Jumper bar names a level the position lacks

**What it means.** A jumper bar is said to be on a level its terminal does not have, so it joins nothing there.

**The rule.** Each position a bar names with a level is compared with the levels of that position's type.

**What it leaves out.** A level that is there and not drawn: the bar joins it all the same. A position that is not
there: [Jumper bar names positions the strip lacks](#jumper-bar-names-positions-the-strip-lacks).

**Fine.** `1.2-3.2` where 1 to 3 are two-level terminals. **Not fine.** `2.2` where 2 is a feed-through terminal: `-X1:
jumper bar 1 names 2.2, but -X1:2 has 1 level`.

**To put it right.** **Drop missing levels** in the row takes them off the bar, and **Delete jumper bar** takes the
bar off. Or give the position a terminal type with that many levels.

**Settings.** None of its own.

## Strip names a terminal type no library has

**What it means.** The strip's offer or one of its part lines is for a terminal type the project does not know, so those
terminals are missing from the plan and the BOM.

**The rule.** Each type in **Terminals offered** and in the strip's terminal parts is looked up among the terminal types.
A strip has one row, with how many are not found.

**What it leaves out.** Which type it was: the row gives the number only. The symbols drawn: they carry their type.

**Fine.** `12+2PE`, two types ECAD has. **Not fine.** An offer from another project that used a type of its own: `-X1: 1
offer or part entry names a terminal type no library has`.

**To put it right.** Type **Terminals offered** again with types you have, and choose the parts again.

**Settings.** **Terminals offered**, in the strip's Properties.

## Strip without the accessories its rule places

**What it means.** You set a rule for end stops, end plates or partitions, and this strip has not got them all. What is
missing is not on the BOM.

**The rule.** The rule ticked in Settings is worked out for the strip as it is now and compared with the accessories
placed. The rule itself is under [Place by rule](../terminal-strips.md#place-by-rule).

**Exceptions.** A partition is not asked for where a jumper bar passes or an end plate stands.

**What it leaves out.** Every strip while no rule is ticked. Accessories beyond the rule: what you placed yourself is
yours. Two neighbours of which one has no known potential.

**Fine.** End stops ticked, and one at each end. **Not fine.** Only the first one is there: `-X1 does not have what its
rule places: 1 end stop`.

**To put it right.** **Place them** in the row.

**Settings.** The four ticks of the rule, in **Settings ▸ Terminals and connectors ▸ Strips**.

## Jumper bar crosses a partition

**What it means.** A partition stands between two terminals that a jumper bar joins. The two do not fit together, and the
partition is there to keep them apart.

**The rule.** A partition is after a terminal that is between the first and the last terminal of the bar.

**What it leaves out.** An end plate or a marker. Whether the partition has a slot for the bar: ECAD does not know.

**Fine.** A bar 1 to 3 and a partition after 3. **Not fine.** The same bar and a partition after 2: `-X1: jumper bar 1-3
crosses the partition after 2`.

**To put it right.** **Split jumper bar** in the row makes two bars, one on each side, or **Remove partition** takes it
off. Splitting parts the net.

**Settings.** None of its own.

## Jumper bar names positions the strip lacks

**What it means.** A jumper bar is longer than its strip, or names terminals that are gone. It is bought too long.

**The rule.** Each position the bar names is looked up on the strip, drawn or spare.

**What it leaves out.** A spare: it is a terminal, and a bar may be on it.

**Fine.** A bar `1-5` on a strip that offers 12 and has 4 drawn. **Not fine.** `4-6` on a strip of 5: `-X1: jumper bar
4-6 names 6, which -X1 does not have`.

**To put it right.** **Drop missing** in the row makes the bar shorter, and **Delete jumper bar** takes it off. Or raise
**Terminals offered**.

**Settings.** None of its own.

## Fuse terminals that are devices of their own

**What it means.** A fuse terminal has a tag of its own, such as -F5, and is on no strip. That is right for a fuse
holder that stands alone. One that stands in a strip is missing from that strip's plan.

**The rule.** Devices drawn with the fuse terminal's symbol and on no strip are counted. The project has one row.

**What it leaves out.** Fuse holders and fuses drawn with other symbols. Where the terminal stands on the rail: ECAD
can't tell which case it is, so this is a note.

**Example.** Three fuse terminals tagged -F5, -F6 and -F7: `3 fuse terminals are devices of their own`.

**To put it right.** **Make strip position** in the row makes them positions of a strip. Leave them, and ignore the row,
where each has its own place.

**Settings.** None of its own.

## Fuse positions without a rating

**What it means.** Nobody wrote which fuse goes in, so the panel builder has to ask, and the wires behind it can't be
checked against it.

**The rule.** The fuse terminals drawn on strips that have no **Rating** are counted. The project has one row.

**What it leaves out.** Spare fuse terminals, and fuses that are devices of their own.

**Fine.** -X2:1 to -X2:4, each with `2 A`. **Not fine.** Two of the four blank: `2 fuse positions have no rating`.

**To put it right.** Type the rating in the **Rating** column of **Project ▸ Terminals**.

**Settings.** None of its own.
