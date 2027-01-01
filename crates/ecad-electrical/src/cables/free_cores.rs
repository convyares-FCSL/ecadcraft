//! The cores the wires a slash crosses take of a cable that has some free, and the refusals when it has too few.

use std::collections::VecDeque;

use ecad_model::{CableId, Document};

use crate::cables::{MAX_WORDS, clip};
use crate::error::CmdError;

/// A refusal in `words`, cut at [`MAX_WORDS`] characters.
pub(super) fn said(words: String) -> CmdError {
    if words.chars().nth(MAX_WORDS).is_some() {
        let cut: String = words.chars().take(MAX_WORDS).collect();
        CmdError::refused(format!("{cut}\u{2026}"))
    } else {
        CmdError::refused(words)
    }
}

/// "No cable "-W9"." for the cable `t` does not name.
pub(super) fn no_cable(t: &str) -> CmdError {
    said(format!("No cable {:?}.", clip(t)))
}

/// The cores `n` new wires of not-drawn cable `k` take, in order: the offer's free cores, else
/// `1…n` with no offer.
///
/// # Errors
/// No such cable, or the offer has fewer free cores than `n`.
pub fn assign_cores(doc: &Document, k: CableId, n: usize) -> Result<Vec<Option<String>>, CmdError> {
    let Some(count) = crate::cables::cores::cable_cores(doc, k) else { return Err(no_cable(&k.hex())) };
    if count.offer.is_none() {
        let start = doc.cables().get(&k).map_or(0, |c| c.cores.len());
        return Ok((0..n).map(|i| Some((start + i + 1).to_string())).collect());
    }
    if n > count.free.len() {
        let free = &count.free;
        return Err(said(format!(
            "{} has {} free core{}{}; the slash crosses {n} wires. Slash fewer wires, or add cores first.",
            crate::cables::cable_title(doc, k),
            free.len(),
            if free.len() == 1 { "" } else { "s" },
            if free.is_empty() { String::new() } else { format!(" ({})", free.join(", ")) }
        )));
    }
    let mut free: VecDeque<String> = count.free.into_iter().collect();
    Ok((0..n).map(|_| free.pop_front()).collect())
}

/// The refusal of a slash crossing more than the most members a cable takes.
pub fn too_many() -> CmdError {
    said(crate::cables::slash::too_many())
}
