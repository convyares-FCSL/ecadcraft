//! Every default has a reader. A default is a static `Entry`, declared in a crate's `src/defaults/` but for a few; it shows in Settings, so one
//! that nothing reads is a setting that does nothing. The compiler cannot tell: the registry's lists name every default, and
//! the function that hands one out is `pub`.
//!
//! # Semantics
//! - A default is read where its static is named, outside the lists of the registry (`ENTRIES`, those `data.rs` names), `use`
//!   lines, the places that only show it to be set ([`ONLY_SHOWS`]) and `NAME.key`, which names it without its value.
//! - Named inside `src/defaults/`, it is read only if the function or table that names it is itself used, step by step until
//!   code outside is reached. A method counts as used.
//! - The defaults a macro declares are each row's own; a function in the macro's body that hands them out (`Some(&$name)`)
//!   names them all.
//! - A table of defaults (`static NAME: [Entry; …]`) whose key is a function of a number (`n.show_key()`) declares the key that
//!   function writes for every number, and is read as one.
//! - A default whose key is a constant is also read where the constant is named, and one of the model's own
//!   ([`MODEL_FILE`]) where its field is (`said().settings.tag_padding`).
//! - Every key of the libraries' default values ([`VALUES`]) must be declared in a way this reads, so that a new way of declaring one cannot pass
//!   unseen.
//!
//! Textual, like the other guards: product crates' `src/`, outside `//` comments and outside a file's trailing
//! `#[cfg(test)]` module.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::Value;

/// The folder of a crate's sources that declares its defaults.
const FOLDER: &str = "/src/defaults/";
/// The file of [`FOLDER`] that lists the entries for the registry.
const LISTS: &str = "/src/defaults/data.rs";
/// The default values of the libraries in the program.
const VALUES: &[&str] = &["library/iso/defaults.toml", "library/base/defaults.toml"];
/// The places that show a default so that a person can set it.
const ONLY_SHOWS: &[&str] = &["crates/ecad-app/src/settings/", "crates/ecad-app/src/inspector/"];
/// The file that holds the built-in values of the model's own keys, each a field named as its constant.
const MODEL_FILE: &str = "crates/ecad-model/src/naming/builtins.rs";

/// A name in the code: `from::name`.
#[derive(Clone, Copy)]
struct Ref<'a> {
    from: Option<&'a str>,
    name: &'a str,
}

/// A default: where it is declared, by which name, and its key.
struct Default<'a> {
    file: usize,
    name: &'a str,
    key: Key,
}

enum Key {
    Text(String),
    /// The constant that holds it, and the module it is named through.
    Constant(Option<String>, String),
    /// The function that writes it for each number.
    Numbered(String),
}

/// What names defaults inside [`FOLDER`]: a function or a table (`None`: a type's methods).
struct Item<'a> {
    file: usize,
    name: Option<&'a str>,
    refs: Vec<Ref<'a>>,
}

/// A source file's product code.
struct File {
    rel: String,
    /// The name its module goes by.
    module: String,
    /// Without its `use` lines.
    code: String,
    uses: String,
}

impl File {
    fn new(rel: &str, text: &str) -> File {
        let code = super::strip_line_comments(super::types_guards::product_part(text));
        let (code, uses) = without_uses(&code);
        let path = rel.trim_end_matches(".rs").trim_end_matches("/mod");
        File { rel: rel.to_string(), module: path.rsplit('/').next().unwrap_or(path).to_string(), code, uses }
    }

    fn declares(&self) -> bool {
        self.rel.contains(FOLDER)
    }

    /// Whether `r`, in this file, is `name` of `other`.
    fn means(&self, r: &Ref<'_>, other: &File, name: &str) -> bool {
        if r.name != name {
            return false;
        }
        match r.from {
            Some(from) => from == other.module || self.uses.contains(&format!("{} as {from}", other.module)),
            None => self.rel == other.rel || self.imports(&other.module, name),
        }
    }

    /// Whether a `use` line brings `module::name` in.
    fn imports(&self, module: &str, name: &str) -> bool {
        let start = format!("{module}::");
        self.uses.match_indices(&start).any(|(at, _)| {
            let rest = self.uses.get(at + start.len()..).unwrap_or_default();
            let end = if rest.starts_with('{') { rest.find('}') } else { rest.find([';', ',', '}']) };
            words(rest.get(..end.unwrap_or(rest.len())).unwrap_or_default()).any(|w| w == name)
        })
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c| !is_word(c)).filter(|w| !w.is_empty())
}

/// `code` without its `use` items, and those items.
fn without_uses(code: &str) -> (String, String) {
    let (mut kept, mut uses, mut inside) = (String::new(), String::new(), false);
    for line in code.lines() {
        let t = line.trim_start();
        inside |= t.starts_with("use ") || (t.starts_with("pub") && t.contains(" use "));
        let to = if inside { &mut uses } else { &mut kept };
        to.push_str(line);
        to.push('\n');
        inside &= !t.contains(';');
    }
    (kept, uses)
}

/// The names `code` uses, outside its texts: not a method or a field, `NAME.key`, or the name an item declares.
fn refs(code: &str) -> Vec<Ref<'_>> {
    let mut out: Vec<Ref<'_>> = Vec::new();
    let mut rest = code;
    let mut before = "";
    let mut declares = false;
    while let Some(c) = rest.chars().next() {
        if c == '"' && before.ends_with(['\'', '\\']) {
            // The character, not the start of a text.
            rest = rest.get(1..).unwrap_or_default();
            before = "";
        } else if c == '"' {
            let mut escaped = false;
            let end = rest.char_indices().skip(1).find(|(_, c)| {
                let ends = *c == '"' && !escaped;
                escaped = *c == '\\' && !escaped;
                ends
            });
            rest = end.and_then(|(i, _)| rest.get(i + 1..)).unwrap_or_default();
            before = "";
        } else if is_word(c) {
            let end = rest.find(|c| !is_word(c)).unwrap_or(rest.len());
            let (name, after) = rest.split_at(end);
            let names_key = after.strip_prefix(".key").is_some_and(|a| !a.starts_with(is_word));
            if !before.ends_with('.') && !names_key && !declares {
                let from = before.ends_with("::").then(|| out.last().map(|r| r.name)).flatten();
                out.push(Ref { from, name });
            }
            declares = matches!(name, "static" | "const" | "fn");
            before = "";
            rest = after;
        } else {
            // What stands between two names.
            let end = rest.find(|c| is_word(c) || c == '"').unwrap_or(rest.len());
            (before, rest) = rest.split_at(end);
        }
    }
    out
}

/// The parts of `code` that start on a line indented by exactly `indent` with a letter.
fn parts(code: &str, indent: usize) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut start, mut at) = (0, 0);
    for line in code.split_inclusive('\n') {
        let t = line.trim_start();
        if line.len() - t.len() == indent && t.starts_with(|c: char| c.is_ascii_alphabetic()) && !t.starts_with("where") {
            out.extend(code.get(start..at));
            start = at;
        }
        at += line.len();
    }
    out.extend(code.get(start..));
    out
}

/// The word (`fn`, `static`, `const`) and the name of an item, if it is one of those.
fn item_name(part: &str) -> Option<(&str, &str)> {
    let mut ws = words(part.lines().next()?).skip_while(|w| matches!(*w, "pub" | "crate" | "super")).peekable();
    let word = ws.next().filter(|w| matches!(*w, "fn" | "static" | "const"))?;
    let _ = ws.next_if(|w| word == "const" && *w == "fn");
    Some((word, ws.next()?))
}

/// The key an entry is declared with: `key: …,`, else the first argument of the function that makes it.
fn key_of(declaration: &str) -> Option<&str> {
    let made = declaration.split_once('=')?.1;
    let from = made.split_once("key:").or_else(|| made.split_once('('))?.1.trim_start();
    let end = if from.starts_with("concat!") { from.find(')')? + 1 } else { from.find([',', ')'])? };
    from.get(..end).map(str::trim)
}

/// `expr` as a key: its text, else its constant.
fn plain_key(expr: &str) -> Option<Key> {
    match super::literals(expr).into_iter().next() {
        Some(text) => Some(Key::Text(text)),
        None => {
            let path: Vec<&str> = words(expr).collect();
            let (name, before) = path.split_last()?;
            Some(Key::Constant(before.last().map(ToString::to_string), name.to_string()))
        }
    }
}

/// The key of a table of defaults: `n.show_key()` in the call that makes one.
fn numbered_key(table: &str) -> Option<Key> {
    let (before, _) = table.split_once("_key()")?;
    Some(Key::Numbered(format!("{}_key", words(before).last()?)))
}

/// What the keys that function `name` writes have before and after their number: `concat!("text.user_", $n, ".show")`.
fn around_the_number(files: &[File], name: &str) -> Option<(String, String)> {
    let start = format!("fn {name}(self)");
    files.iter().find_map(|f| {
        let (_, body) = f.code.split_once(&start)?;
        let written = body.split_once("concat!(")?.1.split_once(')')?.0;
        match super::literals(written).as_slice() {
            [before, after] => Some((before.clone(), after.clone())),
            _ => None,
        }
    })
}

/// A macro that declares defaults.
struct Macro<'a> {
    /// The names its rows give their texts, in order (`$key`, `$label`).
    texts: Vec<String>,
    /// The key of a row's default, as the macro writes it.
    key: &'a str,
    /// The functions and tables of its body that name the defaults of every row.
    hands_out: Vec<(&'a str, Vec<Ref<'a>>)>,
}

impl<'a> Macro<'a> {
    fn read(part: &'a str) -> Option<(&'a str, Macro<'a>)> {
        let name = words(part.strip_prefix("macro_rules!")?).next()?;
        let declared = part.split_once("static $name: Entry")?.1;
        let row = part.lines().nth(1)?;
        let texts = row.split('$').filter_map(|v| v.split_once(":literal").map(|(v, _)| format!("${v}"))).collect();
        let hands_out = parts(part, 8).iter().filter(|p| p.contains("&$name")).filter_map(|p| item_name(p).map(|(_, n)| (n, refs(p)))).collect();
        Some((name, Macro { texts, key: key_of(declared)?, hands_out }))
    }

    /// The defaults of the call `part`: the name and the key of each row.
    fn rows<'b>(&self, part: &'b str) -> Vec<(&'b str, Key)> {
        let body = part.split_once(['{', '(']).map_or("", |(_, b)| b);
        let row = |row: &'b str| {
            let name = words(row).next().filter(|w| !w.chars().any(char::is_lowercase))?;
            let given = super::literals(row);
            let key = match self.key.strip_prefix("concat!(") {
                Some(all) => all.trim_end_matches(')').split(',').map(|p| self.text(p.trim(), &given)).collect::<Option<String>>()?,
                None => self.text(self.key, &given)?,
            };
            Some((name, Key::Text(key)))
        };
        body.split(';').filter_map(row).collect()
    }

    /// The text `piece` of the key has in a row with the texts `given`.
    fn text(&self, piece: &str, given: &[String]) -> Option<String> {
        match self.texts.iter().position(|t| t == piece) {
            Some(i) => given.get(i).cloned(),
            None => super::literals(piece).into_iter().next(),
        }
    }
}

/// The defaults the file declares, and its functions and tables. `listed` are the registry's lists, which read nothing.
fn declared<'a>(file: usize, code: &'a str, listed: &BTreeSet<&str>) -> (Vec<Default<'a>>, Vec<Item<'a>>) {
    let parts = parts(code, 0);
    let macros: BTreeMap<&str, Macro<'_>> = parts.iter().filter_map(|p| Macro::read(p)).collect();
    let (mut defaults, mut items) = (Vec::new(), Vec::new());
    for part in &parts {
        if let Some((called, _)) = part.split_once('!')
            && let Some(m) = macros.get(called)
        {
            let rows = m.rows(part);
            for (name, own) in m.hands_out.iter().filter(|(n, _)| !listed.contains(n)) {
                let refs = rows.iter().map(|(n, _)| Ref { from: None, name: n }).chain(own.iter().copied()).collect();
                items.push(Item { file, name: Some(*name), refs });
            }
            defaults.extend(rows.into_iter().map(|(name, key)| Default { file, name, key }));
        } else if part.starts_with("impl") {
            items.push(Item { file, name: None, refs: refs(part) });
        } else if let Some((word, name)) = item_name(part) {
            let is_default = word == "static" && part.contains(&format!("static {name}: Entry "));
            let numbered = part.contains(&format!("static {name}: [Entry;")).then(|| numbered_key(part)).flatten();
            match key_of(part).and_then(plain_key).filter(|_| is_default).or(numbered) {
                Some(key) => defaults.push(Default { file, name, key }),
                None if listed.contains(name) => {}
                None => items.push(Item { file, name: Some(name), refs: refs(part) }),
            }
        }
    }
    (defaults, items)
}

/// The keys under `[values]` of a defaults file.
fn keys_in(toml: &str) -> Vec<String> {
    let mut inside = false;
    let mut out = Vec::new();
    for line in toml.lines() {
        if line.starts_with('[') {
            inside = line.trim() == "[values]";
        } else if inside && line.starts_with('"') {
            out.extend(super::literals(line).into_iter().next());
        }
    }
    out
}

/// The text of the constant `name` and the file that declares it: the one that `from` means in the file `own`, else `own`, else the first
/// that does.
fn constant<'a>(files: &'a [File], own: usize, from: Option<&str>, name: &str) -> Option<(&'a File, String)> {
    let start = format!("const {name}: &str = ");
    let here = files.get(own);
    let meant = files.iter().filter(|f| from.is_some() && here.is_some_and(|h| h.means(&Ref { from, name }, f, name)));
    meant.chain(here).chain(files).find_map(|f| {
        let (_, value) = f.code.split_once(&start)?;
        Some((f, super::literals(value.lines().next()?).into_iter().next()?))
    })
}

/// The problems of `sources` (path, text) and the defaults files `values` (path, text).
fn problems(sources: &[(String, String)], values: &[(String, String)]) -> Vec<String> {
    let files: Vec<File> = sources.iter().map(|(rel, text)| File::new(rel, text)).collect();
    let listed: BTreeSet<&str> =
        files.iter().filter(|f| f.rel.ends_with(LISTS)).flat_map(|f| refs(&f.code)).filter(|r| r.from.is_some()).map(|r| r.name).collect();
    let (mut defaults, mut items) = (Vec::new(), Vec::new());
    for (i, f) in files.iter().enumerate().filter(|(_, f)| !f.rel.ends_with(LISTS) && f.code.contains(": Entry ")) {
        let (d, it) = declared(i, &f.code, &listed);
        defaults.extend(d);
        // Code outside the folder is used as it stands.
        items.extend(it.into_iter().filter(|_| f.declares()));
    }

    // What code outside the folder names, then what the used items name, until nothing is added. A file that reads a default
    // by its name says `defaults` somewhere, so the others are not gone through.
    let outside: Vec<&File> = files.iter().filter(|f| !f.declares() && !ONLY_SHOWS.iter().any(|p| f.rel.starts_with(p))).collect();
    let speaks = |f: &&&File| f.code.contains("defaults") || f.uses.contains("defaults");
    let mut wanted: BTreeMap<&str, Vec<(&File, Ref<'_>)>> = BTreeMap::new();
    for f in outside.iter().filter(speaks) {
        for r in refs(&f.code) {
            wanted.entry(r.name).or_default().push((f, r));
        }
    }
    let used = |wanted: &BTreeMap<&str, Vec<(&File, Ref<'_>)>>, file: usize, name: &str| {
        files.get(file).is_some_and(|own| wanted.get(name).is_some_and(|all| all.iter().any(|(f, r)| f.means(r, own, name))))
    };
    let mut waiting: Vec<&Item> = items.iter().collect();
    loop {
        let (now, later): (Vec<&Item>, Vec<&Item>) = waiting.into_iter().partition(|i| i.name.is_none_or(|n| used(&wanted, i.file, n)));
        if now.is_empty() {
            break;
        }
        for item in now {
            if let Some(f) = files.get(item.file) {
                item.refs.iter().for_each(|r| wanted.entry(r.name).or_default().push((f, *r)));
            }
        }
        waiting = later;
    }

    let mut out = Vec::new();
    let mut keys = BTreeSet::new();
    let mut numbered = Vec::new();
    for d in &defaults {
        let (key, by_key) = match &d.key {
            Key::Text(key) => (key.clone(), false),
            Key::Constant(from, name) => match constant(&files, d.file, from.as_deref(), name) {
                Some((at, key)) if at.rel == MODEL_FILE => {
                    let field = format!("said().settings.{}", name.to_lowercase());
                    (key, files.iter().any(|f| f.rel != MODEL_FILE && f.code.contains(&field)))
                }
                Some((at, key)) => {
                    let named = |f: &&File| f.rel != MODEL_FILE && f.code.contains(name) && refs(&f.code).iter().any(|r| f.means(r, at, name));
                    (key, outside.iter().any(named))
                }
                None => (name.clone(), false),
            },
            Key::Numbered(name) => {
                numbered.extend(around_the_number(&files, name));
                (name.clone(), false)
            }
        };
        let rel = files.get(d.file).map_or("", |f| f.rel.as_str());
        if !by_key && !used(&wanted, d.file, d.name) {
            out.push(format!("{rel}: nothing reads the default `{key}` ({}); read it where it applies, or take it out", d.name));
        }
        keys.insert(key);
    }
    let is_numbered = |key: &str| {
        let number = |(before, after): &(String, String)| key.strip_prefix(before.as_str())?.strip_suffix(after.as_str());
        numbered.iter().filter_map(number).any(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    };
    for (rel, text) in values {
        for key in keys_in(text).into_iter().filter(|k| !keys.contains(k) && !is_numbered(k)) {
            out.push(format!(
                "{rel}: `{key}` is declared in no way defaults_guards reads, so nothing says whether it has a reader; teach it the way"
            ));
        }
    }
    out
}

/// [`VALUES`], where the workspace has the crate that puts them in the program.
pub(crate) fn value_files(meta: &Value) -> &'static [&'static str] {
    let has = meta["packages"].as_array().is_some_and(|all| all.iter().any(|p| p["name"] == "ecad-iso"));
    if has { VALUES } else { &[] }
}

/// The guard's problems, if any.
pub(crate) fn violations(meta: &Value) -> Result<Vec<String>, String> {
    let root = PathBuf::from(meta["workspace_root"].as_str().ok_or("cargo metadata: no workspace root")?);
    let rel = |f: &Path| f.strip_prefix(&root).unwrap_or(f).to_string_lossy().replace('\\', "/");
    let read = |f: &Path| std::fs::read_to_string(f).map(|t| (rel(f), t)).map_err(|e| format!("{}: {e}", f.display()));
    let (mut sources, mut values) = (Vec::new(), Vec::new());
    for (_, class, dir, _) in super::classed_packages(meta)? {
        let (true, Some(dir)) = (!matches!(class, super::Class::Dev), dir) else { continue };
        let mut paths = Vec::new();
        super::rust_files(&dir.join("src"), &mut paths);
        for f in &paths {
            sources.push(read(f)?);
        }
    }
    for file in value_files(meta) {
        values.push(read(&root.join(file))?);
    }
    Ok(problems(&sources, &values))
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: &str = "crates/c/src/defaults/a.rs";
    const DATA: &str = "pub static LISTS: &[&[&Entry]] = &[\n    a::ENTRIES,\n];\n";

    /// The defaults with no reader, by key: `declaring` is the file of defaults, `reading` a file of the same crate, `at` its path.
    fn unread_at(declaring: &str, at: &str, reading: &str) -> Vec<String> {
        let sources = [(AT, declaring), ("crates/c/src/defaults/data.rs", DATA), (at, reading)].map(|(p, t)| (p.to_string(), t.to_string()));
        let key = |p: String| p.split('`').nth(1).unwrap_or_default().to_string();
        problems(&sources, &[]).into_iter().map(key).collect()
    }

    fn unread(declaring: &str, reading: &str) -> Vec<String> {
        unread_at(declaring, "crates/c/src/b.rs", reading)
    }

    const PLAIN: &str = "pub static GAP: Entry = Entry {\n    key: \"a.gap\",\n    label: \"Gap\",\n};\n\
        pub fn gap(doc: &Document) -> f64 {\n    resolve(doc, &GAP)\n}\n\
        pub static ENTRIES: &[&Entry] = &[&GAP];\n";

    #[test]
    fn a_default_only_listed_shown_or_named_by_its_key_has_no_reader() {
        for reading in [
            "",
            "// crate::defaults::a::GAP\n",
            "use crate::defaults::a::GAP;\n",
            "fn f() { list(crate::defaults::a::ENTRIES) }",
            "fn f() -> &'static str { crate::defaults::a::GAP.key }",
            "use crate::defaults::a;\nfn f() { other::GAP; }",
            "fn f() {}\n#[cfg(test)]\nmod tests {\n    fn t() { crate::defaults::a::GAP; }\n}\n",
        ] {
            assert_eq!(unread(PLAIN, reading), ["a.gap"], "{reading:?}");
        }
        let shown = "fn f() { row(&crate::defaults::a::GAP) }";
        assert_eq!(unread_at(PLAIN, "crates/ecad-app/src/settings/a.rs", shown), ["a.gap"]);
    }

    #[test]
    fn a_default_is_read_by_its_name_or_through_the_function_that_reads_it() {
        for reading in [
            "fn f() { resolve(doc, &crate::defaults::a::GAP) }",
            "use crate::defaults::a::{GAP, OTHER};\nfn f() { resolve(doc, &GAP) }",
            "use crate::defaults::a as d;\nfn f() { resolve(doc, &d::GAP) }",
            "fn f() { crate::defaults::a::gap(doc) }",
            "fn f() { split('\"'); crate::defaults::a::gap(doc) }",
        ] {
            assert_eq!(unread(PLAIN, reading), Vec::<String>::new(), "{reading:?}");
        }
        // Through two functions, of which only the last is used.
        let two = format!("{PLAIN}pub fn wide(doc: &Document) -> bool {{\n    gap(doc) > 1.0\n}}\n");
        assert_eq!(unread(&two, "use crate::defaults::a;\nfn f() { a::wide(doc) }"), Vec::<String>::new());
        assert_eq!(unread(&two, "use crate::defaults::a;\nfn f() { wide(doc) }"), ["a.gap"], "another function of that name");
    }

    #[test]
    fn the_defaults_of_a_macro_are_read_through_the_function_it_writes() {
        let rows = "macro_rules! rows {\n    ($($name:ident = $code:literal, $label:literal;)*) => {\n        $(\n            \
            pub static $name: Entry = Entry {\n                key: concat!(\"a.\", $code, \".show\"),\n            };\n        )*\n\n        \
            pub fn entry_of(code: &str) -> Option<&'static Entry> {\n            match code {\n                $($code => Some(&$name),)*\n                \
            _ => None,\n            }\n        }\n    };\n}\n\nrows! {\n    ONE = \"one\", \"One\";\n    TWO = \"two\", \"Two\";\n}\n";
        assert_eq!(unread(rows, ""), ["a.one.show", "a.two.show"]);
        assert_eq!(unread(rows, "use crate::defaults::a;\nfn f() { a::entry_of(\"one\") }"), Vec::<String>::new());
        assert_eq!(unread(rows, "use crate::defaults::a;\nfn f() { &a::TWO }"), ["a.one.show"]);
    }

    #[test]
    fn a_key_held_in_a_constant_is_read_where_the_constant_is() {
        let by = "pub static GAP: Entry = Entry {\n    key: crate::b::GAP_KEY,\n};\n";
        assert_eq!(unread(by, "pub const GAP_KEY: &str = \"a.gap\";\n"), ["a.gap"]);
        assert_eq!(unread(by, "pub const GAP_KEY: &str = \"a.gap\";\nfn f() { get(GAP_KEY) }"), Vec::<String>::new());
    }

    #[test]
    fn a_constant_is_the_one_of_the_module_it_is_named_through() {
        let by = "use crate::m::keys as k;\npub static GAP: Entry = Entry {\n    key: k::GAP_KEY,\n};\n";
        let sources = [
            (AT, by),
            ("crates/a/src/other.rs", "const GAP_KEY: &str = \"Gap\";\n"),
            ("crates/c/src/m/keys.rs", "pub const GAP_KEY: &str = \"a.gap\";\n"),
        ];
        let found = problems(&sources.map(|(p, t)| (p.to_string(), t.to_string())), &[]);
        assert!(matches!(found.as_slice(), [one] if one.contains("`a.gap`")), "{found:?}");
    }

    #[test]
    fn a_table_of_defaults_has_a_key_for_every_number() {
        let table = "pub(crate) static SHOWN: [Entry; 5] = {\n    entry(n.show_key(), KIND)\n};\nconst OTHER: Entry = x;\n";
        let keys = "fn show_key(self) -> &'static str {\n    match self { $(N::$no => concat!(\"a.user_\", $n, \".show\"),)+ }\n}\n";
        let of = |reading: &str| {
            let sources = [
                (AT.to_string(), table.to_string()),
                ("crates/c/src/keys.rs".to_string(), keys.to_string()),
                ("crates/c/src/b.rs".to_string(), reading.to_string()),
            ];
            let toml = "[values]\n\"a.user_1.show\" = \"no\"\n\"a.user_12.show\" = \"no\"\n\"a.user_x.show\" = \"no\"\n";
            problems(&sources, &[("library/a/defaults.toml".to_string(), toml.to_string())])
        };
        let read = of("fn f() { resolve(doc, &crate::defaults::a::SHOWN[n]) }");
        assert_eq!(read.len(), 1, "{read:?}");
        assert!(read[0].contains("a.user_x.show"), "{read:?}");
        assert_eq!(of("fn f() {}").len(), 2, "and it needs a reader");
    }

    #[test]
    fn a_value_with_no_declaration_is_reported() {
        let values = ("library/a/defaults.toml".to_string(), "[values]\n\"a.gap\" = 1.0\n\"a.odd\" = 2.0\n[fields.x]\n\"no\" = 1\n".to_string());
        let sources =
            [(AT.to_string(), PLAIN.to_string()), ("crates/c/src/b.rs".to_string(), "use crate::defaults::a;\nfn f() { a::gap(doc) }".to_string())];
        let found = problems(&sources, &[values]);
        assert!(matches!(found.as_slice(), [one] if one.contains("`a.odd`")), "{found:?}");
    }

    #[test]
    fn every_default_of_the_program_has_a_reader() {
        assert_eq!(violations(&crate::metadata().unwrap()).unwrap(), Vec::<String>::new());
    }
}
