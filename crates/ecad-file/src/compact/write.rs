//! Writing a value: a serde serializer.

use serde::ser::{self, Serialize};

use super::ids::{of_text, split};
use super::names::{Names, NewName};
use super::{CompactError, MAX_EXACT, MAX_NAME, kind};

type Result<T> = std::result::Result<T, CompactError>;

/// The bytes of `value`, written with the names known in `names`, which gets those it uses for the first time, as coming with
/// step `seq`.
///
/// # Errors
/// A number that is not finite, or a type that JSON cannot say. `names` is then as it was.
pub fn write<T: ?Sized + Serialize>(value: &T, names: &mut Names, seq: u64) -> Result<Vec<u8>> {
    let known = names.len();
    let mut w = Writer { out: Vec::with_capacity(256), names, seq, count: 0, key: false, once: false };
    match value.serialize(&mut w) {
        Ok(()) => Ok(w.out),
        Err(e) => {
            names.truncate(known);
            Err(e)
        }
    }
}

/// The newtype that [`Once`] is to this serializer; any other serializer writes only what is in it.
const ONCE: &str = "ecad-once";

/// A value that is written once and not again: a name in it that is not known stays text, so it takes no number from the names that
/// every later step uses.
#[derive(serde::Serialize)]
#[serde(rename = "ecad-once")]
pub struct Once<'a, T>(pub &'a T);

struct Writer<'n> {
    out: Vec<u8>,
    names: &'n mut Names,
    seq: u64,
    /// The count of the last ID written.
    count: u64,
    /// An object's key comes next: a name, or a number as text.
    key: bool,
    /// In a [`Once`].
    once: bool,
}

impl Writer<'_> {
    fn head(&mut self, kind: u8, n: u64) {
        if n < 15 {
            self.out.push(kind | ((n as u8) << 4));
        } else {
            self.out.push(kind | 0xF0);
            self.number(n - 15);
        }
    }

    fn number(&mut self, mut n: u64) {
        while n > 0x7F {
            self.out.push(n as u8 | 0x80);
            n >>= 7;
        }
        self.out.push(n as u8);
    }

    fn text(&mut self, text: &str) {
        self.head(kind::TEXT, text.len() as u64);
        self.out.extend_from_slice(text.as_bytes());
    }

    fn name(&mut self, name: &str) {
        if let Some(n) = self.names.number_of(name) {
            self.head(kind::NAME, n);
        } else if self.once || name.len() > MAX_NAME {
            self.text(name);
        } else {
            let n = self.names.add(NewName::Name(name.into()), self.seq);
            self.head(kind::NEW_NAME, n);
            self.out.push(name.len() as u8);
            self.out.extend_from_slice(name.as_bytes());
        }
    }

    fn id(&mut self, id: u128) {
        // The first ID of a session does not start it: a cable's cores have a session each, with one ID in it.
        let known = |(session, count): &(u64, u64)| *count != 1 || self.names.number_of_session(*session).is_some();
        let Some((session, count)) = split(id).filter(known) else {
            self.out.push(kind::WHOLE_ID);
            self.out.extend_from_slice(&id.to_be_bytes());
            return;
        };
        if let Some(n) = self.names.number_of_session(session) {
            self.head(kind::ID, n);
        } else {
            let n = self.names.add(NewName::Session(session), self.seq);
            self.head(kind::NEW_ID, n);
            self.out.extend_from_slice(&session.to_le_bytes());
        }
        // Counts are far below 2^63, so their difference is one.
        let by = count.wrapping_sub(self.count) as i64;
        self.count = count;
        self.number(((by << 1) ^ (by >> 63)) as u64);
    }
}

/// The items of a list or the entries of an object, being written.
struct Items<'w, 'n> {
    to: &'w mut Writer<'n>,
    kind: u8,
    /// Where they begin.
    at: usize,
    /// How many were announced, and so written before them.
    announced: Option<usize>,
    count: usize,
}

impl<'w, 'n> Items<'w, 'n> {
    fn begin(to: &'w mut Writer<'n>, kind: u8, announced: Option<usize>) -> Result<Self> {
        if to.key {
            return Err(CompactError::new("a key is not text"));
        }
        if let Some(n) = announced {
            to.head(kind, n as u64);
        }
        Ok(Items { at: to.out.len(), to, kind, announced, count: 0 })
    }

    fn finish(self) -> Result<()> {
        match self.announced {
            Some(n) if n == self.count => Ok(()),
            Some(n) => Err(CompactError::new(format!("{n} parts announced, {} given", self.count))),
            None => {
                let items = self.to.out.split_off(self.at);
                self.to.head(self.kind, self.count as u64);
                self.to.out.extend_from_slice(&items);
                Ok(())
            }
        }
    }
}

impl<'w, 'n> ser::Serializer for &'w mut Writer<'n> {
    type Ok = ();
    type Error = CompactError;
    type SerializeSeq = Items<'w, 'n>;
    type SerializeTuple = Items<'w, 'n>;
    type SerializeTupleStruct = Items<'w, 'n>;
    type SerializeTupleVariant = Items<'w, 'n>;
    type SerializeMap = Items<'w, 'n>;
    type SerializeStruct = Items<'w, 'n>;
    type SerializeStructVariant = Items<'w, 'n>;

    fn serialize_bool(self, v: bool) -> Result<()> {
        if self.key {
            return self.serialize_str(if v { "true" } else { "false" });
        }
        self.out.push(if v { kind::TRUE } else { kind::FALSE });
        Ok(())
    }

    fn serialize_i8(self, v: i8) -> Result<()> {
        self.serialize_i64(v.into())
    }

    fn serialize_i16(self, v: i16) -> Result<()> {
        self.serialize_i64(v.into())
    }

    fn serialize_i32(self, v: i32) -> Result<()> {
        self.serialize_i64(v.into())
    }

    fn serialize_i64(self, v: i64) -> Result<()> {
        if self.key {
            return self.serialize_str(&v.to_string());
        }
        match u64::try_from(v) {
            Ok(n) => self.head(kind::WHOLE, n),
            Err(_) => self.head(kind::BELOW, !v as u64),
        }
        Ok(())
    }

    fn serialize_u8(self, v: u8) -> Result<()> {
        self.serialize_u64(v.into())
    }

    fn serialize_u16(self, v: u16) -> Result<()> {
        self.serialize_u64(v.into())
    }

    fn serialize_u32(self, v: u32) -> Result<()> {
        self.serialize_u64(v.into())
    }

    fn serialize_u64(self, v: u64) -> Result<()> {
        if self.key {
            return self.serialize_str(&v.to_string());
        }
        self.head(kind::WHOLE, v);
        Ok(())
    }

    fn serialize_f32(self, v: f32) -> Result<()> {
        self.serialize_f64(v.into())
    }

    /// A whole number and one of whole thousandths are written as such when that gives the same number back.
    fn serialize_f64(self, v: f64) -> Result<()> {
        if self.key || !v.is_finite() {
            return Err(CompactError::new(format!("{v} cannot be stored here")));
        }
        let thousandths = (v * 1000.0).round();
        if v.fract() == 0.0 && v.abs() <= MAX_EXACT && (v != 0.0 || v.is_sign_positive()) {
            return self.serialize_i64(v as i64);
        }
        if thousandths != 0.0 && thousandths.abs() <= MAX_EXACT && thousandths / 1000.0 == v {
            self.head(if v < 0.0 { kind::MILLI_BELOW } else { kind::MILLI }, thousandths.abs() as u64);
        } else {
            self.out.push(kind::DOUBLE);
            self.out.extend_from_slice(&v.to_le_bytes());
        }
        Ok(())
    }

    fn serialize_char(self, v: char) -> Result<()> {
        self.serialize_str(v.encode_utf8(&mut [0; 4]))
    }

    fn serialize_str(self, v: &str) -> Result<()> {
        let key = std::mem::take(&mut self.key);
        if let Some(id) = of_text(v) {
            self.id(id);
        } else if key {
            self.name(v);
        } else {
            self.text(v);
        }
        Ok(())
    }

    fn serialize_bytes(self, v: &[u8]) -> Result<()> {
        ser::Serializer::collect_seq(self, v)
    }

    fn serialize_none(self) -> Result<()> {
        self.serialize_unit()
    }

    fn serialize_some<T: ?Sized + Serialize>(self, v: &T) -> Result<()> {
        v.serialize(self)
    }

    fn serialize_unit(self) -> Result<()> {
        if self.key {
            return Err(CompactError::new("a key is not text"));
        }
        self.out.push(kind::NULL);
        Ok(())
    }

    fn serialize_unit_struct(self, _: &'static str) -> Result<()> {
        self.serialize_unit()
    }

    fn serialize_unit_variant(self, _: &'static str, _: u32, word: &'static str) -> Result<()> {
        self.key = false;
        self.name(word);
        Ok(())
    }

    fn serialize_newtype_struct<T: ?Sized + Serialize>(self, name: &'static str, v: &T) -> Result<()> {
        let within = self.once;
        self.once |= name == ONCE;
        let written = v.serialize(&mut *self);
        self.once = within;
        written
    }

    fn serialize_newtype_variant<T: ?Sized + Serialize>(self, _: &'static str, _: u32, word: &'static str, v: &T) -> Result<()> {
        self.object_of_one()?;
        self.name(word);
        v.serialize(self)
    }

    fn serialize_seq(self, len: Option<usize>) -> Result<Items<'w, 'n>> {
        Items::begin(self, kind::LIST, len)
    }

    fn serialize_tuple(self, len: usize) -> Result<Items<'w, 'n>> {
        self.serialize_seq(Some(len))
    }

    fn serialize_tuple_struct(self, _: &'static str, len: usize) -> Result<Items<'w, 'n>> {
        self.serialize_seq(Some(len))
    }

    fn serialize_tuple_variant(self, _: &'static str, _: u32, word: &'static str, len: usize) -> Result<Items<'w, 'n>> {
        self.object_of_one()?;
        self.name(word);
        self.serialize_seq(Some(len))
    }

    fn serialize_map(self, len: Option<usize>) -> Result<Items<'w, 'n>> {
        Items::begin(self, kind::OBJECT, len)
    }

    fn serialize_struct(self, _: &'static str, len: usize) -> Result<Items<'w, 'n>> {
        self.serialize_map(Some(len))
    }

    fn serialize_struct_variant(self, _: &'static str, _: u32, word: &'static str, len: usize) -> Result<Items<'w, 'n>> {
        self.object_of_one()?;
        self.name(word);
        self.serialize_map(Some(len))
    }
}

impl Writer<'_> {
    fn object_of_one(&mut self) -> Result<()> {
        if self.key {
            return Err(CompactError::new("a key is not text"));
        }
        self.head(kind::OBJECT, 1);
        Ok(())
    }
}

macro_rules! lists {
    ($($trait:ident $f:ident),*) => {$(
        impl ser::$trait for Items<'_, '_> {
            type Ok = ();
            type Error = CompactError;

            fn $f<T: ?Sized + Serialize>(&mut self, v: &T) -> Result<()> {
                self.count += 1;
                v.serialize(&mut *self.to)
            }

            fn end(self) -> Result<()> {
                self.finish()
            }
        }
    )*};
}
lists!(SerializeSeq serialize_element, SerializeTuple serialize_element, SerializeTupleStruct serialize_field, SerializeTupleVariant serialize_field);

macro_rules! structs {
    ($($trait:ident),*) => {$(
        impl ser::$trait for Items<'_, '_> {
            type Ok = ();
            type Error = CompactError;

            fn serialize_field<T: ?Sized + Serialize>(&mut self, name: &'static str, v: &T) -> Result<()> {
                self.count += 1;
                self.to.name(name);
                v.serialize(&mut *self.to)
            }

            fn end(self) -> Result<()> {
                self.finish()
            }
        }
    )*};
}
structs!(SerializeStruct, SerializeStructVariant);

impl ser::SerializeMap for Items<'_, '_> {
    type Ok = ();
    type Error = CompactError;

    fn serialize_key<T: ?Sized + Serialize>(&mut self, key: &T) -> Result<()> {
        self.count += 1;
        self.to.key = true;
        let written = key.serialize(&mut *self.to);
        self.to.key = false;
        written
    }

    fn serialize_value<T: ?Sized + Serialize>(&mut self, v: &T) -> Result<()> {
        v.serialize(&mut *self.to)
    }

    fn end(self) -> Result<()> {
        self.finish()
    }
}
