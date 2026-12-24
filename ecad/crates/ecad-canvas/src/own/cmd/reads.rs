// Adapted from CADCraft, Copyright (c) 2026 ArtCraft Team and the CADCraft contributors, MIT OR Apache-2.0.
//! What an agent reads of the drawing in front: its shapes, its texts, a summary, its settings. Nothing changes.

use std::collections::{BTreeMap, HashSet};

use serde_json::{Value, json};

use super::params::{bad, bool_or, hex, points_param, str_param};
use crate::own::doc::{Drawing, Entity, EntityKind, Layer, Transparency};
use crate::own::geom::{Bounds2, Vec2};
use crate::own::pick::select_window;
use crate::own::session::{CommandSpec, Result, Session, always, to_degrees};

pub(super) fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("drawing.inspect", "Inspect Drawing", inspect).params("{entities?: bool (default true), limit? (default 200)}").noundo(),
        CommandSpec::new("entities", "Query Entities", entities)
            .params(
                "{type?, layer?, window?: [[x, y], [x, y]], crossing?: bool (default true; false: entirely inside), selected?: bool, \
                 limit? (default 500), offset?} → {count (all that match), returned, offset, entities}",
            )
            .noundo(),
        CommandSpec::new("texts", "Query Texts", texts)
            .params(
                "{contains?, layer?, window?: [[x, y], [x, y]] (round where they stand), limit? (default 200), offset?} → {count, \
                 returned, offset, texts: [{handle, type, layer, text, at, height, rotation (degrees), style}]}",
            )
            .noundo(),
        CommandSpec::new("getvar", "Get Variable", getvar).params("{name}").enabled(always).noundo().transparent(),
    ]
}

/// The value of a parameter that may be left out; `null` is left out.
fn given<'a>(p: &'a Value, key: &str) -> Option<&'a Value> {
    p.get(key).filter(|v| !v.is_null())
}

fn word(cmd: &str, p: &Value, key: &str) -> Result<Option<String>> {
    given(p, key).map(|v| v.as_str().map(str::to_lowercase).ok_or_else(|| bad(cmd, format!("`{key}` must be a string")))).transpose()
}

pub(super) fn count(cmd: &str, p: &Value, key: &str, default: usize) -> Result<usize> {
    given(p, key).map_or(Ok(default), |v| {
        let n = v.as_u64().ok_or_else(|| bad(cmd, format!("`{key}` must be a whole number, 0 or more")))?;
        Ok(usize::try_from(n).unwrap_or(usize::MAX))
    })
}

/// A size above 0, for how near two points are one.
pub(super) fn tolerance(cmd: &str, d: &Drawing, p: &Value) -> Result<f64> {
    if let Some(v) = given(p, "tolerance") {
        return v.as_f64().filter(|t| t.is_finite() && *t > 0.0).ok_or_else(|| bad(cmd, "`tolerance` must be a positive number"));
    }
    let extents = d.extents();
    let across = if extents.is_empty() { 0.0 } else { extents.min.dist(extents.max) };
    Ok(if across.is_finite() { (across * 1e-9).max(1e-12) } else { 1e-12 })
}

/// The part of a long list that was asked for, under `name`, and how long the list is.
pub(super) fn page(cmd: &str, p: &Value, name: &str, all: Vec<Value>, most: usize) -> Result<Value> {
    let (limit, offset, count) = (count(cmd, p, "limit", most)?, count(cmd, p, "offset", 0)?, all.len());
    let page: Vec<Value> = all.into_iter().skip(offset).take(limit).collect();
    Ok(json!({ "count": count, "returned": page.len(), "offset": offset, name: page }))
}

fn window(cmd: &str, p: &Value) -> Result<Option<Bounds2>> {
    if given(p, "window").is_none() {
        return Ok(None);
    }
    let corners = points_param(p, "window").and_then(|w| <[Vec2; 2]>::try_from(w).ok());
    corners.map(|[a, b]| Some(Bounds2::new(a, b))).ok_or_else(|| bad(cmd, "`window` must be two corner points [[x0, y0], [x1, y1]]"))
}

/// The shapes the parameters `type`, `layer`, `window` and `crossing` ask for.
pub(super) fn asked<'a>(cmd: &str, d: &'a Drawing, p: &Value) -> Result<impl Iterator<Item = &'a Entity>> {
    let (kind, layer) = (word(cmd, p, "type")?, word(cmd, p, "layer")?);
    let crossing = given(p, "crossing").map_or(Ok(true), |v| v.as_bool().ok_or_else(|| bad(cmd, "`crossing` must be true or false")))?;
    let inside: Option<HashSet<_>> = window(cmd, p)?.map(|w| select_window(d, w, crossing).into_iter().collect());
    Ok(d.model.iter().map(|e| &**e).filter(move |e| {
        kind.as_ref().is_none_or(|k| e.kind.type_name().eq_ignore_ascii_case(k) || e.kind.dxf_name().eq_ignore_ascii_case(k))
            && layer.as_ref().is_none_or(|l| e.common.layer.to_lowercase() == *l)
            && inside.as_ref().is_none_or(|i| i.contains(&e.handle))
    }))
}

fn summary(e: &Entity) -> Value {
    let transparency = match e.common.transparency {
        Transparency::Percent(p) => json!(p),
        by => json!(by.name()),
    };
    json!({
        "handle": e.handle.hex(), "type": e.kind.type_name(), "layer": e.common.layer, "color": e.common.color.name(),
        "transparency": transparency, "geometry": e.kind,
    })
}

fn entities(s: &mut Session, p: &Value) -> Result<Value> {
    let only = bool_or(p, "selected", false).then(|| s.selection());
    let found = asked("entities", s.doc()?, p)?.filter(|e| only.as_ref().is_none_or(|o| o.contains(&e.handle)));
    page("entities", p, "entities", found.map(summary).collect(), 500)
}

fn texts(s: &mut Session, p: &Value) -> Result<Value> {
    let contains = word("texts", p, "contains")?;
    let window = window("texts", p)?;
    let layer = word("texts", p, "layer")?;
    let read = |e: &Entity| {
        let EntityKind::Text(t) = &e.kind else { return None };
        let (value, at) = (t.value.trim(), t.insert.xy());
        let wanted = !value.is_empty()
            && layer.as_ref().is_none_or(|l| e.common.layer.to_lowercase() == *l)
            && contains.as_ref().is_none_or(|c| value.to_lowercase().contains(c))
            && window.is_none_or(|w| w.contains(at));
        wanted.then(|| {
            json!({
                "handle": e.handle.hex(), "type": "Text", "layer": e.common.layer, "text": value, "at": [at.x, at.y],
                "height": t.height, "rotation": to_degrees(t.rotation), "style": t.style,
            })
        })
    };
    page("texts", p, "texts", s.doc()?.model.iter().filter_map(|e| read(e)).collect(), 200)
}

fn inspect(s: &mut Session, p: &Value) -> Result<Value> {
    let limit = count("drawing.inspect", p, "limit", 200)?;
    let st = s.state()?;
    let d = &st.doc;
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    d.model.iter().for_each(|e| *counts.entry(e.kind.type_name()).or_default() += 1);
    let extents = d.extents();
    let layer =
        |l: &Layer| json!({ "name": l.name, "on": l.on, "frozen": l.frozen, "locked": l.locked, "color": l.color.name(), "linetype": l.linetype });
    let mut out = json!({
        "title": st.title,
        "path": st.path,
        "dirty": st.is_dirty(),
        "entityCount": d.model.len(),
        "counts": counts,
        "extents": (!extents.is_empty()).then_some([[extents.min.x, extents.min.y], [extents.max.x, extents.max.y]]),
        "layers": d.layers.iter().map(layer).collect::<Vec<_>>(),
        "currentLayer": d.header.str("CLAYER", "0"),
        "linetypes": d.linetypes.iter().map(|l| &l.name).collect::<Vec<_>>(),
        "textStyles": d.text_styles.iter().map(|t| &t.name).collect::<Vec<_>>(),
        "blocks": d.blocks.keys().filter(|k| !k.starts_with('*')).collect::<Vec<_>>(),
        "selection": hex(&st.selection),
        "undo": st.undo.iter().rev().take(20).map(|u| &u.label).collect::<Vec<_>>(),
        "view": { "center": [st.view().center.x, st.view().center.y], "height": st.view().height },
    });
    if bool_or(p, "entities", true)
        && let Some(o) = out.as_object_mut()
    {
        o.insert("entities".into(), d.model.iter().take(limit).map(|e| summary(e)).collect());
    }
    Ok(out)
}

/// The value of a setting by AutoCAD's name: the canvas's own, else what the drawing keeps under that name.
fn setting(s: &Session, name: &str) -> Option<Value> {
    let st = s.drafting_settings();
    let switch = |on: bool| json!(i32::from(on));
    let point = |p: Vec2| json!([p.x, p.y, 0.0]);
    let extents = |s: &Session| s.doc().ok().map(Drawing::extents);
    Some(match name {
        "OSMODE" => json!(st.osmode),
        "ORTHOMODE" => switch(st.orthomode),
        "POLARANG" => json!(to_degrees(st.polarang)),
        "GRIDMODE" => switch(st.gridmode),
        "SNAPMODE" => switch(st.snapmode),
        "SNAPUNIT" => json!([st.snapunit.x, st.snapunit.y]),
        "GRIDUNIT" => json!([st.gridunit.x, st.gridunit.y]),
        "GRIDMAJOR" => json!(st.gridmajor),
        "LWDISPLAY" => switch(st.lwdisplay),
        "PICKBOX" => json!(st.pickbox),
        "APERTURE" => json!(st.aperture),
        "PICKADD" => switch(st.pickadd),
        "COPYMODE" => switch(st.copymode),
        "LASTPOINT" => point(s.last_point),
        "VIEWCTR" => point(s.state().ok()?.view().center),
        "VIEWSIZE" => json!(s.state().ok()?.view().height),
        "EXTMIN" => point(extents(s)?.min),
        "EXTMAX" => point(extents(s)?.max),
        "DWGNAME" => json!(s.state().ok()?.title),
        "DBMOD" => switch(s.state().ok()?.is_dirty()),
        _ => serde_json::to_value(s.doc().ok()?.header.get(name)?).ok()?,
    })
}

fn getvar(s: &mut Session, p: &Value) -> Result<Value> {
    let name = str_param(p, "name").ok_or_else(|| bad("getvar", "`name` is required"))?.trim();
    let value = setting(s, &name.to_ascii_uppercase()).ok_or_else(|| bad("getvar", format!("unknown variable `{name}`")))?;
    Ok(json!({ "name": name.to_ascii_uppercase(), "value": value }))
}
