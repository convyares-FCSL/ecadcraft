//! How the things of a library fit together, and libraries with each other.
//!
//! # Semantics
//! - It works on [`Contents`] and on nothing else, and takes out of them what must not be used. It says so in the findings.
//! - The libraries given are the ones that are open, and beside them those that are handed in as built in ([`With::built_in`]), but for one
//!   whose own source is given.
//! - Two things with one key are both left out, as nobody can say which is meant.
//! - A link to something that is not there is a note: the thing that has it can still be used.
//! - Everything is found by a table of keys, so twice the parts cost twice the work.

use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::hash::Hash;
use std::rc::Rc;
use std::sync::Arc;

use ecad_model::LibraryId;
use ecad_model::registry::data::{DefaultsError, Registry, load_in};

use crate::ISO;
use crate::contents::{Contents, From, Header, Link, Number, Other, Placed, Symbol, TerminalType};
use crate::file::LibraryFile;
use crate::findings::{Findings, Place, Weight};
use crate::lists::{Listed, Listing, each_list};
use crate::rules::clip;
use crate::source::Opened;
use crate::text;

/// The most libraries a standard stands on.
const MAX_LAYERS: usize = 8;

/// What is said of the default values when nothing says what each may be ([`With::registry`]).
pub const NO_REGISTRY: &str = "its values are not checked here: nothing says what each may be";

/// What a check is given beside the libraries.
#[derive(Debug, Clone, Copy, Default)]
pub struct With {
    /// The default values there are, with their ranges; without them `defaults.toml` is checked for its form alone.
    pub registry: Option<&'static Registry>,
    /// The libraries of the program, which are always open. A symbol of one is read when one of the others names it.
    pub built_in: &'static [LibraryFile],
    /// Says what the parts do not give, too: blank is never wrong, so this is for whoever asks.
    pub missing: bool,
}

/// Checks each of `libraries` by itself and with the others, and adds to its findings.
pub fn check(libraries: &mut [Opened], with: &With) {
    for library in libraries.iter_mut().filter(|l| !l.findings.refused()) {
        let Opened { contents, findings, .. } = library;
        alone(contents, findings);
        defaults(contents, with.registry, findings);
        if with.missing {
            missing(contents, findings);
        }
    }
    same_id(libraries, with);
    let open = Open { given: libraries.iter().map(Known::of).collect(), built_in: with.built_in, read: RefCell::default(), listed: OnceCell::new() };
    let layers: Vec<Vec<At>> = libraries.iter_mut().enumerate().map(|(i, l)| layers(&open, i, &mut l.findings)).collect();
    for (own, (library, layers)) in libraries.iter_mut().zip(&layers).enumerate().filter(|(_, (l, _))| !l.findings.refused()) {
        never_count(library, &open);
        no_value(library, &open, layers, with.registry);
        over_the_lower(library, &open, layers);
        links(library, &open, own, layers);
    }
}

fn says(findings: &mut Findings, weight: Weight, at: (&Arc<str>, Place), what: String, write: &str) {
    findings.say(weight, at, what, write);
}

/// A place in words, for a message about another one.
fn place_words((file, place): (&Arc<str>, Place)) -> String {
    match place {
        Place::Row(n) => format!("{file}, row {n}"),
        _ => file.to_string(),
    }
}

/// Takes out of `list` everything that has a key another one has, and names both places. One without a key is left alone.
fn twice<T, K: Eq + Hash>(list: &mut Vec<Placed<T>>, findings: &mut Findings, key: impl Fn(&Placed<T>) -> Option<K>, named: impl Fn(&T) -> String) {
    let mut first: HashMap<K, usize> = HashMap::with_capacity(list.len());
    let mut out: HashSet<usize> = HashSet::new();
    for (i, t) in list.iter().enumerate() {
        let Some(key) = key(t) else { continue };
        let other = *first.entry(key).or_insert(i);
        if let Some(o) = list.get(other).filter(|_| other != i) {
            out.extend([other, i]);
            let what = format!("{} is in {} already, and neither is used", named(&t.is), place_words(o.at()));
            says(findings, Weight::LeftOut, t.at(), what, "Take one out, or change its key");
        }
    }
    let mut at = 0..;
    list.retain(|_| at.next().is_none_or(|i| !out.contains(&i)));
}

/// What can be said of a library without another one.
fn alone(c: &mut Contents, findings: &mut Findings) {
    c.symbols.retain(|s| match points_fault(&s.is) {
        None => true,
        Some(what) => {
            says(findings, Weight::LeftOut, s.at(), what, "Correct it");
            false
        }
    });
    twice(&mut c.symbols, findings, |s| Some(s.is.about.key.clone()), |s| format!("the symbol `{}`", s.about.key));
    twice(&mut c.symbols, findings, |s| Some(s.is.about.number), |s| format!("the number {:#x}", s.about.number));
    for list in Listed::ALL {
        let named = |key: &str| format!("the {} `{}`", list.called(), clip(key));
        each_list!(list, T => twice(T::of_mut(c), findings, |t| Some(t.is.key().to_string()), |t| named(t.key())));
    }
    let code = |t: &Placed<TerminalType>| Some(t.is.code.to_lowercase()).filter(|c| !c.is_empty());
    twice(&mut c.terminal_types, findings, code, |t| format!("the code `{}`", t.code));
    c.terminal_types.retain(|t| {
        let fits = t.is.count() <= usize::from(u8::MAX);
        if !fits {
            says(
                findings,
                Weight::LeftOut,
                t.at(),
                format!("it has {} levels on its decks, and {} is the most", t.is.count(), u8::MAX),
                "Correct it",
            );
        }
        fits
    });
    for t in &mut c.terminal_types {
        let place = (&t.file, t.place);
        let levels = t.is.count();
        let there = |n: &u8| usize::from(*n) <= levels;
        if !t.is.bridged.iter().flatten().all(there) {
            says(findings, Weight::LeftOut, place, format!("bridged: it has {levels} levels, and another is named"), "Correct it");
            t.is.bridged.clear();
            t.is.written.remove("bridged");
        }
        if t.is.pe_level.is_some_and(|n| !there(&n)) {
            says(findings, Weight::LeftOut, place, format!("pe_level: it has {levels} levels, and another is named"), "Correct it");
            t.is.pe_level = None;
            t.is.written.remove("pe_level");
        }
    }
    twice(&mut c.parts, findings, |p| Some(p.is.key()), |p| p.named());
    twice(
        &mut c.part_terminals,
        findings,
        |t| Some((t.is.number(), t.is.terminal.clone())),
        |t| format!("the terminal {} of this part", clip(&t.terminal)),
    );
    let with_file = |o: &Placed<Other>| o.is.key.clone().map(|k| (o.file.clone(), k));
    twice(&mut c.others, findings, with_file, |o| format!("the key `{}`", o.key.as_deref().unwrap_or_default()));
}

/// What is wrong with the points of a symbol: two with one key, or one it names that is not there.
fn points_fault(s: &Symbol) -> Option<String> {
    let mut keys = BTreeSet::new();
    let again = s.definition.connection_points.iter().find(|p| !keys.insert(p.key.to_string()));
    if let Some(p) = again {
        return Some(format!("two terminals have the key `{}`", p.key));
    }
    let gone = s.about.needs_wire.iter().find(|n| !keys.contains(*n))?;
    Some(format!("`needs_wire` names `{}`, and it has no such terminal", clip(gone)))
}

/// The default values, each by its own kind and range. One that can't be used is taken out.
fn defaults(c: &mut Contents, registry: Option<&'static Registry>, findings: &mut Findings) {
    let Some(first) = c.defaults.first() else { return };
    let Some(registry) = registry else {
        return says(findings, Weight::Note, (&first.file, Place::File), NO_REGISTRY.into(), "");
    };
    c.defaults.retain(|d| {
        let text = text::defaults([(d.is.key.as_str(), &d.is.is)]);
        let (mut known, mut fault) = (false, None);
        // One set does not know the values of another.
        for set in registry.sets() {
            match load_in(set, &d.file, &text).problems().first() {
                None => known = true,
                Some(DefaultsError::UnknownKey { .. }) => {}
                Some(DefaultsError::WrongKind { expected, .. }) => fault = Some(format!("`{}` should be {expected}", clip(&d.is.key))),
                Some(DefaultsError::TooDeep { .. }) => fault = Some(format!("`{}` is nested too deep", clip(&d.is.key))),
                Some(_) => fault = Some(format!("`{}` is out of range or not allowed", clip(&d.is.key))),
            }
        }
        if let Some(what) = fault {
            says(findings, Weight::LeftOut, d.at(), what, "");
            return false;
        }
        if !known {
            says(findings, Weight::Note, d.at(), format!("`{}` is not a value that is known, and is not read", clip(&d.is.key)), "");
        }
        known
    });
}

/// What the parts do not say, counted.
fn missing(c: &Contents, findings: &mut Findings) {
    let mut blank: BTreeMap<(&Arc<str>, &str), (usize, Place)> = BTreeMap::new();
    for p in &c.parts {
        let rated = p.is.device_type.as_ref().is_some_and(|t| t.rating_fields().next().is_none() || t.rating().is_some());
        let gaps = [
            ("symbol", p.is.symbols.is_empty()),
            ("device_type", p.is.device_type.is_none()),
            ("rating", !rated && p.is.device_type.is_some()),
            ("width", p.is.width.is_none()),
            ("height", p.is.height.is_none()),
        ];
        for (what, _) in gaps.into_iter().filter(|(_, gap)| *gap) {
            blank.entry((&p.file, what)).or_insert((0, p.place)).0 += 1;
        }
    }
    for ((file, what), (n, first)) in blank {
        let parts = if n == 1 { "1 part has".to_string() } else { format!("{n} parts, this one the first, have") };
        says(findings, Weight::Note, (file, first), format!("{parts} no {what}"), "");
    }
}

/// Libraries with one ID: none of them can be used.
fn same_id(libraries: &mut [Opened], with: &With) {
    const AGAIN: &str = "A library made from another needs an ID of its own";
    let header = |l: &Opened| l.contents.header.clone().filter(|_| !l.findings.refused());
    let headers: Vec<Option<Header>> = libraries.iter().map(header).collect();
    let mut by_id: HashMap<LibraryId, Vec<usize>> = HashMap::new();
    for (i, h) in headers.iter().enumerate() {
        if let Some(h) = h {
            by_id.entry(h.id).or_default().push(i);
        }
    }
    let at: Arc<str> = "library.toml".into();
    for (l, h) in libraries.iter_mut().zip(&headers) {
        let Some(h) = h else { continue };
        if let Some(b) = with.built_in.iter().map(LibraryFile::header).find(|b| b.id == h.id && b.short != h.short) {
            says(&mut l.findings, Weight::Refused, (&at, Place::File), format!("its ID is that of {}", b.name), AGAIN);
        }
        if by_id.get(&h.id).is_some_and(|all| all.len() > 1) {
            says(&mut l.findings, Weight::Refused, (&at, Place::File), "another library that is open has the same ID".into(), AGAIN);
        }
    }
}

/// The keys of the points of a symbol.
type Points = Rc<BTreeSet<String>>;

fn points(d: &ecad_model::Definition) -> Points {
    Rc::new(d.connection_points.iter().map(|p| p.key.to_string()).collect())
}

/// What others can look for in a library.
struct Known {
    /// `None` for one that can't be used.
    id: Option<LibraryId>,
    standard: bool,
    stands_on: Option<LibraryId>,
    uses: BTreeMap<String, LibraryId>,
    symbols: HashMap<String, Points>,
    /// The rows of its lists, as `supply/dc_24`.
    listed: HashSet<String>,
    values: HashSet<String>,
}

/// The keys of the rows of every list.
fn listed(c: &Contents) -> HashSet<String> {
    let of = |list: Listed| each_list!(list, T => T::of(c).iter().map(|t| format!("{}/{}", list.word(), t.is.key())).collect::<Vec<_>>());
    Listed::ALL.into_iter().flat_map(of).collect()
}

impl Known {
    fn of(l: &Opened) -> Known {
        let header = l.contents.header.as_ref().filter(|_| !l.findings.refused());
        Known {
            id: header.map(|h| h.id),
            standard: header.is_some_and(|h| h.stands_on.is_some() || h.id == ISO),
            stands_on: header.and_then(|h| h.stands_on),
            uses: header.map(|h| h.uses.clone()).unwrap_or_default(),
            symbols: l.contents.symbols.iter().map(|s| (s.is.about.key.clone(), points(&s.is.definition))).collect(),
            listed: listed(&l.contents),
            values: l.contents.defaults.iter().map(|d| d.is.key.clone()).collect(),
        }
    }
}

/// A library that is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum At {
    Given(usize),
    BuiltIn(usize),
}

/// Everything that is open.
struct Open {
    given: Vec<Known>,
    built_in: &'static [LibraryFile],
    /// The points of the built-in symbols that were asked for, by library and key, `None` for one that is not there: each is read once.
    read: RefCell<HashMap<(usize, String), Option<Points>>>,
    /// The rows of the lists of each built-in library, as [`Known::listed`].
    listed: OnceCell<Vec<HashSet<String>>>,
}

impl Open {
    fn at(&self, id: LibraryId) -> Option<At> {
        let given = self.given.iter().position(|k| k.id == Some(id)).map(At::Given);
        given.or_else(|| self.built_in.iter().position(|b| b.header().id == id).map(At::BuiltIn))
    }

    /// The library that the one at `at` stands on.
    fn below(&self, at: At) -> Option<LibraryId> {
        match at {
            At::Given(i) => self.given.get(i).and_then(|k| k.stands_on),
            At::BuiltIn(i) => self.built_in.get(i).and_then(|b| b.header().stands_on),
        }
    }

    /// Whether the library `at` has the row `key` in a list, as [`Known::listed`].
    fn has_row(&self, at: At, key: &str) -> bool {
        let keys = |b: &LibraryFile| b.listed_keys().unwrap_or_default();
        match at {
            At::Given(i) => self.given.get(i).is_some_and(|k| k.listed.contains(key)),
            At::BuiltIn(i) => self.listed.get_or_init(|| self.built_in.iter().map(keys).collect()).get(i).is_some_and(|t| t.contains(key)),
        }
    }

    /// The points of symbol `key` of the library `at`.
    fn symbol(&self, at: At, key: &str) -> Option<Points> {
        match at {
            At::Given(i) => self.given.get(i)?.symbols.get(key).cloned(),
            At::BuiltIn(i) => {
                let read = || self.built_in.get(i)?.symbol(key).ok().flatten().map(|s| points(&s.definition));
                self.read.borrow_mut().entry((i, key.to_string())).or_insert_with(read).clone()
            }
        }
    }

    /// What `link` leads to from library `own`, which stands on `layers`.
    fn follow(&self, own: usize, layers: &[At], link: &Link) -> Found {
        let one = |l: At| self.symbol(l, &link.key);
        let read = |points: Option<Points>| points.map_or(Found::No, Found::Symbol);
        match &link.library {
            From::Here => read(one(At::Given(own)).or_else(|| layers.iter().find_map(|l| one(*l)))),
            From::Standard => {
                let given = self.given.iter().enumerate().filter(|(_, k)| k.standard).map(|(i, _)| At::Given(i));
                read(given.chain((0..self.built_in.len()).map(At::BuiltIn)).find_map(one))
            }
            From::Used(word) => match self.given.get(own).and_then(|k| k.uses.get(word)) {
                None => Found::NoWord,
                Some(id) => self.at(*id).map_or(Found::NotOpen, |l| read(one(l))),
            },
        }
    }
}

/// The libraries under library `i`, the nearest first.
fn layers(open: &Open, i: usize, findings: &mut Findings) -> Vec<At> {
    let file: Arc<str> = "library.toml".into();
    let refuse = |findings: &mut Findings, what: &str| {
        says(findings, Weight::Refused, (&file, Place::File), what.into(), "Correct `stands_on`");
        Vec::new()
    };
    let mut out = Vec::new();
    let mut next = open.given.get(i).and_then(|k| k.stands_on);
    while let Some(id) = next {
        let Some(lower) = open.at(id) else {
            let what = format!("the library with the ID {} is not open, and what this one takes from it is not looked for", id.hex());
            says(findings, Weight::Note, (&file, Place::File), what, "");
            break;
        };
        if lower == At::Given(i) || out.contains(&lower) {
            return refuse(findings, "the libraries it stands on lead back to one of them");
        }
        if out.len() == MAX_LAYERS {
            return refuse(findings, &format!("it stands on more than {MAX_LAYERS} others"));
        }
        out.push(lower);
        next = open.below(lower);
    }
    out
}

/// Values of a library that is no layer: it stands on nothing, and nothing that is open stands on it.
fn never_count(library: &mut Opened, open: &Open) {
    let Opened { contents: Contents { header: Some(h), defaults, .. }, findings, .. } = library else { return };
    let Some(d) = defaults.first() else { return };
    let stands_on_it = |at: At| open.below(at) == Some(h.id);
    let all = (0..open.given.len()).map(At::Given).chain((0..open.built_in.len()).map(At::BuiltIn));
    if h.stands_on.is_none() && !all.into_iter().any(stands_on_it) {
        let what = "the library stands on none and none that is open stands on it, so its values never count".into();
        says(findings, Weight::Note, (&d.file, Place::File), what, "Say in the header what it stands on");
    }
}

/// The default values that a standard has to give, as what it stands on gives none. A house style stands on a standard, and gives what
/// differs.
fn no_value(library: &mut Opened, open: &Open, layers: &[At], registry: Option<&'static Registry>) {
    /// The most that are named.
    const NAMED: usize = 8;
    let (Some(registry), [lower]) = (registry, layers) else { return };
    // One that is not open is named already.
    if open.below(*lower).is_some() {
        return;
    }
    let below: HashSet<String> = match *lower {
        At::Given(i) => open.given.get(i).map(|k| k.values.clone()).unwrap_or_default(),
        At::BuiltIn(i) => open.built_in.get(i).and_then(|b| b.value_keys().ok()).unwrap_or_default(),
    };
    let own: HashSet<&str> = library.contents.defaults.iter().map(|d| d.is.key.as_str()).collect();
    let gone: Vec<String> = registry.keys().filter(|k| !below.contains(k) && !own.contains(k.as_str())).collect();
    if !gone.is_empty() {
        let named: Vec<String> = gone.iter().take(NAMED).map(|k| format!("`{k}`")).collect();
        let more = if gone.len() > NAMED { format!(" and {} more", gone.len() - NAMED) } else { String::new() };
        let what = format!("neither this library nor the one it stands on gives a value for {}{more}", named.join(", "));
        says(&mut library.findings, Weight::Note, (&"defaults.toml".into(), Place::File), what, "Give one");
    }
}

/// What a library has under a key that is there below it: a mistake, unless it says that it replaces that.
fn over_the_lower(library: &mut Opened, open: &Open, layers: &[At]) {
    let Opened { contents, findings, .. } = library;
    let below = |key: &str| layers.iter().find_map(|l| open.symbol(*l, key));
    const REPLACE: &str = "Write `replaces` with that key, or give it another key";
    contents.symbols.retain(|s| {
        let is: &Symbol = &s.is;
        match &is.about.replaces {
            None if below(&is.about.key).is_some() => {
                let what = format!("a library below has the symbol `{}`, which stays in use", is.about.key);
                says(findings, Weight::LeftOut, s.at(), what, REPLACE);
                return false;
            }
            None => {}
            Some(key) => match below(key) {
                None => says(findings, Weight::Note, s.at(), format!("`replaces`: no library below has the symbol `{key}`"), ""),
                Some(needed) => {
                    let has = points(&is.definition);
                    let gone: Vec<&str> = needed.difference(&has).map(String::as_str).collect();
                    if !gone.is_empty() {
                        let what = format!("it replaces `{key}`, and lacks its terminals {}", gone.join(", "));
                        says(findings, Weight::Note, s.at(), what, "Add them, or wires on them have nowhere to go");
                    }
                }
            },
        }
        true
    });
    for list in Listed::ALL {
        let there = |key: &str| layers.iter().any(|l| open.has_row(*l, &format!("{}/{key}", list.word())));
        each_list!(list, T => T::of_mut(contents).retain(|t| {
            let clash = t.is.replaces().is_none() && there(t.is.key());
            if clash {
                let what = format!("a library below has the {} `{}`, which stays in use", list.called(), clip(t.is.key()));
                says(findings, Weight::LeftOut, t.at(), what, REPLACE);
            }
            !clash
        }));
    }
}

/// What a link leads to.
enum Found {
    Symbol(Points),
    /// The library is open and has no such symbol.
    No,
    /// The library is not open. That is said once, of the library.
    NotOpen,
    /// `[uses]` has no such word.
    NoWord,
}

/// Every link of the library, each fault once with how many have it.
fn links(library: &mut Opened, open: &Open, own: usize, layers: &[At]) {
    let Opened { contents: c, findings, .. } = library;
    if let Some(h) = &c.header {
        for (word, _) in h.uses.iter().filter(|(_, id)| open.at(**id).is_none()) {
            let what = format!("the library it calls `{word}` is not open, and what is named in it is not looked for");
            says(findings, Weight::Note, (&"library.toml".into(), Place::File), what, "");
        }
    }
    let mut found: HashMap<&Link, Found> = HashMap::new();
    let mut lost: BTreeMap<&Link, (usize, (&Arc<str>, Place))> = BTreeMap::new();
    let of_types = c.terminal_types.iter().flat_map(|t| t.is.symbol.iter().map(|l| (l, t.at())));
    let of_families = c.connector_families.iter().flat_map(|f| f.is.one_piece.iter().map(|l| (l, f.at())));
    let of_parts = c.parts.iter().flat_map(|p| p.is.symbols.iter().map(|l| (l, p.at())));
    for (link, place) in of_types.chain(of_families).chain(of_parts) {
        if matches!(found.entry(link).or_insert_with(|| open.follow(own, layers, link)), Found::No | Found::NoWord) {
            lost.entry(link).or_insert((0, place)).0 += 1;
        }
    }
    for (link, (n, first)) in lost {
        let also = if n == 1 { String::new() } else { format!("; {n} name it, this one the first") };
        match (&link.library, found.get(link)) {
            (From::Used(word), Some(Found::NoWord)) => {
                says(findings, Weight::Note, first, format!("`{link}`: [uses] has no `{word}`{also}"), "Write its ID there");
            }
            _ => says(findings, Weight::Note, first, format!("there is no symbol `{link}`{also}"), "A person will have to pick one"),
        }
    }
    for t in &c.terminal_types {
        levels_drawn(t, findings, |link| match found.get(link) {
            Some(Found::Symbol(points)) => Some(points.clone()),
            Some(_) => None,
            None => match open.follow(own, layers, link) {
                Found::Symbol(points) => Some(points),
                _ => None,
            },
        });
    }
    let parts: HashMap<Number, &[Link]> = c.parts.iter().map(|p| (p.is.number(), p.is.symbols.as_slice())).collect();
    for p in &c.parts {
        for with in p.is.comes_with.iter().chain(&p.is.accessories) {
            let of = Number::new(p.is.line.manufacturer().unwrap_or_default(), with.number.as_str());
            if !parts.contains_key(&of) {
                let what = format!("{} goes with it and is not in this library", with.number);
                says(findings, Weight::Note, p.at(), what, "Correct the number, or add the part");
            }
        }
    }
    let mut told = HashSet::new();
    for t in &c.part_terminals {
        let number = t.is.number();
        match (parts.get(&number), &t.is.point) {
            (None, _) => {
                if told.insert(number) {
                    says(findings, Weight::Note, t.at(), "its part is not in this library".into(), "Correct the number, or add the part");
                }
            }
            // Any of its symbols may be the one that is drawn.
            (Some(symbols), Some(point)) => {
                for link in *symbols {
                    if let Some(Found::Symbol(points)) = found.get(link)
                        && !points.contains(point)
                    {
                        let has = points.iter().map(String::as_str).collect::<Vec<_>>().join(", ");
                        let what = format!("the symbol `{link}` has no point `{}`", clip(point));
                        says(findings, Weight::Note, t.at(), what, &format!("Write one of {has}"));
                    }
                }
            }
            _ => {}
        }
    }
}

/// Whether the symbol of a type draws the levels the type says it has: each has its clamps on the symbol of the whole terminal, and a
/// symbol of its own. `points` gives those of a symbol that is there.
fn levels_drawn(t: &Placed<TerminalType>, findings: &mut Findings, points: impl Fn(&Link) -> Option<Points>) {
    let Some((symbol, whole)) = t.is.symbol.as_ref().and_then(|s| Some((s, points(s)?))) else { return };
    // `.2.1` is clamp 1 of level 2. A symbol with other keys has no levels to compare.
    let level = |key: &String| key.strip_prefix('.')?.split('.').next()?.parse::<usize>().ok();
    let Some(drawn) = whole.iter().filter_map(level).max() else { return };
    let count = t.is.count();
    if drawn != count {
        let what = format!("it has {count} levels, and its symbol `{symbol}` draws {drawn}");
        says(findings, Weight::Note, t.at(), what, "Correct `levels`, or name another symbol");
    } else if count > 1 {
        let own = |n: &usize| Link { library: symbol.library.clone(), key: format!("{}.{n}", symbol.key) };
        let gone: Vec<String> = (1..=count).filter(|n| points(&own(n)).is_none()).map(|n| format!("`{}`", own(&n))).collect();
        if !gone.is_empty() {
            let what = format!("there is no symbol {}, which would draw a level of it alone", gone.join(", "));
            says(findings, Weight::Note, t.at(), what, "Add it");
        }
    }
}
