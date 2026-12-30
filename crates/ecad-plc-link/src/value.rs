//! The types of variable that can be used, and their values.
//!
//! # Semantics
//! - A type is read from its name in the PLC and nothing else. `BYTE`, `WORD`, `DWORD` and `LWORD` are whole numbers with no sign. Every other
//!   name (a string, a time, an enumeration, a type of the program's own) is no [`ValueType`], even when it is stored as a number.
//! - A number becomes a [`Value`] only if its type can hold it. A whole-number type refuses a fraction; `REAL` and `LREAL` take the nearest
//!   number they have, and refuse one that is too large, or that is no number.
//! - The bytes of a value are as a PLC keeps them: the lowest byte first.

use std::fmt;

/// A type of variable that can be written and read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ValueType {
    /// `BOOL`.
    Bool,
    /// `BIT`.
    Bit,
    /// `SINT`: 8 bits, with a sign.
    Sint,
    /// `USINT` or `BYTE`: 8 bits.
    Usint,
    /// `INT`: 16 bits, with a sign.
    Int,
    /// `UINT` or `WORD`: 16 bits.
    Uint,
    /// `DINT`: 32 bits, with a sign.
    Dint,
    /// `UDINT` or `DWORD`: 32 bits.
    Udint,
    /// `LINT`: 64 bits, with a sign.
    Lint,
    /// `ULINT` or `LWORD`: 64 bits.
    Ulint,
    /// `REAL`: a decimal number of 32 bits.
    Real,
    /// `LREAL`: a decimal number of 64 bits.
    Lreal,
}

/// The value of a variable, with its type.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Value {
    /// A `BOOL`.
    Bool(bool),
    /// A `BIT`.
    Bit(bool),
    /// A `SINT`.
    Sint(i8),
    /// A `USINT` or `BYTE`.
    Usint(u8),
    /// An `INT`.
    Int(i16),
    /// A `UINT` or `WORD`.
    Uint(u16),
    /// A `DINT`.
    Dint(i32),
    /// A `UDINT` or `DWORD`.
    Udint(u32),
    /// A `LINT`.
    Lint(i64),
    /// A `ULINT` or `LWORD`.
    Ulint(u64),
    /// A `REAL`.
    Real(f32),
    /// An `LREAL`.
    Lreal(f64),
}

/// A value that its type can't hold.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{given} does not fit {kind}, which holds {}", .kind.holds())]
pub struct DoesNotFit {
    /// The value given.
    pub given: String,
    /// The type it was meant for.
    pub kind: ValueType,
}

impl ValueType {
    /// The type a PLC calls by this name. `None`: it is not one that can be used.
    pub fn from_plc_name(name: &str) -> Option<ValueType> {
        Some(match name.trim().to_ascii_uppercase().as_str() {
            "BOOL" => ValueType::Bool,
            "BIT" => ValueType::Bit,
            "SINT" => ValueType::Sint,
            "USINT" | "BYTE" => ValueType::Usint,
            "INT" => ValueType::Int,
            "UINT" | "WORD" => ValueType::Uint,
            "DINT" => ValueType::Dint,
            "UDINT" | "DWORD" => ValueType::Udint,
            "LINT" => ValueType::Lint,
            "ULINT" | "LWORD" => ValueType::Ulint,
            "REAL" => ValueType::Real,
            "LREAL" => ValueType::Lreal,
            _ => return None,
        })
    }

    /// Its name in a PLC.
    pub const fn plc_name(self) -> &'static str {
        match self {
            ValueType::Bool => "BOOL",
            ValueType::Bit => "BIT",
            ValueType::Sint => "SINT",
            ValueType::Usint => "USINT",
            ValueType::Int => "INT",
            ValueType::Uint => "UINT",
            ValueType::Dint => "DINT",
            ValueType::Udint => "UDINT",
            ValueType::Lint => "LINT",
            ValueType::Ulint => "ULINT",
            ValueType::Real => "REAL",
            ValueType::Lreal => "LREAL",
        }
    }

    /// How many bytes a value of it takes.
    pub const fn size(self) -> usize {
        match self {
            ValueType::Bool | ValueType::Bit | ValueType::Sint | ValueType::Usint => 1,
            ValueType::Int | ValueType::Uint => 2,
            ValueType::Dint | ValueType::Udint | ValueType::Real => 4,
            ValueType::Lint | ValueType::Ulint | ValueType::Lreal => 8,
        }
    }

    const fn holds(self) -> &'static str {
        match self {
            ValueType::Bool | ValueType::Bit => "on or off",
            ValueType::Sint => "whole numbers from -128 to 127",
            ValueType::Usint => "whole numbers from 0 to 255",
            ValueType::Int => "whole numbers from -32768 to 32767",
            ValueType::Uint => "whole numbers from 0 to 65535",
            ValueType::Dint => "whole numbers from -2147483648 to 2147483647",
            ValueType::Udint => "whole numbers from 0 to 4294967295",
            ValueType::Lint => "whole numbers of 64 bits with a sign",
            ValueType::Ulint => "whole numbers of 64 bits from 0 up",
            ValueType::Real => "decimal numbers of 32 bits",
            ValueType::Lreal => "decimal numbers of 64 bits",
        }
    }

    /// The lowest and the highest whole number it holds. `None`: it is on or off, or a decimal number.
    pub fn ends(self) -> Option<[i128; 2]> {
        fn of<T: Into<i128>>(low: T, high: T) -> Option<[i128; 2]> {
            Some([low.into(), high.into()])
        }
        match self {
            ValueType::Bool | ValueType::Bit | ValueType::Real | ValueType::Lreal => None,
            ValueType::Sint => of(i8::MIN, i8::MAX),
            ValueType::Usint => of(u8::MIN, u8::MAX),
            ValueType::Int => of(i16::MIN, i16::MAX),
            ValueType::Uint => of(u16::MIN, u16::MAX),
            ValueType::Dint => of(i32::MIN, i32::MAX),
            ValueType::Udint => of(u32::MIN, u32::MAX),
            ValueType::Lint => of(i64::MIN, i64::MAX),
            ValueType::Ulint => of(u64::MIN, u64::MAX),
        }
    }

    /// 0, or FALSE.
    pub const fn zero(self) -> Value {
        match self {
            ValueType::Bool => Value::Bool(false),
            ValueType::Bit => Value::Bit(false),
            ValueType::Sint => Value::Sint(0),
            ValueType::Usint => Value::Usint(0),
            ValueType::Int => Value::Int(0),
            ValueType::Uint => Value::Uint(0),
            ValueType::Dint => Value::Dint(0),
            ValueType::Udint => Value::Udint(0),
            ValueType::Lint => Value::Lint(0),
            ValueType::Ulint => Value::Ulint(0),
            ValueType::Real => Value::Real(0.0),
            ValueType::Lreal => Value::Lreal(0.0),
        }
    }

    /// On or off, as a value of this type.
    ///
    /// # Errors
    /// [`DoesNotFit`] when the type is a number.
    pub fn switched(self, on: bool) -> Result<Value, DoesNotFit> {
        match self {
            ValueType::Bool => Ok(Value::Bool(on)),
            ValueType::Bit => Ok(Value::Bit(on)),
            ValueType::Sint
            | ValueType::Usint
            | ValueType::Int
            | ValueType::Uint
            | ValueType::Dint
            | ValueType::Udint
            | ValueType::Lint
            | ValueType::Ulint
            | ValueType::Real
            | ValueType::Lreal => Err(DoesNotFit { given: on_off(on).to_owned(), kind: self }),
        }
    }

    /// A whole number, as a value of this type.
    ///
    /// # Errors
    /// [`DoesNotFit`] when it is outside what the type holds, or the type is on or off.
    pub fn whole(self, number: i128) -> Result<Value, DoesNotFit> {
        let value = match self {
            ValueType::Bool | ValueType::Bit => None,
            ValueType::Sint => number.try_into().ok().map(Value::Sint),
            ValueType::Usint => number.try_into().ok().map(Value::Usint),
            ValueType::Int => number.try_into().ok().map(Value::Int),
            ValueType::Uint => number.try_into().ok().map(Value::Uint),
            ValueType::Dint => number.try_into().ok().map(Value::Dint),
            ValueType::Udint => number.try_into().ok().map(Value::Udint),
            ValueType::Lint => number.try_into().ok().map(Value::Lint),
            ValueType::Ulint => number.try_into().ok().map(Value::Ulint),
            ValueType::Real => Some(Value::Real(number as f32)),
            ValueType::Lreal => Some(Value::Lreal(number as f64)),
        };
        value.filter(Value::is_sound).ok_or_else(|| DoesNotFit { given: number.to_string(), kind: self })
    }

    /// A decimal number, as a value of this type.
    ///
    /// # Errors
    /// [`DoesNotFit`] when it is outside what the type holds, is no number, or is a fraction and the type holds whole numbers.
    pub fn decimal(self, number: f64) -> Result<Value, DoesNotFit> {
        let refused = || DoesNotFit { given: number.to_string(), kind: self };
        match self {
            ValueType::Real => Some(Value::Real(number as f32)).filter(Value::is_sound).ok_or_else(refused),
            ValueType::Lreal => Some(Value::Lreal(number)).filter(Value::is_sound).ok_or_else(refused),
            ValueType::Bool
            | ValueType::Bit
            | ValueType::Sint
            | ValueType::Usint
            | ValueType::Int
            | ValueType::Uint
            | ValueType::Dint
            | ValueType::Udint
            | ValueType::Lint
            | ValueType::Ulint => {
                if number.is_finite() && number.fract() == 0.0 {
                    // A number past the ends of `i128` becomes its end, which no type here holds.
                    self.whole(number as i128).map_err(|_| refused())
                } else {
                    Err(refused())
                }
            }
        }
    }

    /// The value these bytes of a PLC hold. `None`: they are not as many as the type has.
    pub fn from_bytes(self, bytes: &[u8]) -> Option<Value> {
        Some(match self {
            ValueType::Bool => Value::Bool(u8::from_le_bytes(bytes.try_into().ok()?) != 0),
            ValueType::Bit => Value::Bit(u8::from_le_bytes(bytes.try_into().ok()?) != 0),
            ValueType::Sint => Value::Sint(i8::from_le_bytes(bytes.try_into().ok()?)),
            ValueType::Usint => Value::Usint(u8::from_le_bytes(bytes.try_into().ok()?)),
            ValueType::Int => Value::Int(i16::from_le_bytes(bytes.try_into().ok()?)),
            ValueType::Uint => Value::Uint(u16::from_le_bytes(bytes.try_into().ok()?)),
            ValueType::Dint => Value::Dint(i32::from_le_bytes(bytes.try_into().ok()?)),
            ValueType::Udint => Value::Udint(u32::from_le_bytes(bytes.try_into().ok()?)),
            ValueType::Lint => Value::Lint(i64::from_le_bytes(bytes.try_into().ok()?)),
            ValueType::Ulint => Value::Ulint(u64::from_le_bytes(bytes.try_into().ok()?)),
            ValueType::Real => Value::Real(f32::from_le_bytes(bytes.try_into().ok()?)),
            ValueType::Lreal => Value::Lreal(f64::from_le_bytes(bytes.try_into().ok()?)),
        })
    }
}

impl fmt::Display for ValueType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.plc_name())
    }
}

impl Value {
    /// The type it is of.
    pub const fn kind(&self) -> ValueType {
        match self {
            Value::Bool(_) => ValueType::Bool,
            Value::Bit(_) => ValueType::Bit,
            Value::Sint(_) => ValueType::Sint,
            Value::Usint(_) => ValueType::Usint,
            Value::Int(_) => ValueType::Int,
            Value::Uint(_) => ValueType::Uint,
            Value::Dint(_) => ValueType::Dint,
            Value::Udint(_) => ValueType::Udint,
            Value::Lint(_) => ValueType::Lint,
            Value::Ulint(_) => ValueType::Ulint,
            Value::Real(_) => ValueType::Real,
            Value::Lreal(_) => ValueType::Lreal,
        }
    }

    /// Its number. `None`: it is on or off.
    pub fn number(&self) -> Option<f64> {
        Some(match self {
            Value::Bool(_) | Value::Bit(_) => return None,
            Value::Sint(number) => (*number).into(),
            Value::Usint(number) => (*number).into(),
            Value::Int(number) => (*number).into(),
            Value::Uint(number) => (*number).into(),
            Value::Dint(number) => (*number).into(),
            Value::Udint(number) => (*number).into(),
            Value::Lint(number) => *number as f64,
            Value::Ulint(number) => *number as f64,
            Value::Real(number) => (*number).into(),
            Value::Lreal(number) => *number,
        })
    }

    /// Its bytes, as many as its type has.
    pub fn to_bytes(&self) -> Vec<u8> {
        match self {
            Value::Bool(on) | Value::Bit(on) => vec![u8::from(*on)],
            Value::Sint(number) => number.to_le_bytes().to_vec(),
            Value::Usint(number) => number.to_le_bytes().to_vec(),
            Value::Int(number) => number.to_le_bytes().to_vec(),
            Value::Uint(number) => number.to_le_bytes().to_vec(),
            Value::Dint(number) => number.to_le_bytes().to_vec(),
            Value::Udint(number) => number.to_le_bytes().to_vec(),
            Value::Lint(number) => number.to_le_bytes().to_vec(),
            Value::Ulint(number) => number.to_le_bytes().to_vec(),
            Value::Real(number) => number.to_le_bytes().to_vec(),
            Value::Lreal(number) => number.to_le_bytes().to_vec(),
        }
    }

    /// Whether it may be written: a decimal that is no number, or has no end, may not.
    pub fn is_sound(&self) -> bool {
        match self {
            Value::Real(number) => number.is_finite(),
            Value::Lreal(number) => number.is_finite(),
            Value::Bool(_)
            | Value::Bit(_)
            | Value::Sint(_)
            | Value::Usint(_)
            | Value::Int(_)
            | Value::Uint(_)
            | Value::Dint(_)
            | Value::Udint(_)
            | Value::Lint(_)
            | Value::Ulint(_) => true,
        }
    }
}

const fn on_off(on: bool) -> &'static str {
    if on { "TRUE" } else { "FALSE" }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Bool(on) | Value::Bit(on) => f.write_str(on_off(*on)),
            Value::Sint(number) => write!(f, "{number}"),
            Value::Usint(number) => write!(f, "{number}"),
            Value::Int(number) => write!(f, "{number}"),
            Value::Uint(number) => write!(f, "{number}"),
            Value::Dint(number) => write!(f, "{number}"),
            Value::Udint(number) => write!(f, "{number}"),
            Value::Lint(number) => write!(f, "{number}"),
            Value::Ulint(number) => write!(f, "{number}"),
            Value::Real(number) => write!(f, "{number}"),
            Value::Lreal(number) => write!(f, "{number}"),
        }
    }
}
