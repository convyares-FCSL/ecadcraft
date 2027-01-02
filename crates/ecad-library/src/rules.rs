//! What the files of a library may say: its header, and the words at the top of a symbol's file.
//!
//! # Semantics
//! - The reader of a folder uses it, and so does the reader of a library file, so there is one list of words.
//! - A rule says where in the text a fault is, what is wrong and what to write.

use std::ops::Range;

use toml::Spanned;
use toml::de::{DeTable, DeValue};

/// The one way of writing a library's files that is known.
pub(crate) const FORMAT: i64 = 1;
/// The longest key.
pub(crate) const MAX_KEY: usize = 32;
/// The word that stands for the standard a project is drawn in, so no library is called it in `[uses]`.
pub(crate) const STANDARD: &str = "standard";

/// What a fault does to the library it is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Weight {
    /// The library can't be used.
    Refused,
    /// The library can't be a project's standard, as it lacks this. Things can still be picked from it.
    NoStandard,
    /// One thing in it is not read; the rest is.
    LeftOut,
    /// Everything is read. Somebody may want to know.
    Note,
}

/// Something wrong in a text, by its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Fault {
    pub(crate) weight: Weight,
    pub(crate) at: Range<usize>,
    pub(crate) what: String,
    /// What to write instead, as a sentence without its full stop; empty where there is nothing to say.
    pub(crate) write: String,
}

impl Fault {
    fn new(weight: Weight, at: Range<usize>, what: impl Into<String>, write: impl Into<String>) -> Fault {
        Fault { weight, at, what: what.into(), write: write.into() }
    }
}

/// How a symbol joins a device.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Joins {
    /// It is the one main symbol of its device.
    Device,
    /// It stands beside other symbols of its device.
    Part,
    /// A contact that closes, numbered on from the others.
    Closes,
    /// A contact that opens, numbered on from the others.
    Opens,
    ChangesOver,
    /// A terminal of a strip.
    Terminal,
    /// A supply, common or shield of a PLC slot.
    SlotTerminal,
    ChannelDi,
    ChannelDq,
    ChannelAi,
    ChannelAo,
    ChannelRtd,
    ChannelThermocouple,
    ChannelIol,
    /// It is never part of a device: a reference arrow.
    Nothing,
    /// The socket half of a connector, or one pin of it.
    Socket,
    /// The plug half of a connector, or one pin of it.
    Plug,
    /// One pin of both halves.
    BothHalves,
    /// A mark on a cable's cores.
    Cable,
}

/// The words of `joins`, each with the pole it draws by itself.
const JOINS: &[(&str, Joins, Option<&str>)] = &[
    ("device", Joins::Device, None),
    ("part", Joins::Part, None),
    ("contact that closes", Joins::Closes, Some("no")),
    ("contact that opens", Joins::Opens, Some("nc")),
    ("change-over contact", Joins::ChangesOver, Some("co")),
    ("terminal", Joins::Terminal, None),
    ("slot terminal", Joins::SlotTerminal, None),
    ("channel di", Joins::ChannelDi, None),
    ("channel dq", Joins::ChannelDq, None),
    ("channel ai", Joins::ChannelAi, None),
    ("channel ao", Joins::ChannelAo, None),
    ("channel rtd", Joins::ChannelRtd, None),
    ("channel thermocouple", Joins::ChannelThermocouple, None),
    ("channel iol", Joins::ChannelIol, None),
    ("nothing", Joins::Nothing, None),
    ("socket half", Joins::Socket, None),
    ("plug half", Joins::Plug, None),
    ("both halves", Joins::BothHalves, None),
    ("cable", Joins::Cable, None),
];

/// The word of `joins`.
pub(crate) fn joins_word(joins: Joins) -> &'static str {
    JOINS.iter().find(|(_, j, _)| *j == joins).map_or("", |(w, ..)| w)
}

/// The words at the top of a symbol's file, in the order the program writes them.
pub(crate) const SYMBOL_WORDS: &[&str] = &[
    "format",
    "key",
    "number",
    "version",
    "name",
    "names",
    "search",
    "group",
    "letter",
    "joins",
    "replaces",
    "was",
    "size_of",
    "poles",
    "may_stay_unwired",
    "needs_wire",
    "part",
    "device",
    "drawn_for",
    "bridges",
    "defaults",
    "repeat",
    "contacts",
    "panel",
    "terminals",
    "drawing",
    "texts",
    "works",
    "also_works",
];
/// Those of them that only the drawing and the simulation need. The others say what the symbol is.
pub(crate) const DRAWN_WORDS: &[&str] = &["part", "device", "bridges", "defaults", "terminals", "drawing", "texts", "works", "also_works"];

/// The words of a header, in the order the program writes them, and those of its table `[source]`.
pub(crate) const HEADER_WORDS: &[&str] =
    &["format", "id", "short", "name", "version", "made_by", "language", "stands_on", "licence", "source", "uses"];
pub(crate) const SOURCE_WORDS: &[&str] = &["from", "may_be_shared"];

/// Whether `text` is a key: `a-z`, `0-9`, `_` and `.`, up to [`MAX_KEY`].
pub(crate) fn is_key(text: &str) -> bool {
    (1..=MAX_KEY).contains(&text.len()) && text.bytes().all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'_' | b'.'))
}

/// What a key may be, as the end of a sentence.
pub(crate) const KEY_WORDS: &str = "a key has a-z, 0-9, _ and dots, 32 characters at most";

/// The ID `text` writes: 32 hex digits.
pub(crate) fn id(text: &str) -> Option<u128> {
    let hex = text.len() == 32 && text.bytes().all(|b| b.is_ascii_hexdigit());
    hex.then(|| u128::from_str_radix(text, 16).ok()).flatten()
}

/// The numbers of a version, `1.10` as 1 and 10.
pub(crate) fn version(text: &str) -> Option<Vec<u32>> {
    // A number may be parsed with a plus before it, and a version has none.
    let parts: Option<Vec<u32>> = text.split('.').map(|p| p.parse().ok().filter(|_| !p.starts_with('+'))).collect();
    parts.filter(|p| p.len() <= 4)
}

pub(crate) fn integer(v: &DeValue<'_>) -> Option<i64> {
    let i = v.as_integer()?;
    i64::from_str_radix(&i.as_str().replace('_', ""), i.radix()).ok()
}

/// A table being read, with where it says that something is missing.
struct Reading<'t, 'i> {
    table: &'t DeTable<'i>,
    faults: &'t mut Vec<Fault>,
}

impl<'t> Reading<'t, '_> {
    fn get(&self, key: &str) -> Option<&'t Spanned<DeValue<'t>>> {
        self.table.get(key)
    }

    fn say(&mut self, weight: Weight, at: Range<usize>, what: impl Into<String>, write: impl Into<String>) {
        self.faults.push(Fault::new(weight, at, what, write));
    }

    /// The text `key` gives, with its place; one of another kind weighs `weight`.
    fn text(&mut self, key: &str, weight: Weight, example: &str) -> Option<(&'t str, Range<usize>)> {
        let v = self.get(key)?;
        match v.get_ref().as_str() {
            Some(t) => Some((t.trim(), v.span())),
            None => {
                self.say(weight, v.span(), format!("`{key}` is not a text"), format!("Write {key} = \"{example}\""));
                None
            }
        }
    }

    /// The text `key` gives, which the library can't do without.
    fn needed(&mut self, key: &str, example: &str) -> Option<(&'t str, Range<usize>)> {
        let there = self.get(key).is_some();
        let found = self.text(key, Weight::Refused, example);
        if !there || found.as_ref().is_some_and(|(t, _)| t.is_empty()) {
            let at = found.as_ref().map_or(0..0, |(_, at)| at.clone());
            self.say(Weight::Refused, at, format!("there is no `{key}`"), format!("Write {key} = \"{example}\""));
            return None;
        }
        found
    }

    /// Says each word that is not one of `known`.
    fn words(&mut self, known: &[&str], of: &str) {
        for (k, _) in self.table.iter().filter(|(k, _)| !known.contains(&k.get_ref().as_ref())) {
            let what = format!("`{}` is not a word of {of}", k.get_ref());
            self.faults.push(Fault::new(Weight::Note, k.span(), what, format!("The words are {}", known.join(", "))));
        }
    }
}

/// A header as its file writes it.
#[derive(Debug)]
pub(crate) struct Head {
    pub(crate) id: u128,
    pub(crate) short: String,
    pub(crate) name: String,
    pub(crate) version: String,
    pub(crate) made_by: Option<String>,
    pub(crate) language: Option<(String, Range<usize>)>,
    pub(crate) stands_on: Option<u128>,
    pub(crate) licence: Option<String>,
    pub(crate) from: Option<String>,
    /// As written: the build does not need it, and the reader knows the words.
    #[allow(dead_code)]
    pub(crate) may_be_shared: Option<(String, Range<usize>)>,
    pub(crate) uses: Vec<(String, u128)>,
}

/// The header `t` holds; `None` when a fault refuses it.
pub(crate) fn header(t: &DeTable<'_>, faults: &mut Vec<Fault>) -> Option<Head> {
    const AN_ID: &str = "7d1e4c0a9b3f42d68a5507c1e2f3a4b5";
    let mut r = Reading { table: t, faults };
    let format = r.get("format").and_then(|v| Some((integer(v.get_ref())?, v.span())));
    match format {
        Some((FORMAT, _)) => {}
        // The rest may mean something else by then, so nothing more is said of it.
        Some((n, at)) if n > FORMAT => {
            let what = format!("it is written in format {n}, and this program knows {FORMAT}");
            r.say(Weight::Refused, at, what, "Open it with a newer ECADCraft");
            return None;
        }
        _ => r.say(Weight::Refused, 0..0, "there is no `format`, or it is not a number that is known", format!("Write format = {FORMAT}")),
    }
    r.words(HEADER_WORDS, "a header");
    let id_of = |r: &mut Reading<'_, '_>, (text, at): (&str, Range<usize>), key: &str, weight| {
        let read = id(text);
        if read.is_none() {
            r.say(weight, at, format!("`{key}`: `{}` is not an ID", clip(text)), "An ID is 32 of the characters 0-9 and a-f");
        }
        read
    };
    let own = r.needed("id", AN_ID).and_then(|v| id_of(&mut r, v, "id", Weight::Refused));
    let short = r.needed("short", "example").and_then(|(text, at)| {
        if !is_key(text) {
            r.say(Weight::Refused, at, format!("`short`: `{}` is not a key", clip(text)), format!("Write another: {KEY_WORDS}"));
        }
        is_key(text).then(|| text.to_string())
    });
    let name = r.needed("name", "Example Works").map(|(t, _)| t.to_string());
    let numbered = r.needed("version", "1.0").and_then(|(text, at)| {
        if version(text).is_none() {
            r.say(Weight::Refused, at, format!("`version`: `{}` is not numbers with dots", clip(text)), "Write version = \"1.0\"");
        }
        version(text).map(|_| text.to_string())
    });
    let filled = |v: Option<(&str, Range<usize>)>| v.map(|(t, _)| t.to_string()).filter(|t| !t.is_empty());
    let made_by = filled(r.text("made_by", Weight::LeftOut, "The example team"));
    let language = r.text("language", Weight::LeftOut, "english").map(|(t, at)| (t.to_string(), at)).filter(|(t, _)| !t.is_empty());
    let stands_on = r.text("stands_on", Weight::Refused, AN_ID).and_then(|v| id_of(&mut r, v, "stands_on", Weight::Refused));
    let licence = filled(r.text("licence", Weight::LeftOut, "CC0-1.0"));
    if licence.is_none() {
        r.say(Weight::Note, 0..0, "nothing says its licence", "Write licence = \"CC0-1.0\", or the one it has");
    }
    let (mut from, mut may_be_shared) = (None, None);
    match r.get("source").map(|v| (v.get_ref().as_table(), v.span())) {
        Some((Some(source), _)) => {
            let mut s = Reading { table: source, faults: r.faults };
            s.words(SOURCE_WORDS, "[source]");
            from = filled(s.text("from", Weight::LeftOut, "Made up for the tests"));
            may_be_shared = s.text("may_be_shared", Weight::LeftOut, "yes").map(|(t, at)| (t.to_string(), at)).filter(|(t, _)| !t.is_empty());
        }
        Some((None, at)) => r.say(Weight::LeftOut, at, "`source` is not a table", "Write [source], and `from` under it"),
        None => {}
    }
    if from.is_none() {
        r.say(Weight::Note, 0..0, "nothing says where its data comes from", "Write from = \"…\" under [source]");
    }
    let mut uses = Vec::new();
    match r.get("uses").map(|v| (v.get_ref().as_table(), v.span())) {
        Some((Some(table), _)) => {
            for (word, v) in table.iter() {
                let (word, at) = (word.get_ref().as_ref(), word.span());
                if word == STANDARD || !is_key(word) {
                    let why = if word == STANDARD { "stands for the standard of the project" } else { "is not a key" };
                    r.say(Weight::LeftOut, at, format!("`uses`: `{}` {why}", clip(word)), "Call the library something else");
                } else if let Some(id) = id_of(&mut r, (v.get_ref().as_str().unwrap_or_default(), v.span()), "uses", Weight::LeftOut) {
                    uses.push((word.to_string(), id));
                }
            }
        }
        Some((None, at)) => r.say(Weight::LeftOut, at, "`uses` is not a table", "Write [uses], and a word with an ID under it"),
        None => {}
    }
    if r.faults.iter().any(|f| f.weight == Weight::Refused) {
        return None;
    }
    let (id, short, name, version) = (own?, short?, name?, numbered?);
    Some(Head { id, short, name, version, made_by, language, stands_on, licence, from, may_be_shared, uses })
}

/// What the top of a symbol's file says, but for what makes its drawing.
#[derive(Debug)]
pub(crate) struct Top {
    pub(crate) key: String,
    pub(crate) number: u32,
    pub(crate) version: u64,
    pub(crate) name: String,
    pub(crate) names: Vec<(String, String)>,
    pub(crate) search: Vec<String>,
    /// The word of its group. Whoever knows the groups checks it.
    pub(crate) group: String,
    pub(crate) letter: String,
    pub(crate) joins: Joins,
    /// `no`, `nc` or `co` for each contact, and whether it is a power pole.
    pub(crate) poles: Vec<(String, bool)>,
    pub(crate) may_stay_unwired: bool,
    pub(crate) needs_wire: Vec<String>,
    pub(crate) replaces: Option<String>,
    pub(crate) was: Vec<String>,
    pub(crate) size_of: Option<String>,
}

/// The top of the symbol's file `t`, whose file name without its ending is `file`.
///
/// # Errors
/// The first fault. A symbol is left out whole: a word that is not known may be part of what it draws.
pub(crate) fn symbol(t: &DeTable<'_>, file: &str) -> Result<Top, Fault> {
    let out = |at: Range<usize>, what: String, write: &str| Fault::new(Weight::LeftOut, at, what, write);
    if let Some((k, _)) = t.iter().find(|(k, _)| !SYMBOL_WORDS.contains(&k.get_ref().as_ref())) {
        return Err(out(k.span(), format!("`{}` is not a word of a symbol's file", k.get_ref()), "Take it out, or correct it"));
    }
    let missing = |key: &str, kind: &str| {
        let at = t.get(key).map_or(0..0, Spanned::span);
        out(at, format!("`{key}` is missing or not {kind}"), &format!("Write {key}"))
    };
    let word = |key: &str| t.get(key).and_then(|v| v.get_ref().as_str()).ok_or_else(|| missing(key, "a text"));
    let number = |key: &str| t.get(key).and_then(|v| integer(v.get_ref())).filter(|n| *n >= 0).ok_or_else(|| missing(key, "a number"));
    let words = |key: &str| -> Result<Vec<String>, Fault> {
        let Some(v) = t.get(key) else { return Ok(Vec::new()) };
        let list = v.get_ref().as_array().ok_or_else(|| missing(key, "a list"))?;
        list.iter().map(|x| x.get_ref().as_str().map(str::to_string).ok_or_else(|| missing(key, "a list of texts"))).collect()
    };
    let at = |key: &str| t.get(key).map_or(0..0, Spanned::span);
    if number("format")? != FORMAT {
        return Err(out(at("format"), format!("only format {FORMAT} is known"), "Open it with a newer ECADCraft"));
    }
    let key = word("key")?;
    if !is_key(key) {
        return Err(out(at("key"), format!("`{}` is not a key", clip(key)), &format!("Write another: {KEY_WORDS}")));
    }
    if file != key {
        return Err(out(at("key"), format!("its key is `{key}`, and the file is named after it"), &format!("Call the file {key}.toml")));
    }
    let own = u32::try_from(number("number")?).map_err(|_| out(at("number"), "`number` is too high".into(), "Write one of 32 bits"))?;
    let joins = word("joins")?;
    let Some((_, joins, pole)) = JOINS.iter().find(|(w, ..)| *w == joins) else {
        let known: Vec<&str> = JOINS.iter().map(|(w, ..)| *w).collect();
        return Err(out(at("joins"), format!("`joins`: `{}` is not known", clip(joins)), &format!("Write one of: {}", known.join(", "))));
    };
    let mut drawn = words("poles")?;
    if drawn.is_empty() {
        drawn.extend(pole.map(str::to_string));
    }
    let mut poles = Vec::new();
    for p in &drawn {
        let (kind, power) = p.strip_suffix(" power").map_or((p.as_str(), false), |k| (k, true));
        if !["no", "nc", "co"].contains(&kind) {
            return Err(out(at("poles"), format!("`poles`: `{}` is not known", clip(p)), "Write no, nc or co, or \"no power\" for a main one"));
        }
        poles.push((kind.to_string(), power));
    }
    let mut names = Vec::new();
    if let Some(v) = t.get("names") {
        for (language, name) in v.get_ref().as_table().ok_or_else(|| missing("names", "a table"))?.iter() {
            let name = name.get_ref().as_str().ok_or_else(|| missing("names", "a table of texts"))?;
            names.push((language.get_ref().to_string(), name.to_string()));
        }
    }
    let was = words("was")?;
    let replaces = t.get("replaces").map(|_| word("replaces")).transpose()?;
    let size_of = t.get("size_of").map(|_| word("size_of")).transpose()?;
    if let Some(k) = was.iter().map(String::as_str).chain(replaces).chain(size_of).find(|k| !is_key(k)) {
        let of = [("replaces", replaces), ("size_of", size_of)].into_iter().find(|(_, x)| *x == Some(k)).map_or("was", |(of, _)| of);
        return Err(out(at(of), format!("`{of}`: `{}` is not a key", clip(k)), &format!("Write the key of a symbol: {KEY_WORDS}")));
    }
    Ok(Top {
        key: key.to_string(),
        number: own,
        version: number("version")?.unsigned_abs(),
        name: word("name")?.to_string(),
        names,
        search: words("search")?,
        group: word("group")?.to_string(),
        letter: t.get("letter").map(|_| word("letter")).transpose()?.unwrap_or_default().to_string(),
        joins: *joins,
        poles,
        may_stay_unwired: t.get("may_stay_unwired").is_some_and(|v| v.get_ref().as_bool() == Some(true)),
        needs_wire: words("needs_wire")?,
        replaces: replaces.map(str::to_string),
        was,
        size_of: size_of.map(str::to_string),
    })
}

/// `text` short enough for a message.
pub(crate) fn clip(text: &str) -> String {
    const MOST: usize = 40;
    let line: String = text.chars().take(MOST).map(|c| if c.is_control() { ' ' } else { c }).collect();
    if text.chars().nth(MOST).is_some() { line + "…" } else { line }
}
