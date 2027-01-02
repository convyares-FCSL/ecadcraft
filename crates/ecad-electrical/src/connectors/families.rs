//! The connector families: what each is called, its usual pin counts and pin names, and which symbols draw its halves.
//!
//! # Semantics
//! - The list is that of the libraries in the program (`library/base/connector_families.csv`), read once; a project stores a family's
//!   word, or the name of one of its own ([`ConnectorFamily`]). A word the list has no family for is drawn plain and shows as it is.
//! - A pin count or a pin name of the list is an offer: any other can be typed.

pub use ecad_library::lists::ConnectorFamily as Family;
use ecad_library::lists::Halves;
use ecad_model::objects::devices::{Connector, ConnectorFamily};

use crate::CmdError;
use crate::checks::{Fill, Sentence};
use crate::connectors::pins::{MAX_PINS, PIN_KEYS};
use crate::symbols::{Side, Starter, StarterKey};

/// What a family of one's own is typed after (`custom:Hopper plug`).
pub const CUSTOM: &str = "custom:";
/// A half's description where its family gives none.
const SOCKET: &str = "{family} socket, {n}-pin";
const PLUG: &str = "{family} plug, {n}-pin";

/// Every listed family, in the order the builder shows them.
pub fn families() -> &'static [Family] {
    ecad_iso::connector_families()
}

/// Text without case, spaces or hyphens: how a typed family is compared.
fn bare(text: &str) -> String {
    text.trim().chars().take(64).filter(|c| !matches!(c, '-' | ' ' | '_')).collect::<String>().to_lowercase()
}

/// The listed family `f` as a project stores it.
pub fn stored(f: &Family) -> ConnectorFamily {
    ConnectorFamily::listed(&f.row.key)
}

/// The usual names of `n` pins of `f`, where they are not just numbers.
fn usual(f: &Family, n: usize) -> Option<Vec<String>> {
    if let Some(list) = f.pin_names.iter().find(|l| l.len() == n) {
        return Some(list.clone());
    }
    (f.earth && n > 1 && n <= MAX_PINS).then(|| (1..n).map(|i| i.to_string()).chain(["PE".to_string()]).collect())
}

/// The listed family `f` is; `None` for one of a project's own.
fn listed(f: &ConnectorFamily) -> Option<&'static Family> {
    if matches!(f, ConnectorFamily::Custom(_)) {
        return None;
    }
    families().iter().find(|x| x.row.key == f.word())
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
    let hit = families().iter().find(|f| bare(&f.row.key) == want || bare(&f.name) == want || f.also.iter().any(|a| bare(a) == want));
    hit.map(stored).ok_or_else(|| {
        let words: Vec<&str> = families().iter().map(|f| f.row.key.as_str()).collect();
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
        usual(listed(self)?, n)
    }

    fn bulkhead(&self) -> Option<&'static str> {
        listed(self)?.one_piece.as_ref().map(|l| l.key.as_str())
    }

    fn half_key(&self, side: Side, n: usize) -> Option<String> {
        let letter = match side {
            Side::Socket => 's',
            Side::Plug => 'p',
            Side::Both => return None,
        };
        let key = match picture(self) {
            Halves::Plain => format!("{}{n}", side.word()),
            Halves::M12 => format!("m12{letter}{n}"),
            Halves::Dsub => format!("dsub{n}{letter}"),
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
pub(crate) fn picture(f: &ConnectorFamily) -> Halves {
    listed(f).map_or(Halves::Plain, |f| f.picture)
}

/// The family of a connector starter (`None` for a pin, which has none, and for other symbols).
pub fn family_of(s: &Starter) -> Option<ConnectorFamily> {
    let k = s.key;
    if PIN_KEYS.contains(&k) || s.group != ecad_model::SymbolFamily::Connectors {
        return None;
    }
    use StarterKey as K;
    Some(ConnectorFamily::listed(match k {
        K::Dsub9s | K::Dsub15s | K::Dsub25s | K::Dsub9p | K::Dsub15p | K::Dsub25p => "dsub",
        K::M12s4 | K::M12s5 | K::M12s8 | K::M12p4 | K::M12p5 | K::M12p8 => "m12",
        K::Rj45 | K::Rj45one => "rj45",
        K::Usba | K::Usbaone => "usba",
        K::Usbb | K::Usbbone => "usbb",
        K::Usbc | K::Usbcone => "usbc",
        // A socket outlet stands among them and is no connector of a cable.
        K::Outlet | K::Sloutlet => return None,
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
