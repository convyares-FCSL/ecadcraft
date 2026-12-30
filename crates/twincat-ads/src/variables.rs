//! The list of names a PLC sends, taken apart into single variables.
//!
//! # Semantics
//! - The list of symbols says what each top name is, the list of types what an array or a structure is made of. Each element and each member
//!   becomes a variable of its own, under its full name.
//! - What does not add up (a size that is not that of the type, a type that is not in the list) is [`Kind::Other`], never guessed.
//! - A list that breaks off in the middle is no list at all, and one nested deeper than any real one is broken.
//! - What one name, and all of them together, are taken apart into has a limit, so a broken list can't fill the memory.

use std::collections::HashMap;

/// The most variables one top name is taken apart into. A larger one is listed whole, as [`Kind::Other`].
const MOST: usize = 20_000;
/// How deep structures are followed.
const DEEPEST: usize = 16;
/// The most variables in all. Past it, a top name is listed whole.
const MOST_IN_ALL: usize = 500_000;
/// The longest name of a variable or a type.
const LONGEST: usize = 1024;
const FLAG_READ_ONLY: u32 = 0x20;

/// A variable of a program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variable {
    /// Its full name.
    pub name: String,
    /// What it holds.
    pub kind: Kind,
    /// How many bytes it takes.
    pub size: u32,
    /// Whether the PLC lists it as one that can only be read.
    pub read_only: bool,
}

/// What a variable holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// One switch or number.
    Elementary(Elementary),
    /// Any other type, by its name in the PLC.
    Other(String),
}

/// A type of one switch or number. Its values are kept with the lowest byte first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Elementary {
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

impl Elementary {
    /// The type a PLC calls by this name. `None`: it is another kind of type.
    pub fn from_plc_name(name: &str) -> Option<Elementary> {
        Some(match name.trim().to_ascii_uppercase().as_str() {
            "BOOL" => Elementary::Bool,
            "BIT" => Elementary::Bit,
            "SINT" => Elementary::Sint,
            "USINT" | "BYTE" => Elementary::Usint,
            "INT" => Elementary::Int,
            "UINT" | "WORD" => Elementary::Uint,
            "DINT" => Elementary::Dint,
            "UDINT" | "DWORD" => Elementary::Udint,
            "LINT" => Elementary::Lint,
            "ULINT" | "LWORD" => Elementary::Ulint,
            "REAL" => Elementary::Real,
            "LREAL" => Elementary::Lreal,
            _ => return None,
        })
    }

    /// How many bytes a value of it takes.
    pub const fn size(self) -> u32 {
        match self {
            Elementary::Bool | Elementary::Bit | Elementary::Sint | Elementary::Usint => 1,
            Elementary::Int | Elementary::Uint => 2,
            Elementary::Dint | Elementary::Udint | Elementary::Real => 4,
            Elementary::Lint | Elementary::Ulint | Elementary::Lreal => 8,
        }
    }

    /// The number ADS gives the way such a value is kept.
    const fn base(self) -> u32 {
        match self {
            Elementary::Bool | Elementary::Bit => 33,
            Elementary::Sint => 16,
            Elementary::Usint => 17,
            Elementary::Int => 2,
            Elementary::Uint => 18,
            Elementary::Dint => 3,
            Elementary::Udint => 19,
            Elementary::Lint => 20,
            Elementary::Ulint => 21,
            Elementary::Real => 4,
            Elementary::Lreal => 5,
        }
    }
}

struct Type {
    /// What it is an array of, or another name for.
    of: String,
    size: u32,
    /// The first index and the number of elements of each dimension.
    dimensions: Vec<(i32, u32)>,
    members: Vec<Member>,
}

struct Member {
    name: String,
    of: String,
    size: u32,
    base: u32,
}

/// The variables in these two lists. `None`: they can't be read.
pub(crate) fn variables(symbols: &[u8], types: &[u8]) -> Option<Vec<Variable>> {
    let types = read_types(types)?;
    let mut list = Vec::new();
    let mut rest = Bytes(symbols);
    while !rest.0.is_empty() {
        let mut entry = rest.entry()?;
        entry.take(8)?; // where it is kept
        let (size, base, flags) = (entry.u32()?, entry.u32()?, entry.u32()?);
        let (name_length, type_length) = (entry.u16()?, entry.u16()?);
        entry.take(2)?; // the length of the comment
        let whole = Member { name: entry.text(name_length)?, of: entry.text(type_length)?, size, base };
        let from = list.len();
        if !expand(&whole, String::new(), &types, 0, (from + MOST).min(MOST_IN_ALL), &mut list) {
            list.truncate(from);
            list.push(other(whole.name.clone(), format!("{}, too large to list", whole.of), size));
        }
        for variable in &mut list[from..] {
            variable.read_only = flags & FLAG_READ_ONLY != 0;
        }
    }
    Some(list)
}

fn other(name: String, of: String, size: u32) -> Variable {
    Variable { name, kind: Kind::Other(of), size, read_only: false }
}

/// Adds the variable, or all it is made of. `false`: the list, or a name in it, would get too long.
fn expand(what: &Member, before: String, types: &HashMap<String, Type>, depth: usize, most: usize, list: &mut Vec<Variable>) -> bool {
    if list.len() >= most {
        return false;
    }
    let name = before + &what.name;
    if name.len() > LONGEST || what.of.len() > LONGEST {
        return false;
    }
    if let Some(kind) = Elementary::from_plc_name(&what.of) {
        let fits = kind.size() == what.size && kind.base() == what.base;
        list.push(if fits {
            Variable { name, kind: Kind::Elementary(kind), size: what.size, read_only: false }
        } else {
            other(name, what.of.clone(), what.size)
        });
        return true;
    }
    let Some(made) = types.get(&what.of).filter(|made| depth < DEEPEST && made.size == what.size) else {
        list.push(other(name, what.of.clone(), what.size));
        return true;
    };
    if !made.members.is_empty() {
        return made.members.iter().all(|member| expand(member, format!("{name}."), types, depth + 1, most, list));
    }
    let count = made.dimensions.iter().try_fold(1_u32, |all, (_, count)| all.checked_mul(*count)).filter(|_| !made.dimensions.is_empty());
    match count {
        Some(count) if count > 0 && made.size % count == 0 => {
            if count as usize > most.saturating_sub(list.len()) {
                return false;
            }
            // The list gives no base type for an element, so it follows from the name; the size is still compared.
            let base = Elementary::from_plc_name(&made.of).map_or(0, Elementary::base);
            (0..count).all(|at| {
                let element = Member { name: index(at, &made.dimensions), of: made.of.clone(), size: made.size / count, base };
                expand(&element, name.clone(), types, depth + 1, most, list)
            })
        }
        // Another name for a type, an enumeration, or an array with no elements.
        Some(_) | None => {
            list.push(other(name, what.of.clone(), what.size));
            true
        }
    }
}

/// `[1,2]`: the index of that element, the last dimension counting fastest.
fn index(mut at: u32, dimensions: &[(i32, u32)]) -> String {
    let mut parts: Vec<String> = Vec::new();
    for (first, count) in dimensions.iter().rev() {
        parts.push((i64::from(*first) + i64::from(at % count)).to_string());
        at /= count;
    }
    parts.reverse();
    format!("[{}]", parts.join(","))
}

fn read_types(bytes: &[u8]) -> Option<HashMap<String, Type>> {
    let mut types = HashMap::new();
    let mut rest = Bytes(bytes);
    while !rest.0.is_empty() {
        let (own, made) = read_type(&mut rest, 0)?;
        types.insert(own.name, made);
    }
    Some(types)
}

/// One entry of the list of types; a member of a structure is such an entry inside it.
fn read_type(rest: &mut Bytes<'_>, depth: usize) -> Option<(Member, Type)> {
    if depth > DEEPEST {
        return None;
    }
    let mut entry = rest.entry()?;
    entry.take(12)?; // the version and two hashes
    let size = entry.u32()?;
    entry.take(4)?; // where it is in its structure
    let base = entry.u32()?;
    entry.take(4)?; // flags
    let (name_length, type_length, comment_length) = (entry.u16()?, entry.u16()?, entry.u16()?);
    let (dimension_count, member_count) = (entry.u16()?, entry.u16()?);
    let (name, of) = (entry.text(name_length)?, entry.text(type_length)?);
    entry.text(comment_length)?;
    let mut dimensions = Vec::new();
    for _ in 0..dimension_count {
        dimensions.push((entry.u32()?.cast_signed(), entry.u32()?));
    }
    let mut members = Vec::new();
    for _ in 0..member_count {
        members.push(read_type(&mut entry, depth + 1)?.0);
    }
    Some((Member { name, of: of.clone(), size, base }, Type { of, size, dimensions, members }))
}

/// Bytes read from the front. Each read is `None` when there are too few.
struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(taken)
    }

    fn u16(&mut self) -> Option<u16> {
        self.take(2)?.try_into().ok().map(u16::from_le_bytes)
    }

    fn u32(&mut self) -> Option<u32> {
        self.take(4)?.try_into().ok().map(u32::from_le_bytes)
    }

    /// An entry that starts with its own length.
    fn entry(&mut self) -> Option<Bytes<'a>> {
        let length = self.u32()? as usize;
        Some(Bytes(self.take(length.checked_sub(4)?)?))
    }

    /// So many bytes of text and the zero after them. TwinCAT writes names in the Windows code page; outside ASCII they stay as they are.
    fn text(&mut self, length: u16) -> Option<String> {
        let text = self.take(usize::from(length) + 1)?;
        Some(text.get(..usize::from(length))?.iter().map(|byte| char::from(*byte)).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(body: &[u8]) -> Vec<u8> {
        let mut all = u32::try_from(body.len() + 4).unwrap().to_le_bytes().to_vec();
        all.extend(body);
        all
    }

    fn texts(texts: &[&str]) -> Vec<u8> {
        texts.iter().flat_map(|text| text.bytes().chain([0])).collect()
    }

    fn symbol(name: &str, of: &str, size: u32, base: u32, flags: u32) -> Vec<u8> {
        let mut body = vec![0; 8];
        body.extend([size, base, flags].iter().flat_map(|number| number.to_le_bytes()));
        body.extend([name.len(), of.len(), 0].iter().flat_map(|length| (*length as u16).to_le_bytes()));
        body.extend(texts(&[name, of, ""]));
        entry(&body)
    }

    fn made(name: &str, of: &str, size: u32, base: u32, dimensions: &[(i32, u32)], members: &[Vec<u8>]) -> Vec<u8> {
        let mut body = vec![0; 12];
        body.extend([size, 0, base, 0].iter().flat_map(|number| number.to_le_bytes()));
        body.extend([name.len(), of.len(), 0, dimensions.len(), members.len()].iter().flat_map(|length| (*length as u16).to_le_bytes()));
        body.extend(texts(&[name, of, ""]));
        body.extend(dimensions.iter().flat_map(|(first, count)| [first.to_le_bytes(), count.to_le_bytes()].concat()));
        body.extend(members.concat());
        entry(&body)
    }

    fn shown(list: &[Variable]) -> Vec<String> {
        list.iter()
            .map(|variable| match &variable.kind {
                Kind::Elementary(kind) => format!("{} {kind:?}{}", variable.name, if variable.read_only { " read only" } else { "" }),
                Kind::Other(of) => format!("{} other {of}", variable.name),
            })
            .collect()
    }

    #[test]
    fn arrays_and_structures_are_taken_apart_and_other_types_are_not_guessed() {
        let pump = [made("bReady", "BOOL", 1, 33, &[], &[]), made("aSpeed", "ARRAY [1..2] OF INT", 4, 65, &[], &[])];
        let types = [
            made("ARRAY [1..2] OF INT", "INT", 4, 2, &[(1, 2)], &[]),
            made("ST_Pump", "", 6, 65, &[], &pump),
            made("ARRAY [0..1,-1..0] OF ST_Pump", "ST_Pump", 24, 65, &[(0, 2), (-1, 2)], &[]),
            made("E_Mode", "INT", 2, 2, &[], &[]),
        ];
        let symbols = [
            symbol("G.on", "BOOL", 1, 33, 0),
            symbol("G.most", "UDINT", 4, 19, FLAG_READ_ONLY),
            symbol("G.pumps", "ARRAY [0..1,-1..0] OF ST_Pump", 24, 65, 0),
            symbol("G.mode", "E_Mode", 2, 2, 0),
            symbol("G.odd", "INT", 4, 2, 0),
            symbol("G.text", "STRING(80)", 81, 30, 0),
        ];
        let list = variables(&symbols.concat(), &types.concat()).unwrap();
        let mut expected = vec!["G.on Bool".to_owned(), "G.most Udint read only".to_owned()];
        for at in ["0,-1", "0,0", "1,-1", "1,0"] {
            expected.extend([format!("G.pumps[{at}].bReady Bool"), format!("G.pumps[{at}].aSpeed[1] Int"), format!("G.pumps[{at}].aSpeed[2] Int")]);
        }
        expected.extend(["G.mode other E_Mode", "G.odd other INT", "G.text other STRING(80)"].map(str::to_owned));
        assert_eq!(shown(&list), expected);
    }

    #[test]
    fn a_huge_array_is_listed_whole_and_a_broken_list_is_none() {
        let types = made("ARRAY [0..999999] OF INT", "INT", 2_000_000, 2, &[(0, 1_000_000)], &[]);
        let symbols = symbol("G.big", "ARRAY [0..999999] OF INT", 2_000_000, 65, 0);
        assert_eq!(shown(&variables(&symbols, &types).unwrap()), ["G.big other ARRAY [0..999999] OF INT, too large to list"]);
        for length in 1..symbols.len() {
            assert!(variables(&symbols[..length], &types).is_none(), "{length}");
        }
        for length in 1..types.len() {
            assert!(variables(&symbols, &types[..length]).is_none(), "{length}");
        }
    }

    #[test]
    fn a_list_nested_without_end_is_no_list_and_a_name_without_end_is_listed_whole() {
        let mut nested = made("T", "", 1, 65, &[], &[]);
        for _ in 0..5_000 {
            nested = made("T", "", 1, 65, &[], &[nested]);
        }
        assert!(variables(&[], &nested).is_none());
        // A structure that is made of itself under a long name.
        let long = "m".repeat(200);
        let types = made("ST", "", 1, 65, &[], &[made(&long, "ST", 1, 65, &[], &[])]);
        assert_eq!(shown(&variables(&symbol("G.s", "ST", 1, 65, 0), &types).unwrap()), ["G.s other ST, too large to list"]);
    }
}
