# The command reference

There is no generated reference file. The reference is live: each command describes its own parameters, and
you read that description from the running program.

## Where to read it

- **MCP:** the `list_commands` tool lists the commands the agent may run, with id, label, menu path, aliases
  and parameters text, each marked `"agent": "read"` (runs with writes off) or `"write"`. Pass `filter` (part of
  an id, a label or an alias) to narrow it: `{"filter": "cable"}`; `{"all": true}` lists every command, the
  refused ones marked `"agent": "refused"` and `"enabled": false` with the reason. See [mcp.md](mcp.md).
- **The control channel:** `engine.commands` returns the same list (id, label, menu path, shortcut, aliases,
  parameters text, enabled). See [control-protocol.md](control-protocol.md).

## Where the text comes from

A command's parameters text is made from its params struct, never written by hand
(`commands::help_of` in `crates/ecad-engine/src/commands/mod.rs`, which calls
`ecad_electrical::commands::input::help` on the struct's JSON Schema):

- the fields come first, required ones before optional ones (`?` marks an optional field), each with its kind;
  a closed set of words is an enum, so its words are listed (`"traditional"|"fan"`);
- then the struct's doc comment: the summary, and its notes (alternative forms, units, refusals);
- then each field's doc comment, as that field's help.

For example:

```
{cable: hex id, view?: "traditional"|"fan"} How a cable is drawn. `cable`: The cable.
```

So the text changes when the struct's docs change, and it is the same everywhere it is shown. The full JSON
Schema of a command's parameters is `commands::schema_of`, and of its reply `commands::reply_schema_of`; MCP's
`describe_command` tool shows both, with the parameters text (see [mcp.md](mcp.md)). Every command offered to agents has
the schema of its reply. A drawing command (`line`, `move`, `entities`) has a parameters text and no schema of its
parameters.

A command that is refused answers a sentence and a kind, from a closed list: `not_found`, `not_allowed`, `needs_value`,
`in_use`, `read_only`, `busy`, `damaged_file` or `failed` ([what each means](mcp.md#the-kind-of-a-refusal)).

## Where an agent starts

Read the project with `project` (pages, folders, counts), `devices` (each with its connection points' IDs and
labels, and in `rating_fields` the rating fields that device takes with `setprop`), `nets` and `references`; wire two points with `connectpoints {from, to}`. A generic command can be tried
first with `execute`'s `dry_run`, which answers the ops it would record, what they change and its reply, and
records nothing ([mcp.md](mcp.md#dry-runs)).

## Generic and session commands

Every command has one definition: its id, its params type and its reply type (`Request`). A **generic
command** is a declaration in `ecad-electrical` (`simulate` in `ecad-simulation`): that definition with its access (whether it only
reads), the files it reads or writes, and its edit. It is one `Entry` line in the `GENERIC` list of
`crates/ecad-engine/src/commands/mod.rs`, and the one generic runner does the rest (read the parameters,
lock the project, commit the edit as one transaction, answer); the agent gate reads the same declaration. A
generic command needs no drawing session to work out its ops, so it can be dry-run; a session command cannot. A
**session command** needs the drawing session (pages, the drawing, the views) and lives in its feature area's
`commands` module of `ecad-engine`, registering its specs in `commands::specs` and its typed input in
`typed_commands`. Both kinds reach the command line, scripts, the control channel and MCP the same way, and both
get their parameters text from their params struct.

How to add a command: [../developer/commands.md](../developer/commands.md).

## Replies with several forms

A reply that can take more than one shape names its shape in one field, and its reply schema
(`describe_command`) lists each shape with its fields. `place` says what it placed in `placed`:
`symbol` (a starter symbol), `continuation`, `level` (a terminal level), `channel` (a PLC
channel), `half` (a connector half or pin), `project_symbol` or `definition`. Every form that makes
or joins a device also answers what the placement proposed, under `function` and `location`: each
with `set` (the devices that took the value) and `conflicts` (each with `device`, `tag`, `from`,
`proposed` and `all_symbols`). Commands with several outcomes say which in `how` (`ecaddelete`,
`renumber` and `finalise`: `preview`, `renumbered` or `unchanged`, …).

## Locations and functions

Every parameter that names a location or function takes its key, its full designation (`+SITE+ROOM+CP1`), or one level
alone while only one entry has it; several are refused, naming each. `designations` lists both trees in tree order, each row
with `key`, `parent`, `depth`, `tag` (its own level), `designation` (the full one), `devices`, `under` (the devices at it and
below), `pages`, `pages_under` and `enclosure`; `under` and `search` narrow it. `designationadd` adds the levels that are not there (or under
`parent`), `designationedit` renames an entry's own level, `designationmove` puts it under `parent` (`null`: the top level),
`designationmerge` answers every pair in `merged`, and `designationremove` takes `children: true` for a whole branch and
answers what went in `removed`. `designationadd` and `designationedit` take the `language` their `description` is in
(`english`, `german`, `french`; default: the drawing language, `print.language`); `null` clears that one alone. A row's
`description` is the one the drawing shows, its `descriptions` all of them by language. No device is written by a rename or a move.

## Values for one cable, wire or gland

Where a type is named (`cableedit`'s `cable_type` and `from`/`to` `gland`, `wiretype`'s `value`) the word `custom` gives that
one object values of its own. `customtype` types them (`fields`, by the keys `styles` lists for the catalogue), answers them
with no `fields`, and keeps them as a named type with `save_as`. A value left out gives no result and no check.

A part type is its name alone: `partline`'s `type` takes a word of its schema, `custom:<name>`, or the name of a saved
type, and any other word is refused with the list. `partline` with the devices alone answers their `lines` and `types`.
`customtype {"device", "line", "save_as"}` gives the line that name and puts it on the list. `setstyle` with `rename` renames a saved type wherever it is used; `deletestyle`
leaves the accessories its name, or gives them the type `replace_with` names.

`connectortype` saves a connector as a type: a drawn one (`device`), or what it is built from, in `connector`'s own words. `connector` takes
its name or id as `family`; `styles` with the catalogue `connector` lists them.

## Notes and texts

`text` draws one text of one line or several (`\n` in `text` starts a new line). `modifytext` changes what it says, its
place, height, `width` (in mm, where its lines wrap; 0: they do not) or `align` (`left`, `center`, `right`; the text stays
in its place); with empty `says` the text is taken away. `findtext` lists the texts with some words, by page, with the field
of the sheet, and with `replace` what each would say; it changes nothing. `replacetext` with the same words changes them in
one step, all or the `texts` named. Tags, wire numbers and the other texts ECAD writes are not looked in.

## Images

`images` lists the pictures a project keeps, each with its pixels and bytes, the pages it is on (`pages`, each with its
`placed` id) and the devices that link to it. `addimage` and `replaceimage` keep a PNG or JPEG file (`path`) or base64
`data`, made smaller unless `keep_original` is true; `renameimage` and `removeimage` do what they say. `placeimage`,
`modifyplacedimage` and `deleteplacedimage` put an image on a page, change it and take it off; a placed image is also moved,
copied, turned (in quarters), scaled and erased by its handle like any object. It lies under everything else on the page.
With no parameters `placeimage` asks for a click. A DXF export leaves images out and says on which pages. `deviceimages` sets the images of a device. `cleanupimages` takes the bytes nothing needs out of the file;
it is not a step and cannot be undone.

## Trying the circuit

`simulate` tries the project's circuit before anyone builds it, to find faults in its logic and in its drawing. It only reads: it works
with writes off, and nothing that is assumed, pressed, cut or broken is stored. It is no exact picture of the electricity: a load is a
resistance, times are round figures, and starting currents, leakage to earth and the program of a PLC are left out.

1. Run `simulate {}`. The circuit runs as drawn for a second (`run_ms`), breakers on and nothing pressed, and `devices` has each
   device with its `state` in words, its `volts` and its `amps` (`at_least` when something it feeds does not say what it draws), and in
   `values` what a sensor with a signal gives and each channel of a PLC card gives or reads, with the values it `takes`. When
   every breaker and disconnect is off at the end, `all_off` says so first, and `why` of a dead device names the first one that is off on its way.
2. `unfed` names the line potentials that nothing feeds: all that is on them is dead. Say what comes in with
   `"setup": {"supply": "400/230 V 3~ 50 Hz"}` (or `"24 V DC"`), for this trial only, or give the project its incoming supply.
3. `supposed` names the lines that the drawing lets be fed in more than one way: one with a supply typed that comes in somewhere, by an arrow or at
   a terminal, and that a contact could lead to as well. `taken` says what it was taken for: `its_own` supply, `led_to` through the contact of the
   device in `by`, or `behind_itself`, its name drawn again behind a contact that it feeds itself. Two supplies that each go through a contact or
   to one side of a change-over both feed what lies between them. `what` says where, and how to settle it: with `fed_by` of that potential in
   `wiresettings`. That is the power supply it comes from, the terminals or the plug it comes in at, or the device whose contact leads to it.
   `doubts` has what else the drawing leaves open or has twice: a way back that is not known, a line on earth, one name behind two breakers of one
   supply, and lines that each have one phase typed with a load between two of them. `what` says how to settle each.
4. `unknown` has what the drawing does not say, by device: what is not known, what follows from it, and where to say it. A device that
   nothing says what it does lets nothing through, and nothing is live behind it because of a name on its wires. `behind` has each such
   device with what is `dead` only because of it, and a dead device says in `why` which one its way goes through.
5. `kinds` has one example of each symbol of such devices: its points, what it `can_be`, the likeliest first, and a `proposal` made from the
   marks of its points. Show it to your person, complete it, and [give it back](#what-a-device-is).
6. `notices` has what went wrong, with the time and the thing it is about: a breaker that tripped, a short circuit, a voltage too high or
   too low, a phase missing, plus and minus the wrong way round, a relay that chatters, a 4 to 20 mA loop that is broken, a sensor on an
   input for another signal, an analogue output that reaches nothing.
7. Write a test, with the names `devices` answers.

Each list has at most 200 rows; `total` says how many there are, and `next` goes into `after` for the rest. The same call gives the same
answer each time.

`simulate` writes no file. The PDF of the test results is made in the window alone, by a person: **Export PDF** in Simulation ▸ Manage ▸ Results.

### Tests

A test is a JSON object: `format` (`"ecad-test/1"`), `test` (its name), `steps`, and if wanted `notes`, `repeat` (1 to 1000 times) and `setup`.
It begins with the circuit as drawn, or as its [setup](#how-the-circuit-begins) has it, and stops at the first step that fails.
`describe_command` has its schema, with every step and word. A step can have a `note`, which is given back with what came of it.

| Step | Does |
| --- | --- |
| `{"do": "press", "what": "-S1"}` | holds a button until `let_go`; a switch that stays goes over to its other position |
| `{"do": "on", "what": "-Q1"}`, `off` | switches a breaker, a disconnect or a switch that stays; an output of a PLC to 1 or 0; what a sensor senses |
| `{"do": "trip", "what": "-F1"}`, `reset` | a breaker, a fuse, an overload relay or a drive |
| `{"do": "turn", "what": "-S3", "to": 2}` | turns a switch to a position, counted from 0, always by its number; one with a spring there is held until `let_go` |
| `{"do": "cut", "what": "-Q1:2 to -K1:1"}`, `mend` | a wire; `mend` also makes a broken device whole |
| `{"do": "lose", "what": "L1"}`, `give_back` | a mains or a power supply |
| `{"do": "fail", "what": "-K1", "fault": "welded"}` | a fault: `welded` or `stuck` contacts, a `jammed` motor or valve, a load `burnt_out`; `under` or `over`: a sensor with a signal or an analogue output gives 3.5 or 22 mA of 4 to 20. `mend` ends it |
| `{"do": "force", "what": "%I0.0", "to": 1}` | has an input of a PLC read 1 or 0, an analogue one a value; `null`: what it has again |
| `{"do": "set", "what": "-A2:AO0", "to": 5}` | sets an analogue output (V or mA), or a sensor with a signal, in the unit of its measuring range |
| `{"do": "ramp", "what": "-A2:AO0", "to": 10, "over_ms": 3000}` | the same, evenly from where the value is |
| `{"wait_ms": 500}` | lets time pass |
| `{"check": "-K1", "is": "on", "within_ms": 200}` | how a thing stands: `on`, `off`, `tripped`, `broken`, `jammed`, `forward`, `backward`, `no_notice`; an analogue input `under_range` or `over_range` |
| `{"check": "-M1", "above": 3.5, "of": "amps"}` | a figure `above` or `below` a value: `amps`, `volts` or `speed` (percent) |
| `{"check": "-A1:AI0", "above": 11.9}` | with no `of`, or `value`: what a sensor or an analogue output gives, or an analogue input reads |

- **Times** are the circuit's own, not the clock's. A check looks at once; `within_ms` gives it so long to come true, and `for_ms` has it stay
  true for so long. A contactor takes 20 ms to pull in and a motor 1 s to run up, so a check after a press needs `within_ms`. A test takes
  at most ten minutes and goes through at most 100,000 steps.
- **Values** begin at their low end (0 V, 4 mA, 0 bar), and one outside is refused with the range. A sensor takes the values of its measuring
  range, a channel those of its signal; a thermometer is read in °C. An input reads what is really on its wires, so check it, and not the
  output, to find a fault in the drawing.
- **A word that stands twice** in one step is refused in a file.
- **Ids** go beside names when the program writes a test, and you leave them out. See [Held by id](#held-by-id).
- **Names** are those on the drawing: a device (`-K1`), a part of one (`-X1:4`, the lamp in a push button `-S1:X1/X2`), a channel of a PLC by its address or its card (`%I0.0`,
  `-A1:DI0`), a wire by its two ends or its number, a mains by its first line (`L1`). Where two things have the same name each gets what
  tells them apart, as `devices` shows.
- **A position** is called as the description of its selector has it (`Hand / Auto`): `at Auto`, `turn -S3 to Auto`. `position` beside that has
  its number, in `devices` and in each step of the outcome. Without such names it is `in position 1`.
- **The outcome** has `passed`, each step as a sentence with when it was over, and in `failed` the step that failed with what was found
  instead. A notice does not fail a test by itself: check for `no_notice`.
- **A test with something wrong in it does not run.** The refusal lists every step at fault. It is `not_found` when only names are wrong,
  else `needs_value`.

[`examples/demo/test-pump.json`](../../examples/demo/test-pump.json) is a whole test, of the pump of the demo project. Its supply is
`400/230 V 3~ 50 Hz`.

A project keeps tests of its own, which its person runs too:

- `tests {}` lists them by name; `{"read": "Pump starts"}` answers one whole in `content`, with the setup they share: give it to `simulate` as `test`.
- `addtest {"test": {…}}` keeps one, or several (`ecad-tests/1`) with the setup they share. One takes the place of the test with its name, or of
  the one in `replace`. It is refused as a whole when a field is not known. What the drawing does not have is told in `wrong`, and stays as you gave it.
- `removetest {"test": "Pump starts"}` takes one out.

Each is one step to undo. Add a test once it passes and your person wants it kept; what came of a run is never stored.

### Held by id

A test you write names its things and nothing more. When the program reads it into a project it looks each name up and puts what the project knows
the thing by beside it, so that the test still means the same device when that is called otherwise:

```json
{ "do": "press", "what": "-S02", "id": { "device": "0192f3a4b5c6d7e8f90123456789abcd" } }
```

| `id` | Of |
| --- | --- |
| `{"device": …}` | a device |
| `{"device": …, "part": "4"}` | one part of it, as in its name `-X1:4` |
| `{"device": …, "input": 0}`, `"output"` | a channel of a PLC card, by its place there counted from 0, whatever number the card begins with |
| `{"wire": …}` | a wire |
| `{"potential": …}` | a mains, by the potential of its first line |

- **It stands** beside `what` and `check` as `id`, in a sensor that follows a device as `sensor_id` and `follows_id`, and in a kind for one device as
  `id`. A kind for a symbol has none.
- **The id counts.** The thing is found by it, whatever the name beside it says, and what came of the test has the name of today. To mean another thing
  in a file change the name and take the id out. In the window a name that is changed in the text counts by itself.
- **With no id** the name is looked up, as ever. `simulate` stores nothing, so it does not fill in ids: `addtest` does, and so does loading
  the test in the Simulation workspace.
- **An id that is not in the drawing** is refused at its step: the thing was deleted, or the test comes from another project. It is `not_found`, and the
  name is not used in its place, also where a thing here has it. Take the ids out to have a test found by its names in another project; the window asks for that when it loads such a file.

### How the circuit begins

`setup` says what is not in the drawing, beside a run or a test (`{"setup": {…}, "test": {…}}`) or in the test itself. Each part is left out
when it is as usual. Nothing of it is stored in the project.

| Part | Says |
| --- | --- |
| `"supply": "400/230 V 3~ 50 Hz"` | what comes in: it stands for the project's incoming supply, or, when no line follows that, for the lines in `unfed` |
| `"kinds": [{"symbol": "estop_2nc", "is": "switch", "ways": […]}]` | what devices are where the drawing does not say it, [below](#what-a-device-is) |
| `"breakers": "off"` | every breaker, motor breaker, residual-current device and disconnect is off. Left out, the circuit begins in its default state, as drawn: these are on. Either way fuses are in, an overload relay is not tripped, nothing is pressed, coils are dropped, switches and selectors are in their first position, a power supply is on once it is fed, and outputs of a PLC are 0 |
| `"start": [{"do": "off", "what": "-Q1"}]` | how single devices stand at the start, after `breakers`, as steps that take no time: a breaker `on` or `off`, a switch `on` or at a position, an output `on`, a sensor `set` to 5 |
| `"figures": {"motor_runs_up_ms": 3000}` | the figures that are to differ, below |
| `"sensors": [{"sensor": "-B2", "follows": "-M1", "after_ms": 2000, "then": "on"}]` | a sensor that follows a device: a flow switch that goes on 2 s after the pump began to run, and off when it stands |

- **A sensor that follows** has `then` `on` or `off`, or with a signal `"to": 8`: it goes there evenly in `after_ms` while the device runs, and as
  fast back to its low end when it stops. `on` is that it senses something: a contact that is closed at rest opens then. A device runs while it
  is on: a motor turns, a valve is open, a coil is in. A step that works the sensor wins until the device starts or stops the next time.
- **The figures,** with what they are as usual: `coil_pulls_in_percent` (85) and `coil_lets_go_percent` (50) of its voltage, `coil_pulls_in_ms` (20),
  `coil_lets_go_ms` (10), `voltage_too_high_percent` (110), `voltage_breaks_percent` (130), `breaker_holds_percent` (113) of its rating,
  `breaker_trips_ms` (5000), `motor_runs_up_ms` (1000), `timer_ms` (1000) of a timer that does not say its time, `input_on_percent` (62.5) and
  `input_off_percent` (20.833) of an input's voltage. Each has a range, and a value outside it is refused with that.
- **Where a test and the call both say the same thing,** of the same device or figure, the call is heard.

### What a device is

A new symbol of your own does not say what its device does until it is told. `givekind` stores it in the project, and undo takes it back:

- `{"symbol": "safety_relay_31", "kind": {"is": "safety_relay", …}}` for every device drawn with the symbol. Its placed copies are updated.
- `{"device": "-K3", "kind": {"is": "timer", "timing": "on_delay", "time_ms": 8000}}` for one device: its kind and figures alone, as its points
  and contacts are its symbol's. `is` can be left out. With `"part": true` its main part says it.
- With no `kind` what was said there goes. The device comes before its part, and that before the symbol. `wrong` in the answer says what a device
  lacks to be of its kind; it is grey until that is right.

`kinds` in `setup` says it for one trial and stores nothing, for every device with a symbol (`"symbol": "safety_relay_31"`, the name that `kinds`
in the answer has) or for one (`"device": "-K3"`). One for a device comes before one for its symbol, and both before what is stored. The forms are
the same.

```json
{ "kinds": [
  { "symbol": "safety_relay_31", "is": "safety_relay", "supply": ["A1", "A2"], "channels": [["S11", "S12"], ["S21", "S22"]],
    "reset": ["S12", "S34"], "voltage": "24 V DC",
    "ways": [ { "pole": "no", "points": ["13", "14"] }, { "pole": "no", "points": ["23", "24"] }, { "pole": "nc", "points": ["41", "42"] } ] },
  { "symbol": "estop_2nc", "is": "switch",
    "ways": [ { "pole": "nc", "points": ["11", "12"] }, { "pole": "nc", "points": ["21", "22"] } ] } ] }
```

| `is` | Needs | Takes too |
| --- | --- | --- |
| `passthrough` | `joins`, a list of points for each group | |
| `disconnect`, `residual_current_device`, `button` (springs back), `switch` (stays), `sensor` | `ways` | |
| `breaker` | `ways` | `rated_amps`, `curve` (`b`, `c`, `d`, `k`, `z`) |
| `fuse`, `overload_relay` | `ways` | `rated_amps` |
| `selector` | `positions`, `ways` with `closed_in` | `position_names`, `rest` (the position it begins in), `springs` |
| `switched_sensor` | `supply`, `ways` from its plus (PNP) or its minus (NPN) to its output | `voltage`, `amps` or `watts` |
| `transmitter` | `signal`, and `supply`, or of a thermometer `points` | `output`, `range`, `voltage`, `amps` or `watts` |
| `relay`, `pulse_relay` | `coil` | `ways`, `voltage`, `amps` or `watts` |
| `latching_relay` | `set`, `reset` | `ways`, `voltage`, `amps` or `watts` |
| `timer` | `coil`, `timing` (`on_delay`, `off_delay`, `pulse`, `flashing`) | `time_ms`, `ways`, `voltage`, `amps` or `watts` |
| `safety_relay` | `supply`, one or two `channels`, `ways`, and `reset` or `"resets": "by_itself"` | `resets` (`by_hand`, else `by_hand_let_go`), `feedback`, `time_ms` of delayed outputs, `voltage`, `amps` or `watts` |
| `power_supply` | `output`; `input` too, unless it gives by itself, as a battery does | `gives`, `rated_amps`, `voltage` of its input, `ways` |
| `lamp`, `motor`, `load` | `points`: two, three phases, or of a motor both ends of three windings | `voltage`, `amps` or `watts` |
| `drive` | `input` (two points or three phases), `output` (three phases, as its motor turns forward) | `enable`, `direction`, `safe_stop` (two points, or four for two channels), `speed_signal` with `signal`, or `speed_percent`, `up_ms`, `down_ms`, `ways`, `voltage` of its input, `gives` |
| `shunt_release`, `undervoltage_release` | `coil`; only in `also` of a breaker, a fuse, an overload relay or a residual-current device | `voltage`, `amps` or `watts` |

- **Points** are the labels on the drawing, of a pair with a plus and a minus the plus first.
- **A way** has its `pole`, `no` (open at rest), `nc` (closed) or `co` (a change-over), and its `points`: of a change-over the common, the closed
  side and the open side. `"power": true` is a main pole. `moves` is left out for one that moves with its device, else `on_trip`, `never` (the main
  poles of an overload relay) or `after_its_time`. `closed_in` has the positions of a selector, from 0.
- **A selector that goes back by itself** has `springs`: `[{"from": 0, "to": 1}, {"from": 2, "to": 1}]`, each `to` a position it stays in. A test
  holds it with `turn` until `let_go`. `"springs": "all_stay"` says that nothing springs, over a symbol that does; left out, it is as the device, its
  part or its symbol says. A trial begins in the lowest position that stays.
- **Ways that are left out** are the contacts drawn with built-in symbols. A figure that is left out is the one typed on the device.
- **More than one function:** `also` has the further ones of the same device, each a kind with its own points and ways: the lamp in a push button
  (`"also": [{"is": "lamp", "points": ["X1", "X2"]}]`), the release in a motor breaker, the lock of a guard switch, the timer block on a contactor.
  Each is a thing by itself in a test and in the answer, named by the device and its points: `-S1` is pressed, `-S1:X1/X2` lights. One drawn with
  built-in symbols, a push button with a lamp, needs no kind.
- **An emergency stop** is a `switch`: it stays when it is pressed, and `off` or a second `press` lets it go. No built-in symbol is one, so a push
  button that is drawn for it springs back.
- **A drive** runs its motor while it is fed, enabled and its safe stop is closed, at the speed of its signal and the other way round with its
  `direction`. With no speed given it is a soft starter, and with no `enable` it runs as soon as it is fed. Each pair of points that switches it is
  on by a contact between the two, or by a voltage there. After its safe stop opened, or after a trip, it does not start again by itself: its enable
  has to go off first. Its ready contacts move with it, its fault contacts `on_trip`. It has no current but that of its motor.
- **All that is wrong is said at once:** a kind without what it needs, a word that does not belong to it, a point that is not there or is named
  twice. A slot of a PLC is known from the slot, and cannot be given.

### Several tests

One file can have several tests, with the setup they share. No two have the same name, and there are at most 200:

```json
{ "format": "ecad-tests/1", "setup": { "supply": "400/230 V 3~ 50 Hz" },
  "tests": [ { "test": "The pump starts", "steps": [ … ] }, { "test": "The supply is lost", "setup": { … }, "steps": [ … ] } ] }
```

Give it as `test`. Each begins anew, and one that fails does not stop the rest. `tests` in the answer has how many `passed` and `failed`, and
for each test whether it passed, the step that `failed`, and its first 20 `notices`; run one alone for all its steps. What one test's own
`setup` says comes before the shared one. `unfed`, `unknown`, `behind` and `kinds` are told with the shared one.
[`examples/demo/tests-pump.json`](../../examples/demo/tests-pump.json) is one for the demo project.

## Report rows

`bom`, `wirelist`, `wiretypes` and `cablelist` answer a page of rows (`rows`, `total`, `flagged`, and `next` while more
follow), or with `path` write the CSV. Each row is a JSON object: the row's ids, then each cell under its
column's key, then `flags`, the keys of its cells marked `?` (given as null). A column's key is its word in the
report's column type (`CableColumn` and `BomColumn` in
`crates/ecad-electrical/src/reports/kept/columns.rs`, `WireColumn` in `crates/ecad-model/src/objects/report.rs`), the same list that makes the table and the CSV
headers, so the keys and the cells always line up.

- **`wirelist`:** ids `wire`; cells `wire_number`, `from`, `from_device`, `from_location`, `to`, `to_device`, `to_location`,
  `cross_section`, `colour`, `potential`, `wire_type`, `length`, `cable`, `core`, `ferrule`, `page`. With `report` (an id or
  name) it answers that report's columns and rows in its order, as its page and a release have them; the `report` command
  changes them ([reports.md](../user/reports.md#change-what-a-report-lists)).
- **`wiretypes`:** ids `wire_ids` (its wires); cells `wire_type`, `description`, `manufacturer`, `manufacturer_part_no`, `size`, `colour`,
  `wires` (a number), `run_length` (text: `12.5 + 3 without length`), `estimate` (metres, as the BOM counts them; empty
  when no length is typed and the type has no allowance).
- **`cablelist`:** ids `cable`, `used` and `spare` (counts; `spare` left out when the cable's cores are not
  known), `over`, `from_devices`, `to_devices`, `slashes` (each slash in book order: `representation`, `page`, `at`
  such as `2/D1`, and `cores`, the cores it shows); cells `tag`, `type`, `cores` (a number), `from_location`,
  `to_location`, `used_text`, `spare_text`, `from`, `to`, then the optional columns the listed cables have:
  `manufacturer`, `length`, `glands` (each end's gland size, picked or chosen), `shield`, `planned_from`, `planned_to`, `drawn`.
- **`labels`:** the labels to print, one row each. Without `kind` it gives only `counts`: for each kind its `labels` and its
  `unnamed` (what has no number or tag, and so no label). With `kind` (`wires`, `cable_cores`, `cables`, `terminals`,
  `terminal_strips`, `devices`) it gives a page of that kind's rows too. `location` keeps to one location and those inside it;
  `wire_label` is `number` or `number_and_target` (with the connection point this end goes on); `quantity` is how many of each. It has no `path`: the files are written by a
  person. Cells by kind, each with `label`, `location` and `quantity`: wires `this_end`, `other_end`, `size`, `colour`; cores
  those and `cable`, `core`; cables `type`, `from`, `to`; terminals `strip`; strips and devices `description`. Ids: `wire` and
  `device` (a wire's or core's end, a core's `cable` too), `cable` and `end`, `strip` and `connection_point`, or `device`.
- **`bom`:** ids `devices`, `entries` (and `accessory` with `strip`, `kit` in the nested layout); cells
  `location` (grouped by location) or `locations` (grouped by part), `qty` (a number), `unit`, `tags`, `line`
  (nested layout), `description`, `manufacturer`, `manufacturer_part_no`, `supplier_part_no`, `datasheet` and `link` (each when shown), then one
  `rating.<word>` per rating column. `order` is the Order qty as it prints, `pack_size` the sizes it is sold in, and `row`
  names the row for `bomorder`, `bought` and `bomplace` (left out on a row that cannot take an order), whose `order` is a pack size (`packs of 5`) or an order of
  your own (`14`). `consumable` is `yes` on a row of the Consumables; a row cut from
  stock counts pieces in `qty`, with `stock_length` (metres) and `cut_lengths`. `location` is the location the row is listed
  under: with `report {"report":"Parts list","roll_up":"2"}`, the one at level 2 above the device's own.
