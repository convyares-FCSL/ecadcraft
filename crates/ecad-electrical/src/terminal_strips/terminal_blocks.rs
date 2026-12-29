//! Multi-level terminals: the terminal type catalogue,
//! the level of a terminal, the shown label, positions of a strip, offers by type, and the
//! geometry of the level starters.
//!
//! # Semantics
//! - A **position** is the strip terminals that share one position label (`ConnectionPoint.label`). Each
//!   **level** of it has **clamps**, numbered 1… in its symbol's order and read from their keys (`.n.c`: level n,
//!   clamp c); a built-in level has two. A terminal drawn with a point on each side of its circle is level 1, its N
//!   and W points clamp 1, its S and E points clamp 2; a key that does not start with `.` is level 1, clamp 1
//!   ([`ecad_model::connectivity::jumper_bars::level_of_key`]). A level drawn with one clamp is a Checks error.
//! - A position's **type** is read from the starter of the symbols that draw it; the first drawn
//!   level (lowest terminal ID) decides when they differ (`position-mixed`).
//! - The **shown label** of level n of position p is the strip's own level label
//!   (`TerminalBlock::levels`), else `p` for a one-level type, else `p` + separator + level name (`1.L`).
//!   Separator and level names are registry entries (`crate::defaults::terminal_blocks`), resolved strip → project →
//!   built-in.
//! - Types, codes, level counts, bridges and geometry are what a part *is*: catalogue code here,
//!   never defaults. A project names a type by its library entry, the identity of its whole-terminal starter
//!   ([`type_ref`]).
//!
//! Nothing here changes a project.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::connectivity::jumper_bars::{level_of_key, natural_key};
use ecad_model::objects::devices::{TerminalTypeRef, TypeCount};
use ecad_model::{ConnectionPointDef, ConnectionPointId, DeviceId, Document, PointKey, Primitive, Pt, RepresentationId, Subject};

use crate::CmdError;
use crate::symbols::StarterKey;

/// The `setprop` key prefix of a fuse position's rating: `rating.<p>`. The rating is the
/// block's typed field ([`ecad_model::objects::devices::BlockFunction::Fuse`]), not a property.
pub(crate) const RATING_PREFIX: &str = ecad_model::objects::devices::RATING_OF_PREFIX;

/// Most characters of a position label (`terminalblocklabel {position}`).
pub const MAX_POSITION_CHARS: usize = 16;
/// Most characters of a level's own label (`terminalblocklabel {text}`).
pub const MAX_LABEL_CHARS: usize = 24;
/// How many clamps each level of a built-in terminal type has: clamp 1 and clamp 2.
pub const CLAMPS: u8 = 2;
/// Most characters of an offer read.
pub(crate) const MAX_OFFER_CHARS: usize = 64;

/// A terminal type.
#[derive(Debug)]
pub struct BlockType {
    /// The whole-terminal starter (`terminal_block_lnpe`); for one-level types the starter itself.
    pub key: StarterKey,
    /// The starter of each level, level 1 first (`terminal_block_lnpe.1`…); empty for a one-level type.
    pub level_starters: &'static [StarterKey],
    /// The offer code as written (`LNPE`); empty for feed-through.
    pub offer: &'static str,
    /// Its name and default BOM description.
    pub name: &'static str,
    /// The words of the plan header (`three-level`).
    pub word: &'static str,
    /// Built-in level names of one deck, top first: on a type of one deck the level names, on a type of more the
    /// role of each level in its deck (`S`, `+`, `-`).
    pub levels: &'static [&'static str],
    /// How many decks repeat those levels, top deck first. With more than one, a level is named by its deck number
    /// and its role (`1S`, `2-`): typed here, never read back from the name.
    pub decks: u32,
    /// Levels joined inside the block, by level number (all their clamps are one net).
    pub bridges: &'static [&'static [u8]],
    /// Levels whose clamps are not joined: the block breaks the net between clamp 1 and clamp 2 (disconnect, fuse).
    pub breaks: bool,
    /// The level that carries the PE mark.
    pub pe_level: Option<u32>,
}

impl PartialEq for BlockType {
    fn eq(&self, other: &Self) -> bool {
        self.key == other.key
    }
}

impl BlockType {
    /// How many levels.
    pub fn count(&self) -> u32 {
        u32::try_from(self.levels.len()).unwrap_or(1).saturating_mul(self.decks.max(1))
    }

    /// Whether it has more than one level.
    pub fn multi(&self) -> bool {
        self.count() > 1
    }

    /// Every level's name, level 1 first, from the names of one deck (`roles`): the names themselves on a type of
    /// one deck, else deck number and role, deck by deck (`1S`, `1+`, `1-`, `2S` …).
    pub fn level_names_from(&self, roles: &[String]) -> Vec<String> {
        if self.decks <= 1 {
            return roles.to_vec();
        }
        (1..=self.decks).flat_map(|deck| roles.iter().map(move |r| format!("{deck}{r}"))).collect()
    }

    /// Every level's built-in name, level 1 first.
    pub fn builtin_level_names(&self) -> Vec<String> {
        self.level_names_from(&self.levels.iter().map(|x| x.to_string()).collect::<Vec<_>>())
    }

    /// The definition keys of level `n`: its two clamps (`.n.1`, `.n.2`).
    pub(crate) fn level_keys(&self, n: u32) -> Vec<PointKey> {
        let level = u8::try_from(n).unwrap_or(u8::MAX);
        (1..=CLAMPS).map(|clamp| PointKey::Level { level, clamp }).collect()
    }

    /// The bridges inside a block of this type, by key: each group is one net. A level that does not break joins its
    /// own clamps; a bridged group of levels joins all their clamps.
    pub fn bridge_keys(&self) -> Vec<Vec<PointKey>> {
        let mut out: Vec<Vec<PointKey>> = self.bridges.iter().map(|g| g.iter().flat_map(|n| self.level_keys(u32::from(*n))).collect()).collect();
        if !self.breaks {
            let bridged = |n: u32| self.bridges.iter().any(|g| g.iter().any(|l| u32::from(*l) == n));
            out.extend((1..=self.count()).filter(|n| !bridged(*n)).map(|n| self.level_keys(n)));
        }
        out
    }

    /// The word its registry and strip keys use: its whole-terminal starter's word
    /// (`terminal_block_lnpe`), as in `terminal_block.<word>.levels`, `manufacturer_part_no.<word>` and
    /// `strip_<word>_maker`.
    pub fn key_word(&self) -> &'static str {
        ecad_model::Word::word(self.key)
    }

    /// Its word in replies and reports: `feed-through`, else its offer code in lower case (`x2b`,
    /// `lnpe`, `pe`).
    pub fn type_word(&self) -> String {
        if self.offer.is_empty() { "feed-through".to_string() } else { self.offer.to_lowercase() }
    }

    /// [`Self::type_word`] as a report's cell.
    pub(crate) fn type_cell(&self) -> crate::reports::Cell {
        let words = if self.offer.is_empty() { "feed-through" } else { self.offer };
        crate::reports::Cell { text: self.type_word(), ..crate::reports::Cell::word(words) }
    }

    /// The starter of level `n` (`terminal_block_lnpe.2`), or of the whole terminal (`None`).
    pub fn starter_key(&self, n: Option<u32>) -> StarterKey {
        n.filter(|_| self.multi()).and_then(|n| self.level_starters.get(usize::try_from(n).ok()?.checked_sub(1)?)).copied().unwrap_or(self.key)
    }

    /// Whether a wire passes straight through it: one level, its two clamps joined (feed-through and PE). Its symbol is
    /// a join, a circle with a connection point on each side, where every other type's has numbered clamps.
    pub fn passes_through(&self) -> bool {
        !self.multi() && !self.breaks
    }
}

const NONE: &[&[u8]] = &[];

/// The catalogue, in offer order. Adding a type is a row here, its starters and one more in [`TYPE_COUNT`]
/// (the array length makes a missed count a build error).
pub static TYPES: [BlockType; TYPE_COUNT] = [
    BlockType {
        key: StarterKey::TerminalBlock,
        level_starters: &[],
        offer: "",
        name: "Feed-through terminal",
        word: "feed-through",
        levels: &["1"],
        decks: 1,
        bridges: NONE,
        breaks: false,
        pe_level: None,
    },
    BlockType {
        key: StarterKey::TerminalBlockPe,
        level_starters: &[],
        offer: "PE",
        name: "PE terminal",
        word: "PE",
        levels: &["1"],
        decks: 1,
        bridges: NONE,
        breaks: false,
        pe_level: Some(1),
    },
    BlockType {
        key: StarterKey::TerminalBlock2,
        level_starters: &[StarterKey::TerminalBlock2L1, StarterKey::TerminalBlock2L2],
        offer: "x2",
        name: "Two-level terminal",
        word: "two-level",
        levels: &["1", "2"],
        decks: 1,
        bridges: NONE,
        breaks: false,
        pe_level: None,
    },
    BlockType {
        key: StarterKey::TerminalBlock2Bridged,
        level_starters: &[StarterKey::TerminalBlock2BridgedL1, StarterKey::TerminalBlock2BridgedL2],
        offer: "x2B",
        name: "Two-level terminal, bridged",
        word: "two-level bridged",
        levels: &["1", "2"],
        decks: 1,
        bridges: &[&[1, 2]],
        breaks: false,
        pe_level: None,
    },
    BlockType {
        key: StarterKey::TerminalBlock3,
        level_starters: &[StarterKey::TerminalBlock3L1, StarterKey::TerminalBlock3L2, StarterKey::TerminalBlock3L3],
        offer: "x3",
        name: "Three-level terminal",
        word: "three-level",
        levels: &["1", "2", "3"],
        decks: 1,
        bridges: NONE,
        breaks: false,
        pe_level: None,
    },
    // All three levels joined inside the block (a distribution terminal): one net, no jumper bar pieces.
    BlockType {
        key: StarterKey::TerminalBlock3Bridged,
        level_starters: &[StarterKey::TerminalBlock3BridgedL1, StarterKey::TerminalBlock3BridgedL2, StarterKey::TerminalBlock3BridgedL3],
        offer: "x3B",
        name: "Three-level terminal, bridged",
        word: "three-level bridged",
        levels: &["1", "2", "3"],
        decks: 1,
        bridges: &[&[1, 2, 3]],
        breaks: false,
        pe_level: None,
    },
    BlockType {
        key: StarterKey::TerminalBlockLnpe,
        level_starters: &[StarterKey::TerminalBlockLnpeL1, StarterKey::TerminalBlockLnpeL2, StarterKey::TerminalBlockLnpeL3],
        offer: "LNPE",
        name: "L/N/PE terminal",
        word: "L/N/PE",
        levels: &["L", "N", "PE"],
        decks: 1,
        bridges: NONE,
        breaks: false,
        pe_level: Some(3),
    },
    BlockType {
        key: StarterKey::TerminalBlockSensor,
        level_starters: &[StarterKey::TerminalBlockSensorL1, StarterKey::TerminalBlockSensorL2, StarterKey::TerminalBlockSensorL3],
        offer: "SEN",
        name: "Sensor terminal",
        word: "sensor",
        levels: &["S", "+", "-"],
        decks: 1,
        bridges: NONE,
        breaks: false,
        pe_level: None,
    },
    BlockType {
        key: StarterKey::TerminalBlockSensor2,
        level_starters: &[
            StarterKey::TerminalBlockSensor2L1,
            StarterKey::TerminalBlockSensor2L2,
            StarterKey::TerminalBlockSensor2L3,
            StarterKey::TerminalBlockSensor2L4,
            StarterKey::TerminalBlockSensor2L5,
            StarterKey::TerminalBlockSensor2L6,
        ],
        offer: "SEN2",
        name: "Sensor terminal, two decks",
        word: "two-deck sensor",
        levels: &["S", "+", "-"],
        decks: 2,
        bridges: NONE,
        breaks: false,
        pe_level: None,
    },
    BlockType {
        key: StarterKey::TerminalBlockDisconnect,
        level_starters: &[],
        offer: "DIS",
        name: "Disconnect terminal",
        word: "disconnect",
        levels: &["1"],
        decks: 1,
        bridges: NONE,
        breaks: true,
        pe_level: None,
    },
    BlockType {
        key: StarterKey::TerminalBlockFuse,
        level_starters: &[],
        offer: "FUSE",
        name: "Fuse terminal",
        word: "fuse",
        levels: &["1"],
        decks: 1,
        bridges: NONE,
        breaks: true,
        pe_level: None,
    },
];

/// How many types.
pub(crate) const TYPE_COUNT: usize = 11;

/// The feed-through type.
pub fn feedthrough() -> &'static BlockType {
    &TYPES[0]
}

/// The types `doc` offers a new terminal, in offer order: the catalogue's, which every project has.
pub fn offered(_doc: &Document) -> impl Iterator<Item = &'static BlockType> {
    TYPES.iter()
}

/// The symbol of type `t` as `doc` draws it: level `n`, or the whole terminal.
pub fn symbol<'a>(doc: &'a Document, t: &BlockType, n: Option<u32>) -> Option<&'a ecad_model::Definition> {
    let starter = crate::symbols::catalogue::starter(t.starter_key(n));
    match crate::symbols::catalogue::embedded(doc, starter) {
        Some(d) => doc.definitions().get(&d),
        None => starter.definition().ok(),
    }
}

/// The type whose whole-terminal starter is `key`.
pub fn by_key(key: StarterKey) -> Option<&'static BlockType> {
    TYPES.iter().find(|t| t.key == key)
}

/// The type whose key word ([`BlockType::key_word`]) is `word`, exactly.
pub fn by_key_word(word: &str) -> Option<&'static BlockType> {
    TYPES.iter().find(|t| t.key_word() == word)
}

/// A type's library entry: the identity of its whole-terminal starter (what a project stores for it).
pub fn type_ref(t: &BlockType) -> TerminalTypeRef {
    TerminalTypeRef(crate::symbols::catalogue::starter(t.key).symbol())
}

/// The type a library entry names, when the catalogue has it.
pub fn by_type_ref(r: TerminalTypeRef) -> Option<&'static BlockType> {
    TYPES.iter().find(|t| type_ref(t) == r)
}

/// The type whose offer code is `code` (case-insensitive; empty: feed-through).
pub(crate) fn by_offer(code: &str) -> Option<&'static BlockType> {
    TYPES.iter().find(|t| t.offer.eq_ignore_ascii_case(code))
}

/// The words a prompt and the help list for the types, one per entry of [`TYPES`], in its order.
pub const TYPE_WORDS: &[&str] = &["Feedthrough", "PE", "x2", "x2B", "x3", "x3B", "LNPE", "SEN", "SEN2", "DIS", "FUSE"];

/// A type as a call names it ([`by_word`]).
impl crate::commands::input::Words for &'static BlockType {
    const WORDS: &'static [&'static str] = TYPE_WORDS;

    fn read(text: &str) -> Option<Self> {
        by_word(text)
    }
}

/// The type a Place Terminals prompt or JSON names: its offer code, its key word, or `Feedthrough`.
pub fn by_word(word: &str) -> Option<&'static BlockType> {
    let w = word.trim();
    if ["feedthrough", "feed-through", "ft", ""].iter().any(|x| x.eq_ignore_ascii_case(w)) {
        return Some(feedthrough());
    }
    TYPES.iter().find(|t| t.offer.eq_ignore_ascii_case(w) || t.key_word().eq_ignore_ascii_case(w))
}

/// The index of `t` in [`TYPES`].
pub fn index_of(t: &BlockType) -> usize {
    TYPES.iter().position(|x| std::ptr::eq(x, t)).unwrap_or(0)
}

/// A new terminal block's device, made from `starter` with definition `def` (no tag yet): its
/// kind is seeded from the symbol it is made from, and stored from then on.
pub fn new_block_device(starter: &crate::symbols::Starter, def: ecad_model::DefinitionId) -> ecad_model::Device {
    ecad_model::Device { definition: Some(def), device_type: starter.device_type(), ..ecad_model::Device::default() }
}

/// The type and level a starter draws: `terminal_block_lnpe.2` → (L/N/PE, level 2);
/// `terminal_block_lnpe` → (L/N/PE, `None`: the whole terminal); `connection_point`,
/// `terminal_block_pe`, `terminal_block_disconnect`, `terminal_block_fuse` → level 1.
pub fn of_starter(key: StarterKey) -> Option<(&'static BlockType, Option<u32>)> {
    TYPES.iter().find_map(|t| {
        if t.key == key {
            return Some((t, if t.multi() { None } else { Some(1) }));
        }
        let i = t.level_starters.iter().position(|k| *k == key)?;
        Some((t, Some(u32::try_from(i).ok()? + 1)))
    })
}

/// Whether `key` is a level starter (a level, a whole terminal block, disconnect, fuse).
pub fn is_level_starter(key: crate::symbols::StarterKey) -> bool {
    of_starter(key).is_some_and(|(t, _)| !t.passes_through())
}

// ---------------------------------------------------------------- terminals and positions

/// The type a terminal is drawn as: the starter of the first symbol that shows it, else (an old
/// strip's first symbol, matched by key) the strip's own definition.
pub(crate) fn type_of_connection_point(doc: &Document, t: ConnectionPointId) -> &'static BlockType {
    let from_reps = doc.representations_showing(t).find_map(|(_, r)| crate::devices::tags::rep_starter(doc, r));
    let starter = from_reps.or_else(|| {
        let c = doc.connection_points().get(&t)?.device()?;
        let d = doc.devices().get(&c)?.definition?;
        crate::symbols::catalogue::of_definition(doc.definitions().get(&d)?)
    });
    starter.and_then(|s| of_starter(s.key)).map_or_else(feedthrough, |(t, _)| t)
}

/// A terminal's level and clamp (`.1.2` → (1, 2)); a hostile key is level 1, clamp 1.
pub fn level_of(doc: &Document, t: ConnectionPointId) -> (u32, u8) {
    level_of_key(doc.connection_points().get(&t).and_then(|x| x.key.as_ref())).unwrap_or((1, 1))
}

/// The registry value of `terminal_block.level.separator` for strip `c`: strip → project → built-in;
/// the word `none` is no separator.
pub fn separator(doc: &Document, c: DeviceId) -> String {
    let v = ecad_model::registry::resolve(doc, &crate::defaults::terminal_blocks::SEPARATOR, ecad_model::registry::Scope::component(c)).text();
    if v.eq_ignore_ascii_case(crate::defaults::terminal_blocks::NO_SEPARATOR) { String::new() } else { v }
}

/// The level names of type `t` on strip `c` (registry `terminal_block.<code>.levels`, else built-in).
pub fn level_names(doc: &Document, c: DeviceId, t: &BlockType) -> Vec<String> {
    if let Some(e) = crate::defaults::terminal_blocks::levels_entry(t.key_word()) {
        let v = ecad_model::registry::resolve(doc, e, ecad_model::registry::Scope::component(c)).text();
        let names: Vec<String> = v.split(',').map(|x| x.trim().to_string()).collect();
        if names.len() == t.levels.len() {
            return t.level_names_from(&names);
        }
    }
    t.builtin_level_names()
}

/// The name of level `n` of `t` on strip `c` (`N`).
pub fn level_name(doc: &Document, c: DeviceId, t: &BlockType, n: u32) -> String {
    let i = usize::try_from(n.saturating_sub(1)).unwrap_or(0);
    level_names(doc, c, t).get(i).cloned().unwrap_or_else(|| n.to_string())
}

/// The key of a position's rating.
pub(crate) fn rating_key(position: &str) -> String {
    format!("{RATING_PREFIX}{position}")
}

/// The derived label of level `n` of position `p` of type `t` on strip `c` (no override).
pub fn derived_label(doc: &Document, c: DeviceId, t: &BlockType, p: &str, n: u32) -> String {
    if !t.multi() {
        return p.to_string();
    }
    format!("{p}{}{}", separator(doc, c), level_name(doc, c, t, n))
}

/// The shown label of a strip terminal; `None` for a terminal with no label.
pub fn shown_label(doc: &Document, t: ConnectionPointId) -> Option<String> {
    let term = doc.connection_points().get(&t)?;
    let p = term.label.as_ref()?.to_string();
    let (n, _) = level_of(doc, t);
    let c = term.device()?;
    let strip = crate::terminal_strips::strip_of(doc, c);
    if let Some(v) = strip.and_then(|s| s.level_label(&p, n)) {
        return Some(v.to_string());
    }
    if !term.key.as_ref().is_some_and(|k| k.as_def().is_none()) {
        return Some(p);
    }
    // Only a strip's `.`-keys are levels; a connector pin (`.s`, `.p`) is named
    // by its half (`-X10.S:3`).
    if strip.is_none() {
        return Some(crate::connectors::pin_name(doc, t).unwrap_or(p));
    }
    Some(derived_label(doc, c, type_of_connection_point(doc, t), &p, n))
}

/// What strip `c`'s list of items drops with the terminals `dropped`, as notes: a level's own label when that level of its
/// position has no terminal left, and a position's fuse rating when it has none. The list itself follows the drawing
/// ([`super::items::follow`]).
pub(crate) fn dropped_notes(doc: &Document, c: DeviceId, dropped: &[ConnectionPointId]) -> Vec<String> {
    let mut notes = Vec::new();
    let Some(s) = crate::terminal_strips::strip_of(doc, c) else { return notes };
    let tag = crate::devices::tags::tag_words(doc, c);
    let left: BTreeSet<(String, u32)> = doc
        .connection_points_of(c)
        .filter(|(t, _)| !dropped.contains(t))
        .filter_map(|(t, x)| Some((x.label.as_ref()?.to_string(), level_of(doc, t).0)))
        .collect();
    let gone: BTreeSet<(String, u32)> = dropped
        .iter()
        .filter_map(|t| Some((doc.connection_points().get(t)?.label.as_ref()?.to_string(), level_of(doc, *t).0)))
        .filter(|at| !left.contains(at))
        .collect();
    for (_, b) in s.blocks() {
        let at = b.label.to_string();
        for (n, v) in b.levels.iter().filter(|(n, _)| gone.contains(&(at.clone(), u32::from(**n)))) {
            notes.push(format!("{tag}: the label {v} of {at} level {n} removed with its terminal; U brings it back."));
        }
        if let Some(f) = b.fuse()
            && gone.iter().any(|(l, _)| *l == at)
            && !left.iter().any(|(l, _)| *l == at)
        {
            notes.push(format!("{tag}: {} ({f}) removed with its terminal; U brings it back.", rating_key(&at)));
        }
    }
    notes
}

/// One position of a strip.
#[derive(Debug, Clone, PartialEq)]
pub struct Position {
    pub label: String,
    pub ty: &'static BlockType,
    /// Drawn levels: level → its terminals (one, or in and out; more when drawn twice).
    pub levels: BTreeMap<u32, Vec<ConnectionPointId>>,
    /// Another type's symbols draw some of its levels (`position-mixed`).
    pub mixed: Vec<ConnectionPointId>,
}

impl Position {
    /// Whether level `n` is drawn.
    pub fn has(&self, n: u32) -> bool {
        self.levels.contains_key(&n)
    }

    /// Every terminal of the position.
    pub fn connection_points(&self) -> impl Iterator<Item = ConnectionPointId> + '_ {
        self.levels.values().flatten().copied()
    }
}

/// The positions of strip `c` a symbol draws, in rail order.
pub fn positions(doc: &Document, c: DeviceId) -> Vec<Position> {
    let mut by_label: BTreeMap<String, Vec<ConnectionPointId>> = BTreeMap::new();
    for (t, x) in doc.connection_points_of(c) {
        if let Some(l) = &x.label {
            by_label.entry(l.to_string()).or_default().push(t);
        }
    }
    let mut out: Vec<Position> = by_label
        .into_iter()
        .map(|(label, ts)| {
            let first = ts.iter().min().copied();
            let ty = first.map_or_else(feedthrough, |t| type_of_connection_point(doc, t));
            let mut levels: BTreeMap<u32, Vec<ConnectionPointId>> = BTreeMap::new();
            let mut mixed = Vec::new();
            for t in ts {
                levels.entry(level_of(doc, t).0).or_default().push(t);
                if !std::ptr::eq(type_of_connection_point(doc, t), ty) {
                    mixed.push(t);
                }
            }
            Position { label, ty, levels, mixed }
        })
        .collect();
    let rail = super::items::rail(doc, c);
    out.sort_by_cached_key(|p| rail.key(&p.label));
    out
}

/// The labels of strip `c`'s fuse positions (the positions a `rating.<p>` names).
pub(crate) fn fuse_positions(doc: &Document, c: DeviceId) -> BTreeSet<String> {
    positions(doc, c).into_iter().filter(|p| p.ty.key == StarterKey::TerminalBlockFuse).map(|p| p.label).collect()
}

/// The position groups the numbering planner numbers: terminals with one
/// label, split where a level is drawn twice (the second drawing is a group of its own).
pub(crate) fn position_groups(doc: &Document, c: DeviceId) -> Vec<Vec<ConnectionPointId>> {
    let mut out = Vec::new();
    for p in positions(doc, c) {
        let mut main: Vec<ConnectionPointId> = Vec::new();
        for ts in p.levels.values() {
            let mut drawn = drawings(doc, ts).into_iter();
            main.extend(drawn.next().unwrap_or_default());
            out.extend(drawn);
        }
        out.push(main);
    }
    out
}

/// A level's terminals by drawing: one group per symbol that shows them (its clamps), in the order of their lowest
/// ID. Terminals no symbol shows are grouped in twos, in ID order.
pub(crate) fn drawings(doc: &Document, ts: &[ConnectionPointId]) -> Vec<Vec<ConnectionPointId>> {
    let mut by_symbol: BTreeMap<RepresentationId, Vec<ConnectionPointId>> = BTreeMap::new();
    let mut unshown: Vec<ConnectionPointId> = Vec::new();
    for t in ts {
        match doc.representations_showing(*t).next() {
            Some((rid, _)) => by_symbol.entry(rid).or_default().push(*t),
            None => unshown.push(*t),
        }
    }
    unshown.sort();
    let mut groups: Vec<Vec<ConnectionPointId>> = by_symbol.into_values().collect();
    groups.extend(unshown.chunks(usize::from(CLAMPS)).map(<[ConnectionPointId]>::to_vec));
    groups.sort_by_key(|g| g.iter().min().copied());
    groups
}

/// The spare positions of strip `c`, in rail order.
pub(crate) fn spares(doc: &Document, c: DeviceId) -> Vec<(String, &'static BlockType)> {
    use crate::terminal_strips::strip_model::{listed, spare_positions};
    let Some((s, offer)) = crate::terminal_strips::strip_of(doc, c).and_then(|s| Some((s, crate::terminal_strips::Offer::of_entries(&s.offer)?)))
    else {
        return Vec::new();
    };
    let drawn = positions(doc, c);
    let at: Vec<(&str, &'static BlockType)> = drawn.iter().map(|p| (p.label.as_str(), p.ty)).collect();
    let mut out = spare_positions(&offer, &at, &listed(s));
    let rail = crate::terminal_strips::items::rail(doc, c);
    out.sort_by_cached_key(|(l, _)| rail.key(l));
    out
}

/// The highest whole-number position label of strip `c`.
pub fn highest_number(doc: &Document, c: DeviceId) -> u64 {
    doc.connection_points_of(c).filter_map(|(_, t)| t.label.as_deref()?.parse::<u64>().ok()).filter(|n| *n < 1_000_000).max().unwrap_or(0)
}

/// A terminal's number as typed.
///
/// # Errors
/// Empty, too long, or with a space in it.
pub fn position_typed(text: &str) -> Result<String, CmdError> {
    let t = text.trim();
    if t.is_empty() || t.chars().count() > MAX_POSITION_CHARS || t.chars().any(char::is_whitespace) {
        return Err(CmdError::refused(format!(
            "A position label is 1 to {MAX_POSITION_CHARS} characters, without spaces. Enter for the next free one."
        )));
    }
    Ok(t.to_string())
}

/// Positions chosen for levels within one transaction.
#[derive(Debug, Default, Clone)]
pub struct Chooser {
    /// The strip (`None`: a new one) and its positions before the transaction.
    strip: Option<DeviceId>,
    drawn: Vec<Position>,
    /// (position, level) taken by this transaction.
    taken: BTreeSet<(String, u32)>,
    /// Positions this transaction made, with their type.
    made: BTreeMap<String, &'static BlockType>,
    next: u64,
    /// The strip's spares, in rail order.
    spare: Vec<(String, &'static BlockType)>,
}

impl Chooser {
    /// Start for strip `c` (`None`: a new strip).
    pub fn new(doc: &Document, c: Option<DeviceId>) -> Chooser {
        Chooser {
            strip: c,
            drawn: c.map(|c| positions(doc, c)).unwrap_or_default(),
            next: c.map_or(0, |c| highest_number(doc, c)) + 1,
            spare: c.map(|c| spares(doc, c)).unwrap_or_default(),
            ..Chooser::default()
        }
    }

    /// The spare of type `t` a new terminal takes; none when the strip has none left.
    fn spare_of(&self, t: &BlockType) -> Option<String> {
        let mut free = self.spare.iter().filter(|(l, ty)| std::ptr::eq(*ty, t) && !self.made.contains_key(l)).map(|(l, _)| l);
        let first = free.clone().next()?;
        let after = |l: &&String| l.parse::<u64>().is_ok_and(|n| n >= self.next);
        Some(free.find(after).unwrap_or(first).clone())
    }

    /// The position for a level `n` of type `t` (`None`: a whole terminal, always new): the named
    /// position (a number makes the next new ones count on from it), else the lowest of that type with level `n` free,
    /// else a new one: the number after the last one drawn, unless the strip has spares of the type and that is none of
    /// them; then the first of those after it on the rail, or the first.
    ///
    /// # Errors
    /// A named position of another type, or whose level is drawn, in words with the way out.
    pub fn choose(&mut self, doc: &Document, t: &'static BlockType, n: Option<u32>, named: Option<&str>) -> Result<String, CmdError> {
        let (c, ps) = (self.strip, self.drawn.clone());
        let tag = c.map(|c| crate::devices::tags::tag_words(doc, c)).unwrap_or_default();
        let new = |me: &mut Chooser| {
            if let Some(label) = me.spare_of(t) {
                me.next = label.parse::<u64>().map_or(me.next, |n| n.saturating_add(1));
                me.made.insert(label.clone(), t);
                return label;
            }
            let mut label = me.next.to_string();
            while ps.iter().any(|p| p.label == label) || me.made.contains_key(&label) {
                me.next += 1;
                label = me.next.to_string();
            }
            me.next += 1;
            me.made.insert(label.clone(), t);
            label
        };
        let Some(n) = n else {
            if let Some(name) = named {
                let name = name.trim();
                if ps.iter().any(|p| p.label == name) || self.made.contains_key(name) {
                    return Err(CmdError::refused(format!(
                        "{tag}:{name} is already drawn. A whole terminal makes a new position; press Enter for the next one."
                    )));
                }
                self.made.insert(name.to_string(), t);
                return Ok(name.to_string());
            }
            return Ok(new(self));
        };
        let free = |me: &Chooser, label: &str, ty: &BlockType, has: bool| std::ptr::eq(ty, t) && !has && !me.taken.contains(&(label.to_string(), n));
        let label = match named.map(str::trim).filter(|x| !x.is_empty()) {
            Some(name) => {
                if let Some(p) = ps.iter().find(|p| p.label == name) {
                    if !std::ptr::eq(p.ty, t) {
                        return Err(CmdError::refused(format!(
                            "{tag}:{name} is a {} and this is a {}. Pick another position, or Enter for the next free one.",
                            p.ty.name.to_lowercase(),
                            t.name.to_lowercase()
                        )));
                    }
                    if p.has(n) || self.taken.contains(&(name.to_string(), n)) {
                        let lvl = c.map_or_else(|| n.to_string(), |c| level_name(doc, c, t, n));
                        let already = if t.multi() { format!(" and its level {lvl} is") } else { ", already".to_string() };
                        let where_ = p
                            .levels
                            .get(&n)
                            .and_then(|v| v.first())
                            .and_then(|x| doc.representations_showing(*x).next())
                            .map_or_else(String::new, |(_, r)| format!(" on {}", crate::references::cables::page_words(doc, r.page)));
                        return Err(CmdError::refused(format!(
                            "{tag}:{name} is a {}{already} drawn{where_}. Pick another position, or Enter for the next free one.",
                            t.name.to_lowercase()
                        )));
                    }
                    name.to_string()
                } else if let Some(ty) = self.made.get(name) {
                    if !std::ptr::eq(*ty, t) || self.taken.contains(&(name.to_string(), n)) {
                        return Err(CmdError::refused(format!(
                            "{tag}:{name} is taken in this placement. Pick another position, or Enter for the next free one."
                        )));
                    }
                    name.to_string()
                } else {
                    if name.chars().count() > MAX_POSITION_CHARS || name.chars().any(|ch| ch.is_whitespace() || ch.is_control()) {
                        return Err(CmdError::refused(format!("A position label is 1 to {MAX_POSITION_CHARS} characters, without spaces.")));
                    }
                    self.made.insert(name.to_string(), t);
                    if let Ok(x) = name.parse::<u64>() {
                        self.next = x.saturating_add(1);
                    }
                    name.to_string()
                }
            }
            None => {
                let existing = ps.iter().find(|p| free(self, &p.label, p.ty, p.has(n))).map(|p| p.label.clone());
                let made = self.made.iter().filter(|(l, ty)| free(self, l, ty, false)).map(|(l, _)| l.clone()).min_by_key(|l| natural_key(l));
                match (existing, made) {
                    (Some(a), Some(b)) => {
                        if natural_key(&a) <= natural_key(&b) {
                            a
                        } else {
                            b
                        }
                    }
                    (Some(a), None) => a,
                    (None, Some(b)) => b,
                    (None, None) => new(self),
                }
            }
        };
        self.taken.insert((label.clone(), n));
        Ok(label)
    }
}

// ---------------------------------------------------------------- offers

/// Counts per type, in [`TYPES`] order.
pub type Counts = [u32; TYPE_COUNT];

fn offer_refusal(text: &str) -> CmdError {
    let shown: String = text.chars().take(24).collect();
    let more = if text.chars().count() > 24 { "\u{2026}" } else { "" };
    CmdError::refused(format!(
        "\"{shown}{more}\" is not a terminal count. Write 12, 12+2PE or 12+4x3 (types: PE, x2, x2B, x3, x3B, LNPE, SEN, DIS, FUSE)."
    ))
}

/// Read an offer: `+`-separated `<count><code>` items, codes case-insensitive, no code =
/// feed-through, spaces ignored.
///
/// # Errors
/// Unreadable text, an unknown code, no positions, more than [`crate::terminal_strips::MAX_POSITIONS`].
pub fn parse_counts(text: &str) -> Result<Counts, CmdError> {
    if text.chars().count() > MAX_OFFER_CHARS {
        return Err(offer_refusal(text));
    }
    let t: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let mut counts: Counts = [0; TYPE_COUNT];
    for item in t.split('+') {
        let digits: String = item.chars().take_while(char::is_ascii_digit).collect();
        if digits.is_empty() || digits.len() > 4 {
            return Err(offer_refusal(text));
        }
        let n: u32 = digits.parse().map_err(|_| offer_refusal(text))?;
        let code = item.get(digits.len()..).unwrap_or("");
        let ty = by_offer(code).ok_or_else(|| offer_refusal(text))?;
        let i = index_of(ty);
        if let Some(c) = counts.get_mut(i) {
            *c = c.saturating_add(n);
        }
    }
    let total: u32 = counts.iter().fold(0u32, |a, b| a.saturating_add(*b));
    if total == 0 {
        return Err(CmdError::refused("A strip offers at least 1 position. Write 12, 12+2PE or 12+4x3; empty clears it."));
    }
    if total > crate::terminal_strips::MAX_POSITIONS {
        return Err(CmdError::refused(format!(
            "A strip offers at most {} positions, of every type together.",
            crate::terminal_strips::MAX_POSITIONS
        )));
    }
    Ok(counts)
}

/// Counts as stored: one entry per type with positions, by its library entry, in catalogue order.
pub fn count_entries(c: &Counts) -> Vec<TypeCount> {
    TYPES.iter().zip(c.iter()).filter(|(_, n)| **n > 0).map(|(t, n)| TypeCount { terminal_type: type_ref(t), count: *n }).collect()
}

/// Stored counts read: the catalogue's types counted; an entry for a type the catalogue does not have counts
/// nothing.
pub fn counts_of(entries: &[TypeCount]) -> Counts {
    let mut counts: Counts = [0; TYPE_COUNT];
    for e in entries {
        if let Some(c) = by_type_ref(e.terminal_type).and_then(|t| counts.get_mut(index_of(t))) {
            *c = c.saturating_add(e.count);
        }
    }
    counts
}

/// Counts as written: `12+2PE+4x3`, in catalogue order; feed-through first and without a code.
pub fn counts_text(c: &Counts) -> String {
    let mut parts = Vec::new();
    for (t, n) in TYPES.iter().zip(c.iter()) {
        if *n > 0 || (t.offer.is_empty() && c.iter().skip(1).all(|x| *x == 0)) {
            parts.push(format!("{n}{}", t.offer));
        }
    }
    parts.join("+")
}

// ---------------------------------------------------------------- jumper bars

/// The text of a jumper bar item for position `p`, level `n` as every ECAD writer writes it: `p` for
/// level 1 of an undotted position, else `p.n` (a dotted position is always written with its
/// level), with `/c` after it for a clamp other than clamp 1 (`3.1/2`).
pub fn jumper_bar_end(p: &str, n: u32, point: Option<u8>) -> String {
    match point {
        Some(c) if c != 1 => format!("{p}.{n}/{c}"),
        _ if n == 1 && !p.contains('.') => p.to_string(),
        _ => format!("{p}.{n}"),
    }
}

/// Canonical jumper bar text on level `n` and point `point` for `labels` (plan order) out of `order`:
/// runs become ranges, each end written with [`jumper_bar_end`] (the point is kept).
pub fn jumper_bar_text(labels: &[&String], order: &[String], n: u32, point: Option<u8>) -> String {
    let base = ecad_model::connectivity::jumper_bars::canonical(labels, order);
    if n == 1 && point.unwrap_or(1) == 1 && !labels.iter().any(|l| l.contains('.')) {
        return base;
    }
    // Rebuild from the runs: canonical() never puts a level in, and its items are positions.
    let idx = |l: &String| order.iter().position(|o| o == l);
    let mut out: Vec<String> = Vec::new();
    let mut run: Vec<(usize, &String)> = Vec::new();
    let flush = |run: &mut Vec<(usize, &String)>, out: &mut Vec<String>| {
        match (run.first(), run.last()) {
            (Some((_, a)), Some((_, b))) if run.len() >= 2 => out.push(format!("{}-{}", jumper_bar_end(a, n, point), jumper_bar_end(b, n, point))),
            (Some((_, a)), _) => out.push(jumper_bar_end(a, n, point)),
            _ => {}
        }
        run.clear();
    };
    for l in labels {
        match idx(l) {
            Some(i) => {
                if run.last().is_some_and(|(j, _)| j + 1 != i) {
                    flush(&mut run, &mut out);
                }
                run.push((i, l));
            }
            None => {
                flush(&mut run, &mut out);
                out.push(jumper_bar_end(l, n, point));
            }
        }
    }
    flush(&mut run, &mut out);
    out.join(", ")
}

/// A typed jumper bar value with level names (`1.N-3.N`) written with level numbers (`1.2-3.2`), by
/// the names of each position's type on strip `c` (names are accepted when typed and stored
/// as numbers, so renaming a level never breaks a jumper bar). An end that already reads as a level, or
/// whose name no type of its position has, is left as typed. A name containing `-` (the sensor
/// terminal's `-`) is written by its number.
pub(crate) fn jumper_bar_names_to_numbers(doc: &Document, c: DeviceId, text: &str) -> String {
    if text.chars().count() > ecad_model::connectivity::jumper_bars::MAX_TEXT_CHARS {
        return text.to_string();
    }
    let ps = positions(doc, c);
    // An end by its level's name (`1.N` -> `1.2`); `None` when it names no level of a position.
    let named = |e: &str| -> Option<String> {
        let e = e.trim();
        let (pos, tail) = e.rsplit_once('.')?;
        if ecad_model::connectivity::jumper_bars::split_level(e).is_ok_and(|(_, l)| l.is_some()) {
            return None;
        }
        let p = ps.iter().find(|p| p.label == pos)?;
        level_names(doc, c, p.ty).iter().position(|n| n.eq_ignore_ascii_case(tail)).map(|i| format!("{pos}.{}", i + 1))
    };
    let end = |e: &str| named(e).unwrap_or_else(|| e.trim().to_string());
    text.split(',')
        .map(|item| {
            // A level may itself be named `-` (a sensor terminal's `1.-`, `2.1-`), so the range sign is the `-` that
            // leaves a level name on a side; a whole item that names a level has no range.
            if let Some(n) = named(item) {
                return n;
            }
            let cuts = || item.match_indices('-').map(|(i, _)| (&item[..i], &item[i + 1..]));
            let cut = cuts()
                .find(|(a, b)| !a.trim().is_empty() && !b.trim().is_empty() && (named(a).is_some() || named(b).is_some()))
                .or_else(|| cuts().next());
            match cut {
                Some((a, b)) => format!("{}-{}", end(a), end(b)),
                None => end(item),
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// When jumper bar value `text` on strip `c` names an end like `2.1` while a position labelled `2.1`
/// exists: `Jumper bar -X01 2.1 (position 2, level 1); position 2.1 is written 2.1.1.`
pub(crate) fn dotted_position_words(doc: &Document, c: DeviceId, text: &str) -> Option<String> {
    ecad_model::connectivity::jumper_bars::parse(text).ok()?;
    let labels: BTreeSet<String> = doc.connection_points_of(c).filter_map(|(_, t)| t.label.as_ref().map(ToString::to_string)).collect();
    let mut words = Vec::new();
    // The ends as written: the text read is typed, and keeps no trace of a level written as `.1`.
    for item in text.split(',') {
        let ends: Vec<&str> = match item.split_once('-') {
            Some((a, b)) => vec![a.trim(), b.trim()],
            None => vec![item.trim()],
        };
        for e in ends {
            let Ok((pos, Some((n, _)))) = ecad_model::connectivity::jumper_bars::split_level(e) else { continue };
            if labels.contains(e) {
                words.push(format!("{e} (position {pos}, level {n}); position {e} is written {}", jumper_bar_end(e, 1, None)));
            }
        }
    }
    (!words.is_empty()).then(|| format!("Jumper bar {} {}.", crate::devices::tags::tag_words(doc, c), words.join("; ")))
}

// ---------------------------------------------------------------- geometry

fn p(x: f64, y: f64) -> Pt {
    Pt::new(x, y)
}

fn line(a: (f64, f64), b: (f64, f64)) -> Primitive {
    Primitive::Line { a: p(a.0, a.1), b: p(b.0, b.1) }
}

fn rect(a: (f64, f64), b: (f64, f64)) -> Primitive {
    Primitive::Polyline { vertices: vec![p(a.0, a.1), p(b.0, a.1), p(b.0, b.1), p(a.0, b.1)], closed: true, bulges: ecad_model::Bulges::STRAIGHT }
}

fn circle(c: (f64, f64), radius: f64) -> Primitive {
    Primitive::Circle { center: p(c.0, c.1), radius }
}

/// The earth mark beside a circle at height `y`: on a whole terminal's PE deck, and on a PE level only while its label
/// is hidden ([`level_ticks`]).
fn pe_mark(y: f64) -> Vec<Primitive> {
    vec![line((2.5, y - 1.2), (2.5, y + 1.2)), line((3.2, y - 0.8), (3.2, y + 0.8)), line((3.9, y - 0.4), (3.9, y + 0.4))]
}

/// The level tick of level `n`: n short strokes 0.8 mm long above the circle, 0.6 mm apart. Not part of the symbol: a
/// level shows them only while its label, which names the level, is hidden ([`level_ticks`]).
fn ticks(n: u32) -> Vec<Primitive> {
    let n = n.min(9);
    let w = 0.6 * f64::from(n.saturating_sub(1));
    (0..n)
        .map(|i| {
            let x = -w / 2.0 + 0.6 * f64::from(i);
            line((x, 1.9), (x, 2.7))
        })
        .collect()
}

/// The graphics of a new starter (`None` for any other key).
pub fn graphics(key: StarterKey) -> Option<Vec<Primitive>> {
    let (t, n) = of_starter(key).filter(|(t, _)| !t.passes_through())?;
    Some(match (t.key, n) {
        (StarterKey::TerminalBlockFuse, _) => crate::symbols::graphics::graphics_of(StarterKey::FuseTerminalBlock),
        (StarterKey::TerminalBlockDisconnect, _) => {
            vec![rect((-3.5, -7.5), (3.5, 7.5)), line((0.0, 10.0), (0.0, 3.0)), line((0.0, 3.0), (2.5, -3.0)), line((0.0, -3.0), (0.0, -10.0))]
        }
        // One level: its circle alone; its level ticks or earth mark are drawn only while its label is hidden
        // ([`level_ticks`]).
        (_, Some(_)) => vec![circle((0.0, 0.0), 1.5)],
        (_, None) => {
            let k = f64::from(t.count());
            let mut g = vec![rect((-2.5, 2.5), (2.5, 2.5 - 5.0 * k))];
            for i in 1..=t.count() {
                let y = -5.0 * f64::from(i - 1);
                g.push(circle((0.0, y), 1.5));
                // Leads from the body to the deck's two clamps.
                g.push(line((-5.0, y), (-2.5, y)));
                g.push(line((2.5, y), (5.0, y)));
                if i > 1 {
                    g.push(line((-2.5, y + 2.5), (2.5, y + 2.5)));
                }
                if t.pe_level == Some(i) {
                    g.extend(pe_mark(y));
                }
            }
            for group in t.bridges {
                let ys: Vec<f64> = group.iter().map(|n| -5.0 * f64::from(n.saturating_sub(1))).collect();
                if let (Some(a), Some(b)) = (ys.iter().copied().reduce(f64::max), ys.iter().copied().reduce(f64::min)) {
                    g.push(line((1.0, a - 1.2), (1.0, b + 1.2)));
                }
            }
            g
        }
    })
}

/// The connection points of a new starter (`None` for any other key): two clamps per level, clamp 1 on the top or
/// left of the level and clamp 2 on the bottom or right. A disconnect or fuse level has its clamps at the ends of its
/// leads, one level drawn alone on its circle's top and bottom, a whole terminal at the ends of short leads left and right
/// of each deck.
pub fn connection_points(key: StarterKey) -> Option<Vec<ConnectionPointDef>> {
    let (t, n) = of_starter(key).filter(|(t, _)| !t.passes_through())?;
    let d = |k: PointKey, x: f64, y: f64| ConnectionPointDef {
        key: k,
        label: None,
        at: p(x, y),
        accepts: Default::default(),
        polarity: None,
        role: None,
    };
    let clamp = |n: u32, c: u8| PointKey::Level { level: u8::try_from(n).unwrap_or(u8::MAX), clamp: c };
    Some(match (t.breaks, n) {
        (true, _) => vec![d(clamp(1, 1), 0.0, 10.0), d(clamp(1, 2), 0.0, -10.0)],
        (false, Some(n)) => vec![d(clamp(n, 1), 0.0, 1.5), d(clamp(n, 2), 0.0, -1.5)],
        (false, None) => (1..=t.count())
            .flat_map(|i| {
                let y = -5.0 * f64::from(i - 1);
                [d(clamp(i, 1), -5.0, y), d(clamp(i, 2), 5.0, y)]
            })
            .collect(),
    })
}

/// The internal bridges of a new starter's definition: its type's ([`BlockType::bridge_keys`]).
pub fn bridges(key: StarterKey) -> Vec<Vec<PointKey>> {
    of_starter(key).map(|(t, _)| t.bridge_keys()).unwrap_or_default()
}

/// Where each level of a symbol of strip `c` sits, keyed by the definition keys it shows (the
/// whole terminal: every level).
pub fn rep_type(doc: &Document, r: &ecad_model::Representation) -> Option<(&'static BlockType, Option<u32>)> {
    let Subject::Device(_) = r.subject else { return None };
    of_starter(crate::devices::tags::rep_starter(doc, r)?.key)
}

pub fn short(hex: &str) -> &str {
    hex.get(..8).unwrap_or(hex)
}

/// A terminal's name: its label, or `terminal <first 8 hex digits>`.
pub fn connection_point_name(doc: &Document, t: ConnectionPointId) -> String {
    // A strip level's shown label (`1.L`, or its own label).
    match crate::terminal_strips::terminal_blocks::shown_label(doc, t) {
        Some(l) => l,
        None => format!("connection point {}", short(&t.hex())),
    }
}

/// The stored label of a terminal: a strip terminal's **position**, what jumper bars,
/// accessories and renumbering name. [`connection_point_name`] is what a person sees.
pub fn position_label(doc: &Document, t: ConnectionPointId) -> String {
    match doc.connection_points().get(&t).and_then(|x| x.label.as_ref().map(ToString::to_string)) {
        Some(l) => l,
        None => format!("connection point {}", short(&t.hex())),
    }
}

/// The first index of a level's tick parts among its symbol's derived parts (clear of its reference parts).
pub const TICK_INDEX: u32 = 1 << 20;

/// The level marks on `page`: for each symbol of one level of a terminal block whose level label is not shown (its
/// symbol is not in `labelled`), the PE level's earth mark beside its circle, or another level of a multi-level
/// block's n strokes above it, turned and mirrored with the symbol. A shown label names the level, so a labelled
/// level has none, nor any one-level terminal: a PE terminal's mark is part of its symbol. An earth mark a jumper bar would run through is lower, where the
/// hidden label would be.
pub fn level_ticks(doc: &Document, page: ecad_model::PageId, labelled: &BTreeSet<RepresentationId>) -> Vec<crate::references::devices::table::Part> {
    use crate::references::devices::table::{Part, Shape};
    let mut out = Vec::new();
    let mut bars: Option<Vec<(Pt, Pt)>> = None;
    for (rid, r) in doc.representations_on(page) {
        if labelled.contains(&rid) || r.form != ecad_model::Form::Symbol {
            continue;
        }
        let Some((t, Some(n))) = crate::devices::tags::rep_starter(doc, r).and_then(|s| of_starter(s.key)) else { continue };
        let Some((_, pl)) = crate::devices::tags::rep_definition(doc, r) else { continue };
        if !t.multi() {
            continue;
        }
        let marks = if t.pe_level == Some(n) {
            let bars = bars.get_or_insert_with(|| {
                crate::terminal_strips::jumper_bars::parts_on_page(doc, page).into_iter().filter(|p| p.dot.is_none()).map(|p| (p.a, p.b)).collect()
            });
            // A bar runs along the row or down it, so on the mark's middle when it is on the mark.
            let (from, to) = (pl.apply(p(2.5, 0.0)), pl.apply(p(3.9, 0.0)));
            let within = |a: f64, b: f64, lo: f64, hi: f64| lo.min(hi) - 1e-6 <= a.max(b) && a.min(b) <= lo.max(hi) + 1e-6;
            let met = bars.iter().any(|(a, b)| within(a.x, b.x, from.x, to.x) && within(a.y, b.y, from.y, to.y));
            pe_mark(if met { -2.0 } else { 0.0 })
        } else {
            ticks(n)
        };
        for (i, g) in marks.into_iter().enumerate() {
            let Primitive::Line { a, b } = g else { continue };
            let (a, b) = (pl.apply(a), pl.apply(b));
            if a.is_finite() && b.is_finite() {
                let index = TICK_INDEX + u32::try_from(i).unwrap_or(0);
                out.push(Part { rep: rid, index, shape: Shape::Line(a, b), aci: None, row: None, bar: false, place: false });
            }
        }
    }
    out
}
