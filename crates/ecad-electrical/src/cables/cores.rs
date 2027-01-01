//! A cable's cores: the core offer, its notation (`7G1.5`), and the used, spare and
//! over count of its members.
//!
//! A cable's **core offer** is its own, else its cable type's.
//! Members are matched to it by label first, then in member order: **used**, **spare** and
//! **over**.

use std::collections::BTreeSet;

use ecad_model::objects::styles::cable::{CoreOffer, Earth};
use ecad_model::objects::wire::Colours;
use ecad_model::{Core, CoreLabel};

/// The `setprop` key of a cable's core offer.
pub(crate) const CORES_KEY: &str = "cores";
/// Most cores a cable offers.
pub const MAX_CORES: usize = 100;
/// The green-yellow core of an IEC `G` cable.
pub const GNYE: &str = ecad_model::objects::styles::cable::EARTH_LABEL;
/// Longest colour code looked at (characters after trimming).
pub(crate) const MAX_CODE_CHARS: usize = 16;
use crate::CmdError;
use crate::cables::typed_sizes::{BySize, Typed, offer_of_part, read_part};
use crate::checks::Sentence;

pub(crate) use crate::cables::type_cores::as_shown;
pub use crate::cables::type_cores::{cable_cores, next_free_label};

fn no_core_list(text: &str) -> Sentence {
    let shown: String = text.chars().take(24).collect();
    let more = if text.chars().count() > 24 { "\u{2026}" } else { "" };
    Sentence::new("\"{typed}\" is not a core list. Write 7, 7G, 5X, 4x2x0.25 (pairs), or BN,BK,GY,BU,GNYE.").with("typed", format!("{shown}{more}"))
}

/// That more cores are said than a cable offers.
pub(crate) fn too_many() -> Sentence {
    Sentence::new("A cable offers at most {n} cores.").with("n", MAX_CORES)
}

fn refusal(why: Sentence) -> CmdError {
    CmdError::refused(why.english())
}

/// Why `text`, typed as a cable's cores, cannot be read, for whoever shows it in another language; `None` when it can.
pub fn unread(text: &str) -> Option<Sentence> {
    read_cores(text).err()
}

/// The cores typed for a cable: an offer ([`parse_core_offer`]) or cores of more than one size (`4G2.5+2x1.5`), and the sizes typed with
/// them, which go on the cores. An offer as its record says none: it changes no core that stays.
///
/// # Errors
/// As [`parse_core_offer`], and a part joined with `+` that does not read.
pub(crate) fn parse_cable_cores(text: &str) -> Result<(CoreOffer, Option<Typed>), CmdError> {
    read_cores(text).map_err(refusal)
}

/// Whether `text` is an offer as its record ([`offer_record`]), not as a person types one.
fn is_record(text: &str) -> bool {
    text.trim_start().starts_with('{')
}

/// The parts `text` joins with `+`; none in a list of names, whose names may have one.
fn parts_of(text: &str) -> Result<Option<BySize>, Sentence> {
    if is_record(text) || !text.contains('+') {
        return Ok(None);
    }
    match BySize::read(text) {
        Some(by) => by.map(Some),
        None if text.contains(',') || !text.contains(|c: char| c.is_ascii_digit()) => Ok(None),
        None => {
            Err(Sentence::new("\"{typed}\" does not read. Write each size with its cores: 4G2.5+2x1.5, 2x2x0.5+3x1.5.").with("typed", clip(text)))
        }
    }
}

/// A core count as a cable type writes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Notation {
    /// Cores, or pairs or triples when `group` is 2 or 3.
    pub n: usize,
    /// `G` (one of the n is green-yellow): `Some(true)`; `X` (none): `Some(false)`; not stated:
    /// `None` (no green-yellow expected).
    pub pe: Option<bool>,
    /// 1, or 2 for pairs and 3 for triples.
    pub group: usize,
}

impl Notation {
    /// How many cores.
    pub fn cores(self) -> usize {
        self.n.saturating_mul(self.group)
    }

    /// The cores' labels: `1`…`n` (`G`: the last is GNYE), or `1a`, `1b`, `2a`… in pairs.
    pub fn labels(self) -> Vec<String> {
        if self.group > 1 {
            let letters = ['a', 'b', 'c'];
            return (1..=self.n).flat_map(|i| letters.iter().take(self.group).map(move |l| format!("{i}{l}"))).collect();
        }
        match self.pe {
            Some(true) => (1..self.n).map(|i| i.to_string()).chain(std::iter::once(GNYE.to_string())).collect(),
            _ => (1..=self.n).map(|i| i.to_string()).collect(),
        }
    }

    /// As shown: `7G`, `7X`, `3`, `4x2`.
    pub fn text(self) -> String {
        match (self.group, self.pe) {
            (g, _) if g > 1 => format!("{}x{g}", self.n),
            (_, Some(true)) => format!("{}G", self.n),
            (_, Some(false)) => format!("{}X", self.n),
            (_, None) => self.n.to_string(),
        }
    }
}

/// Most characters of a type the notation scan reads.
const MAX_TYPE_CHARS: usize = 256;

fn is_times(c: char) -> bool {
    matches!(c, 'x' | 'X' | '\u{d7}')
}

/// The digits at `i` as a number (capped) and the index after them.
fn digits_at(c: &[char], i: usize) -> Option<(usize, usize)> {
    let mut j = i;
    let mut n: usize = 0;
    while let Some(d) = c.get(j).and_then(|ch| ch.to_digit(10)) {
        n = n.saturating_mul(10).saturating_add(d as usize).min(1_000_000);
        j += 1;
    }
    (j > i).then_some((n, j))
}

fn skip_spaces(c: &[char], mut i: usize) -> usize {
    while c.get(i).is_some_and(|ch| *ch == ' ') {
        i += 1;
    }
    i
}

/// The first core count `text` writes: `nGs` / `nXs` (G: green-yellow among
/// the n; X: none); `n x s` with a lower-case multiplier (n cores, green-yellow not stated); pairs
/// and triples `n(2xs)`, `nx2xs`, `n x 2 x s` (`3` for triples). Words such as `C`, `CY` and
/// `(TP)` hold no count and are passed over; `4(2x0.25)` is 4 pairs, never 2 cores.
pub fn notation(text: &str) -> Option<Notation> {
    let c: Vec<char> = text.chars().take(MAX_TYPE_CHARS).collect();
    let digit = |i: usize| c.get(i).is_some_and(char::is_ascii_digit);
    let mut i = 0;
    while i < c.len() {
        let starts = digit(i) && (i == 0 || !c.get(i - 1).is_some_and(|p| p.is_ascii_digit() || *p == '.' || *p == ','));
        if !starts {
            i += 1;
            continue;
        }
        let Some((n, j)) = digits_at(&c, i) else { break };
        let ok_n = (1..=MAX_CORES).contains(&n);
        let k = skip_spaces(&c, j);
        match c.get(k) {
            // n(2xs): pairs or triples.
            Some('(') if ok_n => {
                let k2 = skip_spaces(&c, k + 1);
                if let Some((g, k3)) = digits_at(&c, k2) {
                    let k4 = skip_spaces(&c, k3);
                    if (2..=3).contains(&g) && c.get(k4).is_some_and(|x| is_times(*x)) && digit(skip_spaces(&c, k4 + 1)) {
                        return Some(Notation { n, pe: None, group: g });
                    }
                }
            }
            Some(x) if ok_n && is_times(*x) => {
                let k2 = skip_spaces(&c, k + 1);
                if let Some((m, k3)) = digits_at(&c, k2) {
                    // n x 2 x s: pairs or triples.
                    let k4 = skip_spaces(&c, k3);
                    if (2..=3).contains(&m) && c.get(k4).is_some_and(|y| is_times(*y)) && digit(skip_spaces(&c, k4 + 1)) {
                        return Some(Notation { n, pe: None, group: m });
                    }
                    // nXs (an upper-case X straight after the count): no green-yellow; n x s: not stated.
                    let pe = (*x == 'X' && k == j).then_some(false);
                    return Some(Notation { n, pe, group: 1 });
                }
            }
            Some('G' | 'g') if ok_n && k == j && digit(k + 1) => return Some(Notation { n, pe: Some(true), group: 1 }),
            _ => {}
        }
        i = j;
    }
    None
}

/// The core count a cable type names (`YSLY-JZ 7G1.5` → 7 with green-yellow): [`notation`],
/// with `-JZ` meaning G and `-OZ` meaning X when the count itself does not say.
pub fn type_notation(kind: &str) -> Option<Notation> {
    let mut n = notation(kind)?;
    if n.group == 1 && n.pe.is_none() {
        let upper = kind.to_ascii_uppercase();
        if upper.contains("-JZ") {
            n.pe = Some(true);
        } else if upper.contains("-OZ") {
            n.pe = Some(false);
        }
    }
    (n.cores() <= MAX_CORES).then_some(n)
}

/// The cross-section a type's notation names, in mm²: the number
/// after the count's `G`, `X` or multiplier (`H07RN-F 4G1.5` → 1.5, `3x2.5` → 2.5, `4x2x0.25` →
/// 0.25); `None` without a notation or a readable size. [`Notation`] is unchanged.
pub fn notation_size(kind: &str) -> Option<f64> {
    let c: Vec<char> = kind.chars().take(MAX_TYPE_CHARS).collect();
    let mut i = 0;
    while i < c.len() {
        let starts = c.get(i).is_some_and(char::is_ascii_digit)
            && (i == 0 || !c.get(i - 1).is_some_and(|p| p.is_ascii_alphanumeric() || *p == '.' || *p == ','));
        if !starts {
            i += 1;
            continue;
        }
        let Some((_, mut j)) = digits_at(&c, i) else { break };
        let mut seen = false;
        // One or two `G`/`X`/`x` steps (`4G1.5`, `4x2x0.25`, `4(2x0.25)`), then the size.
        loop {
            let k = skip_spaces(&c, j);
            let k = if c.get(k) == Some(&'(') { skip_spaces(&c, k + 1) } else { k };
            match c.get(k) {
                Some(x) if is_times(*x) || matches!(x, 'G' | 'g') => {
                    let k2 = skip_spaces(&c, k + 1);
                    let mut e = k2;
                    while c.get(e).is_some_and(|ch| ch.is_ascii_digit() || *ch == '.' || *ch == ',') {
                        e += 1;
                    }
                    if e == k2 {
                        break;
                    }
                    seen = true;
                    let s: String = c.get(k2..e).map(|v| v.iter().collect()).unwrap_or_default();
                    let k3 = skip_spaces(&c, e);
                    let more = c.get(k3).is_some_and(|x| is_times(*x));
                    if more {
                        j = e;
                        continue;
                    }
                    return crate::devices::ratings::parse::cross_section(&s);
                }
                _ => break,
            }
        }
        let _ = seen;
        i = j.max(i + 1);
    }
    None
}

/// Read a cable type's core offer: `7`, `7G`, `5X`, a notation with its size (`7G1.5`, `3x2.5`, `4x2x0.25`,
/// `4(2x0.25)`), cores of more than one size (`4G2.5+2x1.5`), a list `BN, BK, GY` (labels as typed), or the offer as its record
/// (`{"listed": ["2"]}`: a list of one core that would read as a count). A bare number is always a count.
///
/// # Errors
/// Unreadable text, no cores, more than [`MAX_CORES`], or an empty or repeated list entry.
pub fn parse_core_offer(text: &str) -> Result<CoreOffer, CmdError> {
    Ok(match read_cores(text).map_err(refusal)? {
        (_, Some(Typed::Parts(by))) => by.of_type(),
        (offer, _) => offer,
    })
}

/// What [`parse_cable_cores`] reads.
fn read_cores(text: &str) -> Result<(CoreOffer, Option<Typed>), Sentence> {
    let t = text.trim();
    if t.chars().count() > MAX_CORES * (MAX_CORE_CHARS + 1) {
        return Err(too_many());
    }
    if let Some(by) = parts_of(text)? {
        return Ok((by.offer(), Some(Typed::Parts(by))));
    }
    let offer = one_offer(text)?;
    let count = match &offer {
        CoreOffer::BySize(by) => {
            let by = BySize::of_record(by.clone());
            return Ok((by.offer(), Some(Typed::Parts(by))));
        }
        CoreOffer::Counted { n, .. } => usize::from(*n),
        CoreOffer::Grouped { groups, per_group, .. } => usize::from(*groups) * usize::from(*per_group),
        CoreOffer::Listed(l) => l.len(),
    };
    if count == 0 {
        return Err(Sentence::new("A cable offers at least 1 core. Write 7, 7G or 5X; empty clears it."));
    }
    if count > MAX_CORES {
        return Err(too_many());
    }
    let whole = offer.size().is_some() && !is_record(text);
    Ok((offer, whole.then_some(Typed::Whole)))
}

/// The offer `text` writes with no `+`, however many cores it has.
fn one_offer(text: &str) -> Result<CoreOffer, Sentence> {
    let t = text.trim();
    if is_record(t) {
        return serde_json::from_str::<CoreOffer>(t).map_err(|_| no_core_list(text));
    }
    let upper = t.to_ascii_uppercase();
    let (digits, letter) = match upper.char_indices().last() {
        Some((i, c @ ('G' | 'X'))) => (upper.get(..i).unwrap_or(""), Some(c)),
        _ => (upper.as_str(), None),
    };
    if ecad_model::naming::words::is_digits(digits) {
        let n: u16 = digits.parse().map_err(|_| too_many())?;
        let earth = match letter {
            Some('G') => Earth::With,
            Some('X') => Earth::Without,
            _ => Earth::Unsaid,
        };
        return Ok(CoreOffer::Counted { n, earth, size: None });
    }
    if !t.contains(',') && t.chars().any(|c| c.is_ascii_digit()) {
        return read_part(t).map(offer_of_part).or_else(|| type_offer(t)).ok_or_else(|| no_core_list(text));
    }
    let mut out: Vec<CoreLabel> = Vec::new();
    for label in t.split(',').map(str::trim) {
        let most = MAX_CORE_CHARS;
        if label.chars().count() > most {
            let said = Sentence::new("\"{label}\" is too long: the name of a core has at most {n} characters.");
            return Err(said.with("label", clip(label)).with("n", most));
        }
        if out.iter().any(|x| x.as_str().eq_ignore_ascii_case(label)) {
            return Err(Sentence::new("The core list names {label} twice. Write each core once.").with("label", label));
        }
        // An empty name, or one with a hidden character.
        out.push(CoreLabel::new(label).map_err(|_| no_core_list(text))?);
    }
    Ok(CoreOffer::Listed(out))
}

/// The core offer a cable type's name or a typed offer names (`YSLY-JZ 7G1.5` → `7G1.5`,
/// `4x2x0.25` → 4 pairs of 0.25 mm²), with the size its notation gives, and cores of more than one size by size
/// (`Servo 4G2.5+2x1.5`).
pub fn type_offer(kind: &str) -> Option<CoreOffer> {
    if let Some(by) = BySize::of_name(kind) {
        return Some(by.of_type());
    }
    let n = type_notation(kind)?;
    let size = notation_size(kind).and_then(|x| ecad_model::objects::wire::WireSize::parse(&crate::devices::ratings::dataset::fmt_num(x)));
    let count = u16::try_from(n.n).ok()?;
    Some(match (n.group, n.pe) {
        (g, _) if g > 1 => CoreOffer::Grouped { groups: count, per_group: u8::try_from(g).ok()?, size },
        (_, Some(true)) => CoreOffer::Counted { n: count, earth: Earth::With, size },
        (_, Some(false)) => CoreOffer::Counted { n: count, earth: Earth::Without, size },
        (_, None) => CoreOffer::Counted { n: count, earth: Earth::Unsaid, size },
    })
}

/// Where a cable's offer comes from: its own cores, or its cable type; written as its word ([`OfferSource::word`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum OfferSource {
    Cores,
    Type,
}

impl OfferSource {
    pub fn word(self) -> &'static str {
        match self {
            OfferSource::Cores => "cores",
            OfferSource::Type => "type",
        }
    }
}

/// How one core of a cable stands against its offer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoreState {
    /// A member is counted as this offered core.
    Used,
    /// Offered, and no member uses it.
    Spare,
    /// A member beyond the offer.
    Over,
    /// The cable's drain, beyond the offer as a drain always is.
    Drain,
}

impl CoreState {
    /// The word the core table's State column shows.
    pub fn word(self) -> &'static str {
        match self {
            CoreState::Used => "used",
            CoreState::Spare => "spare",
            CoreState::Over => "over",
            CoreState::Drain => "drain",
        }
    }
}

/// `3 spare cores`, `1 spare core`.
pub fn spare_core_words(n: usize) -> String {
    format!("{n} spare core{}", if n == 1 { "" } else { "s" })
}

/// How a cable's members meet its offer.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CoreCount {
    /// The offer, when known.
    pub offer: Option<Vec<String>>,
    pub source: Option<OfferSource>,
    /// The offer as written (`7G`), for words.
    pub offer_text: Option<String>,
    /// Per member: the offered core it is counted as (`None`: over, or no offer).
    pub matched: Vec<Option<String>>,
    /// Offered cores no member uses, in offer order.
    pub spare: Vec<String>,
    /// The spare cores a wire may take next: those not marked **Spare**, which are left open on purpose.
    pub free: Vec<String>,
    /// Members beyond the offer (member indexes).
    pub over: Vec<usize>,
    /// Drain cores, on a line or not (member indexes).
    pub drains: Vec<usize>,
    /// Members whose stored label an earlier member already has (member indexes).
    pub twice: Vec<usize>,
}

impl CoreCount {
    /// Used: the members counted against the offer (every member when the offer is unknown).
    pub fn used(&self) -> usize {
        match &self.offer {
            Some(_) => self.matched.iter().filter(|m| m.is_some()).count(),
            None => self.matched.len().saturating_sub(self.drains.len()),
        }
    }

    /// `2 (6, GNYE)`, `0`, or `None` when the offer is unknown.
    pub fn spare_text(&self) -> Option<String> {
        self.offer.as_ref()?;
        Some(if self.spare.is_empty() { "0".into() } else { format!("{} ({})", self.spare.len(), self.spare.join(", ")) })
    }

    /// The number of spare cores, when the offer is known.
    pub fn spare_count(&self) -> Option<usize> {
        self.offer.as_ref().map(|_| self.spare.len())
    }

    /// The core a new member takes: the first free one.
    pub fn next_free(&self) -> Option<String> {
        self.free.first().cloned()
    }
}

/// Count a cable's stored cores against `offer` (read as stored, never
/// matched by order). A placed core counts as the offered core of its label; a placed core with
/// no label, a label the offer lacks, or a label an earlier core has is over; a drain core is neither. The spare cores are
/// the stored cores on no line, in core order.
pub fn count_cores(offer: Option<(Vec<String>, OfferSource, String)>, members: &[Core]) -> CoreCount {
    let placed = |m: &Core| m.position != ecad_model::CorePosition::Unplaced;
    let label = |m: &Core| m.label_str().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string);
    let mut twice = Vec::new();
    let mut labels: BTreeSet<String> = BTreeSet::new();
    for (i, m) in members.iter().enumerate().filter(|(_, m)| placed(m)) {
        if let Some(l) = label(m)
            && !labels.insert(l.to_ascii_uppercase())
        {
            twice.push(i);
        }
    }
    let drains: Vec<usize> = members.iter().enumerate().filter(|(_, m)| m.is_drain()).map(|(i, _)| i).collect();
    let Some((offer, source, text)) = offer else {
        return CoreCount { matched: vec![None; members.len()], twice, drains, ..CoreCount::default() };
    };
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut matched: Vec<Option<String>> = vec![None; members.len()];
    let mut over = Vec::new();
    // A drain core is beyond the offer: never counted against it.
    for (i, m) in members.iter().enumerate().filter(|(_, m)| placed(m) && !m.is_drain()) {
        let hit = label(m).and_then(|l| offer.iter().find(|o| o.eq_ignore_ascii_case(&l))).filter(|o| seen.insert(o.to_ascii_uppercase()));
        match (hit, matched.get_mut(i)) {
            (Some(o), Some(x)) => *x = Some(o.clone()),
            _ => over.push(i),
        }
    }
    let spare = members.iter().filter(|m| !placed(m)).filter_map(label).collect();
    let free = members.iter().filter(|m| !placed(m) && !m.is_spare()).filter_map(label).collect();
    CoreCount { offer: Some(offer), source: Some(source), offer_text: Some(text), matched, spare, free, over, twice, drains }
}

/// Core offer `o` as [`parse_core_offer`] reads it back exactly: its record (`{"listed":["2"]}`), so a list of one core
/// that would read as a count stays a list.
pub fn offer_record(o: &CoreOffer) -> String {
    serde_json::to_string(o).unwrap_or_else(|_| o.to_string())
}

/// Most characters of a value a refusal echoes: longer text ends with `…`.
pub(crate) const MAX_ECHO: usize = 40;

/// `t` cut to [`MAX_ECHO`] characters, with `…` when cut, and no hidden characters.
pub fn clip(t: &str) -> String {
    ecad_model::naming::text::clip(t, MAX_ECHO)
}

/// Longest core label accepted (Unicode scalar values, after trimming).
pub const MAX_CORE_CHARS: usize = 32;

/// The one to three colours a core's label or a colour code names; `None` for any other text.
pub(crate) fn read_code(code: &str) -> Option<Colours> {
    let c = code.trim();
    if c.chars().count() > MAX_CODE_CHARS || !c.is_ascii() { None } else { Colours::parse(c) }
}

/// The colour code of core `i` of a cable (in its core order) labelled `label`: the label itself when it is a
/// colour code (`GNYE`), else the cable type's colour at that place (`colours`, from
/// [`crate::styles::cable::core_colours`]). `None` when neither says one.
///
/// # Example
/// ```
/// use ecad_electrical::cables::words::core_colour;
/// let type_colours = ["BN".to_string(), "BK".to_string()];
/// assert_eq!(core_colour("2", 1, &type_colours).as_deref(), Some("BK"));
/// assert_eq!(core_colour("gnye", 0, &type_colours).as_deref(), Some("GNYE"));
/// assert_eq!(core_colour("5", 4, &type_colours), None);
/// ```
pub fn core_colour(label: &str, i: usize, colours: &[String]) -> Option<String> {
    let l = label.trim();
    if l.chars().any(|c| c.is_ascii_alphabetic()) && read_code(l).is_some() {
        return Some(l.to_ascii_uppercase());
    }
    colours.get(i).cloned()
}
