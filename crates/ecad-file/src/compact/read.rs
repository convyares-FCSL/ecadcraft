//! Reading a value: a serde deserializer that only trusts the bytes that are there.

use std::sync::Arc;

use serde::de::{self, DeserializeSeed, IntoDeserializer, Visitor};

use super::ids::{COUNTS, digits, join};
use super::names::{Carried, Names, NewName};
use super::{CompactError, MAX_NAME, MAX_NESTING, kind};
use crate::pack::MAX_BODY;

type Result<T> = std::result::Result<T, CompactError>;

/// The value in `bytes`, which must be all of them, read with the names known before it.
///
/// # Errors
/// The bytes are not one value, use a name that is not known, or do not fit `T`.
pub fn read<'de, T: de::Deserialize<'de>>(bytes: &'de [u8], names: &Names) -> Result<T> {
    let mut r = Reader::new(bytes, Some(names));
    let value = T::deserialize(&mut r)?;
    if r.rest.is_empty() { Ok(value) } else { Err(CompactError::new("bytes follow the value")) }
}

/// The names and sessions the value in `bytes` uses for the first time. Needs no names, and checks none.
///
/// # Errors
/// The bytes are not one value.
pub fn carried(bytes: &[u8]) -> Result<Carried> {
    let mut r = Reader::new(bytes, None);
    r.skip()?;
    if r.rest.is_empty() { Ok(r.new) } else { Err(CompactError::new("bytes follow the value")) }
}

/// How many bytes the value at the start of `bytes` takes.
///
/// # Errors
/// They do not start with a whole value.
pub fn first_value(bytes: &[u8]) -> Result<usize> {
    let mut r = Reader::new(bytes, None);
    r.skip()?;
    Ok(bytes.len() - r.rest.len())
}

struct Reader<'de, 'n> {
    rest: &'de [u8],
    /// The names known before the value; `None`: nothing is looked up.
    names: Option<&'n Names>,
    /// What the value has carried so far.
    new: Carried,
    /// Where each new name and each new session stands in `new`.
    new_texts: Vec<usize>,
    new_sessions: Vec<usize>,
    /// The count of the last ID read.
    count: u64,
    depth: usize,
    /// How much more text names and IDs may stand for.
    text_left: usize,
}

/// One value, but for what a list or an object holds.
enum Token<'de> {
    Null,
    Bool(bool),
    Whole(u64),
    Below(i64),
    Number(f64),
    Text(&'de str),
    Name(Arc<str>),
    Id([u8; 32]),
    List(u64),
    Object(u64),
}

impl<'de, 'n> Reader<'de, 'n> {
    fn new(bytes: &'de [u8], names: Option<&'n Names>) -> Self {
        Self { rest: bytes, names, new: Vec::new(), new_texts: Vec::new(), new_sessions: Vec::new(), count: 0, depth: 0, text_left: MAX_BODY }
    }

    fn byte(&mut self) -> Result<u8> {
        let (b, rest) = self.rest.split_first().ok_or_else(CompactError::ended)?;
        self.rest = rest;
        Ok(*b)
    }

    fn bytes(&mut self, n: u64) -> Result<&'de [u8]> {
        let n = usize::try_from(n).map_err(|_| CompactError::ended())?;
        let (b, rest) = self.rest.split_at_checked(n).ok_or_else(CompactError::ended)?;
        self.rest = rest;
        Ok(b)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        let (b, rest) = self.rest.split_first_chunk::<N>().ok_or_else(CompactError::ended)?;
        self.rest = rest;
        Ok(*b)
    }

    fn number(&mut self) -> Result<u64> {
        let mut n = 0u64;
        for shift in (0..64).step_by(7) {
            let b = self.byte()?;
            let bits = u64::from(b & 0x7F);
            if (bits << shift) >> shift != bits {
                break;
            }
            n |= bits << shift;
            if b < 0x80 {
                return Ok(n);
            }
        }
        Err(CompactError::new("a number is too large"))
    }

    fn head(&mut self) -> Result<(u8, u64)> {
        let b = self.byte()?;
        let n = u64::from(b >> 4);
        let n = if n < 15 { n } else { self.number()?.checked_add(15).ok_or_else(|| CompactError::new("a number is too large"))? };
        Ok((b & 15, n))
    }

    fn utf8(bytes: &[u8]) -> Result<&str> {
        std::str::from_utf8(bytes).map_err(|_| CompactError::new("a text is not UTF-8"))
    }

    /// Count `n` bytes of text that come from elsewhere than the value's own bytes.
    fn spend(&mut self, n: usize) -> Result<()> {
        self.text_left = self.text_left.checked_sub(n).ok_or_else(|| CompactError::new(format!("its names stand for more than {MAX_BODY} bytes")))?;
        Ok(())
    }

    fn lost(what: &str, n: u64) -> CompactError {
        CompactError::new(format!("{what} {n} is not in the list of names"))
    }

    /// The new names or sessions the value has carried so far.
    fn own(&mut self, session: bool) -> &mut Vec<usize> {
        if session { &mut self.new_sessions } else { &mut self.new_texts }
    }

    /// Take in a name or session that the value carries with number `n`: the one known by that number, or the next one.
    fn carry(&mut self, n: u64, new: NewName) -> Result<()> {
        let session = matches!(new, NewName::Session(_));
        let known = self.names.map(|k| match &new {
            NewName::Name(text) => (k.len().0 as u64, k.text(n) == Some(text)),
            NewName::Session(s) => (k.len().1 as u64, k.session(n) == Some(*s)),
        });
        if let Some((len, same)) = known {
            let next = len + self.own(session).len() as u64;
            if !(same || n == next) {
                return Err(CompactError::new(format!("the name it brings with number {n} is not the one in the list of names")));
            }
            if same {
                return Ok(());
            }
        }
        let at = self.new.len();
        self.own(session).push(at);
        self.new.push((n, new));
        Ok(())
    }

    /// What the value itself carried with number `n`, after the `known` ones.
    fn carried(&mut self, session: bool, n: u64, known: usize) -> Option<&NewName> {
        let i = usize::try_from(n).ok()?.checked_sub(known)?;
        let at = *self.own(session).get(i)?;
        self.new.get(at).map(|(_, new)| new)
    }

    fn name(&mut self, n: u64) -> Result<Arc<str>> {
        let Some(names) = self.names else { return Ok("".into()) };
        let name = match names.text(n) {
            Some(text) => text.clone(),
            None => match self.carried(false, n, names.len().0) {
                Some(NewName::Name(text)) => text.clone(),
                _ => return Err(Self::lost("name", n)),
            },
        };
        self.spend(name.len())?;
        Ok(name)
    }

    fn id(&mut self, n: u64, new: bool) -> Result<[u8; 32]> {
        if new {
            let session = u64::from_le_bytes(self.array()?);
            self.carry(n, NewName::Session(session))?;
        }
        let by = self.number()?;
        let by = (by >> 1) as i64 ^ -((by & 1) as i64);
        self.count = self.count.wrapping_add(by as u64);
        if self.count >= COUNTS {
            return Err(CompactError::new("an ID's count is out of range"));
        }
        let Some(names) = self.names else { return Ok([b'0'; 32]) };
        let session = match names.session(n) {
            Some(s) => s,
            None => match self.carried(true, n, names.len().1) {
                Some(NewName::Session(s)) => *s,
                _ => return Err(Self::lost("session", n)),
            },
        };
        self.spend(32)?;
        Ok(digits(join(session, self.count)))
    }

    fn token(&mut self) -> Result<Token<'de>> {
        let (k, n) = self.head()?;
        Ok(match k {
            kind::NULL => Token::Null,
            kind::FALSE => Token::Bool(false),
            kind::TRUE => Token::Bool(true),
            kind::WHOLE => Token::Whole(n),
            kind::BELOW => Token::Below(i64::try_from(n).map(|n| !n).map_err(|_| CompactError::new("a number is too large"))?),
            kind::MILLI => Token::Number(n as f64 / 1000.0),
            kind::MILLI_BELOW => Token::Number(-(n as f64) / 1000.0),
            kind::DOUBLE => {
                let v = f64::from_le_bytes(self.array()?);
                if !v.is_finite() {
                    return Err(CompactError::new("a number is not finite"));
                }
                Token::Number(v)
            }
            kind::TEXT => Token::Text(Self::utf8(self.bytes(n)?)?),
            kind::NAME => Token::Name(self.name(n)?),
            kind::NEW_NAME => {
                let len = self.byte()?;
                if usize::from(len) > MAX_NAME {
                    return Err(CompactError::new(format!("a name is longer than {MAX_NAME} bytes")));
                }
                let text: Arc<str> = Self::utf8(self.bytes(len.into())?)?.into();
                self.carry(n, NewName::Name(text.clone()))?;
                Token::Name(text)
            }
            kind::ID | kind::NEW_ID => Token::Id(self.id(n, k == kind::NEW_ID)?),
            kind::WHOLE_ID => Token::Id(digits(u128::from_be_bytes(self.array()?))),
            kind::LIST => Token::List(self.fits(n, 1)?),
            _ => Token::Object(self.fits(n, 2)?),
        })
    }

    /// `n` items of at least `each` bytes, if that many can follow.
    fn fits(&self, n: u64, each: u64) -> Result<u64> {
        if n.saturating_mul(each) <= self.rest.len() as u64 { Ok(n) } else { Err(CompactError::ended()) }
    }

    fn deeper<T>(&mut self, f: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        if self.depth >= MAX_NESTING {
            return Err(CompactError::new(format!("nesting deeper than {MAX_NESTING}")));
        }
        self.depth += 1;
        let done = f(self);
        self.depth -= 1;
        done
    }

    /// Pass over one value, taking in the names it carries.
    fn skip(&mut self) -> Result<()> {
        let items = match self.token()? {
            Token::List(n) => n,
            Token::Object(n) => n.saturating_mul(2),
            _ => return Ok(()),
        };
        self.deeper(|r| (0..items).try_for_each(|_| r.skip()))
    }

    fn give<V: Visitor<'de>>(&mut self, token: Token<'de>, v: V) -> Result<V::Value> {
        match token {
            Token::Null => v.visit_unit(),
            Token::Bool(b) => v.visit_bool(b),
            Token::Whole(n) => v.visit_u64(n),
            Token::Below(n) => v.visit_i64(n),
            Token::Number(n) => v.visit_f64(n),
            Token::Text(t) => v.visit_borrowed_str(t),
            Token::Name(t) => v.visit_str(&t),
            Token::Id(id) => v.visit_str(Self::utf8(&id)?),
            Token::List(n) => self.deeper(|r| {
                let mut items = Items { r, left: n };
                let value = v.visit_seq(&mut items)?;
                if items.left == 0 { Ok(value) } else { Err(CompactError::new("a list has more items than expected")) }
            }),
            Token::Object(n) => self.deeper(|r| {
                let mut items = Items { r, left: n };
                let value = v.visit_map(&mut items)?;
                if items.left == 0 { Ok(value) } else { Err(CompactError::new("an object has more entries than expected")) }
            }),
        }
    }
}

impl<'de> de::Deserializer<'de> for &mut Reader<'de, '_> {
    type Error = CompactError;

    fn deserialize_any<V: Visitor<'de>>(self, v: V) -> Result<V::Value> {
        let token = self.token()?;
        self.give(token, v)
    }

    fn deserialize_option<V: Visitor<'de>>(self, v: V) -> Result<V::Value> {
        if self.rest.first().is_some_and(|b| b & 15 == kind::NULL) {
            self.head()?;
            return v.visit_none();
        }
        v.visit_some(self)
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(self, _: &'static str, v: V) -> Result<V::Value> {
        v.visit_newtype_struct(self)
    }

    fn deserialize_enum<V: Visitor<'de>>(self, _: &'static str, _: &'static [&'static str], v: V) -> Result<V::Value> {
        match self.token()? {
            Token::Object(1) => self.deeper(|r| v.visit_enum(Variant(r))),
            Token::Name(word) => v.visit_enum((&*word).into_deserializer()),
            Token::Text(word) => v.visit_enum(word.into_deserializer()),
            _ => Err(CompactError::new("expected a word, or an object of one")),
        }
    }

    fn deserialize_ignored_any<V: Visitor<'de>>(self, v: V) -> Result<V::Value> {
        self.skip()?;
        v.visit_unit()
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf unit unit_struct seq tuple
        tuple_struct map struct identifier
    }
}

/// What is left of a list or an object.
struct Items<'r, 'de, 'n> {
    r: &'r mut Reader<'de, 'n>,
    left: u64,
}

impl Items<'_, '_, '_> {
    fn next(&mut self) -> bool {
        let more = self.left > 0;
        self.left = self.left.saturating_sub(1);
        more
    }
}

/// The most items a reader is told to make room for before they are read.
const ROOM: u64 = 1024;

impl<'de> de::SeqAccess<'de> for Items<'_, 'de, '_> {
    type Error = CompactError;

    fn next_element_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Result<Option<T::Value>> {
        if self.next() { seed.deserialize(&mut *self.r).map(Some) } else { Ok(None) }
    }

    fn size_hint(&self) -> Option<usize> {
        usize::try_from(self.left.min(ROOM)).ok()
    }
}

impl<'de> de::MapAccess<'de> for Items<'_, 'de, '_> {
    type Error = CompactError;

    fn next_key_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Result<Option<T::Value>> {
        if self.next() { seed.deserialize(Key(&mut *self.r)).map(Some) } else { Ok(None) }
    }

    fn next_value_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Result<T::Value> {
        seed.deserialize(&mut *self.r)
    }

    fn size_hint(&self) -> Option<usize> {
        usize::try_from(self.left.min(ROOM)).ok()
    }
}

/// An object's key: text, and a number where the type has one there.
struct Key<'r, 'de, 'n>(&'r mut Reader<'de, 'n>);

impl<'de> Key<'_, 'de, '_> {
    /// Give the key's text to `f`.
    fn text<T>(self, f: impl FnOnce(&str) -> Result<T>) -> Result<T> {
        match self.0.token()? {
            Token::Text(t) => f(t),
            Token::Name(t) => f(&t),
            Token::Id(id) => f(Reader::utf8(&id)?),
            _ => Err(CompactError::new("a key is not text")),
        }
    }
}

macro_rules! number_keys {
    ($($f:ident $visit:ident $t:ty),*) => {$(
        fn $f<V: Visitor<'de>>(self, v: V) -> Result<V::Value> {
            self.text(|t| match t.parse::<$t>() {
                Ok(n) => v.$visit(n),
                Err(_) => v.visit_str(t),
            })
        }
    )*};
}

impl<'de> de::Deserializer<'de> for Key<'_, 'de, '_> {
    type Error = CompactError;

    fn deserialize_any<V: Visitor<'de>>(self, v: V) -> Result<V::Value> {
        self.text(|t| v.visit_str(t))
    }

    number_keys!(
        deserialize_i8 visit_i8 i8, deserialize_i16 visit_i16 i16, deserialize_i32 visit_i32 i32, deserialize_i64 visit_i64 i64,
        deserialize_u8 visit_u8 u8, deserialize_u16 visit_u16 u16, deserialize_u32 visit_u32 u32, deserialize_u64 visit_u64 u64,
        deserialize_bool visit_bool bool
    );

    fn deserialize_option<V: Visitor<'de>>(self, v: V) -> Result<V::Value> {
        v.visit_some(self)
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(self, _: &'static str, v: V) -> Result<V::Value> {
        v.visit_newtype_struct(self)
    }

    fn deserialize_enum<V: Visitor<'de>>(self, _: &'static str, _: &'static [&'static str], v: V) -> Result<V::Value> {
        self.text(|t| v.visit_enum(t.into_deserializer()))
    }

    serde::forward_to_deserialize_any! {
        i128 u128 f32 f64 char str string bytes byte_buf unit unit_struct seq tuple tuple_struct map struct identifier ignored_any
    }
}

/// An enum's word and what follows it.
struct Variant<'r, 'de, 'n>(&'r mut Reader<'de, 'n>);

impl<'de> de::EnumAccess<'de> for Variant<'_, 'de, '_> {
    type Error = CompactError;
    type Variant = Self;

    fn variant_seed<T: DeserializeSeed<'de>>(self, seed: T) -> Result<(T::Value, Self)> {
        let word = seed.deserialize(Key(&mut *self.0))?;
        Ok((word, self))
    }
}

impl<'de> de::VariantAccess<'de> for Variant<'_, 'de, '_> {
    type Error = CompactError;

    fn unit_variant(self) -> Result<()> {
        de::Deserialize::deserialize(self.0)
    }

    fn newtype_variant_seed<T: DeserializeSeed<'de>>(self, seed: T) -> Result<T::Value> {
        seed.deserialize(self.0)
    }

    fn tuple_variant<V: Visitor<'de>>(self, _: usize, v: V) -> Result<V::Value> {
        de::Deserializer::deserialize_any(self.0, v)
    }

    fn struct_variant<V: Visitor<'de>>(self, _: &'static [&'static str], v: V) -> Result<V::Value> {
        de::Deserializer::deserialize_any(self.0, v)
    }
}
