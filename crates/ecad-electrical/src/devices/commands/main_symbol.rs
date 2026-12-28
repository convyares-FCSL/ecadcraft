//! `mainsymbol`: make one of a device's additional main symbols its main symbol. The main one it had
//! becomes an additional main symbol in the same edit, so which drawing is main stays stored data.
//!
//! Excludes: placing an additional main symbol (`place` joining a main symbol to a device that has one,
//! [`crate::devices::placing`]).

use ecad_model::{Op, PartRole, RepresentationId, Role, Subject};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;

/// Makes an additional main symbol its device's main symbol: the contact table, the references and the
/// numbering follow it, and the main symbol the device had becomes an additional one.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MainsymbolParams {
    /// The additional main symbol (its representation ID, as `place` and `symbols` give it).
    pub representation: RepresentationId,
}

/// What `mainsymbol` did.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct MainsymbolReply {
    /// The device's tag.
    pub tag: String,
    /// Its main symbol now.
    pub main: RepresentationId,
    /// The main symbol it had, now an additional one (none when it had none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub was: Option<RepresentationId>,
}
impl Reply for MainsymbolReply {}

/// `mainsymbol`: swap which drawing is a device's main symbol.
pub enum Mainsymbol {}
impl Request for Mainsymbol {
    const ID: &'static str = "mainsymbol";
    type Params = MainsymbolParams;
    type Reply = MainsymbolReply;
}

impl Generic for Mainsymbol {
    const TITLE: &'static str = "Main Symbol";

    fn run(p: MainsymbolParams, cx: &mut Cx<'_>) -> Result<Outcome<MainsymbolReply>, CmdError> {
        let doc = cx.doc;
        let rid = p.representation;
        let r = doc.representations().get(&rid).ok_or(CmdError::NotFound(ecad_model::Noun::Representation))?;
        let Subject::Device(c) = r.subject else {
            return Err(CmdError::refused("That is not a device's symbol."));
        };
        let tag = crate::devices::tags::tag_words(doc, c);
        if r.role.part() != Some(PartRole::Additional) {
            return Err(CmdError::refused(format!("That symbol is not an additional main symbol of {tag}.")));
        }
        let was = crate::symbols::reps::main_symbol(doc, c);
        // It takes the part the main one had; with none left, its own symbol's part.
        let part = was
            .and_then(|m| doc.representations().get(&m))
            .and_then(|m| m.role.part())
            .or_else(|| crate::devices::tags::rep_definition(doc, r).map(|(d, _)| d.part_role))
            .unwrap_or(PartRole::Head);
        let mut ops =
            vec![Op::ModifyRepresentation { id: rid, before: r.clone(), after: ecad_model::Representation { role: Role::Part(part), ..r.clone() } }];
        if let Some(m) = was.and_then(|m| doc.representations().get(&m).map(|x| (m, x))) {
            ops.push(Op::ModifyRepresentation {
                id: m.0,
                before: m.1.clone(),
                after: ecad_model::Representation { role: Role::Part(PartRole::Additional), ..m.1.clone() },
            });
        }
        let reply = MainsymbolReply { tag: tag.clone(), main: rid, was };
        Ok(Outcome::edit_if_any(format!("Make this the main symbol of {tag}"), ops, reply))
    }
}
