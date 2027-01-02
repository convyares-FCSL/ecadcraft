## Devices, parts and symbols

- Timers are among the built-in symbols: the coil of an on-delay and of an off-delay timer, an NO and an NC contact for each. Their contacts are numbered 17/18 and 15/16, and stand in the timer's contact table.
- Delayed change-over contacts, on-delay and off-delay, numbered 15/16/18.
- A device's list of contacts can say that one is [delayed](../references.md#say-what-contacts-a-device-has): `17/18 NO delayed`, `1CO delayed`. Placed from the list, it is drawn with
  the symbol for what the timer does, and the contact table shows its delay.
- Three more coils: a timer that gives a pulse, a latching relay and an AC relay. They take the plain contacts.
- **A latching relay with two coils:** one symbol for set (S) and one for reset (R), both on one device. Place one, and the other is offered with the relay's contacts.
- **Timer function** and **Timer time** in Device properties. Change the function, and the contacts of that timer are drawn anew.

## Checks, power and simulation

- A timer drawn with these symbols works in the simulation at once; its time is 1 s until you [type it](../simulation.md#a-timer). Its plain contacts move with
  the coil, its delayed ones after the time. The plain contacts of a timer that gives a pulse or flashes follow the pulse or the flash.
- [A latching relay](../simulation.md#a-latching-relay) with its set and its reset coil works in the simulation as drawn. With both on at once reset wins, and Check says so.
- A new check: [Delayed contact that does not fit its timer](../checks/devices.md#delayed-contact-that-does-not-fit-its-timer).
