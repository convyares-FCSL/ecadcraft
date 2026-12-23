## Devices

- A command that takes a device now finds it by any tag ECAD prints for it, not only its own tag or ID: a card
  named by its slot (`-N01 Slot03`, as `plcracks` lists it) and a sub-part (`-B07 X01`) work in `placefootprint`,
  `place`, the PLC commands and the rest. See [Devices](../devices.md#tags).
- Every command that took a device or a connection point by its ID alone takes its printed name too, in lists as well:
  `setprop {"device": "-B07 X01", …}`, `connectpoints {"from": "-K01:A1", "to": "-X01:3"}`. A connector on its device,
  its halves and its pins are found by name, and so is a tag with its function and location in front.
