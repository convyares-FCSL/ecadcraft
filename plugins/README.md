# Plugins for other programs

Plugins that ECAD ships for other programs. Each folder is its own Cargo workspace, outside ECAD's: the ECAD
workspace never builds them or depends on them, and they use no ECAD crate. What passes between ECAD and the
other program is a file format of ECAD's own, described in `docs/reference/`.

| Folder | For | Contract |
| --- | --- | --- |
| [`solidcraft/`](solidcraft/README.md) | SolidCraft (3D): brings the devices of an ECAD panel into the design of its cabinet as data, links each to its part, and exports the panel back as it stands there | [Panel exchange file](../docs/reference/panel-exchange.md), [panel drawing file](../docs/reference/panel-drawing.md) |

A check of its own on GitHub builds and checks the SolidCraft plugin when it changes; its end-to-end tests need SolidCraft
and are run by hand. Each folder's README says how to build, check and test it.
