//! Reading a command's JSON parameters into its params struct.
//!
//! Each command has a `#[derive(Serialize, Deserialize, JsonSchema)] #[serde(deny_unknown_fields)]`
//! struct; [`parse`] reads it, and the app writes it (`call`). [`Point`] and [`Bounded`] also write
//! themselves as they read, so a reply can hold them too. Fields are ordinary types: typed IDs read their hex form themselves,
//! [`Point`] reads `[x, y]`, [`Bounded`] a list of bounded length, a closed set of words is an
//! enum (or [`Said`], when the set also takes other spellings), and [`nullable`] tells `null`
//! from absent. Input is strict: a value of the wrong kind is refused, never ignored.
//!
//! A parameter that does not read is refused in one uniform wording, built from its name and the
//! kind its schema gives ([`parse`]): "`page` (hex id) is required", "`at` must be a point
//! [x, y]", "`colour` is not a parameter of this command; it takes …". A field of an object
//! parameter is named by its path: "`set.shield` must be one of …". The JSON Schema comes from
//! the same struct ([`schema`]), so what an agent reads cannot drift from what the command takes.
//!
//! Excludes: running a command (the engine's runner and its session commands).

use std::collections::BTreeMap;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use crate::CmdError;
use ecad_model::Pt;
use schemars::JsonSchema;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

pub use crate::commands::parameters::{NOT_AN_OBJECT, help, params_schema, parse};

/// Typed coordinates beyond this (or not finite) are refused.
pub const MAX_COORD: f64 = 1e12;
/// Most choices a refusal lists.
const MAX_CHOICES: usize = 5;

/// Refusal of a point that is not finite or out of range.
pub const OUT_OF_RANGE: &str = "Point out of range.";

/// Most handles (or objects) one call may name.
pub const MAX_HANDLES: usize = 100_000;

/// The marker a reader puts where the parameter's name goes ([`Bounded`]'s refusals).
pub(super) const FIELD: &str = "{field}";

/// Follow a `$ref` into the schema's `$defs`.
pub(crate) fn resolve<'a>(root: &'a Value, s: &'a Value) -> &'a Value {
    match s["$ref"].as_str().and_then(|r| r.strip_prefix("#/$defs/")) {
        Some(name) => &root["$defs"][name],
        None => s,
    }
}

/// [`schema`], made once for each struct: every call of a command reads its parameters by it.
pub(crate) fn kept_schema<P: JsonSchema>() -> Arc<Value> {
    static KEPT: LazyLock<Mutex<BTreeMap<String, Arc<Value>>>> = LazyLock::new(Mutex::default);
    let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
    Arc::clone(kept.entry(P::schema_id().into_owned()).or_insert_with(|| Arc::new(schema::<P>())))
}

/// The JSON Schema of `P`.
pub fn schema<P: JsonSchema>() -> Value {
    serde_json::to_value(schemars::schema_for!(P)).unwrap_or(Value::Null)
}

/// `[x, y]` as a finite point.
pub fn point(v: &Value) -> Option<Pt> {
    let a = v.as_array()?;
    let (x, y) = (a.first()?.as_f64()?, a.get(1)?.as_f64()?);
    (x.is_finite() && y.is_finite()).then_some(Pt::new(x, y))
}

/// A finite point written `[x, y]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point(pub Pt);

impl serde::Serialize for Point {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        [self.0.x, self.0.y].serialize(s)
    }
}

impl From<Pt> for Point {
    fn from(p: Pt) -> Self {
        Point(p)
    }
}

impl<'de> Deserialize<'de> for Point {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = Value::deserialize(d)?;
        point(&v).map(Point).ok_or_else(|| D::Error::custom("invalid value: not a finite point"))
    }
}

impl JsonSchema for Point {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Point".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({"type": "array", "format": "point", "items": {"type": "number"}, "minItems": 2, "maxItems": 2})
    }
}

impl Point {
    /// The point when it lies within ±`max` on both axes.
    ///
    /// # Errors
    /// A point farther out, naming parameter `name`.
    pub fn within(self, max: f64, name: &str) -> Result<Pt, CmdError> {
        let q = self.0;
        if q.x.abs() <= max && q.y.abs() <= max { Ok(q) } else { Err(CmdError::input(format!("`{name}` is not a finite [x,y] point"))) }
    }
}

/// A list of `MIN` to `MAX` entries.
#[derive(Debug, Clone, PartialEq)]
pub struct Bounded<T, const MIN: usize, const MAX: usize>(pub Vec<T>);

impl<T: serde::Serialize, const MIN: usize, const MAX: usize> serde::Serialize for Bounded<T, MIN, MAX> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(s)
    }
}

impl<'de, T: Deserialize<'de>, const MIN: usize, const MAX: usize> Deserialize<'de> for Bounded<T, MIN, MAX> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = Vec::<T>::deserialize(d)?;
        if v.len() > MAX {
            return Err(D::Error::custom(format!("{FIELD} takes at most {MAX} entries")));
        }
        if v.len() < MIN {
            return Err(D::Error::custom(format!("{FIELD} needs at least {MIN} entries")));
        }
        Ok(Bounded(v))
    }
}

impl<T: JsonSchema, const MIN: usize, const MAX: usize> JsonSchema for Bounded<T, MIN, MAX> {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        format!("Bounded_{}_{MIN}_{MAX}", T::schema_name()).into()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let items = generator.subschema_for::<T>();
        schemars::json_schema!({"type": "array", "items": items, "minItems": MIN, "maxItems": MAX})
    }
}

/// A parameter written as text or as a number (a slot, a channel, a page number, a byte): the
/// rules read it as text, a number written as JSON writes it (`3` reads as `"3"`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum TextOrNumber {
    /// Text.
    Text(String),
    /// A number.
    Number(serde_json::Number),
}

impl TextOrNumber {
    /// A nullable value as text: absent stays absent, null stays null.
    pub fn nullable_text(v: Option<Option<TextOrNumber>>) -> Option<Option<String>> {
        v.map(|v| v.map(|t| t.text()))
    }

    /// The value as text: the text itself, or the number as JSON writes it.
    pub fn text(&self) -> String {
        match self {
            TextOrNumber::Text(t) => t.clone(),
            TextOrNumber::Number(n) => n.to_string(),
        }
    }
}

/// A closed set of words a command reads that also takes other spellings (a short form, a
/// panel's label): [`Said`] reads one, and its schema lists [`Words::WORDS`].
pub trait Words: Sized {
    /// The words the help lists.
    const WORDS: &'static [&'static str];
    /// Whether it also takes a name of the person's own, so that the words are not the whole of it.
    const OPEN: bool = false;

    /// The value `text` names (surrounding space and case ignored), if any.
    fn read(text: &str) -> Option<Self>;
}

/// A value of a [`Words`] set, as a parameter gives it: one of its words, or another spelling it
/// reads. Anything else is refused, naming the words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Said<T>(pub T);

impl<'de, T: Words> Deserialize<'de> for Said<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        T::read(&text).map(Said).ok_or_else(|| D::Error::custom(format!("unknown word (allowed: {})", T::WORDS.join(", "))))
    }
}

impl<T: ecad_model::Word> serde::Serialize for Said<T> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.0.word())
    }
}

impl<T: Words> JsonSchema for Said<T> {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        format!("Said_{}", std::any::type_name::<T>()).into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        if T::OPEN {
            return schemars::json_schema!({"type": "string", "examples": T::WORDS});
        }
        schemars::json_schema!({"type": "string", "enum": T::WORDS})
    }
}

/// The schema of a parameter that must be given and may be `null`: `T`, or null. Use it as
/// `#[schemars(required, with = "crate::commands::input::OrNull<T>")]` on a [`nullable`] field (schemars drops the null of
/// a required `Option`).
pub struct OrNull<T>(std::marker::PhantomData<T>);

impl<T: JsonSchema> JsonSchema for OrNull<T> {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        format!("OrNull_{}", T::schema_name()).into()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let inner = generator.subschema_for::<T>();
        schemars::json_schema!({"anyOf": [inner, {"type": "null"}]})
    }
}

/// `deserialize_with` for a parameter whose `null` means something (clear, release): the field
/// is `Option<Option<T>>` with `#[serde(default)]`, so absent is `None` and `null` is
/// `Some(None)`. The field also has `skip_serializing_if = "Option::is_none"`, so a struct the app
/// writes leaves it absent rather than writing `null`.
///
/// # Errors
/// A value that is not a `T`.
pub fn nullable<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<Option<T>>, D::Error> {
    Option::<T>::deserialize(d).map(Some)
}

/// The refusal of a name more than one object has: `what` ("3 wires are numbered 24V-05"), then each choice's words with
/// the ID that names it alone.
pub(crate) fn choose(what: &str, choices: impl ExactSizeIterator<Item = (String, String)>) -> CmdError {
    let more = choices.len().saturating_sub(MAX_CHOICES);
    let mut listed = choices.take(MAX_CHOICES).map(|(words, id)| format!("{words} is {id}")).collect::<Vec<_>>().join("; ");
    if more > 0 {
        listed.push_str(&format!("; and {more} more"));
    }
    CmdError::refused(format!("{what}: name one by its ID. {listed}."))
}
