## Devices, parts and symbols

- Every command that took a device or a connection point by its ID alone takes its printed name too, in lists as well:
  `setprop {"device": "-B07 X01", …}`, `connectpoints {"from": "-K01:A1", "to": "-X01:3"}`. A connector on its device,
  its halves and its pins are found by name, and so is a tag with its function and location in front.
- A connector half's tag sets that half alone where a half has a value of its own: `setlocation {"device": "-X10.P", …}`
  moves the plug and leaves the socket. See [Connectors](../../connectors.md#read-and-change-it).
