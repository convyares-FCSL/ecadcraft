//! A line of a hover: its words, and whether the hover shows it quiet (connection points that have no wire
//! yet). The line says so itself; nothing reads its words to decide.

use std::borrow::Borrow;
use std::fmt;
use std::ops::Deref;

/// One line of a hover.
///
/// # Example
/// ```
/// use ecad_electrical::hover::HoverLine;
/// let open = HoverLine::quiet("End A: not connected");
/// assert!(open.quiet && open == "End A: not connected");
/// assert!(!HoverLine::from("Device -K01").quiet);
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HoverLine {
    /// The words shown.
    pub text: String,
    /// Shown quiet (dimmed): connection points with no wire.
    pub quiet: bool,
}

impl HoverLine {
    /// A quiet line.
    pub fn quiet(text: impl Into<String>) -> Self {
        HoverLine { text: text.into(), quiet: true }
    }
}

impl From<String> for HoverLine {
    fn from(text: String) -> Self {
        HoverLine { text, quiet: false }
    }
}

impl From<&str> for HoverLine {
    fn from(text: &str) -> Self {
        HoverLine { text: text.to_string(), quiet: false }
    }
}

impl Deref for HoverLine {
    type Target = str;
    fn deref(&self) -> &str {
        &self.text
    }
}

impl Borrow<str> for HoverLine {
    fn borrow(&self) -> &str {
        &self.text
    }
}

impl AsRef<str> for HoverLine {
    fn as_ref(&self) -> &str {
        &self.text
    }
}

impl fmt::Display for HoverLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

impl PartialEq<str> for HoverLine {
    fn eq(&self, other: &str) -> bool {
        self.text == other
    }
}

impl PartialEq<&str> for HoverLine {
    fn eq(&self, other: &&str) -> bool {
        self.text == *other
    }
}

impl PartialEq<String> for HoverLine {
    fn eq(&self, other: &String) -> bool {
        &self.text == other
    }
}
