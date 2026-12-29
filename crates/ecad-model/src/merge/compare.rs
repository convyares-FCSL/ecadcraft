//! Two states compared field by field, for the list of what changed between two revisions.
//!
//! # Semantics
//! - It reads an object's fields as the merge does, so a field has one name and one way to be shown: each field whose
//!   value differs is one [`FieldChange`], with its words and what it was and is.
//! - A device's type is the exception: a merge asks about it in one question, and here each of its values, a rating or what is kept
//!   beside the ratings, is listed by itself (`device_types`).
//! - Only the objects asked for are read, and only one that both states hold: what was added or removed whole has no
//!   fields to list.
//! - The revision rows are not compared: they are the project's history.
//!
//! This module excludes which objects differ ([`crate::document::diff`]) and how the list groups and words them
//! (ecad-electrical).

use std::collections::BTreeMap;

use super::state::{Ctx, Inputs, Obj, Scope, name_of};
use crate::Document;
use crate::document::project::REVISIONS_KEY;
use crate::naming::tag::HighWater;

/// One field with another value in the later state.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldChange {
    /// The object it is on.
    pub object: Obj,
    /// The field's key: `wire_type`, `prop.colour`.
    pub key: String,
    /// The field in words: `wire type`.
    pub field: String,
    /// What it was; `None` where it was not set.
    pub was: Option<String>,
    /// What it is; `None` where it is not set.
    pub now: Option<String>,
}

/// The fields of `objects` that differ between `from` and `to`, object by object in the order asked.
pub fn fields_between(from: &Document, to: &Document, objects: &[Obj]) -> Vec<FieldChange> {
    let refused = || super::state::RuleError::from("a comparison changes nothing");
    let (scope, high, none) = (Scope::default(), HighWater::default(), BTreeMap::new());
    let inp = Inputs {
        ancestor: from,
        target: from,
        source: to,
        scope: &scope,
        target_name: "",
        source_name: "",
        keep_project_key: &|k| !k.starts_with(REVISIONS_KEY),
        high: &high,
        edit_rule: &|_, _, _| Err(refused()),
        join: &|_, _, _| Err(refused()),
    };
    let mut ctx = Ctx::new(&inp, &none);
    ctx.comparing = true;
    super::conflicts::merge_objects(&mut ctx, &mut Document::default(), objects);
    let docs = [to, from];
    let mut names: BTreeMap<Obj, String> = BTreeMap::new();
    ctx.conflicts
        .into_iter()
        .map(|c| {
            let name = names.entry(c.object).or_insert_with(|| name_of(&docs, c.object));
            let old_name = name_of(&[from], c.object);
            let words = |w: &str| w.strip_prefix(" \u{b7} ").map(str::to_string);
            let field = c.what.strip_prefix(old_name.as_str()).and_then(words).or_else(|| c.what.strip_prefix(name.as_str()).and_then(words));
            FieldChange {
                object: c.object,
                key: c.id.split_once('/').map_or_else(String::new, |(_, k)| k.to_string()),
                field: field.unwrap_or(c.what),
                was: value(c.target),
                now: value(c.source),
            }
        })
        .collect()
}

/// A value as the merge shows it, without its quotes; an unset one is none.
fn value(shown: String) -> Option<String> {
    let t = shown.strip_prefix('"').and_then(|t| t.strip_suffix('"')).unwrap_or(&shown);
    (!t.is_empty() && t != "(none)").then(|| t.to_string())
}
