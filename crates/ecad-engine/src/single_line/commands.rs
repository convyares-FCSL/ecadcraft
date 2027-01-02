//! `singlelinesymbol`: a device's single-line symbol, of the project or of a library of this computer.

use ecad_canvas::{CommandSpec, Session};
use ecad_electrical::CmdError;
use ecad_electrical::commands::run::Request;
use ecad_electrical::single_line::commands::{Singlelinesymbol, SinglelinesymbolParams, SinglelinesymbolReply, plan_symbol};
use ecad_model::{Definition, DefinitionId, Document};

use crate::commands::input::{Command, Typed, typed};
use crate::commands::{in_project, plain_style};

/// The single-line commands with a typed input that read this computer's libraries.
pub(crate) const TYPED: &[Typed] = &[Typed::of::<Singlelinesymbol>()];

pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![CommandSpec::new(Singlelinesymbol::ID, "Place Single-line Symbol", typed::<Singlelinesymbol>).interactive(super::tool::symbol).noundo()]
}

/// The symbol `text` names: a definition of the project by its ID, a project symbol by its key, or `library:key`.
///
/// # Errors
/// None is called so, or its library cannot be read.
pub(crate) fn symbol_named(p: &crate::Project, text: &str) -> Result<(Option<DefinitionId>, Definition), CmdError> {
    let (doc, text): (&Document, &str) = (p.ledger.document(), text.trim());
    if let Some((id, def)) = DefinitionId::parse(text).and_then(|id| Some((id, doc.definitions().get(&id)?))) {
        return Ok((Some(id), def.clone()));
    }
    crate::symbols::commands::project_symbol(p, text)?
        .ok_or_else(|| CmdError::refused(format!("The project has no single-line symbol called {text}.")))
}

impl Command for Singlelinesymbol {
    fn run(params: SinglelinesymbolParams, s: &mut Session) -> Result<SinglelinesymbolReply, CmdError> {
        let reply = in_project(s, |p, pg, page| {
            let (held, symbol) = symbol_named(p, &params.symbol)?;
            let style = plain_style(p);
            let (ops, reply) = plan_symbol(&p.ledger, &mut p.ids, &mut p.indexes.tag_high, style, page, held, symbol, &params)?;
            p.apply_edit(pg, Self::ID, "Place single-line symbol", ops)?;
            Ok(reply)
        })?;
        s.echo(reply.message.clone());
        Ok(reply)
    }
}
