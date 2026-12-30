# Checks

ECAD checks the project as you draw: open ends, wires that only look connected, duplicate numbers
and tags, missing parts, rating problems and more. Nothing is refused for these: a check is a note
on the drawing, never a block on your work. Every check is worked out from the project. Any check can be
[turned off](#turning-a-check-off) and any row can be [ignored](#ignoring-a-row).

## Where to see them

- **The bottom bar's checks counter** shows the number of errors (red) and warnings (yellow), or
  `No problems`. Click it, or press F8, to open the Checks screen from anywhere. The count follows a moment after each edit.
- **The Checks screen** (Release ▸ **Checks**, beside Publish and Revisions): every check in the project as a
  table, with what was found, on what, where (a click goes there) and its fix buttons. Group the rows by
  severity, message, object or page; show only **Errors**, **Warnings** or **Notes** with the chips, or the **Ignored** rows ([two chips together](workspace.md#the-lists)); find
  words with **Search**; and choose which kinds are listed with **Show** (**All kinds** or **Some
  kinds**). **Draw ▸ Check ▸ This page** opens it with the checks of the page shown alone, and says which page over the
  table; **Whole project** there, or **Draw ▸ Check ▸ Project**, lists them all again.
- **Notes of one kind are one row** on the Checks screen, as soon as there are two of them: **No part chosen**, `14 notes`. Click it to
  list them, and again to close it. It stays as you left it while the project is open. Errors and warnings always have a row each. The
  search lists the notes it finds without opening them first; grouping or sorting by a column lists every note under it; and **Export** on the
  ribbon has them all, open or closed. The notes come in the order of [the list of checks](#every-check).
- **Help on this check**, the **?** at the end of a row or a right-click on it, opens Help at what that check means. **Checks** in
  Help is one page with a table for each group ([Reading Help](projects.md#reading-help)), and the search finds a check by its words or its name (`voltdrop-over`).
- The **Check** panel shows what Checks has on what you look at, each row once. With nothing selected on a page it lists
  every check on that page, those on its wires, points and devices too. With something selected it lists the checks on that:
  a device and the symbol picked, a wire, a line, a cable, an arrow, or several of them together; the checks on the page
  itself stay above, with how many more there are on other things on the page. Here and in every other panel too, two or more notes of one
  kind are one row that opens.
- **Every other panel** (a picked row of a list: a wire, cable, terminal, strip, device, PLC slot, supply, potential, location
  or enclosure) asks the same list. It shows the worst check at the top and them all under **Checks**, each with a link to its
  place. It says **No checks on …** only when Checks has none. What a list says of a row's state, such as `2 spare cores`, stands under it and is no check.
- **The Checks column of every list** has the worst mark of each row, how many when you point at it, and a click that opens the Checks screen on that
  row's checks alone ([The Checks column](workspace.md#the-checks-column)).

What counts as being on a thing: a device has the checks on its connection points, its symbols and the lines that end on
them; a wire has those on its line; and a wire or a terminal has those on its whole net, as when two potentials are
joined. A row that counts over the project (`22 wires have no Size`, `12 nets have no number`) is on each thing it counts. A row about one
thing that gives a number (`-W01: 5 cores used, cable offers 4`) is on that thing. An ignored row and a check that is off are left out, in the panels as in the counters. A kind you leave out with
**Show** is still in the panels: that only shortens the list on the Checks screen.

Selecting a check marks it on the page, shows it in the panel at the right with its fixes, and leaves you in the list. The page's number, the mark beside it, **Go to** or a double-click on the row takes you
to its page, in Draw or Panels, with the place ringed. On a
report page of several sheets the right sheet is shown.

**Draw ▸ Check ▸ Next** (F4) and **Previous** (F3) go from one check to the next without the list: each shows its place as a
click on its row does, picks the row in the Checks screen and is said on the command line (`Check 3 of 12: …`). They
follow the order, the search, the chips and the page of the Checks screen, open a closed row of notes when they come to one in it, pass over rows that are on no page and ignored rows,
and go round at the ends. When the Checks screen shows no row with a place, they go through all the checks that have
one. When you have put a check right, **Next** is the one that came after it. A check on a panel's page changes to
Panels. The keys work in every workspace, so they go on from there, and Release ▸ Checks has the same two buttons.

A list longer than its room has pages, with a page bar under it (PgUp and PgDn turn a page); Settings ▸ Appearance ▸ **Long
lists** makes it one scrolling column.

The Release dialog shows the same checks grouped for a release; see [releases.md](releases.md).

## Showing it on the page

**Draw ▸ Check ▸ Show** picks something out over the drawing until you press the button again. It follows your edits and the page
you turn to, records nothing and never prints. The bottom bar says how many there are and on which pages.

- **Potential**: select a wire first; every line of its potential has a band along it, on every page. The button is greyed until a
  wire that carries a potential is selected, and its tip says why.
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
defaults…** asks first, then removes every project change in one step (undo brings them back). **Require none** turns
every field's Required off in one step, and **?** opens the check's Help. Each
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
company's again. `requirenofields {}` is Require none: no field is required, the names stay. Copying a standard from another project brings its rules.

**Project** has the project's own details (Project title, Project number, Drawing number, Customer, Site, Company and
Status: Settings ▸ Project info). None is required until you say so; one that is, and is blank, is a row of its own:
`The project has no Site`.

Every field is counted, by its object: the project, devices, part lines and accessories, items, enclosures, rails and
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

A device's rating has its own row per device (**Device with no rating**). A page's description, a connector's family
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
right**: each topic says what it does not see.

| Shown as | Name | Severity |
| --- | --- | --- |
| [Load with both sides on one net](checks/wiring.md#load-with-both-sides-on-one-net) | `load-shorted` | Error |
| [Contact with both sides on one net](checks/wiring.md#contact-with-both-sides-on-one-net) | `contact-bypassed` | Warning |
| [Coil with one side open](checks/wiring.md#coil-with-one-side-open) | `coil-open` | Warning |
| [Supply that goes nowhere](checks/wiring.md#supply-that-goes-nowhere) | `supply-dead-end` | Warning |
| [Supply with its outputs joined](checks/wiring.md#supply-with-its-outputs-joined) | `supply-shorted` | Error |
| [DC device connected the wrong way round](checks/wiring.md#dc-device-connected-the-wrong-way-round) | `reversed` | Error |
| [Terminals of one potential not joined](checks/wiring.md#terminals-of-one-potential-not-joined) | `strip-not-joined` | Warning |
| [Signal between supplies with no common 0 V](checks/wiring.md#signal-between-supplies-with-no-common-0-v) | `signal-no-return` | Warning |
| [Two test pulses joined](checks/wiring.md#two-test-pulses-joined) | `pulses-joined` | Error |
| [Test pulse at the wrong input](checks/wiring.md#test-pulse-at-the-wrong-input) | `pulse-unexpected` | Error |
| [Safety input fed with no test pulse](checks/wiring.md#safety-input-fed-with-no-test-pulse) | `pulse-missing` | Error |
| [Test pulse at a standard input](checks/wiring.md#test-pulse-at-a-standard-input) | `pulse-at-standard-input` | Warning |

### Wires, nets and numbers

| Shown as | Name | Severity |
| --- | --- | --- |
| [Net joins two potentials](checks/nets.md#net-joins-two-potentials) | `joins-potentials` | Error |
| [Potentials joined that may be one supply](checks/nets.md#potentials-joined-that-may-be-one-supply) | `potentials-to-check` | Warning |
| [Neutral joined to earth](checks/nets.md#neutral-joined-to-earth) | `neutral-earth` | Warning |
| [Two nets share a number](checks/nets.md#two-nets-share-a-number) | `shared-number` | Error |
| [One net, two fixed numbers](checks/nets.md#one-net-two-fixed-numbers) | `two-fixed` | Error |
| [Open end](checks/nets.md#open-end) | `open-end` | Warning |
| [Loose wire](checks/nets.md#loose-wire) | `loose-wire` | Warning |
| [Looks connected](checks/nets.md#looks-connected) | `looks-connected` | Warning |
| [Wire runs through a symbol without connecting to it](checks/nets.md#wire-runs-through-a-symbol-without-connecting-to-it) | `passes-point` | Warning |
| [End drawn away from its connection point](checks/nets.md#end-drawn-away-from-its-connection-point) | `drawn-away` | Warning |
| [Net with a single connection point](checks/nets.md#net-with-a-single-connection-point) | `single-point` | Warning |
| [Connection point not connected](checks/nets.md#connection-point-not-connected) | `unconnected` | Note |
| [Connection point has more wires than it accepts](checks/nets.md#connection-point-has-more-wires-than-it-accepts) | `over-count` | Error |
| [Reference without partner](checks/nets.md#reference-without-partner) | `lonely-continuation` | Note |
| [Arrow with wires on both its tail and its tip](checks/nets.md#arrow-with-wires-on-both-its-tail-and-its-tip) | `arrow-landed-twice` | Warning |
| [Mixed potentials in one net](checks/nets.md#mixed-potentials-in-one-net) | `mixed-potentials` | Note |
| [Unnumbered nets](checks/nets.md#unnumbered-nets) | `unnumbered` | Note, count |
| [Reference name not a potential](checks/nets.md#reference-name-not-a-potential) | `unknown-name` | Warning |
| [Wire numbers provisional](checks/nets.md#wire-numbers-provisional) | `provisional-wires` | Warning, count |
| [Wires of several colours drawn in one (too many dashes on the page)](checks/nets.md#wires-of-several-colours-drawn-in-one-too-many-dashes-on-the-page) | `dashes-left-out` | Warning |
| [Wire type not found; drawn without one](checks/nets.md#wire-type-not-found-drawn-without-one) | `wire-type-unknown` | Note |
| [Wire smaller than the minimum size of its potential](checks/nets.md#wire-smaller-than-the-minimum-size-of-its-potential) | `wire-under-minimum` | Warning |
| [Wire of a size its terminal or ferrule does not take](checks/nets.md#wire-of-a-size-its-terminal-or-ferrule-does-not-take) | `wire-size-not-taken` | Warning |
| [Wire length not set (set an allowance in Standards)](checks/nets.md#wire-length-not-set-set-an-allowance-in-standards) | `wire-allowance` | Note |

### Devices, tags, locations and functions

| Shown as | Name | Severity |
| --- | --- | --- |
| [Two cables share a tag](checks/devices.md#two-cables-share-a-tag) | `duplicate-tag` | Error |
| [Provisional tag](checks/devices.md#provisional-tag) | `provisional-tag` | Warning |
| [Sub-part without its device](checks/devices.md#sub-part-without-its-device) | `subpart-orphan` | Error |
| [Sub-part name used twice on one device](checks/devices.md#sub-part-name-used-twice-on-one-device) | `subpart-twice` | Error |
| [Location used by none of its symbols](checks/devices.md#location-used-by-none-of-its-symbols) | `location-unused` | Warning |
| [Function used by none of its symbols](checks/devices.md#function-used-by-none-of-its-symbols) | `function-unused` | Warning |
| [Symbol tied to multiple locations](checks/devices.md#symbol-tied-to-multiple-locations) | `symbol-tied-locations` | Error |
| [Symbol tied to multiple functions](checks/devices.md#symbol-tied-to-multiple-functions) | `symbol-tied-functions` | Error |
| [Function or location no longer in the list](checks/devices.md#function-or-location-no-longer-in-the-list) | `designation-missing` | Warning |
| [A device with two heads](checks/devices.md#a-device-with-two-heads) | `two-heads` | Warning |
| [A second coil under one tag](checks/devices.md#a-second-coil-under-one-tag) | `second-coil` | Warning |
| [Additional main symbol without a main symbol](checks/devices.md#additional-main-symbol-without-a-main-symbol) | `additional-alone` | Warning |
| [Contacts that nothing works](checks/devices.md#contacts-that-nothing-works) | `nothing-works-it` | Warning |
| [Busbar not drawn](checks/devices.md#busbar-not-drawn) | `busbar-not-drawn` | Note |
| [Part and symbol say different kinds](checks/devices.md#part-and-symbol-say-different-kinds) | `kinds-differ` | Note |
| [Outline of a device that is gone](checks/devices.md#outline-of-a-device-that-is-gone) | `outline-alone` | Warning |
| [Location box outline crosses itself](checks/devices.md#location-box-outline-crosses-itself) | `box-crosses` | Warning |
| [Location boxes overlap without nesting](checks/devices.md#location-boxes-overlap-without-nesting) | `boxes-overlap` | Note |
| [Location box inside a box of another branch](checks/devices.md#location-box-inside-a-box-of-another-branch) | `box-other-branch` | Note |
| [More contacts than the part offers](checks/devices.md#more-contacts-than-the-part-offers) | `too-many-contacts` | Warning |
| [Data differs from its symbol](checks/devices.md#data-differs-from-its-symbol) | `symbol-mismatch` | Warning |
| [Contact table over the title block](checks/devices.md#contact-table-over-the-title-block) | `table-over-title` | Warning |
| [Network address given twice](checks/devices.md#network-address-given-twice) | `network-address-twice` | Error |
| [Network port with two cables](checks/devices.md#network-port-with-two-cables) | `network-port-twice` | Error |
| [Cable at a network port that is gone](checks/devices.md#cable-at-a-network-port-that-is-gone) | `network-port-gone` | Error |
| [Address its network does not have](checks/devices.md#address-its-network-does-not-have) | `network-address-wrong` | Warning |

### Parts and the BOM

| Shown as | Name | Severity |
| --- | --- | --- |
| [Required fields left blank](checks/parts.md#required-fields-left-blank) | `required-blank` | Note, count |
| [Fuses without an insert](checks/parts.md#fuses-without-an-insert) | `fuse-no-insert` | Note, count |
| [One part, two Supplier Part Nos](checks/parts.md#one-part-two-supplier-part-nos) | `article-conflict` | Warning |
| [Part line names a fuse or position the device lacks](checks/parts.md#part-line-names-a-fuse-or-position-the-device-lacks) | `part-for-missing` | Warning |
| [Same part listed twice on one device](checks/parts.md#same-part-listed-twice-on-one-device) | `part-twice` | Warning |
| [Part on a whole connector and on its halves](checks/parts.md#part-on-a-whole-connector-and-on-its-halves) | `connector-part-twice` | Warning |
| [No part chosen](checks/parts.md#no-part-chosen) | `no-part` | Note (one row per object) |
| [Cut longer than its stock length](checks/parts.md#cut-longer-than-its-stock-length) | `cut-too-long` | Warning |
| [Order qty typed for another Qty](checks/parts.md#order-qty-typed-for-another-qty) | `order-qty-changed` | Note |

### Ratings

| Shown as | Name | Severity |
| --- | --- | --- |
| [Protective device with no poles marked](checks/ratings.md#protective-device-with-no-poles-marked) | `no-poles` | Error |
| [Device with no rating](checks/ratings.md#device-with-no-rating) | `no-rating` | Warning |
| [Rating differs from its supply](checks/ratings.md#rating-differs-from-its-supply) | `supply-mismatch` | Warning |
| [Wire or cable rated below its protective device](checks/ratings.md#wire-or-cable-rated-below-its-protective-device) | `rating-under` | Error |
| [Conductor at or above its maximum temperature](checks/ratings.md#conductor-at-or-above-its-maximum-temperature) | `rating-too-hot` | Error |
| [Current drawn above the protective device's rating](checks/ratings.md#current-drawn-above-the-protective-devices-rating) | `rating-load-over` | Warning |
| [Current drawn not checked against the protective device's rating (a current is not known)](checks/ratings.md#current-drawn-not-checked-against-the-protective-devices-rating-a-current-is-not-known) | `rating-load-missing` | Note (one row per device) |
| [Volt drop over its limit](checks/ratings.md#volt-drop-over-its-limit) | `voltdrop-over` | Warning |
| [Volt drop from the supply to the load over its limit](checks/ratings.md#volt-drop-from-the-supply-to-the-load-over-its-limit) | `voltdrop-load` | Warning |
| [Panel wires with no bundling factor](checks/ratings.md#panel-wires-with-no-bundling-factor) | `rating-bundling-unset` | Warning |
| [Protected by names no device](checks/ratings.md#protected-by-names-no-device) | `rating-device-missing` | Warning |
| [Rated wires and cables with no protective device](checks/ratings.md#rated-wires-and-cables-with-no-protective-device) | `rating-no-device` | Note |
| [Wires sized for the breakers they feed, not for the power supply](checks/ratings.md#wires-sized-for-the-breakers-they-feed-not-for-the-power-supply) | `rating-fed-breakers` | Note (one row per supply) |
| [Fed by two protective devices](checks/ratings.md#fed-by-two-protective-devices) | `rating-two-devices` | Note |
| [Device rating has no readable current](checks/ratings.md#device-rating-has-no-readable-current) | `rating-device-unread` | Note |
| [Protected by a device that is not a protective kind](checks/ratings.md#protected-by-a-device-that-is-not-a-protective-kind) | `rating-named-device` | Note |
| [Wires with no rating data](checks/ratings.md#wires-with-no-rating-data) | `rating-no-data` | Note |
| [No rating table value for this subject](checks/ratings.md#no-rating-table-value-for-this-subject) | `rating-no-table` | Note |
| [Rating table rows not read](checks/ratings.md#rating-table-rows-not-read) | `rating-table-bad-row` | Note |
| [Rating table values out of order](checks/ratings.md#rating-table-values-out-of-order) | `rating-table-odd` | Note |
| [Cables with no cable type (values assumed)](checks/ratings.md#cables-with-no-cable-type-values-assumed) | `rating-assumed` | Note |
| [Cables with no known current and no device (no volt drop)](checks/ratings.md#cables-with-no-known-current-and-no-device-no-volt-drop) | `rating-no-current` | Note |
| [Wires and cables with no volt drop (a value is missing)](checks/ratings.md#wires-and-cables-with-no-volt-drop-a-value-is-missing) | `voltdrop-missing` | Note |
| [Cable rated below its supply's voltage](checks/ratings.md#cable-rated-below-its-supplys-voltage) | `rating-cable-voltage` | Warning |
| [Cable cores on different supplies](checks/ratings.md#cable-cores-on-different-supplies) | `rating-supply-mixed` | Note |
| [Cable supply with no line-to-neutral voltage](checks/ratings.md#cable-supply-with-no-line-to-neutral-voltage) | `rating-supply-no-voltage` | Note |
| [Rating value ECAD does not read](checks/ratings.md#rating-value-ecad-does-not-read) | `rating-bad-value` | Note |

What each one means, with examples and how to put it right, is in [Checks: ratings](checks/ratings.md). What the rating checks
calculate is in [circuits.md](circuits.md).

### Terminal strips

| Shown as | Name | Severity |
| --- | --- | --- |
| [More terminals than the strip offers](checks/terminals.md#more-terminals-than-the-strip-offers) | `too-many-terminal-blocks` | Warning |
| [Terminal strip with one terminal](checks/terminals.md#terminal-strip-with-one-terminal) | `strip-one-position` | Warning |
| [Terminal drawn twice](checks/terminals.md#terminal-drawn-twice) | `terminal-block-twice` | Error |
| [Terminal level drawn twice](checks/terminals.md#terminal-level-drawn-twice) | `level-twice` | Error |
| [Terminal level with one clamp](checks/terminals.md#terminal-level-with-one-clamp) | `level-one-clamp` | Error |
| [Position mixes terminal types](checks/terminals.md#position-mixes-terminal-types) | `position-mixed` | Warning |
| [Jumper bar names a level the position lacks](checks/terminals.md#jumper-bar-names-a-level-the-position-lacks) | `level-missing` | Warning |
| [Strip names a terminal type no library has](checks/terminals.md#strip-names-a-terminal-type-no-library-has) | `terminal-type-unknown` | Warning |
| [Strip without the accessories its rule places](checks/terminals.md#strip-without-the-accessories-its-rule-places) | `strip-rule-not-followed` | Warning |
| [Jumper bar crosses a partition](checks/terminals.md#jumper-bar-crosses-a-partition) | `jumper-bar-across-partition` | Warning |
| [Jumper bar names positions the strip lacks](checks/terminals.md#jumper-bar-names-positions-the-strip-lacks) | `jumper-bar-orphan` | Warning |
| [Fuse terminals that are devices of their own](checks/terminals.md#fuse-terminals-that-are-devices-of-their-own) | `fuse-device` | Note |
| [Fuse positions without a rating](checks/terminals.md#fuse-positions-without-a-rating) | `no-fuse-rating` | Note |

### Cables

| Shown as | Name | Severity |
| --- | --- | --- |
| [More cores used than the cable offers](checks/cables.md#more-cores-used-than-the-cable-offers) | `too-many-cores` | Warning |
| [Core used by two wires](checks/cables.md#core-used-by-two-wires) | `core-twice` | Warning |
| [Cable reference with no other end](checks/cables.md#cable-reference-with-no-other-end) | `orphan-reference` | Warning |
| [Cable core not assigned (slash or add a wire, or mark it spare)](checks/cables.md#cable-core-not-assigned-slash-or-add-a-wire-or-mark-it-spare) | `core-open` | Warning (a spare core is normal; it does not stop a release) |
| [Core landed at one end only](checks/cables.md#core-landed-at-one-end-only) | `core-one-end` | Warning |
| [Core's stored place disagrees with the drawing](checks/cables.md#cores-stored-place-disagrees-with-the-drawing) | `core-place-stale` | Error |
| [Cable line does not meet a core it shows](checks/cables.md#cable-line-does-not-meet-a-core-it-shows) | `slash-misses-core` | Warning |
| [Cable not in the drawing yet](checks/cables.md#cable-not-in-the-drawing-yet) | `cable-not-drawn` | Note (a warning in the release check) |
| [Cable with no length](checks/cables.md#cable-with-no-length) | `cable-no-length` | Note (its cable type's used length leaves it out; one row per cable, while the project requires `cable.length`) |
| [Cable end drawn away from its plan](checks/cables.md#cable-end-drawn-away-from-its-plan) | `cable-end-off-plan` | Warning |
| [Cable cores do not run between the same two places](checks/cables.md#cable-cores-do-not-run-between-the-same-two-places) | `cable-end-places` | Warning |
| [Line missing from the wire list](checks/cables.md#line-missing-from-the-wire-list) | `wire-list-short` | Warning |
| [Wire between two enclosures in no cable](checks/cables.md#wire-between-two-enclosures-in-no-cable) | `wire-between-enclosures` | Warning |
| [Cable end no gland type suits](checks/cables.md#cable-end-no-gland-type-suits) | `no-gland` | Note |
| [Gland that does not suit its cable](checks/cables.md#gland-that-does-not-suit-its-cable) | `gland-unsuited` | Warning |
| [Cable value ECAD does not read](checks/cables.md#cable-value-ecad-does-not-read) | `cable-bad-value` | Warning |
| [Drain core on a cable with no shield](checks/cables.md#drain-core-on-a-cable-with-no-shield) | `cable-drain-unshielded` | Warning |

### PLC

| Shown as | Name | Severity |
| --- | --- | --- |
| [Slot number given twice in one node](checks/plc.md#slot-number-given-twice-in-one-node) | `slot-twice` | Error |
| [Two CPUs in one PLC node](checks/plc.md#two-cpus-in-one-plc-node) | `second-cpu` | Warning |
| [Slot names a node that is not in the project](checks/plc.md#slot-names-a-node-that-is-not-in-the-project) | `node-missing` | Warning |
| [Slot number its node does not have](checks/plc.md#slot-number-its-node-does-not-have) | `slot-range` | Warning |
| [PLC slots in no node](checks/plc.md#plc-slots-in-no-node) | `no-node` | Note, count |
| [Channel drawn twice](checks/plc.md#channel-drawn-twice) | `channel-twice` | Error |
| [Channel beyond the slot's count](checks/plc.md#channel-beyond-the-slots-count) | `channel-over` | Warning |
| [Channel drawn as another PLC type](checks/plc.md#channel-drawn-as-another-plc-type) | `channel-type` | Warning |
| [Channel range with the same minimum and maximum](checks/plc.md#channel-range-with-the-same-minimum-and-maximum) | `channel-range` | Warning |
| [PLC common with no wire](checks/plc.md#plc-common-with-no-wire) | `common-unwired` | Warning |
| [Address blocks overlap](checks/plc.md#address-blocks-overlap) | `address-overlap` | Warning |
| [Address given twice](checks/plc.md#address-given-twice) | `address-twice` | Warning |
| [Address block past byte 65535](checks/plc.md#address-block-past-byte-65535) | `address-overflow` | Warning |
| [Used channels with no address](checks/plc.md#used-channels-with-no-address) | `no-address` | Note |
| [Wire runs through a PLC slot](checks/plc.md#wire-runs-through-a-plc-slot) | `wire-through-slot` | Warning |
| [PLC texts too large for their cells](checks/plc.md#plc-texts-too-large-for-their-cells) | `plc-text-wide` | Note |
| [No room for a wire's number at a PLC slot](checks/plc.md#no-room-for-a-wires-number-at-a-plc-slot) | `no-label-room` | Note |
| [PLC variable given twice in one PLC](checks/plc.md#plc-variable-given-twice-in-one-plc) | `plc-variable-twice` | Error |
| [PLC variable an export leaves out](checks/plc.md#plc-variable-an-export-leaves-out) | `plc-variable-chars` | Warning |

### Connectors

| Shown as | Name | Severity |
| --- | --- | --- |
| [Connector pin drawn twice on one half](checks/connectors.md#connector-pin-drawn-twice-on-one-half) | `connector-pin-twice` | Error |
| [Connector pin drawn on two pages with different wires](checks/connectors.md#connector-pin-drawn-on-two-pages-with-different-wires) | `connector-pin-two-wires` | Error |
| [Connector halves of two families](checks/connectors.md#connector-halves-of-two-families) | `connector-family` | Warning |
| [Connector halves of two sizes](checks/connectors.md#connector-halves-of-two-sizes) | `connector-size` | Warning |
| [Connector pins without a mate](checks/connectors.md#connector-pins-without-a-mate) | `connector-lone-pin` | Note |
| [Connector pin beyond its pin count](checks/connectors.md#connector-pin-beyond-its-pin-count) | `connector-over` | Note |

### Pages, styles and title blocks

| Shown as | Name | Severity |
| --- | --- | --- |
| [Built-in symbols older than the library](checks/pages.md#built-in-symbols-older-than-the-library) | `starter-out-of-date` | Note, count |
| [Report pages run into another page's number](checks/pages.md#report-pages-run-into-another-pages-number) | `continuation-clash` | Warning |
| [Page type not found; drawn as its usual type](checks/pages.md#page-type-not-found-drawn-as-its-usual-type) | `page-type-unknown` | Warning |
| [Folder start number not read](checks/pages.md#folder-start-number-not-read) | `folder-start-unknown` | Note |
| [A folder's page numbers run into another folder's](checks/pages.md#a-folders-page-numbers-run-into-another-folders) | `folder-runs-overlap` | Warning |
| [The cover's symbol legend does not show every symbol](checks/pages.md#the-covers-symbol-legend-does-not-show-every-symbol) | `cover-legend-cut` | Note |
| [The cover's notes are past 40 notes of 400 characters; the rest are not shown](checks/pages.md#the-covers-notes-are-past-40-notes-of-400-characters-the-rest-are-not-shown) | `cover-notes-cut` | Warning |
| [A value is cut in the title block](checks/pages.md#a-value-is-cut-in-the-title-block) | `title-value-cut` | Note |
| [Text prints over something else, or past the frame](checks/pages.md#text-prints-over-something-else-or-past-the-frame) | `text-over` | Warning |
| [Title block fields this build cannot fill](checks/pages.md#title-block-fields-this-build-cannot-fill) | `title-binding-unknown` | Note |
| [Page sheet differs from its frame's; the frame wins](checks/pages.md#page-sheet-differs-from-its-frames-the-frame-wins) | `frame-sheet-differs` | Warning |
| [Style not found; drawn without it](checks/pages.md#style-not-found-drawn-without-it) | `style-unknown` | Note |
| [Style records past the limits are ignored](checks/pages.md#style-records-past-the-limits-are-ignored) | `style-limits` | Note |
| [Stored value ECAD cannot use](checks/pages.md#stored-value-ecad-cannot-use) | `value-unread` | Warning |
| [Built-in defaults damaged: safe values used](checks/pages.md#built-in-defaults-damaged-safe-values-used) | `defaults-damaged` | Warning |
| [Picture missing or damaged](checks/pages.md#picture-missing-or-damaged) | `image-lost` | Warning |

### Panel layout

| Shown as | Name | Severity |
| --- | --- | --- |
| [Rail too full](checks/panel.md#rail-too-full) | `rail-full` | Warning |
| [Devices overlap on a rail](checks/panel.md#devices-overlap-on-a-rail) | `rail-overlap` | Warning |
| [Off its side](checks/panel.md#off-its-side) | `off-face` | Warning |
| [Side on no page](checks/panel.md#side-on-no-page) | `face-not-shown` | Warning |
| [Things meet with the door shut](checks/panel.md#things-meet-with-the-door-shut) | `depth-clash` | Warning |
| [Footprints overlap](checks/panel.md#footprints-overlap) | `footprint-overlap` | Warning |
| [Placed in another location's panel](checks/panel.md#placed-in-another-locations-panel) | `footprint-location` | Warning |
| [Placed device with no size](checks/panel.md#placed-device-with-no-size) | `no-size` | Note |
| [Devices not in the panel yet](checks/panel.md#devices-not-in-the-panel-yet) | `not-in-panel` | Note (a warning in the release check) |
| [Panel does not fit the sheet at its scale](checks/panel.md#panel-does-not-fit-the-sheet-at-its-scale) | `panel-too-big` | Warning |
| [Mounting plate too large for its enclosure](checks/panel.md#mounting-plate-too-large-for-its-enclosure) | `plate-too-big` | Warning |
| [A dimension lost its end](checks/panel.md#a-dimension-lost-its-end) | `dimension-orphan` | Note |
| [Comb busbar not drawn: a device left its rail](checks/panel.md#comb-busbar-not-drawn-a-device-left-its-rail) | `busbar-off-rail` | Warning |
| [Comb busbar on two rails, counted on one](checks/panel.md#comb-busbar-on-two-rails-counted-on-one) | `busbar-two-rails` | Warning |
| [Panel note does not fit its page](checks/panel.md#panel-note-does-not-fit-its-page) | `panel-note-not-shown` | Warning |
| [Loose part also drawn on a panel](checks/panel.md#loose-part-also-drawn-on-a-panel) | `loose-and-drawn` | Note |
| [Panel not as in 3D](checks/panel.md#panel-not-as-in-3d) | `differs-from-3d` | Warning |
| [Left out by the last update from 3D](checks/panel.md#left-out-by-the-last-update-from-3d) | `left-out-of-3d-update` | Warning |
| [Picture from 3D of another size](checks/panel.md#picture-from-3d-of-another-size) | `picture-out-of-date` | Note |
| [Picture from 3D missing or damaged](checks/panel.md#picture-from-3d-missing-or-damaged) | `view-lost` | Warning |

### Power and heat

[Power](power.md) adds rows for each supply and each enclosure with heat conditions, worked out again
after each change that can reach them. A project with no supply that has loads and no enclosure with heat
conditions has none. Each says its own sentence: `-G01's loads draw 10.6 A; its capacity is 10 A`,
`+CAB1's heat loss is 320 W; its capacity is 226.9 W at 40 °C`.

| Check | Kind | Severity |
| --- | --- | --- |
| [Current drawn above the supply's capacity](checks/power.md#current-drawn-above-the-supplys-capacity) | `power-over` | Error |
| [Supply above its warn level](checks/power.md#supply-above-its-warn-level) | `power-above-warn` | Warning |
| [Inrush above the supply's boost](checks/power.md#inrush-above-the-supplys-boost) | `power-peak-over` | Warning |
| [Supply not checked against its capacity (a load's current is not known)](checks/power.md#supply-not-checked-against-its-capacity-a-loads-current-is-not-known) | `power-load-missing` | Note |
| [Load fed by two sources](checks/power.md#load-fed-by-two-sources) | `power-two-sources` | Warning |
| [Load reached by no source](checks/power.md#load-reached-by-no-source) | `power-load-unreached` | Note |
| [Supply with loads but no rated current](checks/power.md#supply-with-loads-but-no-rated-current) | `power-no-capacity` | Note |
| [Loads with no current data](checks/power.md#loads-with-no-current-data) | `power-no-load-data` | Note (one count row) |
| [Motor with no rated current](checks/power.md#motor-with-no-rated-current) | `power-motor-no-current` | Note |
| [Potential with no supply typed](checks/power.md#potential-with-no-supply-typed) | `power-no-supply` | Note |
| [Potential nets reach no supply](checks/power.md#potential-nets-reach-no-supply) | `power-potential-unfed` | Note |
| [Supplies feed each other in a loop](checks/power.md#supplies-feed-each-other-in-a-loop) | `power-loop` | Warning |
| [Power value out of range, not used](checks/power.md#power-value-out-of-range-not-used) | `power-value-ignored` | Note |
| [Supply trace stopped at its bound](checks/power.md#supply-trace-stopped-at-its-bound) | `power-trace-bounded` | Note |
| [Power supply with no supply side](checks/power.md#power-supply-with-no-supply-side) | `power-no-supply-side` | Note |
| [Potential fed by a device that is gone](checks/power.md#potential-fed-by-a-device-that-is-gone) | `power-fed-by-missing` | Warning |
| [Heat loss above the enclosure's capacity](checks/power.md#heat-loss-above-the-enclosures-capacity) | `heat-over` | Error |
| [Enclosure heat loss above its warn level](checks/power.md#enclosure-heat-loss-above-its-warn-level) | `heat-above-warn` | Warning |
| [Enclosure not checked against its capacity (a load's current is not known)](checks/power.md#enclosure-not-checked-against-its-capacity-a-loads-current-is-not-known) | `heat-load-missing` | Note |
| [Enclosure heater too small](checks/power.md#enclosure-heater-too-small) | `heat-heater-short` | Warning |
| [Enclosure limit not above its ambient](checks/power.md#enclosure-limit-not-above-its-ambient) | `heat-limit-below-ambient` | Error |
| [Enclosure with no heat transfer chosen](checks/power.md#enclosure-with-no-heat-transfer-chosen) | `heat-no-transfer` | Note |
| [Devices with no heat loss typed](checks/power.md#devices-with-no-heat-loss-typed) | `heat-no-loss` | Note (one row per enclosure) |

A supply's row (and a load fed twice) offers **Show in Power**; an enclosure's **Show in Heat**, or **Choose heat
transfer** for `heat-no-transfer` (**Open Standards ▸ Power** while the heat-transfer table is empty); a
potential's row, and a cable's `rating-supply-no-voltage`, **Open potentials**. A `power-potential-unfed` row names a Fed by
that is not a source (`24V: 1 net reaches no supply; Fed by -P01, which is not a source`), else asks for one.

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
