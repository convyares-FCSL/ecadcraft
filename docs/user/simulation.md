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

## The ribbon

| Button | Does |
| --- | --- |
| **Run**, **Pause** | Let the time of the circuit go on, or stand still. You can work the circuit while it is paused |
| **Step** | Pause, and go on for 20 ms: what a contactor takes to pull in |
| **Reset** | Everything as drawn again, at time 0 |
| **Stop** | End the trial |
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
| A small box beside a line | Its volts and amps. `≥` before the amps: something it feeds does not say what it draws, so it is at least this much. Volts alone: the amps are not known |
| A contact drawn over | It has moved: closed, or swung open |
| A yellow lamp, a green coil, a green ring that turns | Lit, in, turning the way the motor goes |
| A dot at a PLC channel | Green: 1. White: 0. A blue ring round it: you forced it |
| A cross in a red ring | The wire is cut there |
| A red box that flashes | It tripped or broke. The line over the page says why, with **Go to** when it is on another page |
| A symbol that is pale | Nothing says what it does in a circuit, so nothing flows through it. Point at it to read what is missing |

A box that would cover a tag, a symbol or another line is left out. Zoom in and it finds room, or point at the line.

## The mouse

- **A click** does the usual thing: it switches a breaker, a switch or an output, and resets what tripped.
- **Press and hold** a push button. It lets go when you do. A short click is long enough to pull a contactor in.
- **Point at** something to read its name, how it stands and what a click does.
- **A right-click** lists all that can be done to it, faults too, then **Add to Operate**, **Add to Watch** and, for what has no voltage,
  **Why is it off?** with what is open on the way to it.

## Operate and Watch

The panel at the right has what you work and what answers. Both follow the page shown until you change them. Add things with a
right-click on the page and take them off with ✕: that list is then yours, on every page, and is there next time. **Follow the page** gives
the page's own list back.

- **Operate:** a switch for what stays as it is put, **Trip** beside it for what can trip, **Press** for a push button, and the positions
  of what turns.
- **Watch:** a box that is lit while a thing is on, or its figure: a motor's speed and amps, an input's 0 or 1.

A click on a name goes to it on the page.

## The supply

Where the project says what comes in, nothing is asked. Type it in Wiring ▸ Potentials, or set the incoming supply in Settings, and it is
known to the drawing too. What you type in the line over the page is only for trying the circuit: it is kept for you on this computer and
never in the project. Click **Fed with…** in the line to give another.

## What it does not do

- The program of a PLC does not run: you switch its outputs, and its inputs read what comes back.
- Currents come from the ratings of the loads. Starting currents, wave forms, volt drop and leakage to earth are left out.
- Times are round figures: a contactor pulls in after 20 ms, a motor takes 1 s to its speed, and an overload trips after the same time
  whatever its curve.
- Speeds and other analogue values are not worked yet, and a test can't be written here. An agent can run one with `simulate`.
