# Reference screenshots of an earlier window

Pictures that UI checks were once compared with by eye. They show a window ECAD no longer has (a menu bar, tool sets, a layer panel), so **none is a
reference for how the app looks now**. No test reads them. The owner decides whether they are retaken or removed.

The number starts the file's name; the module is in `../all/`, and its test writes a picture of the same name.

| Files | Show | Written by |
| --- | --- | --- |
| `004-*` | A cable slash: before the second click, made, and refused | `cables/slash.rs` |
| `005-*` | One cable in traditional and in fan view | `cables/view.rs` |
| `008-*` | Connection point rings, the wire's capture ring, a coil before it is placed | `canvas/mouse.rs` |
| `009-*` | Core labels, the fan and its joins, the prompt for a core label | `cables/draw.rs` |
| `010-*` | A cable reference on both pages, its hover, one that lost its other end, and the preview | `references/cables.rs` |
| `016-*` | The project panel: pages, rename, drag, folded, preview, devices, developer section, 500 pages | `pages/project_panel.rs` |

To see how one looks today, name a folder and run its module. It needs a graphics adapter; without one no picture is written.

```bash
ECAD_TESTER_SHOTS=<folder> cargo test -p ecad-app cables::slash::
```
