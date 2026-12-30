//! A check's sentence as data: an English template with `{name}` placeholders, and what each stands for.
//!
//! A **sentence** is what a Checks row says of its own (`-X10's halves differ: …`, `+CP1's heat loss is 12 W;
//! its capacity is 9 W at 40 °C`). Its template is English written once, with a `{name}` where a value goes; the values are kept
//! beside it, typed by what they are: a name the author wrote (a tag, a net, a wire: never translated), a number,
//! or a catalog word (`open`, translated when shown). Nothing here is stored in the `.ecadproj`: a sentence is built
//! when the check is, and rendered when shown.
//!
//! The template is also the catalog key: a `checks.which.*` message whose English is the same text with the same
//! placeholders carries the other languages, and the app renders the sentence through it. CSV, the agent and refusals
//! have no language: they show the English ([`Display`](std::fmt::Display)).
//!
//! A row that names only a subject (a net, a wire, a point) has no sentence to translate: it is
//! [`Sentence::subject`], and renders as that name in every language.
//!
//! Not in a sentence: a value that is a sentence of its own (build two), and English in a value (a word goes in as
//! [`Fill::Word`], so it is translated).

use std::fmt;
use std::sync::Arc;

use ecad_model::objects::checks::About;

use super::counted::Counted;

/// The template of a row that only names its subject.
const SUBJECT: &str = "{subject}";
/// The fact of a row whose figure is worked out from only the loads whose current is known: known in full, the same
/// figure is another finding.
pub(crate) const KNOWN_LOADS_ONLY: &str = "known loads only";
/// The name of a value no template shows ([`Sentence::also`]).
const UNSAID: &str = "unsaid";
/// The name of the things a row counts ([`Sentence::counting`]), which no template shows.
const COUNTED: &str = "counted";

/// What a placeholder stands for.
#[derive(Debug, Clone, PartialEq)]
pub enum Fill {
    /// Text the author wrote or Core derived from names (a tag, a net, a wire, a place): shown as it is.
    Text(String),
    /// The name or the place of objects (`-K1`, `Rail 2`, `/3.D5`), with their ids where the row's own object is not the
    /// one named: a finding is known by the ids, never by the name ([`Fill::own`], [`Fill::name`]).
    Name(Box<Fill>, Vec<About>),
    /// A number with at most `decimals` decimals, trailing zeros dropped.
    Number(f64, u32),
    /// An English word the catalog translates when shown (`open`, `Motor circuit breaker`).
    Word(&'static str),
    /// Catalog words listed with commas (`heat loss, boost`), each translated when shown.
    Words(Vec<&'static str>),
    /// A phrase that is a sentence of its own (`Rail 2`), translated by its own message when shown.
    Said(Box<Sentence>),
    /// Sentences of their own listed with commas (`-A1 channel 2, -A2 channel 3`), each translated when shown.
    Saids(Vec<Sentence>),
    /// What a row that counts over the project counts: never shown, and no part of what makes the finding the same.
    Counted(Counted),
}

/// The language a sentence is shown in: how its catalog words and its nested sentences read.
pub trait Tongue {
    /// Catalog word `english` in this language.
    fn word(&self, english: &str) -> String;
    /// `sentence` in this language.
    fn said(&self, sentence: &Sentence) -> String;
}

/// English: the words and sentences as written (CSV, the agent, refusals).
pub struct English;

impl Tongue for English {
    fn word(&self, english: &str) -> String {
        english.to_string()
    }
    fn said(&self, sentence: &Sentence) -> String {
        sentence.english()
    }
}

impl From<String> for Fill {
    fn from(s: String) -> Self {
        Fill::Text(s)
    }
}

impl From<&str> for Fill {
    fn from(s: &str) -> Self {
        Fill::Text(s.to_string())
    }
}

impl From<usize> for Fill {
    fn from(n: usize) -> Self {
        Fill::Number(n as f64, 0)
    }
}

impl From<f64> for Fill {
    fn from(v: f64) -> Self {
        Fill::number(v)
    }
}

impl From<u8> for Fill {
    fn from(n: u8) -> Self {
        Fill::Number(f64::from(n), 0)
    }
}

impl From<u16> for Fill {
    fn from(n: u16) -> Self {
        Fill::Number(f64::from(n), 0)
    }
}

impl From<u64> for Fill {
    fn from(n: u64) -> Self {
        Fill::Number(n as f64, 0)
    }
}

impl From<u32> for Fill {
    fn from(n: u32) -> Self {
        Fill::Number(f64::from(n), 0)
    }
}

impl From<Sentence> for Fill {
    fn from(s: Sentence) -> Self {
        Fill::Said(Box::new(s))
    }
}

impl Fill {
    /// The name of what the row is about, or a place: no part of what makes the finding the same.
    pub fn own(text: impl Into<Fill>) -> Self {
        Fill::Name(Box::new(text.into()), Vec::new())
    }

    /// `text`, naming the object `of`.
    pub fn name(of: About, text: impl Into<Fill>) -> Self {
        Fill::Name(Box::new(text.into()), vec![of])
    }

    /// `text`, naming the objects `of`; with none of them known, the text is what tells the row apart.
    pub fn names(of: impl IntoIterator<Item = About>, text: impl Into<Fill>) -> Self {
        let of: Vec<About> = of.into_iter().collect();
        if of.is_empty() { text.into() } else { Fill::Name(Box::new(text.into()), of) }
    }

    /// The same objects, shown as `text`.
    #[must_use]
    pub fn shown(self, text: impl Into<Fill>) -> Self {
        match self {
            Fill::Name(_, of) => Fill::names(of, text),
            _ => text.into(),
        }
    }

    /// The objects it names and the facts it states, added to `about` and `facts`.
    fn state(&self, about: &mut Vec<About>, facts: &mut Vec<String>) {
        match self {
            Fill::Name(_, of) => about.extend(of),
            Fill::Said(s) => s.state(about, facts),
            Fill::Saids(ss) => ss.iter().for_each(|s| s.state(about, facts)),
            Fill::Counted(_) => {}
            Fill::Text(_) | Fill::Number(..) | Fill::Word(_) | Fill::Words(_) => facts.push(self.text(&English)),
        }
    }

    /// The objects it names, added to `about`.
    fn names_in(&self, about: &mut Vec<About>) {
        match self {
            Fill::Name(_, of) => about.extend(of),
            Fill::Said(s) => s.names(about),
            Fill::Saids(ss) => ss.iter().for_each(|s| s.names(about)),
            Fill::Text(_) | Fill::Number(..) | Fill::Word(_) | Fill::Words(_) | Fill::Counted(_) => {}
        }
    }

    /// A number shown with up to three decimals.
    pub fn number(v: f64) -> Self {
        Fill::Number(v, 3)
    }

    /// A number shown rounded to two decimals, trailing zeros dropped.
    pub fn rounded(v: f64) -> Self {
        Fill::Number(v, 2)
    }

    /// A number shown with `digits` decimals at most.
    pub fn digits(v: f64, digits: u32) -> Self {
        Fill::Number(v, digits)
    }

    /// Whether its text holds one of `words`.
    fn holds(&self, words: &std::collections::BTreeSet<String>) -> bool {
        match self {
            Fill::Text(t) => words.iter().any(|w| t.contains(w.as_str())),
            Fill::Name(f, _) => f.holds(words),
            Fill::Said(s) => s.holds(words),
            Fill::Saids(ss) => ss.iter().any(|s| s.holds(words)),
            Fill::Number(..) | Fill::Word(_) | Fill::Words(_) | Fill::Counted(_) => false,
        }
    }

    /// The text it is, when it is text or a name.
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Fill::Text(t) => Some(t),
            Fill::Word(w) => Some(w),
            Fill::Name(f, _) => f.as_text(),
            _ => None,
        }
    }

    /// The value as text in `tongue`.
    fn text(&self, tongue: &dyn Tongue) -> String {
        match self {
            Fill::Text(t) => t.clone(),
            Fill::Name(f, _) => f.text(tongue),
            Fill::Number(v, d) => ecad_model::geometry::units::decimal_text(*v, *d),
            Fill::Word(w) => tongue.word(w),
            Fill::Words(ws) => ws.iter().map(|w| tongue.word(w)).collect::<Vec<_>>().join(", "),
            Fill::Counted(_) => String::new(),
            Fill::Said(s) => tongue.said(s),
            Fill::Saids(ss) => ss.iter().map(|s| tongue.said(s)).collect::<Vec<_>>().join(", "),
        }
    }
}

/// A sentence: English template and its values.
///
/// Its values are shared by its copies: the Checks screen copies every row of the project after an edit and compares it
/// with its last copy, and a row no edit touched costs neither its words nor a look at them.
#[derive(Debug, Clone)]
pub struct Sentence {
    template: &'static str,
    values: Arc<Vec<(&'static str, Fill)>>,
}

impl PartialEq for Sentence {
    fn eq(&self, other: &Self) -> bool {
        self.template == other.template && (Arc::ptr_eq(&self.values, &other.values) || self.values == other.values)
    }
}

impl Sentence {
    /// A sentence of `template` (English, with `{name}` placeholders); add each value with [`Sentence::with`].
    pub fn new(template: &'static str) -> Self {
        Sentence { template, values: Arc::default() }
    }

    /// Placeholder `name` stands for `value`.
    #[must_use]
    pub fn with(mut self, name: &'static str, value: impl Into<Fill>) -> Self {
        Arc::make_mut(&mut self.values).push((name, value.into()));
        self
    }

    /// A row that says only one thing (`24V-01`, `-W01 3`, `-M01:PE`): a fact, or a name given as one
    /// ([`Fill::own`]).
    pub fn subject(value: impl Into<Fill>) -> Self {
        Sentence::new(SUBJECT).with("subject", value)
    }

    /// Something the words leave out that tells this row from another of its kind on the same object (which end of a
    /// line), or an id where the words show a name.
    #[must_use]
    pub fn also(self, value: impl Into<Fill>) -> Self {
        self.with(UNSAID, value)
    }

    /// The row counts `of`: it is on each of them.
    #[must_use]
    pub(crate) fn counting(self, of: Counted) -> Self {
        self.with(COUNTED, Fill::Counted(of))
    }

    /// What the row counts, when it counts over the project.
    pub(crate) fn counted(&self) -> Option<&Counted> {
        self.values.iter().find_map(|(_, v)| if let Fill::Counted(c) = v { Some(c) } else { None })
    }

    /// What tells a row from another of its kind that its words do not say ([`Sentence::also`]).
    pub(crate) fn unsaid(&self) -> String {
        self.values.iter().filter(|(n, _)| *n == UNSAID).map(|(_, v)| v.text(&English)).collect::<Vec<_>>().join(" ")
    }

    /// The objects it names and the facts it states, added to `about` and `facts`.
    pub fn state(&self, about: &mut Vec<About>, facts: &mut Vec<String>) {
        self.values.iter().for_each(|(_, v)| v.state(about, facts));
    }

    /// The objects it names, added to `about`.
    pub(crate) fn names(&self, about: &mut Vec<About>) {
        self.values.iter().for_each(|(_, v)| v.names_in(about));
    }

    /// Whether the text of one of its values holds one of `words`.
    pub(crate) fn holds(&self, words: &std::collections::BTreeSet<String>) -> bool {
        self.values.iter().any(|(_, v)| v.holds(words))
    }

    /// No words at all.
    pub fn none() -> Self {
        Sentence::new("")
    }

    /// The English template: the catalog key.
    pub fn template(&self) -> &'static str {
        self.template
    }

    /// The values, by placeholder name.
    pub fn values(&self) -> &[(&'static str, Fill)] {
        &self.values
    }

    /// The whole number placeholder `name` stands for.
    pub(crate) fn number(&self, name: &str) -> Option<u32> {
        self.values.iter().find_map(|(n, v)| match v {
            Fill::Number(x, 0) if *n == name => Some(*x as u32),
            _ => None,
        })
    }

    /// Whether this only names a subject (or says nothing): there is no sentence to translate.
    pub fn is_subject(&self) -> bool {
        self.template == SUBJECT || self.template.is_empty()
    }

    /// Whether there are no words.
    pub fn is_empty(&self) -> bool {
        self.template.is_empty() || (self.is_subject() && self.values.first().is_some_and(|(_, v)| v.as_text() == Some("")))
    }

    /// The sentence with `template` (the same sentence in another language: same placeholders), each value filled;
    /// `tongue` gives each [`Fill::Word`] and nested sentence in the language shown. A placeholder `template` lacks is
    /// left out; an unknown one stays.
    pub fn render(&self, template: &str, tongue: &dyn Tongue) -> String {
        let mut out = String::with_capacity(template.len() + 16);
        let mut rest = template;
        while let Some((before, tail)) = rest.split_once('{') {
            out.push_str(before);
            let Some((name, after)) = tail.split_once('}') else {
                out.push('{');
                rest = tail;
                break;
            };
            match self.values.iter().find(|(n, _)| *n == name) {
                Some((_, v)) => out.push_str(&v.text(tongue)),
                None => {
                    out.push('{');
                    out.push_str(name);
                    out.push('}');
                }
            }
            rest = after;
        }
        out.push_str(rest);
        out
    }

    /// The English sentence (CSV, the agent, refusals).
    pub fn english(&self) -> String {
        self.render(self.template, &English)
    }
}

impl fmt::Display for Sentence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.english())
    }
}

/// The names of the `{placeholders}` in `template`, in order.
pub fn placeholders(template: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = template;
    while let Some((_, tail)) = rest.split_once('{') {
        let Some((name, after)) = tail.split_once('}') else { break };
        out.push(name);
        rest = after;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_fills_every_value_and_translation_reorders_them() {
        let s = Sentence::new("{tag} runs {a} A of {b} A").with("tag", "-Q1").with("a", Fill::rounded(1.504)).with("b", 2usize);
        assert_eq!(s.english(), "-Q1 runs 1.5 A of 2 A");
        assert_eq!(s.render("{b} A erlaubt, {tag} hat {a} A", &English), "2 A erlaubt, -Q1 hat 1.5 A");
    }

    #[test]
    fn a_word_is_translated_and_a_name_is_not() {
        let s = Sentence::new("{tag} is {state}").with("tag", "open").with("state", Fill::Word("open"));
        struct Angle;
        impl Tongue for Angle {
            fn word(&self, english: &str) -> String {
                format!("<{english}>")
            }
            fn said(&self, sentence: &Sentence) -> String {
                sentence.english()
            }
        }
        assert_eq!(s.render(s.template(), &Angle), "open is <open>");
        let nested = Sentence::new("on {run}").with("run", Sentence::new("Rail {n}").with("n", 2usize));
        assert_eq!(nested.english(), "on Rail 2");
    }

    #[test]
    fn a_subject_reads_as_its_name() {
        assert_eq!(Sentence::subject("24V-01").to_string(), "24V-01");
        assert!(Sentence::subject("24V-01").is_subject());
        assert!(Sentence::none().is_empty());
    }
}
