//! A check's sentence is data (`ecad_electrical::checks::Sentence`): its English template is the key of a message
//! with the same `{placeholders}` in French and German, and it reads through that message when shown.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use ecad_app::text;
use ecad_electrical::checks::{Fill, Sentence, placeholders};

/// The `.rs` files of `dir`, recursively.
fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            sources(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// The string literal at the start of `rest` (after spaces and line ends), unescaped; `None` when `rest` does not start with one.
fn literal(rest: &str) -> Option<String> {
    let rest = rest.trim_start().strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = rest.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'u' => {
                    let hex: String = chars.by_ref().skip(1).take_while(|c| *c != '}').collect();
                    out.push(char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?);
                }
                '"' => out.push('"'),
                '\'' => out.push('\''),
                '\\' => out.push('\\'),
                'n' => out.push('\n'),
                _ => return None,
            },
            c => out.push(c),
        }
    }
    None
}

/// Every `{marker}"literal"` in Core's sources and those that draw its pages: (the literal, its file). A marker not followed by a literal is a failure:
/// a template is written where it is used, so a scan finds it.
fn literals_after(marker: &str) -> Vec<(String, String)> {
    let mut files = Vec::new();
    for of in ["../ecad-electrical/src", "../ecad-simulation/src", "../ecad-engine/src"] {
        sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join(of), &mut files);
    }
    let mut out = Vec::new();
    for f in files {
        // The type's own file shows how it is used.
        if f.file_name().is_some_and(|n| n == "sentence.rs") {
            continue;
        }
        let text = std::fs::read_to_string(&f).unwrap();
        // Unit tests inside a source file are not messages.
        let text = text.split("#[cfg(test)]").next().unwrap_or_default();
        for (at, _) in text.match_indices(marker) {
            let rest = &text[at + marker.len()..];
            // A word that comes from a function (`side.words()`, `aspect.word()`) is not a literal here: the screen
            // guard in `languages.rs` reads it in each language.
            let Some(lit) = literal(rest) else { continue };
            out.push((lit, f.file_name().unwrap().to_string_lossy().to_string()));
        }
    }
    out
}

fn names(t: &str) -> BTreeSet<String> {
    placeholders(t).into_iter().map(str::to_string).collect()
}

/// Every sentence Core builds has a message: its English template carried by one message, and its French and German
/// with the same placeholders.
#[test]
fn every_sentence_template_has_a_message_with_the_same_placeholders_in_french_and_german() {
    let (fr, de) = (text::messages("fr"), text::messages("de"));
    let find = |all: &[(&'static str, &'static str)], id: &str| all.iter().find(|(i, _)| *i == id).map(|(_, t)| *t);
    let mut problems = Vec::new();
    let templates = literals_after("Sentence::new(");
    assert!(templates.len() > 150, "the scan finds the templates ({} found)", templates.len());
    for (t, file) in templates.into_iter().filter(|(t, _)| !t.is_empty() && t != "{subject}") {
        let Some(id) = text::template_id(&t) else {
            problems.push(format!("{file}: no message with the English {t:?}"));
            continue;
        };
        for (language, all) in [("fr", &fr), ("de", &de)] {
            match find(all, id) {
                None => problems.push(format!("{file}: {id} has no {language} text ({t:?})")),
                Some(x) if names(x) != names(&t) => {
                    problems.push(format!("{file}: {id} in {language} has the placeholders {:?}, English {:?}", names(x), names(&t)))
                }
                Some(_) => {}
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

/// Every catalog word a sentence names by a literal, or a page says by one, is a message in French and German.
#[test]
fn every_word_a_sentence_names_is_a_message_in_french_and_german() {
    let (fr, de) = (text::messages("fr"), text::messages("de"));
    let mut problems = Vec::new();
    let words = literals_after("Fill::Word(").into_iter().chain(literals_after(".say("));
    for (w, file) in words {
        match text::id_of(&w) {
            None => problems.push(format!("{file}: no message with the English {w:?}")),
            Some(id) => {
                for (language, all) in [("fr", &fr), ("de", &de)] {
                    if !all.iter().any(|(i, _)| *i == id) {
                        problems.push(format!("{file}: {id} has no {language} text ({w:?})"));
                    }
                }
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

/// A sentence shows in the language chosen through its message, with its names kept, its words and nested sentences
/// translated and its numbers as they are; in English, and for a row that only names its subject, as written.
#[test]
fn a_sentence_reads_through_its_message_in_the_language_shown() {
    let s = Sentence::new("{tag} has no rating").with("tag", "-Q1");
    assert_eq!(text::said(&s), "-Q1 has no rating");
    let fr = text::scope("fr", || text::said(&s));
    let de = text::scope("de", || text::said(&s));
    assert!(fr.contains("-Q1") && de.contains("-Q1"), "the tag is kept: {fr} / {de}");
    assert!(fr != "-Q1 has no rating" && de != "-Q1 has no rating" && fr != de, "{fr} / {de}");
    // A word and a nested sentence are translated; a name is not.
    let on = Sentence::new("{run} on {code}").with("run", Sentence::new("Rail {n}").with("n", 2usize)).with("code", "+CP1");
    assert_eq!(text::said(&on), "Rail 2 on +CP1");
    let de_on = text::scope("de", || text::said(&on));
    assert!(de_on.contains("Tragschiene 2") && de_on.contains("+CP1"), "{de_on}");
    let off = Sentence::new("{tag} is off {face} by {past}").with("tag", "-F1").with("face", Fill::Word("the door")).with("past", "3 mm");
    let fr_off = text::scope("fr", || text::said(&off));
    assert!(fr_off.contains("la porte") && fr_off.contains("-F1") && fr_off.contains("3 mm"), "{fr_off}");
    // A name alone is the same in every language.
    let net = Sentence::subject("24V-01");
    assert_eq!(text::scope("de", || text::said(&net)), "24V-01");
}

/// The library's own names (each built-in symbol, each family of the tree) and the contact words (`NO`, `NC`, `CO`)
/// are messages in French and German, so the browser, the search and the references table read them in the language
/// shown.
#[test]
fn library_names_and_contact_words_are_messages_in_french_and_german() {
    let (fr, de) = (text::messages("fr"), text::messages("de"));
    let mut names: Vec<String> = ecad_electrical::symbols::catalogue::STARTERS.iter().map(|s| s.name.to_string()).collect();
    names.extend(ecad_app::library::browser::FAMILIES.iter().map(|(_, n)| n.to_string()));
    names.extend(["NO", "NC", "CO"].map(String::from));
    let mut problems = Vec::new();
    for n in names {
        match text::id_of(&n) {
            None => problems.push(format!("no message with the English {n:?}")),
            Some(id) => {
                for (language, all) in [("fr", &fr), ("de", &de)] {
                    if !all.iter().any(|(i, _)| *i == id) {
                        problems.push(format!("{id} has no {language} text ({n:?})"));
                    }
                }
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

/// A Properties row that summarises (a net's wires, points and pages; a wire's potential from a continuation; a
/// contact table taken from the project) says so as a sentence, so the summary reads in the language shown from the
/// same data as the English, and the English the row stores is what an edit writes back.
#[test]
fn properties_summaries_read_in_the_language_shown() {
    let tmp = tempfile::Builder::new().prefix("ecad-props-said-").tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    let path = crate::checks::ui::demo_file(&dir);
    let mut h = crate::canvas::mouse::harness_with(None);
    h.state_mut().close_project();
    h.run_steps(2);
    h.state_mut().open_project(&path).unwrap();
    h.run_steps(2);
    let d = crate::canvas::mouse::doc(&mut h);
    let mut seen = 0;
    for w in d.wires().keys() {
        let section = ecad_electrical::properties::wire_section(&d, *w);
        let Some(net) = section.rows.iter().find(|r| r.key == "net") else { continue };
        let said = net.said(&net.value).expect("the net row says what its value is");
        assert_eq!(said.english(), net.value);
        let (fr, de) = (text::scope("fr", || text::said(said)), text::scope("de", || text::said(said)));
        assert!(fr != net.value && de != net.value && fr != de, "{} / {fr} / {de}", net.value);
        assert!(!fr.contains("wire") && !fr.contains("connection point") && !de.contains("wire") && !de.contains("connection point"), "{fr} / {de}");
        seen += 1;
    }
    assert!(seen > 0, "the demo has nets");
}
