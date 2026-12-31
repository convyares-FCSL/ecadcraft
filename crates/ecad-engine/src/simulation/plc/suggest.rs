//! Which variable of a PLC a channel of the drawing is likely to be, by its words.
//!
//! # Semantics
//! - The text of the channel is compared with a variable's own name, which is what stands after its last dot. Both are split into words at
//!   whatever is no letter or digit, between letters and digits, and before a capital: `diPumpRuns2` is di, pump, runs, 2. Capitals do not
//!   count.
//! - The usual beginnings of a name (`di`, `do`, `ai`, `ao`, `b`, `i`, `r`, `x`) are left out as long as a word is left after them.
//! - **The score** is twice the sum of what the pairs of words count, over the number of words in both: 1 when all are the same. Each word is
//!   in one pair at most. Two that are the same count 1; two where one begins with the other, and has three letters or more, count 0.75.
//!   Where both have numbers and none of them is the same the score is 0: pump 1 is not pump 2.
//! - **One is suggested** when its score is [`LEAST`] or more, and [`AHEAD`] or more over that of the next. Otherwise none is.
//! - Left out are variables of a type that does not fit, constants, for an input those that can only be read, those another channel has, and names that begin as the other direction does:
//!   `do` and `ao` for an input of the PLC, `di` and `ai` for an output.
//! - A variable that would be suggested for two channels is suggested for the one with the higher score, and for none when they are alike.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use ecad_plc_link::plc::{Variable, VariableKind};

use super::channels::{Direction, PlcChannel, can_go, key};

/// The least score of a suggestion.
pub const LEAST: f64 = 0.6;
/// How far it is ahead of the next, at least.
pub const AHEAD: f64 = 0.15;

/// The usual beginnings of a name.
const BEGINNINGS: [&str; 8] = ["di", "do", "ai", "ao", "b", "i", "r", "x"];
/// What one word that begins with another counts, and the letters that takes.
const BEGINS_ALIKE: f64 = 0.75;
const ENOUGH_LETTERS: usize = 3;

/// A variable that a channel is likely to be. A person takes it or leaves it.
#[derive(Debug, Clone, PartialEq)]
pub struct Suggestion {
    pub variable: String,
    /// Up to 1.
    pub score: f64,
}

/// The variables that can be suggested, by the words of their names.
#[derive(Debug, Default)]
pub(super) struct Vocabulary {
    names: Vec<Entry>,
    /// The places in `names` of those with a word that begins so.
    with: HashMap<String, Vec<usize>>,
}

/// What the beginning of a name says of the way its value goes, beside that of a channel.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Goes {
    Alike,
    Against,
    #[default]
    NotSaid,
}

/// How like a channel a variable is.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Likeness {
    pub(super) goes: Goes,
    pub(super) score: f64,
}

#[derive(Debug)]
struct Entry {
    /// Its place in the list of the PLC.
    variable: usize,
    words: Vec<String>,
    /// The way its beginning says it goes.
    says: Option<Direction>,
}

impl Vocabulary {
    pub(super) fn of(list: &[Variable]) -> Vocabulary {
        let mut out = Vocabulary::default();
        for (variable, of) in list.iter().enumerate().filter(|(_, v)| !v.constant && matches!(v.kind, VariableKind::Usable(_))) {
            let mut words = words(own_name(&of.name));
            let says = words.first().and_then(|first| match first.as_str() {
                "di" | "ai" => Some(Direction::ToPlc),
                "do" | "ao" => Some(Direction::FromPlc),
                _ => None,
            });
            let begins = words.iter().take(words.len().saturating_sub(1)).take_while(|word| BEGINNINGS.contains(&word.as_str())).count();
            words.drain(..begins);
            let starts: BTreeSet<&str> = words.iter().filter_map(|word| start(word)).collect();
            for start in starts {
                out.with.entry(start.to_owned()).or_default().push(out.names.len());
            }
            out.names.push(Entry { variable, words, says });
        }
        out
    }

    /// How like `channel` each variable is, by its place in the list of the PLC.
    pub(super) fn likeness(&self, channel: &PlcChannel) -> HashMap<usize, Likeness> {
        let said = channel.text.as_deref().map(words).unwrap_or_default();
        let of = |entry: &Entry| {
            let goes = entry.says.map_or(Goes::NotSaid, |says| if says == channel.direction { Goes::Alike } else { Goes::Against });
            (entry.variable, Likeness { goes, score: score(&said, &entry.words) })
        };
        self.names.iter().map(of).collect()
    }

    /// The variable `channel` is likely to be, by its place in `list`, which this was made of.
    fn likeliest(&self, channel: &PlcChannel, list: &[Variable], taken: &BTreeSet<String>) -> Option<(usize, f64)> {
        let said = words(channel.text.as_deref()?);
        let near: BTreeSet<usize> = said.iter().filter_map(|word| self.with.get(start(word)?)).flatten().copied().collect();
        let scored = near.into_iter().filter_map(|at| {
            let entry = self.names.get(at)?;
            let of = list.get(entry.variable)?;
            let fits = matches!(of.kind, VariableKind::Usable(kind) if channel.kinds().contains(&kind));
            let is_free =
                fits && can_go(of, channel.direction) && entry.says.is_none_or(|says| says == channel.direction) && !taken.contains(&key(&of.name));
            is_free.then(|| (entry.variable, score(&said, &entry.words)))
        });
        let mut scored: Vec<(usize, f64)> = scored.collect();
        scored.sort_by(|a, b| b.1.total_cmp(&a.1));
        let (best, score) = scored.first().copied()?;
        let next = scored.get(1).map_or(0.0, |(_, score)| *score);
        (score >= LEAST && score - next >= AHEAD).then_some((best, score))
    }

    /// For each of `channels` what is suggested, if it is one that `wants` a name. `list` is what this was made of.
    pub(super) fn suggest(&self, channels: &[PlcChannel], list: &[Variable], wants: impl Fn(usize) -> bool) -> Vec<Option<Suggestion>> {
        let taken = channels.iter().enumerate().filter(|(place, _)| !wants(*place)).filter_map(|(_, c)| c.variable.as_deref().map(key)).collect();
        let found: Vec<Option<(usize, f64)>> =
            (channels.iter().enumerate()).map(|(place, channel)| wants(place).then(|| self.likeliest(channel, list, &taken)).flatten()).collect();
        let mut scores: BTreeMap<usize, Vec<f64>> = BTreeMap::new();
        found.iter().flatten().for_each(|(variable, score)| scores.entry(*variable).or_default().push(*score));
        let is_ahead =
            |variable: usize, score: f64| scores.get(&variable).is_some_and(|all| all.iter().filter(|other| **other >= score).count() == 1);
        let named = |(variable, score): (usize, f64)| {
            let of = list.get(variable).filter(|_| is_ahead(variable, score))?;
            Some(Suggestion { variable: of.name.clone(), score })
        };
        found.into_iter().map(|one| one.and_then(named)).collect()
    }
}

/// What stands after the last dot.
fn own_name(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

/// The words of `text`, in small letters.
fn words(text: &str) -> Vec<String> {
    let all: Vec<char> = text.chars().collect();
    let mut out: Vec<String> = Vec::new();
    let mut before: Option<char> = None;
    for (at, now) in all.iter().copied().enumerate() {
        if !now.is_alphanumeric() {
            before = None;
            continue;
        }
        let begins = before.is_none_or(|before| {
            // The last capital of several belongs to the word after it: `DIPump` is DI, Pump.
            let of_next = before.is_uppercase() && now.is_uppercase() && all.get(at + 1).is_some_and(|next| next.is_lowercase());
            before.is_numeric() != now.is_numeric() || (before.is_lowercase() && now.is_uppercase()) || of_next
        });
        if begins {
            out.push(String::new());
        }
        if let Some(word) = out.last_mut() {
            word.extend(now.to_lowercase());
        }
        before = Some(now);
    }
    out
}

fn is_number(word: &str) -> bool {
    word.starts_with(char::is_numeric)
}

/// What two words have in common that can be a pair: their first letters. `None`: a number alone says nothing.
fn start(word: &str) -> Option<&str> {
    let end = word.char_indices().nth(ENOUGH_LETTERS).map_or(word.len(), |(at, _)| at);
    if is_number(word) { None } else { word.get(..end) }
}

fn begin_alike(a: &str, b: &str) -> bool {
    let has_enough = |word: &str| !is_number(word) && word.chars().count() >= ENOUGH_LETTERS;
    (has_enough(a) && b.starts_with(a)) || (has_enough(b) && a.starts_with(b))
}

fn score(said: &[String], name: &[String]) -> f64 {
    let numbers = |words: &[String]| words.iter().filter(|word| is_number(word)).cloned().collect::<BTreeSet<String>>();
    let (ours, theirs) = (numbers(said), numbers(name));
    if !ours.is_empty() && !theirs.is_empty() && ours.is_disjoint(&theirs) {
        return 0.0;
    }
    let mut left: Vec<&String> = name.iter().collect();
    let mut unpaired = Vec::new();
    let mut sum = 0.0;
    for word in said {
        if let Some(same) = left.iter().position(|other| *other == word) {
            left.remove(same);
            sum += 1.0;
        } else {
            unpaired.push(word);
        }
    }
    for word in unpaired {
        if let Some(alike) = left.iter().position(|other| begin_alike(word, other)) {
            left.remove(alike);
            sum += BEGINS_ALIKE;
        }
    }
    let count = said.len() + name.len();
    if count == 0 { 0.0 } else { 2.0 * sum / count as f64 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_split_at_capitals_digits_and_what_is_no_letter() {
        let cases: [(&str, &[&str]); 6] = [
            ("diPumpRuns2", &["di", "pump", "runs", "2"]),
            ("DIPump_on", &["di", "pump", "on"]),
            ("Motor breaker -Q11 on", &["motor", "breaker", "q", "11", "on"]),
            ("aValve[3]", &["a", "valve", "3"]),
            ("Überdruck", &["überdruck"]),
            (" . ", &[]),
        ];
        for (text, expected) in cases {
            assert_eq!(words(text), expected, "{text}");
        }
    }

    #[test]
    fn the_score_is_the_share_of_the_words_that_pair() {
        let of = |a: &str, b: &str| (score(&words(a), &words(b)) * 1000.0).round() / 1000.0;
        for (text, name, expected) in [
            ("Pump on", "PumpOn", 1.0),
            ("Pump runs", "PumpOn", 0.5),
            ("Motor breaker on", "BreakerOn", 0.8),
            ("Auto selected", "Auto", 0.667),
            ("Temperature", "TempRaw", 0.5),
            ("Pump 1 on", "Pump2On", 0.0),
            ("Pump 1 on", "PumpOn", 0.8),
            ("Fault", "", 0.0),
        ] {
            assert_eq!(of(text, name), expected, "{text} and {name}");
        }
    }
}
