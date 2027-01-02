//! The single-line commands that put down a symbol, of the project or of a library of this computer: `singlelinesymbol`,
//! `singlelinesupply` and `singlelineway`.

use ecad_canvas::{CommandSpec, Session};
use ecad_electrical::CmdError;
use ecad_electrical::commands::input::{Point, TextOrNumber};
use ecad_electrical::commands::run::Request;
use ecad_electrical::single_line::commands::{
    SingleLineEndReply, Singlelinesupply, SinglelinesupplyParams, Singlelinesymbol, SinglelinesymbolParams, SinglelinesymbolReply, Singlelineway,
    SinglelinewayParams, plan_end, plan_symbol, supply, way,
};
use ecad_electrical::single_line::{SUPPLY_SYMBOL, WAY_SYMBOL};
use ecad_electrical::symbols::catalogue;
use ecad_electrical::symbols::drawn::{Drawn, drawn};
use ecad_model::{Definition, DefinitionId, Document, PageId, SingleLine};

use crate::commands::input::{Command, Typed, typed};
use crate::commands::{in_project, plain_style};

/// The single-line commands with a typed input that read this computer's libraries.
pub(crate) const TYPED: &[Typed] = &[Typed::of::<Singlelinesymbol>(), Typed::of::<Singlelinesupply>(), Typed::of::<Singlelineway>()];

pub(crate) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new(Singlelinesymbol::ID, "Place Single-line Symbol", typed::<Singlelinesymbol>).interactive(super::tool::symbol).noundo(),
        CommandSpec::new(Singlelinesupply::ID, "Place Single-line Supply", typed::<Singlelinesupply>).interactive(super::tool::supply).noundo(),
        CommandSpec::new(Singlelineway::ID, "Place Single-line Way", typed::<Singlelineway>).interactive(super::tool::way).noundo(),
    ]
}

/// The symbol `text` names: a definition of the project by its ID, a project symbol by its key, `library:key`, or a symbol of ECAD's own.
///
/// # Errors
/// None is called so, or its library cannot be read.
pub(crate) fn symbol_named(p: &crate::Project, text: &str) -> Result<(Option<DefinitionId>, Definition), CmdError> {
    let (doc, text): (&Document, &str) = (p.ledger.document(), text.trim());
    if let Some((id, def)) = DefinitionId::parse(text).and_then(|id| Some((id, doc.definitions().get(&id)?))) {
        return Ok((Some(id), def.clone()));
    }
    if let Some(found) = crate::symbols::commands::project_symbol(p, text)? {
        return Ok(found);
    }
    let Some(own) = catalogue::by_key(text) else {
        return Err(CmdError::refused(format!("The project has no single-line symbol called {text}.")));
    };
    Ok(match drawn(doc, own)? {
        Drawn::Held(id, d) => (Some(id), d.clone()),
        d @ (Drawn::Here(_) | Drawn::Iso(_)) => (catalogue::embedded(doc, own), d.shared().as_ref().clone()),
    })
}

/// The key that [`symbol_named`] takes for the symbol whose own key is `key`: the project's, else a library's.
///
/// # Errors
/// No library here has it.
pub(crate) fn ready_made(p: &crate::Project, key: &str) -> Result<String, CmdError> {
    let is = |o: &super::next::Offered| o.key == key || o.definition.defaults.key.as_ref().is_some_and(|k| k.as_str() == key);
    let found = super::next::offered(p).into_iter().find(is).map(|o| o.key);
    found.ok_or_else(|| CmdError::refused(format!("No library here has the symbol {key}: name another in `symbol`.")))
}

/// Puts `is` down with the symbol named `symbol`, or with the ready-made one.
fn place_end(
    s: &mut Session, id: &'static str, label: &'static str, is: SingleLine, (symbol, ready): (Option<&str>, &str), (at, on): (Point, Option<PageId>),
) -> Result<SingleLineEndReply, CmdError> {
    let reply = in_project(s, |p, pg, page| {
        let named = symbol.map_or_else(|| ready_made(p, ready), |t| Ok(t.to_string()))?;
        let (held, definition) = symbol_named(p, &named)?;
        let style = plain_style(p);
        let (ops, reply) = plan_end(p.ledger.document(), &mut p.ids, style, on.unwrap_or(page), held, definition, is, at)?;
        p.apply_edit(pg, id, label, ops)?;
        Ok(reply)
    })?;
    s.echo(reply.message.clone());
    Ok(reply)
}

impl Command for Singlelinesupply {
    fn run(p: SinglelinesupplyParams, s: &mut Session) -> Result<SingleLineEndReply, CmdError> {
        let is = supply(p.name.as_deref())?;
        place_end(s, Self::ID, "Place single-line supply", is, (p.symbol.as_deref(), SUPPLY_SYMBOL), (p.at, p.page))
    }
}

impl Command for Singlelineway {
    fn run(p: SinglelinewayParams, s: &mut Session) -> Result<SingleLineEndReply, CmdError> {
        let text = |v: &Option<TextOrNumber>| v.as_ref().map(TextOrNumber::text);
        let is = way(p.name.as_deref(), text(&p.power).as_deref(), text(&p.current).as_deref(), p.spare.unwrap_or(false))?;
        place_end(s, Self::ID, "Place single-line way", is, (p.symbol.as_deref(), WAY_SYMBOL), (p.at, p.page))
    }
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
