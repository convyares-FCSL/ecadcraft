//! Makes the table of the built-in symbols from `library/<library>/`: what [`Symbol`](src/lib.rs) says of each and the text of its file,
//! so that the program reads no file to list them. A file with a word that is not known, or one missing, stops the build and is named.

use std::fmt::Write;
use std::path::{Path, PathBuf};

use toml::{Table, Value};

/// The words at the top of a symbol's file.
const WORDS: &[&str] = &[
    "format",
    "key",
    "number",
    "version",
    "name",
    "search",
    "group",
    "letter",
    "joins",
    "part",
    "device",
    "poles",
    "may_stay_unwired",
    "needs_wire",
    "bridges",
    "defaults",
    "terminals",
    "drawing",
    "texts",
    "works",
    "also_works",
];
/// Words kept for what is not built yet: a part that repeats, and the front on a panel.
const KEPT: &[&str] = &["repeat", "panel"];
/// How a symbol joins a device, with the variant of `Joins` and the pole it draws by itself.
const JOINS: &[(&str, &str, Option<&str>)] = &[
    ("device", "Device", None),
    ("part", "Part", None),
    ("contact that closes", "Closes", Some("no")),
    ("contact that opens", "Opens", Some("nc")),
    ("change-over contact", "ChangesOver", Some("co")),
    ("terminal", "Terminal", None),
    ("slot terminal", "SlotTerminal", None),
    ("channel di", "ChannelDi", None),
    ("channel dq", "ChannelDq", None),
    ("channel ai", "ChannelAi", None),
    ("channel ao", "ChannelAo", None),
    ("channel rtd", "ChannelRtd", None),
    ("channel thermocouple", "ChannelThermocouple", None),
    ("channel iol", "ChannelIol", None),
    ("nothing", "Nothing", None),
    ("socket half", "Socket", None),
    ("plug half", "Plug", None),
    ("both halves", "BothHalves", None),
    ("cable", "Cable", None),
];

fn main() {
    let root = Path::new("..").join("..").join("library").join("iso");
    println!("cargo:rerun-if-changed={}", root.display());
    let made = library(&root).and_then(|text| {
        let out = std::env::var("OUT_DIR").map_err(|e| e.to_string())?;
        std::fs::write(Path::new(&out).join("iso.rs"), text).map_err(|e| e.to_string())
    });
    if let Err(e) = made {
        println!("cargo:warning={e}");
        std::process::exit(1);
    }
}

/// Every file under `dir`, in order of its path.
fn files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let mut here: Vec<PathBuf> = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?.flatten().map(|e| e.path()).collect();
    here.sort();
    for p in here {
        if p.is_dir() {
            files(&p, out)?;
        } else if p.extension().is_some_and(|x| x == "toml") {
            out.push(p);
        }
    }
    Ok(())
}

fn table(path: &Path) -> Result<Table, String> {
    println!("cargo:rerun-if-changed={}", path.display());
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    text.parse().map_err(|e| format!("{}: {e}", path.display()))
}

fn word<'a>(t: &'a Table, key: &str) -> Result<&'a str, String> {
    t.get(key).and_then(Value::as_str).ok_or_else(|| format!("`{key}` is missing or not a text"))
}

fn number(t: &Table, key: &str) -> Result<i64, String> {
    t.get(key).and_then(Value::as_integer).filter(|n| *n >= 0).ok_or_else(|| format!("`{key}` is missing or not a number"))
}

fn words(t: &Table, key: &str) -> Result<Vec<String>, String> {
    let Some(v) = t.get(key) else { return Ok(Vec::new()) };
    let list = v.as_array().ok_or_else(|| format!("`{key}` is not a list"))?;
    list.iter().map(|x| x.as_str().map(str::to_string).ok_or_else(|| format!("`{key}` holds something that is not a text"))).collect()
}

/// `word` as the variant of an enum whose words are its variants in snake case.
fn variant(word: &str) -> String {
    let part = |p: &str| {
        let mut c = p.chars();
        c.next().map(|first| first.to_ascii_uppercase().to_string() + c.as_str()).unwrap_or_default()
    };
    word.split('_').map(part).collect()
}

/// The area a tag letter's default is registered in: multi-level terminals and the later PLC symbols have one of their own.
fn area(number: i64) -> &'static str {
    match number {
        0x409..=0x412 => "plc",
        0x501.. if number < 0x600 => "terminal_block",
        _ => "symbol",
    }
}

fn library(root: &Path) -> Result<String, String> {
    let head = table(&root.join("library.toml"))?;
    let named = |e: String| format!("library.toml: {e}");
    let id = u128::from_str_radix(&word(&head, "id").map_err(named)?.replace('-', ""), 16).map_err(|e| format!("library.toml: `id`: {e}"))?;
    let mut paths = Vec::new();
    files(&root.join("symbols"), &mut paths)?;
    let (mut rows, mut letters, mut seen) = (String::new(), String::from("[values]\n"), std::collections::BTreeMap::new());
    for p in &paths {
        let t = table(p)?;
        let row = symbol(&t, p, &mut letters).map_err(|e| format!("{}: {e}", p.display()))?;
        for unique in [format!("key {}", word(&t, "key")?), format!("number {}", number(&t, "number")?)] {
            if let Some(other) = seen.insert(unique.clone(), p) {
                return Err(format!("{}: {unique} is {}'s already", p.display(), other.display()));
            }
        }
        rows += &row;
    }
    Ok(format!(
        "/// The ISO library.\npub const ISO: Library = Library {{ key: {:?}, name: {:?}, id: {id:#x}, version: {}, symbols: &[\n{rows}] }};\n\
         /// The built-in tag letters of the symbols, as a file of defaults.\npub const LETTERS: &str = {letters:?};\n",
        word(&head, "key").map_err(named)?,
        word(&head, "name").map_err(named)?,
        number(&head, "version").map_err(named)?,
    ))
}

fn symbol(t: &Table, path: &Path, letters: &mut String) -> Result<String, String> {
    if let Some(k) = t.keys().find(|k| KEPT.contains(&k.as_str())) {
        return Err(format!("`{k}` is not built yet"));
    }
    if let Some(k) = t.keys().find(|k| !WORDS.contains(&k.as_str())) {
        return Err(format!("`{k}` is not a word of a symbol's file"));
    }
    if number(t, "format")? != 1 {
        return Err("only format 1 is known".into());
    }
    let key = word(t, "key")?;
    let file = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
    if file != key {
        return Err(format!("its key is `{key}`; the file is named after it"));
    }
    let n = number(t, "number")?;
    let joins = word(t, "joins")?;
    let (_, joins, pole) = JOINS.iter().find(|(w, ..)| *w == joins).ok_or_else(|| format!("`joins`: `{joins}` is not known"))?;
    let mut poles = words(t, "poles")?;
    if poles.is_empty() {
        poles.extend(pole.map(str::to_string));
    }
    let mut drawn = String::new();
    for p in &poles {
        let (kind, power) = p.strip_suffix(" power").map_or((p.as_str(), false), |k| (k, true));
        if !["no", "nc", "co"].contains(&kind) {
            return Err(format!("`poles`: `{p}` is not known"));
        }
        let _ = write!(drawn, "(PoleKind::{}, {power}), ", variant(kind));
    }
    let flag = |k: &str| t.get(k).is_some_and(|v| v.as_bool() == Some(true));
    let needs = words(t, "needs_wire")?;
    let unwired = match (flag("may_stay_unwired"), needs.is_empty()) {
        (false, true) => "Unwired::None".to_string(),
        (true, true) => "Unwired::All".to_string(),
        (_, false) => format!("Unwired::AllBut(&{needs:?})"),
    };
    let letter = t.get("letter").map(|_| word(t, "letter")).transpose()?.unwrap_or_default();
    if !letter.is_empty() {
        let _ = writeln!(letters, "\"{}.{key}.prefix\" = {letter:?}", area(n));
    }
    let from = path.strip_prefix("../..").unwrap_or(path).to_string_lossy().replace('\\', "/");
    Ok(format!(
        "    Symbol {{ key: {key:?}, number: {n:#x}, version: {}, name: {:?}, search: &{:?}, group: SymbolFamily::{}, letter: {letter:?}, \
         joins: Joins::{joins}, poles: &[{drawn}], unwired: {unwired}, file: {from:?}, \
         text: include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/../../{from}\")) }},\n",
        number(t, "version")?,
        word(t, "name")?,
        words(t, "search")?,
        variant(word(t, "group")?),
    ))
}
