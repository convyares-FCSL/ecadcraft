//! What a type letter stands for in the project's own words: `K` is `Contactors and relays`. A type letter is a tag prefix.
//! The words are a project setting, typed in Settings ▸ Text and tags or with a symbol in the Library, and the Device
//! browser heads its groups with them.

use std::collections::{BTreeMap, BTreeSet};

use ecad_model::naming::prefix::{LetterText, TagPrefix};
use ecad_model::objects::devices::{OperatorKind, PowerSupply};
use ecad_model::{DeviceType, Document, Op, ProjectSettings, Word as _};

use crate::error::CmdError;

/// A typed letter: a tag prefix, with or without its `-`.
fn letter_of(typed: &str) -> Result<TagPrefix, CmdError> {
    TagPrefix::typed(typed)
        .ok_or_else(|| CmdError::refused(format!("A type letter is 1 to {} letters, for example K or SR.", crate::devices::MAX_PREFIX_LETTERS)))
}

/// Set what `letter` stands for in `s`; blank words take it away.
///
/// # Errors
/// Not a tag prefix, or words that are too long or hold a control character.
pub(crate) fn set(s: &mut ProjectSettings, letter: &str, words: Option<&str>) -> Result<(), CmdError> {
    let letter = letter_of(letter)?;
    match words.map(str::trim).filter(|w| !w.is_empty()) {
        Some(w) => {
            let words = LetterText::new(w).map_err(|e| CmdError::refused(format!("What {letter} stands for: {e}")))?;
            s.letter_words.insert(letter, words);
        }
        None => {
            s.letter_words.remove(&letter);
        }
    }
    Ok(())
}

/// `ops` with what `letter` stands for set too, in the settings change already among them or as one of its own.
///
/// # Errors
/// As [`set`].
pub fn with_words(doc: &Document, mut ops: Vec<Op>, letter: &str, words: &str) -> Result<Vec<Op>, CmdError> {
    if let Some(Op::SetProjectSettings { after, .. }) = ops.iter_mut().rev().find(|o| matches!(o, Op::SetProjectSettings { .. })) {
        set(after, letter, Some(words))?;
        return Ok(ops);
    }
    let before = doc.settings().clone();
    let mut after = before.clone();
    set(&mut after, letter, Some(words))?;
    if after != before {
        ops.push(Op::SetProjectSettings { before, after });
    }
    Ok(ops)
}

/// What `letter` stands for in this project, when somebody typed it.
pub fn words<'a>(doc: &'a Document, letter: &str) -> Option<&'a str> {
    doc.settings().letter_words.get(&TagPrefix::typed(letter)?).map(|w| w.as_str())
}

/// What a device is, as broadly as a type letter says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LetterKind {
    PlcNode,
    PowerSupply,
    Transformer,
    Relay,
    /// Worked by hand.
    Switch,
    Protection,
    Sensor,
    Motor,
    Load,
    Lamp,
    Terminal,
    Busbar,
    Cable,
}

impl LetterKind {
    /// That of a device of type `t`; none for one without a type.
    pub fn of(t: &DeviceType) -> Option<LetterKind> {
        Some(match t {
            DeviceType::PowerSupply(PowerSupply::Psu(_)) => LetterKind::PowerSupply,
            DeviceType::PowerSupply(PowerSupply::Transformer(_)) => LetterKind::Transformer,
            DeviceType::Protection(_) => LetterKind::Protection,
            DeviceType::Switching(s) if s.operator_kind() == OperatorKind::Manual => LetterKind::Switch,
            DeviceType::Switching(_) => LetterKind::Relay,
            DeviceType::Sensor(_) => LetterKind::Sensor,
            DeviceType::Motor(_) => LetterKind::Motor,
            DeviceType::Load(_) => LetterKind::Load,
            DeviceType::Indicator(_) => LetterKind::Lamp,
            DeviceType::TerminalStrip(_) | DeviceType::Connector(_) => LetterKind::Terminal,
            DeviceType::PlcNode(_) | DeviceType::PlcSlot(_) => LetterKind::PlcNode,
            DeviceType::Busbar(_) => LetterKind::Busbar,
            DeviceType::General => return None,
        })
    }
}

/// A type letter of a project.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TypeLetter {
    /// What it stands for, when somebody typed it.
    pub words: Option<String>,
    /// What its symbols are, or its devices where no symbol gives it.
    pub kinds: BTreeSet<LetterKind>,
    /// Whether a symbol gives it, one of the project's own too: it is in the list whatever is typed.
    pub given: bool,
    /// How many tags of devices and cables have it.
    pub tags: usize,
}

/// Every type letter of the project: those its symbols give, those of its devices' tags, and those with words. Reads every
/// device and cable: ask when they are about to be shown.
pub fn table(doc: &Document) -> BTreeMap<String, TypeLetter> {
    let mut all: BTreeMap<TagPrefix, TypeLetter> = BTreeMap::new();
    for (key, p) in prefixes(doc) {
        let Some(p) = TagPrefix::typed(&p) else { continue };
        let l = all.entry(p).or_default();
        l.given = true;
        l.kinds.extend(match key.as_str() {
            BUSBAR_KEY => Some(LetterKind::Busbar),
            CABLE_KEY => Some(LetterKind::Cable),
            // What the symbol's definition declares, as for the project's own symbols below.
            _ => crate::symbols::StarterKey::parse(&key)
                .and_then(|k| crate::symbols::drawn::drawn(doc, crate::symbols::catalogue::starter(k)).ok())
                .and_then(|d| LetterKind::of(&d.device_type)),
        });
    }
    for v in crate::symbols::project::project_symbols(doc) {
        if let Some(p) = v.def.defaults.prefix.as_ref().and_then(|p| TagPrefix::typed(p.as_ref())) {
            let l = all.entry(p).or_default();
            l.given = true;
            l.kinds.extend(LetterKind::of(&v.def.device_type));
        }
    }
    let prefix = |tag: Option<&str>| TagPrefix::typed(&ecad_model::naming::tag::parse(tag?)?.0);
    for d in doc.devices().values() {
        if let Some(p) = prefix(d.tag()) {
            let l = all.entry(p).or_default();
            l.tags += 1;
            if !l.given {
                l.kinds.extend(LetterKind::of(&d.device_type));
            }
        }
    }
    for c in doc.cables().values() {
        if let Some(p) = prefix(c.tag()) {
            all.entry(p).or_default().tags += 1;
        }
    }
    for (p, words) in &doc.settings().letter_words {
        all.entry(p.clone()).or_default().words = Some(words.to_string());
    }
    all.into_iter().map(|(p, l)| (p.to_string(), l)).collect()
}

/// What each type letter of the project stands for ([`table`]).
pub fn in_use(doc: &Document) -> BTreeMap<String, Option<String>> {
    table(doc).into_iter().map(|(p, l)| (p, l.words)).collect()
}

// ---------------------------------------------------------------- tagsettings

/// The `tagsettings` prefix key of busbars, which have no symbol.
pub const BUSBAR_KEY: &str = "busbar";

/// The `tagsettings` prefix key of cables, which have no symbol.
pub const CABLE_KEY: &str = "cable";

/// The prefix of every starter symbol, of a busbar and of a cable, as this project uses it (`-K`).
pub(crate) fn prefixes(doc: &ecad_model::Document) -> BTreeMap<String, String> {
    crate::symbols::catalogue::STARTERS
        .iter()
        // Junctions and continuations have no tag.
        .filter(|s| s.kind != crate::symbols::Kind::Tagless)
        .map(|s| (s.key.to_string(), format!("-{}", crate::devices::prefix_for(doc, s))))
        .chain(
            [(BUSBAR_KEY, crate::devices::tags::busbar_prefix(doc)), (CABLE_KEY, crate::devices::tags::cable_prefix(doc))]
                .map(|(k, p)| (k.to_string(), format!("-{p}"))),
        )
        .collect()
}
