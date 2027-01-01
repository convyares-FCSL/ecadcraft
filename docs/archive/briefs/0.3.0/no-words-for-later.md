Historical record (2026-12-27). Not current; see [design/ui.md](../../../design/ui.md).

# No words for what comes later

Roadmap rows: UI-2.

The owner's rule, 27 December: a control that is not built is not shown; its roadmap row brings it back. A control greyed because it does not apply just now stays, with its reason.
The ribbon, Home, History, the left panels, the wheels and the title bar were done [first](no-dead-buttons.md). Now everywhere else: every text in the app that says something comes later, and what it stands on. Start from `grep -rnE "come(s)? later|not in this release|CATALOGUE_COMES|REPORTS_COME"` in crates/ecad-app (source and locales): the symbol library's filters and empty kinds (builders, parts, shared libraries, snippets, title blocks), the PLC slot's and the detail panel's catalogue controls, report details, the Publish options, Settings > Standards, Settings > later, accounts, a key to change, renumbering.
For each: (1) it is BUILT by now and only the words are old (the report generator, DXF export, wire numbers, Help are built): lead to the real thing, or drop the words; (2) it is not built: take the control and its words off, and see that a roadmap row holds it; (3) a plain information text of use to the person ("IEC") stays.
Nothing left empty or misaligned: open each screen you changed and look. Delete dead message keys in all three languages. A test: no message in the catalog says a thing comes later.
