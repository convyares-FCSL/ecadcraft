//! The readers of the few word shapes every stored text uses: a yes/no value and
//! a whole number, and the characters no typed text may hold. Every copy of these rules goes through here, so a file reads the same in every
//! crate.
//!
//! It also holds [`Word`] and [`crate::word_enum!`], through which every enum stored as a word
//! gets its `word()`, `parse()` and serde forms from one attribute (strum).
//!
//! This module holds only the readers. What a word means for one setting (its choice list, its
//! default) lives with that setting.
#![deny(clippy::wildcard_enum_match_arm)]

/// The words read as yes, in lowercase. [`flag_word`] writes the first.
pub(crate) const YES_WORDS: [&str; 4] = ["yes", "true", "1", "on"];
/// The words read as no, in lowercase. [`flag_word`] writes the first.
pub(crate) const NO_WORDS: [&str; 4] = ["no", "false", "0", "off"];
/// The two words a yes/no value is stored as, yes first: the choices a person picks from.
pub const FLAG_WORDS: &[&str] = &[YES_WORDS[0], NO_WORDS[0]];

/// The most digits [`uint`] and [`uint_canonical`] read: enough for any `u32`.
pub const MAX_UINT_DIGITS: usize = 10;

/// A yes/no value: the one boolean rule.
///
/// # Semantics
/// Surrounding whitespace is ignored and case does not matter. `yes`, `true`, `1`, `on` are yes;
/// `no`, `false`, `0`, `off` are no; anything else (`y`, `n`, an empty text) is `None`.
///
/// # Example
/// ```
/// use ecad_model::naming::words::flag;
/// assert_eq!(flag(" Yes "), Some(true));
/// assert_eq!(flag("off"), Some(false));
/// assert_eq!(flag("y"), None);
/// ```
pub fn flag(text: &str) -> Option<bool> {
    let t = text.trim();
    if YES_WORDS.iter().any(|w| t.eq_ignore_ascii_case(w)) {
        Some(true)
    } else if NO_WORDS.iter().any(|w| t.eq_ignore_ascii_case(w)) {
        Some(false)
    } else {
        None
    }
}

/// The word a yes/no value is written as: `yes` or `no`.
pub fn flag_word(value: bool) -> &'static str {
    if value { YES_WORDS[0] } else { NO_WORDS[0] }
}

/// Whether `text` is one or more ASCII digits and nothing else.
pub fn is_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// A whole number of at most `max`, as a person may type it.
///
/// # Semantics
/// Surrounding whitespace is ignored; the rest must be 1–[`MAX_UINT_DIGITS`] ASCII digits
/// (leading zeros allowed: `0007` is 7). No sign, no separators. `None` past `max`.
///
/// # Example
/// ```
/// use ecad_model::naming::words::uint;
/// assert_eq!(uint(" 07 ", 99), Some(7));
/// assert_eq!(uint("100", 99), None);
/// assert_eq!(uint("+1", 99), None);
/// ```
pub fn uint(text: &str, max: u32) -> Option<u32> {
    digits_value(text.trim()).filter(|n| *n <= max)
}

/// A whole number of at most `max` in its one written form: digits with no leading zero (`0` itself
/// is allowed) and no whitespace. For values stored as text whose spelling must be unique, so two
/// texts never name the same number.
///
/// # Example
/// ```
/// use ecad_model::naming::words::uint_canonical;
/// assert_eq!(uint_canonical("12", 99), Some(12));
/// assert_eq!(uint_canonical("0", 99), Some(0));
/// assert_eq!(uint_canonical("0012", 99), None);
/// assert_eq!(uint_canonical(" 12", 99), None);
/// ```
pub fn uint_canonical(text: &str, max: u32) -> Option<u32> {
    if text.len() > 1 && text.starts_with('0') {
        return None;
    }
    digits_value(text).filter(|n| *n <= max)
}

fn digits_value(t: &str) -> Option<u32> {
    if t.len() > MAX_UINT_DIGITS || !is_digits(t) {
        return None;
    }
    t.parse::<u32>().ok()
}

/// The invisible format characters a typed text never holds besides control characters:
/// soft hyphen, the Arabic letter mark, the Mongolian vowel separator, zero-width and joiner
/// characters and the directional marks, the bidi embeddings and overrides, word joiners and
/// invisible operators, the bidi isolates and deprecated format characters, the byte-order mark and
/// the interlinear annotation marks. Inclusive ranges of code points.
pub const HIDDEN_RANGES: &[(u32, u32)] = &[
    (0x00AD, 0x00AD),
    (0x061C, 0x061C),
    (0x180E, 0x180E),
    (0x200B, 0x200F),
    (0x202A, 0x202E),
    (0x2060, 0x2064),
    (0x2066, 0x206F),
    (0xFEFF, 0xFEFF),
    (0xFFF9, 0xFFFB),
];

/// Whether `c` is a character no text a person typed may hold: a control character or one of
/// [`HIDDEN_RANGES`]. The one hidden-character rule (no other copy).
pub fn is_hidden(c: char) -> bool {
    c.is_control() || HIDDEN_RANGES.iter().any(|(lo, hi)| (*lo..=*hi).contains(&u32::from(c)))
}

crate::word_enum! {
    /// A connector half: the socket (female contacts) or the
    /// plug (male contacts).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum Side {
        Socket,
        Plug,
    }
}

impl Side {
    /// The other half.
    pub fn other(self) -> Side {
        match self {
            Side::Socket => Side::Plug,
            Side::Plug => Side::Socket,
        }
    }
}

/// An enum whose values are stored as words: `word()` writes one, `parse()`
/// reads one or fails. Declared with [`crate::word_enum!`], never by hand, so a variant's word is
/// written in exactly one place (its strum attribute, or its name in snake case).
///
/// # Semantics
/// [`Word::parse`] ignores surrounding whitespace and ASCII case and returns `None` for any other
/// text: there is no fallback variant. Serde writes [`Word::word`] and refuses an unknown word with
/// an error naming it and the allowed words.
pub trait Word: Copy + Sized + 'static {
    /// Every value, in declaration order.
    const ALL: &'static [Self];
    /// Every value's word, in the order of [`Word::ALL`].
    const WORDS: &'static [&'static str];

    /// The value's word.
    fn word(self) -> &'static str;

    /// The value a word names.
    fn parse(text: &str) -> Option<Self>;

    /// The user field it is, where the enum is of columns that have those of a type of object.
    fn user_field(self) -> Option<crate::objects::fields::FieldId> {
        None
    }
}

/// The message of an unknown word: the word and the words allowed.
pub fn unknown_word_message(word: &str, what: &str, allowed: &[&str]) -> String {
    format!("unknown {what} word `{word}` (allowed: {})", allowed.join(", "))
}

#[doc(hidden)]
pub use schemars as __schemars;
#[doc(hidden)]
pub use serde as __serde;

/// Declares an enum whose values are stored as words, and implements [`Word`], `Serialize`,
/// `Deserialize` and `JsonSchema` for it.
///
/// The words are snake case of the variant names unless a variant says otherwise with
/// `#[strum(serialize = "…")]`. The crate using it depends on `strum`.
///
/// # Example
/// ```
/// use ecad_model::naming::words::Word;
/// ecad_model::word_enum! {
///     #[derive(Debug, Clone, Copy, PartialEq, Eq)]
///     pub enum Corner {
///         TopLeft,
///         #[strum(serialize = "br")]
///         BottomRight,
///     }
/// }
/// assert_eq!(Corner::TopLeft.word(), "top_left");
/// assert_eq!(Corner::parse(" BR "), Some(Corner::BottomRight));
/// assert_eq!(Corner::parse("bottom_right"), None);
/// assert_eq!(Corner::WORDS, &["top_left", "br"]);
/// ```
///
/// **User fields.** An enum whose first line is `#[user_fields(…)]` ends with one variant more, `User`, for the user fields of
/// the types of object named there: by its number for one type, by its type and number for several. Their words are the fields'
/// own (`wire.user_1`). With no type named it is by its number, and its word is the number's alone (`user_1`).
///
/// ```
/// use ecad_model::objects::fields::FieldId;
/// use ecad_model::{UserFieldNo, Word};
/// ecad_model::word_enum! {
///     #[user_fields(Wire)]
///     #[derive(Debug, Clone, Copy, PartialEq, Eq)]
///     pub enum Column {
///         From,
///     }
/// }
/// let second = Column::User(UserFieldNo::Two);
/// assert_eq!(second.word(), "wire.user_2");
/// assert_eq!(Column::parse("wire.user_2"), Some(second));
/// assert_eq!(second.user_field(), FieldId::parse("wire.user_2"));
/// assert_eq!(Column::ALL.len(), 1 + UserFieldNo::COUNT);
/// ```
#[macro_export]
macro_rules! word_enum {
    (#[user_fields] $($item:tt)*) => {
        $crate::word_enum! {
            @user (1) at (n: $crate::UserFieldNo = |k| <$crate::UserFieldNo as $crate::Word>::ALL[k])
            word (n.short_word()) field (None)
            $($item)*
        }
    };
    (#[user_fields($object:ident)] $($item:tt)*) => {
        $crate::word_enum! {
            @user (1) at (n: $crate::UserFieldNo = |k| <$crate::UserFieldNo as $crate::Word>::ALL[k])
            word (n.word_of($crate::objects::fields::Object::$object)) field (n.field($crate::objects::fields::Object::$object))
            $($item)*
        }
    };
    (#[user_fields($($object:ident),+)] $($item:tt)*) => {
        $crate::word_enum! {
            @user ([$(stringify!($object)),+].len())
            at (
                o: $crate::objects::fields::Object = |k| [$($crate::objects::fields::Object::$object),+][k / $crate::UserFieldNo::COUNT],
                n: $crate::UserFieldNo = |k| <$crate::UserFieldNo as $crate::Word>::ALL[k % $crate::UserFieldNo::COUNT]
            )
            word (n.word_of(o)) field (n.field(o))
            $($item)*
        }
    };
    (
        @user ($types:expr) at ($($part:ident: $ty:ty = |$k:ident| $nth:expr),+) word ($word:expr) field ($field:expr)
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $( $(#[$vmeta:meta])* $variant:ident ),* $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(::strum::IntoStaticStr, ::strum::VariantNames)]
        #[strum(serialize_all = "snake_case")]
        $vis enum $name {
            $( $(#[$vmeta])* $variant, )*
            /// A user field.
            User($($ty),+),
        }

        impl $name {
            /// Its values that are no user field.
            const OWN: &'static [$name] = &[$($name::$variant),*];
            /// How many values it has.
            const COUNT: usize = Self::OWN.len() + $types * $crate::UserFieldNo::COUNT;
        }

        impl $crate::naming::words::Word for $name {
            const ALL: &'static [Self] = &{
                let mut all = [$name::OWN[0]; $name::COUNT];
                let mut i = 0;
                while i < all.len() {
                    all[i] = if i < $name::OWN.len() {
                        $name::OWN[i]
                    } else {
                        $(let $part = { let $k = i - $name::OWN.len(); $nth };)+
                        $name::User($($part),+)
                    };
                    i += 1;
                }
                all
            };
            const WORDS: &'static [&'static str] = &{
                let mut all = [""; $name::COUNT];
                let mut i = 0;
                while i < all.len() {
                    all[i] = match <Self as $crate::naming::words::Word>::ALL[i] {
                        $name::User($($part),+) => $word,
                        _ => <Self as ::strum::VariantNames>::VARIANTS[i],
                    };
                    i += 1;
                }
                all
            };

            fn word(self) -> &'static str {
                if let $name::User($($part),+) = self { $word } else { self.into() }
            }

            fn parse(text: &str) -> Option<Self> {
                let at = Self::WORDS.iter().position(|w| w.eq_ignore_ascii_case(text.trim()))?;
                Self::ALL.get(at).copied()
            }

            #[allow(unused_variables)]
            fn user_field(self) -> Option<$crate::objects::fields::FieldId> {
                if let $name::User($($part),+) = self { $field } else { None }
            }
        }

        $crate::__word_serde!($name);
        $crate::__word_schema!($name);
    };
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $( $(#[$vmeta:meta])* $variant:ident ),* $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(::strum::IntoStaticStr, ::strum::EnumString, ::strum::VariantArray, ::strum::VariantNames)]
        #[strum(serialize_all = "snake_case", ascii_case_insensitive)]
        $vis enum $name {
            $( $(#[$vmeta])* $variant ),*
        }

        impl $crate::naming::words::Word for $name {
            const ALL: &'static [Self] = <Self as ::strum::VariantArray>::VARIANTS;
            const WORDS: &'static [&'static str] = <Self as ::strum::VariantNames>::VARIANTS;

            fn word(self) -> &'static str {
                self.into()
            }

            fn parse(text: &str) -> Option<Self> {
                <Self as ::core::str::FromStr>::from_str(text.trim()).ok()
            }
        }

        $crate::__word_serde!($name);
        $crate::__word_schema!($name);
    };
}

/// How a [`Word`] enum is stored: its word, and any other refused.
#[doc(hidden)]
#[macro_export]
macro_rules! __word_serde {
    ($name:ident) => {
        impl $crate::naming::words::__serde::Serialize for $name {
            fn serialize<S: $crate::naming::words::__serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.serialize_str($crate::naming::words::Word::word(*self))
            }
        }

        impl<'de> $crate::naming::words::__serde::Deserialize<'de> for $name {
            fn deserialize<D: $crate::naming::words::__serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let text = <::std::string::String as $crate::naming::words::__serde::Deserialize>::deserialize(d)?;
                <Self as $crate::naming::words::Word>::parse(&text).ok_or_else(|| {
                    <D::Error as $crate::naming::words::__serde::de::Error>::custom($crate::naming::words::unknown_word_message(
                        &text,
                        stringify!($name),
                        <Self as $crate::naming::words::Word>::WORDS,
                    ))
                })
            }
        }
    };
}

/// The JSON Schema of a [`Word`] enum: a string, one of its words.
#[doc(hidden)]
#[macro_export]
macro_rules! __word_schema {
    ($name:ident) => {
        impl $crate::naming::words::__schemars::JsonSchema for $name {
            fn inline_schema() -> bool {
                true
            }

            fn schema_name() -> ::std::borrow::Cow<'static, str> {
                stringify!($name).into()
            }

            fn json_schema(_: &mut $crate::naming::words::__schemars::SchemaGenerator) -> $crate::naming::words::__schemars::Schema {
                $crate::naming::words::__schemars::json_schema!({
                    "type": "string",
                    "enum": <$name as $crate::naming::words::Word>::WORDS,
                })
            }
        }
    };
}
