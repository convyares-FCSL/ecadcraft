# Simulation

Try a circuit on its own pages before anyone builds it. Press a button and see the contactor pull in, trip a breaker, cut a wire, take
a supply away, and see what is live and what stops. It finds mistakes in the logic and in the drawing.

It is not an exact picture of the electricity. [What it does not do](#what-it-does-not-do) says where it stops.

Choose **Simulation** in the workspace switcher. It shows the same pages as Draw, with the Browser and the bottom bar as they are. It
has no key, because Ctrl+0 already gives the interface its own size again.

**Live** is the page with the circuit working on it. **Manage** has [the settings](#settings), [every test](#the-tests-of-a-project) and
[what came of them](#results).

## Try the demo project

1. Open the demo project, choose **Simulation** and open the page **Control**.
2. Press **Run**. Breakers are on and nothing is pressed, as in a panel ready to start. The live lines take a
   colour. The project says that `400/230 V 3~ 50 Hz` comes in, so nothing is asked.
3. Press `-S02` on the page. `-K01` pulls in, and stays in when you let go: its own contact holds it.
4. Open **Field**: the motor turns. Open **Motor starter** to see the three phases on their way to it.
5. Go back to **Control** and press `-S01`. The motor runs down.
6. Start it again, press **Cut wire** in the ribbon and click the wire over the coil. Everything stops. Press **Cut wire** again, right-click
   `-K01` and choose **Why is it off?**: it names the wire.
7. Press **Mend all**, then **Stop**.

### Its PLC

The demo has a PLC with a card each of digital outputs (DQ), digital inputs (DI), analogue inputs (AI) and analogue outputs (AQ). Its program
does not run: you are the program.

1. Press **Run** and open **Control**. Click the selector `-S11`: it goes from Hand to Auto.
2. Open **PLC digital** and click channel 0 of the outputs, `Q0.0` "Pump on". The relay `-K11` pulls in and its contact starts the pump. Input
   `I0.0` "Pump runs" goes to 1, and so did `I0.2` "Auto selected" when you turned the selector.
3. Open **Field**: the motor turns. The page changed and the circuit went on. Click the sensor `-B01`, go back to **PLC digital**, and `I0.3`
   "Sump level high" is 1.
4. Click `Q0.0` again: the pump stops. In Auto nothing holds it but the PLC, and the start button does nothing.
5. Open **PLC analogue** and move the slider of the transmitter `-B11` in **Operate**. At 5 bar input `IW2` "Pressure" reads 12 mA. Cut the wire
   under the transmitter: it reads 0 mA, which no pressure gives.
6. Press **Mend all** and move the slider of `QW2` "Speed setpoint". `IW4` "Setpoint read back" follows it.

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
| **Reset** | Everything as drawn again, at time 0 |
| **Stop** | End the trial |
| **Speed** | How fast the circuit goes: ×0.1 to see a contactor pull in, ×10 to get past a long timer. The line over the page says it when it is not ×1 |
| **Cut wire** | While it is lit a click cuts a wire, or mends one that is cut. Esc ends it |
| **Supply lost** | Tick a supply to take it away, and take the tick off to give it back |
| **Mend all** | Wires, devices and supplies are whole again, and what tripped is on |
| **Flow**, **Potentials**, **Volts and amps** | What the page shows |
| **Graph** | What things did over time, at the foot of the page: [The graph](#the-graph) |

While a circuit is tried the drawing can't be changed, by you or by an agent. Leaving the workspace ends the trial. Nothing of it is ever
kept in the project.

## What the page shows

| Mark | Means |
| --- | --- |
| A thick coloured line | It has a voltage. The colour is its potential's: the colour of its wires where they have one, else one of a fixed set. With **Potentials** off all live lines have one colour |
| Arrow heads on a line | Current, going that way. On the way back to the supply they are grey, on the thin line |
| A small box beside a line | Its volts and amps. `≥` before the amps: something it feeds does not say what it draws, so it is at least this much. Volts alone: nothing flows, or the amps are not known |
| A contact drawn over | It has moved: closed, or swung open |
| A yellow lamp, a green coil, a green ring that turns | Lit, in, turning the way the motor goes |
| A dot at a PLC channel | Green: 1. White: 0. A blue ring round it: you forced it |
| A small box beside a sensor or a PLC channel | The value it gives or reads, with its unit. **no value**: it has no supply, or its loop is open. A blue ring: you forced it |
| A cross in a red ring | The wire is cut there. Where its number is in the way the cross stands beside the wire, with a stroke through it |
| A red box that flashes | It tripped or broke. The line over the page says why, with **Go to** when it is on another page |
| A symbol that is pale | Nothing says what it does in a circuit, so nothing flows through it. Point at it to read what is missing |

A box that would cover a tag, a symbol or another line is left out. Zoom in and it finds room, or point at the line.

## The mouse

- **A click** does the usual thing: it switches a breaker, a switch or an output, and resets what tripped.
- **Press and hold** a push button. It lets go when you do. A short click is long enough to pull a contactor in.
- **Point at** something to read its name, how it stands and what a click does.
- **A right-click** lists all that can be done to it, faults too, then **Add to Operate**, **Add to Watch**, **Add to graph** and, for what has no voltage,
  **Why is it off?** with what is open on the way to it. An input of a PLC is forced only from this list.
- **Set to…** in that list, or **Force to…** for an analogue input, takes a value: type it and press Enter.

## Operate and Watch

The panel at the right has what you work and what answers. Both follow the page shown until you change them. Add things with a
right-click on the page and take them off with ✕: that list is then yours, on every page, and is there next time. **Follow the page** gives
the page's own list back.

- **Operate:** a switch for what stays as it is put, **Trip** beside it for what can trip, **Press** for a push button, and the positions
  of what turns. A sensor that gives a value and an analogue output have a slider from one end of their range to the other, and a field to
  type the value in. One outside the range is refused, and the field says what it takes.
- **Watch:** a box that is lit while a thing is on, or its figure: a motor's speed and amps, an input's 0 or 1, an analogue
  input's value. A blue ring: you forced it.

A click on a name goes to it on the page. A right-click on it opens the same list as on the page.

## Values

A sensor gives a value when its Properties say its **Output signal** (4..20 mA). Give it a **Measuring range** too (0..10 bar) and you set bar, not
milliamperes. Wire it to an analogue input, press **Run** and move its slider: the input reads what really comes back through the wires. Cut
one of them and it reads **no value**, or what is left, and the line over the page says what is wrong.

## The graph

The graph says what came first and how long it took: did the contactor pull in before the lamp went out, and how long does the pump run
on?

1. In the demo project press **Run** and open **Control**. Right-click `-S02` and choose **Add to graph**. The graph opens at the foot of the
   page.
2. Right-click `-K01` and choose **Add to graph: on or off**, then `-M01` on **Field** with **Add to graph: speed**.
3. Press `-S02`, wait, and press `-S01`.
4. Click the graph where `-S02` goes up, then where `-K01` goes up. The line over the rows says the time between the two, and each row has
   its value at both.

- **On and off** are drawn as steps, a figure as a line between its least and its most, which stand under its name. Where nothing is known
  there is a gap. A row begins when you add it.
- **Drag** the lines to go back in time, turn the **wheel** over them to see a shorter or a longer time, and **double-click** to be back at
  now.
- **A click** sets the first cursor, the next the second, a third begins again. Near a change it stands on the change.
- Drag a name to move its row, and take it off with ✕. Drag the upper edge to make the graph higher.
- **Save as CSV…** writes every change of every row, **Save as picture…** what you see.

The rows are kept for you and are there next time. What they did is gone when the trial ends, and begins again with **Reset**.

## A test, step by step

**Script**, under Watch, has a test: what to do, what to wait for and what to check, in order. It is the quick way to see that a circuit
still does what it did before a change.

Try it on the demo project. Its test is `examples/demo/test-pump.json`.

1. Choose **Simulation**, open the page **Control**, and press **Run**.
2. In **Script** press **Load…** and choose the file. Its steps start the pump, see that it holds, stop it, and trip its overload relay.
3. Press **Run test**. The circuit begins as drawn and the test works it on the page. The step at work is lit, and each one done has its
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
- **Load…** and **Save…** read and write the test as a file; under **Result**, **Save result…** writes what came of it.

While a test runs the page can't be worked by hand; **Stop test** ends it where it is. Pause, Step and Speed work as ever. It stops at the
first step that fails.

Your tests are kept for you on this computer, and are there next time. **Load…** puts the test of a file beside those you have. Nothing of
them is in the project: save them to a file to give them to someone else.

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
- **Save…** writes the test, **Save all…** all of them with the Settings in one file.

Loading a file asks where it has another test by a name you have: **Replace** yours, **Keep both**, or **Leave it** as it is. It says so when no
file has yours. Deleting a test that no file has asks too.

## Settings

**Manage ▸ Settings** is what every trial and every test begins with. A change holds for the next **Run**. While a circuit is tried that began
otherwise it says so, with **Begin again**.

- **The trial:** the supply that comes in, the speed, how long one step is, and what the page shows.
- **At the start:** breakers are on and nothing is pressed, but for what you list here. Pick a device by its name, and what it does.
- **Sensors that follow a device:** a flow switch that goes on 2 s after its pump runs, and off when it stands. Pick the sensor and the device.
  A sensor that gives a value goes to the value you type.
- **Not part of the simulation:** each device nothing is known of, its symbol, and what is missing. **Go to** shows it on its page.
- **The figures it works with:** how long a contactor takes, when a breaker trips. Each has the usual figure beside it, and **Usual again**
  brings it back.

## Results

**Manage ▸ Results** has a line for each run, of one test or of all: when it was, how it went, which revision the drawing had, and whether the
drawing was changed since. Pick one to read its steps and what was found. The last 50 are kept.

**Compare with** an earlier run says what is different: which tests now fail, now pass, fail elsewhere, are new or are gone. Do that after a
change of the drawing.

**Save result…** writes it as a file. Results are kept on this computer, not in the project.

## The supply

Where the project says what comes in, nothing is asked. Type it in Wiring ▸ Potentials, or set the incoming supply in Settings, and it is
known to the drawing too. What you type in the line over the page is only for trying the circuit: it is kept for you on this computer and
never in the project. Click **Fed with…** in the line to give another.

## What it does not do

- The program of a PLC does not run: you switch its outputs, and its inputs read what comes back.
- Currents come from the ratings of the loads. Starting currents, wave forms, volt drop and leakage to earth are left out.
- Times are round figures: a contactor pulls in after 20 ms, a motor takes 1 s to its speed, and an overload trips after the same time
  whatever its curve.
- A drive and the speed it is told are not worked yet: an analogue output only gives its value.
