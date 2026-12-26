## PLC

- Add to project with a new folder adds the folder and its page as one step: one undo removes both.
- A CPU or a bus coupler is a slot like any other, with its own number, part, terminals and channels: `-N01S00`. A node is only its slots, with a tag, a location and a function. A setting leaves the first slot's number off the drawing.
- Any device has network connections, one or several: a drive, a valve block, a CPU. Each has a network, a name, an address and ports. A node's are its slots'. Checks says when an address is given twice on one network or is one that network does not have.
- Project ▸ PLC adds a node (a CPU, then bus couplers) and slots of a PLC type without drawing them; Make its page draws them later.
- A node with a bus coupler names the CPU it belongs to. The addresses of a CPU's nodes follow one another, and Checks, PLC variables and tag tables take all of them together.
- A tag table is imported and exported per CPU. An address on two CPUs is no longer filled on the first one found.
- A slot has a first input byte and a first output byte, each pinned on its own. Fixing a node's addresses no longer moves an IO-Link slot's outputs.
- Analogue values and IO-Link ports of one or four bytes are written `IB` and `ID`, and an exported tag table gives each its data type by its width. A table with IO-Link ports comes back the same.
- The button of each PLC check says what it does. A PLC variable given twice, or one an export leaves out, has **Go to its cell**, which opens the cell to type in.
