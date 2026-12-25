//! The guide lists every check as the Checks screen shows it (docs/user/checks.md, "Every check").

use ecad_electrical::checks::{Kind, Severity};

const GUIDE: &str = include_str!("../../../../../docs/user/checks.md");

#[test]
fn every_check_is_in_the_guide_by_its_words_and_severity() {
    let row = |name: &str| GUIDE.lines().find(|l| l.starts_with('|') && l.split('|').nth(2).is_some_and(|c| c.trim() == format!("`{name}`")));
    // Required fields have a section of their own.
    for k in Kind::ALL.iter().filter(|k| **k != Kind::RequiredBlank) {
        let cells: Vec<&str> = row(k.name()).unwrap_or_else(|| panic!("no row for {}", k.name())).split('|').map(str::trim).collect();
        assert_eq!(cells[1], k.words(), "{}", k.name());
        let severity = match k.severity() {
            Severity::Error => "Error",
            Severity::Warning => "Warning",
            Severity::Note => "Note",
        };
        assert!(cells[3].starts_with(severity), "{}: {severity}, not {}", k.name(), cells[3]);
    }
}
