Historical record (2026-12-26). Not current; see [user/panel-layout.md](../../../user/panel-layout.md), [reference/benchmarks.md](../../../reference/benchmarks.md).

# A device on a panel with pictures from 3D moves at once

Roadmap rows: PAN-35.

What a person sees: moving ONE device on a panel whose devices have pictures from 3D (500 lines a picture, Device detail On) takes 0.49 s at 150 devices and 3.4 s at 500; undo the same. Without pictures 0.02 s and 0.19 s. It grows as the square. A move of one device should cost what that device costs.

1. Measure first. 150 and 300 devices show the growth.
2. Find the cause with timers, do not guess. A likely place, not proven: `parts_on_page` in crates/ecad-engine/src/panel/draw.rs, where every device's labels are placed again against every line (`rim_of`, `over`, the inline and outside labels) though one device moved.
3. Mend it at the cause: what did not change is not worked out again, and nothing compares every device with every device or every line with every line. No new cache if the work itself can be made smaller; one way of doing it, not two.
4. The page must look the same: compare the parts (or the picture) before and after on the demo and on a panel with pictures, with labels inside, outside and placed by hand, device over device, and a door.
Target: one move at 500 devices with pictures under 0.2 s, and twice the devices not more than about twice the time.
