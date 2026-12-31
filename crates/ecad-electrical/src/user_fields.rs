//! User fields: those of each device, cable, enclosure, loose item, page, wire, terminal block, connector, PLC node or slot
//! and location, whose names, kinds and printing a project or its company chooses.
//!
//! # Semantics
//! - A value is stored under its number ([`UserFieldNo`]); the name is the display name of the field's
//!   [`FieldId`] ([`crate::required_fields::shown`]), so a rename changes no object.
//! - A command names a field by its number (`1`) or by the name shown (`Panel row`, ignoring case). A number wins over
//!   a name that is one. Two fields of one name are told apart by number only.
//! - A field with no name is not shown and its values are kept; by its number it can still be read, set and cleared.
//!
//! - A value that does not fit its field's kind is kept and told ([`UserField::problem`]), never refused.
//!
//! This module excludes who shows them: the panels, lists and reports take the names from [`named`].

use std::collections::BTreeMap;

use ecad_model::objects::fields::{FieldId, Object};
use ecad_model::objects::user::object_of;
use ecad_model::{Document, ObjectRef, Op, UserFieldKind, UserFieldNo, UserText, UserValues, Word};

use crate::checks::Sentence;
use crate::error::CmdError;

/// The key prefix of a user field in `setprop` (`user.1`, `user.Panel row`).
pub const PREFIX: &str = "user.";

/// Values a command gives, by number or by the name shown: text, or none (or empty) to clear one.
pub type Given = BTreeMap<String, Option<String>>;

/// What a command says of `of`, a parameter of user fields: how one is named and what it is given.
pub(crate) fn given_help(of: &str) -> String {
    format!("{of}, by number (1 to {}) or by the name shown: text, or null to clear one.", UserFieldNo::COUNT)
}

/// The user fields of `object` that have a name in `doc`, with it, in order.
pub fn named(doc: &Document, object: Object) -> Vec<(UserFieldNo, String)> {
    UserFieldNo::ALL.iter().filter_map(|n| Some((*n, crate::required_fields::name_of(doc, n.field(object)?)?))).collect()
}

/// Whether a list has column `c`: a user field's is headed by the name the project gives it, and is not there while it has none.
/// `names` are the fields the project names ([`crate::required_fields::renamed`]).
pub fn has_column<C: Word>(c: C, names: &BTreeMap<FieldId, String>) -> bool {
    c.user_field().is_none_or(|f| names.contains_key(&f))
}

/// The columns a list of several types of object offers: one for a name, the first type's that has a field of it, since each
/// object says its own type's field of that name in it ([`of_device`]). A field with no name has none. Where one of `chosen` has
/// the name, that one is the column.
pub fn offered<C: Word + PartialEq>(names: &BTreeMap<FieldId, String>, chosen: &[C]) -> Vec<C> {
    let mut of_name: BTreeMap<String, Object> = BTreeMap::new();
    for f in chosen.iter().filter_map(|c| c.user_field()) {
        if let Some(n) = names.get(&f) {
            of_name.entry(n.to_lowercase()).or_insert(f.object());
        }
    }
    let offers = |c: &C| {
        let Some(f) = c.user_field() else { return true };
        let Some(n) = names.get(&f) else { return false };
        *of_name.entry(n.to_lowercase()).or_insert(f.object()) == f.object() || chosen.contains(c)
    };
    C::ALL.iter().copied().filter(offers).collect()
}

/// The kind of user field `field`, as `doc` resolves it.
pub fn kind(doc: &Document, field: FieldId) -> &UserFieldKind {
    ecad_model::objects::fields::kind(doc.standard().map(|s| &s.fields), &doc.settings().fields, field).0
}

/// Whether user field `field` prints without being picked, as `doc` resolves it: a device's is the default `text.user_1.show`,
/// any other's its rule. `None` for a page's, which prints where a title block has it.
pub fn prints(doc: &Document, field: FieldId) -> Option<bool> {
    if field.object() == Object::Device {
        let key = field.user_no()?.show_key();
        let said = doc.display().get(key).or_else(|| doc.standard()?.values.get(key));
        return Some(said.and_then(|v| ecad_model::naming::words::flag(v)).unwrap_or(false));
    }
    let rule = || ecad_model::objects::fields::prints(doc.standard().map(|s| &s.fields), &doc.settings().fields, field).0;
    ecad_model::objects::fields::rule_has_prints(field).then(rule)
}

/// What `values` have in the fields of `object` that print, in order.
pub fn printed<'a>(doc: &Document, object: Object, values: &'a UserValues) -> Vec<&'a str> {
    let shown = |n: UserFieldNo| n.field(object).is_some_and(|f| prints(doc, f) == Some(true) && crate::required_fields::name_of(doc, f).is_some());
    values.iter().filter(|(n, _)| shown(**n)).map(|(_, v)| v.as_str()).collect()
}

/// What is wrong with `value` in user field `field`, as a sentence; `None` when it fits its kind.
pub fn problem(doc: &Document, field: FieldId, value: &str) -> Option<Sentence> {
    let kind = kind(doc, field);
    if kind.fits(value) {
        return None;
    }
    Some(match kind {
        UserFieldKind::List(all) => {
            Sentence::new("Not in the list: {values}").with("values", all.iter().map(UserText::to_string).collect::<Vec<_>>().join(", "))
        }
        UserFieldKind::Number | UserFieldKind::Text => Sentence::new("Not a number"),
    })
}

/// One user field of one object, as a command answers it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct UserField {
    /// Its number.
    #[schemars(description = format!("Its number, 1 to {}.", UserFieldNo::COUNT))]
    pub number: u8,
    /// The name it is shown by (absent: it has none, so nobody sees it).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// What the object says in it (absent: blank).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    /// What is wrong with the value: it is not of the field's kind (absent: nothing).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub problem: Option<String>,
}

/// The fields an object's reads give: each that has a name or a value.
pub fn rows(doc: &Document, object: Object, values: &UserValues) -> Vec<UserField> {
    let names: BTreeMap<_, _> = named(doc, object).into_iter().collect();
    (1u8..)
        .zip(UserFieldNo::ALL)
        .map(|(number, n)| {
            let value = values.get(n).map(UserText::to_string);
            let problem = value.as_deref().zip(n.field(object)).and_then(|(v, f)| problem(doc, f, v)).map(|s| s.english());
            UserField { number, name: names.get(n).cloned(), value, problem }
        })
        .filter(|r| r.name.is_some() || r.value.is_some())
        .collect()
}

/// `setprop`'s key of field `n`: `user.1`.
pub fn key(n: UserFieldNo) -> &'static str {
    n.property()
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
            let most = UserFieldNo::COUNT;
            let why = format!("There is no user field \"{word}\". Give its number, 1 to {most}, or its name; {known}.");
            Err(CmdError::not_found("user field", why))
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
    let mut all = Object::WITH_USER_FIELDS.into_iter().flat_map(|o| UserFieldNo::ALL.iter().filter_map(move |n| n.field(o)));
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

/// What device `d` says in the field that `f` is, or in the one of its own fields that has the same name: a column of a list
/// with several types of device holds each device's field of that name.
pub fn of_device(doc: &Document, d: &ecad_model::Device, f: FieldId) -> String {
    let object = object_of(&d.device_type);
    if f.object() == object {
        return f.user_no().map(|n| text(&d.user, n)).unwrap_or_default();
    }
    if d.user.is_empty() {
        return String::new();
    }
    let Some(name) = crate::required_fields::name_of(doc, f).map(|n| n.to_lowercase()) else { return String::new() };
    named(doc, object).into_iter().find(|(_, own)| own.to_lowercase() == name).map(|(n, _)| text(&d.user, n)).unwrap_or_default()
}

/// Two devices made one: `ours` takes each value of `theirs` it leaves blank. What is not kept, in words.
pub(crate) fn take(doc: &Document, object: Object, ours: &mut UserValues, theirs: &UserValues) -> Vec<String> {
    let mut lost = Vec::new();
    for (n, v) in theirs {
        let kept = ours.entry(*n).or_insert_with(|| v.clone());
        if kept != v {
            let name = n.field(object).map(|f| crate::required_fields::shown(doc, f).0.text().to_string()).unwrap_or_default();
            lost.push(format!("Its {name} \"{kept}\" is kept, not \"{v}\"."));
        }
    }
    lost
}

/// `setprop`'s `user.<number or name>` on a device, a cable or a wire: one `Modify*`, none when nothing changes.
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
            set(doc, object_of(&before.device_type), &mut after.user, word, value)?;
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
        ObjectRef::Wire(id) => {
            let before = doc.wires().get(&id).ok_or_else(missing)?;
            let mut after = before.clone();
            set(doc, Object::Wire, &mut after.user, word, value)?;
            Ok((after != *before).then(|| Op::ModifyWire { id, before: before.clone(), after }))
        }
        ObjectRef::Page(_) | ObjectRef::Project | ObjectRef::Standard => {
            Err(CmdError::refused("`setprop` sets the user fields of a device, a cable or a wire. A page's are set with `pageprops`."))
        }
    }
}

/// Whether `setprop`'s `key` on `o` is a user field: `user.` and its number or name, or the name shown on its own.
pub(crate) fn is_named(doc: &Document, o: ObjectRef, key: &str) -> bool {
    let object = match o {
        ObjectRef::Device(id) => doc.devices().get(&id).map_or(Object::Device, |d| object_of(&d.device_type)),
        ObjectRef::Cable(_) => Object::Cable,
        ObjectRef::Wire(_) => Object::Wire,
        ObjectRef::Page(_) | ObjectRef::Project | ObjectRef::Standard => return false,
    };
    named(doc, object).iter().any(|(_, name)| name.to_lowercase() == key.trim().to_lowercase())
}

/// How many objects have a value in a user field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Held {
    pub values: usize,
    /// Those of them that are not of the field's kind.
    pub misfits: usize,
}

/// How many objects of each type hold a value in each user field: what Settings says beside a field, so a name
/// cleared hides no value unsaid and a kind chosen says which values it does not fit. One pass over the objects.
pub fn held(doc: &Document) -> BTreeMap<FieldId, Held> {
    let mut out: BTreeMap<FieldId, Held> = BTreeMap::new();
    let mut count = |object: Object, values: &UserValues| {
        for (f, v) in values.iter().filter_map(|(n, v)| Some((n.field(object)?, v))) {
            let of = out.entry(f).or_default();
            of.values += 1;
            of.misfits += usize::from(!kind(doc, f).fits(v.as_str()));
        }
    };
    for x in doc.devices().values() {
        count(object_of(&x.device_type), &x.user);
        if let ecad_model::DeviceType::TerminalStrip(s) = &x.device_type {
            s.blocks().for_each(|(_, b)| count(Object::TerminalBlock, &b.user));
        }
    }
    doc.wires().values().for_each(|x| count(Object::Wire, &x.user));
    doc.project().locations.iter().for_each(|x| count(Object::Designation, &x.user));
    doc.cables().values().for_each(|x| count(Object::Cable, &x.user));
    doc.enclosures().values().for_each(|x| count(Object::PanelPart, &x.user));
    doc.loose_parts().values().for_each(|x| count(Object::Item, &x.user));
    doc.pages().values().for_each(|x| count(Object::Page, &x.user));
    out
}
