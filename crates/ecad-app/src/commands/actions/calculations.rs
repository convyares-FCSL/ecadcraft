//! The commands of power, heat and ratings.

/// Its commands that no action shows, each with the reason.
pub(crate) const PROGRAMMATIC_ONLY: &[(&str, &str)] = &[
    // Project ▸ Power shows the same rows; the Settings potentials table renames.
    ("power", "a read; Project \u{25b8} Power \u{25b8} Current shows the same rows"),
    ("heat", "a read; Project \u{25b8} Power \u{25b8} Heat shows the same cards and rows"),
    ("givekind", "Give it a kind\u{2026} on a device while the circuit is tried: the form runs it"),
    ("tests", "a read; Simulation ▸ Manage lists them"),
    ("addtest", "Simulation ▸ Manage: Add to project"),
    ("removetest", "Simulation ▸ Manage: Take out"),
    ("simulate", "a read for an agent or a script: it tries the circuit and changes nothing"),
    ("powergroup", "Settings \u{25b8} Panel, power and ratings: Diversity groups; a load's Properties, Diversity group"),
    // The Rating section of Project ▸ Wires and Cables, and
    // Settings ▸ Panel and power ▸ Rating tables; no wheel slot.
    ("rating", "the Rating section of Project ▸ Wires and Cables"),
    ("ratingtable", "Settings ▸ Panel and power ▸ Rating tables"),
    ("ratings", "a read; the Rating sections show the same results"),
];
