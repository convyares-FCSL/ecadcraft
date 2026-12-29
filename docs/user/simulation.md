# Simulation

Try a circuit on its own pages before anyone builds it. Press a button and see the contactor pull in, trip a breaker, cut a wire, take
a supply away, and see what is live and what stops. It finds mistakes in the logic and in the drawing.

It is not an exact picture of the electricity. [What it does not do](#what-it-does-not-do) says where it stops.

Choose **Simulation** in the workspace switcher (Ctrl+8). It shows the same pages as Draw, with the Browser and the bottom bar as they are.

**Live** is the page with the circuit working on it. **Manage** has [the settings](#settings), [every test](#the-tests-of-a-project) and
[what came of them](#results).

Is part of your own drawing pale and dead? Then a symbol of your own does not say what it does:
[Tell it what your own symbols are](#tell-it-what-your-own-symbols-are).

## Try the demo project

1. Open the demo project, choose **Simulation** and open the page **Power distribution**.
2. Press **Run**. The live lines take a colour, with arrow heads where current flows and their volts and amps beside them. The project says that
   `400/230 V 3~ 50 Hz` comes in. A drawing that does not say it is fed with that too, and the line over the page says so, with **Change** for
   another supply.
3. Everything is in its default state, as a drawing shows it: breakers on, nothing pressed, contactors dropped. To begin with every breaker off
   see [Settings](#settings).
4. Open **Control**. Right-click `-K01` and tick **Watch**: it stands on the card **Watch** at the right, on every page.
5. Press `-S02` on the page. `-K01` pulls in, and stays in when you let go: its own contact holds it.
6. Open **Field**: the motor turns, and **Watch** says that `-K01` is pulled in. Open **Motor starter** to see the three phases on their way to it.
7. Go back to **Control** and press `-S01`. The motor runs down.
8. Start it again, press **Cut wire** in the ribbon and click the wire over the coil. Everything stops. Press **Cut wire** again, right-click
   `-K01` and choose **Why is it off?**: it names the wire. The card **Check** has it too, marked **yours**.
9. Press **Mend all**, then **Stop**.

### Its PLC

The demo has a PLC with a card each of digital outputs (DQ), digital inputs (DI), analogue inputs (AI) and analogue outputs (AQ). Its program
does not run: you are the program.

1. Press **Run** and open **Control**. Click the selector `-S11`: it goes from Hand to Auto.
2. Open **PLC digital** and click channel 0 of the outputs, `Q0.0` "Pump on". The relay `-K11` pulls in and its contact starts the pump. Input
   `I0.0` "Pump runs" goes to 1, and so did `I0.2` "Auto selected" when you turned the selector.
3. Open **Field**: the motor turns. The page changed and the circuit went on. Click the sensor `-B01`, go back to **PLC digital**, and `I0.3`
   "Sump level high" is 1.
4. Click `Q0.0` again: the pump stops. In Auto nothing holds it but the PLC, and the start button does nothing.
5. Open **PLC analogue**, right-click the transmitter `-B11` and tick **Operate**. Move its slider there: at 5 bar input `IW2`
   "Pressure" reads 12 mA. Cut the wire under the transmitter: it reads 0 mA, which no pressure gives.
6. Press **Mend all**, put `QW2` "Speed setpoint" in **Operate** as well and move its slider. `IW4` "Setpoint read back" follows it.

**A mistake to find.** Turn `-S11` back to Hand, switch the motor breaker `-Q11` off on **Motor starter** and press `-S02` on **Control**. The
lamp `-H01` "Pump running" lights, though the pump stands: it is lit by a contact of the contactor, which pulls in all the same. That is a mistake
of the drawing, left in on purpose. `I0.0` is as wrong as the lamp, but `I0.1` "Motor breaker on" goes to 0, so a PLC can see it and light
the lamp "Fault" with `Q0.1`.

The selector has two positions, with no Off between them. Turned from Auto to Hand while the pump runs, the pump runs on, because the contactor
holds itself. `-S01` stops it either way, but in Auto only while it is pressed.

The same can be written down once and tried again after every change: [A test, step by step](#a-test-step-by-step).

## The ribbon

| Button | Does |
| --- | --- |
| **Run**, **Pause** | Let the time of the circuit go on, or stand still. You can work the circuit while it is paused |
| **Step** | Pause, and go on for 20 ms: what a contactor takes to pull in. Another time can be set in Manage |
| **Reset** | Everything in its default state again, at time 0 |
| **Stop** | End the trial. The lines of the graph stay to be read |
| **All on**, **All off** | Every breaker and disconnect of the project, on from the incoming one down, or off |
| **Speed** | How fast the circuit goes: ×0.1 to see a contactor pull in, ×10 to get past a long timer. The line over the page says it when it is not ×1 |
| **Cut wire** | While it is lit a click cuts a wire, or mends one that is cut. Esc ends it |
| **Supply lost** | Tick a supply to take it away, and take the tick off to give it back |
| **Mend all** | Wires, devices and supplies are whole again, and what tripped is on |
| **Flow**, **Potentials**, **Volts and amps** | What the page shows |
| **Graph** | What things did over time, at the foot of the page: [The graph](#the-graph) |

While a circuit is tried the drawing can't be changed, by you or by an agent. Leaving the workspace ends the trial.

## What the page shows

| Mark | Means |
| --- | --- |
| A thick coloured line | It has a voltage. The colour is its potential's: the colour of its wires where they have one, else one of a fixed set. With **Potentials** off all live lines have one colour |
| Arrow heads on a line | Current, going that way. On the way back to the supply they are grey, on the thin line |
| A small box beside a line | Its volts and amps. `≥` before the amps: something it feeds does not say what it draws, so it is at least this much. Volts alone: nothing flows, or the amps are not known |
| A contact | It is drawn as it stands now: closed like an NC contact, open like an NO contact. Its numbers still say what it is by default |
| A contact in magenta | It has moved out of its default state: a contactor that is in, a button that is pressed, a breaker that is off or tripped. In ink: it is in its default state. A breaker that is on is as thick as a live line |
| A yellow lamp, a green coil, a green ring that turns | Lit, in, turning the way the motor goes |
| A dot at a PLC channel | Green: 1. White: 0. A blue ring round it: you forced it |
| A small box beside a sensor or a PLC channel | The value it gives or reads, with its unit. **no value**: it has no supply, or its loop is open. A blue ring: you forced it |
| A cross in a red ring | The wire is cut there. Where its number is in the way the cross stands beside the wire, with a stroke through it |
| A red box that flashes | It tripped or broke. The line over the page says why, with **Go to** when it is on another page |
| A symbol that is pale | Nothing says what it does in a circuit, so nothing flows through it. Point at it to read what is missing, or [give it a kind](#tell-it-what-your-own-symbols-are) |

A box that would cover a tag, a symbol or another line is left out. Zoom in and it finds room, or point at the line.

## The mouse

- **A click** does the usual thing: it switches a breaker, a switch or an output, and resets what tripped.
- **Press and hold** a push button. It lets go when you do. A short click is long enough to pull a contactor in.
- **Point at** something to read its name, how it stands and what a click does.
- **A right-click** opens a list. First **Operate**, **Watch** and **Graph**, with a tick while the thing is there: click to put it on or take it
  off. Then all that can be done to it, faults too, and for what has no voltage **Why is it off?** with what is open on the way to it. An
  input of a PLC is forced only from this list. A wire has **Watch**, **Graph** and **Cut**.
- **Several at once:** drag a frame round them, beginning where nothing is worked by a click. The same list opens for all in it. **Watch** takes the
  wires too that lie wholly in the frame.
- **A push button with a lamp in it** is two things: `-S1` is pressed and `-S1:X1/X2` lights. A click on either presses it; for the list point at the
  one you mean.
- **When every breaker is off** the line over the page says so, with **All on**. **Why is it off?** names the first breaker that is off on the way,
  on another page too.
- **Before Run** the right-click and the frame put things on Operate, Watch and the graph too. A click works nothing then.
- **Set to…** in that list, or **Force to…** for an analogue input, takes a value: type it and press Enter.

## Tell it what your own symbols are

A built-in symbol says what it does: a coil, a breaker, a lamp. A symbol of your own does not, and neither does a built-in one that you
changed. It is pale, nothing flows through it, and all that is behind it is dead. When a trial begins the line over the page says so once: "-K3:
nothing says what it does. Behind it is dead: -K1, -K2".

Say what it is, once for each symbol. For a safety relay:

1. Press **Run**. It can be done before Run too.
2. Right-click the pale relay and choose **Give it a kind…**, the first line of the list. The same button is in the line over the page, under **Why
   is it off?** of a device behind it, and in **Manage ▸ Settings ▸ Not part of the simulation**.
3. **What is it?** has what the device can be, the likeliest first. Leave it on **Safety relay**.
4. The fields are filled in from the marks of its points: A1 and A2 where it is fed, S11-S12 and S21-S22 its channels, 13-14 a contact that is
   open by default. Of a reset with one marked point, S34, the other is where the wires of its button lead. What is filled in like that has a
   small ring until you change it. Check it against the data sheet.
5. Fill in what is missing. It is said at its field, in red, and **Use** waits for it.
6. Under **Try it** press **Alternative**: the contacts that are joined then are green on the symbol. In **Default** the others are.
7. Choose whether it is for **every device with this symbol** or only for this one, and press **Use**. The trial begins again.
8. Do the same with the emergency stop: **Switch or emergency stop**, which stays when it is pressed, with its contacts closed by default.
9. Press the reset button. The relay is in, and the contactors behind it follow.

- **A figure you leave out** is the one typed on the device. Where there is none it works at any voltage, and its amps are left out.
- **A selector:** type how many positions it has, and tick for each contact the positions it is closed in. They are counted from 0.
- **To change it,** right-click the device and choose **Change its kind…**, or press **Change…** in **Manage ▸
  Settings ▸ Given kinds**. **Take off** makes the device pale again.
- **A test can bring kinds of its own.** The form says so, with **Take over into the settings** to have them for every trial.
- What you give one device comes before what you give its symbol.

A card of a PLC is known from its slot, and needs none of this.

### A button with a lamp in it

One device can be more than one thing: a push button with a lamp, a breaker with a shunt release, a contactor with a timer block.

1. Right-click it and choose **Give it a kind…**. With contacts 13-14 and a lamp at X1 and X2 there are two tabs already, **Push button** and **Lamp**.
2. Where the marks do not say it, press **+ Function** and pick what else it is. A release is offered where there is a breaker to trip.
3. Each tab has its own points and contacts. Look at each, then press **Use**. The cross beside the tabs takes the one that is open off.

A push button with a lamp that is drawn with two built-in symbols needs no kind.

### A drive

1. Give the symbol the kind **Drive or soft starter**. L1 to L3 and U, V, W are filled in.
2. Pick the two points of its enable at **Enabled at**, and of its direction at **Backward at** if it has one. Each is on when a contact joins the
   two points, or when there is 24 V between them. With no enable it runs as soon as it is fed.
3. Pick the points of its **Safe stop**. **+** makes it one with two channels.
4. **Its speed by:** a signal, with its two points and what it carries (4..20 mA, 0..10 V), or a fixed value. With neither it goes to full speed,
   as a soft starter does.
5. Type how long it takes **To full speed in** and **To a stand in**, and add its contacts: those that say it is ready move with it, those of a
   fault **on a trip**.
6. Press **Use**. Close its enable: the drive and its motor say their speed, `50 %` or `backward 50 %`.

Click a drive that tripped to reset it, and right-click it to trip it. After a trip, or when its safe stop opened, it stays off until its
enable goes off and comes on again. Check says so.

## Operate and Watch

You work the page you see by clicking on it. The cards **Operate** and **Watch** at the right are for what is on other pages: switch something on
page 2 while you look at page 3. They hold only what you put there with a right-click, in your order, on every page and in every run. Run adds
nothing to them.

- **Operate:** a switch for what stays as it is put, **Trip** beside it for what can trip, **Press** for a push button, and the positions
  of what turns. A sensor that gives a value and an analogue output have a slider from one end of their range to the other, and a field to
  type the value in. One outside the range is refused, and the field says what it takes.
- **Watch:** a box that is lit while a thing is on, or its figure: a motor's speed and amps, a wire's volts, an input's 0 or 1, an analogue
  input's value. A blue ring: you forced it.

A row says its page (`p3`) where that is not the one shown. A click on its name goes there, a right-click opens the same list as on the page.
Drag a name to move its row, and take it off with ✕. **Add what is on this page** and **Clear** are in the card's "…" menu.

The four cards, **Operate**, **Watch**, **Script** and **Check**, fold, are pinned and moved, and are turned off and on under **View ▸ Panels**, as
[the other panels](panels.md) are.

## Check

**Check** has all that is wrong in the circuit now, on every page, the newest first: a short circuit, a breaker that tripped, too much
current on its way to a trip, a wrong voltage, a coil that chatters, a broken loop, and what you did yourself, marked **yours**. A device
that nothing is known of and a line that nothing feeds are there too.

1. A row says how bad it is (error, warning or note), the device and its page, since when, and what is wrong with its figures.
2. Click it to go there.
3. Press the button at its end, where there is one: **Reset**, **Mend**, **Why is it off?**, **Give it a kind…**, **Use a supply…** or **Fed by…**.

What is over stays, paler, with from when to when, so that you can still read of a short that tripped its breaker at once. **Clear** in the card's "…"
menu takes it away, and so does the next Run. The line over the page says the worst and how many more there are; a click on it opens Check.

These are not the checks of the drawing, which are in Draw.

## Values

A sensor gives a value when its Properties say its **Output signal** (4..20 mA). Give it a **Measuring range** too (0..10 bar) and you set bar, not
milliamperes. Wire it to an analogue input, press **Run** and move its slider: the input reads what really comes back through the wires. Cut
one of them and it reads **no value**, or what is left, and the line over the page says what is wrong.

## The graph

The graph says what came first and how long it took: did the contactor pull in before the lamp went out, and how long does the pump run
on?

1. In the demo project press **Run** and open **Control**. Right-click `-S02` and tick **Graph: on or off**. The graph opens at the foot of the
   page.
2. Right-click `-K01` and tick **Graph: on or off**, then `-M01` on **Field** with **Graph: speed**.
3. Press `-S02`, wait, and press `-S01`.
4. Click the graph where `-S02` goes up, then where `-K01` goes up. The line over the rows says the time between the two, and each row has
   its value at both.

- **On and off** are drawn as steps, a figure as a line between its least and its most, which stand under its name. Where nothing is known
  there is a gap. A row begins when you add it.
- **Drag** the lines to go back in time, turn the **wheel** over them to see a shorter or a longer time, and **double-click** to be back at
  now.
- **A click** sets the first cursor, the next the second, a third begins again. Near a change it stands on the change.
- Drag a name to move its row, and take it off with ✕. Drag the upper edge to make the graph higher.
- **Save as CSV…** writes every change of every row, in the order they stand. **Save as picture…** writes what you see.

After **Stop** the lines stay, to be read, measured and saved, and the graph says that the circuit is not running. **Run** and **Reset** begin them anew.

## A test, step by step

The card **Script** has a test: what to do, what to wait for and what to check, in order. It is the quick way to see that a circuit
still does what it did before a change.

Try it on the demo project. Its test is `examples/demo/test-pump.json`.

1. Choose **Simulation**, open the page **Control**, and press **Run**.
2. In **Script** press **Load…** and choose the file. Its steps start the pump, see that it holds, stop it, and trip its overload relay.
3. Press **Run test**. The circuit begins in its default state and the test works it on the page. The step at work is lit, and each one done has its
   tick.
4. At the end the panel and the line over the page say **Passed**. The circuit stands as the test left it, so you can look round or go on
   by hand.
5. Change `200` in "check -K01 is on within 200 ms" to `10` and press **Run test** again: it fails there, and says what it found. A
   contactor takes 20 ms to pull in.

- **Steps:** type over a value or a time, move a step with its arrows, take it off with ✕. **+ Wait** adds a step that waits. Click
  a device or a wire on the page and the panel has the steps that fit it: press one to add it. A click works the device too. A long test
  scrolls, and goes to the step at work by itself, or to the one that failed.
- **JSON** has the test as text. Change it and press **Use this text**. What is wrong is said with the number of its step, and until it is
  right the test stays as it was. An agent runs the same text with `simulate`. A test can say
  what comes in (`"setup": { "supply": "230 V 1~ 50 Hz" }`): the page is then fed with that.
- **Result:** when each step was done, what was found where one failed, and what else went wrong meanwhile.
- **Load…** puts the test of a file beside those you have, and **Save…** writes the test as a file, with what it needs of the Settings, so that it does
  the same for someone else. Under **Result**, **Save result…** writes what came of it.

**A test follows its devices.** When it is loaded or typed, each device, wire, channel and supply in it is looked up once by its name, and from then on
it is held by what the project knows it by. Call `-K01` something else and the test says the new name and still runs. Delete it and the step
says that it is not in the drawing: the test does not run until you take that step off or give it another device. It never takes another device that has the old
name. In **JSON** this stands as `id` beside the name. Leave it out in a test you write yourself. To have a step mean another device there, change the
name and take the `id` out.

While a test runs the page can't be worked by hand; **Stop test** ends it where it is. Pause, Step and Speed work as ever. It stops at the
first step that fails.

## The tests of a project

**Manage ▸ Tests** has every test, with how it went last. The one you pick is open at the right as a table, and is the same test as under
**Script** on Live.

Try it on the demo project. Its tests are in `examples/demo/tests-pump.json`, and those of its PLC in
`examples/demo/tests-plc.json`.

1. Open **Manage**, choose **Tests** and press **Load…**. The three tests of the file are there.
2. Press **Run all**. They run without the page, one after the other, and you can go on working. **Stop test** ends them.
3. Each one says **passed** or **failed**. Pick one to read what it found at each step.

- **New**, **Copy** and **Delete** do what they say. **Run test** runs the one that is open.
- **Click a cell** to pick it and again to change it: what is done, to what, the value, the time, the note. A time reads
  `within 200 ms, for 500 ms`: it has so long to come true, and is to stay so. A value of a check reads `on`, `above 5` or `below 5`.
- **Add for** takes any device, channel, wire or supply by its name and offers the steps that fit it, faults too: cut a wire, weld a
  contactor, take a supply away.
- **Drag a row** to move a step, or use **Move up** and **Move down**.
- **Begins with** is how this test alone begins. **Change…** opens the same form as in Settings. What the test says comes before the Settings.
- **Save…** writes the test that is open, **Save all…** all of them with the Settings, in one file.

A file with names alone can be loaded in any project that has those names. One that was saved here has the ids of this project too, and says so of every
step in another one: take each `id` out of the file to use it there.

Loading a file asks where it has another test by a name you have: **Replace** yours, **Keep both**, or **Leave it** as it is. It says so when no
file has yours. Deleting a test that no file has asks too.

## Settings

**Manage ▸ Settings** is what every trial and every test begins with. A change holds for the next **Run**. While a circuit is tried that began
otherwise it says so, with **Begin again**.

- **The trial:** the supply that comes in, the speed, how long one step is, and what the page shows.
- **At the start:** everything is in its default state, nothing pressed. **Breakers on** is usual; with **Breakers off** every breaker and disconnect is
  off, and you switch them on from the incoming one down. Below that list the devices that begin otherwise: pick one by its name, and what it does.
  A test can say the same for itself under **Begins with**.
- **Sensors that follow a device:** a flow switch that goes on 2 s after its pump runs, and off when it stands. Pick the sensor and the device.
  A sensor that gives a value goes to the value you type.
- **Not part of the simulation:** each device nothing is known of, its symbol, and what is missing. **Go to** shows it on its page, and **Give it a
  kind…** says [what it is](#tell-it-what-your-own-symbols-are).
- **Given kinds:** what you said that devices are, and what the open test says, each with how many devices it is for.
- **The figures it works with:** how long a contactor takes, when a breaker trips. Each has the usual figure beside it, and **Usual again**
  brings it back.

## Results

**Manage ▸ Results** has a line for each run, of one test or of all: when it was, how it went, which revision the drawing had, and whether the
drawing was changed since. Pick one to read its steps and what was found. The last 50 are kept.

**Compare with** an earlier run says what is different: which tests now fail, now pass, fail elsewhere, are new or are gone. Do that after a
change of the drawing.

**Save result…** writes it as a file.

## The supply

Where the project says what comes in, nothing is asked. Type it in Wiring ▸ Potentials, or set the incoming supply in Settings, and it is
known to the drawing too. Otherwise **Run** takes the supply you used last, or 400/230 V 3~ 50 Hz, or for one phase or DC a usual one that suits the
lines, and says so in the line over the page. That supply is only for trying the circuit. Click **Change** in the line to give another. Where none suits,
the line asks.

### Two supplies onto one line

A line can be drawn so that it could be fed in two ways: `24V_B` has a supply typed and comes in by an arrow, and a contact could lead `24V` to it as
well. **Check** has it as a note, with what the line was taken for. If that is not what you mean:

1. Press **Fed by…** in the note. It ends the trial and opens Wiring ▸ Potentials at **Fed by** of that line.
2. Type what feeds it: the power supply (`-G2`), the terminals or the plug it comes in at, or the device whose contact leads to it (`-K5`).
3. Go back to Simulation and press **Run**. The note is gone.

Two supplies that each come through a contact of their own both feed the line, and nothing is asked.

## What is kept, and where

Nothing of the simulation is in the project. Operate and Watch, the rows of the graph, the settings with the supply and the given kinds, your tests and
their results are kept for you on this computer, for each project, and are there next time. To give a test to someone else, save it to a file.

## What it does not do

- The program of a PLC does not run: you switch its outputs, and its inputs read what comes back.
- Currents come from the ratings of the loads. Starting currents, wave forms, volt drop and leakage to earth are left out.
- Times are round figures: a contactor pulls in after 20 ms, a motor takes 1 s to its speed, and an overload trips after the same time
  whatever its curve.
- A drive gives its motor the full voltage at any speed, and has no losses of its own.
