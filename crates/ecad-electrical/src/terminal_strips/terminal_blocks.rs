//! Multi-level terminals: the terminal type catalogue, the level of a terminal, offers by type, and the geometry of the level
//! starters. The positions of a strip as drawn are in [`super::positions`].
//!
//! # Semantics
//! - A **position** is the strip terminals that share one position label (`ConnectionPoint.label`). Each
//!   **level** of it has **clamps**, numbered 1… in its symbol's order and read from their keys (`.n.c`: level n,
//!   clamp c); a built-in level has two. A terminal drawn with a point on each side of its circle is level 1, its N
//!   and W points clamp 1, its S and E points clamp 2; a key that does not start with `.` is level 1, clamp 1
//!   ([`ecad_model::connectivity::jumper_bars::level_of_key`]). A level drawn with one clamp is a Checks error.
//! - Types, codes, level counts and bridges are what a part *is*, never defaults. A project keeps a copy of each type it uses
//!   ([`super::type_records`]), a terminal names its type by that copy ([`type_ref`]), and **the copy says what the type is** ([`types`],
//!   [`by_type_ref`]), whichever library it came from. The rows of the ISO library ([`TYPES`]) are for a type the project has no copy of yet.
//! - A [`BlockType`] is made once for what it says and then shared by all who read it, for as long as the program runs. So it is as cheap to
//!   hand on as a number, and one that was held before an edit still says what it said.
//! - A type is drawn by built-in symbols. Two types may share one: a terminal is then of the type its strip has there.
//!
//! Nothing here changes a project.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{LazyLock, Mutex, PoisonError};

use ecad_library::contents::TerminalType as Row;
use ecad_model::connectivity::jumper_bars::level_of_key;
use ecad_model::objects::devices::{TerminalTypeRef, TypeCount};
use ecad_model::objects::styles::StyleBody;
use ecad_model::registry::Source;
use ecad_model::{ConnectionPointId, DeviceId, Document, PointKey, StyleRecord, Word};

use crate::CmdError;
use crate::symbols::StarterKey;

pub use crate::terminal_strips::positions::{
    Chooser, Position, connection_point_name, highest_number, position_label, positions, rep_type, shown_label,
};
pub(crate) use crate::terminal_strips::positions::{
    dotted_position_words, drawings, drawn_type, dropped_notes, fuse_positions, jumper_bar_names_to_numbers, position_groups,
    type_of_connection_point,
};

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
    pub level_starters: Vec<StarterKey>,
    /// The offer code as written (`LNPE`), which no other type of the project has; empty for feed-through.
    pub offer: &'static str,
    /// Its name and default BOM description.
    pub name: &'static str,
    /// The words of the plan header (`three-level`).
    pub word: &'static str,
    /// Built-in level names of one deck, top first: on a type of one deck the level names, on a type of more the
    /// role of each level in its deck (`S`, `+`, `-`).
    pub levels: Vec<&'static str>,
    /// How many decks repeat those levels, top deck first. With more than one, a level is named by its deck number
    /// and its role (`1S`, `2-`): typed here, never read back from the name.
    pub decks: u32,
    /// Levels joined inside the block, by level number (all their clamps are one net).
    pub bridges: Vec<Vec<u8>>,
    /// Levels whose clamps are not joined: the block breaks the net between clamp 1 and clamp 2 (disconnect, fuse).
    pub breaks: bool,
    /// The level that carries the PE mark.
    pub pe_level: Option<u32>,
    /// What a project names it by.
    pub(crate) id: TerminalTypeRef,
    /// Where it stands in a list.
    order: u16,
    /// The word its keys are written with.
    word_key: &'static str,
}

/// Two are the same type when a project names them by one reference, whatever each says.
impl PartialEq for BlockType {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Eq for BlockType {}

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

    /// The word its registry and strip keys use: for a type of ISO its whole-terminal starter's word
    /// (`terminal_block_lnpe`), as in `terminal_block.<word>.levels`, `manufacturer_part_no.<word>` and
    /// `strip_<word>_maker`; for any other its reference.
    pub fn key_word(&self) -> &'static str {
        self.word_key
    }

    /// Whether everything it says is what `other` says.
    fn says_as(&self, other: &BlockType) -> bool {
        let words = |t: &BlockType| (t.id, t.key, t.offer, t.name, t.word, t.decks, t.breaks, t.pe_level, t.order);
        words(self) == words(other) && self.levels == other.levels && self.bridges == other.bridges
    }

    /// Its place in a list of types: those of the program come before others of the same order.
    pub(crate) fn place(&self) -> (u16, bool, TerminalTypeRef) {
        (self.order, row_of(self.id).is_none(), self.id)
    }

    /// Whether it holds a fuse.
    pub fn is_fuse(&self) -> bool {
        self.key == StarterKey::TerminalBlockFuse
    }

    /// Whether the symbol it is drawn by names it, so that a new terminal drawn by it is of this type with nothing more said.
    pub fn is_of_its_symbol(&self) -> bool {
        by_key(self.key).is_some_and(|t| t == self)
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

/// The starters of the levels of the terminal drawn by `key`, which has `count`; `None` when one is no built-in symbol.
fn level_starters(key: StarterKey, count: u32) -> Option<Vec<StarterKey>> {
    let of = |n| <StarterKey as Word>::parse(&format!("{}.{n}", key.word()));
    if count > 1 { (1..=count).map(of).collect() } else { Some(Vec::new()) }
}

/// The type a row of the library says; `None` when this program has no symbol of that name.
fn of_row(row: &'static Row) -> Option<BlockType> {
    let key = <StarterKey as Word>::parse(&row.symbol.as_ref()?.key)?;
    let levels: Vec<&str> = if row.levels.is_empty() { vec!["1"] } else { row.levels.iter().map(String::as_str).collect() };
    Some(BlockType {
        key,
        level_starters: level_starters(key, u32::try_from(row.count()).ok()?)?,
        offer: &row.code,
        name: &row.name,
        word: &row.short_name,
        levels,
        decks: row.decks.map_or(1, u32::from),
        bridges: row.bridged.clone(),
        breaks: row.breaks,
        pe_level: row.pe_level.map(u32::from),
        id: TerminalTypeRef::of(ecad_library::ISO, &row.key),
        order: row.order.unwrap_or(u16::MAX),
        word_key: key.word(),
    })
}

/// The row of ISO that type `r` is, when it is one of ISO's.
pub(crate) fn row_of(r: TerminalTypeRef) -> Option<&'static Row> {
    ecad_iso::terminal_types().iter().find(|row| TerminalTypeRef::of(ecad_library::ISO, &row.key) == r)
}

/// The feed-through type as it is when the library can't be read: it has its key for a name.
fn bare() -> BlockType {
    let key = StarterKey::TerminalBlock;
    let (name, word) = (key.word(), key.word());
    BlockType {
        key,
        level_starters: Vec::new(),
        offer: "",
        name,
        word,
        levels: vec!["1"],
        decks: 1,
        bridges: Vec::new(),
        breaks: false,
        pe_level: None,
        id: TerminalTypeRef::of(ecad_library::ISO, name),
        order: 0,
        word_key: name,
    }
}

/// The program's own types, in offer order: the terminal types of the ISO library, made when it is first asked for. There are never more than
/// [`TYPE_COUNT`], and always the first, which is the feed-through type. What a project says of a type is [`types`].
pub static TYPES: LazyLock<Vec<BlockType>> = LazyLock::new(|| {
    let mut all: Vec<BlockType> = ecad_iso::terminal_types().iter().filter_map(of_row).take(TYPE_COUNT).collect();
    if all.first().is_none_or(|t| !t.offer.is_empty()) {
        all.insert(0, bare());
        all.truncate(TYPE_COUNT);
    }
    all
});

/// `text` for as long as the program runs, kept once.
fn shared(text: &str) -> &'static str {
    static TEXTS: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
    let mut texts = TEXTS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(t) = texts.get(text) {
        return t;
    }
    let t: &'static str = Box::leak(text.into());
    texts.insert(t);
    t
}

/// `t` for as long as the program runs, kept once for what it says.
fn kept(t: BlockType) -> &'static BlockType {
    static MADE: Mutex<BTreeMap<TerminalTypeRef, Vec<&'static BlockType>>> = Mutex::new(BTreeMap::new());
    let mut made = MADE.lock().unwrap_or_else(PoisonError::into_inner);
    let of = made.entry(t.id).or_default();
    let program = TYPES.iter().find(|x| x.id == t.id);
    if let Some(same) = program.into_iter().chain(of.iter().copied()).find(|x| x.says_as(&t)) {
        return same;
    }
    let t: &'static BlockType = Box::leak(Box::new(t));
    of.push(t);
    t
}

/// What the project's copy `r` says type `id` is, with the offer code `code`; `None` when it is drawn by no built-in symbol, or its levels
/// are not those of its symbol.
fn of_record(id: TerminalTypeRef, r: &StyleRecord, code: &str) -> Option<BlockType> {
    let StyleBody::TerminalType(t) = &r.body else { return None };
    let key = crate::symbols::catalogue::by_symbol(t.symbol?)?.key;
    let drawn = by_key(key)?;
    let program = TYPES.iter().find(|x| x.id == id);
    let text = |t: Option<&str>, other: &'static str| t.map_or(other, shared);
    let name = text(r.name.as_deref(), program.map_or("Terminal", |p| p.name));
    let made = BlockType {
        key,
        level_starters: drawn.level_starters.clone(),
        offer: shared(code),
        name,
        word: text(t.short_name.as_deref(), name),
        levels: if t.levels.is_empty() { vec!["1"] } else { t.levels.iter().map(|l| shared(l.as_str())).collect() },
        decks: t.decks.map_or(1, u32::from),
        bridges: t.bridged.clone(),
        breaks: t.breaks,
        pe_level: t.pe_level.map(u32::from),
        id,
        order: t.order.unwrap_or(u16::MAX),
        word_key: program.map_or_else(|| shared(&id.to_string()), |p| p.word_key),
    };
    (made.count() == drawn.count()).then_some(made)
}

/// The types of one project: the program's, each as the project's copy of it says, and those that only the project has.
struct Types {
    /// In offer order.
    all: Vec<&'static BlockType>,
    by_ref: BTreeMap<TerminalTypeRef, &'static BlockType>,
    choices: &'static [Choice],
}

/// A type to choose: its key word, and its name.
pub type Choice = (&'static str, &'static str);

/// `list` for as long as the program runs, kept once.
fn shared_choices(list: Vec<Choice>) -> &'static [Choice] {
    static LISTS: Mutex<BTreeSet<&'static [Choice]>> = Mutex::new(BTreeSet::new());
    let mut lists = LISTS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(l) = lists.get(list.as_slice()) {
        return l;
    }
    let l: &'static [Choice] = Box::leak(list.into());
    lists.insert(l);
    l
}

/// An offer code like `code` that is not among `taken`: a count of terminals names each type by another one.
fn free_code(code: &str, taken: &BTreeSet<String>) -> String {
    let code = if code.is_empty() { "T" } else { code };
    let numbered = (2_u32..).map(|n| format!("{code}v{n}"));
    std::iter::once(code.to_string()).chain(numbered).find(|c| !taken.contains(&c.to_lowercase())).unwrap_or_default()
}

/// The code that record `r` says.
fn said(r: &StyleRecord) -> String {
    match &r.body {
        StyleBody::TerminalType(t) => t.code.as_ref().map(ToString::to_string).unwrap_or_default(),
        _ => String::new(),
    }
}

/// What type `id` of `doc` is when its record is `r`; `None` when no built-in symbol draws it.
pub(crate) fn read(doc: &Document, id: TerminalTypeRef, r: &StyleRecord) -> Option<&'static BlockType> {
    let taken = types(doc).iter().filter(|t| t.id != id).map(|t| t.offer.to_lowercase()).collect();
    let code = if id == feedthrough().id { String::new() } else { free_code(&said(r), &taken) };
    of_record(id, r, &code).map(kept)
}

impl Types {
    fn of(doc: &Document) -> Types {
        let records: BTreeMap<TerminalTypeRef, &StyleRecord> = doc.terminal_type_records().collect();
        let mut taken = BTreeSet::new();
        let mut all: Vec<&'static BlockType> = Vec::new();
        // The program's first: a type of another library gives way where both have one code.
        for p in TYPES.iter() {
            let own = records.get(&p.id).and_then(|r| {
                let code = if p == feedthrough() { String::new() } else { free_code(&said(r), &taken) };
                of_record(p.id, r, &code).map(kept)
            });
            let t = own.unwrap_or(p);
            taken.insert(t.offer.to_lowercase());
            all.push(t);
        }
        for (id, r) in records.into_iter().filter(|(id, _)| !TYPES.iter().any(|p| p.id == *id)) {
            if let Some(t) = of_record(id, r, &free_code(&said(r), &taken)).map(kept) {
                taken.insert(t.offer.to_lowercase());
                all.push(t);
            }
        }
        all.sort_by_key(|t| t.place());
        let by_ref = all.iter().map(|t| (t.id, *t)).collect();
        let choices = shared_choices(all.iter().map(|t| (t.key_word(), t.name)).collect());
        Types { all, by_ref, choices }
    }
}

/// The types of `doc`, in offer order: the program's, each as the project's copy of it says, and those that only the project has. They are made
/// once, until a type of the project changes.
pub fn types(doc: &Document) -> &[&'static BlockType] {
    static PROGRAM: LazyLock<Vec<&'static BlockType>> = LazyLock::new(|| TYPES.iter().collect());
    doc.of_terminal_types(Types::of).map_or(&PROGRAM, |t| &t.all)
}

/// How many types.
pub(crate) const TYPE_COUNT: usize = TYPE_WORDS.len();

/// The types of `doc` as a list to choose from, in offer order.
pub fn choices(doc: &Document) -> &'static [Choice] {
    doc.of_terminal_types(Types::of).map_or(&[], |t| t.choices)
}

/// The feed-through type.
pub fn feedthrough() -> &'static BlockType {
    &TYPES[0]
}

/// The symbol of type `t` as `doc` draws it: level `n`, or the whole terminal.
pub fn symbol<'a>(doc: &'a Document, t: &BlockType, n: Option<u32>) -> Option<&'a ecad_model::Definition> {
    let starter = crate::symbols::catalogue::starter(t.starter_key(n));
    match crate::symbols::catalogue::embedded(doc, starter) {
        Some(d) => doc.definitions().get(&d),
        None => starter.definition().ok(),
    }
}

/// The PE type.
pub fn pe() -> &'static BlockType {
    by_key(StarterKey::TerminalBlockPe).unwrap_or_else(feedthrough)
}

/// The program's type whose whole-terminal starter is `key`.
pub fn by_key(key: StarterKey) -> Option<&'static BlockType> {
    TYPES.iter().find(|t| t.key == key)
}

/// The type of `doc` whose key word ([`BlockType::key_word`]) is `word`, exactly.
pub fn by_key_word(doc: &Document, word: &str) -> Option<&'static BlockType> {
    types(doc).iter().find(|t| t.key_word() == word).copied()
}

/// What a project names type `t` by.
pub fn type_ref(t: &BlockType) -> TerminalTypeRef {
    t.id
}

/// The type `doc` means by `r`: what its copy says it is, else the program's own.
pub fn by_type_ref(doc: &Document, r: TerminalTypeRef) -> Option<&'static BlockType> {
    match doc.of_terminal_types(Types::of) {
        Some(t) => t.by_ref.get(&r).copied(),
        None => TYPES.iter().find(|t| t.id == r),
    }
}

/// `t` as `doc` says it: a type that was read before an edit, or of the program.
pub fn as_kept(doc: &Document, t: &'static BlockType) -> &'static BlockType {
    by_type_ref(doc, t.id).unwrap_or(t)
}

/// The type of `doc` whose offer code is `code` (case-insensitive; empty: feed-through).
pub(crate) fn by_offer(doc: &Document, code: &str) -> Option<&'static BlockType> {
    types(doc).iter().find(|t| t.offer.eq_ignore_ascii_case(code)).copied()
}

/// The words a prompt and the help list for the types, one per entry of [`TYPES`], in its order. They are part of the commands, which are
/// fixed when the program is built.
pub const TYPE_WORDS: &[&str] = &["Feedthrough", "PE", "x2", "x2B", "x3", "x3B", "LNPE", "SEN", "SEN2", "DIS", "FUSE"];

/// A terminal type as a call names it: read against the project's own types when the call runs ([`TypeWord::find`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TypeWord(String);

impl TypeWord {
    /// The word that names `t`.
    pub fn of(t: &BlockType) -> TypeWord {
        TypeWord(t.type_word())
    }

    /// The word a person wrote.
    pub fn written(text: &str) -> TypeWord {
        TypeWord(ecad_model::naming::text::clip(text.trim(), ecad_model::objects::styles::terminal::MAX_WORD))
    }

    /// The type of `doc` it names.
    ///
    /// # Errors
    /// None is called so, with the words that are.
    pub fn find(&self, doc: &Document) -> Result<&'static BlockType, CmdError> {
        named(doc, &self.0)
    }
}

impl crate::commands::input::Words for TypeWord {
    const WORDS: &'static [&'static str] = TYPE_WORDS;
    const OPEN: bool = true;

    fn read(text: &str) -> Option<Self> {
        Some(TypeWord::written(text))
    }
}

impl<'de> serde::Deserialize<'de> for TypeWord {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        <crate::commands::input::Said<Self> as serde::Deserialize>::deserialize(d).map(|t| t.0)
    }
}

impl schemars::JsonSchema for TypeWord {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        "TypeWord".into()
    }

    fn json_schema(g: &mut schemars::SchemaGenerator) -> schemars::Schema {
        <crate::commands::input::Said<Self> as schemars::JsonSchema>::json_schema(g)
    }
}

impl serde::Serialize for TypeWord {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.0)
    }
}

/// The words that name the types of `doc`, in their order.
pub fn words(doc: &Document) -> Vec<&'static str> {
    types(doc).iter().map(|t| if t.offer.is_empty() { "Feedthrough" } else { t.offer }).collect()
}

/// The type of `doc` a prompt or JSON names: its offer code, its key word, its name, or `Feedthrough`.
pub fn by_word(doc: &Document, word: &str) -> Option<&'static BlockType> {
    let w = word.trim();
    if ["feedthrough", "feed-through", "ft", ""].iter().any(|x| x.eq_ignore_ascii_case(w)) {
        return Some(as_kept(doc, feedthrough()));
    }
    let all = types(doc);
    let code = all.iter().find(|t| t.offer.eq_ignore_ascii_case(w) || t.key_word().eq_ignore_ascii_case(w));
    code.or_else(|| all.iter().find(|t| t.name.eq_ignore_ascii_case(w))).copied()
}

/// [`by_word`], or the refusal.
///
/// # Errors
/// No type of `doc` is called so.
pub fn named(doc: &Document, word: &str) -> Result<&'static BlockType, CmdError> {
    by_word(doc, word).ok_or_else(|| {
        let word = ecad_model::naming::text::clip(word, 32);
        CmdError::refused(format!("\"{word}\" is no type of terminal: write {}.", words(doc).join(", ")))
    })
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
        // A type of the program each: no two of them share a symbol.
        if t.key == key {
            return Some((t, if t.multi() { None } else { Some(1) }));
        }
        let i = t.level_starters.iter().position(|k| *k == key)?;
        Some((t, Some(u32::try_from(i).ok()? + 1)))
    })
}

/// The type and level symbol `d` draws: its own as a built-in one, else those of the built-in one it was drawn from, so a terminal keeps its
/// type when its symbol is edited in the project. It is the program's type: [`as_kept`] says what the project has of it.
pub fn of_symbol(d: &ecad_model::Definition) -> Option<(&'static BlockType, Option<u32>)> {
    of_starter(crate::symbols::catalogue::drawn_from(d)?.key)
}

/// Whether `key` is a level starter (a level, a whole terminal block, disconnect, fuse).
pub fn is_level_starter(key: crate::symbols::StarterKey) -> bool {
    of_starter(key).is_some_and(|(t, _)| !t.passes_through())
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

/// What entry `e` says of a name of type `t`, which the type itself says too. What the project or the object has of its own comes first, then a
/// type edited in the project, then the standard.
fn names_said(doc: &Document, e: &ecad_model::registry::Entry, at: ecad_model::registry::Scope, edited: bool) -> Option<String> {
    let r = ecad_model::registry::resolve(doc, e, at);
    (!edited || !matches!(r.from, Source::Standard | Source::Builtin)).then(|| r.value.text())
}

/// The level names of type `t` on strip `c` (registry `terminal_block.<code>.levels`, else the type's own).
pub fn level_names(doc: &Document, c: DeviceId, t: &BlockType) -> Vec<String> {
    if let Some(e) = crate::defaults::terminal_blocks::levels_entry(t.key_word()) {
        let edited = TYPES.iter().any(|p| p == t && p.levels != t.levels);
        let names: Vec<String> = names_said(doc, e, ecad_model::registry::Scope::component(c), edited)
            .map(|v| v.split(',').map(|x| x.trim().to_string()).collect())
            .unwrap_or_default();
        if names.len() == t.levels.len() {
            return t.level_names_from(&names);
        }
    }
    t.builtin_level_names()
}

/// The BOM description of type `t`, where a part gives none.
pub(crate) fn description(doc: &Document, t: &BlockType) -> crate::checks::Sentence {
    use crate::checks::Sentence;
    let edited = TYPES.iter().any(|p| p == t && p.name != t.name);
    let said = crate::defaults::terminal_blocks::description_entry(t.key_word())
        .filter(|e| names_said(doc, e, ecad_model::registry::Scope::default(), edited).is_some());
    match said {
        Some(e) => crate::language::setting(doc, e, Sentence::new, Sentence::subject),
        None if edited || !TYPES.iter().any(|p| p == t) => Sentence::subject(t.name.to_string()),
        None => Sentence::new(t.name),
    }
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

// ---------------------------------------------------------------- offers

/// Counts per type, in offer order; none for a type with no positions.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Counts(Vec<(&'static BlockType, u32)>);

impl Counts {
    /// How many of type `t`.
    pub fn of(&self, t: &BlockType) -> u32 {
        self.0.iter().find(|(x, _)| *x == t).map_or(0, |(_, n)| *n)
    }

    /// `by` more of type `t`, or fewer, never below none.
    pub fn add(&mut self, t: &'static BlockType, by: i64) {
        let n = u32::try_from(i64::from(self.of(t)).saturating_add(by)).unwrap_or(0);
        self.0.retain(|(x, _)| *x != t);
        if n > 0 {
            let at = self.0.partition_point(|(x, _)| x.place() < t.place());
            self.0.insert(at, (t, n));
        }
    }

    /// Positions of every type.
    pub fn total(&self) -> u32 {
        self.0.iter().fold(0, |a, (_, n)| a.saturating_add(*n))
    }

    /// Each type with its count, in offer order.
    pub fn iter(&self) -> impl Iterator<Item = (&'static BlockType, u32)> + '_ {
        self.0.iter().copied()
    }
}

impl FromIterator<&'static BlockType> for Counts {
    fn from_iter<I: IntoIterator<Item = &'static BlockType>>(all: I) -> Counts {
        let mut counts = Counts::default();
        all.into_iter().for_each(|t| counts.add(t, 1));
        counts
    }
}

fn offer_refusal(doc: &Document, text: &str) -> CmdError {
    let shown: String = text.chars().take(24).collect();
    let more = if text.chars().count() > 24 { "\u{2026}" } else { "" };
    let codes: Vec<&str> = types(doc).iter().map(|t| t.offer).filter(|c| !c.is_empty()).collect();
    CmdError::refused(format!("\"{shown}{more}\" is not a terminal count. Write 12, 12+2PE or 12+4x3 (types: {}).", codes.join(", ")))
}

/// Read an offer: `+`-separated `<count><code>` items, codes case-insensitive, no code =
/// feed-through, spaces ignored.
///
/// # Errors
/// Unreadable text, an unknown code, no positions, more than [`MAX_POSITIONS`].
pub fn parse_counts(doc: &Document, text: &str) -> Result<Counts, CmdError> {
    if text.chars().count() > MAX_OFFER_CHARS {
        return Err(offer_refusal(doc, text));
    }
    let t: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let mut counts = Counts::default();
    for item in t.split('+') {
        let digits: String = item.chars().take_while(char::is_ascii_digit).collect();
        if digits.is_empty() || digits.len() > 4 {
            return Err(offer_refusal(doc, text));
        }
        let n: u32 = digits.parse().map_err(|_| offer_refusal(doc, text))?;
        let ty = by_offer(doc, item.get(digits.len()..).unwrap_or("")).ok_or_else(|| offer_refusal(doc, text))?;
        counts.add(ty, i64::from(n));
    }
    let total = counts.total();
    if total == 0 {
        return Err(CmdError::refused("A strip offers at least 1 position. Write 12, 12+2PE or 12+4x3; empty clears it."));
    }
    if total > MAX_POSITIONS {
        return Err(CmdError::refused(format!("A strip offers at most {} positions, of every type together.", MAX_POSITIONS)));
    }
    Ok(counts)
}

/// Counts as stored: one entry per type with positions, in offer order.
pub fn count_entries(c: &Counts) -> Vec<TypeCount> {
    c.iter().map(|(t, count)| TypeCount { terminal_type: type_ref(t), count }).collect()
}

/// Stored counts read: the types of `doc` counted; an entry for a type it does not have counts nothing.
pub fn counts_of(doc: &Document, entries: &[TypeCount]) -> Counts {
    let mut counts = Counts::default();
    for e in entries {
        if let Some(t) = by_type_ref(doc, e.terminal_type) {
            counts.add(t, i64::from(e.count));
        }
    }
    counts
}

/// Counts as written: `12+2PE+4x3`, in offer order; feed-through first and without a code.
pub fn counts_text(c: &Counts) -> String {
    let parts: Vec<String> = c.iter().map(|(t, n)| format!("{n}{}", t.offer)).collect();
    if parts.is_empty() { "0".into() } else { parts.join("+") }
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

pub fn short(hex: &str) -> &str {
    hex.get(..8).unwrap_or(hex)
}

/// Most positions a strip offers.
pub(crate) const MAX_POSITIONS: u32 = 999;
