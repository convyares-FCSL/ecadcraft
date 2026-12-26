# Checks

ECAD checks the project as you draw: open ends, wires that only look connected, duplicate numbers
and tags, missing parts, rating problems and more. Nothing is refused for these: a check is a note
on the drawing, never a block on your work. Every check is worked out from the project. Any check can be
[turned off](#turning-a-check-off) and any row can be [ignored](#ignoring-a-row).

## Where to see them

- **The bottom bar's checks counter** shows the number of errors (red) and warnings (yellow), or
  `No problems`. Click it to open the Checks screen from anywhere. The count follows a moment after each edit.
- **The Checks screen** (Release ▸ **Checks**, beside Output and Revisions): every check in the project as a
  table, with what was found, on what, where (a click goes there) and its fix buttons. Group the rows by
  severity, message, object or page; show only **Errors**, **Warnings** or **Notes** with the chips, or the **Ignored** rows; filter
  by words with the search field; and choose which kinds are listed with **Show** (**All kinds** or **Some
  kinds**).
- **Properties** shows only the checks about what is selected, each once, at the end of its level: the
  page's under Page, the device's under Device, and the selected symbol's connection points' under Symbol.

Selecting a check marks it on the page; going to one shows its page with the place ringed. On a
report page of several sheets the right sheet is shown.

The Release dialog shows the same checks grouped for a release; see [releases.md](releases.md).

## Showing it on the page

**Draw ▸ Check ▸ Show** picks something out over the drawing until you press the button again. It follows your edits and the page
you turn to, records nothing and never prints. The bottom bar says how many there are and on which pages.

- **Potential**: select a wire first; every line of its potential has a band along it.
- **Open ends**: a ring at every free line end and at every connection point nothing is on. A point
  [marked not used](wires.md#draw-a-wire) and a supply's feed have none, as in the list.
- **Representations**: select a symbol first; every symbol of its device has a dashed outline.

Typed: `showonpage {"what": "potential", "potential": "24V"}`, `{"what": "open_ends"}`,
`{"what": "symbols", "device": "-K01"}`, `{"what": "nothing"}`.

## Ignoring a row

A row that is meant can be ignored: press **Ignore** at its end, or pick it and press **Ctrl+I**. Type a reason if it is
worth one, then **Enter** (or **Ignore**); **Esc** leaves the row as it was. The row leaves every counter, Properties and
the release. It stays listed under the **Ignored** chip with its reason; **Put back** there (or **Ctrl+I**) restores it.
Undo works on both.

An ignored row comes back by itself when what it was about changes: a third potential on the bar, another wire on the
point, 340 W where it said 320 W. Renaming a tag, moving a symbol or renumbering a page changes nothing it was about, so
it stays ignored. If the fault goes and comes back exactly as it was, it is still ignored. Deleting the object
removes the ignore with it, and Undo brings both back. A count row (`12 nets have no number`) is back when its number
changes; to be rid of it, turn the check off.

## Turning a check off

Settings ▸ Checks lists every check under **Which checks run**, in the groups below, each with a switch. A check that is
off makes no row, is in no counter and holds no release. The switch is kept in the project; once the project has a company
standard, **Change at** chooses whether it changes this project or the standard. **From** says which level decided, and
**Reset** takes this level's choice away again. The project's choice stands over the standard's.

This is not the **Show** menu of the Checks screen, which only shortens the list you are looking at.

To silence one potential and keep the checks on for the rest, clear its **Check** in **Wiring ▸ Potentials**
([Wires](wires.md), "Leaving a potential out").

A release says how many rows are ignored, which checks are off and which potentials are left out, in its dialog, on the revision and in its folder
([releases.md](releases.md)).

## Required fields

Any field but an object's identity may be left blank while you work. Whether a complete object needs a
field is a setting per field: **Required** (Settings ▸ Checks ▸ **Required fields**; typed `fieldrule`).

**Required fields** lists the object types on the left, each with how many of its fields are required
(`4/6`), and the chosen type's fields on the right: **Field**, its **Required** switch, **Shown as** (empty:
the field's own name), **From** (Built-in, Standard or Project: the level the value comes from) and, on a
field the project changes, **Reset** (the company's value applies again). The chips over the table show
all fields, the required ones, the renamed ones, or the ones this project changes; Find narrows them by
name. Under the table are the type's identity fields, always needed, so they have no switch. At the top
the company line names the standard and how many fields the project changes; **Apply company
defaults…** asks first, then removes every project change in one step (undo brings them back). Each
switch, name and Reset is one step too. A revision open or writes off shows the screen read only. A required field that
objects leave blank is one Checks row, `required-blank` (Note, count), worded with the field's name as
the project shows it: `7 part lines have no Article No`, `3 devices have no Location`. A field that is
not required lists nothing. A cable's length is the exception: each cable with none is a row of its own,
`cable-no-length`, at the cable. The fields and their built-in choice are in
[the field reference](../reference/fields.md).

Each field may also be given the name it is shown by (a company may call Supplier Part No
"Article No"); the stored field keeps its own. The name is used wherever the field is a heading or a
label: the Checks rows, the BOM, wire and cable reports and their CSV (the BOM's Description, Qty, Unit, Manufacturer,
Manufacturer Part No, Supplier and Supplier Part No columns are the part line's fields; the cable report's Cable type, Cores, Manufacturer,
Length and Shield the cable's; the wire report's Wire number, Size, Colour, Potential and Wire
type the wire's, the first four also in the Wires tab; the BOM's CSV its Pack size and the device's Function), the PLC channel list's Address, Tag, Description and Safe columns (the tab,
the I/O list page and its CSV), the generated BOM and cable pages, the Devices list and device editor's Description, Manufacturer,
Manufacturer Part No, Location and Function, the cable editor's Cable type, Cores, Run length, Shield, End location
and Gland, and a rail's or trunking run's Manufacturer, Manufacturer Part No,
Description, Supplier and Supplier Part No. A name is shown as typed,
in every language.

Both are kept at two levels: the company's, in the project's standard, and the project's own over
them. `fieldrule {"field": "part.supplier_part_no", "required": "yes", "name": "Article No"}` sets the
project's (`"level": "standard"` the company's, once the project has a standard; `"required": "inherit"`
or `"name": ""` takes the level below's; `"reset": true` removes the level's rule).
`fieldrules {}` lists every field as the project resolves it and which level said so.
`applyfielddefaults {}` removes every rule the project set, in one step, so each field follows the
company's again. Copying a standard from another project brings its rules.

Every field is counted, by its object: devices, part lines and accessories, items, enclosures, rails and
trunking runs, wires, cables, pages, terminal strips and their accessories, connectors, PLC slots and
channels, and locations and functions. Some objects are counted in a particular way:

- A **cable type** is counted once if any cable uses it; a type no cable uses buys nothing.
- A **terminal strip**'s terminals' Manufacturer, Manufacturer Part No, Supplier and Supplier Part No count when any terminal
  type on it leaves them blank, and only for a strip on the BOM. Its label per level counts when any level
  of a multi-level position has no label of its own.
- A **connector**'s location per half counts when a half has no location of its own and the connector has
  none either.
- A **PLC channel** counts when it is used or reserved: a spare one has nothing to say. An address the rule gives is
  not blank; one is when the address style is `none` and none is typed. A **PLC slot**'s address counts when it has
  channels and neither a start of its own nor one from its node.

A device's rating has its own row per device (**Device with no rating**). A page's title, a connector's family
(plain unless another is chosen), a PLC slot's PLC type and a channel's safe state (an output has the project's when it
has none of its own, an input has none) always hold a value, so requiring them lists
nothing; the screen says so.

## Severities

- **Error**: something is wrong and a release stops on it unless you accept it.
- **Warning**: probably wrong; look at it.
- **Note**: worth knowing; often a count of things not filled in yet.

## Fix buttons

Many cards carry a fix that does the usual thing in one undoable step, or opens the place to do it:
**Join** (wires that look connected), **Number them** (unnumbered nets), **Finalise** (opens
Finalise numbering), **Use it**, **Set location**, **Set function**, **Show in Settings**, **Go to
Standards**, **Edit block**, **Clear the page's sheet**, **Offer drawn**, **Renumber strip**,
**Set cores…**, **Set pins**, **Place mates**, **Update from library**, **Merge, Qty …**, **Remove the repeat**, and fixes named after their value (such
as **Use A-0110 for all** on a supplier part number conflict).

## Every check

The words are what the Checks screen shows. `name` is the check's name in the `checks` command's
reply. "Count" rows show one line with a number rather than one line per place.

### Wiring that can't work

These read the circuit: which points share a net, and what each device is. **No row here does not mean the wiring is
right.** What each one does not see is listed under the table.

| Shown as | Name | Severity | Means |
| --- | --- | --- | --- |
| Load with both sides on one net | `load-shorted` | Error | Both points of a coil, a lamp or another two-point load are joined, so it can never work, or two winding points of a three-lead motor are. With more points: both ends of one coil or winding (`A1` and `A2` of a valve with two), two line ends of a six-lead motor (`U1` and `V1`), or every point. The earth point does not count. |
| Contact with both sides on one net | `contact-bypassed` | Warning | Both sides of one pole of a contact, breaker, fuse or overload relay are joined, so opening it changes nothing. Poles in series or in parallel are not this. |
| Supply that goes nowhere | `supply-dead-end` | Warning | A pole has a wire on one side and nothing on the other, while another pole of the same device is wired through, and the line into it comes to no load. The row names the point with no wire. |
| Supply with its outputs joined | `supply-shorted` | Error | The two outputs of a power supply, battery or transformer (such as + and -) are on one net, whether or not the wires name a potential. With more outputs: a + and a -, or all of them. Joined on a terminal strip with its potentials named, the bar has the row instead. |
| DC device connected the wrong way round | `reversed` | Error | On a device that [has a polarity](wires.md#which-points-are--and--), a + point is on a return potential (such as 0V), or a - point is on a line (such as 24V). The row names the device, the point and the potential. Terminals, plugs, fuses and breakers in between are followed. A coil or a lamp is judged only when **Has polarity** is on for it, as a plain one works either way round. |
| Terminals of one potential not joined | `strip-not-joined` | Warning | Two groups of terminals on one strip carry the same potential and no jumper bar or wire joins them; one is fed and nothing feeds the other, which goes to loads. The row names the terminals nothing feeds. An earth is left out, and so are groups with a fuse of their own or with different wire numbers fixed by hand. |

What they do not see:

- Two points of a load with more than two that may belong together, such as two colours of a lamp that share a feed. ECAD
  knows a coil or a winding by its marking, a letter with 1 and 2.
- Two taps of one transformer winding joined, or two of the outputs of a supply with more than two, unless one is marked
  + and the other -, all of them are joined, or their wires carry a line and a return potential (then **Net joins two
  potentials** says it).
- A pole bypassed through another device, such as a second contact or a fuse across it: that is how a start button is held
  in or a drive bypassed, so the check can't tell it from a mistake.
- A supply that goes nowhere at a device none of whose poles is wired through: it looks like a device still being drawn.
  Its open points are listed as **Connection point not connected**.
- A supply that goes nowhere at an auxiliary contact when the same line also feeds something else: spare contacts are often
  commoned. A main pole is reported, since a contactor or breaker with one main pole left open loses a phase.
- A supply that goes nowhere when the line ends in a free line, an arrow with no partner
  or a plug with no mate, or comes to a sensor, a PLC slot or a general device: the check can't tell what those
  need, so it stays quiet. A line that also goes on to a breaker is still reported.
- Terminals not joined that go to a breaker, a general device, or a signal of a sensor or a PLC slot (their + and - count as
  loads), and terminals with no wire or no
  potential.

- A device connected the wrong way round when it has no polarity, when a contact or a switch is between it
  and its supply, or when its potential has no kind in the potentials table or an AC supply typed.

A supply that gives a negative voltage (its + on 0V, its - on -24V) is reported as reversed, because the potentials table
does not say that a line is negative: ignore the row, or switch **Has polarity** off on that supply. A supply standing on another one (its - on 24V, its + on a higher
line) is not reported.

Terminals not joined can also be a false alarm: a second supply of the same potential that comes in from outside and is
drawn straight to the terminals. Give the two supplies different potential names.

### Wires, nets and numbers

| Shown as | Name | Severity | Means |
| --- | --- | --- | --- |
| Net joins two potentials | `joins-potentials` | Error | A terminal strip joins two potentials that make a short circuit ([below](#two-potentials-joined)) or wires alone join two lines (L1 to L3), one net carries two potential names from its arrows (two returns, or a return and an earth, are a note), or its wires carry a line and a return or an earth (24V and 0V, L1 and PE), by the kinds given in the potentials table. |
| Potentials joined that may be one supply | `potentials-to-check` | Warning | A terminal strip, or a wire between two lines, joins two potentials that may be one supply ([below](#two-potentials-joined)). |
| Two nets share a number | `shared-number` | Error | Two separate nets have the same wire number. |
| One net, two fixed numbers | `two-fixed` | Error | Two wire numbers were fixed by hand on one net. |
| Open end | `open-end` | Warning | A wire ends on nothing. A supply's line (one end free, the other on a connection point whose wires carry a potential) is where the supply goes on: no open end and no "no wire yet". |
| Loose wire | `loose-wire` | Warning | A wire is connected at neither end. |
| Line not connected at both ends: no wire yet | `no-wire-yet` | Note | A drawn line carries no wire until both ends land on connection points. |
| Looks connected | `looks-connected` | Warning | Two ends meet on the page but are not joined (fix: **Join**). |
| End drawn away from its connection point | `drawn-away` | Warning | A wire's drawn end no longer sits on its connection point. |
| Net with a single connection point | `single-point` | Warning | A net reaches only one connection point. |
| Connection point not connected | `unconnected` | Note | A device's connection point has no wire and is not [marked not used](wires.md#nets-and-potentials). |
| Connection point has more wires than it accepts | `over-count` | Error | More wires land than the point allows; the row names each ([below](#too-many-wires-on-a-connection-point)). |
| Continuation without partner | `lonely-continuation` | Note | A continuation has no other end with its name. |
| Arrow with wires on both its tail and its tip | `arrow-landed-twice` | Warning | A wire lands on one place of an arrow, never both. |
| Mixed potentials in one net | `mixed-potentials` | Note | Any other mix: two returns, a return at earth, or by wires alone a potential with no kind and no supply in the potentials table. |
| Unnumbered nets | `unnumbered` | Note, count | Nets with no wire number (fix: **Number them**). |
| Continuation name not a potential | `unknown-name` | Warning | |
| Wire numbers provisional | `provisional-wires` | Warning, count | Nets without a number while provisional tags are on. |
| Colour code not defined (drawn in ink); define it in Standards | `unknown-colour` | Note | |
| Two-colour wires drawn in one colour (too many dashes on the page) | `dashes-left-out` | Warning | One row per page. |
| Wire type not found; drawn without one | `wire-type-unknown` | Note | A wire's own wire type names none. |
| Two wire types are the default for one potential | `wire-type-potential-twice` | Warning | The first by ID is used. |
| Wire smaller than the minimum size of its potential | `wire-under-minimum` | Warning | The size typed on a panel wire is below the **Minimum size** of the potential that feeds it ([below](#wire-smaller-than-the-minimum-size-of-its-potential)). |
| Wire length not set (set an allowance in Standards) | `wire-allowance` | Note | A wire type the BOM lists has a manufacturer part number and no allowance: its wires with no length typed are not in the BOM's metres. |

#### Too many wires on a connection point

A terminal clamps a set number of wires. One more is a loose wire waiting to happen, or needs a twin ferrule nobody ordered, so
Checks says so: `-K03:A1 takes 2 conductors; 3 are connected: 24V → -K01:A1, 24V → -K02:A1, 24V → -K04:A1`. Each wire
has its number, when it has one, and the point at its other end.

**The rule.** The wires that end on the point are counted, on every page, and compared with the number it takes. That is 2
unless its symbol or [the point itself](properties.md) says another number, 1 to 64.

**Left out.** Jumper bars, a device's own links and a line that ends on nothing are no wires here. A point on a plain
[T](wires.md#draw-a-wire) counts only the wires that ECAD ends on it: the order a net is wired in follows its lines, and
goes round a point that is full where the lines leave another way.

**Fine:** four coils hung from one 24V line. They are wired `-K01` to `-K02` to `-K03` to `-K04`, so the middle two have 2 wires
each and the outer two have 1.

**Not fine:** three lines drawn from `-K01:A1` straight to `-K02:A1`, `-K03:A1` and `-K04:A1`. Each line is a wire, so
`-K01:A1` has 3 and takes 2.

**To put it right,** draw one of the lines from another point of the net, or let it end on another line (a T) instead of on
the point. Where the point really takes more, select it and set how many wires it takes in Properties.

**Settings:** how many wires the point takes, for each point; and the check itself,
[on or off](#turning-a-check-off).

#### Two potentials joined

A jumper bar (between terminals or between levels of one) or a wire bridge that joins two potentials is placed, never refused, and Checks says
so at the place: `-X1: a jumper bar joins 1 (L1) to 3 (L3): a short circuit`. **Go to** shows the terminal. There is one
row per bar (bars that meet count as one) or per bridge. A terminal type that joins its own levels has its own row too.

What the potentials are comes from **Kind** and **Supply** in the potentials table, not from their names:

| Joined | Row |
| --- | --- |
| A line and a return or an earth (24V and 0V, L1 and PE) | Error: a short circuit |
| Two lines (L1 and L3, 24V and 230V) | Error: a short circuit |
| Two lines that are both DC of one voltage in the table | Warning: two supplies in parallel, or two parts of one |
| Two lines that come from one line through fuses, breakers or contacts | Warning: the bar goes round the fuse |
| Two lines, each behind a relay or contactor of its own (the motor side of a reversing starter) | Warning: a short circuit only if both close together |
| A potential with no kind and no supply in the table | Warning: ECAD can't tell |
| Two returns (two supplies' 0V), or a return and an earth | Note, **Mixed potentials in one net**: often meant |
| One potential, or a potential and a net with none | None |

Two lines that a plain wire joins, with no strip between them, are judged the same way: `L1, L3 are joined by a wire: a short
circuit`. **Go to** shows a wire of the potential that does not belong there.

A bar straight across a fuse, breaker or contact is said once, as **Contact with both sides on one net**. While a bar joins
a line to a return, the supply and the loads on that net have no row of their own.

Two DC supplies of one voltage are an error until both have their supply typed in the potentials table.

#### Wire smaller than the minimum size of its potential

**What it means.** You or your company set the smallest wire a potential takes, and a wire has a smaller size typed on it. A
minimum is often set for strength or by a customer's specification, so a thinner wire can be refused even where it carries
the current.

**The rule.** The size typed on a panel wire, or among its **Custom** values, is compared with the **Minimum size** of its
potential. A wire with no potential of its own, such as the one between a contact and a coil, goes by the potential that
feeds it, traced back through terminals, plugs, contacts, fuses and breakers. Where it can be fed from more than one, the
largest minimum counts.

**What it leaves out.** Cable cores and busbar runs. Wires with no size, and sizes in AWG. A potential with no minimum. A wire
that takes its size from its wire type never has this row: its size is raised to the minimum instead.

**Fine.** 24V has a minimum of 0.75 mm² and the wire is 0.75 mm² or 1 mm². **Not fine.** The wire is typed 0.5 mm²:
`24V-01 is 0.5 mm²; 24V takes 0.75 mm² or more`. The wire past a relay contact fed from 24V, typed 0.5 mm², has the same row.

**To put it right.** **Use the larger size** sets the minimum on the wire. Or clear its size, and it takes its wire type's, no
smaller than the minimum. Ignore the row when the smaller wire is meant.

**Settings.** **Minimum size** in **Wiring ▸ Potentials**, and **Minimum wire sizes** in the project's defaults or the company's
standard ([Wires](wires.md#the-smallest-size-of-a-potentials-wires)). Blank is no minimum.

### Devices, tags, locations and functions

| Shown as | Name | Severity | Means |
| --- | --- | --- | --- |
| Two cables share a tag | `duplicate-tag` | Error | Two cables, or a cable and a device, share a tag. |
| Provisional tag | `provisional-tag` | Warning | |
| Sub-part without its device | `subpart-orphan` | Error | A sub-part's device no longer exists, or the two belong to each other (left by a merge or an import). |
| Sub-part name used twice on one device | `subpart-twice` | Error | Two sub-parts of one device have one name. |
| Location used by none of its symbols | `location-unused` | Warning | |
| Function used by none of its symbols | `function-unused` | Warning | |
| Symbol tied to multiple locations | `symbol-tied-locations` | Error | A device whose location was set by hand has a symbol in a location box of another location. |
| Symbol tied to multiple functions | `symbol-tied-functions` | Error | The same for functions. |
| Function or location no longer in the list | `designation-missing` | Warning | A device, a box, a page, a cable's end, an enclosure, a loose part or the project names an entry that is gone. |
| A device with two heads | `two-heads` | Warning | Only a merge makes these. |
| Additional main symbol without a main symbol | `additional-alone` | Warning | Its main symbol was deleted; fix: **Make main symbol** ([Devices](devices.md#additional-main-symbols)). |
| Busbar not drawn | `busbar-not-drawn` | Note | A busbar none of whose runs is drawn: it is in the BOM but on no page ([Wires](wires.md#busbars)). |
| Location box outline crosses itself | `box-crosses` | Warning | |
| Location boxes overlap without nesting | `boxes-overlap` | Note | |
| Location box inside a box of another branch | `box-other-branch` | Note | The box round it is of a location that is neither above nor under its own (`+R2+CP4` in `+R1`). One row a box. Not said between locations that have none above or under them. |
| More contacts than the part offers | `too-many-contacts` | Warning | |
| Data differs from its symbol | `symbol-mismatch` | Warning | For example a fuse bank's ways. |
| Contact table over the title block | `table-over-title` | Warning | A table placed by hand overlaps the title block. |
| Network address given twice | `network-address-twice` | Error | [Below](#network-address-given-twice). |
| Address its network does not have | `network-address-wrong` | Warning | [Below](#address-its-network-does-not-have). |

#### Network address given twice

**What it means.** Two [network connections](devices.md#network-connections) have one address on one network. On site only one
of the two devices answers, or neither does.

**The rule.** Two connections are on one network when their network and its name are the same, capital letters aside. Each
address is given once there.

**What it leaves out.** A connection with no address, and one with neither a network nor a name. The same address on two
networks is right: `Line 1` and `Line 2` each have their own.

**Fine.** `-N01S00` at `192.168.0.10` on PROFINET Line 1 and `-T01` at `192.168.0.10` on PROFINET Line 2. **Not fine.** Both on
PROFINET Line 1: `-T01: 192.168.0.10 on PROFINET Line 1 is also the address of -N01S00`, and the same the other way round.

**To put it right.** Type another address on one of them, or name the networks if they are two.

**Settings.** None of its own.

#### Address its network does not have

**What it means.** The address typed cannot be a device's on a network of that type.

**The rule.** PROFINET, EtherNet/IP and Modbus TCP have IP addresses. The others have whole numbers:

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

**What it leaves out.** IO-Link, serial and custom networks, a connection with no network, and one with no address.

**Fine.** `125` on PROFIBUS. **Not fine.** `126`: `-T01: 126 is not an address on PROFIBUS, which has numbers from 0 to 125`.

**To put it right.** Type the right address, or choose the right network.

**Settings.** None of its own.

### Parts and the BOM

| Shown as | Name | Severity | Means |
| --- | --- | --- | --- |
| Fuses without an insert | `fuse-no-insert` | Note, count | Fuses that no part line serves. |
| One part, two Supplier Part Nos | `article-conflict` | Warning | Fix: **Use … for all**. |
| Part line names a fuse or position the device lacks | `part-for-missing` | Warning | |
| Same part listed twice on one device | `part-twice` | Warning | One manufacturer and manufacturer part number on two or more lines of a device, its main part included. Two of a part is quantity 2 on one line. Fixes: **Merge, Qty …** (one line with the quantities added up) and **Remove the repeat** (one line with its own quantity). The main part is the line kept when it is one of them, else the first; its blank fields are filled from the others. Lines that give a different supplier, article number, description or pack size offer no fix: the row says what differs. Lines for another fuse, position, connector half or kit are not repeats, nor are lengths. |
| Part on a whole connector and on its halves | `connector-part-twice` | Warning | A connector has a part of its own and a half of it has one too. The BOM lists them all: a housing beside its inserts is right, a complete connector beside its halves is bought twice. |
| No part chosen | `no-part` | Note | A device, connector half, enclosure, rail, trunking run or busbar whose part names nothing to buy, or the gland at a cable's end whose gland type has no part: it has no BOM row. A PLC node is only its slots and is never one. A connector with a part of its own needs none on its halves. Fix: **Choose part…** (the device with Parts (BOM) open; an enclosure or run selected on its panel page); **Go to Standards** for a gland. |
| Cut longer than its stock length | `cut-too-long` | Warning | A rail, trunking run, busbar, part line or item in metres that is longer than the piece it is cut from: it cannot be made in one piece. The BOM buys the pieces that cover it, used for nothing else. |
| Order qty typed for another Qty | `order-qty-changed` | Note | The BOM row's Qty is not the one its [Order qty](reports.md#how-it-is-bought) was typed for, or the row is gone. Type the order again to keep it, or clear it. |

### Ratings

| Shown as | Name | Severity |
| --- | --- | --- |
| Device with no rating | `no-rating` | Warning |
| Rating differs from its supply | `supply-mismatch` | Warning |
| Wire or cable rated below its protective device | `rating-under` | Error |
| Conductor at or above its maximum temperature | `rating-too-hot` | Error |
| Load above the protective device's rating | `rating-load-over` | Warning |
| Load not checked against the protective device's rating (a current is not known) | `rating-load-missing` | Note (one row per device) |
| Volt drop over its limit | `voltdrop-over` | Warning |
| Panel wires with no bundling factor | `rating-bundling-unset` | Warning |
| Protected by names no device | `rating-device-missing` | Warning |
| Rated wires and cables with no protective device | `rating-no-device` | Note |
| Wires sized for the breakers they feed, not for the power supply | `rating-fed-breakers` | Note (one row per supply) |
| Fed by two protective devices | `rating-two-devices` | Note |
| Device rating has no readable current | `rating-device-unread` | Note |
| Protected by a device that is not a protective kind | `rating-named-device` | Note |
| Wires with no rating data | `rating-no-data` | Note |
| No rating table value for this subject | `rating-no-table` | Note |
| Rating table rows not read | `rating-table-bad-row` | Note |
| Rating table values out of order | `rating-table-odd` | Note |
| Cables with no cable type (values assumed) | `rating-assumed` | Note |
| Cables with no load and no device (no volt drop) | `rating-no-current` | Note |
| Wires and cables with no volt drop (a value is missing) | `voltdrop-missing` | Note |
| Cable rated below its supply's voltage | `rating-cable-voltage` | Warning |
| Cable cores on different supplies | `rating-supply-mixed` | Note |
| Cable supply with no line-to-neutral voltage | `rating-supply-no-voltage` | Note |
| Rating value ECAD does not read | `rating-bad-value` | Note |

What the rating checks calculate is in [circuits.md](circuits.md).

#### Wire or cable rated below its protective device

**What it means.** The wire or cable can carry less than what is upstream of it lets through. In a fault or an overload it
overheats, and nothing switches it off in time.

**The rule.** A wire is sized for what is upstream of it, back towards the supply, never for what it happens to feed. The
first of these found from the wire counts, in full:

| Upstream | The current that counts |
| --- | --- |
| A protective device: a breaker, a fuse, a fuse of a bank or a strip | Its In |
| A DC power supply, with no protective device between | Its **Output current** |
| A transformer, with no protective device between | Its rated secondary current: **Output current** when typed, else its power over its secondary voltage, or for `3~` over 1.732 times that voltage |
| The incoming supply, with no protective device drawn between | What it is **Protected at** ([Wires](wires.md#what-a-supply-is-protected-at)), when typed |
| A potential with a supply of its own, with none drawn between | Its own **Protected at**, when typed |

A transformer can feed a short circuit with many times its rating. So what follows it never makes its wires smaller, and the
note **Rated wires and cables with no protective device** stays beside this row.

What the incoming supply is protected at counts in full on every wire and cable from it up to the first breaker or fuse drawn;
nothing after them makes it less. A main breaker, once drawn, takes over from there on. With **Protected at** blank those
wires are not judged.

**Exceptions.**

- *A DC power supply that feeds breakers only.* It limits its own current, so a wire from it may be sized for the breakers it
  feeds: their In added up, never more than the output current. All of these must hold, else the output current counts:
  - all that the wire feeds, through terminals and branches, is breakers, fuses or fuse banks, each with its rating typed. A
    lamp, a contact or a plug on the way ends the exception. A fuse bank counts the fuses of all its outputs;
  - it is a panel wire, not a core of a cable;
  - the supply has a location, and every terminal and breaker on the way is at that same location.

  Its length plays no part. A note says so for each supply:
  [Wires sized for the breakers they feed](#wires-sized-for-the-breakers-they-feed-not-for-the-power-supply).
- *Wires in parallel.* Wires between the same two places share the current: by their size and length when those are known
  for every one, else equally, and the row then says so. The same two places are the same two points, the clamps of one
  terminal, or the + outputs of one supply. Terminals joined by a jumper bar are different places.

**What it leaves out.** The way back (0V, N) of a supply or a transformer is not judged by it. Nor is a wire with no size or no
rating table, or one whose upstream device has no rating: those have rows of their own. A transformer with more than two
output points and no **Phases** typed gives no result. A load is not compared with what a supply is protected at, only the
wires are.

**Fine.** A 40 A supply feeds a terminal, and from there two 6 A breakers in the same enclosure. The wire to the terminal
counts 6 + 6 = 12 A: 1.5 mm² that carries 15 A passes. Each wire to a breaker counts 6 A.

**Not fine.** A transformer of 240 VA at 24 V gives 240 / 24 = 10 A. A wire from it that carries 8 A is an error, though only a
2 A breaker follows: `24V-01 carries 8 A; -T01 is 10 A`. With the incoming supply protected at 32 A, a 24 A wire from it to
a main breaker of 16 A is one too: `L1-01 carries 24 A; the incoming supply is protected at 32 A`. One that carries 36 A passes.

**To put it right.** Use a larger size (the row offers it when the table has one), or put a protective device with a smaller
In nearer the supply. For a supply that feeds breakers, type the rating of each and set the locations.

**Settings.** The rating table, installation method and temperatures set what a wire carries ([circuits.md](circuits.md)).
**Protected by** on the wire names the device by hand; a supply named so counts its whole output current. **Protected at** is
in **Wiring ▸ Potentials**.

#### Wires sized for the breakers they feed, not for the power supply

**What it means.** Some wires from a DC power supply are smaller than its output current asks for, because they feed breakers
only. They hold only while each breaker keeps its load under its In. A short circuit on such a wire itself is limited by the
supply alone, so keep them short.

**The rule.** One note for each supply that has such a wire, with the In of all the breakers those wires feed and the supply's
output current. When it holds is under
[Wire or cable rated below its protective device](#wire-or-cable-rated-below-its-protective-device).

**What it leaves out.** A supply whose output current is no more than its breakers together: its wires are sized for that
output. How long the wires are is not checked.

**Example.** -G01 gives 40 A and feeds two 6 A breakers: `Wires from -G01 are sized for the breakers they feed, 12 A together,
not for its 40 A output; keep them short.` With an output of 10 A there is no note, as 10 A is what the wires count.

**To put it right.** Nothing is wrong when the wires are short. Else size them for the whole output, or fit a breaker at the
supply. Ignore the row, or turn the check off, once you have looked.

**Settings.** None of its own.

#### Rated wires and cables with no protective device

**What it means.** No breaker or fuse was found upstream, so nothing on the drawing switches the wire off in a fault.

**The rule.** From the wire back through terminals and contacts, no protective device is reached. A DC power supply counts as
one, as it limits its own current. A transformer does not: its wires are judged by its secondary current and are counted here
too.

**What it leaves out.** Wires and cables with no rating data.

**Fine.** A 2 A fuse straight after the transformer: the wires past the fuse are not counted. **Not fine.** A transformer that
feeds a coil straight: 1 is counted, whatever the wire's size.

**To put it right.** Draw the breaker or fuse, or name it in **Protected by**. When it is ahead of the incoming supply and on no
page, type its rating under **Protected at**.

**Settings.** **Protected at** in **Wiring ▸ Potentials**: once typed, what comes from that supply is no longer counted.

#### Wires with no rating data

**What it means.** What the wire can carry is not known, so it is not compared with what is upstream of it. A wire that is too
thin stays unseen.

**The rule.** Counted is each panel wire with no rating of its own, from its wire type or by hand, that comes from something
that gives it a current to be sized for: a protective device, a DC power supply, a transformer, or a supply that has a
**Protected at**. A cable or wire that is rated but lacks a value is counted too. All of them are one row.

**What it leaves out.** A project that rates no wire or cable has no row. Nor is a wire counted that comes from none of these, a
custom wire, or a cable with no rating.

**Fine.** A wire from the 10 A transformer `-T01` of a type with **Rated current** 16 A: it is compared, 16 A with 10 A. **Not
fine.** The same wire of a type with no rated current, in a project that rates its other wires: `1 wire or cable has no rating
data`.

**To put it right.** Type the **Rated current** of the wire type, choose a rating table that has the size, or rate the wire by
hand.

**Settings.** The wire types and the rating table, in **Settings ▸ Standards**.

#### Device rating has no readable current

**What it means.** A device upstream of a rated wire has no current to compare with, so the wire is not judged.

**The rule.** A breaker or fuse needs its rating, a DC power supply its **Output current**, and a transformer its **Output
current** or its power, secondary voltage and phases. Blank phases count as one phase on a transformer with at most two
output points.

**What it leaves out.** Devices that no rated wire comes from.

**Fine.** `400/24 V` and `240 VA`: 10 A. **Not fine.** `240 VA` with no voltage: `-T01's secondary current is not known`.

**To put it right.** Type the missing value on the device.

**Settings.** None of its own.

### Terminal strips

| Shown as | Name | Severity |
| --- | --- | --- |
| More terminals than the strip offers | `too-many-terminal-blocks` | Warning |
| Terminal strip with one terminal | `strip-one-position` | Warning |
| Terminal drawn twice | `terminal-block-twice` | Error |
| Terminal level drawn twice | `level-twice` | Error |
| Terminal level with one clamp | `level-one-clamp` | Error |
| Position mixes terminal types | `position-mixed` | Warning |
| Jumper bar names a level the position lacks | `level-missing` | Warning |
| Strip names a terminal type no library has | `terminal-type-unknown` | Warning |
| Strip without the accessories its rule places | `strip-rule-not-followed` | Warning |
| Jumper bar crosses a partition | `jumper-bar-across-partition` | Warning |
| Jumper bar names positions the strip lacks | `jumper-bar-orphan` | Warning |
| Fuse terminals that are devices of their own | `fuse-device` | Note |
| Fuse positions without a rating | `no-fuse-rating` | Note |

### Cables

| Shown as | Name | Severity |
| --- | --- | --- |
| More cores used than the cable offers | `too-many-cores` | Warning |
| Core used by two wires | `core-twice` | Warning |
| Cable reference with no other end | `orphan-reference` | Warning |
| Cable core not assigned (slash or add a wire, or mark it spare) | `core-open` | Warning (a spare core is normal; it does not stop a release) |
| Core landed at one end only | `core-one-end` | Warning |
| Core's stored place disagrees with the drawing | `core-place-stale` | Error |
| Cable slash does not meet a core it shows | `slash-misses-core` | Warning |
| Cable not in the drawing yet | `cable-not-drawn` | Note (a warning in the release check) |
| Cable with no length | `cable-no-length` | Note (its cable type's used length leaves it out; one row per cable, while the project requires `cable.length`) |
| Cable end drawn away from its plan | `cable-end-off-plan` | Warning |
| Cable cores do not run between the same two places | `cable-end-places` | Warning |
| Cable end no gland type suits | `no-gland` | Note |
| Gland that does not suit its cable | `gland-unsuited` | Warning |
| Cable value ECAD does not read | `cable-bad-value` | Warning |
| Drain core on a cable with no shield | `cable-drain-unshielded` | Warning |

### PLC

| Shown as | Name | Severity |
| --- | --- | --- |
| Slot number given twice in one node | `slot-twice` | Error |
| Slot names a node that is not in the project | `node-missing` | Warning |
| Slot number its node does not have | `slot-range` | Warning |
| PLC slots in no node | `no-node` | Note, count |
| Channel drawn twice | `channel-twice` | Error |
| Channel beyond the slot's count | `channel-over` | Warning |
| Channel drawn as another PLC type | `channel-type` | Warning |
| Channel range with the same minimum and maximum | `channel-range` | Warning |
| Address blocks overlap | `address-overlap` | Warning |
| Address given twice | `address-twice` | Warning |
| Address block past byte 65535 | `address-overflow` | Warning |
| Used channels with no address | `no-address` | Note |
| Wire runs through a PLC slot | `wire-through-slot` | Warning |
| PLC texts wider than their cells | `plc-text-wide` | Note |
| PLC variable given twice in one PLC | `plc-variable-twice` | Error |
| PLC variable an export leaves out | `plc-variable-chars` | Warning |

The buttons of these rows:

| Row | Button |
| --- | --- |
| Slot number given twice in one node | **Move to free slot**, while its node has one |
| Slot names a node that is not in the project | **Put in node…**, **Take out of node** |
| Slot number its node does not have | **Raise slots**, where more slots reach it, and **Move to free slot**, where there is one |
| PLC slots in no node | **Put in node…** |
| Channel drawn twice | **Move to free channel** |
| Channel beyond the slot's count | **Raise channels** |
| Address blocks overlap | **Move after the others**, **Unpin** |
| Address block past byte 65535 | **Unpin** |
| Address given twice | **Clear the typed address** |
| Used channels with no address | **Set address style** |
| PLC variable given twice in one PLC, or an export leaves out | **Go to its cell**: opens the channel's PLC variable cell in Project ▸ PLC, ready to type |

### Connectors

| Shown as | Name | Severity |
| --- | --- | --- |
| Connector pin drawn twice on one half | `connector-pin-twice` | Error |
| Connector pin drawn on two pages with different wires | `connector-pin-two-wires` | Error |
| Connector halves of two families | `connector-family` | Warning |
| Connector halves of two sizes | `connector-size` | Warning |
| Connector pins without a mate | `connector-lone-pin` | Note |
| Connector pin beyond its pin count | `connector-over` | Note |

### Pages, styles and title blocks

| Shown as | Name | Severity |
| --- | --- | --- |
| Built-in symbols older than the library | `starter-out-of-date` | Note, count ([Library](library.md#updating-built-in-symbols)) |
| Report pages run into another page's number | `continuation-clash` | Warning |
| Page type not found; drawn as its usual type | `page-type-unknown` | Warning |
| Folder start number not read | `folder-start-unknown` | Note |
| A folder's page numbers run into another folder's | `folder-runs-overlap` | Warning |
| The cover's symbol legend does not show every symbol | `cover-legend-cut` | Note |
| The cover's notes are past 40 notes of 400 characters; the rest are not shown | `cover-notes-cut` | Warning |
| A value is cut in the title block | `title-value-cut` | Note |
| Title block fields this build cannot fill | `title-binding-unknown` | Note |
| Page sheet differs from its frame's; the frame wins | `frame-sheet-differs` | Warning |
| Style not found; drawn without it | `style-unknown` | Note |
| Style records past the limits are ignored | `style-limits` | Note |
| Stored value ECAD cannot use | `value-unread` | Warning |
| Built-in defaults damaged: safe values used | `defaults-damaged` | Warning |

`value-unread` names the object, the field and the stored value, and says what is used instead: a separator that is too
long, a list of revision columns that does not read, a sheet past its limits, or a potential or a busbar that is no longer in the
project. The app refuses such a value when it is typed, so these come from a merge of branches or from another program. A blank
field is never a row.

### Panel layout

The panel rows are worked out again for every enclosure after each change that can reach them. Fill is an
estimate: a wire counts for a trunking run when a device at either end is placed within the reach
(`panel.trunking.reach`, 100 mm) of the run, on the same face. `loose-and-drawn` names an item whose part number
a drawn rail, trunking run or enclosure also carries, since the BOM then counts both.

| Check | Kind | Severity | Fix |
| --- | --- | --- | --- |
| Rail too full | `rail-full` | Warning | |
| Devices overlap on a rail | `rail-overlap` | Warning, past 1 mm: devices that butt have sizes some tenths apart in a datasheet and in 3D | **Close up**: the devices on the rail butt from its start |
| Trunking fill over its limit (estimated) | `trunking-fill` | Warning | **Use 60 × 100**: the smallest listed size under the limit |
| Trunking fill not known: type outer diameters in Standards ▸ Panel | `trunking-fill-no-data` | Note | |
| Off the plate or door | `off-face` | Warning, past 0.5 mm | |
| Footprints overlap | `footprint-overlap` | Warning, past 1 mm | |
| Placed in another location's panel | `footprint-location` | Warning: the device is not in the enclosure, which holds its location's devices and those of the locations under it | **Move to this panel** (the enclosure's location), **Remove from panel** |
| Placed device with no size | `no-size` | Note | |
| Devices not in the panel yet | `not-in-panel` | Note (a warning in the release check) | |
| Panel does not fit the sheet at its scale | `panel-too-big` | Warning | **Use 1:5**: the first scale at which it fits |
| Mounting plate bigger than its enclosure | `plate-too-big` | Warning | |
| A dimension lost its end | `dimension-orphan` | Note | **Delete** |
| Busbar not drawn: a device left its rail | `busbar-off-rail` | Warning | **Delete** |
| Panel note does not fit its page | `panel-note-not-shown` | Warning | |
| Loose part also drawn on a panel | `loose-and-drawn` | Note | |
| Panel not as in 3D | `differs-from-3d` | Warning, one per enclosure | |
| Left out by the last update from 3D | `left-out-of-3d-update` | Warning, one per enclosure | |
| Picture from 3D of another size | `picture-out-of-date` | Note | |
| Picture from 3D missing or damaged | `view-lost` | Warning, one per enclosure | |
| Picture missing or damaged | `image-lost` | Warning | The file does not hold the picture of an [image](images.md), or holds other bytes. **Replace** in Library ▸ Images gives it its picture again. |

The last update a panel took from 3D (`panelfrom3d`, [Panel layout in 3D](panel-3d.md#update-from-3d)) has the four **3D** rows.
The rows about the whole
panel have the button **Update from 3D** while the panel follows 3D; a row about one device goes to that device.

#### Panel not as in 3D

**What it means.** The panel layout and the 3D design say different things, so a panel built from one is not the other.

**The rule.** Each device, rail, trunking run and cut-out that came from 3D is compared with what the last update said of it: its place, its
size and its part, and a run's length and type. So are the sizes of the enclosure, its plate and its door. There is one row for each enclosure,
naming what differs: `+CP1 is not as in 3D: rail 1 (length), -K01 (place, size)`. It names ten and counts the rest.

**What it leaves out.** Lengths within 0.5 mm; what was added in ECAD and never was in 3D; a part 3D does not name; and a panel that is
detached. A drawing sent and not taken yet is not looked at.

**Fine.** `-K01` at 100.3 mm, and at 100 mm in 3D. **Not fine.** `-K01` moved 60 mm along its rail after the update.

**To put it right.** Export for 3D and move it there too, or update from 3D and answer with 3D's value. When the panel no longer follows the
design, run `paneldetach`.

**Settings.** None of its own. An ignored row comes back when something else differs.

#### Left out by the last update from 3D

**What it means.** The 3D design holds something the panel layout does not show, or shows plainer than asked.

**The rule.** One row for each enclosure, with each thing and why, as the last update had them: no device assigned, on a side, the top or the
bottom, on no face, behind the door, one device on two parts, not in the project, not in this enclosure now, too heavy to draw in detail, or an
unknown rail profile.

**What it leaves out.** Parts you marked in 3D as not a device.

**Fine.** Every part that is a device is assigned. **Not fine.** `The last update of +CP1 from 3D left out: Earth bar (no device assigned)`.

**To put it right.** Assign it in SolidCraft's panel **Devices**, or stand it on the plate or the door; export the panel and update again. For
what is meant to be left out, ignore the row.

**Settings.** None of its own. An ignored row comes back when something else is left out.

#### Picture from 3D of another size

**What it means.** The device's picture was drawn for a size it no longer has. A picture is never stretched, so a plain rectangle of the new
size stands in for it.

**The rule.** One row for each device whose width or height now is not that of its picture from 3D.

**What it leaves out.** A change of depth alone, which the front does not show, and differences within 0.5 mm. A terminal strip that is
wider in 3D by its end brackets has its picture until its positions or their pitch change.

**Fine.** `-K01` with 45 × 90 mm and a picture of 45 × 90 mm. **Not fine.** `-K01` made 54 mm wide in ECAD.

**To put it right.** Give the part that size in 3D, export the panel and update again; or put the size in ECAD right.

**Settings.** None of its own.

#### Picture from 3D missing or damaged

**What it means.** The project file does not hold a picture the panel layout needs, or holds other bytes. Every place, size and part is still
there.

**The rule.** One row for each enclosure, naming the plate, the door and the devices concerned. A missing picture is found when the project opens,
a damaged one when it is read.

**What it leaves out.** Pictures that only an earlier step or an issued revision shows.

**Fine.** A file copied whole. **Not fine.** `Pictures from 3D missing or damaged in the file, on +CP1: the plate, -K01`.

**To put it right.** Update from 3D: the same drawing puts them back, though nothing else changed. When that drawing is gone, export the panel
from 3D again.

**Settings.** None of its own.

### Power and heat

[Power](power.md) adds rows for each supply and each enclosure with heat conditions, worked out again
after each change that can reach them. A project with no supply that has loads and no enclosure with heat
conditions has none. Each says its own sentence: `-G01 runs 10.6 A; it gives 10 A`, `+CAB1 makes 320 W; it
can lose 226.9 W at 40 °C`.

| Check | Kind | Severity |
| --- | --- | --- |
| Supply runs over its capacity | `power-over` | Error |
| Supply above its warn level | `power-above-warn` | Warning |
| Supply peak over its limit | `power-peak-over` | Warning |
| Supply not checked against its load (a load's current is not known) | `power-load-missing` | Note |
| Load fed by two sources | `power-two-sources` | Warning |
| Load reached by no source | `power-load-unreached` | Note |
| Supply with loads but no rated current | `power-no-capacity` | Note |
| Loads with no current data | `power-no-load-data` | Note (one count row) |
| Motor with no rated current | `power-motor-no-current` | Note |
| Potential with no supply typed | `power-no-supply` | Note |
| Potential nets reach no supply | `power-potential-unfed` | Note |
| Supplies feed each other in a loop | `power-loop` | Warning |
| Power value out of range, not used | `power-value-ignored` | Note |
| Supply trace stopped at its bound | `power-trace-bounded` | Note |
| Power supply with no supply side | `power-no-supply-side` | Note |
| Potential fed by a device that is gone | `power-fed-by-missing` | Warning |
| Enclosure makes more heat than it can lose | `heat-over` | Error |
| Enclosure heat above its warn level | `heat-above-warn` | Warning |
| Enclosure not checked against its heat (a load's current is not known) | `heat-load-missing` | Note |
| Enclosure heater too small | `heat-heater-short` | Warning |
| Enclosure limit not above its ambient | `heat-limit-below-ambient` | Error |
| Enclosure with no heat transfer chosen | `heat-no-transfer` | Note |
| Devices with no dissipation typed | `heat-no-loss` | Note (one row per enclosure) |

A supply's row (and a load fed twice) offers **Show in Power**; an enclosure's **Show in Heat**, or **Choose heat
transfer** for `heat-no-transfer` (**Open Standards ▸ Power** while the heat-transfer table is empty); a
potential's row, and a cable's `rating-supply-no-voltage`, **Open potentials**. A `power-potential-unfed` row names a Fed by
that is not a source (`24V: 1 net reaches no supply; Fed by -P01, which is not a source`), else asks for one.

#### Supply runs over its capacity

**What it means.** The loads take more current than the breaker, power supply or transformer may give. A breaker trips, a power
supply's voltage falls, a transformer overheats.

**The rule.** What the source runs is more than its capacity. A breaker or fuse, and a transformer typed as `3~`, run what their
most loaded line does; a power supply and any other transformer run all their loads together. The capacity is the rated current,
less its derating: a breaker's In, a power supply's **Output current**, a transformer's **Output current** when typed, else its
power over its secondary voltage, or for `3~` over 1.732 times that voltage. Blank phases count as one phase on a transformer
with at most two output points.

**What it leaves out.** A source whose rated current is not known has a row of its own. A load whose current is not known counts
as nothing, and the row then says at least.

**Fine.** A transformer of 240 VA at 24 V gives 240 / 24 = 10 A, and its lamp takes 8 A. **Not fine.** The same transformer typed
as `3~` gives 240 / (1.732 x 24) = 5.77 A in each line, and 8 A on one line is over it.

**To put it right.** Choose a larger supply, move loads to another one, or correct the current typed on a load.

**Settings.** The [diversity groups](power.md) of loads that are not all on at once.

## Typed

`checks {}` returns the rows, 200 at a time (`"limit"` up to 2000; `"after"` with the `next` a
previous call gave); `checks {"kinds":["open-end","loose-wire"]}` only those kinds. Its first page also has
`ignored` (the ignored rows, each with its reason) and `off` (the checks that are off). It reads only
and works with an agent's writes off.

Each row has a `finding`. `ignorecheck {"finding": <it>, "reason": "adapter fitted"}` ignores the row, and with
`"back": true` puts it back. `checkrule {"check": "open-end", "on": "no"}` turns a check off for the project
(`"yes"` on, `"inherit"` as the level below says; `"level": "standard"` for the company's), and `checkrules {}` lists
every check with its group, severity, whether it is on and which level said so (`"group": "Cables"` only that group's).

## Limits

- Properties shows the checks about what is selected only; every check is on the Checks screen, or
  `checks {}`.
