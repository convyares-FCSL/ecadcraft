# The link to a PLC

The simulated drawing plays the machine for a real PLC program: what the PLC inputs of the drawing read is written into the program's
variables, and what the program gives works the PLC outputs of the drawing. How a person uses it is in the
[guide](../user/simulation.md#your-own-plc-program).

## The crates, and why

| Crate | What it knows | Why it is by itself |
| --- | --- | --- |
| `ecad-plc-link` (Core) | What a way to a PLC must offer, a person's yes to an address, values with their types, and the threads that look and work. No project, no network, no clock | All of it is tested with a PLC in memory and a time that a test moves. Another way to a PLC takes the place of the first without a change here |
| `ecad-opcua` (System) | The OPC UA servers of PLCs, over the library async-opcua | It needs an async runtime, which no other crate has: it is on a thread of its own there. It is in a program only with the build feature `opcua` |
| `twincat-ads` (System) | TwinCAT's own library, `TcAdsDll.dll`. Nothing of ECADCraft | A TwinCAT on the same computer refuses plain TCP, so its library is the one way in, and calling it needs `unsafe`. One module of one crate has that, and no other |

- **The library is loaded when a person connects,** by its full path in the folder that TwinCAT's registry entry names. ECADCraft builds, starts and
  runs without TwinCAT. Nothing of Beckhoff's is in the repository or shipped.
- `ecad-desktop` hands the ways to the app, each where it has it: TwinCAT on Windows, OPC UA where it was built with that. The app says what is missing.
- What goes over, and when, is `ecad-engine`'s `simulation/plc/`. The screens are `ecad-app`'s `plc_link/`, which
  stands beside `plc/` and `simulation/` as both use it.

## Connect and Live

They are two questions, so they are two buttons.

| | **Connect** | **PLC live** |
| --- | --- | --- |
| Asks | Is the PLC there, does its program run, which variables has it? | Shall the values go both ways? |
| Reads and writes | The state and the names. No value | Every joined channel, every round |
| Needs | An address | The person's yes to that address, and a trial, which it begins |
| Lasts | Until **Disconnect**, or the project is closed; with or without a trial | Until it is pressed again, **Stop**, or the workspace is left |

A connection that only looks has no call that writes: that is its type, not a check. A trial that begins again while it is live, for another
supply, a new kind of a symbol or a test added to the project, goes on live.

## One connection, two workspaces

The PLC workspace and Simulation have the same **Setup**, **Connect** and **Disconnect**, and there is one connection. Going from one to the other
changes nothing of it; **PLC live** ends with the trial, so with leaving Simulation.

| | PLC workspace | Simulation |
| --- | --- | --- |
| What it is for | The names, where a person edits the list of channels | The values, and the names on the way there |
| Its channels | All digital and analogue ones of the project, spare and undrawn ones too | Those of the circuit |
| **Setup** | Where the program runs | The same, with the yes to write, **Go live**, and the word to switch the real I/O off |
| A name that is wrong | Marked in the cell, with the reason under the pointer, and counted in the line over the list | At the end of the row, and in **Check** |

**A name that the PLC lacks is no check of the drawing.** It is known only while a PLC is connected, so it would come and go in a count, a release or on a page.

## What is matched, and when names may change

- A channel and a variable are joined by name. The name is the **PLC variable** of the channel, in the project, the same as in the PLC workspace.
- **Connect** gives a variable to a channel that has none, or one the program lacks, where one name is clearly the most like the channel's
  text, for the channels of the workspace it is pressed in. That is one step to undo. A close second means no match: a wrong pair is worse than none. A slot that is in no node takes a step for each channel.
- Digital channels take `BOOL` or `BIT`, analogue ones a whole number or a decimal one. A type that does not fit is said, never converted.
- Two inputs with one variable are not joined, neither of them. **A safety channel is not joined:** its program is one of its own.
- **Names change while it is not live.** While it is, the table, a command, an undo and an agent are all refused. A trial that runs beside is no
  hindrance, since a name is no part of the circuit: that is the one edit a trial lets through.

## What each "off" leaves

| | Inputs in the PLC | Outputs in the drawing |
| --- | --- | --- |
| **PLC live** off, **Stop**, **Pause**, a test at work, the PLC lost | As they were | As they were |
| The program stops | As they were | Off, until it runs again |
| A channel switched off | 0, once | Off, and the person's |
| **Disconnect**, closing the project or the window | 0 | Off |

A pause must not look like a fault to the program, so it changes nothing. An end must not leave a motor "running" in it, so it puts back
what was written, in a last round that a closing window waits for, a few seconds at most. How that went is said, also when it failed.

## Where things are kept

| What | Where | Why there |
| --- | --- | --- |
| The variable of a channel | The project | It is a fact of the design, and on the I/O list |
| The address, the yes to it, the scales, which channels are off | The window's own state on this computer, for each project | They are of one person and one PLC. A project that is sent to someone brings no address, and never a yes |
| The names of the PLC, its values, how the link stands | Nowhere: they go with the window | They are of one moment |

**The yes holds for one address.** Any change of the address ends it, also when the old one is typed again. Only the tick in **Setup** gives it: no
command does, so an agent can't.

## What it never does to a PLC

- Start, stop, reset or load it, or change its state: no such call is declared, in either crate.
- Write to an address that a person has not approved, or to a name that is not a joined input of the drawing. A session is made
  with an approved address and with the names it may write. The names change only with the channels, the address never.
- Write a value whose type or size is not that of the variable. A PLC takes a value that is too short and changes half of what is there.
- Look for PLCs on the network, or make a route.
- Send a password over a connection that is not encrypted, or keep one.

## OPC UA

It is the same link: only the driver and the part of **Setup** that says how the PLC is reached are others.

- **One fact says whether it is there:** that the program handed the app an `OpcUaWay`. Setup, About, Help, What's new and the messages ask that. Without it nothing
  offers OPC UA, and a kept address of a server is said to be out of reach of this build.
- **Trust goes both ways, and a person gives it.** A server with an unknown certificate is asked about before ECADCraft shows its own. It is known by the SHA-256 of
  the certificate; what a person compares is the SHA-1, as the tools of the PLCs show that. A connection that is not protected proves nothing, and Setup says so.
- **A password can't go over a connection that others can read:** the type that holds the login (`access::Access`) can't be made so.
- **What only a person can settle is not tried again** by itself: a server that is not trusted or does not trust us, a refused login, a protection that is not offered.
  A wrong password sent every 2 s would lock the account.
- **The names** are the browse names on the shortest way from the folder Objects. The node behind a name is looked up at each connection, and its namespace is known by
  its address, as its number can change. A project holds the name alone.
- **Whether the program runs** the standard does not tell. A variable that a person picks does, by standing still for 3 s. What is known of it outlives a
  connection, or a stopped program would seem to run for a moment after each new one.
- **A variable that can only be read** serves an output and no input. TwinCAT has no such thing for a program, only constants.
- **The library's own reconnecting is off.** The session decides that, as with TwinCAT.

## Rounds

- **It asks, and is not told.** Notifications of a runtime that begins anew end without a word. Asking again finds that out by itself.
- **A round** writes every input and reads every output, each in one request. One begins every 100 ms, or 10 ms after the last where that took
  longer. All inputs are written each time: a program that began anew has forgotten them. Every second it asks for the state.
- **Any trouble ends the connection.** It is made again after 2 s and every name is looked up again, since what TwinCAT gives for a name is void
  after a restart. A program that was changed is told by a number the PLC gives, and its names are read again.
- **It never holds up the window.** The link has a thread of its own; the window hands in the latest values and takes the latest answer. A
  request to TwinCAT ends within 2 s.
- **A pulse shorter than a round can be missed** on either side. It is no fieldbus.

## The speed of the PLC

A user-mode runtime whose window is out of sight runs about ten times too slowly, and the drawing would then run ahead of its program. So the
cycles that the PLC counts are held against the clock, as a mean over 2 s. Under 70 % of real time for 3 s it is said to be slow, until it is
at 80 % again. **Match PLC speed** has the circuit go as fast as the PLC does. It is a choice, and never sets in by itself.
