Historical record (2026-12-30). Not current; see [developer/testing.md](../../../developer/testing.md), [developer/localization.md](../../../developer/localization.md).

# The small clean-up

Roadmap rows: TOOL-50.

The row TOOL-50 in `docs/roadmap.md`. Nothing a person sees changes.

1. **Translation status files** (`crates/ecad-app/locales/{de,fr}.status.json`) hold only what has been checked: a missing entry is a draft. Whatever reads or writes them follows, with its test.
2. **Pending words:** the files of `locales/pending/` of releases already out are folded into `en.json`, `de.json`, `fr.json`; those of lanes still building (0.3.3) stay.
3. **`ecad-electrical`** reads no file of the app: the words it needs come to it from where they belong (its own words in its own crate, or handed in), and `cargo xtask layers` keeps it so. Look first at what this costs; if it is more than half a day's work or makes the words live in two places, say so and leave it.
   It does not take the whole of `ecad-file` for two hash functions: they go to the lowest crate both may use. No hash changes: the pinned ones prove it.
4. **One set of test helpers** in `ecad-app/tests/all/common`, for what now stands in several copies (start, open, press, click, find a row, wait). Same behaviour, no test loosened, none taken out.
5. **`ecad-mcp`'s tests** build the demo once and start from copies, as the app's do (`demo_file` in `crates/ecad-app/tests/all/checks/ui.rs`). `simulation::on_the_demo::nothing_feeds_it_until_a_supply_is_said_or_assumed` builds it twice and times out on a busy machine: give the time before and after. Other test programs that build the demo again and again (look for `commands.jsonl` and `demo::`): the same.
6. **Code nothing uses** goes: what `cargo clippy` does not see because it is `pub`. Each is looked at before it goes; a public item of a library crate that only a test uses counts as unused, unless it is a test's own support.
- No new dependency. Nothing stored changes.
