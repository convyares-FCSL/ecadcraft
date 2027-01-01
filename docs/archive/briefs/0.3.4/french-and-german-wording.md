Historical record (2026-12-31). Not current; see [reference/translation-glossary.md](../../../reference/translation-glossary.md), [developer/localization.md](../../../developer/localization.md).

# The French and German wording

1. The improved wording, made beside this release, is joined with it.
2. Conflicts in de.json, fr.json and the pending files: keep the text that fits the NEWEST English; where both fit, theirs. The words are those of `docs/reference/translation-glossary.md` (folio, localisation, Betriebsmittel, Einbauort, Strg). Merge message by message with a small script, never whole file against whole file: no key of either side is lost, and none that the program no longer uses comes back.
3. `crates/ecad-app/tests/all/settings/topics.rs` stays deleted; if their change tested something still true, put it where the topics are tested now. What's new lines go in a loose file of `docs/user/whats-new/` (0.3.4), not in a released folder.
4. After the merge: every fr and de text added in 0.3.4 (`git diff origin/dev...HEAD` on the locales) read against the glossary, and mended where it uses another word or misses an accent, a unit or a placeholder. Meaning first: a technician reads it. Where a term is in doubt, the plainer one stays.
5. Two English slips, in all three languages where they apply: "a AI slot", "a AO slot", "a IO-Link slot" -> "an ..." (the PLC labels page of Settings: mind that "a DI slot" stays "a"); and "Warn when a supply is loaded to" shows its % after the value (`settings.line.supply_warning`).
