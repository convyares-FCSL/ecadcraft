// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! MATCHPROP: the look of one shape given to others. SELECTSIMILAR: the shapes that are like the selected ones.

use serde_json::{Value, json};

use super::params::{bad, hex, targets};
use super::select::is_locked;
use super::then::{SelectThen, Then};
use crate::own::doc::{Entity, EntityKind, Handle};
use crate::own::session::{Accept, CommandSpec, Input, Interactive, Prompt, Result, Session, Step};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("matchprop", "Match Properties", run)
            .menu(&["Modify", "Match Properties"])
            .alias(&["ma", "painter"])
            .params(
                "{source, targets?: [hex] (default: the selection), properties?: [name] (default all: color, layer, linetype, ltscale, \
                 lineweight, transparency, text (style, height, width, slant), polyline (width))} → {changed}",
            )
            .interactive(|_| Ok(Box::new(MatchM(None)))),
        CommandSpec::new("selectsimilar", "Select Similar", run_similar)
            .params("{handles? (default: the selection)} → selects every shape of the same kind, layer and block: {selected, handles}")
            .noundo()
            .interactive(|_| Ok(Box::new(SelectThen::new(Similar)))),
    ]
}

/// What can be given to another shape, by name.
const PROPERTIES: [(&str, fn(&Entity, &mut Entity)); 8] = [
    ("color", |from, to| to.common.color = from.common.color),
    ("layer", |from, to| to.common.layer.clone_from(&from.common.layer)),
    ("linetype", |from, to| to.common.linetype.clone_from(&from.common.linetype)),
    ("ltscale", |from, to| to.common.ltscale = from.common.ltscale),
    ("lineweight", |from, to| to.common.lineweight = from.common.lineweight),
    ("transparency", |from, to| to.common.transparency = from.common.transparency),
    ("text", |from, to| {
        if let (EntityKind::Text(from), EntityKind::Text(to)) = (&from.kind, &mut to.kind) {
            to.style.clone_from(&from.style);
            (to.height, to.width_factor, to.oblique) = (from.height, from.width_factor, from.oblique);
        }
    }),
    ("polyline", |from, to| {
        if let (EntityKind::LwPolyline(from), EntityKind::LwPolyline(to)) = (&from.kind, &mut to.kind) {
            to.const_width = from.const_width;
            if from.const_width > 0.0 {
                to.vertices.iter_mut().for_each(|v| (v.start_width, v.end_width) = (0.0, 0.0));
            }
        }
    }),
];

/// Gives the properties `wanted` of `source` to the others, and says how many changed.
fn give(s: &mut Session, source: Handle, to: &[Handle], wanted: impl Fn(&str) -> bool) -> Result<usize> {
    let d = s.doc_mut()?;
    let from = d.entity(source).ok_or_else(|| bad("matchprop", "no such source object"))?.as_ref().clone();
    let to: Vec<Handle> = to.iter().copied().filter(|h| *h != source && d.entity(*h).is_some() && !is_locked(d, *h)).collect();
    for h in &to {
        d.modify_entity(*h, |e| PROPERTIES.iter().filter(|(name, _)| wanted(name)).for_each(|(_, give)| give(&from, e)))?;
    }
    Ok(to.len())
}

fn run(s: &mut Session, p: &Value) -> Result<Value> {
    let source = p.get("source").filter(|v| !v.is_null()).ok_or_else(|| bad("matchprop", "`source` (object handle) is required"))?;
    let source = targets(s, &json!({ "handle": source }))?.first().copied().ok_or_else(|| bad("matchprop", "`source` is required"))?;
    let to = targets(s, &json!({ "handles": p.get("targets") }))?;
    let known = || PROPERTIES.map(|(name, _)| name).join(", ");
    let names: Option<Vec<&str>> = match p.get("properties") {
        None | Some(Value::Null) => None,
        Some(v) => {
            let names = v.as_array().and_then(|a| a.iter().map(Value::as_str).collect::<Option<Vec<_>>>());
            Some(names.ok_or_else(|| bad("matchprop", format!("`properties` must be a list of names: {}", known())))?)
        }
    };
    if let Some(name) = names.iter().flatten().find(|n| !PROPERTIES.iter().any(|(known, _)| known.eq_ignore_ascii_case(n))) {
        return Err(bad("matchprop", format!("unknown property `{name}` (known: {})", known())));
    }
    let wanted = |name: &str| names.as_ref().is_none_or(|n| n.iter().any(|n| n.eq_ignore_ascii_case(name)));
    Ok(json!({ "changed": give(s, source, &to, wanted)? }))
}

/// The shape whose look is given, once it is picked.
struct MatchM(Option<Handle>);

impl Interactive for MatchM {
    fn name(&self) -> &'static str {
        "MATCHPROP"
    }
    fn begin(&mut self, s: &mut Session) -> Result<Step> {
        if let [h] = s.selection()[..] {
            self.0 = Some(h);
        }
        s.set_selection(Vec::new());
        Ok(Step::Continue)
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        Prompt::new(if self.0.is_none() { "Select source object" } else { "Select destination object(s)" }, Accept::SELECT)
    }
    fn input(&mut self, s: &mut Session, i: Input) -> Result<Step> {
        match (self.0, i) {
            (None, Input::Pick(shapes)) => self.0 = shapes.first().copied(),
            (Some(source), Input::Pick(shapes)) => drop(give(s, source, &shapes, |_| true)?),
            (_, Input::Enter) => return Ok(Step::Done),
            _ => s.echo("*Invalid selection*"),
        }
        s.set_selection(Vec::new());
        Ok(Step::Continue)
    }
}

/// Selects every shape that shows and is like one of `to`.
fn select_similar(s: &mut Session, to: &[Handle]) -> Result<usize> {
    let block = |e: &Entity| if let EntityKind::Insert(i) = &e.kind { i.block.to_lowercase() } else { String::new() };
    let like = |e: &Entity| (e.kind.dxf_name(), e.common.layer.to_lowercase(), block(e));
    let d = s.doc()?;
    let wanted: Vec<_> = to.iter().filter_map(|h| d.entity(*h)).map(|e| like(e)).collect();
    if wanted.is_empty() {
        return Err(bad("selectsimilar", "select objects to match"));
    }
    let found: Vec<Handle> = d.model.iter().filter(|e| d.is_visible(e) && wanted.contains(&like(e))).map(|e| e.handle).collect();
    s.set_selection(found);
    Ok(s.selection().len())
}

fn run_similar(s: &mut Session, p: &Value) -> Result<Value> {
    let to = targets(s, p)?;
    let selected = select_similar(s, &to)?;
    Ok(json!({ "selected": selected, "handles": hex(&s.selection()), "message": format!("{selected} found") }))
}

struct Similar;

impl Then for Similar {
    fn name(&self) -> &'static str {
        "SELECTSIMILAR"
    }
    fn begin(&mut self, s: &mut Session, shapes: &[Handle]) -> Result<Step> {
        let found = select_similar(s, shapes)?;
        s.echo(format!("{found} found"));
        Ok(Step::Done)
    }
    fn prompt(&self, _s: &Session) -> Prompt {
        Prompt::new("Select objects", Accept::SELECT)
    }
    fn input(&mut self, _s: &mut Session, _shapes: &[Handle], _i: Input) -> Result<Step> {
        Ok(Step::Done)
    }
}
