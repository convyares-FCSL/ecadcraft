//! The files of a data set.

use std::sync::atomic::{AtomicUsize, Ordering};

use ecad_model::registry::data::{DataSet, Slot, Values};
use ecad_model::registry::{Entry, Kind, ProjectSource, Value};

const LATER_TEXT: &str = "[values]\n\"test.later\" = 2\n\"test.nobody\" = 3\n";

/// The nearest layer, and the one below it, which has the value of another set too.
static FILES: Values = Values::new(|| {
    vec![
        ("near.toml", "[values]\n\"test.first\" = 1\n"),
        ("below.toml", "[values]\n\"test.first\" = 4\n\"test.lower\" = 5\n\"other.set\" = 6\n\"test.wrong\" = 99\n"),
    ]
});
static LATE: Values = Values::new(|| vec![("later", LATER_TEXT)]);

/// How often the later file of `COUNTED` was made. That set is for the one test that counts: another test that asked it for its keys would make
/// the file first.
static MADE: AtomicUsize = AtomicUsize::new(0);
static COUNTED_LATE: Values = Values::new(|| {
    MADE.fetch_add(1, Ordering::Relaxed);
    vec![("later", LATER_TEXT)]
});
static COUNTED: DataSet = DataSet::new(&FILES, &[&[&COUNTED_FIRST, &COUNTED_LATER]], &[], &[]).with_later(&COUNTED_LATE);
static COUNTED_FIRST: Entry = entry("test.first", &COUNTED);
static COUNTED_LATER: Entry = entry("test.later", &COUNTED);

static SET: DataSet = DataSet::new(&FILES, &[&[&FIRST, &LATER]], &[&LOWER], &[]).with_later(&LATE);
static BAD: DataSet = DataSet::new(&FILES, &[&[&WRONG, &NOWHERE]], &[], &[]);

const fn entry(key: &'static str, set: &'static DataSet) -> Entry {
    let kind = Kind::Number { min: 0.0, max: 9.0 };
    Entry { key, label: "Made up", group: "Made up", kind, slot: Slot::new(set), levels: &[], project: ProjectSource::Property }
}

static FIRST: Entry = entry("test.first", &SET);
static LATER: Entry = entry("test.later", &SET);
static LOWER: Entry = entry("test.lower", &SET);
static WRONG: Entry = entry("test.wrong", &BAD);
static NOWHERE: Entry = entry("test.nowhere", &BAD);

/// The text of a later file is asked for when a value is in none of the others, once, and its faults are told with the rest.
#[test]
fn a_later_file_is_read_only_for_a_value_of_its_own() {
    assert!(matches!(COUNTED_FIRST.builtin(), Value::Number(1.0)));
    assert_eq!(MADE.load(Ordering::Relaxed), 0);
    assert!(matches!(COUNTED_LATER.builtin(), Value::Number(2.0)));
    let said: Vec<String> = COUNTED.problems().iter().map(ToString::to_string).collect();
    assert_eq!(said, ["later: unknown key `test.nobody`"]);
    assert_eq!(MADE.load(Ordering::Relaxed), 1);
}

/// The first file that has a value gives it, and what one set does not know is not told, as it may be of another.
#[test]
fn the_nearest_layer_gives_a_value_and_the_sets_share_the_files() {
    assert!(matches!(FIRST.builtin(), Value::Number(1.0)));
    assert!(matches!(LOWER.builtin(), Value::Number(5.0)));
    assert_eq!(SET.keys().collect::<Vec<_>>(), ["test.first", "test.lower"], "a value another thing says is not asked of a library");
}

/// A value out of its range and one that stands nowhere are told, and each gives the safe value of its kind.
#[test]
fn a_wrong_value_and_a_missing_one_are_told() {
    let said: Vec<String> = BAD.problems().iter().map(ToString::to_string).collect();
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[0].starts_with("below.toml") && said[0].contains("`test.wrong`"), "{said:?}");
    assert!(said[1].starts_with("below.toml") && said[1].contains("`test.nowhere`"), "{said:?}");
    assert!(matches!((WRONG.builtin(), NOWHERE.builtin()), (Value::Number(a), Value::Number(b)) if a == 0.0 && b == 0.0));
}
