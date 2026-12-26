//! The panel drawing file (`ecad.panel-drawing`, version 4) as text: its one form, its fingerprint and the parts it is written in
//! (`docs/reference/panel-drawing.md`).
//!
//! # Semantics
//! - Keys sorted, no space, one newline at the end; the fingerprint is the SHA-256 of that text without `fingerprint` and
//!   `made_by`, the newline included.
//! - Every length is rounded to 0.001 mm and never `-0.0`, so an unchanged design gives the same text.
//! - SolidCraft lets a plugin write at most 1 MiB to a file. A longer text is cut after every [`PART_BYTES`] bytes, and the parts put
//!   one after the other are the text.
//!
//! Excludes: what stands in the file (`export`).

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::exchange::sorted;

pub const FORMAT: &str = "ecad.panel-drawing";
pub const VERSION: u64 = 4;
/// What the file's name ends with, after the panel's.
pub const ENDING: &str = ".panel-drawing.json";
/// The bytes of each part but the last.
pub const PART_BYTES: usize = 1024 * 1024;
/// The reference's limits on the whole file, its lists and its views.
pub const MAX_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_ITEMS: usize = 10_000;
pub const MAX_VIEWS: usize = 2_000;
/// Most characters of a text.
const MAX_CHARS: usize = 256;

/// `v` rounded to a thousandth. The noise in a model's last digits is rounded off first, so it never decides a half.
pub fn rounded(v: f64) -> f64 {
    let r = ((v * 1e6).round() / 1e3).round() / 1e3;
    if r == 0.0 { 0.0 } else { r }
}

/// Lengths as the file writes them.
pub fn lengths(v: &[f64]) -> Value {
    json!(v.iter().map(|v| rounded(*v)).collect::<Vec<f64>>())
}

/// `s` as the file writes a text: one line without hidden characters or space at its ends, `None` when nothing is left.
pub fn text(s: &str) -> Option<String> {
    let hidden = |c: char| {
        c.is_control()
            || matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
    };
    let shown: String = s.chars().map(|c| if c.is_whitespace() { ' ' } else { c }).filter(|c| !hidden(*c)).collect();
    let short: String = shown.trim().chars().take(MAX_CHARS).collect();
    Some(short.trim_end().to_string()).filter(|s| !s.is_empty())
}

/// `file`, an object with everything but its fingerprint and `made_by`, as the text to write, and that fingerprint.
pub fn sealed(file: &Value, made_by: &str) -> (String, String) {
    let mut file = sorted(file);
    let unsealed = format!("{file}\n");
    let hash: String = Sha256::digest(unsealed.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
    file["fingerprint"] = json!(hash);
    file["made_by"] = json!(made_by);
    (format!("{}\n", sorted(&file)), hash)
}

/// The ending of part `n`, counted from 1: the first has the file's own name.
pub fn ending(n: usize) -> String {
    if n <= 1 { ENDING.to_string() } else { ENDING.replace(".json", &format!(".{n}.json")) }
}

/// The parts of `text`: each of [`PART_BYTES`] but the last, which is shorter and may be empty.
pub fn parts(text: &str) -> Vec<&[u8]> {
    let mut parts: Vec<&[u8]> = text.as_bytes().chunks(PART_BYTES).collect();
    if parts.last().is_none_or(|p| p.len() == PART_BYTES) {
        parts.push(&[]);
    }
    parts
}
