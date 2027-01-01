//! What cannot be so of what is said of a new cable ([`crate::cables::asked`]), in the words its command refuses it with.

use ecad_model::Document;

use crate::cables::CableField;
use crate::cables::asked::{Said, offered, too_few, type_name};
use crate::cables::commands::cables::{BadReason, bad_value, refuse_taken};
use crate::error::CmdError;

/// What of a [`Said`] cannot be so, each in words.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Wrong {
    pub tag: Option<String>,
    pub cable_type: Option<String>,
    pub length: Option<String>,
}

impl Wrong {
    /// The first of them.
    pub fn first(&self) -> Option<&str> {
        [&self.tag, &self.cable_type, &self.length].into_iter().find_map(|w| w.as_deref())
    }
}

/// What of `said` cannot be so for a new cable across `wires` wires.
pub fn wrong(doc: &Document, said: &Said, wires: usize) -> Wrong {
    let blank = |t: &str| t.trim().is_empty();
    let words = |r: Result<(), CmdError>| r.err().map(|e| e.to_string());
    let tag = said.tag.as_deref().map(|t| match blank(t) {
        true => Err(bad_value(CableField::Tag, t, &BadReason::Empty)),
        false => {
            ecad_model::naming::tag::enter(t, crate::defaults::print::tag_style(doc)).map_err(CmdError::from).and_then(|_| refuse_taken(doc, t, None))
        }
    });
    let cable_type = said.cable_type.as_deref().map(|t| match blank(t) {
        true => Err(CmdError::input("Type the name of the new cable type, such as H07RN-F 4G1.5.")),
        false => match offered(doc, Some(t)).len() {
            n if n > 0 && n < wires => Err(too_few(&type_name(doc, t), n, wires)),
            _ => Ok(()),
        },
    });
    let length = said.length.as_deref().filter(|t| !blank(t)).map(|t| match crate::cables::length_of(t) {
        Some(_) => Ok(()),
        None => Err(bad_value(CableField::Length, t, &BadReason::NotANumber)),
    });
    Wrong { tag: tag.and_then(words), cable_type: cable_type.and_then(words), length: length.and_then(words) }
}
