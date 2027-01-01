//! What stands on what inside `ecad-electrical`: ten parts ([`Part`], [`PLACES`]). A file uses its own part and
//! those before it, never one after it (`docs/design/electrical-modules.md`). Uses of a later part that are still there are the
//! list [`ALLOWED`], pairs of files; it only gets shorter.
//!
//! Textual, like the other guards: it reads the module files from `lib.rs` on, with comments, texts and `#[cfg(test)]` code left
//! out, and takes each `use` and each path to where the thing is defined, through `pub use` too. A `pub use` by itself is a door
//! and no use: whoever goes through it uses what stands behind it.
//!
//! What it can't see:
//! - a method or a field used on a value: the type is seen where it is named, not each call on it;
//! - a type nobody writes down, such as what a function of another file returns;
//! - which of two things is meant when a module and a function have one name and nothing follows it: it takes the function;
//! - a function handed over by its bare name that came in through a `pub use` or a `*`, as a local value can have that name. Its
//!   calls are seen, and so is a name brought in by a `use` of the file's own;
//! - a name that a macro puts together. A path written inside a macro's call or definition is seen, and so is what a call at the
//!   top of a file declares with `pub`. A path whose end it can't find counts for the module it stops in;
//! - what comes from another crate through one of these files: that is no use of the file.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::PathBuf;

use serde_json::Value;

use allowed::{ALLOWED, ALLOWED_PAIRS};

mod allowed;

/// The crate this check is for.
const CRATE: &str = "ecad-electrical";

/// A part of `ecad-electrical`, the first one first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Part {
    /// Sentences, languages, errors, how input is read.
    Words,
    /// Symbols, types, defaults: what a project draws with.
    Library,
    /// Devices, places, strips, connectors, wires, cables, PLC slots and channels, enclosures: what is there, what it is called, what belongs to what.
    Equipment,
    /// What conducts to what, what feeds a wire, load, protection, volt drop, heat.
    Circuits,
    /// Lines, symbol texts, wire labels, a cable's look, cross references, PLC frames.
    OnTheSheet,
    /// Parts, wires, cables, terminals, inputs and outputs, the plan of a strip, tag tables.
    Lists,
    /// Layout, holes, the exchange with 3D.
    Panel,
    /// Pages, frames, title blocks, revisions, printed lists.
    Book,
    /// What is wrong, and where.
    Checks,
    /// What a person or an agent does.
    Commands,
}

/// The part of each folder and file under `src/`. The nearest one counts: a file's own line, else the folder it is in, else the
/// folder around that. A new folder or file at the top needs a line here.
const PLACES: &[(Part, &[&str])] = &[
    (
        Part::Words,
        &[
            "checks/about.rs",
            "checks/counted.rs",
            "checks/sentence.rs",
            "commands/input.rs",
            "commands/request.rs",
            "dev.rs",
            "error.rs",
            "fields.rs",
            "hover.rs",
            "lib.rs",
            "lists/sheet.rs",
            "phrases.rs",
            "reports/quantity.rs",
            "reports/table.rs",
            "required_fields/names.rs",
            "user_fields.rs",
        ],
    ),
    (
        Part::Library,
        &[
            "cables/cores.rs",
            "cables/typed_sizes.rs",
            "commands/parameters.rs",
            "connectors/catalogue.rs",
            "connectors/families.rs",
            "connectors/pins.rs",
            "defaults",
            "devices/prefixes.rs",
            "devices/ratings/dataset.rs",
            "devices/ratings/parse.rs",
            "devices/typed_supply.rs",
            "language",
            "locations/aspects.rs",
            "plc/points.rs",
            "plc/slot_kind.rs",
            "plc/types.rs",
            "references/devices/drawn.rs",
            "releases/columns.rs",
            "reports/typed.rs",
            "styles",
            "symbols",
            "terminal_strips/terminal_blocks.rs",
            "wires/supplies.rs",
        ],
    ),
    (
        Part::Equipment,
        &[
            "cables",
            "checks/check.rs",
            "checks/drawn_at.rs",
            "checks/key.rs",
            "circuits/pairs.rs",
            "circuits/subject.rs",
            "connectors",
            "continuations/names.rs",
            "devices",
            "images/lost.rs",
            "locations",
            "pages/checked.rs",
            "pages/fix.rs",
            "pages/numbers.rs",
            "panel/fix.rs",
            "panel/geometry.rs",
            "panel/mod.rs",
            "panel/names.rs",
            "panel/part_view.rs",
            "panel/shape.rs",
            "panel/terminals.rs",
            "plc",
            "properties/row.rs",
            "references/devices/classify.rs",
            "references/devices/parse.rs",
            "reports/owner.rs",
            "symbols/locked.rs",
            "symbols/out_of_date.rs",
            "styles/custom_on.rs",
            "symbols/poles.rs",
            "symbols/reps.rs",
            "symbols/rules.rs",
            "terminal_strips",
            "wires/by_hand.rs",
            "wires/kept_number.rs",
            "wires/mod.rs",
            "wires/new_potential.rs",
            "wires/routes.rs",
            "wires/words.rs",
        ],
    ),
    (
        Part::Circuits,
        &[
            "circuits",
            "devices/rated.rs",
            "devices/supply.rs",
            "panel/heat.rs",
            "panel/heat_facts.rs",
            "styles/custom.rs",
            "styles/figures.rs",
            "styles/users.rs",
            "wires/draws.rs",
            "wires/followed.rs",
            "wires/given.rs",
            "wires/incoming.rs",
            "wires/minimum.rs",
            "wires/pulses.rs",
        ],
    ),
    (
        Part::OnTheSheet,
        &[
            "cables/asked.rs",
            "cables/cable_marks.rs",
            "cables/free_cores.rs",
            "cables/hover.rs",
            "cables/layout.rs",
            "cables/marks.rs",
            "cables/slash.rs",
            "cables/words.rs",
            "connectors/view.rs",
            "continuations",
            "devices/beside.rs",
            "devices/deleted.rs",
            "devices/hover.rs",
            "devices/merge",
            "devices/merge.rs",
            "devices/network_page.rs",
            "devices/next_symbol.rs",
            "devices/placing.rs",
            "devices/point_headings.rs",
            "devices/symbol_page.rs",
            "devices/text_place.rs",
            "devices/texts.rs",
            "devices/view.rs",
            "locations/name_place.rs",
            "plc/draw",
            "plc/draw.rs",
            "plc/drawn_overview.rs",
            "plc/sheets.rs",
            "properties/view.rs",
            "plc/texts.rs",
            "references",
            "symbols/offers.rs",
            "symbols/proposals.rs",
            "terminal_strips/jumper_bars.rs",
            "terminal_strips/level_ticks.rs",
            "title_blocks/reach.rs",
            "views/inputs.rs",
            "wires",
        ],
    ),
    (
        Part::Lists,
        &[
            "devices/device_list",
            "devices/device_list.rs",
            "plc/exchange.rs",
            "plc/iolist.rs",
            "plc/tagtable.rs",
            "plc/testsheet.rs",
            "plc/variables_only.rs",
            "reports",
            "terminal_strips/rule.rs",
            "terminal_strips/strip_acc.rs",
            "terminal_strips/strip_model.rs",
        ],
    ),
    (Part::Panel, &["panel"]),
    (
        Part::Book,
        &["images", "pages", "releases/clouds.rs", "releases/compare.rs", "releases/revisions.rs", "terminal_strips/pages.rs", "title_blocks"],
    ),
    (
        Part::Checks,
        &[
            "checks",
            "circuits/rows.rs",
            "panel/checks.rs",
            "panel/from_3d/rows.rs",
            "plc/checks.rs",
            "releases",
            "required_fields",
            "styles/checks.rs",
            "terminal_strips/checks.rs",
            "title_blocks/checks.rs",
            "views",
        ],
    ),
    (
        Part::Commands,
        &[
            "cables/commands",
            "checks/commands.rs",
            "circuits/commands.rs",
            "circuits/heat_command.rs",
            "circuits/power_command.rs",
            "circuits/powergroup_command.rs",
            "commands",
            "connectors/commands.rs",
            "continuations/commands.rs",
            "devices/commands",
            "images/commands.rs",
            "lists",
            "locations/commands",
            "merge.rs",
            "numbering",
            "pages/commands",
            "panel/commands",
            "panel/from_3d/link.rs",
            "panel/from_3d/step.rs",
            "plc/commands",
            "properties",
            "references/commands",
            "releases/output_sets.rs",
            "reports/commands",
            "required_fields/commands.rs",
            "styles/commands",
            "symbols/builder.rs",
            "symbols/commands.rs",
            "symbols/lock.rs",
            "symbols/starter_update.rs",
            "template.rs",
            "terminal_strips/commands",
            "terminal_strips/ends.rs",
            "wires/commands",
        ],
    ),
];

/// The uses of a later part in `ecad-electrical` that are not on the list, and what is wrong with the table and the list.
pub(crate) fn violations(meta: &Value) -> Result<Vec<String>, String> {
    let packages = meta["packages"].as_array().ok_or("cargo metadata: no packages")?;
    let Some(package) = packages.iter().find(|p| p["name"].as_str() == Some(CRATE)) else { return Ok(Vec::new()) };
    let manifest = PathBuf::from(package["manifest_path"].as_str().unwrap_or_default());
    let src = manifest.with_file_name("src");
    let mut paths = Vec::new();
    crate::rust_files(&src, &mut paths);
    let mut files = BTreeMap::new();
    for path in paths {
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let rel = path.strip_prefix(&src).unwrap_or(&path).to_string_lossy().replace('\\', "/");
        files.insert(rel, text);
    }
    Ok(problems(&files, PLACES, ALLOWED, ALLOWED_PAIRS))
}

/// The problems of the crate whose sources are `files` (path under `src/`, text), with the table `places` and the list `allowed`,
/// which is to be `pairs` long.
fn problems(files: &BTreeMap<String, String>, places: &[(Part, &[&str])], allowed: &[(&str, &[&str])], pairs: usize) -> Vec<String> {
    let at = |rel: &str| format!("crates/{CRATE}/src/{rel}");
    let table = "PLACES in tools/xtask/src/electrical_parts.rs";
    let list = "ALLOWED in tools/xtask/src/electrical_parts/allowed.rs";
    let mut out = Vec::new();
    let parts: HashMap<&str, Part> = places.iter().flat_map(|(part, of)| of.iter().map(|p| (*p, *part))).collect();
    for place in parts.keys().collect::<BTreeSet<_>>() {
        if !files.keys().any(|f| f == place || f.strip_prefix(*place).is_some_and(|rest| rest.starts_with('/'))) {
            out.push(format!("{}: in the table of parts ({table}) but not there; take its line out", at(place)));
        }
    }
    let read = Sources::read(files);
    let mut part_of = HashMap::new();
    for module in &read.modules {
        match part(&parts, module.file) {
            Some(part) => {
                part_of.insert(module.file, part);
            }
            None => out.push(format!("{}: has no part; give it or its folder one in {table}", at(module.file))),
        }
    }
    let listed: Vec<(&str, &str)> = allowed.iter().flat_map(|(from, to)| to.iter().map(|t| (*from, *t))).collect();
    let mut needed = HashSet::new();
    for ((from, to), found) in &read.uses() {
        let (Some(own), Some(theirs)) = (part_of.get(from), part_of.get(to)) else { continue };
        if theirs <= own {
            continue;
        }
        if listed.contains(&(*from, *to)) {
            needed.insert((*from, *to));
            continue;
        }
        let names = found.names.iter().copied().collect::<Vec<_>>().join(", ");
        out.push(format!(
            "{}:{}: uses {names} of {to}, a later part ({own:?} uses {theirs:?}); a file uses its own part and those before it (docs/design/electrical-modules.md)",
            at(from),
            found.line,
        ));
    }
    let mut seen = HashSet::new();
    for pair in &listed {
        if !seen.insert(pair) {
            out.push(format!("{} -> {}: twice in the list ({list}); take one out", pair.0, pair.1));
        } else if !needed.contains(pair) {
            out.push(format!("{} -> {}: in the list ({list}) but no longer needed; take it out", pair.0, pair.1));
        }
    }
    if listed.len() > pairs {
        out.push(format!("the list ({list}) has {} pairs of files and may have {pairs}: it gets shorter, not longer", listed.len()));
    } else if listed.len() < pairs {
        out.push(format!("the list ({list}) has {} pairs of files; write that number in ALLOWED_PAIRS, which says {pairs}", listed.len()));
    }
    out
}

/// The part of `file`: its own line in the table, else that of the nearest folder around it.
fn part(parts: &HashMap<&str, Part>, file: &str) -> Option<Part> {
    let folders = file.rmatch_indices('/').filter_map(|(i, _)| file.get(..i));
    std::iter::once(file).chain(folders).find_map(|place| parts.get(place).copied())
}

/// What one file uses of another: the first line that does, and the names.
#[derive(Default)]
struct Found<'a> {
    line: usize,
    names: BTreeSet<&'a str>,
}

/// One name a `use` brings in, or all of a module (`*`).
struct Import<'a> {
    path: Vec<&'a str>,
    /// The name it has here; `None` for `*`.
    name: Option<&'a str>,
    /// Handed on (`pub use`, `pub(crate) use`).
    public: bool,
    line: usize,
    /// The block it holds in, as places in the file's words; `None` at the top of the file.
    block: Option<(usize, usize)>,
}

/// A path the code names outside a `use`.
struct Mention<'a> {
    path: Vec<&'a str>,
    line: usize,
    /// Its place in the file's words.
    place: usize,
    /// A single name that can only be a thing, not a local value: it has a capital, or is called.
    thing: bool,
}

/// One file of the crate, read.
struct Module<'a> {
    file: &'a str,
    parent: usize,
    kids: HashMap<&'a str, usize>,
    /// What is defined at the top of the file.
    defines: HashSet<&'a str>,
    imports: Vec<Import<'a>>,
    mentions: Vec<Mention<'a>>,
}

/// Where a path leads.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Reached<'a> {
    /// A thing, by the module that defines it.
    Thing(usize, &'a str),
    Module(usize),
    /// Another crate.
    Outside,
    /// Not found: the module the path stops in, and the name it looked for there.
    Lost(usize, &'a str),
}

/// The files of a crate, by its `mod` lines from `lib.rs` on; `lib.rs` is the first.
struct Sources<'a> {
    modules: Vec<Module<'a>>,
}

impl<'a> Sources<'a> {
    fn read(files: &'a BTreeMap<String, String>) -> Sources<'a> {
        let mut modules = Vec::new();
        let mut open = vec![("lib.rs".to_string(), "", 0)];
        while let Some((rel, name, parent)) = open.pop() {
            let Some((file, text)) = files.get_key_value(&rel) else { continue };
            let words = without_tests(words(text));
            let (module, kids) = read_module(file, parent, &words);
            let own = modules.len();
            modules.push(module);
            if own != parent {
                let up: &mut Module = &mut modules[parent];
                up.kids.insert(name, own);
            }
            // A file `a.rs` has its modules in `a/`; `lib.rs` and `mod.rs` beside themselves.
            let stem = file.strip_suffix("mod.rs").or_else(|| file.strip_suffix("lib.rs"));
            let folder = stem.map_or_else(|| format!("{}/", file.trim_end_matches(".rs")), str::to_string);
            for kid in kids {
                let beside = format!("{folder}{kid}.rs");
                let path = if files.contains_key(&beside) { beside } else { format!("{folder}{kid}/mod.rs") };
                open.push((path, kid, own));
            }
        }
        Sources { modules }
    }

    /// Which file uses which, by where the things are defined.
    fn uses(&self) -> BTreeMap<(&'a str, &'a str), Found<'a>> {
        let mut out: BTreeMap<(&str, &str), Found> = BTreeMap::new();
        for (own, module) in self.modules.iter().enumerate() {
            let mut hit = |reached: Reached<'a>, line: usize| {
                let (Reached::Thing(at, name) | Reached::Lost(at, name)) = reached else { return };
                if at != own {
                    let found = out.entry((module.file, self.modules[at].file)).or_default();
                    found.line = if found.names.is_empty() { line } else { found.line.min(line) };
                    found.names.insert(name);
                }
            };
            for import in module.imports.iter().filter(|i| !i.public) {
                match self.imported(own, import, &[], &mut Vec::new()) {
                    // The names of a module brought in whole count where the code has them.
                    Reached::Lost(..) if import.name.is_none() => {}
                    reached => hit(reached, import.line),
                }
            }
            let globs = module.imports.iter().any(|i| i.name.is_none());
            let mut known: HashMap<(&[&str], Option<usize>), Reached> = HashMap::new();
            for mention in &module.mentions {
                let Some((head, rest)) = mention.path.split_first() else { continue };
                let inner = module.imports.iter().enumerate().filter(|(_, i)| i.name == Some(*head));
                let inner = inner.filter(|(_, i)| i.block.is_some_and(|(from, to)| (from..to).contains(&mention.place)));
                let inner = inner.max_by_key(|(_, i)| i.block).map(|(n, _)| n);
                // A name alone is counted at the file's own `use`; a local value may have the name of one handed on.
                let alone = rest.is_empty();
                let private = |i: &Import| i.name == Some(*head) && !i.public && i.block.is_none();
                if alone && (!mention.thing || inner.is_some() || module.defines.contains(head) || module.imports.iter().any(private)) {
                    continue;
                }
                let start = matches!(*head, "crate" | "self" | "super");
                let brought = inner.is_some() || module.imports.iter().any(|i| i.name == Some(*head));
                if !(start && !alone || brought || module.kids.contains_key(head) || globs && !module.defines.contains(head)) {
                    continue;
                }
                let reached = *known.entry((&mention.path, inner)).or_insert_with(|| match inner {
                    Some(n) => self.imported(own, &module.imports[n], rest, &mut Vec::new()),
                    None => self.reach(own, &mention.path, &mut Vec::new()),
                });
                hit(reached, mention.line);
            }
        }
        out
    }

    /// Where `rest` leads from what `import`, a `use` of the module `at`, brings in.
    fn imported(&self, at: usize, import: &Import<'a>, rest: &[&'a str], seen: &mut Vec<(usize, &'a str)>) -> Reached<'a> {
        let path: Vec<&str> = import.path.iter().chain(rest).copied().collect();
        let reached = self.reach(at, &path, seen);
        let own = matches!(path.first(), Some(&("crate" | "self" | "super")));
        // A first name that is none of ours is another crate.
        if matches!(reached, Reached::Lost(m, name) if m == at && !own && path.first() == Some(&name)) { Reached::Outside } else { reached }
    }

    /// Where `path`, written in the module `at`, leads. `seen` holds the names asked for on the way, so that two modules that
    /// hand on each other's names end.
    fn reach(&self, at: usize, path: &[&'a str], seen: &mut Vec<(usize, &'a str)>) -> Reached<'a> {
        let mut module = at;
        for (n, name) in path.iter().enumerate() {
            let here = &self.modules[module];
            match *name {
                "crate" => module = 0,
                "self" => {}
                "super" => module = here.parent,
                name => match here.kids.get(name) {
                    Some(kid) if n + 1 < path.len() || !here.defines.contains(name) => module = *kid,
                    _ if here.defines.contains(name) => return Reached::Thing(module, name),
                    _ => return self.handed_on(module, name, path.get(n + 1..).unwrap_or_default(), seen),
                },
            }
        }
        Reached::Module(module)
    }

    /// Where `name`, and then `rest`, leads when the module `at` does not define it but brings it in.
    fn handed_on(&self, at: usize, name: &'a str, rest: &[&'a str], seen: &mut Vec<(usize, &'a str)>) -> Reached<'a> {
        let lost = Reached::Lost(at, name);
        if seen.contains(&(at, name)) {
            return lost;
        }
        seen.push((at, name));
        let imports = &self.modules[at].imports;
        if let Some(import) = imports.iter().find(|i| i.name == Some(name) && i.block.is_none()) {
            return self.imported(at, import, rest, seen);
        }
        let mut outside = false;
        for import in imports.iter().filter(|i| i.name.is_none()) {
            let ours = import.path.first().is_some_and(|first| {
                let here = &self.modules[at];
                matches!(*first, "crate" | "self" | "super")
                    || here.kids.contains_key(first)
                    || here.imports.iter().any(|i| i.name == Some(*first) && i.block.is_none())
            });
            let whole = if ours { self.imported(at, import, &[], &mut seen.clone()) } else { Reached::Outside };
            match whole {
                Reached::Module(from) if from != at => {
                    let whole: Vec<&str> = std::iter::once(name).chain(rest.iter().copied()).collect();
                    let reached = self.reach(from, &whole, seen);
                    match reached {
                        Reached::Lost(m, n) if m == from && n == name => {}
                        reached => return reached,
                    }
                }
                Reached::Outside => outside = true,
                _ => {}
            }
        }
        if outside { Reached::Outside } else { lost }
    }
}

/// A word or a sign of the code, with its line. A text is one `"`.
#[derive(Clone, Copy)]
struct Word<'a> {
    text: &'a str,
    line: usize,
}

impl Word<'_> {
    fn is_name(&self) -> bool {
        self.text.starts_with(|c: char| c == '_' || c.is_ascii_alphabetic())
    }
}

/// The words of `text`, without its comments, the insides of its texts, and its lifetimes.
fn words(text: &str) -> Vec<Word<'_>> {
    let bytes = text.as_bytes();
    let byte = |i: usize| bytes.get(i).copied().unwrap_or_default();
    let mut out = Vec::new();
    let (mut i, mut line) = (0, 1);
    while i < bytes.len() {
        let start = i;
        let mut keep = None;
        match byte(i) {
            b'/' if byte(i + 1) == b'/' => {
                while i < bytes.len() && byte(i) != b'\n' {
                    i += 1;
                }
            }
            b'/' if byte(i + 1) == b'*' => {
                let mut depth = 0;
                while i < bytes.len() {
                    match (byte(i), byte(i + 1)) {
                        (b'/', b'*') => (depth, i) = (depth + 1, i + 2),
                        (b'*', b'/') => (depth, i) = (depth - 1, i + 2),
                        _ => i += 1,
                    }
                    if depth == 0 {
                        break;
                    }
                }
            }
            b'"' => {
                i = text_end(bytes, i);
                keep = Some("\"");
            }
            b'\'' => {
                // `'a'`, `'\n'`, `'é'` are characters; `'a` alone is a lifetime.
                let wide = text.get(i + 1..).and_then(|t| t.chars().next()).map_or(1, char::len_utf8);
                if byte(i + 1) == b'\\' {
                    i += 3;
                    while i < bytes.len() && byte(i) != b'\'' {
                        i += 1;
                    }
                    i += 1;
                } else if byte(i + 1 + wide) == b'\'' {
                    i += 2 + wide;
                } else {
                    i += 1;
                    while byte(i) == b'_' || byte(i).is_ascii_alphanumeric() {
                        i += 1;
                    }
                }
            }
            c if c == b'_' || c.is_ascii_alphanumeric() => {
                while byte(i) == b'_' || byte(i).is_ascii_alphanumeric() {
                    i += 1;
                }
                let word = text.get(start..i).unwrap_or_default();
                let raw = matches!(word, "r" | "br");
                let mut quote = i;
                while raw && byte(quote) == b'#' {
                    quote += 1;
                }
                if raw && byte(quote) == b'"' {
                    let end = format!("\"{}", "#".repeat(quote - i));
                    i = text.get(quote + 1..).and_then(|t| t.find(&end)).map_or(bytes.len(), |n| quote + 1 + n + end.len());
                    keep = Some("\"");
                } else if word == "b" && byte(i) == b'"' {
                    i = text_end(bytes, i);
                    keep = Some("\"");
                } else {
                    keep = Some(word);
                }
            }
            b':' if byte(i + 1) == b':' => {
                i += 2;
                keep = Some("::");
            }
            b'.' if byte(i + 1) == b'.' => {
                i += 2;
                keep = Some("..");
            }
            c => {
                i += 1;
                if c.is_ascii_graphic() {
                    keep = text.get(start..i);
                }
            }
        }
        out.extend(keep.map(|text| Word { text, line }));
        line += bytes.get(start..i).unwrap_or_default().iter().filter(|b| **b == b'\n').count();
    }
    out
}

/// The place after the text that opens at `start`.
fn text_end(bytes: &[u8], start: usize) -> usize {
    let mut i = start + 1;
    while i < bytes.len() && bytes[i] != b'"' {
        i += if bytes[i] == b'\\' { 2 } else { 1 };
    }
    i + 1
}

/// How much `word` changes the depth of brackets.
fn deeper(word: &Word) -> i32 {
    match word.text {
        "(" | "[" | "{" => 1,
        ")" | "]" | "}" => -1,
        _ => 0,
    }
}

/// `words` without what stands under `#[cfg(test)]`.
fn without_tests(words: Vec<Word<'_>>) -> Vec<Word<'_>> {
    const MARK: [&str; 7] = ["#", "[", "cfg", "(", "test", ")", "]"];
    let mut out = Vec::with_capacity(words.len());
    let mut i = 0;
    while let Some(word) = words.get(i) {
        if word.text != "#" || !words.get(i..i + MARK.len()).is_some_and(|w| w.iter().map(|w| w.text).eq(MARK)) {
            out.push(*word);
            i += 1;
            continue;
        }
        i += MARK.len();
        // To the end of the item: its closing brace, or a `;` or `,` outside all brackets.
        let mut depth = 0;
        while let Some(word) = words.get(i) {
            let change = deeper(word);
            if depth == 0 && change < 0 {
                break;
            }
            i += 1;
            depth += change;
            if depth == 0 && matches!(word.text, "}" | ";" | ",") {
                break;
            }
        }
    }
    out
}

/// Reads the words of one file: the module, and the names of the files it has as modules.
fn read_module<'a>(file: &'a str, parent: usize, words: &[Word<'a>]) -> (Module<'a>, Vec<&'a str>) {
    let text = |i: usize| words.get(i).map_or("", |w| w.text);
    let name = |i: usize| words.get(i).filter(|w| w.is_name()).map(|w| w.text);
    let mut module = Module { file, parent, kids: HashMap::new(), defines: HashSet::new(), imports: Vec::new(), mentions: Vec::new() };
    let mut kids = Vec::new();
    // The end of each block, by its opening brace.
    let (mut open, mut ends) = (Vec::new(), HashMap::new());
    for (i, word) in words.iter().enumerate() {
        match word.text {
            "{" => open.push(i),
            "}" => ends.extend(open.pop().map(|from| (from, i))),
            _ => {}
        }
    }
    let mut depth = 0;
    // The end of a macro's call at the top of the file: what it declares with `pub` is the file's.
    let mut call_end = 0;
    let mut i = 0;
    while let Some(word) = words.get(i) {
        depth += deeper(word);
        match word.text {
            "{" => open.push(i),
            "}" => {
                open.pop();
            }
            "use" if text(i + 1) != "<" => {
                let public = i > 0 && matches!(text(i - 1), "pub" | ")");
                let block = open.last().map(|from| (*from, ends.get(from).copied().unwrap_or(words.len())));
                let mut end = i + 1;
                while end < words.len() && text(end) != ";" {
                    end += 1;
                }
                let mut found = Vec::new();
                brought_in(words.get(i + 1..end).unwrap_or_default(), &[], &mut found);
                module.imports.extend(found.into_iter().map(|(path, name)| Import { path, name, public, line: word.line, block }));
                i = end;
                continue;
            }
            "fn" | "struct" | "enum" | "union" | "const" | "static" | "type" | "trait" | "mod" if depth == 0 || i < call_end => {
                let called = if text(i + 1) == "mut" { name(i + 2) } else { name(i + 1) };
                let declared = i >= call_end || i > 0 && matches!(text(i - 1), "pub" | ")");
                match called {
                    Some("fn" | "unsafe" | "async" | "extern") | None => {}
                    Some(kid) if word.text == "mod" && text(i + 2) == ";" => kids.push(kid),
                    Some(called) if declared => {
                        module.defines.insert(called);
                    }
                    Some(_) => {}
                }
            }
            "macro_rules" if text(i + 1) == "!" => module.defines.extend(name(i + 2)),
            "!" if depth == 0 && i >= call_end && i > 0 && words[i - 1].is_name() && matches!(text(i + 1), "(" | "[" | "{") => {
                let mut inside = 0;
                call_end = i + 1;
                while let Some(word) = words.get(call_end) {
                    inside += deeper(word);
                    call_end += 1;
                    if inside == 0 {
                        break;
                    }
                }
            }
            _ => {}
        }
        let begins = word.is_name() && (i == 0 || !matches!(text(i - 1), "." | "::" | "fn" | "mod"));
        if begins {
            let place = i;
            let mut path = vec![word.text];
            while text(i + 1) == "::" && name(i + 2).is_some() {
                path.extend(name(i + 2));
                i += 2;
            }
            let next = text(i + 1);
            let thing = next != ":" && (matches!(next, "(" | "!") || word.text.starts_with(|c: char| c.is_ascii_uppercase()));
            module.mentions.push(Mention { path, line: word.line, place, thing });
        }
        i += 1;
    }
    (module, kids)
}

/// The names the tree of a `use` brings in: each with its whole path, and `None` for `*`.
fn brought_in<'a>(tree: &[Word<'a>], before: &[&'a str], out: &mut Vec<(Vec<&'a str>, Option<&'a str>)>) {
    let mut path = before.to_vec();
    let mut i = 0;
    while let Some(word) = tree.get(i) {
        match word.text {
            "::" => {}
            "*" => {
                out.push((path, None));
                return;
            }
            "{" => {
                let (mut depth, mut from) = (0, i + 1);
                for (n, word) in tree.iter().enumerate().skip(i) {
                    depth += deeper(word);
                    if (depth == 1 && word.text == ",") || depth == 0 {
                        brought_in(tree.get(from..n).unwrap_or_default(), &path, out);
                        from = n + 1;
                    }
                    if depth == 0 {
                        break;
                    }
                }
                return;
            }
            "as" => {
                out.push((path, tree.get(i + 1).map(|w| w.text)));
                return;
            }
            // `a::{self}` is `a`.
            "self" if !path.is_empty() => {}
            name => path.push(name),
        }
        i += 1;
    }
    if path.len() > before.len() || tree.iter().any(|w| w.text == "self") {
        let name = path.last().copied();
        out.push((path, name));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PARTS: &[(Part, &[&str])] = &[
        (Part::Words, &["lib.rs", "said.rs"]),
        (Part::Equipment, &["wires"]),
        (Part::Checks, &["checks"]),
        (Part::Commands, &["wires/commands.rs"]),
    ];

    /// A small crate: a rule file, its commands, a list of checks and the words they share; `wires` is the rule file's text.
    fn sources(wires: &str) -> BTreeMap<String, String> {
        let files = [
            ("lib.rs", "pub mod checks;\npub mod said;\npub mod wires;\n"),
            ("said.rs", "pub struct Sentence;\n"),
            ("wires/mod.rs", wires),
            ("wires/commands.rs", "use super::*;\npub fn cut() { join(); }\n"),
            (
                "checks/mod.rs",
                "mod kept;\npub use kept::{Checks, Kind::*, listed};\npub use crate::said::Sentence;\npub use ecad_model::{Finding, checks::*};\npub struct Row;\n",
            ),
            ("checks/kept.rs", "use crate::wires::join;\npub struct Checks;\npub enum Kind { Open }\npub fn listed() { join(); }\n"),
        ];
        files.map(|(file, text)| (file.to_string(), text.to_string())).into()
    }

    /// What the check says of that crate, with nothing on the list.
    fn said(wires: &str) -> Vec<String> {
        problems(&sources(&format!("pub mod commands;\npub fn join() {{}}\n{wires}")), PARTS, &[], 0)
    }

    #[test]
    fn a_use_of_a_later_part_fails_with_its_line_and_both_parts() {
        let found = said("fn f() {\n    crate::checks::Row;\n}\n");
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("crates/ecad-electrical/src/wires/mod.rs:4: uses Row of checks/mod.rs"), "{found:?}");
        assert!(found[0].contains("Equipment uses Checks"), "{found:?}");
        assert_eq!(said("use crate::said::Sentence;\nfn f(s: Sentence) {}\n"), Vec::<String>::new());
    }

    #[test]
    fn a_name_is_followed_to_the_file_that_defines_it() {
        for (wires, file) in [
            ("use crate::checks::Checks;", "checks/kept.rs"),
            ("use crate::checks::{self, Row};", "checks/mod.rs"),
            ("use crate::checks;\nfn f() { checks::listed(); }", "checks/kept.rs"),
            ("use crate::checks as c;\nfn f() { let x: Vec<c::Checks>; }", "checks/kept.rs"),
            ("use crate::checks::*;\nfn f() { listed(); }", "checks/kept.rs"),
            ("fn f() {\n    use crate::checks as c;\n    c::listed();\n}", "checks/kept.rs"),
            ("pub use crate::checks::Row;\nfn f(r: Row) {}", "checks/mod.rs"),
            ("fn f() { say!(\"{}\", crate::checks::Row); }", "checks/mod.rs"),
            ("fn f() { for i in 0..crate::checks::listed() {} }", "checks/kept.rs"),
            ("fn f() { commands::cut(); }", "wires/commands.rs"),
            ("fn f() { self::commands::cut(); }", "wires/commands.rs"),
            ("fn f() { crate::checks::kept::Lost; }", "checks/kept.rs"),
        ] {
            let found = said(wires);
            assert_eq!(found.len(), 1, "{wires}: {found:?}");
            assert!(found[0].contains(&format!(" of {file}, ")), "{wires}: {found:?}");
        }
    }

    #[test]
    fn what_is_no_use_of_a_later_part_passes() {
        for wires in [
            // A door, what comes through one from an earlier part, and what another crate defines.
            "pub use crate::checks::Row;",
            "use crate::checks::Sentence;",
            "use crate::checks::Finding;",
            "// crate::checks::Row\n/* crate::checks::Row /* and */ crate::checks::Row */",
            "const A: &str = \"crate::checks::Row\";\nconst B: &str = r#\"\"crate::checks::Row\"#;",
            "const A: char = '\"';\nfn f<'a>(x: &'a str) {}\nconst B: char = '\\'';\nconst C: char = '\"';",
            "#[cfg(test)]\nmod tests { use crate::checks::Row; }",
            "#[cfg(test)]\nfn f(x: [u8; 2]) -> crate::checks::Row { Row }\nfn g() {}",
            // A local value with the name of a thing that is handed on, and a field.
            "pub use crate::checks::listed;\nfn f(listed: u8) -> u8 { listed + x.listed }",
        ] {
            assert_eq!(said(wires), Vec::<String>::new(), "{wires}");
        }
        // After code that is only for tests, the rest is read.
        assert_eq!(said("#[cfg(test)]\nfn f() { g() }\nfn g() { crate::checks::Row; }").len(), 1);
    }

    #[test]
    fn a_file_with_no_part_fails_and_so_does_a_part_for_no_file() {
        let mut files = sources("pub mod commands;\npub fn join() {}\n");
        files.insert("lib.rs".into(), "pub mod checks;\npub mod plates;\npub mod said;\npub mod wires;\n".into());
        files.insert("plates.rs".into(), "pub struct Plate;\n".into());
        let found = problems(&files, PARTS, &[], 0);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("crates/ecad-electrical/src/plates.rs: has no part"), "{found:?}");
        let with = [PARTS, &[(Part::Lists, &["plates.rs", "panel"])]].concat();
        let found = problems(&files, &with, &[], 0);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("crates/ecad-electrical/src/panel: in the table of parts"), "{found:?}");
    }

    #[test]
    fn the_list_allows_what_it_names_and_only_gets_shorter() {
        let files = sources("pub mod commands;\npub fn join() { crate::checks::Row; }\n");
        let row: (&str, &[&str]) = ("wires/mod.rs", &["checks/mod.rs"]);
        assert_eq!(problems(&files, PARTS, &[row], 1), Vec::<String>::new());
        for (allowed, pairs, says) in [
            // An entry nobody needs, one that is there twice, a list longer than its number, and one that got shorter.
            (vec![row, ("wires/mod.rs", &["checks/kept.rs"][..])], 2, "wires/mod.rs -> checks/kept.rs: in the list"),
            (vec![row, row], 2, "wires/mod.rs -> checks/mod.rs: twice in the list"),
            (vec![row], 0, "it gets shorter, not longer"),
            (vec![row], 2, "write that number in ALLOWED_PAIRS"),
        ] {
            let found = problems(&files, PARTS, &allowed, pairs);
            assert_eq!(found.len(), 1, "{found:?}");
            assert!(found[0].contains(says), "{found:?}");
        }
    }

    #[test]
    fn ecad_electrical_uses_no_later_part_but_those_on_the_list() {
        assert_eq!(violations(&crate::metadata().unwrap()).unwrap(), Vec::<String>::new());
    }
}
