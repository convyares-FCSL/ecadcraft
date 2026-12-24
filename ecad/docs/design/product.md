# What ECAD is for

Who ECAD is built for, the principles every feature follows, and the problems in today's electrical CAD it sets out to
fix. How the code is built is in [Architecture](../developer/architecture.md); the binding decisions are in
[Decisions](decisions.md).

## Who it is for

Electrical CAD has asked too much before the first wire: databases to build, projects to set up, parts to create and
libraries to sync. ECAD aims to keep drawing light and fast and to work out the wires, cables, devices and
cross-references in the background, much as Onshape changed what people expect of 3D CAD.

It is built for the person most electrical CAD serves badly: the **lone electrical designer**, or a small team of two
or three, with no CAD administrator and no time for setup. It is not a copy of a general drafting program, and it does
not try to replace the large enterprise tools that big teams run on a server.

## Principles

- **Infer, don't ask.** No database tables, project setup or library administration before drawing. Relationships come
  from what you draw.
- **Every inference is visible and can be overridden.** If you can't see what the software decided, you can't trust it.
- **Late binding.** Draw a generic "24 V PSU" or "7-core cable" now; choose the real part later.
- **The document is the truth.** A project is one file holding the record of your actions. Everything else is derived
  from it.
- **Local-first.** It works fully offline. Your file, on your machine.
- **Prove it for the user.** An old convention stays only if it makes the designer's day easier.
- **Classic 2D CAD feel.** Crisp vectors and a quiet, utilitarian interface.
- **Checks bring attention; they never stop the drawing.** There are always edge cases, and the engineer decides. Every check
  can be turned off in the settings, and any one finding can be ignored where it is meant. A new check is built with both.

## What it fixes

| Pain in today's electrical CAD | How ECAD handles it |
| --- | --- |
| Cross-references tied to page and column coordinates break when pages are renumbered | **Identity by tag.** `-K01` anywhere is the same device; a cross-reference is a live field, and hovering it previews the target page |
| Wires and cables managed apart; cable cores assigned one by one | **The cable slash.** A slash across wires makes a cable, cores in order, across pages |
| Project databases, server sync, locked projects and many sidecar files | **One file per project.** Every action is recorded in it and readable in the inspector; email it and it opens anywhere |
| Parts and symbols must exist before you can draw | **Draw first, choose the part later.** A drawn box with connection points is a provisional type until you pick a real part |

## The cable idea

The clearest picture of the whole approach:

1. Draw a handful of parallel wires between two devices.
2. Draw a slash across them: a cable is inferred, its cores numbered in order and its spares tracked.
3. Switch the view between **traditional** (every core drawn as its own wire, the cable shown by the slash) and **fan**
   (the cores merge into one cable line that fans out at each end).

Both views come from the same data, so switching is instant and nothing is redrawn by hand. The steps are in
[Cables](../user/cables.md).

## Lessons borrowed

From Onshape's published design: store only the user's changes and derive everything else, reference every item by a
stable internal ID, and make undo append the inverse change rather than rewrite history. How ECAD applies them is in
[Architecture](../developer/architecture.md) and the [file format](../reference/file-format.md).

## On purpose out of scope

Hazardous-area design, functional-safety calculations, 3D modelling inside ECAD (a 3D program can build the panel from
ECAD's export) and automatic wire routing. What is planned instead is in the [roadmap](../roadmap.md).
