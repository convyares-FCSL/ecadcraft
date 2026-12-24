//! What to order of a part sold in packs (`reports::packs`).

use ecad_electrical::reports::packs::{choices, propose};
use ecad_model::objects::bom::PackSizes;

fn sizes(text: &str) -> PackSizes {
    PackSizes::parse(text).unwrap()
}

/// Every order offered covers the need, buys singly only what is sold singly, and never holds a pack that could be left
/// out; the proposal wastes less than the smallest pack.
#[test]
fn an_order_always_covers_the_need_and_never_buys_a_pack_too_many() {
    for text in ["10", "1, 10", "5, 10", "1, 5, 10", "6, 10, 15", "3, 7", "1, 3, 50, 100", "25, 100", "7, 10000"] {
        let of = sizes(text);
        let smallest = u64::from(of.sizes().find(|s| *s > 1).unwrap());
        let singly = of.sizes().next() == Some(1);
        for need in (1..=230).chain([997, 9_999, 60_001, 1_234_567]) {
            let offered = choices(need, &of);
            let proposed = propose(need, &of).unwrap();
            assert!(proposed.packs.is_empty() || offered.first() == Some(&proposed), "{need} of {text}: the proposal comes first");
            for o in offered.into_iter().chain([proposed]) {
                let words = o.text(false);
                assert!(o.units() >= need, "{need} of {text}: {words} is too few");
                assert!(o.single == 0 || singly, "{need} of {text}: {words}");
                let spare = o.units() - need;
                assert!(o.packs.iter().all(|p| u64::from(p.size.get()) > spare), "{need} of {text}: {words} has a pack too many");
                assert!(spare < smallest, "{need} of {text}: {words} leaves {spare} over");
            }
        }
    }
}

/// The proposal a buyer expects: whole packs, singles for a small rest, and packs rather than a handful of singles.
#[test]
fn a_proposal_is_what_a_buyer_would_order() {
    let said = |need, of: &str| propose(need, &sizes(of)).map(|o| o.text(false)).unwrap_or_default();
    assert_eq!(said(8, "10"), "1 pack of 10");
    assert_eq!(said(8, "1, 5, 10"), "1 pack of 10");
    assert_eq!(said(6, "1, 5, 10"), "1 pack of 5 + 1 each");
    assert_eq!(said(8, "1, 100"), "8 each", "not a hundred for eight");
    assert_eq!(said(99, "1, 100"), "1 pack of 100");
    assert_eq!(said(12, "6, 10"), "2 packs of 6", "two sixes, not ten and six");
    assert_eq!((said(8, ""), said(0, "10")), (String::new(), String::new()), "no size known, or nothing to buy");
    // The other ways to buy it are offered beside it: one pack of 5 and the rest singly.
    let offered: Vec<String> = choices(8, &sizes("1, 5, 10")).iter().map(|o| o.text(false)).collect();
    assert!(offered.contains(&"1 pack of 5 + 3 each".to_string()), "{offered:?}");
}
