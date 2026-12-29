//! The connector families: what each is called, its usual pin counts and pin names, and which symbols draw its halves.
//!
//! # Semantics
//! - The list is data (`defaults/connector_families.toml`), read once; a project stores a family's word, or the name of one of
//!   its own ([`ConnectorFamily`]). A word the list has no family for is drawn plain and shows as it is.
//! - A pin count or a pin name of the list is an offer: any other can be typed.

use std::sync::LazyLock;

use ecad_model::objects::devices::{Connector, ConnectorFamily};
use serde::Deserialize;

use crate::CmdError;
use crate::checks::{Fill, Sentence};
use crate::connectors::{MAX_PINS, PIN_KEYS};
use crate::symbols::{Side, Starter, StarterKey};

const FILE: &str = include_str!("../../defaults/connector_families.toml");

/// What a family of one's own is typed after (`custom:Hopper plug`).
pub const CUSTOM: &str = "custom:";
/// A half's description where its family gives none.
const SOCKET: &str = "{family} socket, {n}-pin";
const PLUG: &str = "{family} plug, {n}-pin";

/// Which ready-drawn symbols a family's halves use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Picture {
    #[default]
    Plain,
    M12,
    Dsub,
}

/// One listed family (`defaults/connector_families.toml` says what each field is).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Family {
    pub word: String,
    pub name: String,
    pub group: String,
    #[serde(default)]
    pub variant: Option<String>,
    #[serde(default)]
    pub pins: Vec<usize>,
    #[serde(default)]
    names: Vec<Vec<String>>,
    #[serde(default)]
    earth: bool,
    #[serde(default)]
    pub socket: Option<String>,
    #[serde(default)]
    pub plug: Option<String>,
    #[serde(default)]
    picture: Picture,
    #[serde(default)]
    one_piece: Option<String>,
    #[serde(default)]
    also: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    family: Vec<Family>,
}

fn read_file() -> Result<Vec<Family>, toml::de::Error> {
    toml::from_str::<File>(FILE).map(|f| f.family)
}

/// Every listed family, in the order the builder shows them.
pub fn families() -> &'static [Family] {
    static FAMILIES: LazyLock<Vec<Family>> = LazyLock::new(|| read_file().unwrap_or_default());
    &FAMILIES
}

/// Text without case, spaces or hyphens: how a typed family is compared.
fn bare(text: &str) -> String {
    text.trim().chars().take(64).filter(|c| !matches!(c, '-' | ' ' | '_')).collect::<String>().to_lowercase()
}

impl Family {
    /// The family as a project stores it.
    pub fn stored(&self) -> ConnectorFamily {
        ConnectorFamily::listed(&self.word)
    }

    /// What its button says in its row of the builder.
    pub fn button(&self) -> &str {
        self.variant.as_deref().unwrap_or(&self.name)
    }

    /// Its usual names of `n` pins, where they are not just numbers.
    fn usual(&self, n: usize) -> Option<Vec<String>> {
        if let Some(list) = self.names.iter().find(|l| l.len() == n) {
            return Some(list.clone());
        }
        (self.earth && n > 1 && n <= MAX_PINS).then(|| (1..n).map(|i| i.to_string()).chain(["PE".to_string()]).collect())
    }
}

/// The listed family `f` is; `None` for one of a project's own.
fn listed(f: &ConnectorFamily) -> Option<&'static Family> {
    if matches!(f, ConnectorFamily::Custom(_)) {
        return None;
    }
    families().iter().find(|x| x.word == f.word())
}

/// The family `text` names: a listed one by its word or its name (case, spaces and hyphens ignored), or `custom:` and a name of one's own.
///
/// # Errors
/// No listed family has that name; a name of one's own that is empty or too long.
pub fn read(text: &str) -> Result<ConnectorFamily, CmdError> {
    let t = text.trim();
    if let Some(name) = t.get(..CUSTOM.len()).filter(|p| p.eq_ignore_ascii_case(CUSTOM)).and_then(|p| t.get(p.len()..)) {
        return name.parse().map(ConnectorFamily::Custom).map_err(|e| CmdError::refused(format!("The connector type's name: {e}.")));
    }
    let want = bare(t);
    let hit = families().iter().find(|f| bare(&f.word) == want || bare(&f.name) == want || f.also.iter().any(|a| bare(a) == want));
    hit.map(Family::stored).ok_or_else(|| {
        let words: Vec<&str> = families().iter().map(|f| f.word.as_str()).collect();
        let shown: String = t.chars().take(32).filter(|c| !c.is_control()).collect();
        CmdError::refused(format!("No connector type \"{shown}\". Type one of {}, or custom: and a name of your own.", words.join(", ")))
    })
}

/// Family `f` as [`read`] takes it.
pub fn typed(f: &ConnectorFamily) -> String {
    match f {
        ConnectorFamily::Custom(name) => format!("{CUSTOM}{name}"),
        _ => f.word().to_string(),
    }
}

/// Whether `text` names a family ([`read`]).
pub(crate) fn reads(text: &str) -> bool {
    read(text).is_ok()
}

/// The name of a listed family.
pub fn name(f: &ConnectorFamily) -> Option<&'static str> {
    listed(f).map(|f| f.name.as_str())
}

/// What a family's halves come in.
pub trait FamilyRules {
    /// The words a person reads: `D-sub`, `M12 A-coded`, or the name of one's own.
    fn name(&self) -> &str;
    /// Its usual pin counts; empty for a one-piece family and one of a project's own.
    fn sizes(&self) -> &'static [usize];
    /// Its usual names of `n` pins, where they are not just numbers.
    fn usual_names(&self, n: usize) -> Option<Vec<String>>;
    /// The symbol of a one-piece family.
    fn bulkhead(&self) -> Option<&'static str>;
    /// The ready-drawn symbol of its whole half of `side` with `n` pins (`socket4`, `dsub9p`, `m12s5`), when there is one.
    fn half_key(&self, side: Side, n: usize) -> Option<String>;
    /// What a half of `side` with `n` pins is called.
    fn description(&self, side: Side, n: usize) -> Sentence;
}

impl FamilyRules for ConnectorFamily {
    fn name(&self) -> &str {
        listed(self).map_or_else(|| self.word(), |f| &f.name)
    }

    fn sizes(&self) -> &'static [usize] {
        listed(self).map_or(&[], |f| &f.pins)
    }

    fn usual_names(&self, n: usize) -> Option<Vec<String>> {
        listed(self)?.usual(n)
    }

    fn bulkhead(&self) -> Option<&'static str> {
        listed(self)?.one_piece.as_deref()
    }

    fn half_key(&self, side: Side, n: usize) -> Option<String> {
        let letter = match side {
            Side::Socket => 's',
            Side::Plug => 'p',
            Side::Both => return None,
        };
        let key = match picture(self) {
            Picture::Plain => format!("{}{n}", side.word()),
            Picture::M12 => format!("m12{letter}{n}"),
            Picture::Dsub => format!("dsub{n}{letter}"),
        };
        crate::symbols::catalogue::by_key(&key).map(|_| key)
    }

    fn description(&self, side: Side, n: usize) -> Sentence {
        let f = listed(self);
        let (own, usual) = match side {
            Side::Socket => (f.and_then(|f| f.socket.as_deref()), SOCKET),
            Side::Plug => (f.and_then(|f| f.plug.as_deref()), PLUG),
            Side::Both => return Sentence::none(),
        };
        let family = f.map_or_else(|| Fill::own(self.word().to_string()), |f| Fill::Word(&f.name));
        own.map_or_else(|| Sentence::new(usual).with("family", family), Sentence::new).with("n", n)
    }
}

/// The ready-drawn symbols the halves of `f` use.
pub(crate) fn picture(f: &ConnectorFamily) -> Picture {
    listed(f).map_or(Picture::Plain, |f| f.picture)
}

/// The family of a connector starter (`None` for a pin, which has none, and for other symbols).
pub fn family_of(s: &Starter) -> Option<ConnectorFamily> {
    let k = s.key;
    if PIN_KEYS.contains(&k) || s.group != crate::symbols::groups::SymbolGroup::Connectors {
        return None;
    }
    use StarterKey as K;
    Some(ConnectorFamily::listed(match k {
        K::Dsub9s | K::Dsub15s | K::Dsub25s | K::Dsub9p | K::Dsub15p | K::Dsub25p => "dsub",
        K::M12s4 | K::M12s5 | K::M12s8 | K::M12p4 | K::M12p5 | K::M12p8 => "m12",
        K::Rj45 => "rj45",
        K::Usba => "usba",
        K::Usbb => "usbb",
        _ => "plain",
    }))
}

/// The family of a half of connector `x` drawn with a whole symbol of family `drawn` (`None`: pin by pin): the connector's own,
/// unless the symbol is another family's.
pub(crate) fn of_half(x: Option<&Connector>, drawn: Option<ConnectorFamily>) -> ConnectorFamily {
    let own = x.map(|x| x.family.clone()).unwrap_or_default();
    match drawn {
        Some(d) if picture(&d) != picture(&own) => d,
        _ => own,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn the_list_reads_and_every_entry_is_sound() {
        let list = read_file().unwrap();
        let words: BTreeSet<&str> = list.iter().map(|f| f.word.as_str()).collect();
        assert_eq!(words.len(), list.len(), "a word twice");
        for f in &list {
            assert_eq!(f.stored().word(), f.word, "a word is lower-case letters, digits and _");
            assert_eq!(read(&f.word).unwrap(), f.stored());
            assert_eq!(read(&f.name).unwrap(), f.stored(), "{}", f.name);
            assert_eq!(f.pins.is_empty(), f.one_piece.is_some(), "{}: one piece, or its usual pin counts", f.word);
            for l in &f.names {
                assert!(f.pins.contains(&l.len()), "{}: names for {} pins", f.word, l.len());
                crate::connectors::check_list(l).unwrap();
            }
        }
    }
}
