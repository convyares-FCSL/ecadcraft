# Which part of the program has the keys

One rule for every shortcut, on every screen, for one window and for the second one to come (UI-4 in the [roadmap](../roadmap.md)).

## One place is active
The keys go to one place at a time, the first of these that applies:

1. **A text box** that is being typed in.
2. **A dialog** or a window in front, while it is open. Nothing behind it gets a key.
3. **The part clicked last:** a list or the canvas. Starting a drawing tool makes the canvas active, and it stays so while the
   tool runs.

The pointer alone decides nothing but where the wheel scrolls.

**The canvas is active only where it can be seen:** in Draw, in Panels on Layout and 3D (3D is a card over the layout page), and in Simulation on
Live, with the View tab of each. Anywhere else no key reaches the drawing.

The active place is marked on the screen, so that nobody has to guess: a list or a panel on its own top edge, the drawing on the ribbon that holds its tools.

## Three kinds of shortcut
| Kind | Such as | Works |
| --- | --- | --- |
| The whole program | Save As, Undo, Redo, Ctrl and a number | Everywhere but behind a dialog; a text box keeps its own undo |
| What is picked | Copy, Paste, Delete, Duplicate | On the active place, or not at all |
| Drawing | Wire, Place, Rotate | On the canvas, when it is active |

Three keys stand outside this: the one that stops the agent works behind a dialog too, `[` and `]` fold the side panels whichever part is
active, and Undo works in Settings, which change the project as well.

A drawing key pressed in a list does not jump to the canvas to do its work there: that changes what nobody was looking at.

## Undo and Redo
A project has one history, in the order things were done, and it is undone in that order: a later edit can rest on an earlier one.

- **The last change was made on the active screen:** it is undone.
- **It was made on another:** nothing changes yet. The program says what it was and where ("Last change: the tag of M1, in Devices. Press again to
  undo it"), and the next press undoes it. Any other action in between takes the question back.

- **Several in a row from the same other screen:** one question, then each press undoes one. It asks again after any other action, or when the next
  change was made on a third screen. A change made on the active screen is undone at once and ends nothing.
- **Back and forth:** Redo right after Undo, and Undo right after Redo, never ask, over all the steps just taken. A step beyond them from another screen is
  asked about, and after any other action so are they.
- **A command that takes you to another screen** counts as made on the one it ends on: a page added in PLC is shown in Draw, and is undone there at once. Back in
  PLC, Undo asks. Going to another screen yourself leaves the change where it was made.
- **A change whose screen is not known** asks too. One by an agent names the agent; one made before the project was opened says only what it was. Those of one
  agent count as from one screen, and so do those from before.
- **Tabs that show the same page** are one screen: all of Draw's, 2D Layout and 3D in Panels, and each View tab over a page.

An action in between is a click, a key or a command, also one that changes only what is active or picked. Moving the pointer, scrolling with the wheel and
zooming are not, and a key held down is one press. Once it is undone, the screen stays as it was. An agent is never asked, and a dialog that undoes for itself asks in its own way.

Redo does the same. The buttons name what they would undo or redo, and where when that is another screen.

## With a second window
The window in front has the keys, and the same order holds in it. It has no canvas, so drawing keys do nothing there. **Go to** opens the page in the main
window. The question Undo asks names the window too.

## What is built
One part has the keys, and nothing behind a dialog gets one (UI-85, [in the guide](../user/drawing.md#other-keys)). Tests press the keys in every tab without a page,
behind a dialog, and with a side panel clicked last.

The active place is marked where a window has more than one, in every workspace: a list, a side panel and the canvas alike. Undo and Redo ask, by their keys,
their buttons and a typed command ([in the guide](../user/saving.md#getting-back-to-an-earlier-state)). Where each change was made is kept while the project is open,
and not in its file. Still to come: the second window (UI-4).
