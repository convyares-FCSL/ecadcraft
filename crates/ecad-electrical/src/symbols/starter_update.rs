//! `starterupdate`: bring the built-in symbols a project embeds up to the library's current version.
//!
//! # Semantics
//! - A project embeds each built-in symbol once per version (by key and content hash, [`super::catalogue::embedded`]);
//!   every copy shares it. When the library's symbol changes, the project keeps the older version until it is updated.
//! - [`stale`] lists each embedded built-in that a copy or device uses and whose content hash is not the library's
//!   current one: its key, both hashes, and how many copies show it. A version nothing uses is not listed.
//! - [`plan`] moves every copy of those versions to the current one (embedding it when the project lacks it), keeping
//!   each copy's placement, texts and connection points by key; a point the new version lacks is refused in words, as a
//!   project symbol's update is. A version no copy and no device uses any more goes. One transaction, so one undo.
//!
//! Excludes: project symbols (`symbolupdate`), and a built-in the person edited into a project symbol.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::{DefinitionId, Document, IdAllocator, Item, ItemKind, Op};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::commands::run::{Access, Cx, Generic, Outcome, Reply, Request};
use crate::error::CmdError;
use crate::symbols::STARTER_LIBRARY;
use crate::symbols::catalogue;
use crate::symbols::commands::{Row, impact};

/// One embedded built-in that is not the library's current version.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct Stale {
    /// The built-in symbol's key (`terminal_block`).
    pub key: String,
    /// The embedded version's content hash.
    pub from: String,
    /// The library's current content hash.
    pub to: String,
    /// How many placed copies show the embedded version.
    pub copies: usize,
    /// The embedded version (its definition ID).
    pub definition: DefinitionId,
}

/// The embedded built-ins that differ from the library, in key order.
pub fn stale(doc: &Document) -> Vec<Stale> {
    let mut out: Vec<Stale> = doc
        .definitions()
        .iter()
        .filter_map(|(id, d)| {
            let o = d.origin.as_ref().filter(|o| o.library == STARTER_LIBRARY)?;
            let s = catalogue::of_definition(d)?;
            let now = s.definition().ok()?.origin.as_ref()?.content_hash;
            let copies = doc.items_using(*id).len();
            let used = copies > 0 || !doc.components_using(*id).is_empty();
            (used && o.content_hash != now).then(|| Stale {
                key: s.key.to_string(),
                from: o.content_hash.hex(),
                to: now.hex(),
                copies,
                definition: *id,
            })
        })
        .collect();
    out.sort_by(|a, b| a.key.cmp(&b.key).then(a.from.cmp(&b.from)));
    out
}

/// The ops moving every copy of the stale built-ins (of `keys` when given) to the library's current versions, and how
/// many copies move.
///
/// # Errors
/// Nothing is out of date; a key that names no out-of-date built-in; a copy that would lose a connection point.
pub fn plan(doc: &Document, ids: &mut IdAllocator, keys: Option<&[String]>) -> Result<(Vec<Op>, usize), CmdError> {
    let all = stale(doc);
    if let Some(k) = keys.and_then(|ks| ks.iter().find(|k| !all.iter().any(|s| s.key.eq_ignore_ascii_case(k.trim())))) {
        return Err(CmdError::refused(format!("{} is not an out-of-date built-in symbol.", k.chars().take(40).collect::<String>())));
    }
    let chosen: Vec<&Stale> = all.iter().filter(|s| keys.is_none_or(|ks| ks.iter().any(|k| s.key.eq_ignore_ascii_case(k.trim())))).collect();
    if chosen.is_empty() {
        return Err(CmdError::refused("Every built-in symbol in the project is the library's current one."));
    }
    let mut by_key: BTreeMap<&str, Vec<DefinitionId>> = BTreeMap::new();
    for s in &chosen {
        by_key.entry(s.key.as_str()).or_default().push(s.definition);
    }
    let mut ops = Vec::new();
    let mut moved = 0;
    for (key, olds) in by_key {
        let s = catalogue::by_key(key).ok_or(CmdError::refused("A built-in symbol is no longer in the library."))?;
        let new = s.definition()?;
        let target = crate::terminal_strips::commands::terminal_strips::definition_for(doc, ids, s, &mut ops)?;
        let rows = impact(doc, &olds, new);
        let refs: Vec<&Row> = rows.iter().collect();
        ops.extend(crate::symbols::commands::update_ops(doc, ids, &refs, target, new)?);
        moved += rows.len();
    }
    ops.extend(gone(doc, &chosen, &ops));
    ops.extend(crate::symbols::project::overrides_follow(doc, &ops));
    Ok((ops, moved))
}

/// The out-of-date versions nothing uses once `ops` are applied.
fn gone(doc: &Document, chosen: &[&Stale], ops: &[Op]) -> Vec<Op> {
    let mut items_leaving: BTreeMap<DefinitionId, BTreeSet<ecad_model::ItemId>> = BTreeMap::new();
    let mut devices_leaving: BTreeMap<DefinitionId, usize> = BTreeMap::new();
    for op in ops {
        if let Op::ModifyItem { id, before: Item { kind: ItemKind::Symbol(a), .. }, after: Item { kind: ItemKind::Symbol(b), .. } } = op
            && a.definition != b.definition
        {
            items_leaving.entry(a.definition).or_default().insert(*id);
        }
        if let Op::SetDeviceDefinition { before: Some(d), after, .. } = op
            && after.as_ref() != Some(d)
        {
            *devices_leaving.entry(*d).or_default() += 1;
        }
    }
    chosen
        .iter()
        .filter(|s| doc.items_using(s.definition).len() <= items_leaving.get(&s.definition).map_or(0, BTreeSet::len))
        .filter(|s| doc.components_using(s.definition).len() <= devices_leaving.get(&s.definition).copied().unwrap_or(0))
        .filter_map(|s| doc.definitions().get(&s.definition).map(|d| Op::RemoveDefinition { id: s.definition, definition: d.clone() }))
        .collect()
}

// ---------------------------------------------------------------------------------------------
// The command

/// Brings the project's embedded built-in symbols up to the library's current versions. With `preview`, only lists
/// those that differ.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StarterupdateParams {
    /// List only; change nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<bool>,
    /// Only these built-ins, by key (`terminal_block`); default every out-of-date one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keys: Option<Vec<String>>,
}

/// What `starterupdate` found, and how many copies it moved.
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
pub struct StarterupdateReply {
    /// The embedded built-ins that differ from the library (before the update).
    pub stale: Vec<Stale>,
    /// How many placed copies moved (0 with `preview`).
    pub updated: usize,
}
impl Reply for StarterupdateReply {}

/// `starterupdate`: update the project's built-in symbols from the library.
pub enum Starterupdate {}
impl Request for Starterupdate {
    const ID: &'static str = "starterupdate";
    type Params = StarterupdateParams;
    type Reply = StarterupdateReply;
}

impl Generic for Starterupdate {
    const TITLE: &'static str = "Update Built-in Symbols";
    const ACCESS: Access = Access::Edits;

    fn run(p: StarterupdateParams, cx: &mut Cx<'_>) -> Result<Outcome<StarterupdateReply>, CmdError> {
        let list = stale(cx.doc);
        if p.preview.unwrap_or(false) {
            return Ok(Outcome::answer(StarterupdateReply { stale: list, updated: 0 }));
        }
        let (ops, updated) = plan(cx.doc, cx.ids, p.keys.as_deref())?;
        Ok(Outcome::edit("Update built-in symbols from the library", ops, StarterupdateReply { stale: list, updated }))
    }
}
