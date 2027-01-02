//! The typed-object-model guards that `cargo xtask layers` checks textually. Each is a plain ban:
//! no place may have one.
//!
//! Counted over the product crates' `src/` (Core, Engine, UI kit, App, Programs), outside `//`
//! comments and outside a file's trailing `#[cfg(test)]` module.

use std::path::{Path, PathBuf};

use serde_json::Value;

/// The one file where the word rules may be written out.
const WORDS_FILE: &str = "crates/ecad-model/src/naming/words.rs";

/// The boolean words G2 looks for, as string literals.
const BOOL_LITERALS: &[&str] = &["\"yes\"", "\"no\"", "\"true\"", "\"false\"", "\"on\"", "\"off\"", "\"y\"", "\"n\""];

/// One guard: its name, what it finds, and the fix.
pub(crate) struct Guard {
    pub name: &'static str,
    pub what: &'static str,
    pub fix: &'static str,
    pub scan: Scan,
}

/// How a guard finds its places in a file (comments and the trailing test module stripped).
pub(crate) enum Scan {
    /// Whether one line, in file `rel`, is a place.
    Line(fn(rel: &str, line: &str) -> bool),
    /// The 0-based numbers of the lines that are places, from the whole file.
    File(fn(rel: &str, code: &str) -> Vec<usize>),
}

/// The guards; each is a ban.
#[rustfmt::skip]
pub(crate) const GUARDS: &[Guard] = &[
    Guard { name: "G2", what: "boolean words compared or matched", fix: "read it with ecad_model::words::flag", scan: Scan::Line(g2) },
    Guard { name: "G3", what: "`.all(…is_ascii_digit…)` digit checks", fix: "use ecad_model::words::is_digits, uint or uint_canonical", scan: Scan::Line(g3) },
    Guard { name: "G7", what: "angle conversions in Core or Engine outside units.rs", fix: "convert with Radians::from(Degrees) or Degrees::from(Radians) (ecad_model::units)", scan: Scan::Line(g7) },
    Guard { name: "G9", what: "`catalogue` or `role` held as text", fix: "hold a StyleCatalogue (or the typed role)", scan: Scan::Line(g9) },
    Guard { name: "G8a", what: "`Kind::Choice(&[` word lists", fix: "declare the words as a word_enum! and use a typed choice", scan: Scan::Line(g8_choice) },
    Guard { name: "G8b", what: "`.word() == \"` comparisons", fix: "compare the typed value, not its word", scan: Scan::Line(g8_word) },
    Guard { name: "G10", what: "catch-all words or bodies (`Unknown(`, `Stored<`, `Raw`)", fix: "an unknown word is a read error; type it", scan: Scan::Line(g10) },
    Guard { name: "G13", what: "`String` or `&str` fields in stored structs", fix: "store a Text<N>, LongText<N> or a typed value", scan: Scan::File(g13) },
    Guard { name: "G14", what: "hidden-character checks outside words.rs", fix: "use ecad_model::text::Text<N> (or words::is_hidden in ecad-model's text types)", scan: Scan::Line(g14) },
    Guard { name: "G15", what: "numbered user fields written out", fix: "take them from the one table: UserFieldNo::ALL, UserFieldNo::field, or the User variant of a #[user_fields] enum", scan: Scan::Line(g15) },
    Guard { name: "G16", what: "values of the program's libraries read where a project has its own copy", fix: "read them through the project (registry::resolve, registry::default_of, styles::field, Document::colours, known_potentials, said_list); where no project is at hand, name the file in BY_THE_PROGRAM", scan: Scan::Line(g16) },
    Guard { name: "G17", what: "ISO's own symbol taken where a project may have another for the key", fix: "ask for the symbol that the project draws (symbols::drawn); where ISO's own is meant, name the file in ISOS_OWN", scan: Scan::Line(g17) },
];

fn g2(rel: &str, line: &str) -> bool {
    rel != WORDS_FILE
        && BOOL_LITERALS.iter().any(|w| {
            let compared = [format!("== {w}"), format!("!= {w}"), format!("{w} =="), format!("{w} !="), format!("eq_ignore_ascii_case({w})")];
            let matched = [format!("{w} =>"), format!("{w} |"), format!("| {w}")];
            compared.iter().chain(&matched).any(|p| line.contains(p.as_str())) || (line.contains("matches!(") && line.contains(w))
        })
}

fn g3(rel: &str, line: &str) -> bool {
    rel != WORDS_FILE && line.find(".all(").is_some_and(|i| line.get(i..).is_some_and(|rest| rest.contains("is_ascii_digit")))
}

/// The one file where angles change unit.
const UNITS_FILE: &str = "crates/ecad-model/src/geometry/units.rs";

/// The crates whose angles are drawing angles, so they convert only through the units: the Core
/// crates and the Engine. A UI crate's screen angles (an icon's arc, a wheel's slots, in pixels) are
/// not drawing angles.
const DRAWING_ANGLE_CRATES: &[&str] = &[
    "crates/ecad-model/",
    "crates/ecad-store/",
    "crates/ecad-file/",
    "crates/ecad-electrical/",
    "crates/ecad-simulation/",
    "crates/ecad-drawing-style/",
    "crates/ecad-engine/",
];

fn g7(rel: &str, line: &str) -> bool {
    rel != UNITS_FILE && DRAWING_ANGLE_CRATES.iter().any(|c| rel.starts_with(c)) && (line.contains(".to_radians()") || line.contains(".to_degrees()"))
}

/// The text types G9 looks for after `catalogue: ` or `role: `.
const TEXT_TYPES: &[&str] = &["&str", "String", "&'static str", "Option<String>", "Option<&str>"];

fn g9(_: &str, line: &str) -> bool {
    ["catalogue: ", "role: "].iter().any(|name| {
        line.match_indices(name).any(|(i, _)| {
            let word_start = line.get(..i).and_then(|b| b.chars().last()).is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_'));
            word_start && line.get(i + name.len()..).is_some_and(|rest| TEXT_TYPES.iter().any(|t| rest.starts_with(t)))
        })
    })
}

fn g8_choice(_: &str, line: &str) -> bool {
    line.contains("Kind::Choice(&[")
}

fn g8_word(_: &str, line: &str) -> bool {
    line.contains(".word() == \"")
}

fn g10(_: &str, line: &str) -> bool {
    let t = line.trim_start();
    t.starts_with("Unknown(") || line.contains("Stored<") || line.contains("enum Raw ") || line.contains(", Raw>")
}

/// The files where the hidden-character rule may appear: the rule and the text types built on it.
const HIDDEN_RULE_FILES: &[&str] = &[WORDS_FILE, "crates/ecad-model/src/naming/text.rs"];

/// Hand-written members of the hidden set (G14): a few of its code points, as hex or escapes.
const HIDDEN_MARKS: &[&str] = &["is_hidden", "0x200B", "0x202A", "0x2066"];
/// The same code points written as Rust escapes, compared in lower case.
const HIDDEN_ESCAPES: &[&str] = &[r"\u{200b}", r"\u{202a}", r"\u{202e}", r"\u{2066}"];

fn g14(rel: &str, line: &str) -> bool {
    !HIDDEN_RULE_FILES.contains(&rel)
        && (HIDDEN_MARKS.iter().any(|m| line.contains(m)) || HIDDEN_ESCAPES.iter().any(|m| line.to_ascii_lowercase().contains(m)))
}

/// The files where a numbered user field may be written out: their one table, and two that hold only tests.
const USER_FIELD_FILES: &[&str] =
    &["crates/ecad-model/src/objects/user_table.rs", "crates/ecad-model/src/merge/every_field.rs", "crates/ecad-model/src/merge/tests.rs"];

/// What a user field's number follows, in lower case: in a name, a word, a key and a label.
const BEFORE_A_NUMBER: &[&str] = &["user", "user_", "user.", "user field "];

/// G15: `User3`, `user_3`, `user.3`, `User field 3`, or a value of `UserFieldNo` by its name.
fn g15(rel: &str, line: &str) -> bool {
    if USER_FIELD_FILES.contains(&rel) {
        return false;
    }
    let lower = line.to_ascii_lowercase();
    let numbered = |before: &&str| lower.match_indices(*before).any(|(i, m)| lower[i + m.len()..].starts_with(|c: char| c.is_ascii_digit()));
    // A value has small letters after its first; what the type has of all of them (`ALL`, `COUNT`) has none.
    let value = |rest: &str| rest.starts_with(|c: char| c.is_ascii_uppercase()) && rest[1..].starts_with(|c: char| c.is_ascii_lowercase());
    BEFORE_A_NUMBER.iter().any(numbered) || line.match_indices("UserFieldNo::").any(|(i, m)| value(&line[i + m.len()..]))
}

/// What asks the program's libraries for a value, past the copy a project has of them.
const OF_THE_PROGRAM: &[&str] =
    &[".builtin()", "builtins()", "potential_names::table()", "ecad_iso::", "ColourTable::default()", "Margins::default()", "project::no_project"];

/// The files that may ask it, with what they ask: the readers themselves, which fall back to it, what has no project at hand, and what a
/// project has no copy of (the symbols themselves, and lists that only offer something to pick).
const BY_THE_PROGRAM: &[(&str, &str)] = &[
    // The readers: the project's copies, then the program.
    ("crates/ecad-model/src/registry/", ".builtin()"),
    ("crates/ecad-model/src/registry/layers.rs", "potential_names::table()"),
    ("crates/ecad-model/src/naming/builtins.rs", "builtins()"),
    ("crates/ecad-electrical/src/plc/points.rs", "ecad_iso::"),
    ("crates/ecad-electrical/src/styles/cable.rs", "ecad_iso::"),
    // Whether the text printed is ECAD's own, which it has in each language.
    ("crates/ecad-electrical/src/language/mod.rs", ".builtin()"),
    ("crates/ecad-app/src/wires/colour.rs", "ColourTable::default()"),
    // The copies are made and compared here.
    ("crates/ecad-iso/src/", "ecad_iso::"),
    ("crates/ecad-electrical/src/libraries.rs", "ecad_iso::"),
    ("crates/ecad-electrical/src/defaults/data.rs", "ecad_iso::"),
    ("apps/ecad-mcp/src/library.rs", "ecad_iso::"),
    // The program's own libraries as two of the libraries on this computer: listed and told apart, no value taken from them.
    ("crates/ecad-engine/src/libraries/", "ecad_iso::"),
    // No project at hand.
    ("crates/ecad-model/src/connectivity/wiring.rs", "potential_names::table()"),
    ("crates/ecad-model/src/document/sheet.rs", "builtins()"),
    ("crates/ecad-model/src/document/sheet.rs", "Margins::default()"),
    ("crates/ecad-model/src/look.rs", "Margins::default()"),
    ("crates/ecad-electrical/src/terminal_strips/pages.rs", "Margins::default()"),
    ("crates/ecad-electrical/src/symbols/mod.rs", ".builtin()"),
    ("crates/ecad-engine/src/wires/multi.rs", "ColourTable::default()"),
    ("crates/ecad-app/src/shell/app.rs", "project::no_project"),
    ("crates/ecad-app/src/shell/symbol_library.rs", "project::no_project"),
    ("crates/ecad-app/src/shell/arrow_tiles.rs", "project::no_project"),
    ("crates/ecad-app/src/library/", "project::no_project"),
    ("crates/ecad-app/src/title_blocks/mod.rs", "project::no_project"),
    // The symbols of the program, and what is only offered.
    ("crates/ecad-electrical/src/symbols/", "ecad_iso::"),
    ("crates/ecad-electrical/src/defaults/symbols.rs", "ecad_iso::"),
    ("crates/ecad-electrical/src/connectors/families.rs", "ecad_iso::"),
    ("crates/ecad-electrical/src/styles/wire.rs", "ecad_iso::"),
    ("crates/ecad-electrical/src/terminal_strips/terminal_blocks.rs", "ecad_iso::"),
    ("crates/ecad-electrical/src/wires/supplies.rs", "ecad_iso::"),
];

/// G16: a value asked of the program's libraries where none of [`BY_THE_PROGRAM`] allows it.
fn g16(rel: &str, line: &str) -> bool {
    let allowed = |what: &str| BY_THE_PROGRAM.iter().any(|(at, of)| rel.starts_with(at) && *of == what);
    OF_THE_PROGRAM.iter().any(|what| line.contains(what) && !allowed(what))
}

/// A symbol of ISO itself, whatever the project's standard is.
const OF_ISO: &[&str] = &[".iso_definition()", ".iso_labels()", ".iso_size()", "catalogue::embedded(", "drawn::iso_for("];

/// Where ISO's own symbol is meant.
const ISOS_OWN: &[&str] = &[
    // What answers for a project, and what it is made of.
    "crates/ecad-electrical/src/symbols/mod.rs",
    "crates/ecad-electrical/src/symbols/drawn.rs",
    "crates/ecad-electrical/src/symbols/catalogue.rs",
    // ISO's symbols in a project, compared with those of the program.
    "crates/ecad-electrical/src/symbols/commands.rs",
    "crates/ecad-electrical/src/symbols/out_of_date.rs",
    "crates/ecad-electrical/src/symbols/starter_update.rs",
    // Where the texts of a reference arrow stand that says nothing of them.
    "crates/ecad-electrical/src/continuations/mod.rs",
    // ISO's symbols as they are listed beside those of the project's standard.
    "crates/ecad-app/src/shell/symbol_library.rs",
    "crates/ecad-app/src/library/",
    "crates/ecad-app/src/inspector/placing_view.rs",
];

/// G17: ISO's symbol taken where none of [`ISOS_OWN`] allows it.
fn g17(rel: &str, line: &str) -> bool {
    OF_ISO.iter().any(|what| line.contains(what)) && !ISOS_OWN.iter().any(|at| rel.starts_with(at))
}

/// The crate whose structs are stored: stored structs live in ecad-model.
const STORED_CRATE: &str = "crates/ecad-model/src/";

/// G13: in ecad-model, the fields of a struct deriving `Serialize` typed with `String` or `&str`
/// (also inside `Option`, `Vec` or a map), and tuple structs over them.
fn g13(rel: &str, code: &str) -> Vec<usize> {
    let mut out = Vec::new();
    if !rel.starts_with(STORED_CRATE) {
        return out;
    }
    let textual = |l: &str| l.contains("String") || l.contains("&str") || l.contains("&'static str");
    let (mut serialized, mut depth) = (false, 0usize);
    for (i, line) in code.lines().enumerate() {
        let t = line.trim();
        if depth > 0 {
            let field = t.split_once(':').is_some_and(|(name, _)| {
                let name = name.trim_start_matches("pub(crate) ").trim_start_matches("pub ");
                !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            });
            if depth == 1 && field && textual(t) {
                out.push(i);
            }
            depth = (depth + t.matches('{').count()).saturating_sub(t.matches('}').count());
            continue;
        }
        if t.starts_with("#[derive(") {
            serialized = t.contains("Serialize");
            continue;
        }
        if t.starts_with('#') || t.starts_with("///") || t.is_empty() {
            continue;
        }
        let is_struct = t.starts_with("struct ") || t.starts_with("pub struct ") || t.starts_with("pub(crate) struct ");
        if serialized && is_struct {
            if t.ends_with('{') {
                depth = 1;
            } else if t.contains('(') && textual(t) {
                out.push(i);
            }
        }
        serialized = false;
    }
    out
}

/// `text` up to its trailing `#[cfg(test)]` module, if it has one: the line `#[cfg(test)]`
/// followed by a `mod` line.
pub(crate) fn product_part(text: &str) -> &str {
    let mut offset = 0;
    let mut lines = text.split_inclusive('\n').peekable();
    while let Some(line) = lines.next() {
        if line.trim() == "#[cfg(test)]" && lines.peek().is_some_and(|next| next.trim_start().starts_with("mod ")) {
            return text.get(..offset).unwrap_or(text);
        }
        offset += line.len();
    }
    text
}

/// The places of `guard` in file `rel` with contents `text`, as `rel:line: text`.
pub(crate) fn places(guard: &Guard, rel: &str, text: &str) -> Vec<String> {
    let product = product_part(text);
    let code = super::strip_line_comments(product);
    let lines: Vec<usize> = match guard.scan {
        Scan::Line(hit) => code.lines().enumerate().filter(|(_, l)| hit(rel, l)).map(|(i, _)| i).collect(),
        Scan::File(scan) => scan(rel, &code),
    };
    lines.into_iter().map(|i| format!("{rel}:{}: {}", i + 1, product.lines().nth(i).unwrap_or_default().trim())).collect()
}

/// Every guard's places over the product crates in `meta` (each must have none).
pub(crate) fn violations(meta: &Value) -> Result<Vec<String>, String> {
    let root = PathBuf::from(meta["workspace_root"].as_str().ok_or("cargo metadata: no workspace root")?);
    let mut files: Vec<(String, String)> = Vec::new();
    for (_, class, dir, _) in super::classed_packages(meta)? {
        let (true, Some(dir)) =
            (matches!(class, super::Class::Core | super::Class::Engine | super::Class::UiKit | super::Class::App | super::Class::Programs), dir)
        else {
            continue;
        };
        let mut paths = Vec::new();
        super::rust_files(&dir.join("src"), &mut paths);
        for f in paths {
            let text = std::fs::read_to_string(&f).map_err(|e| format!("{}: {e}", f.display()))?;
            files.push((relative(&root, &f), text));
        }
    }
    let mut out = Vec::new();
    for g in GUARDS {
        let found: Vec<String> = files.iter().flat_map(|(rel, text)| places(g, rel, text)).collect();
        if !found.is_empty() {
            out.push(format!("{}: {} {}; {}", g.name, found.len(), g.what, g.fix));
            out.extend(found.into_iter().map(|f| format!("    {f}")));
        }
    }
    Ok(out)
}

fn relative(root: &Path, f: &Path) -> String {
    f.strip_prefix(root).unwrap_or(f).to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(name: &str, rel: &str, text: &str) -> usize {
        GUARDS.iter().find(|g| g.name == name).map_or(usize::MAX, |g| places(g, rel, text).len())
    }

    #[test]
    fn the_guards_find_their_patterns() {
        let table: &[(&str, &str, &str, usize)] = &[
            ("G2", "crates/c/src/a.rs", "if v == \"yes\" {}", 1),
            ("G2", "crates/c/src/a.rs", "Some(\"on\" | \"1\") => true,", 1),
            ("G2", "crates/c/src/a.rs", "let w = \"yes\";", 0),
            ("G2", "crates/c/src/a.rs", "Mode::Off => \"off\",", 0),
            ("G2", "crates/c/src/a.rs", "x => json!({\"on\": true}),", 0),
            ("G2", "crates/c/src/a.rs", "v.trim().eq_ignore_ascii_case(\"no\")", 1),
            ("G2", "crates/c/src/a.rs", "matches!(s, \"yes\" | \"y\")", 1),
            ("G2", WORDS_FILE, "if v == \"yes\" {}", 0),
            ("G2", "crates/c/src/a.rs", "// v == \"yes\"", 0),
            ("G3", "crates/c/src/a.rs", "t.bytes().all(|b| b.is_ascii_digit())", 1),
            ("G3", "crates/c/src/a.rs", "t.chars().take_while(char::is_ascii_digit)", 0),
            ("G7", "crates/ecad-engine/src/a.rs", "let r = degrees.to_radians();", 1),
            ("G7", "crates/ecad-widgets/src/wheel.rs", "let a = (i as f32 * 45.0).to_radians();", 0),
            ("G7", UNITS_FILE, "Radians(d.0.to_radians())", 0),
            ("G9", "crates/c/src/a.rs", "    catalogue: String,", 1),
            ("G9", "crates/c/src/a.rs", "fn f(role: &str) {}", 1),
            ("G9", "crates/c/src/a.rs", "    catalogue: StyleCatalogue,", 0),
            ("G9", "crates/c/src/a.rs", "    sub_role: String,", 0),
            ("G8a", "crates/c/src/a.rs", "kind: Kind::Choice(&[\"a\", \"b\"]),", 1),
            ("G8b", "crates/c/src/a.rs", "if v.word() == \"left\" {}", 1),
            ("G10", "crates/c/src/a.rs", "    Unknown(String),", 1),
            ("G10", "crates/c/src/a.rs", "pub other: BTreeMap<String, Raw>,", 1),
            ("G10", "crates/c/src/a.rs", "Source::Unknown(_) => false,", 0),
            ("G13", "crates/ecad-model/src/a.rs", "#[derive(Serialize)]\npub struct A {\n    pub text: String,\n}\n", 1),
            ("G13", "crates/ecad-model/src/document/ledger/types.rs", "#[derive(Serialize)]\npub struct A {\n    pub label: String,\n}\n", 1),
            ("G13", "crates/ecad-model/src/a.rs", "#[derive(Serialize)]\npub struct A {\n    pub label: Option<Text<64>>,\n}\n", 0),
            ("G13", "crates/c/src/a.rs", "#[derive(Serialize)]\npub struct A {\n    pub text: String,\n}\n", 0),
            ("G15", "crates/c/src/a.rs", "WireColumn::User1 | WireColumn::User2 => USER_W,", 1),
            ("G15", "crates/c/src/a.rs", "    &USER_6_SHOW,", 1),
            ("G15", "crates/c/src/a.rs", "let key = \"text.user_1.show\";", 1),
            ("G15", "crates/c/src/a.rs", "PageField::Extra => \"User field 12\",", 1),
            ("G15", "crates/c/src/a.rs", "UserFieldNo::One => &[],", 1),
            ("G15", "crates/c/src/a.rs", "UserFieldNo::ALL.iter().chain([&UserFieldNo::COUNT])", 0),
            ("G15", "crates/c/src/a.rs", "WireColumn::User(n) => user_cell(n, &r.user),", 0),
            ("G15", "crates/c/src/a.rs", "// `user_1` prints", 0),
            ("G15", USER_FIELD_FILES[0], "One \"1\", // user_1\nlet a = \"user_1\";", 0),
            ("G16", "crates/c/src/a.rs", "let v = entry.builtin();", 1),
            ("G16", "crates/c/src/a.rs", "let all = ecad_iso::core_schemes();", 1),
            ("G16", "crates/c/src/a.rs", "let v = default_of(doc, entry);", 0),
            ("G16", "crates/ecad-model/src/registry/styles.rs", "f.builtin()", 0),
            ("G16", "crates/ecad-model/src/registry/styles.rs", "builtins().margins", 1),
            ("G17", "crates/c/src/a.rs", "let d = s.iso_definition()?;", 1),
            ("G17", "crates/c/src/a.rs", "let id = symbols::catalogue::embedded(doc, s);", 1),
            ("G17", "crates/c/src/a.rs", "let d = drawn(doc, s)?;", 0),
            ("G17", "crates/ecad-electrical/src/symbols/drawn.rs", "s.iso_definition().map(Drawn::Iso)", 0),
            ("G2", "crates/c/src/a.rs", "fn f() {}\n#[cfg(test)]\nmod tests {\n    fn t() { assert!(v == \"yes\"); }\n}\n", 0),
        ];
        for (name, rel, text, want) in table {
            assert_eq!(count(name, rel, text), *want, "{name} on {text:?}");
        }
    }
}
