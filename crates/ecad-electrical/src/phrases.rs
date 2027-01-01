//! Small pieces of a sentence: a text cut to a length, a list of names, how many of a thing.

/// Most names one message lists before `and N more`.
pub const MAX_NAMES: usize = 5;

/// `a, b, c` for at most [`MAX_NAMES`] names, then ` and N more`.
pub fn name_list(names: &[String]) -> String {
    let shown: Vec<&str> = names.iter().take(MAX_NAMES).map(String::as_str).collect();
    let mut out = shown.join(", ");
    if names.len() > MAX_NAMES {
        out.push_str(&format!(" and {} more", names.len() - MAX_NAMES));
    }
    out
}

/// How many of a thing: `1 core`, `3 cores`.
pub(crate) fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// `1 wire` / `3 wires`.
pub fn wires(n: usize) -> String {
    if n == 1 { "1 wire".into() } else { format!("{n} wires") }
}

/// `text` as drawn: control characters become `?`, and text longer than `max` characters is cut
/// to `max - 1` characters and `…`. The stored value is never changed.
pub fn shorten(text: &str, max: usize) -> String {
    let clean: Vec<char> = text.chars().map(|c| if c.is_control() { '?' } else { c }).collect();
    if clean.len() <= max {
        return clean.into_iter().collect();
    }
    let mut out: String = clean.into_iter().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}
