//! A file's bytes from the base64 text an agent passes.

/// The bytes `text` says in base64 (blanks and line ends are passed over); `None` when it is not base64.
pub(super) fn bytes_of(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut held, mut bits) = (0u32, 0u32);
    let mut ended = false;
    for c in text.bytes().filter(|c| !c.is_ascii_whitespace()) {
        let six = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => {
                ended = true;
                continue;
            }
            _ => return None,
        };
        if ended {
            return None;
        }
        held = (held << 6) | u32::from(six);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
            held &= (1 << bits) - 1;
        }
    }
    // One letter over is no whole byte.
    (bits < 6).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::bytes_of;

    #[test]
    fn what_is_written_in_base64_is_read_back_and_other_text_is_refused() {
        for bytes in [&b""[..], b"M", b"Ma", b"Man", &[0, 255, 7, 254, 128]] {
            assert_eq!(bytes_of(&crate::export::printbook::base64(bytes)).as_deref(), Some(bytes));
        }
        assert_eq!(bytes_of("TW\nFu").as_deref(), Some(&b"Man"[..]));
        assert_eq!(bytes_of("data:image/png"), None);
        assert_eq!(bytes_of("TQ==TQ"), None);
        assert_eq!(bytes_of("T"), None);
    }
}
