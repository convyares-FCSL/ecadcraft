//! The word that picks **Custom** in a list of types, and the lists that offer it. What it does is in [`super::custom`].

use ecad_model::registry::styles::Catalogue;

/// The word that picks it where a type's name is typed (any case).
pub const WORD: &str = "custom";

/// Whether `text` picks **Custom**.
pub fn is_word(text: &str) -> bool {
    text.trim().eq_ignore_ascii_case(WORD)
}

/// The catalogues whose lists offer **Custom**.
pub(crate) static CATALOGUES: [&Catalogue; 3] = [&super::cable::CATALOGUE, &super::wire::CATALOGUE, &super::gland::CATALOGUE];

/// Whether the lists of `cat` offer **Custom**.
pub fn offered(cat: &Catalogue) -> bool {
    CATALOGUES.iter().any(|c| c.catalogue == cat.catalogue)
}
