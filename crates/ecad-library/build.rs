//! Makes the table of the built-in symbols from `library/<library>/`: what [`Symbol`](src/lib.rs) says of each and the text of its file,
//! so that the program reads no file to list them. A file with a word that is not known, or one missing, stops the build and is named.
//! What the files may say is in `src/rules.rs`, which the reader of a library's folder uses too.

use std::fmt::Write;
use std::path::{Path, PathBuf};

use toml::de::DeTable;

/// The crate's own rules. What only its reader uses is not used here.
#[allow(dead_code, unreachable_pub)]
#[path = "src/rules.rs"]
mod rules;

fn main() {
    let root = Path::new("..").join("..").join("library").join("iso");
    println!("cargo:rerun-if-changed={}", root.display());
    println!("cargo:rerun-if-changed=src/rules.rs");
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

fn text(path: &Path) -> Result<String, String> {
    println!("cargo:rerun-if-changed={}", path.display());
    std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn table(text: &str) -> Result<DeTable<'_>, String> {
    DeTable::parse(text).map(toml::Spanned::into_inner).map_err(|e| e.to_string())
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
fn area(number: u32) -> &'static str {
    match number {
        0x409..=0x412 => "plc",
        0x501.. if number < 0x600 => "terminal_block",
        _ => "symbol",
    }
}

fn library(root: &Path) -> Result<String, String> {
    let head = text(&root.join("library.toml"))?;
    let mut faults = Vec::new();
    let head = rules::header(&table(&head)?, &mut faults);
    // A note is as good as an error here: nothing of the built-in library is left unsaid.
    if let Some(f) = faults.first() {
        return Err(format!("library.toml: {}. {}", f.what, f.write));
    }
    let head = head.ok_or("library.toml does not read")?;
    let mut paths = Vec::new();
    files(&root.join("symbols"), &mut paths)?;
    let (mut rows, mut letters, mut seen) = (String::new(), String::from("[values]\n"), std::collections::BTreeMap::new());
    for p in &paths {
        let named = |e: String| format!("{}: {e}", p.display());
        let text = text(p)?;
        let file = p.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
        let top = rules::symbol(&table(&text).map_err(named)?, file).map_err(|f| named(format!("{}. {}", f.what, f.write)))?;
        if top.replaces.is_some() {
            return Err(named("`replaces`: there is no library below this one".into()));
        }
        for unique in [format!("key {}", top.key), format!("number {:#x}", top.number)] {
            if let Some(other) = seen.insert(unique.clone(), p) {
                return Err(named(format!("{unique} is {}'s already", other.display())));
            }
        }
        rows += &row(&top, p, &mut letters);
    }
    Ok(format!(
        "/// The ISO library.\npub const ISO: Library = Library {{ short: {:?}, name: {:?}, id: {:#x}, version: {:?}, symbols: &[\n{rows}] }};\n\
         /// The built-in tag letters of the symbols, as a file of defaults.\npub const LETTERS: &str = {letters:?};\n",
        head.short, head.name, head.id, head.version,
    ))
}

fn row(top: &rules::Top, path: &Path, letters: &mut String) -> String {
    let rules::Top { key, number, version, name, search, group, letter, joins, .. } = top;
    let mut poles = String::new();
    for (kind, power) in &top.poles {
        let _ = write!(poles, "(PoleKind::{}, {power}), ", variant(kind));
    }
    let unwired = match (top.may_stay_unwired, top.needs_wire.is_empty()) {
        (false, true) => "Unwired::None".to_string(),
        (true, true) => "Unwired::All".to_string(),
        (_, false) => format!("Unwired::AllBut(&{:?})", top.needs_wire),
    };
    if !letter.is_empty() {
        let _ = writeln!(letters, "\"{}.{key}.prefix\" = {letter:?}", area(*number));
    }
    let from = path.strip_prefix("../..").unwrap_or(path).to_string_lossy().replace('\\', "/");
    format!(
        "    Symbol {{ key: {key:?}, number: {number:#x}, version: {version}, name: {name:?}, search: &{search:?}, group: SymbolFamily::{}, \
         letter: {letter:?}, joins: Joins::{joins:?}, poles: &[{poles}], unwired: {unwired}, file: {from:?}, \
         text: include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/../../{from}\")) }},\n",
        variant(group),
    )
}
