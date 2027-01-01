Historical record (2026-12-27). Not current; see [user/connectors.md](../../../user/connectors.md).

# A connector type of your own

Roadmap rows: SYM-3.

Parts 1 to 4 are [the connector builder](the-connector-builder.md).

1. **Save as a type**: what was built in the Connector builder (type, pin names, pin descriptions, the ticked pieces with their parts, how it is drawn) is saved under a name in the project, and stands first among the types next time, under a group of its own. Rename and delete in Settings beside the other connector settings. A saved type is a pattern copied into a connector when it is used: changing it later changes no connector already drawn, and the screen says so. Blank and Custom behave as before. Libraries across projects are 0.4.0 (SYM-4): store it so that it can move there.
2. **The default type** in Settings is picked from the list of types, not typed.
3. **Tests the last piece left out**: the pin descriptions in Properties, and the hover line.
4. The demo gets one connector with pin descriptions, so that the connector plan shows the column in use.
