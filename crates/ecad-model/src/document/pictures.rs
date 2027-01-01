//! The pictures that are kept of symbols that draw themselves, where they are placed with something else than they start with.
//!
//! # Semantics
//! - A picture is worked out of its symbol and of what is asked of it ([`Asked`]), and of nothing else. Two that ask the same of one symbol have one
//!   picture, found directly by that.
//! - A symbol that is placed as it starts has none here: its picture is its definition's own.
//! - They are derived data, kept with the index: never serialised, compared or merged. Each change of the document works out those of the placed
//!   symbols it touches, and no other; one that nothing places any more is let go.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::document::index::{Index, referrers};
use crate::naming::id::{DefinitionId, ItemId, RepresentationId};
use crate::objects::behaviour::Said;
use crate::objects::smart::{Asked, Draws};
use crate::{Definition, Document, ItemKind, Representation, Subject};

/// One picture that is kept.
#[derive(Debug, Clone, PartialEq)]
pub struct Drawn {
    pub of: DefinitionId,
    pub asked: Asked,
    /// A short name of what is asked, the same for the same while the program runs. Never stored.
    pub code: u64,
    /// The symbol with this picture as its graphics and connection points.
    pub definition: Definition,
}

/// The pictures of a document.
#[derive(Debug, Clone, Default)]
pub(crate) struct Pictures {
    of_item: BTreeMap<ItemId, Arc<Drawn>>,
    /// Each with how many items are drawn so.
    kept: BTreeMap<(DefinitionId, Asked), (Arc<Drawn>, usize)>,
    /// How many were worked out since the document was made or opened.
    worked_out: u64,
}

impl PartialEq for Pictures {
    fn eq(&self, other: &Self) -> bool {
        self.of_item == other.of_item
    }
}

impl Pictures {
    /// Every picture there is, worked out of the stored objects; `index`: all of it but these.
    pub(crate) fn build(doc: &Document, index: &Index) -> Pictures {
        let mut out = Pictures::default();
        for (of, _) in doc.definitions.iter().filter(|(_, d)| d.smart.is_some()) {
            for item in referrers(&index.definition_items, of) {
                let rep = referrers(&index.item_reps, &item).find_map(|r| doc.representations.get(&r));
                out.set(item, rep.and_then(|r| Some((*of, doc.asked_of(*of, r)?))), &doc.definitions);
            }
        }
        out
    }

    pub(crate) fn of_item(&self, item: ItemId) -> Option<&Arc<Drawn>> {
        self.of_item.get(&item)
    }

    fn set(&mut self, item: ItemId, want: Option<(DefinitionId, Asked)>, symbols: &BTreeMap<DefinitionId, Definition>) {
        let is_so = match (self.of_item.get(&item), &want) {
            (None, None) => true,
            (Some(is), Some((of, asked))) => is.of == *of && is.asked == *asked,
            (None, Some(_)) | (Some(_), None) => false,
        };
        if is_so {
            return;
        }
        let new = want.and_then(|key| {
            if let Some((kept, uses)) = self.kept.get_mut(&key) {
                *uses += 1;
                return Some(kept.clone());
            }
            let drawn = Arc::new(Drawn::work_out(symbols.get(&key.0)?, key.0, key.1.clone())?);
            self.worked_out += 1;
            self.kept.insert(key, (drawn.clone(), 1));
            Some(drawn)
        });
        let old = match new {
            Some(d) => self.of_item.insert(item, d),
            None => self.of_item.remove(&item),
        };
        if let Some(old) = old {
            self.let_go(&old);
        }
    }

    fn let_go(&mut self, old: &Drawn) {
        let key = (old.of, old.asked.clone());
        if let Some((_, uses)) = self.kept.get_mut(&key) {
            *uses -= 1;
            if *uses == 0 {
                self.kept.remove(&key);
            }
        }
    }
}

impl Drawn {
    fn work_out(symbol: &Definition, of: DefinitionId, asked: Asked) -> Option<Drawn> {
        Some(Drawn { of, code: code(&asked), definition: as_asked(symbol, &asked)?, asked })
    }
}

fn code(asked: &Asked) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut to = DefaultHasher::new();
    asked.hash(&mut to);
    to.finish()
}

/// `symbol` with the picture of what is asked. What it does is said of the points it has left.
fn as_asked(symbol: &Definition, asked: &Asked) -> Option<Definition> {
    let picture = symbol.smart.as_ref()?.picture(asked.count, &asked.stands, &asked.scale);
    let keys: Vec<_> = picture.points.iter().map(|p| p.key.clone()).collect();
    let behaviour = Box::new(symbol.behaviour.kept_on(&keys));
    Some(Definition { graphics: picture.graphics, connection_points: picture.points, behaviour, ..symbol.clone() })
}

/// What is asked of `symbol` where it is placed with `draws` on a device that says `said`, if that is not what it starts with.
fn asked(symbol: &Definition, draws: &Draws, said: Option<&Said>) -> Option<Asked> {
    let smart = symbol.smart.as_deref()?;
    let said = said.filter(|s| !s.main.closed_in.is_empty() || !s.main.figures.position_names.is_empty());
    if draws.is_empty() && said.is_none() {
        return None;
    }
    let asked = match said {
        Some(said) => smart.asked(&symbol.behaviour.with(said).main, draws),
        None => smart.asked(&symbol.behaviour.main, draws),
    };
    (asked != smart.asked(&symbol.behaviour.main, &Draws::default())).then_some(asked)
}

/// `symbol` as it is drawn where it is placed with `draws` on a device that says `said`: for a change that is not made yet.
pub fn drawn_so<'a>(symbol: &'a Definition, draws: &Draws, said: Option<&Said>) -> Cow<'a, Definition> {
    asked(symbol, draws, said).and_then(|a| as_asked(symbol, &a)).map_or(Cow::Borrowed(symbol), Cow::Owned)
}

impl Document {
    /// What is asked of symbol `of` where `r` places it, if that is not what it starts with.
    fn asked_of(&self, of: DefinitionId, r: &Representation) -> Option<Asked> {
        asked(self.definitions.get(&of)?, &r.draws, self.said_of(r))
    }

    /// What the device of `r` says over its symbol.
    pub fn said_of(&self, r: &Representation) -> Option<&Said> {
        match r.subject {
            Subject::Device(d) => self.devices.get(&d)?.behaviour.as_deref(),
            Subject::Wire(_) | Subject::Cable(_) | Subject::Route(_) | Subject::Aid(_) => None,
        }
    }

    /// Brings the picture of placed symbol `id` up to date: after a change of it, its item, its symbol or its device.
    pub(crate) fn redraw(&mut self, id: RepresentationId) {
        let Some(r) = self.representations.get(&id) else { return };
        for item in r.items.clone() {
            self.redraw_item(item);
        }
    }

    pub(crate) fn redraw_item(&mut self, item: ItemId) {
        let of = match self.items.get(&item).map(|i| &i.kind) {
            Some(ItemKind::Symbol(s)) => Some(s.definition),
            Some(ItemKind::Primitive(_)) | None => None,
        };
        let want = of.and_then(|of| Some((of, self.asked_of(of, self.representation_of_item(item)?.1)?)));
        self.index.pictures.set(item, want, &self.definitions);
    }

    /// Brings every placed copy of symbol `of` up to date.
    pub(crate) fn redraw_symbol(&mut self, of: DefinitionId) {
        for item in referrers(&self.index.definition_items, &of).collect::<Vec<_>>() {
            self.redraw_item(item);
        }
    }

    /// The symbol of item `item` as it is drawn there.
    pub fn drawn_symbol(&self, item: ItemId) -> Option<&Definition> {
        if let Some(d) = self.index.pictures.of_item(item) {
            return Some(&d.definition);
        }
        match &self.items.get(&item)?.kind {
            ItemKind::Symbol(s) => self.definitions.get(&s.definition),
            ItemKind::Primitive(_) => None,
        }
    }

    /// The kept picture of item `item`: none where it is its symbol's own.
    pub fn picture_of(&self, item: ItemId) -> Option<&Arc<Drawn>> {
        self.index.pictures.of_item(item)
    }

    /// A short name of what item `item` shows of symbol `of`: the symbol's own, with what is asked behind it where that is something else. Never stored.
    pub fn picture_key(&self, item: ItemId, of: DefinitionId) -> String {
        self.picture_of(item).map_or_else(|| format!("{:032x}", of.0), |d| format!("{:032x}_{:016x}", d.of.0, d.code))
    }

    /// The symbol a [`Document::picture_key`] names, as it is drawn there.
    pub fn symbol_of_key(&self, key: &str) -> Option<&Definition> {
        let Some((of, code)) = key.split_once('_') else { return self.definitions.get(&DefinitionId::parse(key)?) };
        let (of, code) = (DefinitionId::parse(of)?, u64::from_str_radix(code, 16).ok()?);
        self.kept_pictures().find(|d| d.of == of && d.code == code).map(|d| &d.definition)
    }

    /// Every kept picture.
    pub fn kept_pictures(&self) -> impl Iterator<Item = &Arc<Drawn>> {
        self.index.pictures.kept.values().map(|(d, _)| d)
    }

    /// How many pictures were worked out since the document was made or opened.
    pub fn pictures_worked_out(&self) -> u64 {
        self.index.pictures.worked_out
    }
}
