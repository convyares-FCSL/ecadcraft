## PLC

### Your own PLC program

- In Auto the demo's PLC now has the start and the stop button too: each has a second contact, wired to an input of its own (`I0.4` "Start pressed", `I0.5` "Stop not pressed"), so that a program can start and stop the pump. The stop button still stops it without the PLC. See [Its PLC](../../simulation.md#its-plc).
- The slot of the digital inputs has eight channels, two of them spare.
