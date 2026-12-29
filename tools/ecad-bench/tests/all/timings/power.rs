//! The power timings run on a generated project, and say what they timed. No time is held to a figure.

use ecad_bench::generate::{Tier, Variant};

const TIER: Tier = Tier { name: "power", pages: 2, devices: 20, wires: 60, cables: 4 };

#[test]
fn a_device_is_placed_and_changed_whether_it_draws_current_or_not() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("made.ecadproj");
    ecad_bench::container::write(&ecad_bench::generate(TIER, Variant::Lean).unwrap(), &path).unwrap();
    let scratch = folder.path().join("scratch");
    std::fs::create_dir_all(&scratch).unwrap();
    let t = ecad_bench::power::measure(&path, 1, &scratch).unwrap();
    for timed in [&t.lamp, &t.button] {
        assert!(timed.place_ms > 0.0 && timed.change_ms > 0.0, "{t:?}");
    }
}
