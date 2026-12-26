## Reports

- The cable schedule prints the columns the project chooses, in its order. A location end is a column of its own, **From
  location** and **To location**, printed as the location's code and description (`+CP1 - Control panel`), and **Supplier** and
  **Supplier Part No** can be added. See [Change what a report lists](../reports.md#change-what-a-report-lists).
- **Spare** on the cable schedule is the cable's cores less the used ones, blank when its core count is unknown
  (no more `?` on every cable).
- A long description or end wraps onto more lines in its column instead of being shrunk and cut.
- A cable type's used length sums the lengths that are known and says how many cables it leaves out
  (`90 + 2 without length`), and each cable with no length is a Checks row, **Cable with no length**.
