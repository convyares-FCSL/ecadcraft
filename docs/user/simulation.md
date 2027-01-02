# Simulation

Try a circuit on its own pages before anyone builds it. Press a button and see the contactor pull in, trip a breaker, cut a wire, take
a supply away, and see what is live and what stops. It finds mistakes in the logic and in the drawing.

It is not an exact picture of the electricity. [What it does not do](#what-it-does-not-do) says where it stops.

Choose **Simulation** in the workspace switcher (Ctrl+8). It shows the same pages as Draw, with the Page browser and the bottom bar as they are.

**Live** is the page with the circuit working on it. **Manage** has [every test](#the-tests-of-a-project), [what came of them](#results),
[the names of your PLC](#names-and-switches) and [the settings](#settings).

The drawing can also play the machine for a real PLC program: [Your own PLC program](#your-own-plc-program).

Is part of your own drawing pale and dead? Then a symbol of your own does not say what it does:
[Tell it what your own symbols are](#tell-it-what-your-own-symbols-are).

## Try the demo project

1. Open the demo project, choose **Simulation** and open the page **Power distribution**.
2. Press **Run**. The live lines take a colour, with arrow heads where current flows and their volts and amps beside them. The project says that
   `400/230 V 3~ 50 Hz` comes in. A drawing that does not say it is fed with that too, and a row over the page says so, with **Change** for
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

The demo has a PLC with a card each of digital outputs (DQ), digital inputs (DI), analogue inputs (AI) and analogue outputs (AQ). No program
runs here: you are the program. With a TwinCAT of your own [its program can be](#your-own-plc-program).

1. Press **Run** and open **Control**. Click the selector `-S11`: it goes from Hand to Auto.
2. Open **PLC digital** and click channel 0 of the outputs, `Q0.0` "Pump on". The relay `-K11` pulls in and its contact starts the pump. Input
   `I0.0` "Pump runs" goes to 1, and so did `I0.2` "Auto selected" when you turned the selector.
3. Open **Field**: the motor turns. The page changed and the circuit went on. Click the sensor `-B01`, go back to **PLC digital**, and `I0.3`
   "Sump level high" is 1.
4. Click `Q0.0` again: the pump stops. In Auto nothing holds it but the PLC, and the start button starts nothing by itself: it tells the PLC.
   Hold `-S02` on **Control** and `I0.4` "Start pressed" is 1, hold `-S01` and `I0.5` "Stop not pressed" goes to 0. What comes of that in Auto is for the
   program to say.
5. Open **PLC analogue** and drag the slider beside the transmitter `-B11`: at 5 bar input `IW2` "Pressure" reads 12 mA. Cut the wire under the
   transmitter: it reads 0 mA, which no pressure gives.
6. Press **Mend all** and drag the slider at the terminal of `QW2` "Speed setpoint". `IW4` "Setpoint read back" follows it.

**A mistake to find.** Turn `-S11` back to Hand, switch the motor breaker `-Q11` off on **Motor starter** and press `-S02` on **Control**. The
lamp `-H01` "Pump running" lights, though the pump stands: it is lit by a contact of the contactor, which pulls in all the same. That is a mistake
of the drawing, left in on purpose. `I0.0` is as wrong as the lamp, but `I0.1` "Motor breaker on" goes to 0, so a PLC can see it and light
the lamp "Fault" with `Q0.1`.

The selector has two positions, with no Off between them. Turned from Auto to Hand while the pump runs, the pump runs on, because the contactor
holds itself. `-S01` stops it either way, but in Auto only while it is pressed, unless the program takes `Q0.0` back when `I0.5` goes to 0.

The same can be written down once and tried again after every change: [A test, step by step](#a-test-step-by-step).

## The ribbon

| Button | Does |
| --- | --- |
| **Run**, **Pause** | Let the time of the circuit go on, or stand still. You can work the circuit while it is paused |
| **Step** | Pause, and go on for 20 ms: what a contactor takes to pull in. Another time can be set in Manage |
| **Reset** | Everything in its default state again, at time 0 |
| **Stop** | End the trial. The lines of the graph stay to be read |
| **All on**, **All off** | Every breaker and disconnect of the project, on from the incoming one down, or off |
| **Speed** | How fast the circuit goes: ×0.1 to see a contactor pull in, ×10 to get past a long timer. It stands beside the time of the circuit when it is not ×1, and so does how fast it really goes when [the computer can't keep up](#when-the-computer-cant-keep-up) |
| **Cut wire** | While it is lit a click cuts a wire, or mends one that is cut. Esc ends it |
| **Supply lost** | Tick a supply to take it away, and take the tick off to give it back |
| **Mend all** | Wires, devices and supplies are whole again, and what tripped is on |
| **Release all** | Lets go of every PLC input that you forced: each reads its signal again |
| **Flow**, **Potentials**, **Volts and amps** | What the page shows |
| **Graph** | What things did over time, at the foot of the page: [The graph](#the-graph) |
| **Setup** | Where your own PLC program runs, and your yes to write to it: [Connect](#connect) |
| **Connect**, **Disconnect** | Reach that PLC and match its names, or let it go. No value goes over. While no PLC is set it leads to **Setup** |
| **PLC live** | The drawing and the program drive each other, until you press it again: [Go live](#go-live). With no trial it begins one. Grey until connected |
| **Match PLC speed** | While live: the circuit goes as fast as the PLC really does, and **Speed** shows how fast that is. Press it again for the speed you set |

While a circuit is tried the drawing can't be changed, by you or by an agent. Only [the PLC variables](#names-and-switches) of its channels can, while **PLC live** is off. Leaving the workspace ends the trial.

### Over the page

Two tiles stand over the page. Each has its state in a word or two, two lines about it, and a figure at its right end.

| Tile | States | Figure |
| --- | --- | --- |
| **Circuit** | **Not running**, **Running**, **Paused**, **Testing** with the step it is at, **Tripped** and **Broken** with the device, **Short circuit** where no breaker was in the way, **Can't keep up** | The time of the circuit: `42.1 s`, `1:07:32` |
| **PLC**, once [one is set up](#your-own-plc-program) | **Not connected**, **Connecting**, **Connected** with its names and how many channels are matched, **LIVE** with its channels, **Paused**, **Stopped**, **Lost** with since when | How long a round takes, or the part of real time when the PLC runs slowly |

Green is well. Yellow works, but not all of it. Red stopped.

What waits for you stands under the tiles, a row each, only as long as it does: what is wrong, where, and what to do. The gravest is first. More than three are
counted, as **and 2 more**: click that for the card **Check**. The cross puts a row away until the next Run, or until the same happens again. Point at words that
are cut to read them whole.

### When the computer can't keep up

In a very large project, or at a high speed, more can move at once than your computer works out in time. The time of the circuit goes slower then, and its tile
says **Can't keep up** and how fast it really goes: **×0.4 of ×1**. It goes away by itself a second or two after the circuit
is back at its speed. What the circuit does stays right, by its own time. Pick a lower **Speed** to watch it evenly.

On a slow computer pick a longer **Calculation step** in **Settings ▸ Drawing**: 5 ms (the default), 10, 20 or 50 ms. It is lighter, and shows less
of what happens between: relays that race or chatter, short pulses. Each thing still happens, up to one step late. It is for this computer and not for
the project, counts at once, and stands beside the time of the circuit: **steps of 20 ms**. Tests always run in steps of 5 ms, so they say the same on
every computer. It is neither **Speed** nor **Step**, which lets a single moment pass.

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
| A slider at the terminal of an analogue output, or beside a sensor with a value | Drag it to set the value: [Values](#values). Red with `!`: it is under or over its range. An output that [your own PLC](#your-own-plc-program) works has only its value |
| A small box beside a sensor or a PLC channel | The value it gives or reads, with its unit. **no value**: it has no supply, or its loop is open. A blue ring: you forced it |
| A cross in a red ring | The wire is cut there. Where its number is in the way the cross stands beside the wire, with a stroke through it |
| A red box that flashes | It tripped or broke. A row over the page says why, with **Go to** when it is on another page |
| A symbol that is pale | Nothing says what it does in a circuit, so nothing flows through it. Point at it to read what is missing, or [give it a kind](#tell-it-what-your-own-symbols-are) |

A box that would cover a tag, a symbol or another line is left out. Zoom in and it finds room, or point at the line.

## The mouse

- **A click** does the usual thing: it switches a breaker, a switch or an output, and resets what tripped.
- **Press and hold** a push button. It lets go when you do. A short click is long enough to pull a contactor in.
- **Point at** something to read its name, how it stands and what a click does.
- **A right-click** opens a list. First **Operate**, **Watch** and **Graph**, with a tick while the thing is there: click to put it on or take it
  off. Then all that can be done to it, faults too, and for what has no voltage **Why is it off?** with what is open on the way to it,
  or with the [test pulse](#test-pulses) that is the wrong one. An
  input of a PLC is forced only from this list. A wire has **Watch**, **Graph** and **Cut**.
- **Several at once:** drag a frame round them, beginning where nothing is worked by a click. The same list opens for all in it. **Watch** takes the
  wires too that lie wholly in the frame.
- **A push button with a lamp in it** is two things: `-S1` is pressed and `-S1:X1/X2` lights. A click on either presses it; for the list point at the
  one you mean.
- **When every breaker is off** a row over the page says so. Click one, or press **All on**. **Why is it off?** names the first breaker that is off on the way,
  on another page too.
- **Before Run** the right-click and the frame put things on Operate, Watch and the graph too. A click works nothing then.
- **Set to…** in that list, or **Force to…** for an analogue input, takes a value: type it and press Enter.

## Tell it what your own symbols are

A built-in symbol says what it does: a coil, a breaker, a lamp. A symbol of your own does not, and neither does a built-in one that you
changed. It is pale, nothing flows through it, and all that is behind it is dead. When a trial begins a row over the page says so: "-K3:
nothing says what it does", and "Behind it is dead: -K1, -K2".

Say what it is, once for each symbol. For a safety relay:

1. Press **Run**. It can be done before Run too.
2. Right-click the pale relay and choose **Give it a kind…**, the first line of the list. The same button is in the row over the page, under **Why
   is it off?** of a device behind it, and in **Manage ▸ Settings ▸ Not part of the simulation**.
3. **What is it?** has what the device can be, the likeliest first. Leave it on **Safety relay**.
4. The fields are filled in from the marks of its points: A1 and A2 where it is fed, S11-S12 and S21-S22 its channels, 13-14 a contact that is
   open by default. Of a reset with one marked point, S34, the other is where the wires of its button lead. When they
   lead to none, a voltage at S34 resets it. What is filled in like that has a
   small ring until you change it. Check it against the data sheet.
5. Fill in what is missing. It is said at its field, in red, and **Use** waits for it.
6. Under **Try it** press **Alternative**: the contacts that are joined then are green on the symbol. In **Default** the others are.
7. Choose whether it is for **every device with this symbol** or only for this one, and press **Use**. The trial begins again. Under the choice
   stands where it is kept: for every device it is stored with the symbol, in the project, so that anyone who opens it can try the circuit.
   It is one step, and Undo takes it back. For one device alone it is kept on this computer.
8. Do the same with the emergency stop: **Switch or emergency stop**, which stays when it is pressed, with its contacts closed by default.
9. Press the reset button. The relay is in, and the contactors behind it follow.

- **A figure you leave out** is the one typed on the device. Where there is none it works at any voltage, and its amps are left out.
- **A selector:** type how many positions it has, and tick for each contact the positions it is closed in. They are counted from 0. For one that
  goes back by itself see [A selector with a spring](#a-selector-with-a-spring).
- **To change it,** right-click the device and choose **Change its kind…**. One that is for a single device is also in **Manage ▸ Settings ▸
  Given kinds**: **Change…** opens it, and **Take off** has the device be again what its symbol says.
- **A test can bring kinds of its own.** The form says so, with **Take it over** to have them for every trial.
- What you give one device comes before what you give its symbol.
- **A part and a device** can say a kind and figures too, as the time of one timer. The device comes first, then its part, then its symbol.
  An agent stores these; there is no field for them yet. Where a part and a symbol say different kinds, [Checks](checks/devices.md) has a row.

A card of a PLC is known from its slot, and needs none of this.

### A button with a lamp in it

One device can be more than one thing: a push button with a lamp, a breaker with a shunt release, a contactor with a timer block.

1. Right-click it and choose **Give it a kind…**. With contacts 13-14 and a lamp at X1 and X2 there are two tabs already, **Push button** and **Lamp**.
2. Where the marks do not say it, press **+ Function** and pick what else it is. A release is offered where there is a breaker to trip.
3. Each tab has its own points and contacts. Look at each, then press **Use**. The cross beside the tabs takes the one that is open off.

A push button with a lamp that is drawn with two built-in symbols needs no kind.

### A selector with a spring

An I-0-II selector goes back to its middle when it is let go, from one side or from both.

1. Right-click it and choose **Give it a kind…**, or **Change its kind…** of one that is known, and leave it on **Selector with positions**. A
   built-in one has its positions and contacts already; of a symbol of your own fill them in: `3`, one contact closed in 0 and one in 2.
2. At **Goes back by itself** pick **From the positions below**, then **From 0** to 1 and **From 2** to 1. It goes back only to a position it stays
   in.
3. Under **Try it** press **2**: the contact of that side is joined, and the line below says where it goes back to. Press **Use**.
4. The selector stands in 1. Click it and keep the button down: it is held in 2. Let go, and it goes back.
5. To have both hands free, right-click it and choose **Turn to position 2 and hold**. It stays there until you choose **Let go**.

- **Every position stays** is for one device whose symbol has a spring and which has none itself. **As the symbol** leaves it to the symbol.
- **The circuit begins** in the position the symbol rests in, and where it does not say, in the lowest that stays.
- **The positions have the drawing's names** wherever you read them. Write them in the description of the selector, one for each from position 0 on, with
  a stroke between: `Down / Stop / Up`. Where that says none, they are those of the symbol. Operate, Watch, the tip, the right-click list, the mark on
  the page (`at Up`) and the steps and results of a test have them. Without them they are numbers from 0.
- **In a step of a test** type the name or the number. The test keeps the number, so a name that you change later breaks no test.
- **In a test** it is turned and then let go: **Add step** has both.
- The symbol on the page doesn't show the spring.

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

### A timer

The timers of the Symbol library say what they are: **Timer coil, on-delay**, **Timer coil, off-delay** and **Timer coil, pulse**. Only the time is missing, and until you give it
it is 1 s.

1. Place the coil and its contacts, all with one tag, and wire them.
2. Select the coil and type the time at **Timer time** in Device properties, under **Rating**: `5 s`, `500 ms`, `2 min`. **Change its kind…** on a right-click in Simulation has it too.
3. Press **Run** and switch the coil on.

| The coil | Its delayed contacts | Its plain NO and NC |
| --- | --- | --- |
| **On-delay** | Move when it has been on for its time. They go back at once when it goes off | Move with the coil, both ways |
| **Off-delay** | Move at once. They go back when it has been off for its time | Move with the coil, both ways |

- **The coil says what the timer does,** and the contacts follow it. Draw the contacts of the same kind as the coil: an off-delay contact on an
  on-delay coil is tried as an on-delay one, and Checks lists it
  ([Delayed contact that does not fit its timer](checks/devices.md#delayed-contact-that-does-not-fit-its-timer)).
- **Change it** at **Timer function**, above the time. The delayed contacts of that timer and its coil are drawn anew with it, in one step to undo.
- **A pulse, or flashing:** it has plain NO, NC and change-over contacts only, and they follow the pulse or the flash, not the coil. Draw **Timer coil, pulse**, or choose
  **pulse** or **flashing** at **Timer function**, and type its time. A pulse begins with the coil and ends when the time is over, or before that when the coil goes off.
- **A delayed contact on a plain coil** never moves, and **Check** says so: nothing says yet that it is a timer.

### A latching relay

Its contacts stay where the last pulse put them, also with no supply. There are three kinds, and all have plain NO, NC and change-over contacts.

| The relay | Draw | In the simulation |
| --- | --- | --- |
| **Two coils,** set and reset | **Latching relay coil, set** (S, A1 and A2) and **Latching relay coil, reset** (R, B1 and B2), both with the tag of the relay | Works as drawn: a pulse at set moves the contacts, one at reset lets them go |
| **Toggle** (impulse relay): one coil, and each pulse changes it over | The plain **Contactor / relay coil** | Right-click it, **Change its kind…**, and choose **Pulse relay**: nothing on the drawing says it |
| **One coil, reversed polarity:** a pulse one way sets it, the other way round resets it | **Latching relay coil** (the small arrow, A1 and A2), also for one that is latched mechanically | Not tried: it is grey, lets nothing through, and Check says so |

- **With one of the two coils drawn** the relay is grey and lets nothing through. Check says that the other one is missing.
- **With both on at once** reset wins, and Check has a warning for as long as it lasts. Don't count on it: what a real relay does then is in its data sheet.
- **One common point for both coils:** draw the two points and wire both to the common. Or draw them as the one point they are: press **Edit** on the reset
  coil in Library, label its lower point A2, and place that one on the relay. [A label the device has is the same point](devices.md#additional-main-symbols).

`examples/two-pumps` has a circuit to try: its second pump starts 5 s after the first.

## Operate and Watch

You work the page you see by clicking on it. The cards **Operate** and **Watch** at the right are for what is on other pages: switch something on
page 2 while you look at page 3. They hold only what you put there with a right-click, in your order, on every page and in every run. Run adds
nothing to them.

- **Operate:** a switch for what stays as it is put, **Trip** beside it for what can trip, **Press** for a push button, and the positions
  of what turns. A position with a small arrow goes back by itself: it holds as long as you keep the
  button down on it. A sensor that gives a value and an analogue output have a slider from one end of their range to the other, and a field to
  type the value in. One outside the range is refused, and the field says what it takes.
- **Watch:** a box that is lit while a thing is on, or its figure: a motor's speed and amps, a wire's volts, an input's 0 or 1, an analogue
  input's value. A blue ring: you forced it.

A row says its page (`p3`) where that is not the one shown. A click on its name goes there, a right-click opens the same list as on the page.
Drag a name to move its row, and take it off with ✕. **Add what is on this page** and **Clear** are in the card's "…" menu.

The four cards, **Operate**, **Watch**, **Script** and **Check**, fold, are pinned and moved, and are turned off and on under **View ▸ Panels**, as
[the other panels](panels.md) are. **Agent** stands under them.

## Check

**Check** has all that is wrong in the circuit now, on every page, the newest first: a short circuit, a breaker that tripped, too much
current on its way to a trip, a wrong voltage, a coil that chatters, a broken loop, and what you did yourself, marked **yours**. A device
that nothing is known of and a line that nothing feeds are there too. So are, in one row, the breakers and fuses with no rated current: they never trip by
themselves until you type it in their Properties.

1. A row says how bad it is (error, warning or note), the device and its page, since when, and what is wrong with its figures.
2. Click it to go there.
3. Press the button at its end, where there is one: **Reset**, **Mend**, **Why is it off?**, **Give it a kind…**, **Use a supply…** or **Fed by…**.

What is over stays, paler, with from when to when, so that you can still read of a short that tripped its breaker at once. **Clear** in the card's "…"
menu takes it away, and so does the next Run. The gravest have [a row over the page](#over-the-page) too; a click on its words opens Check.

These are not the checks of the drawing, which are in Draw.

## Test pulses

A trial follows the [test pulses](wires.md#test-pulses) you gave to points and PLC channels, to find channels that are crossed or fed wrongly. A pulse is a
name that travels with the 24 V over wires, terminals and closed contacts. Its timing is no part of it.

1. Say which points give a pulse and which expect one: `gives T1` at S11 and `expects T1` at S12 of the relay, `T2` at S21 and S22.
2. Press **Run**, and press the reset. The relay is in.
3. Cross two wires in the drawing, S12 with S22, and press **Run** again. The relay stays off and is in fault. **Check** says "channel 1 expects T1 and gets
   T2" and "channel 2 expects T2 and gets T1", and so does **Why is it off?** of the relay.

- **An input that expects a pulse** is on only while just that pulse, from that device, comes to it. Another pulse, a supply with none, or two pulses at once
  leave it off, and the device says which. With nothing there it is an open channel like any other.
- **A safety relay** goes off at once when a wrong pulse comes or its two channels touch, and stays **in fault** when that is gone. Press its reset, with both
  channels right again: that clears the fault and starts it. Or switch its supply off and on. A relay that resets itself, or whose reset is bridged, needs its supply switched. Real relays differ
  here, so look in the manual of yours.
- **A safety input of a PLC** reads 0, and is right again as soon as its own pulse is back. Its slot does not go into fault.
- **What gives a pulse** has its voltage: a supply out of a slot that of its supply group, and a point of a safety relay 24 V DC while the relay has its supply. An output of a slot gives its pulse while it is on.
- **A safety potential** that names a pulse gives it when its supply is typed. That is for an output that is not on the drawing.
- When an input expects a pulse and nothing on the drawing gives it, **Check** says that too.
- Where you said nothing of pulses, inputs go by their voltage and a relay by whether its channels are closed.

A test finds it with a check that the relay is on: the step that fails says "off, and in fault; channel 2 expects T2 and gets T1".

## Values

A sensor gives a value when its Properties say its **Output signal** (4..20 mA). Give it a **Measuring range** too (0..10 bar) and you set bar, not
milliamperes. Wire it to an analogue input, press **Run** and drag its slider: the input reads what really comes back through the wires. Cut
one of them and it reads **no value**, or what is left, and a row over the page says what is wrong.

**The slider on the page** is on the terminal of an analogue output and beside the symbol of a sensor. It goes from one end of the range to the other; point at it to
see the two ends. The value stands over it or under it.

1. Drag the knob, or click where it is to go. The value goes in round steps, and the input at the other end follows.
2. Press an arrow key to move it one step more: 0.1 mA of 4 to 20 mA.
3. For an exact value right-click it and type one under **Set to…**, or use its row in **Operate**.

Dragging moves nothing else, on the page or in the circuit. Zoomed far out there is no slider but a dot: zoom in. While a test runs the slider only shows the value. A
sensor that [follows a device](#settings) goes where you drag it until its device goes on or off.

**Under and over its range.** Right-click an analogue output or a sensor with a signal, and among the faults choose **Under range** or **Over range**: of 4 to 20 mA it gives 3.5 mA or 22 mA. The
input at the other end reads that, is red, and Check says that it is under or over its range. Drag the slider to end the fault, or press **Mend all** and it gives what it did before. A signal that begins at 0 has
nothing under it, as 0 is a real value. A thermometer is shorted under its range and broken over it.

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
- **Time shown**, in the line over the rows, says how much time you see. Click it and pick from `1 s` to `5 min`, or **All**: from the start of the
  trial to now, growing with it. For a time of your own type it there and press Enter: `2.5 s`, `90 s`, `3 min` or `1:30`, up to 24 hours. It is
  kept on this computer for the project.
- The **wheel** over the lines makes the time shorter or longer too, and **Time shown** says what it made. While the circuit runs the graph stays at now.
  When you moved it back, or the circuit is paused or stopped, what is under the pointer stays there.
- **Drag** the lines to go back in time. **All** becomes the time it showed then, and does not grow any more. The graph then stands still and says how far back it is, as `20 s back`. **Now**, beside that, or a
  **double-click** on the lines goes to now again.
- From a minute on times read as a clock does: `1:30`, and `1:02:30` with an hour in it.
- **A click** sets the first cursor, the next the second, a third begins again. Near a change it stands on the change.
- Drag a name to move its row, and take it off with ✕. Drag the upper edge to make the graph higher.
- **Save as CSV…** writes every change of every row, in the order they stand. **Save as picture…** writes what you see.

After **Stop** the lines stay, to be read, measured and saved, and the graph says that the circuit is not running. **Run** and **Reset** begin them anew.

## A test, step by step

The card **Script** has a test: what to do, and what to expect of it. It is the quick way to see that a circuit still does what it did before a change.
What is done stands as a bar, and what is expected of it hangs under that. Checks before the first bar stand under **At the start**.

Build one on the demo project:

1. Choose **Simulation**, open the page **Control**, and press **Run**.
2. Right-click `-S02` and click **Add to script…**. A box opens beside the list with every step that fits a push button. Click **press**: the step
   is in the card.
3. Right-click `-K01`, click **Add to script…** and **= ON**. It reads `-K01 = ON within 200 ms` and hangs under the bar.
4. Press **Run test**. The circuit begins in its default state and the test works it on the page. The step at work is lit, and each one done has its tick.
5. At the end the card says **Passed**, and the tile over the page **Test passed**. The circuit stands as the test left it, so you can look round or go on by hand.
6. Click `200 ms` in the check, type `10` and press **Run test** again: it fails there, says what it found, and leads to `-K01` and to **Why is it off?**.
   A contactor takes 20 ms to pull in.

A whole test for the demo is in `examples/demo/test-pump.json`: press **Load…** and choose it.

### Add, change, move, take off

- **Add step** opens every block there is, in four groups: **Do**, **Expect**, **Wait** and **Faults**. Type to find one: "open" finds off too. The new step
  lands after the one you picked, else at the end, and waits for its device.
- **Its device:** type a part of its tag and pick it from the list, or click it on the page, also on another page. The page has a frame while a step waits, and a click
  there works nothing. A device the step does not fit is grey in the list and says why. **Esc**, or a click beside a device, ends it; the step stays, and the test
  does not run until it has one.
- **All blocks…** at the foot of the box of a right-click has the blocks too that do not fit that device, grey, with the reason.
- **Change** a device, a state, a value or a time by a click on it. A time reads `200 ms` or `2 s`; right-click a check to give it a time to come true, or a time it has
  to stay so, or to take one away.
- **Move** a step by the dots at its left. The blue line is where it lands. A bar takes its checks along, a check goes alone. **Shift** picks from one step to another,
  **Ctrl** one more. Without the mouse, **Alt** with an arrow key moves what is picked.
- **Take off** with ✕, or with **Remove step** what is picked. **Put them back** brings back what you took off last.

**A result counts until something is changed.** When the drawing, the test or the Settings were changed since it ran, the card says so and the ticks are gone: it counts as not run.
Run it again, or put the change to the test back and the result counts again.

The card has up to 15 steps. With 15 you go on in Manage, where [a test](#the-tests-of-a-project) can be as long as you like. A longer test is only followed in the card, with the
step at work in sight, and **Open in Manage** leads to it.

### While it runs

**Pause** holds the test and **Go on** lets it run, as in the ribbon. **Stop test** ends it where it is; **Stop** in the ribbon ends the whole simulation. The page can't be worked by hand
meanwhile, and no step can be changed. The test stops at the first step that fails.

### Its devices, its text and its file

**A test follows its devices.** When it is loaded or typed, each device, wire, channel and supply in it is looked up once by its name, and from then on
it is held by what the project knows it by. Call `-K01` something else and the test says the new name and still runs. Delete it and the step
says **not in the drawing**: the test does not run until you take that step off or press **Pick another device**. It never takes another device that has the old
name.

- **JSON** has the test as text. Change it and press **Use this text**. What is wrong is said with the number of its step, and until it is
  right the test stays as it was. What the project knows a device by stands there as `id`: change the name, and the device with that name is meant. A test can say what comes in, and the
  page is then fed with that. [Commands and scripts](scripts.md#simulation) has how that is written, and how an agent runs the text.
- **Result:** when each step was done, what was found where one failed, and what else went wrong meanwhile.
- **Load…** puts the test of a file beside those you have. A file from another project knows none of the devices here: it asks once whether to **Find by tag**.
- **Save…** writes the test as a file, with what it needs of the Settings, so that it does the same for someone else. Under **Result**, **Save result…** writes what came of it.

## The tests of a project

**Manage ▸ Tests** has every test at the left, with how many steps it has and how its last run went. The one you pick is open in the middle: the same test, with the
same steps, as under **Script** on Live, but with room for the time, a note and the last run of each step, and for as many steps as you like. At the right stand
all the blocks to add a step from.

Try it on the demo project. Its tests are in `examples/demo/tests-pump.json`, and those of its PLC in
`examples/demo/tests-plc.json`.

1. Open **Manage**, choose **Tests** and press **Load…**. The three tests of the file are there.
2. Press **Run all**. They run without the page, one after the other, and you can go on working. **Stop test** ends them.
3. Each one says **passed** or **failed**. Pick one to read what it found at each step. **Go to** leads from a step that failed to its device on the page.
4. Click the number of the check `-K01 = ON` of a test, then **= ON** at the right, and type `H01`. The new step lands after the one you picked.

What the list says of a test:

| Last run | Means |
| --- | --- |
| **passed**, **failed** | It ran, and nothing was changed since |
| **outdated** | The drawing, the test or the Settings were changed since it ran. It counts as not run; point at it to read which, and how it went then |
| **stopped** | You stopped it. It counts as not run |
| **not run** | It never ran, or it could not run with the others: point at it to read why |

- **New**, **Copy** and **Delete** do what they say. **Run test** runs the one that is open. A right-click on a test in the list has **Run test**, **Copy** and **Delete** for that one.
- **Run all** runs every test that can run. One that cannot, because it has no steps, names a device that is not there or has the name of another, holds up none of the
  rest. It counts as not run, and says why.
- **Steps** are added, changed, moved and taken off as [in the card](#add-change-move-take-off). A device is found by typing its tag. Several are picked with **Shift** and
  **Ctrl**, and moved or removed together.
- **A note:** point at a step and click **Add a note**. It is given back with the result.
- **The blocks** stay open until you close them with ✕. **Add step** brings them back.
- **Begins with** is how this test alone begins. **Change…** opens the same form as in Settings. What the test says comes before the Settings.
- **Save…** writes the test that is open, **Save all…** all of them with the Settings, in one file.
- **Add to project** puts the test that is open in the project, so whoever opens the project has it. Press it again after a change to save that. Undo
  takes either back. A circuit that is being tried begins again after it, and stays [live](#go-live) if it was. In **Settings** the same button puts the settings there, which all tests share.
- **In project** in the list says how a test stands: **in the project**, or **changed here** when the project has it otherwise. One with
  neither is on this computer alone. When a test changes in the project, by Undo or by an agent, yours follows, unless you changed it too.
- **Take out** takes the test out of the project and leaves it on this computer. **Delete** takes it from both; Undo brings it back into the project.
- What came of them, page by page, is in [Results](#results).

A file that was saved in another project is asked about once: **Find by tag** looks its devices up by their names here.

Loading a file asks where it has another test by a name you have: **Replace** yours, **Keep both**, or **Leave it** as it is. It says so when no
file has yours. Deleting a test that no file has asks too.

## Results

**Manage ▸ Results** shows how each test went at the left, its page in the middle, and at the right what goes into [the PDF](#the-results-as-a-pdf).

1. Press **Run all**. Each test says **passed**, **failed** with the step it failed at, **outdated** or **not run**, as in
   [the list of the tests](#the-tests-of-a-project), and when it ran.
2. Click a test to read its page: each step, what was found, and its graph. **Summary** goes to the first page.
3. Right-click a test that failed and choose **Go to** to see its device on its page of the drawing.

**Run test** runs the test whose page is shown.

**Results of** says which results these are. **The last run of each test** is what you see first. Under it stand the runs that are kept, the newest first,
with when each was, how many tests it had, or the name of the only one, and how it went. Pick one to see its tests as they went then. Whatever was changed since makes
them outdated there too. The last 50 are kept, and a new run brings you back to the last run of each test.

**Save result…** writes what is shown as a file: the run you picked, or the last run of each test. A result there that no longer counts goes in as not run, with
the reason.

## The results as a PDF

A PDF of what came of the tests, for the file of the job or for someone to sign. It says on its first page that it is a simulation of the drawing and not a test
of the built panel.

1. Open **Manage ▸ Results**. Every test is ticked, and in the middle is the page as it will print. **Search commands** finds **Export PDF of the test results** from
   anywhere, and leads here.
2. Tick what goes in: single tests, **All**, **None** or **Only failed**. You can still read a test that is not ticked; its page says **not in the PDF**.
3. Choose at the right what goes on the pages, and where the file goes. It is offered beside the other exports of the project, by its drawing number and revision.
4. Press **Export PDF**, there or in the ribbon: the file is written as the choices stand. A file of that name that is there already is named first, and then
   written over.

**Tests with no result that counts** are named, each with why: it did not run, you stopped it, its result is no longer among the 50 that are kept, or the
drawing, the test or the Settings were changed after it ran. You choose:

| Choice | Does |
| --- | --- |
| **Run these first** | Runs them, then writes the file. One that fails goes in as failed. One that cannot run goes in as NOT RUN, with the reason. **Stop test** ends it, and no file is written |
| **Put them in as they are** | Marks them NOT RUN, OLD DRAWING, OLD TEST or OLD SETTINGS, with how it went then |
| **Leave them out** | The summary names them as not in the report |

None of them ever counts as passed: the box at the top and the count say **not proven**.

In an earlier run nothing can be run again. **Run these first** leads back to the last run of each test there, with the same tests ticked.

**The pages:**

- **The summary** has the project, its drawing number and revision, the supply, how the tests begin, how many passed, failed or are not proven, each test with its page,
  the tests of the project that are not in it, and a place to sign, which you can leave out. Of an earlier run it says when that ran, and which of its tests are not in it.
- **Each test** begins on a page of its own, and a long one runs on with its head again. Every step has where its device is drawn, as your references write it, the time it was
  allowed and took, and what came of it. A step that failed has a heavy frame with what was expected, what was found and where to look.
- **What else happened** is what went wrong in the circuit without a step asking for it.
- **The graph** has the rows you had on the [graph](#the-graph) when the test ran, else the devices its steps are about. You can leave the graphs out.
- Of a test that goes through its steps several times the first time is there, and the last or the one that failed.
- Where the drawing was changed after a test ran, its page leaves the places empty.

Everything is black. The paper is A4 upright, or Letter for a project on US paper or in inches, whatever the size of the project's pages. The frame, the title block and the
language are those of its report pages; a title block of your own that is too wide for that paper gives way to the built-in one. The page numbers are the PDF's own. It is made by hand: it is no page of the project, and in no output set and no release.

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
  kind…** says [what it is](#tell-it-what-your-own-symbols-are). **Checks** has the worst check of the drawing on the device, as in
  [every list](workspace.md#the-checks-column). A click on it opens the Checks screen, and ends the trial.
- **Given kinds:** what you said that single devices are, and what the open test says, each with how many devices it is for.
- **The figures it works with:** how long a contactor takes, when a breaker trips. Each has the usual figure beside it, and **Usual again**
  brings it back.

## The supply

What comes in is a phase, a DC + or a DC − ([kind](wires.md) of the potential). A **control** or a **safety** potential is never a supply: it has what
comes to it through a contact, a breaker or a power supply, and is said to have none when nothing does. A safety potential that names a
[test pulse](#test-pulses) is one, when its supply is typed. A **signal** feeds nothing.

Where the project says what comes in, nothing is asked. Type it in Wiring ▸ Potentials, or set the incoming supply in Settings, and it is
known to the drawing too. Otherwise **Run** takes the supply you used last, or 400/230 V 3~ 50 Hz, or for one phase or DC a usual one that suits the
lines, and says so in a row over the page. That supply is only for trying the circuit. Click **Change** in the row to give another. Where none suits,
the row asks.

### Two supplies onto one line

A line can be drawn so that it could be fed in two ways: `24V_B` has a supply typed and comes in by an arrow, and a contact could lead `24V` to it as
well. **Check** has it as a note, with what the line was taken for. If that is not what you mean:

1. Press **Fed by…** in the note. It ends the trial and opens Wiring ▸ Potentials at **Fed by** of that line.
2. Type what feeds it: the power supply (`-G2`), the terminals or the plug it comes in at, or the device whose contact leads to it (`-K5`).
3. Go back to Simulation and press **Run**. The note is gone.

Two supplies that each come through a contact of their own both feed the line, and nothing is asked. So a change-over between two intakes needs nothing
more, also when both go back by one neutral.

Give each intake a name of its own (`L1` and `G1`), and what is behind the change-over a third one. When you change over with two main switches or breakers
and not with contacts, type the terminals each intake comes in at under **Fed by…**. Otherwise the second is taken to be fed through the two from the first,
and nothing says so.

### Which side of a breaker is fed

A breaker, a fuse or a switch is fed at the side the supply comes to, from above or from below; the numbers of its terminals do not count. Where the
same line comes in at both sides, by an arrow at one and a terminal at the other, **Check** has a note with the side it was taken to be fed at. Settle it
with **Fed by…**, as above: type the terminals or the plug the line comes in at.

**A feeder can look like the way in.** Terminals at one side of a breaker and the arrow `L1` at the other is how an incoming supply is drawn. A feeder that is
fed from below and goes out to terminals is drawn just the same.

- When nothing else is on `L1`, **Check** has a note: the line was taken to come in at the terminals, and could come from the arrow.
- When an intake is drawn as well, the line could come in at both, and both have the note of [the next part](#a-name-that-leads-past-a-switch).
- When `L1` goes on to something and no other intake is drawn, it is taken for the main switch, and nothing is said. With the breaker off everything on `L1` is dead.

**An intake behind a contactor.** Terminals with no name, a contactor, and the arrow `L1` behind it: `L1` comes in at the terminals and has what the contactor lets
through, as long as nothing but arrows is on `L1` elsewhere. The contact has to be drawn from the terminals (1, 13) to `L1` (2, 14).

- For a contact that is no main pole **Check** has a note, as it could also be where `L1` goes out.
- With `L1` at the common of a change-over contact and terminals at both others, the line could come in at these or go out to them. It is taken to come in at its arrow, and **Check** has a
  note. If it comes in at the terminals, press **Fed by…** and type them.
- Two such intakes with no name, each with a contactor, are taken for one supply, and **Check** has a note for each. Give each a name of its own.

If it is a feeder, give the line at the terminals a name of its own, such as `1L1`, and type the breaker as what feeds it. The arrow is then where `L1` comes in.

### A name that leads past a switch

Arrows with the same name are one line. Drawn at both sides of a fuse, a breaker, a switch or a contact they lead past it, and opening it takes nothing
away. So does a line that could come in at two terminals, with a switch at each: with one of them off it is still live from the other. **Check** has a
note for each such device, with the two places that the name joins. It stays until the drawing no longer does that:

- Give the line at one of the two places a name of its own.
- If they are terminals, one where the line comes in and one where it goes out, press **Fed by…** and type the terminals or the plug it comes in at.

**One name behind two breakers.** `L1` goes through `-F1` and through `-F2`, and the arrows behind both say `1L1`. With one of them off everything on `1L1` stays
live through the other. **Check** has a note with the two places:

- Typed twice by mistake: give the line behind one of them a name of its own.
- Meant to be fed by both: draw a line between the two places. What is drawn is there for all to see, and is not told.

It is not told when the two come from different supplies, when a contact lies between a breaker and the name, when one of the two is a disconnect that bypasses the
breaker, or for a neutral: each of these can be meant, and the drawing does not say. Two breakers on two phases with one name are a short circuit, and trip.

A bridge that you draw as a line past a fuse is not told, and nor are two breakers side by side from one line. For a breaker that opens a line and its
neutral together, a neutral with the same name at both sides is not told either; for a fuse in the 0 V it is.

### Several 0 V

Two supplies are two circuits: a lamp from `24V_A` to `0V_B` stays dark until `0V_A` and `0V_B` are joined in the drawing. Which 0 V belongs to
which line is known when both come out of a power supply that is drawn, when both have the same **Fed by**, or when each has its own voltage typed in
the potentials table. Where nothing says it, all of these 0 V are taken for one, and **Check** has a note at each line. Press **Fed by…** there, and
type what feeds the line and its 0 V.

When a line has no 0 V or neutral of its own on the drawing it is taken to go back by that of another supply. There is a note for that too.

A DC + is always above its 0 V and a DC − below it, whether you type `24 V DC` or `-24 V DC`. A load between the two has both voltages: 48 V.

### Three phases

`L1`, `L2` and `L3` are 400 V apart only when a supply of three phases is typed for them. Give each of the three the same one in Wiring ▸ Potentials,
`400/230 V 3~ 50 Hz`, or let them follow the incoming supply. With `230 V 1~` typed for each they are taken for the same phase: a lamp to N lights, and a
motor between them stands still. Nothing else can tell that the three belong together, so **Check** has a warning with the lines and with what lies between them.
Lines of one phase each that only go to loads with a neutral need nothing, and nothing is told.

### Lines on earth

A line that is joined to earth trips its breaker only when the current finds its way back to the supply:

- **AC:** where the drawing joins neutral to earth, or the project has a point marked as its neutral and earth bond (**This is the bond**, in
  [Checks](checks.md)).
- **DC:** where the drawing joins the 0 V of that supply to earth. The bond of the AC side says nothing of it.

A transformer with one side of its output on earth needs nothing more: that side is its way back, and the breaker in the other one trips.

Otherwise nothing trips, and **Check** has a warning that names the line and the point where it meets the earth, also when only a contact that is open
stands between them.

## Your own PLC program

The simulated drawing plays the machine for a real program: ECADCraft writes what the PLC inputs of the drawing read into the program's variables, and
what the program gives works the PLC outputs of the drawing. You press a button on the page, and your program answers.

It needs Windows, TwinCAT 3 on the same computer, and a program that runs: on this computer in a user-mode runtime, or on another PLC.

> **The program really runs.** Switch its real I/O off first. A slot that is still on switches real things, and its inputs overwrite those of
> the drawing.

There are two steps, and a button for each:

- **Connect:** is the PLC there, does its program run, and which variables does it have? No value is read or written.
- **PLC live:** the values go both ways.

### Connect

1. In your program keep the inputs and outputs in a global variable list, such as `GVL_IO.diPumpRuns`. Digital ones are `BOOL` or `BIT`, analogue
   ones a whole number, `REAL` or `LREAL`.
2. Press **Setup** in the group **PLC link**, and say where the program runs.
   - **On this computer:** start the runtime and keep its window in sight. Minimised, or hidden behind other windows, it runs about ten times too
     slowly. The runtimes that are set up on this computer are listed: pick yours. No route is needed.
   - **On another PLC or computer:** it needs a route to this computer. Its name, IP address and AMS NetId are there, each with **Copy**.
     This computer needs a route to the PLC too. Both are made in TwinCAT.
3. Type the AMS NetId and the port, 851 for the first program, and press **Connect**. It says how many variables the program has, or what to do when
   nothing answers.
4. Tick **I allow ECADCraft to write to this PLC**. That holds for this one address, on this computer and for this project, and ends when you change the
   address. Only you can do it: an agent can't. To connect alone the tick is not needed.

**Connect** matches the names too. A channel whose variable the program has keeps it. One with no variable, or one the program does not have, gets the
variable whose name is clearly like its text: "Pump runs" gets `diPumpRuns`. A row says how many, with **Undo** for all of them and **Show**.

It stays connected until you press **Disconnect** or close the project, whether a circuit is tried or not. The PLC workspace has the same **Setup**, **Connect** and
**Disconnect**, and the same connection. When the PLC goes away the tile says **Lost**, and it
connects again by itself. When the program is changed the names are read again.

### Go live

1. Press **Go live** in Setup, or **PLC live** in the ribbon. It begins the simulation if none runs. Without the tick it leads you there first.
2. The tile over the page says **LIVE**, how many channels are joined, and how long a round takes. It is green when every channel that is on is joined. If
   not, a row names those that have no variable. Turn **PLC live** off to [match them](#names-and-switches); the circuit goes on.
3. Work the drawing as always. What the PLC works you can't: such an output has no slider, a click on it only says so, and in **Operate** it is grey with
   **PLC** beside it. A sensor stays yours.
4. To work one output by hand, right-click it and take the tick off **PLC control**. It is the same switch as in [Manage](#names-and-switches), for an input too,
   and works whether it is live or not.

Each joined channel has a mark on its card with the last part of its variable's name. When you are too far away for the words only the sign is there. Point at
it for the whole name. An orange ring is an input the program does not get, and **Check** has it too.

### Names and switches

**Manage ▸ PLC** has each PLC channel of the drawing with its variable, how it stands, and what it has in the PLC now.

**A name is changed while PLC live is off.** While it is live the names are plain text, and an undo or an agent can't change them either. The circuit can run
meanwhile.

1. While you are connected and a channel is not joined, a row over the page says which, with **Match names**. It leads here and opens the list of the first one.
   A right-click on such a channel on the page has **Match…**, for that one.
2. Click the field of a channel, or the arrow beside it. The list has the free variables that fit the channel first, the likeliest on top, then the other free
   ones. Those that another channel has are grey, with that channel. Type to find one.
3. Click a variable. The next channel that is not joined comes into sight.

- **A name that is not in the list:** type the whole name, and Enter. Constants and the variables of TwinCAT's own libraries are not listed. Without a connection
  the list has the names that were read last.
- It is the PLC variable of the channel, the same as in the PLC workspace, which [offers the names too](plc.md#the-names-of-your-own-plc). The variable that the channel had goes back to 0.
- **Suggestions:** **Use** is there where a likely name was not taken, after an undo for example.
- **On:** switch a channel off that you don't want, or all of them with **All channels off**, live or not. An output that is off you work by hand.
- **Analogue values:** a whole number is the raw value, 0 to 32767 over the range of the signal, or -32767 to 32767 for -10 to 10 V. A `REAL` is the
  value itself in mA, V or °C. When your program has other figures press **Scale…** and type two values in the PLC and what each is of the signal.
- **Checks** has the worst check of the drawing on the channel, as in [every list](workspace.md#the-checks-column). A click on it opens the Checks
  screen, which ends the trial. How the channel stands with the PLC is no check: that is said before it.
- **A safety channel is not joined** and has no switch: its program is one of its own. Two inputs can't have the same variable.

### What stays, and what goes back to 0

| When | The inputs in the PLC | The outputs in the drawing |
| --- | --- | --- |
| **PLC live** off, or **Stop** | keep the last value | keep the last value until you click them |
| **Pause**, or a test drives the circuit | keep the last value | keep the last value |
| The connection is lost | keep the last value | keep the last value. It connects again by itself |
| The program stops | keep the last value | off. When it runs again it works them again |
| A channel is switched off | 0, once, and then left alone | off, and yours |
| **Disconnect**, or closing the project or the window | 0 | off |

**Disconnect** takes back all that was written since you connected, also when it is not live any more. The tile says when it is done, and a row when it could not be
done. A window that closes waits for it, a few seconds at most. A normally closed contact reads 0 too then, as if its wire was broken.

**When the PLC runs far too slowly** its tile says at how many percent of real time, and a row says what helps. Keep the runtime's window in sight, or press **Match PLC speed**.

**When the circuit lags** the tile says **The program runs ahead of the circuit** beside **LIVE**: a timer in the program is over before the
drawing had that much time, so a time-out can come that a real plant would not have.

### What the link can't do

- It can't start, stop or load a program. That stays in TwinCAT.
- It is no fast link: a round takes some milliseconds to a few hundred. A pulse shorter than a round can be missed on either side.
- It reaches TwinCAT 3 only, and from Windows only.
- An agent can match names while it is not live, and can't connect to the PLC or allow writing to it.

## What is kept, and where

What a symbol does is stored with it, in the project. A test and the settings are there when you press **Add to project**, and
the history has one step for each. A run, a click, a fault and a result never are stored in it. Operate and Watch, the rows of the graph, the
settings with the supply and the kinds of single devices, your tests and their results with their graphs are kept for you on this computer, for each
project, and are there next time. So are the address of your PLC, your yes to it, the scales and which channels are off. The names of the variables
are in the project, as they belong to its PLC channels. To give a test to someone without the project, save it to a file.

## What it does not do

- It runs no PLC program itself: you switch the outputs, or [your own PLC](#your-own-plc-program) does, and the inputs read what comes back.
- Poles and contacts side by side share a current evenly, whatever their make and the length of their wires. A real pair does not share so well.
- Currents come from the ratings of the loads. Starting currents, wave forms, volt drop and leakage to earth are left out.
- Times are round figures: a contactor pulls in after 20 ms, a motor takes 1 s to its speed, and an overload trips after the same time
  whatever its curve. When one breaker trips, the time of what lies in its way begins again, and that of other circuits goes on.
- A drive gives its motor the full voltage at any speed, and has no losses of its own.
