# A background drawing

A DXF from another program can lie on a page as a background: a machine's outline, a floor plan, a maker's drawing. It is lines and texts only: it
names no device, and Checks does not look at it.

1. Open the page. Any page takes one: a schematic, a panel layout, a generated page.
2. Press **Background**, after **Image** in Draw ▸ Annotate, and choose the DXF.

It is fitted inside the page's frame, above the title block, at the largest usual scale that fits. It lies under everything else and prints with the
page.

- **See or delete it:** with nothing selected, **Background** in the page's Properties shows the file, the **Scale**, what is not drawn, and
  **Delete**. Deleting the page takes it too.
- **When the DXF has changed,** delete the background and place the new one. The project keeps a copy, and does not read the file again.
- **Another place or scale** is typed: [Commands and scripts](scripts.md#images-and-background-drawings). It cannot be picked or moved on the page.

Each is one step of undo.

## Limits

- One to a page.
- A DXF over 16 MB, 200,000 shapes or 4,000,000 points, or one whose blocks explode to more than 2,000,000 entities, is refused.
- Hatches, images, 3D shapes and anything more than 10,000 mm from the DXF's origin are not drawn. They are counted under **Skipped**.
- The project remembers where the file was: by its path from the project's folder when it is under it, else by the whole path, which may hold your
  user name.

A panel laid out in 3D does not come back this way: [Update from 3D](panel-3d.md#update-from-3d) brings its devices, rails and cut-outs onto the
layout page.
