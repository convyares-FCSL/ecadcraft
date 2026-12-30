//! The sentence that a text of a result says, kept beside the text.
//!
//! # Semantics
//! - A result is a file too ([`script::Outcome`](super::script::Outcome)): its texts are English, and only they are written. One that was made
//!   here has the [`Sentence`] of each beside it, for a screen to say it in its own language. One that was read from a file has none.

use ecad_electrical::checks::Sentence;

/// What the text beside it says. It is no more than that text, so it tells no two results apart.
#[derive(Debug, Clone, Default)]
pub struct Said(Option<Sentence>);

impl Said {
    /// The sentence. `None`: the text was read from a file, and is all there is.
    pub fn sentence(&self) -> Option<&Sentence> {
        self.0.as_ref()
    }
}

impl From<Sentence> for Said {
    fn from(sentence: Sentence) -> Said {
        Said(Some(sentence))
    }
}

impl PartialEq for Said {
    fn eq(&self, _: &Said) -> bool {
        true
    }
}

impl Eq for Said {}
