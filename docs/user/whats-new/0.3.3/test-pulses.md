## PLC

### Safety circuits and PLC networks

- The test pulse of a safety relay's point is picked on screen, in Symbol properties ▸ Connection points, and a PLC channel's in the PLC workspace, for one channel or several: `gives T1`, `expects T1 of -K3`. The I/O list has it as a column. See [Test pulses](../../wires.md#test-pulses).
- Checks says when an input that expects a test pulse is fed from plain 24 V, and when a test pulse comes to a PLC input stated to be a standard one. See [Checks](../../checks/wiring.md#safety-input-fed-with-no-test-pulse).
- A CPU, a bus coupler and a communication slot come with a network connection, at the top of their Properties. See [Network connections](../../devices.md#network-connections).
