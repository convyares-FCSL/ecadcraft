## Reports

- The BOM lists what is bought. A device, connector half, enclosure, rail, trunking run or busbar whose part names
  nothing to buy (no manufacturer, manufacturer part number, supplier or supplier part number) no longer prints a row of `?`; Checks
  lists it as **No part chosen**, with **Choose part…**. See [What the BOM lists](../reports.md#the-bom).
- A device's BOM row reads its part's own description (`partset {"description": …}`), which says what is bought,
  rather than the device's function text.
- The ruled BOM page's columns and their order are a project setting, **BOM page columns** (`bom.page.columns`), and
  the supplier part number column is headed **Supplier Part No**.
- A strip's jumper bars are counted as the bars bought: bars that meet are one run, and runs are cut from whole bars
  (two 10-way bars, not one per jumper bar).
