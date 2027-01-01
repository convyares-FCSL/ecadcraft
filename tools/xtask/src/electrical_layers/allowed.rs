//! The uses of a later part inside `ecad-electrical` that are still there.

/// How many pairs of files [`ALLOWED`] has. It only goes down: whoever raises it lets the division get worse.
pub(super) const ALLOWED_PAIRS: usize = 60;

/// Each file with the files of a later part it still uses, paths under `src/`. An entry nobody needs any more fails until it is
/// taken out; the last one takes this list with it.
pub(super) const ALLOWED: &[(&str, &[&str])] = &[
    ("cables/mod.rs", &["styles/custom.rs"]),
    ("checks/check.rs", &["pages/page_types.rs"]),
    ("checks/nets.rs", &["devices/commands/point_not_used.rs"]),
    ("connectors/saved.rs", &["styles/commands/styles.rs"]),
    ("devices/beside.rs", &["devices/commands/symbol_links.rs"]),
    ("devices/device_list.rs", &["devices/next_symbol.rs"]),
    ("devices/hover.rs", &["devices/texts.rs", "references/devices/read.rs"]),
    ("devices/json.rs", &["circuits/motor_figures.rs", "circuits/paths.rs"]),
    ("devices/merge.rs", &["devices/commands/device_links.rs", "devices/commands/devices.rs"]),
    ("devices/ratings/mod.rs", &["circuits/trace.rs"]),
    ("devices/texts.rs", &["plc/kept.rs"]),
    ("devices/type_letters.rs", &["devices/commands/devices.rs"]),
    ("pages/printed_texts.rs", &["devices/commands/point_heading.rs"]),
    ("panel/from_3d/rows.rs", &["checks/mod.rs"]),
    (
        "panel/from_3d/step.rs",
        &["pages/commands/page_types.rs", "pages/commands/sheets.rs", "pages/erase.rs", "panel/commands/page.rs", "panel/commands/plates.rs"],
    ),
    ("panel/mod.rs", &["panel/from_3d.rs"]),
    ("plc/address.rs", &["plc/kept.rs"]),
    ("plc/addressing.rs", &["plc/tagtable.rs"]),
    ("plc/kept.rs", &["checks/marks.rs", "plc/commands/nodes.rs"]),
    ("plc/mod.rs", &["devices/texts.rs", "plc/commands/channel.rs", "plc/commands/nodes.rs", "plc/draw/marks.rs", "plc/kept.rs"]),
    ("plc/overview.rs", &["plc/iolist.rs", "plc/kept.rs"]),
    ("plc/sheets.rs", &["plc/kept.rs"]),
    ("plc/signals.rs", &["plc/iolist.rs"]),
    ("plc/terminals.rs", &["terminal_strips/commands/terminal_strips.rs"]),
    ("references/devices/watch.rs", &["pages/page_types.rs"]),
    ("releases/release.rs", &["reports/commands/report.rs"]),
    ("reports/kept/mod.rs", &["pages/generated.rs", "terminal_strips/pages.rs"]),
    ("reports/kept/report.rs", &["pages/generated.rs", "reports/commands/report.rs"]),
    ("reports/main_part.rs", &["reports/commands/parts.rs"]),
    ("reports/mod.rs", &["terminal_strips/checks.rs"]),
    ("terminal_strips/accessories.rs", &["reports/accessories.rs", "reports/bom.rs", "reports/mod.rs", "terminal_strips/strip_model.rs"]),
    ("terminal_strips/jumper_bars.rs", &["terminal_strips/strip_model.rs"]),
    ("terminal_strips/mod.rs", &["terminal_strips/strip_model.rs"]),
    ("terminal_strips/parts.rs", &["terminal_strips/commands/accessories.rs", "terminal_strips/commands/strip.rs"]),
    (
        "terminal_strips/rule.rs",
        &["commands/run.rs", "reports/kept/mod.rs", "reports/mod.rs", "terminal_strips/commands/accessories.rs", "terminal_strips/strip_model.rs"],
    ),
    ("wires/cut_words.rs", &["devices/commands/place.rs"]),
    ("wires/label_places.rs", &["pages/printed_texts.rs"]),
];
