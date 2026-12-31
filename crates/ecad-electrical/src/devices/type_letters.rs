//! What a type letter stands for in the project's own words: `K` is `Contactors and relays`. A type letter is a tag prefix.
//! The words are a project setting, typed in Settings ▸ Text and tags or with a symbol in the Library, and the Device
//! browser heads its groups with them.

use std::collections::BTreeMap;

use ecad_model::naming::prefix::{LetterText, TagPrefix};
use ecad_model::{Document, Op, ProjectSettings};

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

/// A type letter of a project.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TypeLetter {
    /// What it stands for, when somebody typed it.
    pub words: Option<String>,
    /// The symbols of the program that give it, by their keys.
    pub symbols: Vec<String>,
    /// Whether a symbol gives it, one of the project's own too: it is in the list whatever is typed.
    pub given: bool,
    /// How many tags of devices and cables have it.
    pub tags: usize,
}

/// Every type letter of the project: those its symbols give, those of its devices' tags, and those with words. Reads every
/// device and cable: ask when they are about to be shown.
pub fn table(doc: &Document) -> BTreeMap<String, TypeLetter> {
    let mut all: BTreeMap<TagPrefix, TypeLetter> = BTreeMap::new();
    for (key, p) in crate::devices::commands::devices::prefixes(doc) {
        let Some(p) = TagPrefix::typed(&p) else { continue };
        let l = all.entry(p).or_default();
        l.given = true;
        l.symbols.push(key);
    }
    for p in crate::symbols::project::project_symbols(doc).iter().filter_map(|v| v.def.defaults.prefix.as_ref()) {
        if let Some(p) = TagPrefix::typed(p.as_ref()) {
            all.entry(p).or_default().given = true;
        }
    }
    let tags = doc.devices().values().filter_map(|d| d.tag()).chain(doc.cables().values().filter_map(|c| c.tag()));
    for (p, _) in tags.filter_map(ecad_model::naming::tag::parse) {
        if let Some(p) = TagPrefix::typed(&p) {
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
