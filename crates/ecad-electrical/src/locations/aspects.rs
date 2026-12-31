//! The two aspects of a designation, function and location, and the levels a full one is written in.

use ecad_model::document::book::{FUNCTION_KEY, LOCATION_KEY};

/// Function (`=`) or location (`+`), the two IEC 81346 aspects a device carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Aspect {
    Function,
    Location,
}

/// An aspect as a command reads it: "function" or "location" (also `f`, `l`, `=`, `+`, any case).
impl<'de> serde::Deserialize<'de> for Aspect {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        Aspect::of_word(&text).ok_or_else(|| serde::de::Error::custom(format!("unknown aspect `{text}` (allowed: function, location)")))
    }
}

/// An aspect as a reply writes it: its word ("function" or "location").
impl serde::Serialize for Aspect {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.word())
    }
}

impl schemars::JsonSchema for Aspect {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        "Aspect".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({"type": "string", "enum": [FUNCTION_KEY, LOCATION_KEY]})
    }
}

impl Aspect {
    /// Both aspects, function first (IEC 81346 order: function, location, product).
    pub const ALL: [Aspect; 2] = [Aspect::Function, Aspect::Location];

    /// The letter in the list's property keys (`f`, `l`).
    pub fn letter(self) -> char {
        match self {
            Aspect::Function => 'f',
            Aspect::Location => 'l',
        }
    }

    /// The sign a tag starts with (`=`, `+`).
    pub fn sign(self) -> char {
        match self {
            Aspect::Function => '=',
            Aspect::Location => '+',
        }
    }

    /// The property that stores it (`function`, `location`).
    pub fn property(self) -> &'static str {
        match self {
            Aspect::Function => FUNCTION_KEY,
            Aspect::Location => LOCATION_KEY,
        }
    }

    /// The word a person sees (`function`, `location`).
    pub fn word(self) -> &'static str {
        self.property()
    }

    /// The plural (`functions`, `locations`).
    pub fn plural(self) -> &'static str {
        match self {
            Aspect::Function => "functions",
            Aspect::Location => "locations",
        }
    }

    /// The aspect a word names (`function`, `location`, `f`, `l`, `=`, `+`).
    pub fn of_word(w: &str) -> Option<Aspect> {
        match w.trim().to_ascii_lowercase().as_str() {
            "function" | "f" | "=" => Some(Aspect::Function),
            "location" | "l" | "+" => Some(Aspect::Location),
            _ => None,
        }
    }

    /// The aspect a stored property key belongs to: `function`; `location` and `location.<type>`.
    ///
    /// `location.<t>` counts only for an override type (`socket`, `plug`, or a symbol type other
    /// than `head`): other `location.*` keys, such as a box's `location.style`,
    /// are not locations.
    pub fn of_property(key: &str) -> Option<Aspect> {
        if key == FUNCTION_KEY {
            Some(Aspect::Function)
        } else if key == LOCATION_KEY || key.strip_prefix("location.").is_some_and(override_type_ok) {
            Some(Aspect::Location)
        } else {
            None
        }
    }
}

/// The full designations down to each level of `text` (`+SITE`, `+SITE+ROOM`, `+SITE+ROOM+CP1`): itself last. A text that
/// is no designation is one level.
///
/// # Example
/// ```
/// use ecad_electrical::locations::designations::levels;
/// assert_eq!(levels("+SITE+ROOM"), ["+SITE", "+SITE+ROOM"]);
/// assert_eq!(levels("No location"), ["No location"]);
/// ```
pub fn levels(text: &str) -> Vec<&str> {
    let Some(sign) = text.chars().next().filter(|c| Aspect::ALL.iter().any(|a| a.sign() == *c)) else { return vec![text] };
    let ends = text.char_indices().skip(1).filter(|(_, c)| *c == sign).map(|(at, _)| at).chain(Some(text.len()));
    ends.filter_map(|end| text.get(..end)).collect()
}

/// The raw id a stored key names, if it is a key.
pub(crate) fn raw(key: &str) -> Option<u128> {
    ecad_model::hex_id(key)
}

/// Whether `t` may name an override: a type word other than `head`, or
/// `socket` / `plug`.
pub(crate) fn override_type_ok(t: &str) -> bool {
    ecad_model::PartPlace::parse(t).is_some()
}
