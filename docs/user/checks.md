# Checks

ECAD checks the project as you draw: open ends, wires that only look connected, numbers and tags given twice, missing parts, ratings and more. A check
never stops your work. Any check can be [turned off](#turning-a-check-off), and any row can be [ignored](#ignoring-a-row).

| To | Do this |
| --- | --- |
| See what is wrong | Click the counter in the bottom bar, or press **F8** ([Where to see them](#where-to-see-them)) |
| Go from one to the next on the pages | **F4**, and **F3** to go back |
| Know what one means | The **?** at the end of its row |
| Put one right | [Fix buttons](#fix-buttons) |
| Say that one is meant | **Ctrl+I** ([Ignoring a row](#ignoring-a-row)) |
| Say which fields must be filled in | [Required fields](#required-fields) |

| Severity | Means |
| --- | --- |
| **Error** | Something is wrong, and a release stops on it unless you accept it |
| **Warning** | Probably wrong: look at it |
| **Note** | Worth knowing; often a count of things not filled in yet |

## Where to see them

- **The bottom bar** counts the errors (red) and warnings (yellow), or says `No problems`. It follows a moment after each edit.
- **The Checks screen**, Release ▸ **Checks**, lists them all.
- **The Check panel** has those on what you look at: with nothing selected the whole page, else the thing you picked, with those of the page itself
  above.
- **Every other panel** has the checks of the row picked under **Checks**. It says **No checks on …** only when there are none.
- **The Checks column of every list** has the worst mark of each row. Click it for that row's checks alone ([The Checks
  column](workspace.md#the-checks-column)).
- **The Release dialog** has them grouped for a release ([Releases](releases.md)).

### The Checks screen

- **Narrow it:** the chips **Errors**, **Warnings**, **Notes** and **Ignored**; **Search**; and **Show**, which picks the kinds listed. **Group** puts
  the rows by severity, message, object or page.
- **One page:** **Draw ▸ Check ▸ This page**. **Whole project**, or **Draw ▸ Check ▸ Project**, lists them all again.
- **Click a row** to mark it on its page and see it at the right with its fixes. **Go to**, the page's number or a double-click takes you there, with
  the place ringed.
- **Next** (F4) and **Previous** (F3), also in Draw ▸ Check, go through them in the order of the screen, with its search and chips. They pass over
  ignored rows and rows on no page, and work in every workspace. When you have put one right, **Next** is the one after it.
- **Two or more notes of one kind** are one row, `14 notes`: click it to list them. Errors and warnings always have a row each. **Export** has them
  all.
- **What it means:** the **?** at the end of a row, or a right-click on it, opens Help at that check.

### Which checks a thing has

- **A device** has those on its connection points, its symbols and the lines that end on them.
- **A wire** has those on its line. A wire and a terminal have those on their whole net, as when two potentials are joined.
- **A row that counts over the project** (`22 wires have no Size`) is on each thing it counts.
- An ignored row and a check that is off are left out everywhere. A kind you leave out with **Show** is only left out of the screen.

## Showing it on the page

**Draw ▸ Check ▸ Show** picks something out over the drawing until you press it again. It never prints. The bottom bar says how many there are and on
which pages.

- **Potential**: select a wire first. Every line of its potential has a band along it, on every page.
- **Open ends**: a ring at every free line end and at every connection point with nothing on it. A point [marked not used](wires.md#draw-a-wire) and a
  supply's feed have none, as in the list.
- **Representations**: select a symbol first. Every symbol of its device has a dashed outline.

## Fix buttons

Many rows have a button that does the usual thing in one step of undo, or opens the place to do it, such as **Join** for wires that look connected,
**Number them**, **Use it**, **Set location**, **Go to Standards** or **Update from library**. Some are named after their value: **Use A-0110 for
all**.

## Ignoring a row

For a row that is meant.

1. Press **Ignore** at its end, or pick it and press **Ctrl+I**.
2. Type a reason if it is worth one.
3. Press **Enter**. Esc leaves the row as it was.

The row leaves every counter, the panels and the release. It stays under the **Ignored** chip with its reason; **Put back** there, or **Ctrl+I**,
restores it.

- **It comes back by itself** when what it was about changes: a third potential on the bar, another wire on the point, 340 W where it said 320 W.
- **It stays ignored** when you rename a tag, move a symbol or renumber a page, and when the fault goes and comes back exactly as it was.
- **A row that counts** (`12 nets have no number`) is back when its number changes. To be rid of it, turn the check off.
- **Delete the object** and the ignore goes with it; Undo brings both back.

## Turning a check off

**Settings ▸ Checks** has every check under **Which checks run**, each with a switch. One that is off makes no row, is in no counter and holds no
release.

- **The switch is kept in the project.** With a company standard, **Change at** chooses the project or the standard. The project's choice stands over
  the standard's, **From** says which one decided, and **Reset** takes this one's choice away.
- **For one potential alone,** clear its **Check** in **Wiring ▸ Potentials** ([Leaving a potential out](wires.md#leaving-a-potential-out)).
- **A release says** how many rows are ignored, which checks are off and which potentials are left out: in its dialog, on the revision and in its
  folder.

## Required fields

Any field may be left blank while you work, but for what names an object. You choose which ones a finished object needs.

1. Open **Settings ▸ Checks ▸ Required fields** and pick a type of object at the left.
2. Turn on **Required** for a field.
3. If your company calls it something else, type that in **Shown as**, such as "Article No" for Supplier Part No.

Objects that leave a required field blank are one note, with the field's name: `7 part lines have no Article No`. A field that is not required lists
nothing. The fields and what they start with are in [Fields](../reference/fields.md).

- **The name** is used wherever the field is a heading or a label: the checks, the BOM and the other lists, their files, and the panels. It shows as
  typed, in every language.
- **The company's and the project's:** both are kept in the standard and in the project, whose own wins. **From** says where a value comes from.
  **Reset** gives one field the company's again, and **Apply company defaults…** all of them; it asks first.
- **Require none** turns them all off. The names stay.
- **Project** has the project's own details, such as Customer and Site. None is required until you say so; one that is blank is a row of its own: `The
  project has no Site`.

Some are counted in a way of their own:

- **A cable's length:** each cable with none is a row of its own ([Cable with no length](checks/cables.md#cable-with-no-length)).
- **A cable type** counts once if any cable uses it, and not at all when none does.
- **A terminal strip's** Manufacturer, Manufacturer Part No, Supplier and Supplier Part No count when any terminal type on it leaves them blank, and
  only for a strip on the BOM. Its label for each level counts when any level of a multi-level position has none of its own.
  Its Qty and Unit never count: a strip is counted by its terminals.
- **A cable's core** has its size and colour from its cable. It counts only when neither the cable nor the core gives one, and a wire type is not asked
  of it.
- **A part line's Unit** counts when none is given. `each` is a unit: give it and the line is complete.
- **A connector's** location for each half counts when a half has none of its own and the connector has none either.
- **A PLC channel** counts when it is used or reserved. An address the rule gives is not blank; one is when the project gives no addresses and none is
  typed. **A PLC slot's** address counts when it has channels and neither a start of its own nor one from its node.
- **A device's rating** has its own row for each device (**Device with no rating**).
- **Always filled in,** so requiring them lists nothing, and the screen says so: a page's description, a connector's family, a PLC slot's type and a
  channel's safe state.

## Every check

The words are those of the Checks screen; click them for what the check means. **Name** is what a [command](scripts.md#checks) and the search in Help
call it. **Count** means one row with a number, not one for each place.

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
| [Wire length not set (set an allowance in its wire type)](checks/nets.md#wire-length-not-set-set-an-allowance-in-its-wire-type) | `wire-allowance` | Note |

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
| [Delayed contact that does not fit its timer](checks/devices.md#delayed-contact-that-does-not-fit-its-timer) | `delay-differs` | Warning |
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
| [Value does not fit its field](checks/parts.md#value-does-not-fit-its-field) | `field-misfit` | Note (one row per value) |
| [Typed value differs from the part](checks/parts.md#typed-value-differs-from-the-part) | `part-differs` | Note (one row per value) |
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
calculate is in [Circuits](circuits.md).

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

A supply's row, and a load fed twice, has **Show in Power**; an enclosure's **Show in Heat**; one with no heat transfer **Choose heat transfer**, or
**Open the heat table** while that is empty; and a potential's, or a cable supply with no line-to-neutral voltage, **Open potentials**. **Potential nets
reach no supply** names a **Fed by** that is not a source (`24V: 1 net reaches no supply; Fed by -P01, which is not a source`), else asks for one.

## Limits

- No row does not mean that the drawing is right: each check's page says what it leaves out.
- What can be typed is in [Commands and scripts](scripts.md#checks).
