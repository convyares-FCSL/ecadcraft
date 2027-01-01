//! The devices a search finds, the starter symbol a key names, and a typed property as it is stored. What `symbols`, `devices` and
//! `deviceprops` answer is [`crate::devices::commands::listed`].

use super::*;

pub use crate::devices::commands::listed::{
    DevicePoint, DeviceProps, DeviceRow, DeviceSymbol, DevicesReply, RatingFieldRow, RatingSource, SymbolRow, SymbolsReply,
};

/// Whether device tag `t` matches a search `query`: `-k` and `k1` find `-K01`,
/// `-K10`…
pub(crate) fn tag_matches(t: &str, query: &str) -> bool {
    let q = query.trim().trim_start_matches('-').to_uppercase();
    if q.is_empty() {
        return true;
    }
    match (tag::parse(t), tag::parse(&q)) {
        (Some((p, n)), Some((qp, qn))) => p == qp && n.to_string().starts_with(&qn.to_string()),
        (Some((p, _)), None) => p.starts_with(&q) && q.chars().all(|c| c.is_ascii_alphabetic()),
        _ => tag::key(t).starts_with(&q),
    }
}

/// Every device (a component with a tag) whose tag matches `query` (or every one), ordered by
/// prefix, then number, then ID.
pub fn devices(doc: &Document, query: Option<&str>) -> Vec<DeviceId> {
    // Through the tag index: untagged components are never visited.
    let mut v: Vec<(String, u64, String, DeviceId)> = doc
        .tagged()
        .filter_map(|(_, id)| {
            let t = doc.devices().get(&id)?.tag()?;
            if query.is_some_and(|q| !tag_matches(t, q)) {
                return None;
            }
            let (p, n) = tag::parse(t).unwrap_or_else(|| (tag::key(t), 0));
            Some((p, n, t.to_string(), id))
        })
        .collect();
    v.sort();
    // Sub-parts by their printed name (`-B07 X01`), after the tagged devices.
    let bare = |s: &str| s.trim().trim_start_matches('-').to_lowercase();
    let mut subs: Vec<(String, DeviceId)> = doc
        .devices()
        .iter()
        .filter(|(_, d)| d.part_of.is_some())
        .filter_map(|(id, _)| Some((crate::devices::tags::tag_shown_of(doc, *id)?, *id)))
        .filter(|(t, _)| query.is_none_or(|q| bare(t).starts_with(&bare(q))))
        .collect();
    subs.sort();
    v.extend(subs.into_iter().map(|(t, id)| (String::new(), u64::MAX, t, id)));
    // A typed half tag (`-X10.S`, `-X10.P:3`) finds its
    // connector.
    if v.is_empty()
        && let Some(Ok((c, Some(_), _))) = query.and_then(|q| crate::connectors::resolve(doc, q))
    {
        return vec![c];
    }
    v.into_iter().map(|(_, _, _, id)| id).collect()
}

/// The device a starter symbol `key` names.
///
/// # Errors
/// Refused when no starter has that key.
pub fn starter(key: &str) -> Result<&'static Starter, CmdError> {
    symbols::catalogue::by_key(key).ok_or_else(|| CmdError::not_found("symbol", format!("No symbol \"{}\". Type List to see them.", key.trim())))
}

/// A device property value as stored: trimmed; `location` with a leading `+`,
/// `function` with a leading `=`; empty clears it. Tags go through [`ecad_model::naming::tag::normalise`].
///
/// # Errors
/// Refused when the value is too long or holds a control character.
pub(crate) fn property_value(doc: &Document, key: &str, value: Option<&str>) -> Result<Option<String>, CmdError> {
    let Some(v) = value.map(str::trim).filter(|v| !v.is_empty()) else { return Ok(None) };
    if key == TAG_KEY {
        return tag::normalise(v, crate::defaults::print::tag_style(doc)).map(Some).map_err(CmdError::from);
    }
    if v.chars().count() > MAX_PROPERTY_CHARS || v.chars().any(char::is_control) {
        return Err(CmdError::refused(format!("`{key}` can be at most {MAX_PROPERTY_CHARS} characters, with no control characters")));
    }
    Ok(Some(match key {
        "location" if !v.starts_with('+') => format!("+{v}"),
        "function" if !v.starts_with('=') => format!("={v}"),
        _ => v.to_string(),
    }))
}
