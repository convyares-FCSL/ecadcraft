//! The files of a data set.

use std::sync::atomic::{AtomicUsize, Ordering};

use ecad_model::registry::data::{DataSet, Slot};
use ecad_model::registry::{Entry, Kind, ProjectSource, Value};

static MADE: AtomicUsize = AtomicUsize::new(0);

fn later() -> &'static str {
    MADE.fetch_add(1, Ordering::Relaxed);
    "[values]\n\"test.later\" = 2\n\"test.nobody\" = 3\n"
}

static SET: DataSet =
    DataSet::new(&[("first.toml", "[values]\n\"test.first\" = 1\n")], &[&[&FIRST, &LATER]], &[], &[], "first.toml").with_later(&[("later", later)]);

const fn entry(key: &'static str) -> Entry {
    let kind = Kind::Number { min: 0.0, max: 9.0 };
    Entry { key, label: "Made up", group: "Made up", kind, slot: Slot::new(&SET), levels: &[], project: ProjectSource::Property }
}

static FIRST: Entry = entry("test.first");
static LATER: Entry = entry("test.later");

/// The text of a later file is asked for when a value is in none of the others, once, and its faults are told with the rest.
#[test]
fn a_later_file_is_read_only_for_a_value_of_its_own() {
    assert!(matches!(FIRST.builtin(), Value::Number(1.0)));
    assert_eq!(MADE.load(Ordering::Relaxed), 0);
    assert!(matches!(LATER.builtin(), Value::Number(2.0)));
    let said: Vec<String> = SET.problems().iter().map(ToString::to_string).collect();
    assert_eq!(said, ["later: unknown key `test.nobody`"]);
    assert_eq!(MADE.load(Ordering::Relaxed), 1);
}
