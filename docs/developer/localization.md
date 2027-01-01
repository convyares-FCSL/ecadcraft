# Localization

How ECAD's on-screen text is translated: the catalogs, the `tr!` macro, pending files and the review sheet.
The interface language itself is chosen in Settings ▸ Look (see `docs/user/projects.md`).

## Messages and catalogs

Every message has a stable id, dotted and grouped by area: `settings.appearance.language`,
`devices.panel.title`, `cmd.<command id>` for a command's label, `prompt.<tool>.<step>` for a tool prompt.
The catalogs live in `crates/ecad-app/locales/`:

| File | Holds |
| --- | --- |
| `en.json` | The source: id → English. Every id is here. |
| `fr.json`, `de.json` | id → translation. A missing one shows in English. |
| `fr.status.json`, `de.status.json` | Only what a person has said of a translation, per id: `status` (`checked`, or `draft` with a note), their `note`, and `en`, the English they read. A translation with no entry is a draft. A checked one whose English has changed since shows as stale. |
| `pending/*.json` | New messages from one pull request, `{locale: {id: text}}`. |
| `rekey-map.json` | The English each id was made from by the re-key tool, so a re-run gives the same text the same id, and English-keyed reads know which id to take when two share a text. |

A message is a text with `{placeholders}`, or a plural, `{"one": "{n} page", "other": "{n} pages"}`, whose
form is picked by the language's plural rule (French uses "one" for 0 and 1, German for 1 only).

## Reading a message in code

- `tr!("area.name")` gives the message in the language shown. `tr!("pages.count", n = pages.len())` fills
  placeholders, as `name = value` pairs. The macro (crate `ecad-text-macros`) reads `en.json` and the
  pending files while `ecad-app` compiles: an unknown id, a missing or extra placeholder, or a plural without
  `n` stops the build at the call, naming the nearest id.
- `ecad_app::text::by_id(id)` reads a message whose id is built at run time (a table row). The catalog tests
  check those ids.
- `ecad_app::text::label(english)` reads English held in a `const` or a table field that tests name: its id
  is found by its English in `en.json` (`format_label` and `count_label` likewise). Where two ids share
  an English text (a word with two meanings), `rekey-map.json` says which one English-keyed reads take.
- `en!("area.name")` gives a message's English as a string literal, its id checked as `tr!` checks it: for English
  kept as data and translated where it is shown, such as a table's column titles (the table reads them in the
  language shown each time it draws).
- ECAD's words that the page view draws (tool prompts, command labels) are looked up by their
  English through the page view's overlay hook (`text::install`), so they follow the language without changing the
  engine.
  A command's label is a message `cmd.<command id>` (a test lists any that are missing); a new command
  adds its label to a pending file.

The language is set around each frame (`text::scope`), for ECAD's text and the page view's lookup together.

## Why the macro is a crate of its own

Checking ids at build time is what makes a typo a build error instead of a word that silently shows its id.
That check needs a procedural macro, and a procedural macro must live in a crate of its own, so `tr!` is in
`ecad-text-macros`, in the **Macro** layer (`architecture.md`). The layer keeps it small and apart: it depends
on no workspace crate and only on `proc-macro2`, `quote`, `syn` and `serde_json`, and only crates that call
`tr!` depend on it. `cargo xtask layers` checks both.

A procedural macro is not told when a file it read changes. `ecad-app` tracks the catalog itself: its
`build.rs` names `locales/` with `rerun-if-changed`, so editing
`en.json` or a pending file rebuilds `ecad-app` and checks every `tr!` again. The catalogs themselves are read in
`ecad-electrical` (`language::catalog`), which prints with them too, so its `build.rs` names `locales/` as well. The macro crate's doctests show a
good call compiling and a bad id or placeholder failing to compile.

## Adding or changing a message

1. **New message:** add it to a pending file of your own, named after your branch:
   `locales/pending/<branch>.json`, `{"en": {"area.name": "English"}, "fr": {…}, "de": {…}}`, in all three languages: a
   test lists the messages with no French or German. A translation arrives as a draft. Parallel pull requests never edit the same file, so they never conflict.
2. **Changed English:** edit `en.json` directly. The translations a person has checked become stale and show in the report.
3. On `dev`, someone runs `cargo xtask i18n fold-pending` by hand. It moves pending messages into the
   catalogs (translations as drafts) and deletes the files. Never in a pull request, and CI never runs it.

A person checks the drafts in the review sheet.

## The re-key tool

`cargo xtask i18n rekey [--dry-run]` turns English-keyed lookups into ids. In `ecad-app`, a lookup handed a
literal (`i18n::t("Search")`, `i18n::format("Page {n}", &[…])`, `i18n::count(n, "{n} page", "{n} pages")`)
becomes `tr!`; one handed a const or a field becomes `text::label` (or `format_label`, `count_label`). English
kept as data (consts, `label: "…"` fields, the UI kit's own lookups, tool prompts) gets an id in `en.json`
without a code change. An id is the file's area and a slug of the English (`cables.editor.add_core`); one
English text has one id. Run it again after merging work that still looks text up by English: only the new
text changes. Each run is its own commit.

## Checking the screens

Headless tests in `ecad-app` (`settings::languages`) draw the app in French and German:

- one opens the frame, every tool strip flyout, the Project menu, New page and every Settings section,
  and fails on any word drawn there (a widget's name or painted text) that is an English message with a
  translation of its own. A new screen with words that skip `tr!` or `text::label` shows up here, whatever the
  guard could see;
- one opens Project ▸ Reports on the demo project and does the same for the report list, each report's preview
  and its right panel, and also fails on a preview column heading with no message at all (the CSV keeps the
  English headings; only the screen translates them);
- one opens every workspace and tab on the demo project, the left panels and the right panel for a device of each
  tag prefix, in English and in the language, and fails on any word that is the same in both and is not the
  project's own data (names, descriptions, built-in style and frame names), a number or a word the language
  shares (`SAME_IN`). Nothing else is excused: a sentence Core writes is a [`Sentence`](#a-sentence-is-data), so it
  reaches the screen through the catalog;
- one checks that every label in the tool strip and the inspector's rail fits inside it and clear of a flyout's
  corner mark, and one that the Book's foot shows every button whole.

`settings::catalogs` checks every translation form by form against its English: the same placeholders (the
form for one may leave `{n}` out), the same number of plural forms, and no brace left open or stray, so a
broken placeholder cannot reach the screen as typed text.

A check kind's words are message `checks.kind.<its name>` (`ecad_app::checks::kind_words`; a catalog test keeps
each one's English equal to `Kind::words`), and a row shows them unless it says a sentence of its own
(`Check::own_sentence`, a [`Sentence`](#a-sentence-is-data)). A History step's label is the English
its command recorded, shown through `text::label`, so a label with a message of its own is translated.

## A sentence is data

A **sentence** is what a Checks row says of its own (`-X10's halves differ: …`, `+CP1 makes 12 W; it can lose 9 W`),
and any other sentence Core builds from values (an open core, what uses a list entry). It is
`ecad_electrical::checks::Sentence`: an English **template** with `{name}` placeholders, and the **values** each
stands for, typed by what they are:

| Fill | Holds | Shown |
| --- | --- | --- |
| `Text` | a tag, net, wire, place or any text the author wrote or Core made from names | as it is, never translated |
| `Number` | a number with at most so many decimals | as digits |
| `Word` / `Words` | an English word of the catalog (`the door`, `line-to-line`), or a list of them | translated |
| `Said` / `Saids` | a phrase that is a sentence of its own (`Rail 2`), or a list of them | through its own message |

A check builds it where it finds the problem: `Sentence::new("{who} has no rating").with("who", tag)`. The template is
written as a string literal right there, so a reader sees the English; where the English differs by count or
case (`1 device has…`, `3 devices have…`) there is one template for each, chosen by the code, never a word
patched into the middle of a sentence. `Check.said` holds it (`Sentence::subject(name)` for a row that only names
its net, wire or point); `Check::which()` and `Display` give the English for CSV, the agent and refusals. Nothing
of it is stored in the `.ecadproj`: it is built when the check is and rendered when shown.

The template is also the **catalog key**. `ecad_app::text::said(&sentence)` finds the message with that English
(`checks.which.*`, or the one message that carries the same text) and fills it from the values, so a translation can
reorder the placeholders. With no message the sentence reads in English, and a test fails first:
`settings::sentences` reads every `Sentence::new("…")`, `Fill::Word("…")` and `.say("…")` literal in `ecad-electrical`,
`ecad-simulation` and `ecad-engine` and requires a message in French and German with the same placeholders. So a feature that adds a check sentence adds
its message, `{locale: {id: text}}` as always, to its pending file (id `checks.which.<what it says>`).

What is still written in English as a value: names Core derives with an English word in them (`Cable C1`, `wire`),
text a dataset or a refusal gives (a rating table's reason, a stored value's `{v:?}`), and the Properties panel's
summaries (`3 wires · 4 connection points`), which `text::sentence` still reads by pattern. Each of those goes to a
`Sentence` when it is next touched; none is stored.

English that Core crates give the app (page type names and their notes, generated page kinds, property labels,
text style names, report column headings, the full list's setting names, groups and catalogue names) and the
app's own English tables (the report list, the Shortcuts list, the agent access modes) are in `en.json` like any
other message, and the app reads them with `text::label` where it draws them. The UI kit's own words (a toggle
cell's yes and no, its accessible names) are messages too; the kit looks them up through the translator the app
installs (`ecad_widgets::i18n`). A name the person gave (a renamed page type, a project's name) has no message, so
it shows as written.

The library's own names read the same way: each built-in symbol's name (`symbols.name.*`), each group of the symbol lists and
the contact words `NO`, `NC` and `CO` (`contact.*`: French says `NF` for a normally closed contact, German `Schließer`,
`Öffner` and `Wechsler`) are messages, drawn through `text::label` in the browser, the search and the references table.
`settings::sentences::library_names_and_contact_words_are_messages_in_french_and_german` lists them; a symbol drawn in the
project keeps the name it was given. Compass letters (`.edge.n`) are stored keys, never shown.

## Room for longer words

French and German words are often longer than the English. The layout makes room rather than cut them: the tool
strip and the rail widen to their widest label in the language shown, form labels (`ecad_widgets::panel::label`)
wrap onto more lines and the row grows, a panel's header title steps down a type size when its buttons leave
less room, the Book's foot takes a second line when its buttons need one, and the Settings list's Back row
wraps beside its key cap. A strip or rail label that still does not fit its button (a window too small for the
wider bar) steps down a type size, and the strip leaves the flyout's corner mark room on both sides of a label. A
form label made of one word wider than the label column steps down a type size so it is not broken inside the
word, and a table column starts at least as wide as its heading, the last one with room for the Columns button.
Where the columns run past the table, the headings end before that button; a column cut there shows as much of its heading as fits
until the list is scrolled. In Settings the button that makes a new entry goes under the name box when it has no room beside it. A column whose
cells show the app's own words says which (`Column::words`): it starts wider by as much as they are longer than in English. A section's
heading comes before the summary beside it, which is cut first and read whole under the pointer. Don't shorten the English, and don't
abbreviate a translation to fit. `settings::languages` checks it: the Layout tab's slot names fit their column, and the
right-hand panel for a device of each tag prefix, in German and French, paints no word cut by its clip, past the panel's
edge or over another word, beyond what the English panel does too (a project's own long text); the same for a cable's
details, a panel layout item and the PLC slots of a node. A checkbox or radio label wraps onto more lines, a segmented
control takes less padding and then a smaller type, and the Rating rows' labels wrap, so none of them widens the panel.
The guard reads the selection cards one at a time (Page, Device, Symbol, Checks, each open on its own so it has the whole
column), so a word in any card is held to it, and the no-English guard reads the same cards for every scenario. The same
guard walks every page of Settings at three window widths, in English, German and French: the table toolbar (filter,
chips, Group) wraps onto a second line beside the row count and Copy as CSV, the table on Standard leaves out its Key and
Group columns in a narrow window and the detail takes a smaller share, a segmented control with a longer word shares the
row by word width, and a form label in Settings wraps. A text field is not counted: it scrolls what is typed in it. What
the Settings pages still do at a laptop's width in English (the Pages tab's lists, the Project page's numbering rows) is
on the Later list; German and French must not add to it.

What is written to a file or printed does not depend on the UI language: the CSV of a report and the Print Book PDF are the
same with an English or a German UI (`settings::languages`, which compares what each PDF page draws). The screen's headings
follow the UI language. A page and a file follow the project's **drawing language** (below).

## The drawing language

`ecad_model::Language` is the language and `ecad_electrical::language::Prints` how a project prints in it. `Language::of(doc)` reads the project's `print.language`, and whoever writes a word
on a page passes it on as a value: there is no language of the thread or the process there, so two open projects print
each in their own.

| Call | For |
| --- | --- |
| `lang.say("Qty")` | a word or a heading of ECAD's own |
| `lang.said(&Sentence::new("{n} packs of {size}")…)` | words with values in them, as a check's sentence |
| `lang.own(doc, &ENTRY)` | a setting's text: translated only while nobody set it |
| `entry.description(lang)` | a location's or function's description: the one in this language, else the first there is |
| `lang.table(table)` | a report's table on its way to a CSV: its headings and the cells that carry a `Sentence` |

A kept report row holds English beside the `Sentence` it came from, and the page or the file says the sentence; so the rows
an agent reads stay English, and text a person typed, which has no sentence, is never looked up. To print a new word,
write it through one of these and add its message in German and French.

The words come from the same catalogs as the app's. A message whose id starts with `printed.` is worded for a page, and a
page takes it before any other message with that English: "Item" over a BOM column is "Pos." there and "Element" in a
panel. The app shows such a message only where it has none of its own with that English.
`settings::sentences` requires a message for each literal, and `settings::drawing_language` prints the demo in German and
lists what is still English.

## Translations and the review sheet

| Command | Does |
| --- | --- |
| `cargo xtask i18n report [--lang fr] [--all]` | Per language: English messages, translated, draft, checked, stale, missing, and translations English no longer has. Never fails. |
| `cargo xtask i18n export --lang fr [--out PATH] [--csv]` | The review sheet: id, English, translation, status, checker comment, where it is used, what must be kept. `.xlsx` by default; `--csv` writes UTF-8 CSV with a `sep=,` line for Excel. |
| `cargo xtask i18n import --lang fr PATH [--dry-run]` | The checked sheet back in, matched on id. A row that loses a placeholder, a device tag (`-K1`), a shortcut (`Ctrl+Space`), the closing `…` or an edge space is refused and listed. |
| `cargo xtask i18n fold-pending [--dry-run]` | Folds the pending files into the catalogs (see above). |

A checker sets a row's status to `checked` when they agree with it, or leaves a comment. Every first-pass translation is a
draft until then, and the status files hold nothing of it. The words translators use are in `docs/reference/translation-glossary.md`.

## Rules for translations

- Keep `{placeholders}`, device tags and references (`-K1`, `-X01:3`, `105/B3`), shortcuts, units, file
  names, command words a person types and the options in a tool prompt's square brackets as written.
- Use the usual IEC wording in each language, in our own words. Never copy another product's
  translations, and put no values from standards' tables in a translation.
- A word with two meanings in English gets two ids, one per meaning (see the translation glossary): give
  the call sites of the second meaning a new id of their own with `tr!`.
