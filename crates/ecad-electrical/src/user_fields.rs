//! User fields: five for each device, cable, enclosure, loose item and page, whose names a project or its company
//! chooses.
//!
//! # Semantics
//! - A value is stored under its number ([`UserFieldNo`]); the name is the display name of the field's
//!   [`FieldId`] ([`crate::required_fields::shown`]), so a rename changes no object.
//! - A command names a field by its number (`1`) or by the name shown (`Panel row`, ignoring case). A number wins over
//!   a name that is one. Two fields of one name are told apart by number only.
//! - A field with no name is not shown and its values are kept; by its number it can still be read, set and cleared.
//!
//! This module excludes who shows them: the panels, lists and reports take the names from [`named`].

use std::collections::BTreeMap;

use ecad_model::objects::fields::{FieldId, Object};
use ecad_model::{Document, ObjectRef, Op, UserFieldNo, UserText, UserValues, Word};

use crate::error::CmdError;

/// The key prefix of a user field in `setprop` (`user.1`, `user.Panel row`).
pub const PREFIX: &str = "user.";

/// The types of object that have user fields, in the order Settings lists them.
pub const OBJECTS: [Object; 5] = [Object::Device, Object::Cable, Object::PanelPart, Object::Item, Object::Page];

/// Values a command gives, by number or by the name shown: text, or none (or empty) to clear one.
pub type Given = BTreeMap<String, Option<String>>;

/// The user fields of `object` that have a name in `doc`, with it, in order.
pub fn named(doc: &Document, object: Object) -> Vec<(UserFieldNo, String)> {
    UserFieldNo::ALL.iter().filter_map(|n| Some((*n, crate::required_fields::name_of(doc, n.field(object)?)?))).collect()
}

/// One user field of one object, as a command answers it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct UserField {
    /// Its number, 1 to 5.
    pub number: u8,
    /// The name it is shown by (absent: it has none, so nobody sees it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// What the object says in it (absent: blank).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}

/// The fields an object's reads give: each that has a name or a value.
pub fn rows(doc: &Document, object: Object, values: &UserValues) -> Vec<UserField> {
    let names: BTreeMap<_, _> = named(doc, object).into_iter().collect();
    (1u8..)
        .zip(UserFieldNo::ALL)
        .map(|(number, n)| UserField { number, name: names.get(n).cloned(), value: values.get(n).map(UserText::to_string) })
        .filter(|r| r.name.is_some() || r.value.is_some())
        .collect()
}

/// `setprop`'s key of field `n`: `user.1`.
pub fn key(n: UserFieldNo) -> &'static str {
    match n {
        UserFieldNo::One => "user.1",
        UserFieldNo::Two => "user.2",
        UserFieldNo::Three => "user.3",
        UserFieldNo::Four => "user.4",
        UserFieldNo::Five => "user.5",
    }
}

/// The value of field `n`, empty when blank.
pub fn text(values: &UserValues, n: UserFieldNo) -> String {
    values.get(&n).map(UserText::to_string).unwrap_or_default()
}

/// The field of `object` that `word` names: its number, else the name shown.
///
/// # Errors
/// No field of that number or name; a name two of its fields have.
pub fn find(doc: &Document, object: Object, word: &str) -> Result<UserFieldNo, CmdError> {
    let word = word.trim();
    if let Some(n) = <UserFieldNo as Word>::parse(word) {
        return Ok(n);
    }
    let names = named(doc, object);
    let mut found = names.iter().filter(|(_, name)| name.to_lowercase() == word.to_lowercase());
    match (found.next(), found.next()) {
        (Some((n, _)), None) => Ok(*n),
        (Some((a, _)), Some((b, _))) => {
            Err(CmdError::refused(format!("User fields {} and {} are both called \"{word}\": give the number.", a.word(), b.word())))
        }
        (None, _) => {
            let known: Vec<String> = names.iter().map(|(n, name)| format!("{} ({name})", n.word())).collect();
            let known = if known.is_empty() { "none has a name yet".into() } else { format!("named: {}", known.join(", ")) };
            Err(CmdError::not_found("user field", format!("There is no user field \"{word}\". Give its number, 1 to 5, or its name; {known}.")))
        }
    }
}

/// The first field called `name` of any type of object (`device.user_1`'s own word does too): what a BOM column is
/// named by.
///
/// # Errors
/// No type has a user field of that name.
pub fn of_name(doc: &Document, name: &str) -> Result<FieldId, CmdError> {
    let name = name.trim().to_lowercase();
    let mut all = OBJECTS.into_iter().flat_map(|o| UserFieldNo::ALL.iter().filter_map(move |n| n.field(o)));
    let is = |f: &FieldId| crate::required_fields::name_of(doc, *f).is_some_and(|n| n.to_lowercase() == name || f.word() == name);
    all.find(is).ok_or_else(|| CmdError::not_found("user field", format!("No type of object has a user field called \"{name}\".")))
}

/// Set the field of `object` that `word` names to `value`; none or blank clears it.
///
/// # Errors
/// [`find`]'s; a value too long or not one line.
pub fn set(doc: &Document, object: Object, values: &mut UserValues, word: &str, value: Option<&str>) -> Result<(), CmdError> {
    let n = find(doc, object, word)?;
    match value.map(str::trim).filter(|v| !v.is_empty()) {
        None => {
            values.remove(&n);
        }
        Some(v) => {
            let v = UserText::new(v).map_err(|why| CmdError::refused(format!("User field {}: {why}.", n.word())))?;
            values.insert(n, v);
        }
    }
    Ok(())
}

/// Set every field of `given`.
///
/// # Errors
/// [`set`]'s, for the first that is refused.
pub fn set_all(doc: &Document, object: Object, values: &mut UserValues, given: &Given) -> Result<(), CmdError> {
    given.iter().try_for_each(|(word, value)| set(doc, object, values, word, value.as_deref()))
}

/// Two devices made one: `ours` takes each value of `theirs` it leaves blank. What is not kept, in words.
pub(crate) fn take(doc: &Document, ours: &mut UserValues, theirs: &UserValues) -> Vec<String> {
    let mut lost = Vec::new();
    for (n, v) in theirs {
        let kept = ours.entry(*n).or_insert_with(|| v.clone());
        if kept != v {
            let name = n.field(Object::Device).map(|f| crate::required_fields::shown(doc, f).0.text().to_string()).unwrap_or_default();
            lost.push(format!("Its {name} \"{kept}\" is kept, not \"{v}\"."));
        }
    }
    lost
}

/// `setprop`'s `user.<number or name>` on a device or a cable: one `Modify*`, none when nothing changes.
///
/// # Errors
/// [`set`]'s; an object of another type.
pub(crate) fn setprop(doc: &Document, o: ObjectRef, key: &str, value: Option<&str>) -> Result<Option<Op>, CmdError> {
    let word = key.strip_prefix(PREFIX).unwrap_or(key);
    let missing = || CmdError::NotFound(ecad_model::Noun::Object);
    match o {
        ObjectRef::Device(id) => {
            let before = doc.devices().get(&id).ok_or_else(missing)?;
            let mut after = before.clone();
            set(doc, Object::Device, &mut after.user, word, value)?;
            Ok((after != *before).then(|| Op::ModifyDevice { id, before: before.clone(), after }))
        }
        ObjectRef::Cable(id) => {
            let before = doc.cables().get(&id).ok_or_else(missing)?;
            let mut user = before.user.clone();
            set(doc, Object::Cable, &mut user, word, value)?;
            let mut ops = Vec::new();
            Op::edit_cable(doc, &mut ops, id, |c| c.user = user);
            Ok(ops.pop())
        }
        ObjectRef::Wire(_) | ObjectRef::Page(_) | ObjectRef::Project | ObjectRef::Standard => {
            Err(CmdError::refused("A wire has no user fields: devices, cables, enclosures, loose items and pages have them."))
        }
    }
}

/// Whether `setprop`'s `key` on `o` is a user field: `user.` and its number or name, or the name shown on its own.
pub(crate) fn is_named(doc: &Document, o: ObjectRef, key: &str) -> bool {
    let object = match o {
        ObjectRef::Device(_) => Object::Device,
        ObjectRef::Cable(_) => Object::Cable,
        ObjectRef::Wire(_) | ObjectRef::Page(_) | ObjectRef::Project | ObjectRef::Standard => return false,
    };
    named(doc, object).iter().any(|(_, name)| name.to_lowercase() == key.trim().to_lowercase())
}

/// How many objects of each type hold a value in each user field: what Settings says beside a field, so a name
/// cleared hides no value unsaid. One pass over the objects.
pub fn held(doc: &Document) -> BTreeMap<FieldId, usize> {
    let mut out = BTreeMap::new();
    let mut count = |object: Object, values: &UserValues| {
        for f in values.keys().filter_map(|n| n.field(object)) {
            *out.entry(f).or_default() += 1;
        }
    };
    doc.devices().values().for_each(|x| count(Object::Device, &x.user));
    doc.cables().values().for_each(|x| count(Object::Cable, &x.user));
    doc.enclosures().values().for_each(|x| count(Object::PanelPart, &x.user));
    doc.loose_parts().values().for_each(|x| count(Object::Item, &x.user));
    doc.pages().values().for_each(|x| count(Object::Page, &x.user));
    out
}
