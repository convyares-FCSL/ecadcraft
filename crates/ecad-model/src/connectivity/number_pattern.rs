//! A customer's own wire number, as a pattern of fields: the project's `wiring.number_pattern`.
//!
//! `{potential}.{page}-{n}` numbers the third net of 24V on page 105 `24V.105-03`. Text between the fields is written as
//! it stands. `{n}` counts within everything before it, so it ends the pattern, after a mark that is no digit: a number
//! is read back into its sequence by its last digits.

use crate::Document;

/// Project property: the wire number's pattern (absent: the numbering scheme says).
pub const NUMBER_PATTERN_KEY: &str = "wiring.number_pattern";

/// The most characters a pattern has.
pub const MAX_PATTERN_CHARS: usize = 64;

/// The counted field, which ends every pattern.
const COUNT: &str = "{n}";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part<'a> {
    Text(&'a str),
    /// The potential's name; empty for a net with none.
    Potential,
    /// The shown number of the page the net starts on.
    Page,
    /// The frame column it starts in.
    Column,
}

/// A pattern that reads: what stands before the count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NumberPattern<'a>(Vec<Part<'a>>);

impl<'a> NumberPattern<'a> {
    /// The pattern `text` is; none when it is not one ([`the module`](self)).
    pub fn parse(text: &'a str) -> Option<Self> {
        let mut rest = text.trim().strip_suffix(COUNT)?;
        let mut parts = Vec::new();
        while !rest.is_empty() {
            let at = rest.find(['{', '}']).unwrap_or(rest.len());
            let (said, from) = rest.split_at(at);
            if !said.is_empty() {
                parts.push(Part::Text(said));
            }
            if from.is_empty() {
                break;
            }
            let (field, after) = from.strip_prefix('{')?.split_once('}')?;
            parts.push(match field.trim().to_ascii_lowercase().as_str() {
                "potential" => Part::Potential,
                "page" => Part::Page,
                "column" => Part::Column,
                _ => return None,
            });
            rest = after;
        }
        let apart = match parts.last() {
            None => true,
            Some(Part::Text(t)) => !t.ends_with(|c: char| c.is_ascii_digit()),
            Some(_) => false,
        };
        apart.then_some(NumberPattern(parts))
    }

    /// The project's pattern, else that of its libraries, when it is one.
    pub fn of(doc: &'a Document) -> Option<Self> {
        Self::parse(doc.display.get(NUMBER_PATTERN_KEY).map_or(doc.said().settings.number_pattern.as_str(), String::as_str))
    }

    /// Whether it says where the net is.
    pub fn says_place(&self) -> bool {
        self.0.iter().any(|p| matches!(p, Part::Page | Part::Column))
    }

    /// What stands before the count for a net of `potential` on `page` in `column`. A net with no potential leaves out
    /// the mark after it too where nothing stands before: `{potential}-{n}` gives `07`, not `-07`.
    pub fn scope(&self, potential: Option<&str>, page: &str, column: &str) -> String {
        let mut out = String::new();
        let mut left_out = false;
        for p in &self.0 {
            match p {
                Part::Text(_) if left_out && out.is_empty() => {}
                Part::Text(t) => out.push_str(t),
                Part::Potential => out.push_str(potential.unwrap_or_default()),
                Part::Page => out.push_str(page),
                Part::Column => out.push_str(column),
            }
            left_out = matches!(p, Part::Potential) && potential.is_none();
        }
        out
    }
}
