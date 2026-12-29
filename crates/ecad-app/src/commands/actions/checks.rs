//! The commands of the checks.

/// Its commands that no action shows, each with the reason.
pub(crate) const PROGRAMMATIC_ONLY: &[(&str, &str)] = &[
    ("fieldrules", "a read; Settings \u{25b8} Checks lists the fields"),
    ("fieldrule", "Settings \u{25b8} Checks: a field's Required switch, Shown as and Reset"),
    ("applyfielddefaults", "Settings \u{25b8} Checks: Apply company defaults"),
    ("requirenofields", "Settings \u{25b8} Checks: Require none"),
    ("checkrules", "a read; Settings \u{25b8} Checks lists the checks"),
    ("checkrule", "Settings \u{25b8} Checks: a check's switch and Reset"),
    ("ignorecheck", "the Checks screen: Ignore and Put back on a row, and Ctrl+I"),
    ("checks", "a read; the Checks drawer shows it"),
];
