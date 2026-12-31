//! A choice in Settings shows its words, never the word that is stored, in each language.

use ecad_app::settings::standards_list::choice_shown;
use ecad_model::registry::Kind;

#[test]
fn a_choice_never_shows_the_word_that_is_stored() {
    let mut bare = Vec::new();
    for language in ["en", "fr", "de"] {
        ecad_app::text::scope(language, || {
            for e in ecad_drawing_style::REGISTRY.entries() {
                let words = match e.kind {
                    Kind::Choice(words) => words,
                    Kind::Flag => ecad_model::naming::words::FLAG_WORDS,
                    _ => continue,
                };
                for w in words {
                    let shown = choice_shown(e, w);
                    // A stored word is written small; what a person reads starts as a sentence does.
                    if shown.is_empty() || shown.starts_with(|c: char| c.is_lowercase()) {
                        bare.push(format!("{language} {} {w}: {shown}", e.key));
                    }
                }
            }
        });
    }
    assert!(bare.is_empty(), "{}", bare.join("\n"));
}
