# A PLC over OPC UA

The simulated drawing can play the machine for the program of a PLC that has an OPC UA server, as those of Siemens, CODESYS, Beckhoff and others can. It works as
[your own PLC program](simulation.md#your-own-plc-program) does with TwinCAT. This page has what is different: how the PLC is reached.

**Only a program that was built with OPC UA has this.** Home ▸ **About** then says so under **Built in**. How to build one is in
[Build ECADCraft](../developer/build.md#with-opc-ua). The library that it uses has two security fixes that are done and not released yet: use it in a network you
trust, and not for a plant that runs.

> **No PLC of a maker has been tried yet.** All of this was tried against a server made for tests, on the same computer.

> **The program really runs.** Switch its real I/O off first. A slot that is still on switches real things, and its inputs overwrite those of the drawing.

## At the PLC

What these are called and where they are is in the manual of your PLC, under OPC UA server. ECADCraft's own steps for Siemens, CODESYS and Beckhoff are not written
yet, as none of them has been tried.

1. **Switch its OPC UA server on,** and load that into the PLC.
2. **Have it offer your variables:** the inputs and the outputs of your program, best in one list or data block of their own. An input has to be readable and writable,
   an output readable. What the server does not offer ECADCraft can't see.
3. **Look which protection it offers.** ECADCraft has **Signed and encrypted (Basic256Sha256)**, **Signed, not encrypted (Basic256Sha256)** and **Not protected**.
4. **Make a user** there if the server asks for one.
5. **Set the clock of the PLC.** Certificates have a first and a last day, so one with a wrong date can refuse a right certificate.

## Connect

1. Press **Setup** in the group **PLC link**, and pick **OPC UA** under **How is it reached?**
2. Type the address of the server, such as `opc.tcp://192.168.0.10:4840`. 4840 is the usual port.
3. Pick the **Connection**. Take **Signed and encrypted** where the server has it. With **Not protected** anybody in the network can read and change what goes over,
   and nobody checks which PLC answers.
4. **Log in:** **No login**, or **User name** with the password. It takes a signed and encrypted connection.
5. Press **Connect**.

**Do you know this server?** is asked the first time. Compare the fingerprint with the one that the software of the PLC shows for the certificate of its server. If it is
the same, press **Trust this server**. If it is not, press **No**: something else answers at this address. The question comes again when the server has another certificate.

**The PLC does not know ECADCraft yet** is said when the server refuses ECADCraft's certificate. It has kept it among those it rejected or does not trust. Look there for
the name shown, such as `ECADCraft on WORKSHOP-PC`, trust it, and press **Connect** again. If it is not there, press **Save the certificate…** and load the file into
the PLC as a trusted client.

Then it says that it is connected, and how many variables there are. From here on it is as with TwinCAT: [the names](simulation.md#names-and-switches), your yes to write to
the PLC, and [Go live](simulation.md#go-live).

## Does the program run?

OPC UA tells whether the server runs, not whether the program does. While a program stands still the server gives its last values, and the drawing takes them.

Pick a variable under **Does the program run?** that your program keeps changing at least once a second, such as a counter that goes up by one in each cycle. When it
stands still for 3 seconds the program is taken as stopped: the outputs in the drawing go off, and come back when it runs again. You can leave it out.

## What is different from TwinCAT

- **The names** are the way to a variable in the server, from its first folder on: `PLC_1.GVL_IO.diPumpRuns`. Each element of an array and each member of a structure
  has its own.
- **An input that can only be read** in the server is not joined. It says so, and it is allowed in the PLC.
- **Two variables of one name,** also with other capitals, can't be used.
- **There is no Match PLC speed,** and nothing says that the PLC is slow: the server does not tell.
- **A program that was changed** is noticed when the server began anew. If the server kept running press **Disconnect** and **Connect** to read the names again.
- **A value that the PLC refuses** ends the connection. It says which, and tries again.
- **A wrong password, or a server that does not trust ECADCraft,** is not tried again by itself, so that no account is locked. Press **Connect** when it is put right.

## What is kept, and where

| What | Where |
| --- | --- |
| The address, the protection, the name of the user, the variable that shows that the program runs, your yes to write | On this computer, for each project, as with TwinCAT |
| The servers that you trust, ECADCraft's certificate and its key | On this computer for all projects, in the folder `opc-ua` of your ECAD settings (Windows: `%LOCALAPPDATA%\ECAD\opc-ua`). The key is for you alone |
| The password | Nowhere. It is in memory until you close the project or the window |

To trust a server no more, take its line out of `trusted-servers.txt` in that folder. ECADCraft's certificate is valid for ten years. If it is deleted a new one is made, which
the PLC has to trust anew.
