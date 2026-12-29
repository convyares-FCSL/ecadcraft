# Simulation

Try a circuit on its own pages before anyone builds it. Press a button and see the contactor pull in, trip a breaker, cut a wire, take
a supply away, and see what is live and what stops. It finds mistakes in the logic and in the drawing.

It is not an exact picture of the electricity. [What it does not do](#what-it-does-not-do) says where it stops.

Choose **Simulation** in the workspace switcher. It shows the same pages as Draw, with the Browser and the bottom bar as they are. It
has no key, because Ctrl+0 already gives the interface its own size again.

## Try the demo project

1. Open the demo project, choose **Simulation** and open the page **Control**.
2. Press **Run**. Breakers are on and nothing is pressed, as in a panel ready to start.
3. The line over the page says that nothing feeds L1, L2 and L3: the drawing does not say what comes in. Leave `400/230 V 3~ 50 Hz` in the
   field and press **Use**. The live lines take a colour.
4. Press `-S02` on the page. `-K01` pulls in, and stays in when you let go: its own contact holds it.
5. Open **Field**: the motor turns. Open **Motor starter** to see the three phases on their way to it.
6. Go back to **Control** and press `-S01`. The motor runs down.
7. Start it again, press **Cut wire** in the ribbon and click the wire over the coil. Everything stops. Press **Cut wire** again, right-click
   `-K01` and choose **Why is it off?**: it names the wire.
8. Press **Mend all**, then **Stop**.

The same can be written down once and tried again after every change: [A test, step by step](#a-test-step-by-step).

## The ribbon

| Button | Does |
| --- | --- |
| **Run**, **Pause** | Let the time of the circuit go on, or stand still. You can work the circuit while it is paused |
| **Step** | Pause, and go on for 20 ms: what a contactor takes to pull in |
| **Reset** | Everything as drawn again, at time 0 |
| **Stop** | End the trial |
| **Speed** | How fast the circuit goes: ×0.1 to see a contactor pull in, ×10 to get past a long timer. The line over the page says it when it is not ×1 |
| **Cut wire** | While it is lit a click cuts a wire, or mends one that is cut. Esc ends it |
| **Supply lost** | Tick a supply to take it away, and take the tick off to give it back |
| **Mend all** | Wires, devices and supplies are whole again, and what tripped is on |
| **Flow**, **Potentials**, **Volts and amps** | What the page shows |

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
- **A right-click** lists all that can be done to it, faults too, then **Add to Operate**, **Add to Watch** and, for what has no voltage,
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

A click on a name goes to it on the page.

## Values

A sensor gives a value when its Properties say its **Output signal** (4..20 mA). Give it a **Measuring range** too (0..10 bar) and you set bar, not
milliamperes. Wire it to an analogue input, press **Run** and move its slider: the input reads what really comes back through the wires. Cut
one of them and it reads **no value**, or what is left, and the line over the page says what is wrong.

## A test, step by step

**Script**, under Watch, has a test: what to do, what to wait for and what to check, in order. It is the quick way to see that a circuit
still does what it did before a change.

Try it on the demo project. Its test is `examples/demo/test-pump.json`.

1. Choose **Simulation**, open the page **Control**, press **Run** and give the supply as above.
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
- **Load…** and **Save…** read and write the test as a file, under **Result** what came of it.

While a test runs the page can't be worked by hand; **Stop test** ends it where it is. Pause, Step and Speed work as ever. It stops at the
first step that fails.

The test last open is kept for you on this computer, and is there next time. Nothing of it is in the project: save it to a file to give it
to someone else.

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
