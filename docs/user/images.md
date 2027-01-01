# Images

A logo, a photo of a device, a nameplate, a switch setting. The project keeps its own copy of each picture, so it opens the same anywhere, and the
file it came from is not needed again.

| To | Do this |
| --- | --- |
| Add a picture to the project | **Library ▸ Images ▸ Add image**: a PNG or JPEG |
| Put one on a page | [On a page](#on-a-page) |
| Show one with a device | [On a device](#on-a-device) |
| Give the project its logo | [As a logo](#as-a-logo) |

## On a page

1. Press **Image** on the Draw ribbon, or pick one in **Library ▸ Images** and press **Place**. The picture follows the pointer.
2. While it does: `R` turns it a quarter, `N` takes the next image, and a name takes that one.
3. Click to put it down. Esc stops.

Click it to pick it. Drag its middle to move it, or a corner to make it larger or smaller; hold Shift to stretch it. Rotate (**R**), copy, paste and
Delete work as for a symbol. The panel at the right has its size and place, and **Show in Library**.

- **It never hides wiring:** a picture lies under lines, wires, symbols and texts, and a click takes the symbol that lies on it.
- **Its first size** is the one it prints sharp at (150 dots per inch), at most half the sheet.
- **In print** it keeps its own colours, in a black print too. A DXF holds no images; the export says which pages had one.

## On a device

Choose **Add ▸ Images** under the sections of its Properties, then **Add an image**. **Remove** takes it off the device and leaves it in the project.

## As a logo

1. Add the logo's PNG or JPEG in **Library ▸ Images**.
2. Choose it in **Settings ▸ Project ▸ Logo**. **None** takes it away.

It is on the cover, at the top left, and in the logo box of every page's title block, as large as fits with its shape kept. A new project has none, and
the box stays empty.

- **Logo in Black** is another picture that stands in its place when you print in Black. Without one the logo prints in grey.
- **Company logo** is there when the project has a [standard of your company](styles.md#standards-a-house-style). A project with no logo of its own
  shows it; choose **Company's** to go back to it. **Copy from project…** of a standard does not bring the logo along: add the picture and choose it.

**A second logo,** such as the customer's, goes in a title block of your own: draw a box with the **Logo** tool, or pick a logo and press
**Replace…**, and choose the file ([Title blocks](pages.md#title-blocks)). A box with a picture of its own does not show the project's logo.

## The list

**Library ▸ Images** has a row for each: its **Name**, **Pixels**, room **In the file**, **State** when it is missing or damaged, and where it is
**Used by**.

- **Rename:** double-click the name.
- **Replace** gives it another picture, everywhere it is used. The name stays.
- **Remove** takes it out of the project, and off the pages, devices and title blocks that use it. ECAD says which, and **Undo** brings all of it
  back.
- **Go to** shows the page or the device that uses it.
- **Clean up** takes out of the file the pictures that nothing needs, and says how much it freed.

The same picture added twice is stored once.

## Size, and what the camera wrote

A picture is made smaller when you add it: 2000 pixels at most on its longest side, which prints sharp at a third of a metre. It is turned the right
way up, and what the camera wrote in it (place, time, device) is left out. A photo is kept as JPEG; line art, and anything see-through, as PNG. It
never takes more room than the file it came from.

Tick **Keep original** to keep the file exactly as it is. What the camera wrote then stays in it, and goes wherever the project goes.

A file over 64 MB, or a picture over 100 million pixels, is refused.

## What Clean up can remove

Only what no step of the project needs. A picture stays while a page, a device, a branch, an issued revision, or a step that Undo or
[History](history.md) can show has it. So one that was once in the project stays in the file after **Remove**: an earlier state still shows it.

The file keeps its size and uses the freed room for later work. **Save As** makes a smaller copy.

## Missing or damaged pictures

The project opens as usual. The page shows a plain frame with the image's name, and [Checks](checks.md) names it. **Replace** with the picture puts it
right.

When the damage would keep ECAD from writing to the file at all, the project opens read-only and the message names the picture ([A damaged
file](projects.md#a-damaged-file)): **Save As** first, then **Replace** in the new file.

What can be typed is in [Commands and scripts](scripts.md#images-and-background-drawings).
