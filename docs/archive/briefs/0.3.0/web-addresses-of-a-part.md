Historical record (2026-12-25). Not current; see [user/devices.md](../../../user/devices.md), [reference/fields.md](../../../reference/fields.md).

# Two web addresses for a part, and ratings a device takes

Roadmap rows: DEV-73, DEV-74.

DEV-73 (owner's wish): every part has two web addresses, kept in the one part line (`PartLine` in ecad-model), so devices, accessories, enclosures, rails, cables, consumables and the wire,
cable, terminal, gland and other types that hold a part line all get them at once:
 - **Datasheet**: the manufacturer's page or document. **Link**: the company's own place, such as SharePoint. Only the address is kept, never the document.
 - In Properties and in the type panels they stand with the other part fields, each with a small button that opens it in the person's browser. In the Devices, Cables and BOM lists they
   are columns, off until ticked, and the row's menu has "Open datasheet" and "Open link" (greyed never: absent when there is none). A device or cable takes its type's where its own is blank, as
   its other part fields do, and shows where it came from in the same way.
 - `http://` and `https://` only; anything else is refused as it is typed, in plain words. Checked again when opened, since a file may come from somebody else.
 - Opened by a person's click only. No command opens an address, so no agent can. An agent may read and set the two fields as it does other part fields.
 - Two people's edits merge as the other part fields do. CSV and the BOM's CSV carry them when the column is on.
 - Look first for how the app opens a browser or folder today and for a crate already in the lock file that does it; a new dependency needs a licence on the list and a yes.
 - docs/reference/fields.md, the guide for devices, and the file reference say it.
DEV-74: a device offers only the rating fields it takes. `devices` lists 77 `rating_fields` for ten symbols and `setprop` refuses 24 of them. One table decides both, and Properties too. Shown by:
 isolator3 rating.control, pbno rating.control, psu rating.frequency / apparent_power / impedance_voltage, mcb1 rating.trip_class, current_range, class, size, residual, outputs, mpcb3 rating.current, curve, poles, voltage.
 Refusing most of these is right. Where a refused field does belong to the device by its product standard (does a three-pole motor breaker have a voltage? a supply an input frequency?),
 it is named with its reason. The test goes over every library symbol and every field offered.
