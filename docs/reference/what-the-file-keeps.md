# What a project file holds, and what we keep

One `.ecadproj` file holds one project. This page says what is in it, and what a later ECADCraft does with a file you have now. How it is
stored is in [the file format](file-format.md).

## What we mean to keep

| | While ECADCraft is a beta (before 1.0.0) | From 1.0.0 |
| --- | --- | --- |
| A file from the first public release on opens in every later version | our aim | a promise |
| Nothing in it is lost when it is brought up to date | our aim | a promise |
| The file as it was is kept beside the new one | always | always |
| A file ECADCraft cannot read is never changed | always | always |
| An older ECADCraft opens a file a newer one saved | only when the file version is the same | only when the file version is the same |

- **An aim is not a promise.** Until 1.0.0 we may have to change the file in a way that an older project does not come through. We would say so in
  [What's new](../user/whats-new/README.md), with what to do. So keep your own copy of work that matters, and a PDF of each release.
- **A project from before the first public release** does not open. Only the version that saved it opens it.
- **A newer file is refused,** not shown without the parts an older program does not know: a drawing with something missing can be wired wrong.

## What is in it

- **The drawing:** pages and folders, symbols, wires, text, panel layouts, background drawings and pictures, with the pictures themselves.
- **The electrical project:** devices with their tags, parts and ratings, connection points, nets and wire numbers, cables and cores, terminal
  strips, connectors, PLC slots, locations and functions, and loose parts.
- **How it looks and what it checks:** the project's own copy of its libraries and standard, its title blocks, its settings, and the checks you switched off or
  set aside.
- **Its whole history:** every step with its author and time, checkpoints, branches, merges and issued revisions.

Lists, the BOM, cross-references and checks are worked out from these each time, and are not stored. So a later version can show a list another way, or
find something new to check, in a project that has not changed.

## What is not in it

- Your own settings of the program, the layout of its window and its language.
- Your library files: a project has its own copy of what it uses.
- The last changes, for a few seconds: they are in the recovery journal beside the file ([Saving](../user/saving.md)).

## How the file may change

- **Each file says its version.** The number moves at most once in a release, and only when what is stored changes.
- **A change adds.** From the first public release on, a new kind of thing gets a new name in the file. What a name means today it goes on meaning.
- **When something has to be stored another way,** a step that turns the old form into the new one comes with it, and is kept for good. Your file goes through the steps
  one after the other.
- **A file of each release is kept** and opened by every version after it, and what is in it is compared.
- **Not settled yet:** how branches and merges are stored (FIL-55 on the [roadmap](../roadmap.md)), and how several people would work on one project (FIL-63). They follow the same
  rules: a file with branches is brought up to date like any other.
- **Other files** have their own version and are not covered here: a [library](../user/library.md) `.ecadlib`, the
  [panel exchange file](panel-exchange.md) and the recovery journal, which goes with the project file it belongs to.
