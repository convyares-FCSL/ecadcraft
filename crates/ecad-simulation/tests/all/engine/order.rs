//! Which of two devices that carry too much alike opens first.

use super::*;

/// Two breakers in line before a lamp, the one nearest the lamp drawn first or last: (nearest the supply, nearest the lamp).
fn in_line(lamp: f64, at_once: Option<f64>, ratings: [f64; 2], nearest_first: bool) -> (Bench, [Part; 2]) {
    let mut d = Drawing::default();
    d.one_phase();
    let breaker = |d: &mut Drawing, near: bool| {
        let (amps, poles) = if near { (ratings[1], [("b", "c")]) } else { (ratings[0], [("L", "a")]) };
        d.breaker(amps, at_once, &poles)
    };
    let first = breaker(&mut d, nearest_first);
    let second = breaker(&mut d, !nearest_first);
    d.wire("a", "b");
    d.lamp("c", "N", 230.0, Some(lamp));
    let parts = if nearest_first { [second, first] } else { [first, second] };
    (d.tried(), parts)
}

fn tripped(b: &Bench, parts: [Part; 2]) -> [bool; 2] {
    parts.map(|p| b.state(p) == State::Tripped)
}

#[test]
fn of_two_alike_the_one_nearest_the_load_trips_in_either_order() {
    for nearest_first in [false, true] {
        // After its time, at once, and with ratings that differ by less than a hundredth.
        for (lamp, at_once, ratings) in
            [(6.0, None, [4.0, 4.0]), (60.0, Some(5.0), [4.0, 4.0]), (6.0, None, [4.0, 4.02]), (60.0, Some(5.0), [4.0, 4.02])]
        {
            let (mut b, parts) = in_line(lamp, at_once, ratings, nearest_first);
            b.run.advance(6_000);
            assert_eq!(tripped(&b, parts), [false, true], "{lamp} A, {ratings:?}, {nearest_first}");
        }
        // One that is clearly smaller trips wherever it is.
        for (lamp, at_once) in [(6.0, None), (60.0, Some(5.0))] {
            let (mut b, parts) = in_line(lamp, at_once, [4.0, 4.4], nearest_first);
            b.run.advance(6_000);
            assert_eq!(tripped(&b, parts), [true, false], "{lamp} A, {nearest_first}");
        }
    }
}

/// Two circuits side by side, both at the end of their time: the first trips first, and the other does not wait for a time of its own.
#[test]
fn of_two_as_far_the_first_trips() {
    let mut d = Drawing::default();
    d.one_phase();
    let both = [("L", "a"), ("L", "b")].map(|pole| d.breaker(4.0, None, &[pole]));
    d.lamp("a", "N", 230.0, Some(6.0));
    d.lamp("b", "N", 230.0, Some(6.0));
    let mut b = d.tried();
    b.run.advance(5_000);
    assert_eq!(tripped(&b, both), [true, false]);
    b.run.advance(100);
    assert_eq!(tripped(&b, both), [true, true]);
}
