## Reports

- The cable schedule and the cable-type list print the columns the project chooses, in its order:
  **Cable list columns** (`bom.cables.columns`) and **Cable type list columns** (`bom.cable_types.columns`), as the
  BOM page does. They replace **Cable list ends**: a location end is now a column of its own, **From location** and
  **To location**, printed as the location's code and description (`+CP1 - Control panel`). Supplier columns on the
  lists now apply to the fuse list; the cable lists take `supplier` and `supplier_part_no` as columns. See
  [Cable list columns](../reports.md#cable-list-columns).
- **Spare** on the cable schedule is the cable's cores less the used ones, blank when its core count is unknown
  (no more `?` on every cable).
- A long description or end wraps onto more lines in its column instead of being shrunk and cut.
- A cable type's used length sums the lengths that are known and says how many cables it leaves out
  (`90 + 2 without length`), and each cable with no length is a Checks row, **Cable with no length**.
