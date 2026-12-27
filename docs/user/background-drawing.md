# A background drawing

A DXF from another program can lie on a page as a background: a machine's outline, a floor plan, a maker's drawing. It is lines and texts
only. It names no device, Checks does not look at it, and nothing in the project follows it.

- **Background**, after **Image** in the Draw tools (**D**, or the panel under the ribbon's **Annotate**), asks for the DXF and puts it on the page shown. Ctrl+Space finds it too. Any page takes one: a schematic, a panel
  layout, a generated page.
- It is fitted inside the page's frame, above the title block, at the largest usual scale that fits. It lies on a locked layer of its own under everything
  else, and prints with the page.
- The project keeps a copy of the DXF, so it opens the same anywhere. The file is not read again: when it has changed, delete the
  background and place the new one.
- With nothing selected, **Background** in the page's Properties shows the file, the **Scale**, what the DXF held that is not drawn, and **Delete**. Deleting the page
  takes its background with it.

Each is one undo step.

## Typed

| Command | Does |
| --- | --- |
| `underlay {"path":"C:/Drawings/Machine.dxf"}` | Places it on the page shown. `page` names another; `at` (`[x, y]`, where the drawing's bottom-left corner goes, in mm) and `scale` (`0.1` is 1:10) place it by hand. An agent gives the DXF's text as `dxf` in place of `path` |
| `modifyunderlay {"page":"<id>","at":[30,60],"scale":0.5}` | Moves it, or draws it at another scale |
| `deleteunderlay {"page":"<id>"}` | Takes it off the page |
| `underlayinfo {"page":"<id>"}` | Says where it came from, its place, its scale and what is not drawn. Records nothing |

## Limits

- One to a page.
- A DXF over 16 MB, 200,000 shapes or 4,000,000 points, or one whose blocks explode to more than 2,000,000 entities, is refused.
- Hatches, images, 3D shapes and anything more than 10,000 mm from the DXF's origin are not drawn. They are counted under **Skipped**.
- It cannot be picked or moved on the page: change its place with `modifyunderlay`.
- A file under the project's folder is remembered by its path from there; any other by the path you gave, which may hold your user name.

A panel laid out in 3D does not come back this way: [Update from 3D](panel-3d.md#update-from-3d) brings its devices, rails and cut-outs onto the
layout page.
