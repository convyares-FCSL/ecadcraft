//! On the demo project, the I/O test sheet as it is printed: every channel under its node and slot, and the signatures at
//! the end.

use super::counts_on_the_demo::demo;
use super::iolist_on_the_demo::{generated, nodes, placed, printed};
use crate::canvas::mouse::Deltas;

#[test]
fn the_test_sheet_prints_every_slot_and_ends_with_the_signatures() {
    let (_tmp, mut h) = demo(Deltas::default());
    nodes(&mut h);
    let page = generated(&mut h, "iotest", "tool2-test-sheet.pdf");
    let t = printed(&mut h, page);
    for want in ["EStop_Released", "Guard door closed", "Hydraulic pressure", "Conveyor reverse", "0 %", "100 %", "Accepted by"] {
        assert!(t.iter().any(|x| x == want), "{want}: {t:?}");
    }
    assert!(t.iter().any(|x| x.starts_with("Node -N11")) && t.iter().any(|x| x.starts_with("Node -N12")), "{t:?}");
    assert!(t.iter().any(|x| x.starts_with("Node -N13")), "the demo's own node and these two: {t:?}");
    // The long description is on several lines, none cut.
    let words = t.join(" ");
    assert!(words.contains("Coolant pump 1 running") && words.contains("MCC"), "{t:?}");
    assert!(placed(&mut h, page).iter().all(|(_, y)| *y > 0.0), "nothing runs off a sheet");
}
