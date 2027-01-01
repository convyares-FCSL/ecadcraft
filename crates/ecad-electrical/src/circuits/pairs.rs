//! Which point of a contact or a pole goes with which, by the numbers they are marked with.

/// The paired pin of a contact or RCD pole (IEC 60947): 1–2, 3–4, 5–6, 7–8 and their two-digit
/// forms (13–14, 21–22, …), `L1`–`T1`, `N1`–`N2`.
pub fn pair(label: &str) -> Option<String> {
    let t = label.trim();
    if let Ok(n) = t.parse::<u32>() {
        let unit = n % 10;
        let other = match unit {
            1 | 3 | 5 | 7 => n + 1,
            2 | 4 | 6 | 8 => n - 1,
            _ => return None,
        };
        return (n < 100).then(|| other.to_string());
    }
    let up = t.to_ascii_uppercase();
    for (a, b) in [("L", "T"), ("T", "L")] {
        if let Some(d) = up.strip_prefix(a).filter(|d| d.len() == 1 && ecad_model::naming::words::is_digits(d)) {
            return Some(format!("{b}{d}"));
        }
    }
    match up.as_str() {
        "N1" => Some("N2".into()),
        "N2" => Some("N1".into()),
        _ => None,
    }
}
