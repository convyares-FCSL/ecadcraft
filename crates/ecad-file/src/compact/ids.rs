//! IDs as a session and a count.
//!
//! An ID is made by mixing the number of its session with a count that goes up by one ([`ecad_model::IdAllocator`]). The
//! mixing can be undone exactly, so an ID is written as its session and its count and read back the same. **The mixing is
//! part of the file format**: it never changes with a version of the program.
//!
//! With `m` = [`mix64`], all arithmetic wrapping on 64 bits, an ID is `hi` (its upper half) and `lo`:
//! `hi = m(session ^ m(count))`, `lo = m(hi ^ rotate_left(count, 17) ^ 0x9E3779B97F4A7C15)`.
//!
//! An ID made in any other way gives a count far above any real one, and is written whole.

/// The weight every step of the mixing starts from.
const GAMMA: u64 = 0x9E37_79B9_7F4A_7C15;
const FIRST: u64 = 0xBF58_476D_1CE4_E5B9;
const SECOND: u64 = 0x94D0_49BB_1331_11EB;
/// `FIRST` and `SECOND` turned round: each product of the two is 1.
const FIRST_BACK: u64 = inverse(FIRST);
const SECOND_BACK: u64 = inverse(SECOND);

/// Counts from here on are no session's.
pub const COUNTS: u64 = 1 << 40;

/// The SplitMix64 finaliser: `z += 0x9E3779B97F4A7C15; z = (z ^ (z >> 30)) * 0xBF58476D1CE4E5B9;
/// z = (z ^ (z >> 27)) * 0x94D049BB133111EB; z ^ (z >> 31)`.
pub(crate) const fn mix64(z: u64) -> u64 {
    let z = z.wrapping_add(GAMMA);
    let z = (z ^ (z >> 30)).wrapping_mul(FIRST);
    let z = (z ^ (z >> 27)).wrapping_mul(SECOND);
    z ^ (z >> 31)
}

/// The number that gives 1 when multiplied with the odd number `a`.
const fn inverse(a: u64) -> u64 {
    let mut x = 1u64;
    let mut i = 0;
    while i < 6 {
        x = x.wrapping_mul(2u64.wrapping_sub(a.wrapping_mul(x)));
        i += 1;
    }
    x
}

/// The number whose `z ^ (z >> by)` is `z`, for a `by` of at least 22.
const fn unshift(z: u64, by: u32) -> u64 {
    z ^ (z >> by) ^ (z >> (2 * by))
}

/// The number that [`mix64`] makes `z` of.
const fn unmix64(z: u64) -> u64 {
    let z = unshift(z, 31).wrapping_mul(SECOND_BACK);
    let z = unshift(z, 27).wrapping_mul(FIRST_BACK);
    unshift(z, 30).wrapping_sub(GAMMA)
}

/// The session and the count of `id`; `None` for an ID that no session made.
pub fn split(id: u128) -> Option<(u64, u64)> {
    let (hi, lo) = ((id >> 64) as u64, id as u64);
    let count = (unmix64(lo) ^ hi ^ GAMMA).rotate_right(17);
    (count < COUNTS).then(|| (unmix64(hi) ^ mix64(count), count))
}

/// The ID with this `count` in `session`.
pub fn join(session: u64, count: u64) -> u128 {
    let hi = mix64(session ^ mix64(count));
    let lo = mix64(hi ^ count.rotate_left(17) ^ GAMMA);
    (u128::from(hi) << 64) | u128::from(lo)
}

/// The ID that `text` spells in the one way an ID is written: 32 lower-case hex digits.
pub(super) fn of_text(text: &str) -> Option<u128> {
    if text.len() != 32 {
        return None;
    }
    text.bytes().try_fold(0u128, |id, b| {
        let digit = match b {
            b'0'..=b'9' => b - b'0',
            b'a'..=b'f' => b - b'a' + 10,
            _ => return None,
        };
        Some((id << 4) | u128::from(digit))
    })
}

/// `id` as 32 lower-case hex digits.
pub(super) fn digits(id: u128) -> [u8; 32] {
    let mut out = [0; 32];
    let mut rest = id;
    for slot in out.iter_mut().rev() {
        let digit = (rest & 15) as u8;
        *slot = if digit < 10 { b'0' + digit } else { b'a' + digit - 10 };
        rest >>= 4;
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_ids_the_program_makes_are_one_session_counted_from_one() {
        for seed in [0, 7, u64::MAX, 0x1234_5678_9abc_def0] {
            let mut ids = ecad_model::IdAllocator::seeded(seed);
            for count in 1..=100 {
                let id = ids.fresh::<ecad_model::DeviceId>().0;
                assert_eq!(split(id), Some((seed, count)));
                assert_eq!(join(seed, count), id);
            }
        }
        // The mixing is part of the format: fixed values.
        assert_eq!(mix64(0), 0xE220_A839_7B1D_CDAF);
        assert_eq!(split(join(5, COUNTS - 1)), Some((5, COUNTS - 1)));
        assert_eq!(split(join(5, COUNTS)), None);
    }

    #[test]
    fn an_id_from_elsewhere_has_no_session_and_its_digits_read_back() {
        for id in [0, 1, 42, u128::MAX, 0x1234_5678_9abc_def0_1122_3344_5566_7788] {
            assert_eq!(split(id), None, "{id:x}");
            let text = digits(id);
            assert_eq!(std::str::from_utf8(&text).unwrap(), format!("{id:032x}"));
            assert_eq!(of_text(std::str::from_utf8(&text).unwrap()), Some(id));
        }
        assert_eq!(of_text("0000000000000000000000000000002A"), None, "another way to write it stays as it is");
    }
}
