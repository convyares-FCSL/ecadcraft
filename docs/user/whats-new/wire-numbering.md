## Wire numbering on demand

- New projects no longer number wires as they are drawn. Settings ▸ Wires and cables ▸ **Wire numbers** ▸ **Number
  wires as they are drawn** turns that back on (the demo project has it on).
- **Number wires**, on the ribbon in Draw and in Wiring, numbers the wires picked that have no number, or every one of the
  project. Its list has this page only, renumber all, edit, fix or free a number, and take numbers off. A run goes potential by potential, then page by page,
  then down each column (or along each row: **Numbering order**). See [Wires](../wires.md#wire-numbers).
- The Renumber dialog with **Wires** previews the same runs: **Unnumbered**, **All**, and **Clear fixed numbers too**.
- Cable cores get no wire number unless **Number cable cores** is on.
- A wire with no number shows only its size and colour, with no `?`, while numbering as you draw is off. Its hover
  says `Unnumbered`.

## Cables drawn as text

- A cable can be drawn with no slash, each core reading its cable tag, colour and label, and size along the wire:
  Settings ▸ Wires and cables ▸ **Cables** ▸ **Cables drawn as**, or `cableview {"cable":"<id>","view":"text"}` for
  one cable. See [Cables](../cables.md#drawn-as-text).
- The cable wheel's **Cable view** offers **As text**; Ctrl+Space has **Draw cable as text** and **Draw cable with a slash**.
- The cable slash and fan are drawn in ink, not magenta; a reference that has lost its other end stays red.
