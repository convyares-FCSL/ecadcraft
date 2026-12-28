//! A web address a person typed: the page a part's datasheet is on, or the company's own place for it.
//!
//! Only `http://` and `https://` addresses are held: a project file may come from somebody else, and an address in it is
//! handed to the browser when it is clicked. Nothing here opens one.
#![deny(clippy::wildcard_enum_match_arm)]

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::naming::text::{Text, TextError};

/// Why a web address was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum WebError {
    #[error("a web address starts with http:// or https://")]
    NotWeb,
    #[error("the web address names no site after http:// or https://")]
    NoSite,
    #[error("a web address has no spaces, quotes, backslashes or hidden characters")]
    Character,
    #[error("a web address is at most {max} characters")]
    TooLong { max: usize },
}

/// A web address (`https://example.com/a.pdf`): one that starts with `http://` or `https://` and names a site.
///
/// # Example
/// ```
/// use ecad_model::naming::web::WebAddress;
/// assert!(WebAddress::new(" https://example.com/ct-9a.pdf ").is_ok());
/// for other in ["file:///etc/passwd", "javascript:alert(1)", "example.com", "https://", "https://example.com/a b"] {
///     assert!(WebAddress::new(other).is_err(), "{other}");
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WebAddress(Text<2000>);

impl WebAddress {
    /// The most characters it has: what browsers agree to take.
    pub const MAX: usize = Text::<2000>::MAX;

    /// `text`, trimmed, if it is a web address.
    ///
    /// # Errors
    /// [`WebError`] says why it is not one.
    pub fn new(text: &str) -> Result<Self, WebError> {
        let t = text.trim();
        let rest = ["https://", "http://"].iter().find_map(|s| t.get(..s.len()).filter(|h| h.eq_ignore_ascii_case(s)).and_then(|_| t.get(s.len()..)));
        let rest = rest.ok_or(WebError::NotWeb)?;
        if rest.is_empty() || rest.starts_with(['/', '?', '#', ':', '@']) {
            return Err(WebError::NoSite);
        }
        if t.chars().any(|c| c.is_whitespace() || matches!(c, '"' | '\'' | '`' | '<' | '>' | '\\')) {
            return Err(WebError::Character);
        }
        Text::new(t).map(Self).map_err(|e| match e {
            TextError::TooLong { .. } => WebError::TooLong { max: Self::MAX },
            TextError::Hidden { .. } | TextError::Lines | TextError::Empty => WebError::Character,
        })
    }

    /// The address.
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl fmt::Display for WebAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl std::str::FromStr for WebAddress {
    type Err = WebError;
    fn from_str(s: &str) -> Result<Self, WebError> {
        Self::new(s)
    }
}

impl Serialize for WebAddress {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for WebAddress {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        let read = Self::new(&text).map_err(serde::de::Error::custom)?;
        if read.as_str() == text { Ok(read) } else { Err(serde::de::Error::custom("a web address has spaces around it")) }
    }
}
