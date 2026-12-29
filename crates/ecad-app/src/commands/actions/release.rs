//! The commands of publishing and revisions.

/// Its commands that no action shows, each with the reason.
pub(crate) const PROGRAMMATIC_ONLY: &[(&str, &str)] = &[
    ("printbook", "Release ▸ Publish ▸ Print Book"),
    ("exportdxf", "Release ▸ Publish ▸ DXF"),
    ("prerelease", "Release ▸ Revisions ▸ Release"),
    ("release", "Release ▸ Revisions ▸ Release"),
    ("revision", "Settings ▸ Versions and backups ▸ Revisions…"),
    ("issuerevision", "Settings ▸ Versions and backups ▸ Revisions…"),
    ("openrevision", "Settings ▸ Versions and backups ▸ Revisions…"),
    ("closerevision", "Settings ▸ Versions and backups ▸ Revisions…"),
    ("comparerevisions", "Release ▸ Revisions ▸ Compare"),
    ("closecompare", "Release ▸ Revisions ▸ Compare"),
    ("cloudchanges", "Release ▸ Revisions ▸ Cloud what changed"),
    ("undoissue", "Settings ▸ Versions and backups ▸ Revisions…"),
    ("outputset", "Release ▸ Publish: the Sets group, and the ticks and settings while a set is shown"),
    ("outputsetremove", "Release ▸ Publish ▸ Delete"),
];
