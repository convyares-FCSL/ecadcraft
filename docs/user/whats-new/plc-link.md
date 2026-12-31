## PLC

### Your own PLC program

- The simulated drawing can be joined to a TwinCAT program: the program works the PLC outputs of the drawing and reads its inputs. It is in the group **PLC link** of **Simulation**, where **Setup** says what to do. It needs Windows and TwinCAT 3.
- **Connect** finds the PLC, reads the names of its variables and matches those that are clear. **PLC live** sends the values both ways. ECADCraft never starts, stops or changes a program.
- **Manage ▸ PLC** shows which variable each channel is and what it has now. A channel can be switched off there, or with **PLC control** in its right-click menu.
- The PLC workspace has **Connect** too, on its **PLC** tab: it is the same connection. While you are connected the column **PLC variable** offers the names your program has, there and in the I/O list, and marks a name it does not have. See [The names of your own PLC](../plc.md#the-names-of-your-own-plc).
- **Network cable** is the new name of Connect on PLC ▸ Network, which goes to the cable at a port.
- **Match PLC speed** has the drawing go as fast as the PLC really does.
- **Release all** lets go of every PLC input that is forced.
