# Images

A project can keep pictures: a logo, a photo of a device, a nameplate, a switch setting. They are in the project's
own file, so it opens the same anywhere, and the files they came from are not needed again.

**Library ▸ Images** lists them and says where each is used. An image can be put on pages, and linked to devices.

## On a page

- **Place** (Library ▸ Images) takes the picked image to the page shown last in Draw; **Image** on the Draw ribbon starts
  with the first image by name. The picture follows the pointer: a click puts it down, Esc stops. Typed while it
  follows: `R` turns it a quarter, `N` takes the next image, a name takes that one.
- It is at first the size it prints sharp at (150 dots per inch), and at most half the sheet.
- Click on it to pick it. Drag its middle to move it, or a corner to make it larger or smaller: it keeps its shape, and
  Shift lets it stretch. Rotate (**R**), copy, paste and Delete work as they do for a symbol; a picture turns in quarters.
- The panel on the right shows its name, its width and height, where its middle is and how it is turned. **Show in
  Library** goes to the image.

A picture lies under lines, wires, symbols and texts, so it never hides wiring. Where a symbol lies on it, a click takes
the symbol.

Pictures keep their own colours, in a print in black too. A PDF holds each image once, however often it is placed. A DXF
holds no images; the export says which pages had one.

## On a device

A device with a picture has a section **Images** in its properties: a photo, a nameplate, a switch setting. For its first,
choose **Add ▸ Images** under the sections. **Add an image** takes one the project
keeps, **Remove** takes it off the device and leaves it in the project.

## As a logo

Add the logo's PNG or JPEG in **Library ▸ Images**, then choose it in **Settings ▸ Project info ▸ Logo**. It is on the cover,
at the top left, and in the logo box of the title block on every page. It is drawn as large as fits its box and keeps its shape.
**None** takes it away.

A second logo, such as the customer's, goes in a title block of your own: draw a box with the **Logo** tool, or pick a logo and press
**Replace…**, and choose the file ([Title blocks](pages.md#title-blocks)). A logo box with a picture or drawing of its own shows that,
not the project's logo.

## The list

Each row shows the picture, its **Name**, its **Pixels**, how much it takes **In the file**, its **State** when the
picture is missing or damaged, and where it is **Used by** (pages, devices and logos). The panel on the right shows the picked
image larger, with every page and device that uses it.

- **Add image** takes a PNG or JPEG file. The new image has the file's name.
- **Rename:** double-click the name.
- **Replace** gives the picked image another picture. It changes everywhere the image is used, and the name stays.
- **Remove** takes it out of the project, and off the pages, devices and title blocks that use it. ECAD says which they were, and
  **Undo** brings all of it back.
- **Go to** shows the page or the device that uses it.
- **Clean up** takes pictures out of the file that nothing needs, and says how much it freed, or why nothing could be.

The same picture added twice is stored once.

## Size, and what the camera wrote

A picture is made smaller when it is added:

- its longest side becomes at most 2000 pixels. That prints sharp at a third of a metre wide (150 dots per inch),
  most of the width of an A3 sheet;
- a photo is kept as JPEG; line art, and anything see-through, as PNG;
- it is turned the right way up, and what the camera wrote in it (place, time, device) is left out;
- it never takes more room than the file it came from.

Tick **Keep original** to keep the file exactly as it is. What the camera wrote then stays in it too, and goes wherever
the project goes.

A file over 64 MB, or a picture over 100 million pixels, is refused.

## What Clean up can remove

A picture stays while a page, a device, a step that Undo or [History](history.md) can show, a branch or an issued
revision needs it. History keeps every step, so a picture that was once in a saved project stays in the file after
**Remove**: an earlier state still shows it. Clean up takes only what no step names.

The file keeps its size and uses the freed room for later work. **Save As** makes a smaller copy.

## Missing or damaged pictures

A project whose file has lost a picture opens as usual. The page shows a plain frame with the image's name in its
place, and [Checks](checks.md) names the image. **Replace** with the
picture puts it right.

When the damage would keep ECAD from writing to the file at all, the project opens read-only and the message names the picture
([A damaged file](projects.md#a-damaged-file)): **Save As** first, then **Replace** in the new file.

## Typed

`images` · `addimage {"path":"logo.png"}` · `renameimage` · `replaceimage` · `removeimage` · `cleanupimages`.
`placeimage {"image":"Logo","at":[60,40],"width":40}` puts an image on a page, `modifyplacedimage` and `deleteplacedimage` change and remove it, and
`deviceimages` links images to a device. `projectlogo {"image":"Logo"}` sets the project's logo, and `projectlogo {}` takes it away.
