Historical record (2026-12-30). Not current; see [design/lists.md](../../../design/lists.md), [user/checks.md](../../../user/checks.md), [user/devices.md](../../../user/devices.md).

# One column order, and a Checks column in every list

Roadmap rows: UI-57, CHK-43, DEV-94.

1. **UI-57.** The columns of each list start in one order: tag or item, description, manufacturer, part number, location, function, quantity, then what is special to the list, then its checks, then the page with its go-to. The order is said once (each column says which of these it is, and the list sorts them), not list by list. Terminals keeps today's order: TER-46 gives it its own. A person's own order stays theirs.
2. **DEV-94.** Devices and Parts list as the row says. A device's symbols and its place on the panel are two columns, each with the page and its go-to; **To draw** goes, and what it said (a half of a connector not drawn yet) stays findable where such things are found now: say where. Today **On page** reads `1/D5, ?` for a device that is on a panel layout: the `?` is a fault, it must be the panel's page. Where else `?` stands for a panel's page, mend it too.
3. **CHK-43.** A **Checks** column in every list whose rows are something a check can name: the worst mark of the row, its count on hover, and a click that goes to its checks as the lists that have marks do today. Drawn from the checks that are worked out already: showing it works out nothing, and an edit renews only the rows it reaches (test by counts). It sorts by severity, and can be hidden like any column. A terminal strip with two shorted terminals shows its error on the strip and on both terminals. Two lists never have a mark of their own beside this one: what marks there are today become this column.
4. Small, its own commit: `egui_extras` is still allowed for the UI kit in the layers guard and named in two developer pages, though nothing uses it: take it out there.

- Nothing new is stored in the project.
