//! The uses of a later part inside `ecad-electrical` that are still there.

/// How many pairs of files [`ALLOWED`] has. It only goes down: whoever raises it lets the division get worse.
pub(super) const ALLOWED_PAIRS: usize = 11;

/// Each file with the files of a later part it still uses, paths under `src/`. An entry nobody needs any more fails until it is
/// taken out; the last one takes this list with it.
pub(super) const ALLOWED: &[(&str, &[&str])] = &[
    ("panel/from_3d/rows.rs", &["checks/mod.rs"]),
    (
        "panel/from_3d/step.rs",
        &["pages/commands/page_types.rs", "pages/commands/sheets.rs", "pages/erase.rs", "panel/commands/page.rs", "panel/commands/plates.rs"],
    ),
    ("panel/mod.rs", &["panel/from_3d.rs"]),
    ("reports/kept/mod.rs", &["pages/generated.rs", "terminal_strips/pages.rs"]),
    ("reports/kept/report.rs", &["pages/generated.rs"]),
    ("wires/label_places.rs", &["pages/printed_texts.rs"]),
];
