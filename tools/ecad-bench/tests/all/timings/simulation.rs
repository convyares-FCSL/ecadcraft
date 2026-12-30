//! The simulation's timings run on a generated project, whose circuits do what they are drawn for. No time is held to a figure.

use ecad_bench::generate::{Tier, Variant};
use ecad_bench::tried::{CHATTERING, RELAYS};

const TIER: Tier = Tier { name: "tried", pages: 2, devices: 20, wires: 60, cables: 4 };

#[test]
fn a_project_to_be_tried_is_the_same_each_time() {
    let made = ecad_bench::generate(TIER, Variant::Tried).unwrap();
    made.ledger.document().check().unwrap();
    let again = ecad_bench::generate(TIER, Variant::Tried).unwrap();
    assert_eq!(made.file_bytes().unwrap(), again.file_bytes().unwrap());
}

/// The timings refuse a relay that does not pull in, hold itself or chatter as it should.
#[test]
fn a_trial_is_timed_at_rest_with_buttons_pressed_and_with_relays_that_chatter() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("made.ecadproj");
    let made = ecad_bench::generate(TIER, Variant::Tried).unwrap();
    ecad_bench::container::write(&made, &path).unwrap();
    let t = ecad_bench::simulation::measure(&path, 1, folder.path()).unwrap();
    let doc = made.ledger.document();
    assert_eq!((t.devices, t.wires, t.nets), (doc.devices().len(), doc.wires().len(), doc.connectivity().nets().count()));
    // A supply with its breaker; a breaker for each page, and of each relay two buttons, the relay and a lamp; the ones that chatter with a breaker.
    assert_eq!(t.known, 2 + TIER.pages * (1 + 4 * RELAYS) + 2 * CHATTERING);
    assert_eq!(t.at_rest.solved, 0.0, "nothing moves at rest");
    assert!(t.one_chatters.solved > 0.0, "{t}");
    for times in [t.start, t.at_rest.step, t.press, t.after_press, t.pulls_in, t.one_chatters.frame, t.all_chatter.frame] {
        assert!(times.median_ms > 0.0 && times.worst_ms >= times.median_ms, "{t}");
    }
}

/// A project without the circuits is refused, and told how to get one.
#[test]
fn a_project_without_circuits_to_try_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("made.ecadproj");
    ecad_bench::container::write(&ecad_bench::generate(TIER, Variant::Lean).unwrap(), &path).unwrap();
    let why = ecad_bench::simulation::measure(&path, 1, folder.path()).unwrap_err();
    assert!(why.contains("--write <tier> tried <file>"), "{why}");
}
