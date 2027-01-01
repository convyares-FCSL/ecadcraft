Historical record (2026-12-27). Not current; see [user/power.md](../../../user/power.md), [user/panels.md](../../../user/panels.md).

# Heat and temperature typed in one place

Roadmap rows: DEV-86, PAN-13.

1. **DEV-86.** The device list's report has the Size and Mounting columns the Devices list has, off by default, on its page, in CSV and Excel; **Add to project** takes them along. By the report columns' one way.
2. **PAN-13.** The calculation exists; what is missing is that a person can type it in the app, once, where they look for it.
   - **One place: the enclosure's Properties, section Heat**: ambient, maximum inside, how it is installed, its heat transfer (from the table, or W/K typed), minimum ambient and inside for a heated one, and **other loads** (watts with a few words of what they are; several). The Heat tab's cards show the same fields by the same code, or lead there; no value has two homes. The location box's and the project's panel temperature: look at which wins today. If a typed panel temperature and the worked-out one can disagree, say both on the screen and which one the wire ratings use, and why. The person's typed one wins only where the guide already says so; do not change the rule in silence: if the row's words ("typed in one place") need a rule changed, make the simplest that keeps every wire rating at the higher, safe temperature.
   - The worked-out inside temperature and what it rests on ("36.7 °C, from 226 W and +CAB1's surface; 3 devices have no heat loss typed") is said there, and on a wire's or cable's rating where it was used.
   - **Power groups** (diversity), a load's **on at once**, the **warning level** and a **heater's power** are set in the app: groups in the project's settings or the Power tab, whichever is there already; a load's group on the device's Properties.
   - Blank data gives no result there and no nag; every check can be turned off. No value from a standard or a maker is shipped.
   - Units as written in the guide (W, °C, W/K are not page lengths).
   PAN-16 (fans, coolers, strip heat by position) is the next job: leave it, but put nothing in its way.
