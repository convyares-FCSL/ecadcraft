//! Revisions and versions as data: the typed [`Rev`], the project's [`RevScheme`] that
//! says which revs exist and what comes next, and [`PointName`], the key of a named point.
//!
//! # Semantics
//! - A [`RevScheme`] is one to four [`RevStage`]s in order, each numbers (`P01`, `P02` …) or letters
//!   (`A`, `B` …, optionally `–` first, with letters to skip). The default is one stage of numbers from 1.
//! - A [`Rev`] is a stage and a place in it: the number itself, or the letter's place in the run (0 is `–`).
//!   It carries no text; [`RevScheme::show`] spells it (`B`, `P03`) and [`RevScheme::parse`] reads
//!   typed text back, refusing what the scheme does not have and saying why.
//! - Letters run on past `Z` as `AA`, `AB` … (as spreadsheet columns, at most three letters), every letter
//!   taken from the stage's run, so a skipped letter never appears.
//! - [`RevScheme::next`] is the only place the successor of a rev is worked out. A revision moves to the
//!   next stage only when that is asked for at its issue; stages only move forward.
//! - A named point is a [`PointName`]: a user's version (`B`) or an issued revision (`B`), told
//!   apart by the variant, never by spelling. The two kinds never share a name.
//! - Order and equality compare stage, then place. A project's scheme cannot change once anything is
//!   issued, so every rev of a project is read with the one scheme.
//!
//! This module excludes where revisions are stored ([`crate::Project`]) and the commands.

use serde::{Deserialize, Serialize};

use crate::naming::text::Text;

/// Most characters of a version's name.
pub const MAX_VERSION_NAME: usize = 100;
/// Most characters of a stage's prefix.
pub(crate) const MAX_PREFIX: usize = 4;
/// Most letters of a letter rev (`ZZZ`).
const MAX_LETTERS: usize = 3;
/// Most stages of a scheme.
pub const MAX_STAGES: usize = 4;
/// Most digits a numbered stage pads to.
pub const MAX_WIDTH: u8 = 8;
/// The en dash that spells the first issue of a letter stage that starts with one.
pub const DASH: &str = "\u{2013}";

/// A user's version name.
pub type VersionName = Text<MAX_VERSION_NAME>;
/// The text before a stage's revs (`P` in `P01`).
pub type RevPrefix = Text<MAX_PREFIX>;

/// A rev: a stage of the project's [`RevScheme`] (from 0) and a place in it: the number, or the
/// letter's place in the stage's run (1 is the first letter, 0 the `–` of a stage that starts with one).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rev {
    pub stage: u8,
    pub n: u32,
}

/// The revs a project has and what follows each: its stages, in order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RevScheme {
    #[schemars(with = "Vec<StageWords>")]
    pub stages: Vec<RevStage>,
}

/// One stage of a scheme: the text before each rev and how the revs run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "StageWords", into = "StageWords")]
pub struct RevStage {
    pub prefix: Option<RevPrefix>,
    pub kind: RevKind,
}

/// How a stage's revs run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RevKind {
    /// `1`, `2` … or `01`, `02` …: at least `width` digits, from `start`.
    Numbers { width: u8, start: u32 },
    /// `A`, `B` … `Z`, `AA` …; `–` first when `dash_first`; the letters in `skip` never used.
    Letters { dash_first: bool, skip: LetterSet },
}

/// Why a revision scheme or one of its stages is refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RevSchemeError {
    #[error("\"{0}\" is not a capital letter A to Z")]
    NotALetter(char),
    #[error("a numbers stage has no dash_first or skip")]
    LetterFieldOnNumbers,
    #[error("a letters stage has no width or start")]
    NumberFieldOnLetters,
    #[error("a numbers stage has 1 to {MAX_WIDTH} digits, not {0}")]
    Width(u8),
    #[error("a letters stage keeps at least two letters")]
    TooFewLetters,
    #[error("a revision scheme has 1 to {MAX_STAGES} stages, not {0}")]
    StageCount(usize),
    #[error("stages {0} and {1} could spell the same rev: give them different prefixes")]
    SameRev(usize, usize),
}

/// A set of the capital letters `A` to `Z`, written as the letters themselves (`IO`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct LetterSet(u32);

impl LetterSet {
    /// `I` and `O`, which read as `1` and `0` on a print: the letters a new letter stage skips.
    pub const I_O: LetterSet = LetterSet((1 << (b'I' - b'A')) | (1 << (b'O' - b'A')));

    /// The set of the letters in `text` (any order; spaces and commas between them are allowed).
    ///
    /// # Errors
    /// [`RevSchemeError::NotALetter`] for a character that is not a capital letter `A`–`Z`.
    pub fn parse(text: &str) -> Result<LetterSet, RevSchemeError> {
        let mut bits = 0u32;
        for c in text.chars().filter(|c| !matches!(c, ' ' | ',')) {
            if !c.is_ascii_uppercase() {
                return Err(RevSchemeError::NotALetter(c));
            }
            bits |= 1 << (u32::from(c) - u32::from('A'));
        }
        Ok(LetterSet(bits))
    }

    /// Whether `c` is in the set.
    pub fn contains(&self, c: char) -> bool {
        c.is_ascii_uppercase() && self.0 & (1 << (u32::from(c) - u32::from('A'))) != 0
    }

    /// The letters `A`–`Z` not in the set, in order.
    pub fn others(&self) -> Vec<char> {
        ('A'..='Z').filter(|c| !self.contains(*c)).collect()
    }
}

impl std::fmt::Display for LetterSet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        ('A'..='Z').filter(|c| self.contains(*c)).try_for_each(|c| write!(f, "{c}"))
    }
}

impl TryFrom<String> for LetterSet {
    type Error = RevSchemeError;
    fn try_from(text: String) -> Result<Self, RevSchemeError> {
        LetterSet::parse(&text)
    }
}

impl From<LetterSet> for String {
    fn from(s: LetterSet) -> String {
        s.to_string()
    }
}

impl schemars::JsonSchema for LetterSet {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "LetterSet".into()
    }
    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        String::json_schema(generator)
    }
}

/// A stage as it is written: `{"kind": "numbers", "prefix": "P", "width": 2, "start": 1}` or
/// `{"kind": "letters", "dash_first": true, "skip": "IO"}`. Fields of the other kind are refused.
#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct StageWords {
    /// `numbers` or `letters`.
    pub kind: StageKindWord,
    /// The text before each rev (up to 4 characters), or none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefix: Option<RevPrefix>,
    /// Numbers: the digits, at least (1 to 8; default 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u8>,
    /// Numbers: the first number (default 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start: Option<u32>,
    /// Letters: `–` before `A` (default no).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dash_first: Option<bool>,
    /// Letters: the capital letters never used, written together (default `IO`; `""` for none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skip: Option<LetterSet>,
}

/// A stage's kind as it is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum StageKindWord {
    Numbers,
    Letters,
}

impl TryFrom<StageWords> for RevStage {
    type Error = RevSchemeError;
    fn try_from(w: StageWords) -> Result<Self, RevSchemeError> {
        let kind = match w.kind {
            StageKindWord::Numbers => {
                if w.dash_first.is_some() || w.skip.is_some() {
                    return Err(RevSchemeError::LetterFieldOnNumbers);
                }
                let width = w.width.unwrap_or(1);
                if !(1..=MAX_WIDTH).contains(&width) {
                    return Err(RevSchemeError::Width(width));
                }
                RevKind::Numbers { width, start: w.start.unwrap_or(1) }
            }
            StageKindWord::Letters => {
                if w.width.is_some() || w.start.is_some() {
                    return Err(RevSchemeError::NumberFieldOnLetters);
                }
                let skip = w.skip.unwrap_or(LetterSet::I_O);
                if skip.others().len() < 2 {
                    return Err(RevSchemeError::TooFewLetters);
                }
                RevKind::Letters { dash_first: w.dash_first.unwrap_or(false), skip }
            }
        };
        Ok(RevStage { prefix: w.prefix, kind })
    }
}

impl From<RevStage> for StageWords {
    fn from(s: RevStage) -> Self {
        let prefix = s.prefix;
        match s.kind {
            RevKind::Numbers { width, start } => {
                StageWords { kind: StageKindWord::Numbers, prefix, width: Some(width), start: Some(start), dash_first: None, skip: None }
            }
            RevKind::Letters { dash_first, skip } => StageWords {
                kind: StageKindWord::Letters,
                prefix,
                width: None,
                start: None,
                dash_first: dash_first.then_some(true),
                skip: Some(skip),
            },
        }
    }
}

impl RevStage {
    /// Numbers from `start`, at least `width` digits, no prefix.
    pub fn numbers(width: u8, start: u32) -> RevStage {
        RevStage { prefix: None, kind: RevKind::Numbers { width, start } }
    }
    /// Letters skipping `I` and `O`, `–` first when `dash_first`, no prefix.
    pub fn letters(dash_first: bool) -> RevStage {
        RevStage { prefix: None, kind: RevKind::Letters { dash_first, skip: LetterSet::I_O } }
    }
    /// This stage with `prefix` before each rev.
    pub fn with_prefix(mut self, prefix: Option<RevPrefix>) -> RevStage {
        self.prefix = prefix;
        self
    }

    fn prefix_str(&self) -> &str {
        self.prefix.as_ref().map_or("", |p| p.as_str())
    }

    /// The first place of the stage.
    fn first(&self) -> u32 {
        match self.kind {
            RevKind::Numbers { start, .. } => start,
            RevKind::Letters { dash_first, .. } => u32::from(!dash_first),
        }
    }

    /// Whether place `n` is in the stage.
    fn admits(&self, n: u32) -> bool {
        match &self.kind {
            RevKind::Numbers { start, .. } => n >= *start,
            RevKind::Letters { dash_first, skip } => {
                if n == 0 {
                    *dash_first
                } else {
                    letters_of(n, &skip.others()).len() <= MAX_LETTERS
                }
            }
        }
    }

    /// Place `n` written without the prefix.
    fn spell(&self, n: u32) -> String {
        match &self.kind {
            RevKind::Numbers { width, .. } => format!("{n:0w$}", w = usize::from(*width)),
            RevKind::Letters { .. } if n == 0 => DASH.into(),
            RevKind::Letters { skip, .. } => letters_of(n, &skip.others()),
        }
    }

    /// The place `text` spells in this stage, prefix included, exactly as the stage writes it.
    fn read(&self, text: &str) -> Option<u32> {
        let rest = text.strip_prefix(self.prefix_str())?;
        let n = match &self.kind {
            RevKind::Numbers { .. } => {
                if !crate::naming::words::is_digits(rest) {
                    return None;
                }
                rest.parse().ok()?
            }
            RevKind::Letters { .. } if rest == DASH || rest == "-" => 0,
            RevKind::Letters { skip, .. } => letters_value(rest, &skip.others())?,
        };
        // `P03`, not `P3`; a dash typed as `-` is the stage's `–`.
        let exact = self.spell(n) == rest || (n == 0 && rest == "-");
        (exact && self.admits(n)).then_some(n)
    }

    /// Whether every text this stage spells is told apart from every text `other` spells.
    fn apart_from(&self, other: &RevStage) -> bool {
        let (short, long) = if other.prefix_str().starts_with(self.prefix_str()) {
            (self, other)
        } else if self.prefix_str().starts_with(other.prefix_str()) {
            (other, self)
        } else {
            return true;
        };
        let between = &long.prefix_str()[short.prefix_str().len()..];
        match (&short.kind, &long.kind) {
            // Digits and letters (or a dash) never spell each other.
            (RevKind::Numbers { .. }, RevKind::Letters { .. }) | (RevKind::Letters { .. }, RevKind::Numbers { .. }) => true,
            (RevKind::Numbers { .. }, RevKind::Numbers { .. }) => !between.is_empty() && !crate::naming::words::is_digits(between),
            (RevKind::Letters { skip, .. }, RevKind::Letters { .. }) => {
                let run = skip.others();
                !between.is_empty() && !between.chars().all(|c| run.contains(&c))
            }
        }
    }
}

impl Default for RevScheme {
    /// One stage: numbers from 1 (`1`, `2`, `3` …).
    fn default() -> Self {
        RevScheme { stages: vec![RevStage::numbers(1, 1)] }
    }
}

/// Why text is not a rev of the scheme.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RevError {
    #[error("Rev is empty. Use {example}.")]
    Empty { example: String },
    #[error("\"{text}\" is not a rev of this project. Revs run {example}.")]
    NotInScheme { text: String, example: String },
    #[error("The scheme cannot change once a revision is issued.")]
    SchemeLocked,
}

impl RevScheme {
    /// A scheme of `stages`, or why it cannot be one.
    ///
    /// # Errors
    /// No stage, more than [`MAX_STAGES`], or two stages that could spell the same text.
    pub fn new(stages: Vec<RevStage>) -> Result<RevScheme, RevSchemeError> {
        let s = RevScheme { stages };
        match s.problem() {
            Some(p) => Err(p),
            None => Ok(s),
        }
    }

    /// Whether this is the default scheme (what records leave out).
    pub(crate) fn is_default(&self) -> bool {
        *self == RevScheme::default()
    }

    /// Why the scheme is not well formed, if it is not.
    pub fn problem(&self) -> Option<RevSchemeError> {
        if self.stages.is_empty() || self.stages.len() > MAX_STAGES {
            return Some(RevSchemeError::StageCount(self.stages.len()));
        }
        for (i, a) in self.stages.iter().enumerate() {
            for (j, b) in self.stages.iter().enumerate().skip(i + 1) {
                if !a.apart_from(b) {
                    return Some(RevSchemeError::SameRev(i + 1, j + 1));
                }
            }
        }
        None
    }

    fn stage(&self, rev: Rev) -> Option<&RevStage> {
        self.stages.get(usize::from(rev.stage))
    }

    /// The first rev of the scheme.
    pub fn first(&self) -> Rev {
        Rev { stage: 0, n: self.stages.first().map_or(1, RevStage::first) }
    }

    /// The rev after `last` (the first when nothing is issued). With `next_stage` it is the first rev of
    /// the stage after `last`'s, when there is one.
    pub fn next(&self, last: Option<Rev>, next_stage: bool) -> Rev {
        let Some(last) = last else { return self.first() };
        let after = last.stage.saturating_add(1);
        match (next_stage, self.stages.get(usize::from(after)), self.stage(last)) {
            (true, Some(s), _) => Rev { stage: after, n: s.first() },
            (_, _, Some(_)) => Rev { stage: last.stage, n: last.n.saturating_add(1) },
            // A rev of another scheme cannot be in a project: `Project::problem` says so.
            (_, _, None) => self.first(),
        }
    }

    /// Whether there is a stage after `rev`'s.
    pub fn has_stage_after(&self, rev: Rev) -> bool {
        usize::from(rev.stage) + 1 < self.stages.len()
    }

    /// Whether `rev` is a rev of this scheme.
    pub fn admits(&self, rev: Rev) -> bool {
        self.stage(rev).is_some_and(|s| s.admits(rev.n))
    }

    /// How `rev` is written (`–`, `B`, `P03`).
    pub fn show(&self, rev: Rev) -> String {
        match self.stage(rev) {
            Some(s) => format!("{}{}", s.prefix_str(), s.spell(rev.n)),
            None => format!("{}:{}", rev.stage, rev.n),
        }
    }

    /// What the scheme's revs look like, for messages and the live line: three revs of each stage
    /// (`P01, P02, P03, …, A, B, C, …`).
    pub fn example(&self) -> String {
        let mut words = Vec::new();
        for (i, s) in self.stages.iter().enumerate() {
            let stage = u8::try_from(i).unwrap_or(u8::MAX);
            let first = s.first();
            words.extend((0..3).map(|k| self.show(Rev { stage, n: first.saturating_add(k) })));
            words.push("\u{2026}".to_string());
        }
        words.join(", ")
    }

    /// The rev `text` spells in this scheme.
    ///
    /// # Errors
    /// [`RevError`] says what is wrong: empty, or not a rev of the scheme.
    pub fn parse(&self, text: &str) -> Result<Rev, RevError> {
        let t = text.trim();
        if t.is_empty() {
            return Err(RevError::Empty { example: self.example() });
        }
        self.stages
            .iter()
            .enumerate()
            .find_map(|(i, s)| s.read(t).map(|n| Rev { stage: u8::try_from(i).unwrap_or(u8::MAX), n }))
            .ok_or_else(|| RevError::NotInScheme { text: t.to_string(), example: self.example() })
    }
}

impl Rev {
    /// The row key of a revision point (stable, scheme-free): `stage:place`, `0:3`.
    pub fn key(&self) -> String {
        format!("{}:{}", self.stage, self.n)
    }

    /// The rev a [`Rev::key`] names.
    pub fn from_key(key: &str) -> Option<Rev> {
        let (stage, n) = key.split_once(':')?;
        Some(Rev { stage: stage.parse().ok()?, n: n.parse().ok()? })
    }
}

/// The `n`th word (from 1) of letters from `run`, as spreadsheet columns: `A` … `Z`, `AA`, `AB` …
fn letters_of(mut n: u32, run: &[char]) -> String {
    let k = u32::try_from(run.len()).unwrap_or(0);
    if k == 0 {
        return String::new();
    }
    let mut out = Vec::new();
    while n > 0 {
        let r = usize::try_from((n - 1) % k).unwrap_or(0);
        out.push(run.get(r).copied().unwrap_or('?'));
        n = (n - 1) / k;
    }
    out.iter().rev().collect()
}

/// The place of letters `text` in `run` (the inverse of [`letters_of`]), if every letter is in the run.
fn letters_value(text: &str, run: &[char]) -> Option<u32> {
    let k = u32::try_from(run.len()).ok()?;
    if text.is_empty() || text.chars().count() > MAX_LETTERS {
        return None;
    }
    text.chars().try_fold(0u32, |acc, c| {
        let d = u32::try_from(run.iter().position(|x| *x == c)?).ok()?;
        acc.checked_mul(k)?.checked_add(d + 1)
    })
}

/// Which kind a named point is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PointKind {
    /// A name the user gave.
    Version,
    /// An issued revision.
    Revision,
}

/// The name of a named point: versions and revisions are keyed by kind and name.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PointName {
    Version(VersionName),
    Revision(Rev),
}

impl PointName {
    /// The version `name`.
    ///
    /// # Errors
    /// Why the text is not a version name.
    pub fn version(name: &str) -> Result<PointName, crate::naming::text::TextError> {
        VersionName::new(name).map(PointName::Version)
    }

    /// Which kind it is.
    pub fn kind(&self) -> PointKind {
        match self {
            PointName::Version(_) => PointKind::Version,
            PointName::Revision(_) => PointKind::Revision,
        }
    }

    /// The row key within its kind: the version's text, or [`Rev::key`].
    pub fn key(&self) -> String {
        match self {
            PointName::Version(v) => v.as_str().to_string(),
            PointName::Revision(r) => r.key(),
        }
    }

    /// The point a row of `kind` with key `key` names.
    pub fn from_row(kind: PointKind, key: &str) -> Option<PointName> {
        match kind {
            PointKind::Version => VersionName::new(key).ok().map(PointName::Version),
            PointKind::Revision => Rev::from_key(key).map(PointName::Revision),
        }
    }

    /// How it is shown: a version's text, or `Rev B` as `scheme` writes it.
    pub fn label(&self, scheme: &RevScheme) -> String {
        match self {
            PointName::Version(v) => v.to_string(),
            PointName::Revision(r) => format!("Rev {}", scheme.show(*r)),
        }
    }

    /// The revision, if it is one.
    pub fn rev(&self) -> Option<Rev> {
        match self {
            PointName::Revision(r) => Some(*r),
            PointName::Version(_) => None,
        }
    }
}

/// The named points of a document as a list of `{point, at}` entries (JSON keys cannot be typed
/// points): the form in a snapshot of a [`crate::Document`] and in the project chunk.
pub mod as_points {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use super::PointName;

    #[derive(Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct PointAt {
        point: PointName,
        at: u64,
    }

    /// Write the points as a list.
    ///
    /// # Errors
    /// The serializer's.
    pub fn serialize<S: Serializer>(points: &BTreeMap<PointName, u64>, s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(points.iter().map(|(point, at)| PointAt { point: point.clone(), at: *at }))
    }

    /// Read the points from a list; a point named twice is refused.
    ///
    /// # Errors
    /// The deserializer's, or a point named twice.
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<BTreeMap<PointName, u64>, D::Error> {
        let mut out = BTreeMap::new();
        for p in Vec::<PointAt>::deserialize(d)? {
            if out.insert(p.point.clone(), p.at).is_some() {
                return Err(serde::de::Error::custom(format!("point {:?} is named twice", p.point)));
            }
        }
        Ok(out)
    }
}
