//! Actions of single-line pages.

use super::*;

/// The tools, and going between the two pictures of a device or a cable.
pub(crate) const ACTIONS: &[Action] = &[
    single("singleline.symbol", "singlelinesymbol", "single_line.symbol", Icon::Pin, &["single-line", "one-line", "sld", "symbol"]),
    single(
        "singleline.supply",
        "singlelinesupply",
        "single_line.supply_symbol",
        Icon::Power,
        &["single-line", "one-line", "sld", "supply", "incomer"],
    ),
    single("singleline.way", "singlelineway", "single_line.way", Icon::Flow, &["single-line", "one-line", "sld", "feeder", "way", "spare", "load"]),
    single("singleline.feed", "singlelinefeed", "single_line.feed", Icon::CableBundle, &["single-line", "one-line", "sld", "feed", "cable", "line"]),
    single("singleline.busbar", "singlelinebusbar", "single_line.busbar", Icon::Line, &["single-line", "one-line", "sld", "busbar"]),
    Action {
        enabled: ok,
        ..search_only(
            "singleline.other",
            "refgoto",
            Params::App(App::OtherPicture),
            "single_line.other_picture",
            Icon::GoTo,
            &["single-line", "one-line", "schematic", "go to"],
        )
    },
];

/// A tool of a single-line page; on a page of another type it says so.
const fn single(id: &'static str, command: &'static str, label: &'static str, icon: Icon, search: &'static [&'static str]) -> Action {
    search_only(id, command, Params::Start, label, icon, search)
}
