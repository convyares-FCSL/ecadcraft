Historical record (2026-12-27). Not current; see [user/locations.md](../../../user/locations.md), [user/devices.md](../../../user/devices.md).

# One box for a location and a function, and an outline box

Roadmap rows: DRW-14.

- **One box for a location and a function**, drawn by dragging two corners. Properties say which it is (a location, a function, or both), from the ones the project has, with a way to add one there. What stands inside the box takes its location/function as it does today for the location box; what that rule is stays as it is. Do not guess for things half inside: keep today's rule and say it in the guide.
- **Tag and Description**: a location and a function each have a Tag (`+CP1`, `=PUMP`) and a Description (Main room). The screen still says "Code" in places: it is Tag everywhere (labels, columns, messages in all three languages, commands, docs/reference/fields.md, the reference of commands). A whole-app rename: find all, do it in a commit of its own, first. The record's own key follows if it says code; there is no old-file support.
- **What a box shows**: its tag, its description or both, by a project default (Settings, by the one way defaults work) and for each box in Properties.
- **An outline box for a device or a PLC**: the frame round what belongs to one device on a page (a drive drawn in pieces, a PLC card's channels), dragged the same way, carrying the device's tag. It adds no second device: it is the same device's outline and says which device it is of; the person chooses the device. Look first at what the record already has for it.
- Four corners and edges are grips; moving a box moves the box alone unless what is inside is picked too.
