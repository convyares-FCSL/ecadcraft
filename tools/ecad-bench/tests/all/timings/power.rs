//! The power timings run on a generated project, and say what they timed. No time is held to a figure.

use ecad_bench::generate::{Tier, Variant};

const TIER: Tier = Tier { name: "power", pages: 2, devices: 20, wires: 60, cables: 4 };

/// A project with supplies has a source for each breaker and power supply, and a load on each breaker of 24 V.
#[test]
fn a_project_with_supplies_has_sources_that_feed_loads() {
    use ecad_bench::supplied::BREAKERS;
    let made = ecad_bench::generate(TIER, Variant::Supplied).unwrap();
    let doc = made.ledger.document();
    doc.check().unwrap();
    let tree = ecad_electrical::circuits::load_tree::tree(doc);
    assert_eq!(tree.sources.len(), TIER.pages * (BREAKERS + 2));
    assert_eq!(tree.sources.values().map(|(_, walk)| walk.loads.len()).sum::<usize>(), TIER.pages * BREAKERS);
    assert!(tree.unreached.is_empty() && tree.unfed.is_empty(), "{:?} {:?}", tree.unreached, tree.unfed);
    let again = ecad_bench::generate(TIER, Variant::Supplied).unwrap();
    assert_eq!(made.file_bytes().unwrap(), again.file_bytes().unwrap(), "the same file each time");
}

#[test]
fn a_device_is_placed_and_changed_whether_it_draws_current_or_not() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("made.ecadproj");
    ecad_bench::container::write(&ecad_bench::generate(TIER, Variant::Supplied).unwrap(), &path).unwrap();
    let scratch = folder.path().join("scratch");
    std::fs::create_dir_all(&scratch).unwrap();
    let t = ecad_bench::power::measure(&path, 1, &scratch).unwrap();
    assert!(t.sources > 0 && t.loads > 0 && t.net_ms > 0.0, "{t:?}");
    for timed in [&t.lamp, &t.button] {
        assert!(timed.place_ms > 0.0 && timed.change_ms > 0.0, "{t:?}");
    }
}
