//! What changed in an object, as a record holds it: the fields that differ, each with its old and its new value.
//!
//! # Semantics
//! - **One way for every kind of object.** The change is worked out between the two records of the object, as their types
//!   write them, so a field added to a record is in the change of it with nothing more to write.
//! - **A field** is changed as one value when its value is one: text, a number, a word, a point (two numbers). A record or
//!   a map inside the object is changed field by field and entry by entry, a list by its entries.
//! - **An entry of a list** is known by its `id` where it has one, else by what it is. An entry that stays is changed in
//!   its place, field by field; the ones that come and go are runs ([`Run`]): where, what goes out, what comes in.
//! - A change reads both ways: from the object as it was to the object as it is, and back. Either way every old value is
//!   compared with the one it finds, and the first that differs refuses the change.
//! - The cost follows the size of the object (its lists: n log n), never that of the project.
//!
//! This module excludes which object an op changes and the types of the records: those are in [`crate::records`].

use std::collections::HashMap;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

/// One step into an object: a field (or a map's key), or a place in a list, from 0.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Key {
    Index(u64),
    Field(String),
}

/// Entries of a list that change together.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Run {
    /// The place of the first, from 0, in the list as it was.
    pub index: u64,
    /// The entries there before, left out when none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub out: Vec<Value>,
    /// The entries there after, left out when none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub r#in: Vec<Value>,
}

/// One field's change.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FieldChange {
    /// A list's entries. The places of `runs` are in the list as it was, in order.
    List(ListChange),
    /// A value; a side left out is a field that is not there.
    Value(ValueChange),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ListChange {
    pub field: Vec<Key>,
    pub runs: Vec<Run>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ValueChange {
    pub field: Vec<Key>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "there")]
    pub from: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "there")]
    pub to: Option<Value>,
}

/// A value that is there, `null` included.
fn there<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(d).map(Some)
}

/// Everything that changed in an object, in the order it is applied.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Changes(pub Vec<FieldChange>);

impl PartialEq for Changes {
    fn eq(&self, other: &Self) -> bool {
        let all = |a: &[Value], b: &[Value]| a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b));
        self.0.len() == other.0.len()
            && self.0.iter().zip(&other.0).all(|(a, b)| match (a, b) {
                (FieldChange::Value(a), FieldChange::Value(b)) => {
                    a.field == b.field && same_side(a.from.as_ref(), b.from.as_ref()) && same_side(a.to.as_ref(), b.to.as_ref())
                }
                (FieldChange::List(a), FieldChange::List(b)) => {
                    a.field == b.field
                        && a.runs.len() == b.runs.len()
                        && a.runs.iter().zip(&b.runs).all(|(a, b)| a.index == b.index && all(&a.out, &b.out) && all(&a.r#in, &b.r#in))
                }
                _ => false,
            })
    }
}

/// Whether two values are one value in a record: numbers by what they are, not by how they are written (`5` and `5.0`).
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) if a.is_f64() || b.is_f64() => a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b)),
        (Value::Object(a), Value::Object(b)) => a.len() == b.len() && a.iter().all(|(k, a)| b.get(k).is_some_and(|b| same(a, b))),
        _ => a == b,
    }
}

fn same_side(a: Option<&Value>, b: Option<&Value>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => same(a, b),
        (None, None) => true,
        _ => false,
    }
}

/// Whether an array is one value: a point.
fn is_point(a: &[Value]) -> bool {
    a.len() == 2 && a.iter().all(Value::is_number)
}

/// Whether both values have parts to change one by one, of the same sort.
fn both_have_parts(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Object(_), Value::Object(_)) => true,
        (Value::Array(a), Value::Array(b)) => !is_point(a) && !is_point(b),
        _ => false,
    }
}

impl Changes {
    /// What differs from `before` to `after`, the records of one object; `None` is no object.
    ///
    /// # Errors
    /// A record that cannot be written as JSON.
    pub fn between<R: Serialize>(before: Option<&R>, after: Option<&R>) -> Result<Changes, serde_json::Error> {
        let [before, after] = [before, after].map(|r| r.map(serde_json::to_value).transpose());
        let (before, after) = (before?, after?);
        let mut out = Vec::new();
        match (&before, &after) {
            (Some(a), Some(b)) => between(&mut Vec::new(), a, b, &mut out),
            (None, None) => {}
            _ => out.push(value(&[], before, after)),
        }
        Ok(Changes(out))
    }

    /// The record of the object after the change, from the one before it (`now`).
    ///
    /// # Errors
    /// [`ChangeError`]: an old value that differs, or a value the record cannot hold.
    pub fn after<R: Serialize + DeserializeOwned>(&self, now: Option<&R>) -> Result<Option<R>, ChangeError> {
        self.read(now, |c, at| c.apply(at, true), false)
    }

    /// The record of the object before the change, from the one after it (`now`).
    ///
    /// # Errors
    /// As [`Changes::after`].
    pub fn before<R: Serialize + DeserializeOwned>(&self, now: Option<&R>) -> Result<Option<R>, ChangeError> {
        self.read(now, |c, at| c.apply(at, false), true)
    }

    fn read<R: Serialize + DeserializeOwned>(
        &self, now: Option<&R>, step: impl Fn(&FieldChange, &mut Option<Value>) -> Result<(), ChangeError>, back: bool,
    ) -> Result<Option<R>, ChangeError> {
        let mut at = now.map(serde_json::to_value).transpose().map_err(ChangeError::json)?;
        if back {
            self.0.iter().rev().try_for_each(|c| step(c, &mut at))?;
        } else {
            self.0.iter().try_for_each(|c| step(c, &mut at))?;
        }
        at.map(serde_json::from_value).transpose().map_err(ChangeError::json)
    }
}

fn value(field: &[Key], from: Option<Value>, to: Option<Value>) -> FieldChange {
    FieldChange::Value(ValueChange { field: field.to_vec(), from, to })
}

/// Add to `out` what differs from `a` to `b`, the values at `field`.
fn between(field: &mut Vec<Key>, a: &Value, b: &Value, out: &mut Vec<FieldChange>) {
    if same(a, b) {
        return;
    }
    match (a, b) {
        (Value::Object(a), Value::Object(b)) => {
            for (k, va) in a {
                field.push(Key::Field(k.clone()));
                match b.get(k) {
                    Some(vb) => between(field, va, vb, out),
                    None => out.push(value(field, Some(va.clone()), None)),
                }
                field.pop();
            }
            for (k, vb) in b.iter().filter(|(k, _)| !a.contains_key(*k)) {
                field.push(Key::Field(k.clone()));
                out.push(value(field, None, Some(vb.clone())));
                field.pop();
            }
        }
        (Value::Array(la), Value::Array(lb)) if !is_point(la) && !is_point(lb) => entries(field, la, lb, out),
        _ => out.push(value(field, Some(a.clone()), Some(b.clone()))),
    }
}

/// Add to `out` what differs from the list `a` to the list `b` at `field`: first the entries that stay, each in its
/// place in `a`, then the runs of those that come and go.
fn entries(field: &mut Vec<Key>, a: &[Value], b: &[Value], out: &mut Vec<FieldChange>) {
    let mut runs = Vec::new();
    let (mut i, mut j) = (0usize, 0usize);
    let run = |(i, j): (usize, usize), (to_i, to_j): (usize, usize)| {
        let (gone, come) = (a.get(i..to_i).unwrap_or_default(), b.get(j..to_j).unwrap_or_default());
        (!gone.is_empty() || !come.is_empty()).then(|| Run { index: i as u64, out: gone.to_vec(), r#in: come.to_vec() })
    };
    for (pi, pj) in stay(a, b) {
        let (Some(x), Some(y)) = (a.get(pi), b.get(pj)) else { continue };
        if !same(x, y) {
            field.push(Key::Index(pi as u64));
            between(field, x, y, out);
            field.pop();
        }
        runs.extend(run((i, j), (pi, pj)));
        (i, j) = (pi + 1, pj + 1);
    }
    runs.extend(run((i, j), (a.len(), b.len())));
    if !runs.is_empty() {
        out.push(FieldChange::List(ListChange { field: field.clone(), runs }));
    }
}

/// The entries of `a` that stay in `b`, as their places in each, both rising: the same ones, and ones to be changed part
/// by part.
fn stay(a: &[Value], b: &[Value]) -> Vec<(usize, usize)> {
    let start = a.iter().zip(b).take_while(|(x, y)| same(x, y)).count();
    let (ra, rb) = (a.get(start..).unwrap_or_default(), b.get(start..).unwrap_or_default());
    let end = ra.iter().rev().zip(rb.iter().rev()).take_while(|(x, y)| same(x, y)).count();
    let (ma, mb) = (ra.get(..ra.len() - end).unwrap_or_default(), rb.get(..rb.len() - end).unwrap_or_default());
    let mut out: Vec<(usize, usize)> = (0..start).map(|i| (i, i)).collect();
    let mut from = (0usize, 0usize);
    for (i, j) in known(ma, mb).into_iter().chain([(ma.len(), mb.len())]) {
        // Between two entries known to stay: as many before as after are the same ones changed, in order.
        if i - from.0 == j - from.1 {
            let pairs = (from.0..i).zip(from.1..j);
            out.extend(
                pairs
                    .filter(|(i, j)| matches!((ma.get(*i), mb.get(*j)), (Some(x), Some(y)) if both_have_parts(x, y) && !other_ids(x, y)))
                    .map(|(i, j)| (start + i, start + j)),
            );
        }
        if i < ma.len() {
            out.push((start + i, start + j));
        }
        from = (i + 1, j + 1);
    }
    out.extend((0..end).map(|k| (a.len() - end + k, b.len() - end + k)));
    out
}

/// An entry's own `id`.
fn id_of(v: &Value) -> Option<&str> {
    v.get("id").and_then(Value::as_str)
}

/// Whether two entries are known by different ids.
fn other_ids(a: &Value, b: &Value) -> bool {
    id_of(a) != id_of(b)
}

/// The entries that are in both lists once, by their `id` or else by what they are, in the longest order that both keep.
fn known(a: &[Value], b: &[Value]) -> Vec<(usize, usize)> {
    let name = |v: &Value| id_of(v).map_or_else(|| v.to_string(), |id| format!("#{id}"));
    // How often each is in a list, and where it was last.
    let places = |l: &[Value]| {
        let mut at: HashMap<String, (usize, usize)> = HashMap::with_capacity(l.len());
        for (i, v) in l.iter().enumerate() {
            let e = at.entry(name(v)).or_insert((0, i));
            *e = (e.0 + 1, i);
        }
        at
    };
    let in_b = places(b);
    let mut pairs: Vec<(usize, usize)> = places(a)
        .into_iter()
        .filter(|(_, (n, _))| *n == 1)
        .filter_map(|(k, (_, i))| in_b.get(&k).filter(|(n, _)| *n == 1).map(|(_, j)| (i, *j)))
        .collect();
    pairs.sort_unstable();
    rising(&pairs)
}

/// The longest part of `pairs` (rising in the first place) that rises in the second too.
fn rising(pairs: &[(usize, usize)]) -> Vec<(usize, usize)> {
    // For each length, the pair the best run of it ends with; and for each pair, the one before it in its run.
    let mut ends: Vec<usize> = Vec::new();
    let mut before: Vec<Option<usize>> = Vec::with_capacity(pairs.len());
    let second = |p: usize| pairs.get(p).map(|x| x.1);
    for (p, (_, j)) in pairs.iter().enumerate() {
        let at = ends.partition_point(|e| second(*e) < Some(*j));
        before.push(at.checked_sub(1).and_then(|k| ends.get(k).copied()));
        match ends.get_mut(at) {
            Some(e) => *e = p,
            None => ends.push(p),
        }
    }
    let mut out = Vec::with_capacity(ends.len());
    let mut p = ends.last().copied();
    while let Some(i) = p {
        out.extend(pairs.get(i).copied());
        p = before.get(i).copied().flatten();
    }
    out.reverse();
    out
}

impl FieldChange {
    /// Its field.
    fn field(&self) -> &[Key] {
        match self {
            FieldChange::List(l) => &l.field,
            FieldChange::Value(v) => &v.field,
        }
    }

    /// Make the change in `object`, or take it back (`onward` false).
    fn apply(&self, object: &mut Option<Value>, onward: bool) -> Result<(), ChangeError> {
        let done = match self {
            FieldChange::Value(v) => {
                let (from, to) = if onward { (&v.from, &v.to) } else { (&v.to, &v.from) };
                put(object, &v.field, from.as_ref(), to.clone())
            }
            FieldChange::List(l) => match find(object.as_mut(), &l.field) {
                Some(Value::Array(list)) => apply_runs(list, &l.runs, onward),
                _ => Err(ChangeError::NoList),
            },
        };
        done.map_err(|e| ChangeError::Field(field_text(self.field()), Box::new(e)))
    }
}

/// Why a change does not fit its object, or an op's record gives nothing the model holds.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ChangeError {
    /// The object holds another value than the recorded one.
    #[error("it differs from the recorded value")]
    Differs,
    /// A list holds another entry than the recorded one.
    #[error("an entry differs from the recorded one")]
    Entry,
    /// The object has nowhere to hold the field.
    #[error("it holds no such field")]
    NoField,
    /// The field is not a list, and the change is of a list's entries.
    #[error("it holds no list there")]
    NoList,
    /// The list has no entry at that place, or the change leaves none there.
    #[error("the list has no such entry")]
    NoEntry,
    /// The places of a list's changes do not follow one another in it.
    #[error("its places are not in order")]
    Order,
    /// The record holds a value its type does not.
    #[error("{0}")]
    Json(String),
    /// What is wrong at one field.
    #[error("its field {0}: {1}")]
    Field(String, Box<ChangeError>),
    /// What is wrong with the change of one object.
    #[error("{0}: {1}")]
    Object(String, Box<ChangeError>),
    /// The object is not in the document.
    #[error("{0} does not exist")]
    Missing(String),
    /// The change leaves no object.
    #[error("{0}: a change does not remove it")]
    Removed(String),
    /// The op does not record a change by its fields.
    #[error("the op is not a change of an object")]
    NotAChange,
    /// A place in a list that this machine cannot count to.
    #[error("index {0} is out of range")]
    Index(u64),
}

impl ChangeError {
    fn json(e: serde_json::Error) -> Self {
        ChangeError::Json(e.to_string())
    }
}

/// A field in words: `datasheet.size.width`, `cores[2].label`; the object itself is `(whole)`.
pub fn field_text(field: &[Key]) -> String {
    let mut out = String::new();
    for k in field {
        match k {
            Key::Index(i) => out.push_str(&format!("[{i}]")),
            Key::Field(f) => {
                if !out.is_empty() {
                    out.push('.');
                }
                out.push_str(f);
            }
        }
    }
    if out.is_empty() { "(whole)".into() } else { out }
}

/// The value at `field` of `object`.
fn find<'v>(object: Option<&'v mut Value>, field: &[Key]) -> Option<&'v mut Value> {
    field.iter().try_fold(object?, |v, k| match (v, k) {
        (Value::Object(o), Key::Field(f)) => o.get_mut(f),
        (Value::Array(l), Key::Index(i)) => l.get_mut(usize::try_from(*i).ok()?),
        _ => None,
    })
}

/// Put `to` at `field` of `object`, where `from` must be.
fn put(object: &mut Option<Value>, field: &[Key], from: Option<&Value>, to: Option<Value>) -> Result<(), ChangeError> {
    let Some((last, parents)) = field.split_last() else {
        if !same_side(object.as_ref(), from) {
            return Err(ChangeError::Differs);
        }
        *object = to;
        return Ok(());
    };
    match (find(object.as_mut(), parents), last) {
        (Some(Value::Object(o)), Key::Field(f)) => put_field(o, f, from, to),
        (Some(Value::Array(l)), Key::Index(i)) => {
            let at = usize::try_from(*i).ok().and_then(|i| l.get_mut(i)).ok_or(ChangeError::NoEntry)?;
            if !same_side(Some(at), from) {
                return Err(ChangeError::Differs);
            }
            *at = to.ok_or(ChangeError::NoEntry)?;
            Ok(())
        }
        _ => Err(ChangeError::NoField),
    }
}

fn put_field(o: &mut Map<String, Value>, f: &str, from: Option<&Value>, to: Option<Value>) -> Result<(), ChangeError> {
    if !same_side(o.get(f), from) {
        return Err(ChangeError::Differs);
    }
    match to {
        Some(v) => o.insert(f.to_string(), v),
        None => o.remove(f),
    };
    Ok(())
}

/// Make the runs' changes in `list`, or take them back, in one pass.
fn apply_runs(list: &mut Vec<Value>, runs: &[Run], onward: bool) -> Result<(), ChangeError> {
    let mut old = std::mem::take(list).into_iter();
    // Where the next entry of `old` lies in it, and how far places have moved by the runs so far.
    let (mut at, mut come, mut gone) = (0usize, 0usize, 0usize);
    for r in runs {
        let index = usize::try_from(r.index).map_err(|_| ChangeError::Order)?;
        let (from, to, index) =
            if onward { (&r.out, &r.r#in, Some(index)) } else { (&r.r#in, &r.out, index.checked_add(come).and_then(|i| i.checked_sub(gone))) };
        let keep = index.and_then(|i| i.checked_sub(at)).filter(|n| *n <= old.len()).ok_or(ChangeError::Order)?;
        list.extend(old.by_ref().take(keep));
        for f in from {
            if !old.next().is_some_and(|x| same(&x, f)) {
                return Err(ChangeError::Entry);
            }
        }
        list.extend(to.iter().cloned());
        at += keep + from.len();
        come += r.r#in.len();
        gone += r.out.len();
    }
    list.extend(old);
    Ok(())
}
