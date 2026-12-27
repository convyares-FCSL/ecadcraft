## Checks

- **Draw ▸ Check ▸ Next** and **Previous** step through the checks, each shown at its place; F4 and F3 do the same in every workspace.
- **Draw ▸ Check ▸ This page** lists the checks of the page shown.
- Turn off any check for the project or the company standard in Settings ▸ Checks.
- Ignore a row that is meant, with a reason if you want one; it comes back by itself when what it was about changes, and **Put back** restores it.
- A DC device connected the wrong way round (its + on 0V or its - on 24V) is an error. Power supplies, PNP proximity switches, solid-state relay inputs, fuse banks and PLC supply points are checked. A coil, valve or lamp is checked when you switch **Has polarity** on for it (Properties ▸ Symbol ▸ Connection points), for one with a diode or an LED. The symbol builder sets which points are + and - and whether the symbol has a polarity.
- A release says how many rows are ignored and which checks are off.
- Checks shows its Show menu once, and page references fit on one line.
- **A stored value ECAD cannot use is a row** that names it and says what is used instead, where it was replaced without a word before.
- A motor's rated voltage, frequency and phases are held against the lines that feed it through its contactor, overload relay, terminals and cable, no longer only against a potential at its own terminals. A motor on a drive or a soft starter is not compared.
- A line below 0 V is typed with its minus (`-15 V DC`), and a supply or a device with its - point on it is right. Two DC lines of one voltage are a warning however they are joined: by a jumper bar, a wire or an arrow.
- The way back, 0V or N, is sized as the line is: for its circuit's breaker, or for all the circuits that share it, never more than the supply gives. A return too thin for that has the row **Wire or cable rated below its protective device**, which names the circuits. The volt drop to a load counts the return by its own size and length where they are typed.
- Panel wires are rated at the temperature inside the enclosure by Heat where that is above the panel temperature typed, and carry less there. The Rating section says `Heat, +CAB1` as where the temperature is from.
- Five checks say only what is so: a device whose symbols are in no location has no row for the location typed; a PLC text that is too high is said to be too high, not too wide; a project whose **Address style** is `none` has no row for missing addresses; the row for styles past the limits names the limits that count; a mounting plate as large as its enclosure has a row.
- Checks and Power keep their pace on a supply with hundreds of breakers, terminals or loads fed one from the next: the currents of 2000 breakers take under a tenth of a second.
- A wire between two enclosures that is in no cable has a row: what runs between enclosures is a cable. A door or a mounting plate counts as its enclosure, and an end in no known enclosure is not judged.
- A DC motor is a motor of its own: the symbol **Motor, DC**, with the rated power, voltage, current, speed and efficiency of its plate. Its current is worked out with no power factor, and it has no row for being on DC. An AC motor on DC still has one, and a DC motor on AC has one too.
- A new potential takes its kind and its DC voltage from its name: `24V`, `-10V`, `0V`, `L1`, `PE`. Change or clear them as you like. A device with its + on a lower voltage than its - is reversed, also between two lines, such as + on 24V and - on 48V.
- In the Checks screen the page's link, **Go to** and a double-click on a row take you to the page in Draw or Panels; a single click picks the row and stays in the list.
