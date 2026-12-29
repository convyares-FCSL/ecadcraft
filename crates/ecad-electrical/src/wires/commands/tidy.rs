//! `tidywires`: draw wires' lines again, clear, straight and apart, without changing the circuit.

use std::collections::BTreeSet;

use ecad_model::RouteId;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::run::{Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;
use crate::wires::routes::RouteEdits;
use crate::wires::tidy;

/// Draws these lines of the active page again: clear of symbols and of other lines, 2.5 mm from the lines beside them, with as
/// few corners as that takes. Their ends, the T's on them, the wires, their order and their numbers stay; a line that is tidy
/// already keeps its shape.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TidywiresParams {
    /// The lines, by their IDs.
    pub routes: Vec<RouteId>,
}

/// What `tidywires` did.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct TidywiresReply {
    /// How many lines were drawn again.
    pub changed: usize,
    /// The same, in words.
    pub message: Option<String>,
}
impl Reply for TidywiresReply {}

/// `tidywires`: draw lines again.
pub enum Tidywires {}
impl Request for Tidywires {
    const ID: &'static str = "tidywires";
    type Params = TidywiresParams;
    type Reply = TidywiresReply;
}

/// What tidying `asked` lines came to, in words.
fn words(asked: usize, changed: usize) -> String {
    let wires = if changed == 1 { "1 wire".to_string() } else { format!("{changed} wires") };
    match (changed, asked - changed) {
        (0, _) => "Nothing to tidy.".to_string(),
        (_, 0) => format!("Tidied {wires}."),
        (_, 1) => format!("Tidied {wires}; 1 was tidy already."),
        (_, rest) => format!("Tidied {wires}; {rest} were tidy already."),
    }
}

impl Generic for Tidywires {
    const TITLE: &'static str = "Tidy Wires";

    fn run(p: TidywiresParams, cx: &mut Cx<'_>) -> Result<Outcome<TidywiresReply>, CmdError> {
        let page = cx.page.ok_or(CmdError::NotFound(ecad_model::Noun::Page))?;
        let lines: BTreeSet<RouteId> = p.routes.into_iter().collect();
        if lines.is_empty() {
            return Err(CmdError::refused("Pick the wires to tidy."));
        }
        if let Some(r) = lines.iter().find(|r| cx.doc.routes().get(r).is_none_or(|x| x.page != page)) {
            return Err(CmdError::not_found("wire", format!("No line {} on this page.", r.hex())));
        }
        let tidied = tidy::tidy(cx.doc, page, &lines);
        let changed = tidied.len();
        let mut edits = RouteEdits::new(cx.doc);
        for (r, after) in tidied {
            if let Some(route) = edits.get(r) {
                *route = after;
            }
        }
        let reply = TidywiresReply { changed, message: Some(words(lines.len(), changed)) };
        Ok(Outcome::edit_if_any("Tidy wires", edits.ops(), reply).echo_message())
    }
}
