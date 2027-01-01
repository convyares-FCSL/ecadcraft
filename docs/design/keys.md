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

The active place is marked on the screen, so that nobody has to guess.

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

Redo does the same. The buttons name what they would undo or redo.

## With a second window
The window in front has the keys, and the same order holds in it. It has no canvas, so drawing keys do nothing there. **Go to** opens the page in the main
window. The question Undo asks names the window too.

## What is built
One part has the keys, and nothing behind a dialog gets one (UI-85, [in the guide](../user/drawing.md#other-keys)). Tests press the keys in every tab without a page,
behind a dialog, and with a side panel clicked last. Still to come (UI-86): the mark on the active place, and the question Undo asks.
