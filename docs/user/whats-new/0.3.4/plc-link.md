## Your own PLC program

- The simulated drawing can be joined to a TwinCAT program: the program works the PLC outputs of the drawing and reads its inputs. It is in the group **PLC link** of **Simulation**, where **Setup** says what to do. It needs Windows and TwinCAT 3.
- **Connect** finds the PLC, reads the names of its variables and matches those that are clear. **PLC live** sends the values both ways. ECADCraft never starts, stops or changes a program.
- **Manage ▸ PLC** shows which variable each channel is and what it has now. A channel can be switched off there, or with **PLC control** in its right-click menu.
- **Match PLC speed** has the drawing go as fast as the PLC really does.
- **Release all** lets go of every PLC input that is forced.
