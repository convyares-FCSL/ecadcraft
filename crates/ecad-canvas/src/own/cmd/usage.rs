// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! USAGE: how often the drawing uses each of its layers, blocks, text styles and line types, and which it doesn't. Nothing
//! changes.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde_json::{Value, json};

use super::params::{bad, str_param};
use super::reads::page;
use crate::own::doc::{Drawing, Entity, EntityKind, TextStyle};
use crate::own::session::{CommandSpec, Result, Session};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("usage", "Analyze Usage", usage)
            .params(
                "{type?: layers|blocks|textstyles|linetypes|all (default all), limit? (default 200), offset?} → {count, returned, offset, \
                 items: [{type, name, entities (on the page), blockEntities (in blocks), references (layers that name a line type), used \
                 (a block: some placed block on the page draws it), insideBlocksOnly, empty (nothing names it), unused (it could go), \
                 current?}], summary: {type: {total, used, insideBlocksOnly, empty, unused}}}",
            )
            .noundo(),
    ]
}

/// How often a name is used: on the page, in blocks, and by other names.
type Uses = HashMap<String, [usize; 3]>;

fn note(uses: &mut Uses, name: &str, by: usize) {
    uses.entry(name.to_lowercase()).or_default().get_mut(by).into_iter().for_each(|n| *n += 1);
}

fn by_layer_or_block(linetype: &str) -> bool {
    ["bylayer", "byblock"].iter().any(|v| linetype.eq_ignore_ascii_case(v))
}

/// The blocks drawn on the page, blocks in blocks too, in small letters.
fn drawn(d: &Drawing) -> HashSet<String> {
    let placed = |e: &Entity| if let EntityKind::Insert(i) = &e.kind { Some(i.block.to_lowercase()) } else { None };
    let mut next: Vec<String> = d.model.iter().filter_map(|e| placed(e)).collect();
    let mut found = HashSet::new();
    while let Some(name) = next.pop() {
        if let Some(b) = d.block(&name).filter(|_| !found.contains(&name)) {
            next.extend(b.entities.iter().filter_map(|e| placed(e)));
        }
        found.insert(name);
    }
    found
}

fn usage(s: &mut Session, p: &Value) -> Result<Value> {
    let kinds = match str_param(p, "type").unwrap_or("all").trim().to_ascii_lowercase().as_str() {
        "all" => None,
        "layer" | "layers" => Some("layers"),
        "block" | "blocks" => Some("blocks"),
        "textstyle" | "textstyles" => Some("textStyles"),
        "linetype" | "linetypes" => Some("linetypes"),
        _ => return Err(bad("usage", "`type` must be layers, blocks, textstyles, linetypes or all")),
    };
    let d = s.doc()?;
    let [mut layers, mut blocks, mut styles, mut linetypes] = [(); 4].map(|()| Uses::new());
    let on_page = d.model.iter().map(|e| (e, 0));
    for (e, by) in on_page.chain(d.blocks.values().flat_map(|b| b.entities.iter()).map(|e| (e, 1))) {
        note(&mut layers, &e.common.layer, by);
        if !by_layer_or_block(&e.common.linetype) {
            note(&mut linetypes, &e.common.linetype, by);
        }
        match &e.kind {
            EntityKind::Insert(i) => note(&mut blocks, &i.block, by),
            EntityKind::Text(t) => note(&mut styles, &t.style, by),
            _ => {}
        }
    }
    d.layers.iter().filter(|l| !by_layer_or_block(&l.linetype)).for_each(|l| note(&mut linetypes, &l.linetype, 2));
    let drawn = drawn(d);
    let mut items = Vec::new();
    let mut summary: BTreeMap<&str, BTreeMap<&str, usize>> = BTreeMap::new();
    // `current`: what a new shape gets. `own`: a name every drawing has.
    let mut tell = |[of, kind]: [&'static str; 2], name: &str, uses: &Uses, current: Option<bool>, own: bool| {
        let [page, block, references] = uses.get(&name.to_lowercase()).copied().unwrap_or_default();
        let empty = page + block + references == 0;
        let used = if kind == "block" { drawn.contains(&name.to_lowercase()) } else { !empty };
        let inside = used && block > 0 && page + references == 0;
        let unused = !used && !own && current != Some(true);
        let sums = summary.entry(of).or_default();
        for (what, is) in [("total", true), ("used", used), ("insideBlocksOnly", inside), ("empty", empty), ("unused", unused)] {
            *sums.entry(what).or_default() += usize::from(is);
        }
        if kinds.is_some_and(|k| k != of) {
            return;
        }
        let mut item = json!({
            "type": kind, "name": name, "entities": page, "blockEntities": block, "references": references,
            "used": used, "insideBlocksOnly": inside, "empty": empty, "unused": unused,
        });
        if let Some((o, current)) = item.as_object_mut().zip(current) {
            o.insert("current".into(), json!(current));
        }
        items.push(item);
    };
    let is = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
    let (layer, style, linetype) = (d.header.str("CLAYER", "0"), d.current_text_style(), d.header.str("CELTYPE", "ByLayer"));
    for l in &d.layers {
        tell(["layers", "layer"], &l.name, &layers, Some(is(&l.name, &layer)), l.name == "0" || is(&l.name, "Defpoints"));
    }
    for b in d.blocks.values() {
        tell(["blocks", "block"], &b.name, &blocks, None, false);
    }
    for t in &d.text_styles {
        tell(["textStyles", "textStyle"], &t.name, &styles, Some(is(&t.name, &style)), is(&t.name, &TextStyle::default().name));
    }
    for t in &d.linetypes {
        let own = by_layer_or_block(&t.name) || is(&t.name, "Continuous");
        tell(["linetypes", "linetype"], &t.name, &linetypes, Some(is(&t.name, &linetype)), own);
    }
    let mut out = page("usage", p, "items", items, 200)?;
    out.as_object_mut().into_iter().for_each(|o| drop(o.insert("summary".into(), json!(summary))));
    Ok(out)
}
