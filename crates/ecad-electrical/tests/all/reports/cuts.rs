//! How many pieces of a stock length a list of cuts takes (docs/user/reports.md, "Parts cut from stock"): enough for
//! every cut, no cut lost, none made from two pieces.

use ecad_electrical::reports::bom::Qty;
use ecad_electrical::reports::cuts::Stock;

/// Lengths in mm; the saw's loss in mm.
fn stock(length: u64, saw: u32, cuts: &[u64]) -> Stock {
    Stock::new(Qty(length), saw * 1000, cuts.iter().map(|c| Qty(*c)).collect())
}

#[test]
fn hand_worked_cutting_plans() {
    // 1.2 + 0.45 leaves 0.35: the second 0.45 needs another piece.
    let s = stock(2000, 0, &[450, 1200, 450]);
    assert_eq!(s.pieces(), 2);
    assert_eq!(s.cuts_text(), "cut 1.2 m, 0.45 m, 0.45 m");
    // 1.2 + 0.4 + 0.4 is the whole piece, until each of the two saw cuts takes 2 mm.
    assert_eq!(stock(2000, 0, &[1200, 400, 400]).pieces(), 1);
    assert_eq!(stock(2000, 2, &[1200, 400, 400]).pieces(), 2);
    // Adding up metres says 3 (5.4 m of 2 m pieces); no two of these come from one piece, so it is 4.
    assert_eq!(stock(2000, 0, &[1350, 1350, 1350, 1350]).pieces(), 4);
    // A cut of the whole length is a piece, with nothing sawn off.
    assert_eq!(stock(1000, 3, &[1000]).pieces(), 1);
    // Longer than a piece: as many as cover it, and its offcut is not used for another.
    assert_eq!(stock(1000, 0, &[1500, 200]).pieces(), 3);
    assert_eq!(stock(2000, 0, &[]).pieces(), 0);
}

/// The fewest pieces for `cuts` that each fit one, found by trying every way.
fn fewest(length: u64, saw: u64, cuts: &[u64]) -> usize {
    fn go(length: u64, saw: u64, cuts: &[u64], left: &mut Vec<u64>, best: &mut usize) {
        let Some((c, rest)) = cuts.split_first() else {
            *best = left.len().min(*best);
            return;
        };
        for i in 0..left.len() {
            if left[i] >= c + saw {
                left[i] -= c + saw;
                go(length, saw, rest, left, best);
                left[i] += c + saw;
            }
        }
        left.push(length - c);
        go(length, saw, rest, left, best);
        left.pop();
    }
    let mut best = cuts.len();
    go(length, saw, cuts, &mut Vec::new(), &mut best);
    best
}

#[test]
fn random_cuts_are_all_made_and_never_from_too_few_pieces() {
    let mut x = 0x9e37_79b9_u64;
    let mut next = |n: u64| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x % n
    };
    for round in 0..2000 {
        let length = 500 + next(2000);
        let saw = next(6);
        // One in eight may be longer than a piece.
        let cuts: Vec<u64> = (0..next(8)).map(|_| 1 + if next(8) == 0 { next(length * 2) } else { next(length) }).collect();
        let s = stock(length, saw as u32, &cuts);
        let plan = s.plan();
        let mut made: Vec<u64> = plan.iter().flatten().map(|q| q.0).collect();
        let mut asked = cuts.clone();
        made.sort_unstable();
        asked.sort_unstable();
        assert_eq!(made, asked, "round {round}: a cut lost or made twice");
        for p in plan.iter().filter(|p| p.iter().all(|q| q.0 <= length)) {
            let used: u64 = p.iter().map(|q| q.0).sum::<u64>() + saw * (p.len() as u64).saturating_sub(1);
            assert!(used <= length, "round {round}: {p:?} from one piece of {length}");
        }
        let (short, long): (Vec<u64>, Vec<u64>) = cuts.iter().partition(|c| **c <= length);
        assert!(plan.iter().all(|p| p.len() == 1 || p.iter().all(|q| q.0 <= length)), "round {round}: a cut too long shares no piece");
        let own: usize = long.iter().map(|c| c.div_ceil(length) as usize).sum();
        let best = fewest(length, saw, &short) + own;
        assert!((best..=best + 1).contains(&plan.len()), "round {round}: {} pieces, the best plan has {best}: {cuts:?} of {length}", plan.len());
    }
}
