//! The commands of Settings.

/// Its commands that no action shows, each with the reason.
pub(crate) const PROGRAMMATIC_ONLY: &[(&str, &str)] = &[
    ("setdefault", "each page of Settings: a default's line"),
    ("restoredefaults", "each page of Settings: Restore this page's defaults"),
    // The standard header and the style detail on Settings ▸ Standard.
    ("standard", "Settings ▸ Standard: the standard header"),
    ("setstyle", "Settings ▸ Standard: a style's detail"),
    ("deletestyle", "Settings ▸ Standard: a style's Delete…"),
    ("promote", "Settings ▸ Standard: Promote to standard"),
    ("styles", "a read; Settings ▸ Standard shows the catalogues"),
    ("libraries", "a read, for scripts and agents: what the project has of each library"),
    ("projectlogo", "Settings ▸ Project: Logo"),
    ("tagsettings", "Settings ▸ Text and tags"),
    ("numbering", "Settings ▸ Text and tags"),
    ("projectprops", "Settings ▸ Project"),
    ("textstyle", "Settings ▸ Standard"),
    ("defaults", "Settings ▸ Standard"),
];
