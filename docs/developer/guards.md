# Guards

What each check prevents, so you can tell a real problem from a check to update. `cargo xtask layers` runs every
source guard below in one pass and fails with one line per problem, each naming the file, the line and the fix.
It runs in `cargo xtask lint` and `cargo xtask ci`, and so at the QA gate. Each guard family is one module in
`tools/xtask/src/`, with its lists at the top; read the module doc before changing a rule.

How the guards are written:

- **Textual.** xtask reads `cargo metadata` and the sources; it has no parser. A guard skips `//` comments and
  stops at a file's trailing `#[cfg(test)]` module unless it says otherwise.
- **Lists with reasons, no counts.** Where a guard allows exceptions, each entry is a file or folder with the
  reason it may. A listed file that no longer needs its entry fails too, so a list only shrinks. Most guards
  are plain bans with no list.
- **Every rule is tested** by unit tests in `tools/xtask/src/` that feed it a deliberate violation, and by a
  test that runs it on this workspace.

## Layers

`layers.rs`. The crate map: the layer table (`TABLE`), the order inside Core (`CORE_ORDER`), what the UI kit may
use (`UIKIT_ALLOWED`), which crates may use the Canvas's view (`VIEW_OK`), and the source checks that go
with them. [`architecture.md`](architecture.md#the-layers) gives the rules in full. It prevents:

- **A crate outside the map.** A workspace member not in `TABLE` fails; a crate is under `tools/` exactly when
  it is Dev.
- **A dependency on the wrong layer.** Core using the Canvas, a UI toolkit, the UI kit, the Engine or anything
  above; a Core crate using one later in `CORE_ORDER` (a cycle); the Engine using a UI crate or
  the Canvas's view; the Canvas using another ECAD crate, or a UI toolkit outside its `view` feature; the UI kit using anything but `egui`, `epaint` and `ecad-model`;
  `ecad-mcp` using the Canvas's view. A dev-dependency is held to the layer order only: no crate depends on a layer
  above it, not even in tests.
- **A library not held to one commit.** Every git dependency in an ECAD `Cargo.toml` comes from a `storytold`
  repository and names its commit in full (`rev`), never a branch or a tag, and all of `craft-libs` is at one commit
  (`pin_guards.rs`).
- **A window where there is none.** The Engine's sources and `ecad-mcp`'s may not name the Canvas's view, because a workspace build turns the view on for every crate. `ecad-electrical`'s and
  `ecad-simulation`'s sources may name no drawing crate.
- **OS access in Core, the engine and the app.** Core crates other than `ecad-store` may not reach the file system
  (`std::fs`, and a path's own `is_file()`, `exists()`, `metadata()` and the like), environment, processes, network,
  clock or OS randomness (`CORE_OS`), or depend on a crate that finds the user's folders
  (`CORE_OS_CRATES`). A hard zero: Core stays pure data and rules, testable and portable. `ecad-app` is held to
  the same list, except the monotonic clock for UI timing (`APP_OS_OK`, `Instant::now`): the wall clock, disk
  and the rest come from the host program (`shell::host::Host`). The engine may read the environment and the clock,
  but reaches the disk only through `ecad_store::disk` (`ENGINE_DISK`, also a hard zero), which also keeps an agent to its folders
  (`ecad_store::limit`).
- **The wrong crates.** `anyhow` outside Programs, `xtask` and `ecad-bench` (a library returns its own error
  type); `tokio` outside `TOKIO_OK`, which is `ecad-opcua` alone (no async runtime beside the window's event loop); `rayon` outside `RAYON_OK`, or as
  anything but a plain dependency.
- **An OPC UA library that moves or spreads.** `async-opcua` outside `ecad-opcua`, at another version than `OPC_UA_VERSION`, with more of it than the
  client (its server too in tests), or any of its crates at another version in `Cargo.lock` (`pin_guards.rs`); and `ecad-opcua` in `ecad-desktop` in
  any way but through the feature `opcua`, off by default (`BY_FEATURE`). The licence check wants each of its crates by name.
- **Developer tools mixed into product code.** A product crate depending on a Dev crate other than optionally,
  through its own `dev` feature, off by default (`DEV_BY_DEFAULT` names the exception); a dev feature
  (`DEV_FEATURES`) read outside a crate's `dev` module (the engine's fault-injection and test-ops hooks are
  listed in `DEV_FEATURE_HOOKS`); a product source reading a file under `tools/`. See
  [`debugger.md`](debugger.md#the-developer-tool-tree).
- **A stale layer exception.** `LAYER_EXCEPTIONS` is empty; an entry that is no longer needed fails.

## The parts of `ecad-electrical`

`electrical_layers.rs`, run by `cargo xtask layers`. The ten parts of [`electrical-modules.md`](../design/electrical-modules.md): Words, Library, Equipment, Circuits,
On the sheet, Lists, Panel, Book, Checks and Commands. `PLACES` gives each folder its part, and a file its own where it differs. It prevents:

- **A file that uses a later part.** It reads every `use` and path of `ecad-electrical/src` outside tests and follows each to the file that
  defines the thing, through `pub use` too. The failure names the line, the thing and both parts. Move the thing to a file of its own part, or
  the code that uses it up.
- **A file with no part,** and a line of the table for a file or folder that is gone.

A `pub use` alone is a door and no use: whoever goes through it uses the file behind it.

**What it cannot see:** a method or field used on a value whose type the file does not name; a function handed over by its bare name that came
in through a `pub use` or a `*`; a name that a macro puts together; which of the two is meant where a module and a function have one name. What
another crate defines and one of these files hands on counts as that crate's. A border between crates sees all of it, so moving a part to a crate of its
own can still show a use the check missed.

## UI style

`ui_style.rs`, run on App and Programs sources, and on the UI kit and the canvas where a line says so. It prevents:

- **Local styling** (`LOCAL_STYLE`): colours, fonts and corner radii written in place (`Color32::from_rgb`,
  `FontId::new`, `CornerRadius`, egui's named colours, the page view's colours read directly). Colours, sizes and
  fonts come from the `ecad-widgets` tokens. A plain ban.
- **Written-in colours** (`written_colour_places`), in the UI kit and the canvas too: a colour made of plain numbers
  (`Color32::from_rgb`, `Color::hex`, `Rgb`), black, white and egui's named colours at any strength (`Color32::BLACK`,
  `from_black_alpha`), and a fade by a plain number (`gamma_multiply(0.6)`, `at_percent(18)`), so that every theme is a
  table and nothing beside it. The tables are `COLOUR_TABLES`: the `ecad-widgets` tokens, the colours the canvas starts
  with, and a drawing's own numbered colours. How strong a fade is, is a step of `ecad_widgets::tokens::fade` or a named
  `const` of the one drawing. A colour made of values something else holds passes. A plain ban.
- **Raw value controls** (`RAW_CONTROL`): `egui::TextEdit`, `egui::ComboBox` and egui's own tick boxes, in any file. Panels and dialogs
  use `ecad_widgets::control` and `ecad_widgets::prim`, so anything the person can change looks editable and a read
  value never looks like an input ([`ui-components.md`](ui-components.md)). A plain ban: a control that is missing
  is added to `ecad-widgets` and its gallery.
- **Literal sizes** (`LITERAL_SIZE`): a plain non-zero number given to `add_space`, `Stroke::new`, `vec2`,
  `Vec2::new` or `Vec2::splat`, so sizes do not drift apart panel by panel. A size with a role shared across the
  app (a gap, a row height, a control, a line weight) is a token of `ecad_widgets::tokens` (`space`, `size`,
  `line`; [`tokens.md`](../reference/tokens.md)); a size that belongs to one drawing (a glyph's points, a card's
  height) is a named `const` in its file, which the guard does not read. Comments and test modules are skipped.
  A plain ban.

## On-screen text

`ui_text.rs`, run on App and UI kit sources (`ecad-app`, `ecad-widgets`). It prevents English shown on screen
without the catalogs, which would stay English in every language ([`localization.md`](localization.md)). It
refuses:

- in the app, a string literal that reads as English (a capital-led word such as `Search`, or two words with a
  space such as `not drawn`) anywhere outside the places below: the app reads a message by its id, `tr!("area.name")`,
  so a literal handed to `i18n::t` or to `text::label` is refused too;
- in the UI kit, such a literal not handed straight to its lookup (`i18n::t`, `i18n::format`, `i18n::count`);
- a use of a `const` or `static` that holds such text, outside `text::label`, `text::format_label` or
  `text::count_label` in the app, or the UI kit's lookup. A name also given to a non-text const
  anywhere in ECAD is not read (it cannot be told apart by name), nor is a type's own const (`Rect::NOTHING`).

It does not read: `const` and `static` items themselves (their English is the key, which tests name) and `const fn`
bodies; ids and command text (no capital, no space); a value compared or looked up (`==`, a match pattern,
`starts_with(`, `get(`, `Id::new(`); a const carried in a struct field (`empty: NOTHING`), which the code that draws
the field looks up; text for agents (`json!`, `not_run(`, `failed(`; sentences an agent reads come from a typed value's `const fn`,
like the agent bridge's `Busy`); attributes, raw and byte strings, and the trailing test module.

**Error text is skipped:** a literal on a line with `Err(`, `map_err(`, `ok_or(`, `#[error(`, `write!(f`, or printing
(`println!`, `eprintln!`, `log::`) is not read. Error text is not in the catalogs yet and shows in English. Words read from a static table's fields
(an action's label) are translated where they are drawn, through `text::label`; the guard cannot follow a field. A plain ban, at zero, with no
allowlist.

**What it cannot see**, and what checks it instead: a const whose name another const shares, a caption in capitals
(`SHEET`) or a single lower-case word (`none`), a table field, and English that Core crates give the app (page
type names, property labels). The test `settings::languages::the_screens_shown_in_french_and_german_leave_no_english_message_untranslated`
opens the main screens in French and German and fails on any word drawn there, painted or a widget, that is an
English message with a translation of its own ([`localization.md`](localization.md), "Checking the screens").

## Drawn text

`drawn_text.rs`, run on `ecad-engine`, `ecad-electrical` and `ecad-simulation`. It prevents a drawn text from ignoring its style: no
literal text height (`height: 2.5`), quoted style name (`style: "…"`, `"Standard"`), style constant
(`STYLE_BOLD`, `STYLE_REGULAR`) or text-size constant (`…_TEXT_MM`, `…_HEIGHT_MM`, `LABEL_HEIGHT`…; bounds named
`MIN_` or `MAX_` are allowed). A text's height, weight, font and colour come from its `TextKind`'s style and the
TOML data. `DRAWN_TEXT_EXEMPT` lists where literal sizes belong: the styles and defaults that define them, symbol
definitions (glyphs as line art), screen-only overlays sized in pixels (`interact`, the pointer, property forms),
an imported title block's own sizes, and commands, which draw nothing.

## Typed errors

`errors.rs`. It prevents errors reported as text: no `Result<_, String>` and no `Err(format!(` in a library
crate, so a caller can tell failures apart. Programs and Dev crates are exempt (a program may return text from
`main`); no other crate has an exemption or an allowed count. The engine returns `ProjectError` and the app
`AppError`, and the engine's command files (`ENGINE_COMMAND_FILES`) return `CmdError`. `ecad-electrical` has no
bridge that turns text into a `CmdError`.

## READMEs

`readme.rs`. It prevents a crate without its card: every workspace member has a `README.md` that starts with
`# <crate name>`, has a `Layer:` line naming its layer as `TABLE` has it, and the headings `## Purpose`,
`## What it is not`, `## How it works together`, `## Contents`, `## Must not depend on`, `## Key types` and `## How to test`, in that order. Every file or folder
that `## Contents` names in backticks must exist, so the card cannot drift from the code. `README_ALLOWLIST` is
empty.

## No history in comments

`history_guards.rs`. It prevents comments and docs that say where something came from instead of what it does. It
reads every comment and every string literal (a message or a `#[doc = …]` carries history as easily; a file's own
`#[cfg(test)]` module is left out) in every `src/` of the workspace, the comments of each crate's `tests/` (their
strings are fixtures and expected words),
the `#` comments of the built-in data under
each crate's `defaults/` (`.toml`), of the libraries' `defaults.toml` and of each crate's `Cargo.toml`, and every line of the current docs (the
Markdown under `docs` outside `archive/` and `briefs/`, fenced code blocks left out). It refuses a section
mark, who decided something and when, an issue or pull request number, brief, design, lane or finding numbers, the
old requirement ids, and dates. In the source and its manifests it also refuses what a doc may say on purpose:
phrases that name the work ("this brief", "this lane's"), a citation cut short (`(brief` or `(design` with nothing
after it), a plan step tag (`(R7)`, or a comment that opens with one, `F2a:`), a product version (`0.2.3`), a pull request or scope item. In a string
literal a date, a version, a zero-padded number and a short code in brackets are values, so they are allowed
there; xtask's own strings (the guards' word lists) are not read. Such a citation goes stale with the next change,
and a reader cannot open most of them: history lives in git and in `docs/archive`. A hard zero with no
allowlist; rewrite the line to say what is true now. Domain text that looks similar is not refused: a jumper bar
lane, a jumper bar tag (`JB-10`), a PLC address (`%Q2.2`), a paper size (`(A3)`), a gland (`(M20)`), a phase (`L1:`), an invariant
or guard id (`(I23)`, `(G14)`), a number with a thousands space, a timestamp, a date in a backticked example.

It also refuses a brief in `docs/briefs/` whose `Status:` line says it is finished (done, delivered,
finished or merged): a finished brief belongs in `docs/archive/briefs/`, with its banner and its row in
the archive index.

## Tests filed and named by what they check

`test_paths.rs`. It keeps a test where its feature's code is and its name a sentence about the product. Over every
workspace member's `tests/` and the `#[test]` functions in its `src/` and `tests/`, it refuses an integration test
outside `tests/all/`, a test file or folder named for where it came from instead of its feature, an acceptance
file beside the plain file of the same feature (merge it into that file), and a test named for where it came
from: a step id (`ac3_`, `t12_`), a round of checks, a case letter (`b_`, `f_g_`), or a work-order number inside
the name. Counts are domain and pass: `fence_across_300_wires`, `n_parallel_wires…`, a three-digit number that
does not start with 0. `NOT_YET_RENAMED` lists the crates whose tests are still to be renamed, each with its
reason; a listed crate whose tests pass the guard fails until it leaves the list.

## Engine rule functions

`engine_guards.rs`. It keeps `ecad-engine` an adapter, so rules do not creep back into it. It counts the engine's
**rule functions**: functions whose inputs are all Core or standard types, at least one a type a Core crate
declares (the document, an id, a point), and that return something that is not an engine type. Such a function
needs nothing the engine has, so it belongs in a Core crate, usually `ecad-electrical`. No file may have one,
apart from:

- the areas on `EXEMPT`, each with its reason: `agent/` (the gate's answers), `generic.rs` (the generic runner's
  reply envelope, built at the edge until replies are typed), `dev/` (read-only developer views of a live session)
  and `translate/` (movement, kept beside the movement code);
- the functions on `ADAPTERS`: thin wrappers over something only the engine has (the canvas's fonts, the DXF reader,
  the local time zone, the live ledger), which the textual test cannot see.

Methods with a `self` receiver are not counted, and a name the guard cannot place counts as an engine type, so it
never flags what it cannot place.

## Views

`views_guards.rs`. It keeps one way into every derived view, the project's `Views`. It prevents:

- a direct full build of a view type (`ReportModels::build(`, `RefIndex::build(`, `Checks::build(`…) outside
  `Views` and the view's own module (`OWN_MODULES`; own-module files that build are listed in `OWN_BUILDS` with
  their reason);
- working views out from scratch (`.detached(`, `.report_models(`, `Detached::build(`) outside the files
  `FRESH_BUILDS` lists, each with its reason; the bench's probes (`PROBES`) time full rebuilds on purpose;
- in `ecad-electrical` and `ecad-simulation`, a match over `Effect` or `EffectKind` ending in a wildcard arm, so a new kind of effect
  needs a decision in every view's update note;
- a view note routing a property key by its prefix (`.starts_with("`): a key's meaning belongs in its
  definition.

## The person's own settings folder

`settings_guards.rs`. No test uses the settings folder of whoever runs it: work that a test leaves there is offered to that person by
the program. Only the programs look the folder up (`Settings::for_user`; `OWN_FOLDER`, each with its reason). Every crate below them
is handed its folder, and uses none when it is handed none. A test that starts `ecad-mcp` or `ecad-desktop` sets `ECAD_SETTINGS_DIR`
to a folder of its own where it starts it.

## Device kind from the symbol

`starter_guards.rs`. What kind of device something is comes from `Device.device_type`, never from the symbol that
draws it. The one way from a symbol to a kind, `Starter::device_type()`, is `pub(crate)` in `ecad-electrical`, so
the compiler keeps other crates from asking. Inside `ecad-electrical` the guard keeps the calls to the places that
make a definition or a device (`SEED_FILES`, each with its reason): the kind is seeded from the symbol once and
stored from then on. Looking a symbol up for a drawing question is not checked. What a built-in symbol says where the
stored drawing leaves it open (how a push button works) another crate gets as plain data from `symbols::built_in`.

## A wire is called by the number it shows

`wire_name_guards.rs`. The number stored on a wire may not be the one it shows: a net that two numbers meet on shows one of them, and a
wire drawn onto a numbered net may have none stored. What a wire is called is asked of `wires/words.rs` in `ecad-electrical`, and its
number of `wiring::wire_number`. Above `ecad-model` the guard refuses a read of the stored number (`number_text()`, `own_number(`) in any
file that is not on `READ_STORED`, each with its reason. The developer views (`dev/`) show what is stored and are not read.

## Every default has a reader

`defaults_guards.rs`. A default shows in Settings, so one that nothing reads is a setting that does nothing, and the compiler cannot
tell: the registry lists every default, and the functions that hand one out are `pub`. The guard names each default (its key) that
no code reads. It follows a default through the functions and tables of `src/defaults/` that name it, those a macro writes included,
until code outside uses one; the registry's lists, `use` lines, `NAME.key` and the pages that only show it (`ONLY_SHOWS`) are no
readers. A key of `library/iso/defaults.toml` or `library/base/defaults.toml` declared in a way the guard does not know fails too, so a new way of declaring cannot pass
unseen: teach the guard that way. To put a failure right, read the default where it applies, or take it out.

## No unsafe code

`unsafe_guards.rs`, over every Rust file the repository tracks, the plugins' included. It fails on
an allowance of the `unsafe_code` lint, an unsafe attribute, or `unsafe` opening a block, function, impl, trait or
extern block, outside `//` comments. Two files are exempt, each by its full path (`ALLOWED`):

- `plugins/solidcraft/plugin/src/bindings.rs`: the Component Model glue wit-bindgen generates for the SolidCraft plugin, with no
  hand-written code, in a crate outside ECAD's workspace;
- `crates/twincat-ads/src/dll.rs`: the calls into the library TwinCAT installs. Any other file of that crate is refused.

ECAD's own workspace forbids `unsafe_code` as well, so the compiler refuses it there first. `twincat-ads` has lints of its own that deny it,
and deny an `unsafe` block without its reason.

## One ending for project files

`ending_guards.rs`, over every text file git tracks, the plugins' included. A project file ends in `.ecadproj`, held in
`ecad_file::binding::ENDING`; it fails on a file or a line that names one by the bare program name after a dot. The history
(`docs/archive/`, `docs/briefs/`) is left out, and `OTHER_USES` lists the few names with the same letters that are no file.

## The typed object model

`types_guards.rs`, run on the product crates. Each is a plain ban, so values stay typed:

- boolean words (`"yes"`, `"on"`, `"true"`…) compared or matched: read them with `ecad_model::words::flag`;
- hand-written digit checks (`.all(…is_ascii_digit…)`): use the `words` readers;
- angle conversions (`.to_radians()`, `.to_degrees()`) in Core or the Engine outside `units.rs`: convert with the
  `Degrees` and `Radians` types;
- a style catalogue or role held as text: hold the typed value;
- word lists written as `Kind::Choice(&[…])`: declare a `word_enum!`;
- `.word() == "…"` comparisons: compare the typed value;
- catch-all words or bodies (`Unknown(`, `Stored<`, `Raw`): an unknown word is a read error;
- `String` or `&str` fields in stored structs: store a `Text<N>`, `LongText<N>` or a typed value (a built-in
  value written in the code is `ecad_model::text!(Type, "literal")`, checked when the program is built);
- hidden-character checks outside `words.rs`: use `ecad_model::text::Text<N>`;
- a user field with its number written out (`User3`, `user_3`, `UserFieldNo::Three`): all of them come from the one table,
  `ecad-model/src/objects/user_table.rs`, through `UserFieldNo::ALL` and the `User` variant of an enum that starts with
  `#[user_fields(…)]`. Tests may write them out;
- ISO's own symbol taken where a project may have another for the key: ask `symbols::drawn`. Where ISO's own is meant, such as bringing its copies up
  to date, the file is in `ISOS_OWN` with the reason.

The word rules are written out in one file, `ecad-model/src/naming/words.rs`.

## Licences

`licences.rs`, run by itself with `cargo xtask licences`, and by `lint` and `ci`; not by `layers`. The list is
`licenses/allowed.json`. It prevents:

- **A package under a licence we have not accepted.** Every package resolved for Linux (x86-64 and Arm) and Windows is
  checked: those in `ecad-desktop` and `ecad-mcp`, and, listed apart, those that only build or test. `A OR B` needs
  one allowed licence, `A AND B` both, and `A WITH B` stands on the list under that whole name. A package that
  declares no licence, or one that is not on the list, fails, with the shortest way it is brought in.
- **GPL, LGPL or AGPL.** Never accepted, also not by a line in the list; `MIT OR GPL-3.0-only` is fine, as MIT is the choice.
- **Another loader in an AppImage.** The loader (type2-runtime) is a separate program in front of ours and holds libfuse, which is under the LGPL: the
  one thing of that family that is given out. `licenses/appimage-runtime-20251108/holds.json` says what it holds, with the texts and the owner's yes.
  Only libfuse may be under the LGPL there, and `cargo xtask package` refuses a loader with another SHA-256, so a newer one has its texts read again.
- **An exception nobody decided.** An exception is for one package and its named licences, with the reason and
  whether the owner agreed: `waiting` or `yes`. One that waits does not fail the check; each run prints it.
- **A package without its licence text.** Each package in the programs brings its text in its own folder or, when it comes from git, in its
  repository's. One that brings none has the text from its author's repository in a folder of `licenses/`, named under `texts` in the list for that
  version, so that an update asks for it again. OPC UA counts as in the programs here.
- **A GPL, LGPL or AGPL text given out by mistake.** Such a text in a package fails, unless the list names it under `left_out` with the reason: the
  package is also under another licence, and that is the one used.
- **A list longer than it needs to be.** A licence, an exception, a text by hand or a file left out that no package needs fails.
- **A copied thing without its notice.** Each row of `ATTRIBUTION.md` for another author's work names its licence text or
  notice, and that file is there. CC0 asks for none.

It works without the network and stops when a package of another platform is not on the machine: `cargo fetch
--locked` brings them, and `lint` runs that first. Features are taken together for the whole workspace, so a package
that only a tool's features turn on can be counted in the programs. The texts are written to one file by `cargo xtask release`
([`build.md`](build.md#profiles)). The SolidCraft plugin is a workspace of its own
(`plugins/solidcraft`): `cargo xtask release-plugin` holds the packages compiled into it to the same rules, and `cargo xtask licences` does not read them.

## What the compiler and clippy enforce

- **Visibility.** `[workspace.lints.rust]` denies `unreachable_pub`, `private_interfaces` and `private_bounds`.
  `pub(crate)` is the default for items and modules; `pub` only where another crate (its integration tests and
  doc examples included) uses it. A `pub` item nothing outside the crate can reach fails to compile.
- **No `unsafe`:** `unsafe_code = "forbid"`; `"deny"` in `twincat-ads`, for its one module.
- **Never crash.** Every production crate root denies `clippy::unwrap_used`, `expect_used`, `panic`,
  `unimplemented`, `todo` and `unreachable`; `clippy.toml` allows them in tests only. Clippy runs with
  `-D warnings`, so a warning fails too. `ecad-file` and `ecad-electrical`'s `devices/ratings/` also deny
  `clippy::indexing_slicing` (file bytes and rating text are hostile).
- Every crate manifest has `[lints] workspace = true`, but that of `twincat-ads`, which repeats the workspace's.

## Tests that guard the docs and the data

- **Doc-sync tests.** The token tables in [`../reference/tokens.md`](../reference/tokens.md) and the constants must
  agree: every row names a constant and shows its value, and every constant has a row.
  `ecad-widgets`' `tokens::doc_sync` checks the part from `# Tokens` to the next top-level heading (the screen
  tokens); `ecad-model`'s `palette::doc_sync` checks the part from `# Drawing style` to the next (the canvas
  palette). Both read the file with `include_str!`, so moving or renaming it is a compile error, and renaming
  either heading, or adding a top-level heading inside one, changes what is checked.
- **No default rating.** `symbols::catalogue_api::prefixes_are_registered_defaults` in `ecad-engine` checks that
  no registry entry is a default rating value: no key names a device group together with one of that group's
  rating field words (`motor.current`, `rating.motor.voltage`). A device's rating is the person's to enter.
- **Every generic edit command has an agent row.** `generic_commands_contracts::every_generic_edit_command_has_a_row`
  in `ecad-mcp` ([`commands.md`](commands.md#adding-a-generic-command)).
- **Every command is findable.** `commands::actions::every_ecad_command_is_in_an_action_or_programmatic_only` and
  `every_action_runs_a_registered_command` in `ecad-app`.
- **The file format is pinned.** The golden file in `ecad-file` pins the record format with a hash: any format
  change fails until the pin is renewed, at the version `ecad_file::SCHEMA_VERSION` has for this release ([`../reference/file-format.md`](../reference/file-format.md)).
