# Checks: connectors

What each check on connectors means, in the order of the [list](../checks.md#connectors). How connectors are drawn is in
[Connectors](../connectors.md). Every number in the examples is made up.

A connector has two halves, a socket and a plug, and each half has the same pins. A connector drawn as one half only is
right: the other half belongs to what it plugs into.

## Connector pin drawn twice on one half

**What it means.** One pin is on the drawing twice. The connector has it once, so one of the two is another pin.

**The rule.** Two symbols show the same pin of the same half, and one of these holds:

- both are on one page, whatever their wires;
- they are on two pages, and one of them has no wire.

**Exceptions.** A pin drawn again on another page with the same wire or the same net has no row: the circuit is drawn on
from there.

**What it leaves out.** A pin of the socket and the same pin of the plug: they are mates. Two pages with different
wires: [the next check](#connector-pin-drawn-on-two-pages-with-different-wires).

**Fine.** -X10.S:1 to -X10.S:4, each once. **Not fine.** Two symbols of -X10.S:3 on one page: `-X10.S:3 is drawn twice`.

**To put it right.** **Move to next free** in the row gives the second one the next free pin. Or type its pin, or delete
it.

**Settings.** None of its own.

## Connector pin drawn on two pages with different wires

**What it means.** Two circuits use one pin. As drawn they are joined there, and whoever wires it finds two wires for
one contact.

**The rule.** One pin of one half is drawn on two pages or more, each with a wire, and the wires are not on one net
without the connector itself. Each of the drawings has a row, which names the pages.

**Exceptions.** Two nets of one potential that is not numbered, such as `PE` on every page, count as one.

**What it leaves out.** Two drawings on one page: that is [drawn twice](#connector-pin-drawn-twice-on-one-half).

**Fine.** -X10.S:1 on pages 4 and 7, both on wire 24V-05. **Not fine.** 24V-05 on page 4 and 24V-09 on page 7:
`-X10.S:1 is drawn on pages 4, 7 with different wires`.

**To put it right.** **Go to** opens the drawing of that row, and **Move to next free** gives it the next free pin. Or
draw the right wire to it.

**Settings.** None of its own.

## Connector halves of two families

**What it means.** The socket is of one kind and the plug of another, so they do not plug together.

**The rule.** The family of the two halves is compared: Plain, M12, D-sub, RJ45, USB-A or USB-B. A half's family is its
symbol's.

**What it leaves out.** A half drawn pin by pin: its pins do not say a family. The parts chosen for the halves, and their
coding (an M12 A and an M12 D).

**Fine.** An M12 socket and an M12 plug. **Not fine.** A D-sub socket and an M12 plug: `-X10's halves differ: D-sub
socket, M12 plug`.

**To put it right.** Change the symbol of the wrong half. With an adapter between them, ignore the row and say so in the
reason.

**Settings.** None of its own.

## Connector halves of two sizes

**What it means.** One half has more pins than the other, so they do not plug together, or some pins go nowhere.

**The rule.** The pin counts of the two halves' symbols are compared.

**What it leaves out.** A half drawn pin by pin: the pins drawn may not be all of them. [Connector pins without a
mate](#connector-pins-without-a-mate) looks at those.

**Fine.** 9 and 9. **Not fine.** A 9-way socket and a 15-way plug: `-X10.S has 9 pins, -X10.P has 15`.

**To put it right.** Change the symbol of the wrong half.

**Settings.** None of its own.

## Connector pins without a mate

**What it means.** A pin is drawn on one half and not on the other. What goes in at one side does not come out at the
other, or it is simply not drawn yet.

**The rule.** The pins of the two halves are compared by name. A connector has one row, with how many are alone and the
first eight of them.

**What it leaves out.** A connector with only one half drawn. Whether the pin has a wire.

**Fine.** -X10.S and -X10.P, both with pins 1 to 4. **Not fine.** The plug drawn with 1 to 3: `-X10: 1 pin has no mate
(S:4)`.

**To put it right.** **Place mates** in the row places the missing pins on the other half. Leave a pin that is not used
there, and ignore the row.

**Settings.** None of its own.

## Connector pin beyond its pin count

**What it means.** A pin number is higher than the connector's number of pins, so the pin, or the number of pins, is
wrong.

**The rule.** The highest pin that is a number is compared with the connector's **Pins**. A connector has one row.

**What it leaves out.** Pins with names (`L`, `N`, `PE`, `A1`). A connector with no number of pins given.

**Fine.** Pins 1 to 4 on a connector of 4. **Not fine.** A pin 5 there: `-X10 has pin 5 beyond its 4 pins`.

**To put it right.** Type the right pin. Or **Set pins** in the row, which sets the count to the highest pin drawn.

**Settings.** **Pins**, in the connector's Properties.
