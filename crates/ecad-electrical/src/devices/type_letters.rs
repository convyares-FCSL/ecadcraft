//! What a type letter stands for in the project's own words: `K` is `Contactors and relays`. A type letter is a tag prefix.
//! The words are a project setting, typed in Settings ▸ Tags and numbering or with a symbol in the Library, and the Device
//! browser heads its groups with them.

use std::collections::{BTreeMap, BTreeSet};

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

/// Every type letter of the project with what it stands for: those its symbols give, those of its devices' tags, and those
/// with words. Reads every device: ask when they are about to be shown.
pub fn in_use(doc: &Document) -> BTreeMap<String, Option<String>> {
    let symbols = crate::devices::commands::devices::prefixes(doc).into_values();
    let own = crate::symbols::project::project_symbols(doc);
    let own = own.iter().filter_map(|v| v.def.defaults.prefix.as_ref().map(ToString::to_string));
    let tags = doc.devices().values().filter_map(|d| ecad_model::naming::tag::parse(d.tag()?).map(|(p, _)| p));
    let letters: BTreeSet<TagPrefix> = symbols.chain(own).chain(tags).filter_map(|p| TagPrefix::typed(&p)).collect();
    let typed = &doc.settings().letter_words;
    let all: BTreeSet<&TagPrefix> = letters.iter().chain(typed.keys()).collect();
    all.into_iter().map(|l| (l.to_string(), typed.get(l).map(ToString::to_string))).collect()
}
