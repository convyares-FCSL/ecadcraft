# PLC tag table fixtures

Made-up tag tables in the generic CSV form, for the tests of `ecad-engine` and `ecad-app` that import and compare PLC variables. Written for this
project: no data from any PLC tool or customer.

- `P56-tags.csv`: comma-separated, UTF-8, with the header `name,address,type,comment`. Against the tests' project, `%Q2.2` is
  `Valve_In` (the project says `Valve_Inlet`), `%Q3.0` is missing, `%Q3.4` is `Spare_Out4` (a free channel), `%I8.0` is
  `Door_Sw` (no slot there), and there are 300 memory tags.
- `P56-tags-b.csv`: the same table as a spreadsheet saves it in some locales: separated by `;`, with a UTF-8 BOM and
  capitalised headers.
