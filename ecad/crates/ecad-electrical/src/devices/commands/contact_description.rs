//! `contactdescription`: the short text on a drawn device symbol that says what it is for (a contact: what it
//! switches, `Kills supply 1`). The contact table prints it beside that contact's rows.
//!
//! Excludes: drawing the table ([`crate::references::devices`]).

use ecad_model::{Op, Representation, RepresentationId, Subject, SymbolDescription};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::input::nullable;
use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;

/// Sets the description of a drawn device symbol (what a contact switches, at most 40 characters on one line), or
/// clears it with null. The contact table prints it beside that contact's rows. One transaction.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ContactdescriptionParams {
    /// The symbol (its representation ID, as `place` and `symbols` give it).
    pub representation: RepresentationId,
    /// The description, or null to clear it.
    #[serde(deserialize_with = "nullable")]
    #[schemars(required, with = "crate::commands::input::OrNull<String>")]
    pub text: Option<Option<String>>,
}

/// What `contactdescription` did.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct ContactdescriptionReply {
    /// Whether anything changed.
    pub changed: bool,
    /// The device's tag.
    pub tag: String,
    /// The description now (none: cleared).
    pub description: Option<String>,
}
impl Reply for ContactdescriptionReply {}

/// `contactdescription`: set or clear a drawn symbol's description.
pub enum Contactdescription {}
impl Request for Contactdescription {
    const ID: &'static str = "contactdescription";
    type Params = ContactdescriptionParams;
    type Reply = ContactdescriptionReply;
}

/// The op giving symbol `rid` the description `text` (empty or none clears); none when it already has it.
///
/// # Errors
/// No such symbol, not a device's symbol, or a text that is too long or more than one line.
pub fn plan(doc: &ecad_model::Document, rid: RepresentationId, text: Option<&str>) -> Result<(String, Option<Op>), CmdError> {
    let r = doc.representations().get(&rid).ok_or(CmdError::NotFound(ecad_model::Noun::Representation))?;
    let Subject::Device(c) = r.subject else {
        return Err(CmdError::refused("Only a device's symbol has a description."));
    };
    if r.form != ecad_model::Form::Symbol {
        return Err(CmdError::refused("Only a device's symbol has a description."));
    }
    let tag = crate::devices::tags::tag_words(doc, c);
    let description = match text.map(str::trim).filter(|t| !t.is_empty()) {
        Some(t) => Some(
            SymbolDescription::new(t)
                .map_err(|e| CmdError::refused(format!("A description is one line of at most {} characters ({e}).", ecad_model::MAX_DESCRIPTION)))?,
        ),
        None => None,
    };
    let op = (r.description != description).then(|| Op::ModifyRepresentation {
        id: rid,
        before: r.clone(),
        after: Representation { description, ..r.clone() },
    });
    Ok((tag, op))
}

impl Generic for Contactdescription {
    const TITLE: &'static str = "Contact Description";

    fn run(p: ContactdescriptionParams, cx: &mut Cx<'_>) -> Result<Outcome<ContactdescriptionReply>, CmdError> {
        let text = p.text.flatten();
        let (tag, op) = plan(cx.doc, p.representation, text.as_deref())?;
        let description = op
            .as_ref()
            .map_or_else(
                || cx.doc.representations().get(&p.representation).and_then(|r| r.description.clone()),
                |o| match o {
                    Op::ModifyRepresentation { after, .. } => after.description.clone(),
                    _ => None,
                },
            )
            .map(|d| d.to_string());
        let reply = ContactdescriptionReply { changed: op.is_some(), tag: tag.clone(), description };
        let label = if reply.description.is_some() { format!("Describe a symbol of {tag}") } else { format!("Clear a symbol description of {tag}") };
        Ok(Outcome::edit_if_any(label, op.into_iter().collect(), reply))
    }
}
