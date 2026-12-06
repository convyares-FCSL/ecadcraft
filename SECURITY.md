# Security policy

## Reporting a vulnerability

Please report it privately through GitHub's
[private vulnerability reporting](https://github.com/convyares-FCSL/ecadcraft/security/advisories/new) on this repository,
never in a public issue, discussion or pull request. Say which version or commit you ran, on which platform, and how to
reproduce it. A small sample file helps, as long as it holds nothing private or confidential.

## What it covers

ECADCraft: the `ecad/` directory and the changes to the CADCraft engine listed in
[`ecad/UPSTREAM-PATCHES.md`](ecad/UPSTREAM-PATCHES.md). A problem in the CADCraft engine itself is welcome here too; we pass
it on to the CADCraft project privately once we have confirmed it affects ECADCraft.

ECADCraft treats these as untrusted, and a way past them is a vulnerability:

- **Project files.** Opening an `.ecad` file, or a file made elsewhere, must not run code, write outside the paths you
  chose, or crash the app. A damaged or hostile file opens read-only at what verifies, or is refused.
- **Files ECAD reads in.** A DXF placed from a 3D program, its drawing map, a panel exchange file, a CSV import, a title
  block or a logo must not do any of the above either.
- **Agent access.** The control port listens on loopback only, only while agent access is on, and needs the session token
  from an owner-only file on every request. An agent connected through `ecad-mcp` is held to the access you chose (read
  only, or read and change) and to its own undo. Getting past either is a vulnerability.
- **The recovery journal and saved files.** Another account on the machine must not be able to read your unsaved work or
  redirect a write through it.

Crashes and panics on ordinary input are bugs: report them as [issues](https://github.com/convyares-FCSL/ecadcraft/issues).

## What to expect

ECADCraft is pre-alpha and maintained in spare time, so there is no fixed response time. We aim to acknowledge a report
within a week, agree a fix and a disclosure date with you, and credit you in the advisory unless you prefer not to be
named. Only the latest code on `dev` and the latest release get fixes.

