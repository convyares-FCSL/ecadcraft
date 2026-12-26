//! The guide lists every check as the Checks screen shows it (docs/user/checks.md, "Every check"), and says what each one
//! of the groups with a page of their own means.

use ecad_electrical::checks::{Kind, Severity};
use ecad_model::objects::checks::CheckGroup;

const GUIDE: &str = include_str!("../../../../../docs/user/checks.md");
/// The groups with a page of their own: its place beside the guide, and its text.
const PAGES: &[(CheckGroup, &str, &str)] = &[
    (CheckGroup::Faults, "checks/wiring.md", include_str!("../../../../../docs/user/checks/wiring.md")),
    (CheckGroup::Wires, "checks/nets.md", include_str!("../../../../../docs/user/checks/nets.md")),
    (CheckGroup::Ratings, "checks/ratings.md", include_str!("../../../../../docs/user/checks/ratings.md")),
    (CheckGroup::TerminalStrips, "checks/terminals.md", include_str!("../../../../../docs/user/checks/terminals.md")),
    (CheckGroup::Cables, "checks/cables.md", include_str!("../../../../../docs/user/checks/cables.md")),
    (CheckGroup::Connectors, "checks/connectors.md", include_str!("../../../../../docs/user/checks/connectors.md")),
    (CheckGroup::Power, "checks/power.md", include_str!("../../../../../docs/user/checks/power.md")),
    (CheckGroup::Devices, "checks/devices.md", include_str!("../../../../../docs/user/checks/devices.md")),
    (CheckGroup::Parts, "checks/parts.md", include_str!("../../../../../docs/user/checks/parts.md")),
    (CheckGroup::Plc, "checks/plc.md", include_str!("../../../../../docs/user/checks/plc.md")),
    (CheckGroup::Pages, "checks/pages.md", include_str!("../../../../../docs/user/checks/pages.md")),
    (CheckGroup::Panel, "checks/panel.md", include_str!("../../../../../docs/user/checks/panel.md")),
];

/// A heading as a link names it.
fn anchor(heading: &str) -> String {
    let kept = heading.to_lowercase();
    kept.chars().filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_')).map(|c| if c == ' ' { '-' } else { c }).collect()
}

#[test]
fn every_check_is_in_the_guide_by_its_words_and_severity() {
    let row = |name: &str| GUIDE.lines().find(|l| l.starts_with('|') && l.split('|').nth(2).is_some_and(|c| c.trim() == format!("`{name}`")));
    // Required fields have a section of their own.
    for k in Kind::ALL.iter().filter(|k| **k != Kind::RequiredBlank) {
        let cells: Vec<&str> = row(k.name()).unwrap_or_else(|| panic!("no row for {}", k.name())).split('|').map(str::trim).collect();
        // A check with a page has its words as a link to its topic there.
        let shown = match PAGES.iter().find(|(g, ..)| *g == k.group()) {
            Some((_, page, _)) => format!("[{}]({page}#{})", k.words(), anchor(k.words())),
            None => k.words().to_string(),
        };
        assert_eq!(cells[1], shown, "{}", k.name());
        let severity = match k.severity() {
            Severity::Error => "Error",
            Severity::Warning => "Warning",
            Severity::Note => "Note",
        };
        assert!(cells[3].starts_with(severity), "{}: {severity}, not {}", k.name(), cells[3]);
    }
}

/// Help opens a check at the heading with its words: each has one on its group's page, with every part of a topic in order.
#[test]
fn every_check_of_a_group_with_a_page_has_a_whole_topic() {
    for (group, page, text) in PAGES {
        let topics: Vec<(&str, &str)> = text.split("\n## ").skip(1).filter_map(|t| t.split_once('\n')).collect();
        let kinds: Vec<Kind> = Kind::ALL.iter().copied().filter(|k| k.group() == *group).collect();
        for k in &kinds {
            let (_, topic) = topics.iter().find(|(h, _)| *h == k.words()).unwrap_or_else(|| panic!("{page}: no topic for {}", k.name()));
            let mut from = 0;
            for part in ["**What it means.**", "**The rule.**", "**What it leaves out.**", "**To put it right.**", "**Settings.**"] {
                from += topic[from..].find(part).unwrap_or_else(|| panic!("{page}: {} has no {part} in its place", k.name()));
            }
            // An example that is fine and one that is not; a note about something that may be right has one example.
            let words = topic.split_whitespace().collect::<Vec<_>>().join(" ");
            assert!(words.contains("**Fine.**") && words.contains("**Not fine.**") || words.contains("**Example.**"), "{page}: {}", k.name());
        }
        assert_eq!(topics.len(), kinds.len(), "{page}: a topic that is no check's");
    }
}
