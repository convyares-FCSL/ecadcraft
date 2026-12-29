//! The built-in reference arrows: what each draws, where its two points are and where its three texts stand, read from the
//! data file `defaults/arrow_symbols.json`. One is a symbol as any other: it is copied and edited in the symbol builder.
//!
//! In a symbol's frame an arrow points down: point `1`, the tail, is at the origin and `2`, the tip, below it, as in
//! [`crate::continuations::check_arrow_definition`].

use std::collections::BTreeMap;
use std::sync::OnceLock;

use ecad_model::{ConnectionPointDef, Primitive, TextSlot};
use serde::Deserialize;

/// One arrow as the data file has it.
#[derive(Debug, Clone, Default, Deserialize)]
pub(super) struct Drawn {
    pub graphics: Vec<Primitive>,
    pub connection_points: Vec<ConnectionPointDef>,
    pub texts: Vec<TextSlot>,
}

/// The built-in arrow of key `word`; one with nothing in it for a key the file does not have.
pub(super) fn drawn(word: &str) -> Drawn {
    static READ: OnceLock<BTreeMap<String, Drawn>> = OnceLock::new();
    READ.get_or_init(|| serde_json::from_str(include_str!("../../defaults/arrow_symbols.json")).unwrap_or_default())
        .get(word)
        .cloned()
        .unwrap_or_default()
}

/// The text slots of the built-in open arrow: where a text stands on an arrow whose symbol has no slot for it.
pub(crate) fn arrow_texts() -> &'static [TextSlot] {
    static READ: OnceLock<Vec<TextSlot>> = OnceLock::new();
    READ.get_or_init(|| drawn(ecad_model::Word::word(super::StarterKey::Continuation)).texts)
}

#[cfg(test)]
mod tests {
    use crate::symbols::StarterKey;
    use crate::symbols::catalogue::STARTERS;

    #[test]
    fn every_built_in_arrow_is_in_the_file_with_its_three_texts() {
        let arrows: Vec<StarterKey> = STARTERS.iter().map(|s| s.key).filter(|k| k.is_continuation()).collect();
        assert_eq!(arrows.len(), 3);
        for k in arrows {
            let d = super::drawn(ecad_model::Word::word(k));
            assert!(!d.graphics.is_empty() && d.connection_points.len() == 2 && d.texts.len() == 3, "{k}: {d:?}");
        }
    }
}
