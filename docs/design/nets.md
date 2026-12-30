# Nets, wires and wire numbers

What makes connection points one net, how wires are joined, how wire numbers are kept, and why. How to draw
and number wires is in [../user/wires.md](../user/wires.md); the Checks rows are in
[../user/checks.md](../user/checks.md).

## Routes, wires and nets

Three things are kept apart:

- A **route** is drawing: a line a person draws on one page. Each of its two ends lands on a connection point,
  on another route (a T), or on nothing (an open end).
- A **wire** (in code `Wire`) is a physical conductor between two connection points. Wires come from the
  routes: after each edit, the nets whose lines meet something else than before get their wires worked out again in the
  same step. A wire whose two points are still wired together keeps its number, its length and everything typed on it.
- A **net** is everything electrically joined. It is derived, never stored.

The order a net is wired in is worked out from its lines alone, so the same lines give the same wires whatever order they were
drawn in. It is worked out when what the lines meet changes, and kept otherwise: while a net has the same lines, and they meet the
same connection points, lines and arrows in the same order, its wires stay, wherever its symbols, arrows and pages go. So the
order can be another than the same lines would give drawn anew, and **Automatic** gives that one. The other way, a rule for ties that
no move can turn, has nothing to go by: with two ends alike, only their place on the page tells them apart.

The net is walked along its lines from the device that feeds it: an output of a power supply or a transformer, or the
load side of a protective device. With none on the net, or several, it is walked from an end of its longest way, counted in
T's and points passed. Each point is wired to the one met before it. A contact, a terminal or a connector is no start: which side of
it is fed is on another net, and an edit there would then rewire this one. At a T the way to fewer points comes first (on a tie: left, up, down, right, and in a run from its source the way straight on last). A line
straight from one point to another stays their wire when others land on it: those go to the end they land nearer to, and
only where neither end has room does the wire go by way of them. An earth point that takes more than two wires has the
others wired to it one by one when it has room for all, so that taking one device out does not break the earth of the
next. A point with no room for a second wire is linked to the nearest one in the walk that has room, so a point is over
what it takes only where the lines leave no other way. Lines in a loop are walked round once.
Lengths play no other part.

A net has one wire fewer than its points, and one more for each cable's core whose own line closes a loop. A core keeps the line it
runs along (`Core::line`), set wherever a core is put on a drawn line, so two cables between the same two points are told apart by
what was drawn and not by a guess. The rules:

- The extra wire comes after the others in the net's order. It has its own ends, core, length and id, and the net's number.
- A core named onto a wire without a line has none, and closes no loop. Lines without a core close none either.
- A line that is moved, joined or gets another id hands its core on with its wire. Parted by a device or a T, the core's line is the
  piece its slash crosses.
- A core whose line is erased comes off its wire and stays in its cable, not placed. No other core moves onto or off a wire for it.
- One line carries one cable. A second cable needs a second line.
- Two branches that each put a core on a line of the same pair are both right: the merge gives the second its extra wire.

Why the line is stored: a second conductor between two points is real, and nothing but the line drawn for it says which cable it is.

A person can choose another order. Each wire of the net then keeps the end it is wired from, and the net keeps those wires
through every edit until the choice is cleared: a point that leaves is cut out and its neighbours joined, a point that joins is
wired as the walk has it. The choice is on the wires, so it saves, merges and undoes as they do. It is never refused for the wires
a point then has; the check on the point says that.

A cable's drain core is
the exception: its wire goes to the device the cable's other cores go to, because a screen is terminated where its
cable is, not where the line was drawn to meet another. The page shows the pairing by a stroke across the T's corner, worked out
from the lines and the wires; where the lines leave the way open it draws none, since a wrong one would send a technician to the
wrong terminal.

Why: what a person draws (a line with a T in it) and what an electrician installs (wires from point to point,
each landing on a connection point) are different things. Keeping routes as drawing lets the drawing be tidy
while the wire list, wire numbers and terminal plan stay true to the installation.

## What joins a net

Only stored references join; geometry is never consulted after the drawing step.

1. a route end that lands on a connection point;
2. a route that lands on another route (a T): the route is part of the net;
3. **continuations with the same name**, on any page (names are trimmed and compared without case);
4. a symbol's **bridges**: connection points joined inside the device by its definition. Levels of a terminal and
   a connector pin with its mate are joined by position, whichever of the two the bridging symbol shows, in every
   drawing of the point;
5. **jumper bars** on a terminal strip, which join the positions (and levels) they name.

Nothing else joins:

- **Crossings never connect.** Two routes that cross are two nets, whatever the drawing shows.
- A loose end lying on another route is **not** joined. The page marks it and the Checks tab lists it as
  *Looks connected*, with a fix that joins it.
- A connection point with nothing on it is a net of its own and has no wire number.

## Joining while drawing

When a line is drawn, each of its ends is resolved in this order:

1. **A connection point there:** the end lands on it.
2. Otherwise, what meets at that point:
   - nothing: a deliberate open end;
   - exactly one free end of another route: the new line **extends that route** (one route, one wire);
   - the middle of another route, or several free ends: the end **lands on that route** (a T).
3. **Reverse T:** a free end of another route lying on the new line's middle lands on the new line.

**Placing a symbol** (a device's symbol, a project symbol, a continuation): a free route end lying on one
of its new connection points lands on that point, in the same transaction. Ends already on a point or on
another route are left alone.

Joining can be switched off for one drawing (the Wire tool's **Join** keyword, or `join: false` in the `wire`
JSON form). Then only step 1 runs and the ends stay open where they meet other lines.

A join is **refused, with nothing written**, when it would contradict what the wires already carry:

- the two nets carry different potentials ("joining them would short them");
- both nets have different fixed wire numbers.

Every refusal names the way out: draw with joining off, or end the line on a connection point. Ends where a
cable reference sits are never joined.

`joinwires` repairs what already meets: two open ends at a point become one route; an open end on a route's
middle, or three or more ends, become a T.

Why these rules: wires that look joined should be joined, but a join must never silently short two potentials
or lose a number someone fixed by hand. A refusal with a way out is better than a guess.

## Keeping nets current

Nets are kept up to date with every op, never rebuilt per edit:

- A **join** (an end attached, a continuation named into a group, a bridge added) unites two nets at once: the
  smaller net's members are relabelled into the larger.
- A **cut** (an end detached, something removed, a continuation renamed out of a group) only marks the net
  suspect. Once per step, a search runs from each side of each cut, smallest first; searches that meet join.
  The parts that fell off become new nets. A cut costs about twice the smaller part when the net splits, and
  the net's size when it does not; never the project.
- Every op that does not touch connectivity changes nothing.
- What joins inside a device is read from its record, its symbols, their items and their definitions. An op on any of
  those cuts the points concerned as they were and joins them as they are, so the order of a step's ops never
  matters: a merge writes a symbol's definition after the symbol, a person's edit before it.

A full build happens on open, reload, branch switch, merge and Restore. A merge and a Restore write the difference of
two states, not one edit: after either, after its undo or redo, and after the steps since the last snapshot are read
back on opening, the kept nets are compared with a full build, which replaces them if they differ, so no missed update
leaves a wrong net there. Steps that changed nothing the nets are built from (`Connectivity::reads`: texts, places, pages,
styles and the project's properties join nothing) leave nothing to compare, and nothing is built. Every other step (an
edit, its undo and redo) and a look at an older version keep to the updates per op: the comparison costs in proportion to
the project, which one edit must not. Tests compare the kept nets with a full build, and the full build with nets worked
out the slow, plain way, after each step of random edits, undos, refusals, Restores and merges.

## Wire numbers

A **wire number** is what a net carries and every one of its wires shows (`24V-07`). Wire numbers are
**stored** on the wires, not derived. Why: people mark them on real wires, so once issued they are user data;
adding a wire must never renumber others.

The **numbering pass** runs inside every ECAD commit, after the command's own ops, on the nets that step
touched only, and adds its ops to the same step, so one undo takes back the wire and its number. It never runs
on undo, redo, replay or open.

| Situation | Result |
| --- | --- |
| a new net | the next free number of its scope |
| a wire added to a numbered net | it gets the net's number |
| two automatic nets join | the lower number is kept, one in the net's own potential's sequence before any other; a number another net still carries is not brought along. The reply and the command line say which was dropped |
| a fixed and an automatic net join | the fixed number wins |
| two different fixed numbers meet | nothing is rewritten and the net shows the lower; Checks reports it |
| an automatic net splits | the larger part keeps the number, the other gets the next free |
| a fixed net splits | both keep it; Checks reports it |
| the net's potential changes | an automatic number with another prefix gets the next free of the new potential |
| settings change | nothing until Renumber Wires |

The project chooses what one number counts (`wiring.number_by`): per net, or per wire, where each wire of a
net is its own group. Switching it renumbers in the same step. The numbering scheme is by potential, by page,
or by page and column.

**A typed number already used by another net is never a dead end:** the person can swap numbers, take the
next free number, or join the nets with a pair of continuations named for the number (offered only when that
makes sense electrically, otherwise with the reason).

## Potentials and continuations

A net's potential is the potential its wires carry most, or else the name of a continuation in it that is in
the potentials table. Only names in the table give a potential: a signal continuation (`MOTOR-RUN`) does not
become a number prefix. A continuation whose name is neither a potential nor its net's own number is placed,
never refused, and shows on the Checks tab as a warning.

## Wire labels

Labels are derived when a page is drawn, never stored, and only the page on screen is drawn. The project's
label rule says whether a net is labelled once per page (`net`, the built-in) or every wire is (`each`, with a
shortest labelled length). In both, every net drawn on a page is labelled there at least once, and a wire with
its own size or colour gets its own label. Labels never touch another label or a wire.

## Why it scales

Each kept structure says which ops change it and does nothing for the rest: nets from connectivity ops, labels
from route, wire and wiring-setting changes on the pages concerned, looks-connected marks from route and cable
reference changes on the page drawn. Nothing scans the project per edit.

Background: [archive/designs/](../archive/designs/) holds the original connectivity and wire-joining designs.
