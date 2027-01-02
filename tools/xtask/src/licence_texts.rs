//! `licences.txt`: what the programs hold from others, each with its licence and the full texts that come with it, in one
//! file that stands beside the programs, and one of its own in the package of the SolidCraft plugin. About shows it (`ecad-app`, `shell/home/licences.rs` reads it).
//!
//! - **Packages:** the texts in the package's own folder, and those of its repository for a package taken from git. One
//!   that brings no licence text has it in a folder of `licenses/`, which `licenses/allowed.json` names for that version.
//! - **The Rust standard library:** the page of copyright notices that comes with the compiler.
//! - **Copied things:** the rows of `ATTRIBUTION.md` for another author's work, with the notices they name.
//!
//! A package without a text, and a text of the GPL family nobody decided on, are faults.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path};
use std::process::Command;

use crate::licences::{List, Package, Row, is_gpl_title};

/// The file, beside the programs.
pub(crate) const FILE: &str = "licences.txt";
/// The line over the list, and what starts the line over each text. `ecad-app` reads the same.
const LIST_HEAD: &str = "===== LIST =====";
const TEXT_HEAD: &str = "===== TEXT ";
/// Between the parts of a line of the list: the name, the licence, the numbers of its texts, where it is from.
const PART: &str = " | ";
/// Folders of a package that are not in a program.
const NOT_IN_A_PROGRAM: [&str; 8] = ["tests", "test", "examples", "benches", "fuzz", "target", ".git", ".github"];
/// Kinds of file that are not a text to read, whatever their name.
const NO_TEXT: [&str; 11] = ["rs", "json", "toml", "py", "sh", "js", "svg", "png", "html", "ttf", "icc"];
/// The page of the compiler with the notices of the standard library, from its folder.
const STANDARD_LIBRARY: [&str; 4] = ["share", "doc", "rust", "COPYRIGHT-library.html"];

/// One thing from another author.
struct Entry {
    name: String,
    licence: String,
    from: String,
    /// The places of its texts in [`Document::texts`].
    texts: BTreeSet<usize>,
}

/// One thing with its texts as they were read.
pub(crate) struct Found {
    pub(crate) name: String,
    pub(crate) licence: String,
    pub(crate) from: String,
    pub(crate) texts: Vec<String>,
}

/// The entries, and each text once.
#[derive(Default)]
pub(crate) struct Document {
    entries: Vec<Entry>,
    texts: Vec<String>,
}

impl Document {
    /// The `found` ones by name, each text kept once.
    fn of(mut found: Vec<Found>) -> Self {
        found.sort_by_key(|f| (f.name.to_lowercase(), f.name.clone()));
        let mut out = Self::default();
        for Found { name, licence, from, texts } in found {
            let mut places = BTreeSet::new();
            for text in texts {
                let at = out.texts.iter().position(|t| *t == text).unwrap_or_else(|| {
                    out.texts.push(text);
                    out.texts.len() - 1
                });
                places.insert(at);
            }
            out.entries.push(Entry { name, licence, from, texts: places });
        }
        out
    }

    /// How many entries there are, and how many texts.
    pub(crate) fn counts(&self) -> (usize, usize) {
        (self.entries.len(), self.texts.len())
    }

    /// The file's text, for what it goes along with: a program's name, its version and what it runs on.
    ///
    /// # Errors
    /// A name or a text holds what separates the parts of the file.
    pub(crate) fn write(&self, program: &str) -> Result<String, String> {
        let mut out = format!(
            "{program}: what it holds from others, and their licences.\n\
             ECADCraft's own licence is in LICENSE-MIT and LICENSE-APACHE, and its notices are in NOTICE, beside this file.\n\n\
             Each line of the list: the name{PART}its licence{PART}the numbers of its texts, which follow the list{PART}where it is from.\n\n{LIST_HEAD}\n"
        );
        let (lines, texts) = self.parts(0)?;
        out.push_str(&lines.concat());
        out.push_str(&texts);
        Ok(out)
    }

    /// The lines of the list, and the texts under it, the first of them with the number after `before`.
    fn parts(&self, before: usize) -> Result<(Vec<String>, String), String> {
        let (mut lines, mut out) = (Vec::new(), String::new());
        for e in &self.entries {
            let texts: Vec<String> = e.texts.iter().map(|n| (before + n + 1).to_string()).collect();
            let parts = [&e.name, &e.licence, &texts.join(" "), &e.from];
            if parts.iter().any(|p| p.contains('|') || p.contains('\n')) {
                return Err(format!("{FILE}: {} cannot be written: a part of its line holds \"|\" or a new line", e.name));
            }
            lines.push(format!("{}\n", parts.map(String::as_str).join(PART)));
        }
        for (n, text) in self.texts.iter().enumerate() {
            if text.lines().any(|l| l.starts_with(TEXT_HEAD)) {
                return Err(format!("{FILE}: text {} holds a line that starts with {TEXT_HEAD:?}", n + 1));
            }
            out.push_str(&format!("\n{TEXT_HEAD}{} =====\n{text}\n", before + n + 1));
        }
        Ok((lines, out))
    }
}

/// `file`, as [`Document::write`] made it, with `found` in its list and their texts after the others.
///
/// # Errors
/// `file` is not such a file, or a name or a text holds what separates its parts.
pub(crate) fn with_more(file: &str, found: Vec<Found>) -> Result<String, String> {
    let wrong = || format!("{FILE}: it is not as it was written");
    let head = format!("{LIST_HEAD}\n");
    let at = file.find(&head).ok_or_else(wrong)? + head.len();
    let (before, rest) = file.split_at(at);
    let (list, texts) = rest.split_at(rest.find(&format!("\n{TEXT_HEAD}")).ok_or_else(wrong)?);
    let (more, after) = Document::of(found).parts(texts.lines().filter(|l| l.starts_with(TEXT_HEAD)).count())?;
    let mut lines: Vec<String> = list.lines().map(|l| format!("{l}\n")).chain(more).collect();
    lines.sort_by_key(|l| l.to_lowercase());
    Ok(format!("{before}{}{texts}{after}", lines.concat()))
}

/// What [`gather`] found.
#[derive(Default)]
pub(crate) struct Gathered {
    pub(crate) document: Document,
    /// What is missing or not accepted.
    pub(crate) faults: Vec<String>,
    /// Lines of `licenses/allowed.json` no package needed.
    pub(crate) unused: Vec<String>,
}

/// The texts of the shipped ones of `packages`, of the standard library (`standard`, its page) and of the copied things
/// (`rows`), for the checkout at `root`.
pub(crate) fn gather(root: &Path, packages: &[Package], list: &List, rows: &[Row<'_>], standard: &str) -> Gathered {
    let mut out = Gathered::default();
    let mut used = BTreeSet::new();
    let mut found = vec![Found {
        name: "Rust standard library".into(),
        licence: "MIT OR Apache-2.0".into(),
        from: "https://github.com/rust-lang/rust".into(),
        texts: page_texts(standard),
    }];
    for p in packages.iter().filter(|p| p.shipped) {
        let Some(source) = &p.source else { continue };
        let named = format!("{} {}", p.name, p.version);
        let mut files = files_of(&p.folder, source);
        for by_hand in list.texts.iter().filter(|t| t.packages.contains(&named)) {
            used.insert(named.clone());
            files.extend(all_files(&root.join("licenses").join(&by_hand.folder), &format!("licenses/{}", by_hand.folder)));
        }
        let mut has_licence = false;
        let mut texts = Vec::new();
        for (file, path) in files {
            if list.left_out.iter().any(|l| l.package == p.name && l.file == file) {
                used.insert(format!("{} {file}", p.name));
                continue;
            }
            match read_text(&path) {
                Err(e) => out.faults.push(format!("{named}: {file}: {e}")),
                Ok(text) if is_gpl_title(&text) => {
                    out.faults.push(format!("{named}: {file} is a GPL, LGPL or AGPL licence: it is never accepted, also not beside another"));
                }
                Ok(text) => {
                    // A text deeper in the package is of a part of it.
                    has_licence |= file.split_once('/').map_or_else(|| names_a_licence(&file), |(top, _)| is_licence_folder(top));
                    texts.push(text);
                }
            }
        }
        if !has_licence {
            out.faults.push(format!(
                "{named} ({}) brings no licence text: put its author's in a folder of licenses/ and name it under \"texts\" in {}",
                p.licence.as_deref().unwrap_or("no licence"),
                crate::licences::LIST
            ));
        }
        let from = p.repository.clone().unwrap_or_else(|| format!("https://crates.io/crates/{}", p.name));
        found.push(Found { name: named, licence: p.licence.clone().unwrap_or_default(), from, texts });
    }
    found.extend(copied_things(root, rows, &mut out.faults));
    out.document = Document::of(found);
    let unused = |what: String| format!("{}: {what}; take it out", crate::licences::LIST);
    for named in list.texts.iter().flat_map(|t| &t.packages).filter(|p| !used.contains(*p)) {
        out.unused.push(unused(format!("the programs do not hold {named}, which has texts by hand")));
    }
    for l in list.left_out.iter().filter(|l| !used.contains(&format!("{} {}", l.package, l.file))) {
        out.unused.push(unused(format!("{} has no {}, which is left out", l.package, l.file)));
    }
    out
}

/// The things copied into this repository, one for the rows of one source.
fn copied_things(root: &Path, rows: &[Row<'_>], faults: &mut Vec<String>) -> Vec<Found> {
    let mut things: BTreeMap<&str, (&str, &str, Vec<&str>)> = BTreeMap::new();
    for row in rows.iter().filter(|r| !r.of_a_package()) {
        let Some((name, address)) = row.link() else {
            faults.push(format!("ATTRIBUTION.md:{}: the source is a link, [name](address)", row.line));
            continue;
        };
        things.entry(name).or_insert((row.licence_name(), address, Vec::new())).2.extend(row.notices());
    }
    let mut found = Vec::new();
    for (name, (licence, address, notices)) in things {
        let mut texts = Vec::new();
        for notice in notices {
            match read_text(&root.join(notice)) {
                Ok(text) => texts.push(text),
                Err(e) => faults.push(format!("{name}: {notice}: {e}")),
            }
        }
        found.push(Found { name: name.into(), licence: licence.into(), from: address.into(), texts });
    }
    found
}

/// The page with the notices of the standard library, of the compiler that builds the checkout at `root`.
///
/// # Errors
/// The compiler does not say where it is, or came without the page.
pub(crate) fn standard_library(root: &Path) -> Result<String, String> {
    let out = Command::new("rustc").args(["--print", "sysroot"]).current_dir(root).output().map_err(|e| format!("rustc: {e}"))?;
    let folder = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let page = STANDARD_LIBRARY.iter().fold(Path::new(&folder).to_path_buf(), |p, part| p.join(part));
    std::fs::read_to_string(&page).map_err(|e| format!("the notices of the Rust standard library, {}: {e}", page.display()))
}

/// The texts of `page`: first what it says itself, then each text it quotes, once.
fn page_texts(page: &str) -> Vec<String> {
    let (mut said, mut quoted) = (String::new(), Vec::new());
    for (i, part) in page.split("<pre>").enumerate() {
        let words = match part.split_once("</pre>") {
            Some((text, after)) if i > 0 => {
                let text = tidy(&without_tags(text));
                if !quoted.contains(&text) {
                    quoted.push(text);
                }
                after
            }
            _ => part,
        };
        said.push_str(&without_tags(words));
    }
    let lines: Vec<&str> = said.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    quoted.insert(0, lines.join("\n"));
    quoted
}

/// `html` without its tags, and its characters as they are read.
fn without_tags(html: &str) -> String {
    let mut out = String::new();
    for (i, part) in html.split('<').enumerate() {
        out.push_str(if i == 0 { part } else { part.split_once('>').map_or("", |(_, after)| after) });
    }
    for (code, read) in [
        ("&#34;", "\""),
        ("&#39;", "'"),
        ("&quot;", "\""),
        ("&#60;", "<"),
        ("&#62;", ">"),
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&#38;", "&"),
        ("&amp;", "&"),
    ] {
        out = out.replace(code, read);
    }
    out
}

/// The licence and notice files of the package in `folder`, each by its path from there, and those of its repository when
/// it was taken from git. A repository's texts are not those of a package another author wrote, which is in `vendor`.
fn files_of(folder: &Path, source: &str) -> Vec<(String, std::path::PathBuf)> {
    let mut out = Vec::new();
    notice_files(folder, "", false, &mut out);
    let repository = folder.ancestors().find(|f| f.join(".git").exists()).filter(|_| source.starts_with("git+"));
    if let Some(repository) = repository.filter(|r| *r != folder) {
        let inside = folder.strip_prefix(repository).unwrap_or(folder);
        if !inside.components().any(|c| c == Component::Normal("vendor".as_ref())) {
            for (file, path) in sorted(repository) {
                if path.is_dir() && is_licence_folder(&file) {
                    out.extend(all_files(&path, &file));
                } else if path.is_file() && is_notice_name(&file) {
                    out.push((file, path));
                }
            }
        }
    }
    out
}

/// Adds the notice files in `folder` and below it, by their path from the package (`at`). In a folder of licences
/// (`all`), every text is one.
fn notice_files(folder: &Path, at: &str, all: bool, out: &mut Vec<(String, std::path::PathBuf)>) {
    for (name, path) in sorted(folder) {
        let file = if at.is_empty() { name.clone() } else { format!("{at}/{name}") };
        if path.is_dir() {
            if !NOT_IN_A_PROGRAM.contains(&name.as_str()) {
                notice_files(&path, &file, all || is_licence_folder(&name), out);
            }
        } else if is_notice_name(&name) || (all && is_text(&name)) {
            out.push((file, path));
        }
    }
}

/// Every text in `folder`, a folder of licences, by its path from there under `at`.
fn all_files(folder: &Path, at: &str) -> Vec<(String, std::path::PathBuf)> {
    let mut out = Vec::new();
    notice_files(folder, at, true, &mut out);
    out
}

/// What is in `folder`, by name; nothing when it cannot be read.
fn sorted(folder: &Path) -> Vec<(String, std::path::PathBuf)> {
    let files = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let mut out: Vec<_> = files.map(|f| (f.file_name().to_string_lossy().into_owned(), f.path())).collect();
    out.sort();
    out
}

fn is_text(name: &str) -> bool {
    !Path::new(name).extension().is_some_and(|e| NO_TEXT.iter().any(|no| e.eq_ignore_ascii_case(no)))
}

fn is_licence_folder(name: &str) -> bool {
    matches!(name.to_ascii_lowercase().as_str(), "licenses" | "licences" | "license" | "licence")
}

/// Whether a file of this name (or path) is the licence of something.
fn names_a_licence(file: &str) -> bool {
    let name = file.rsplit('/').next().unwrap_or(file).to_ascii_lowercase();
    is_text(&name) && (["licen", "ofl", "ufl"].iter().any(|w| name.contains(w)) || name.starts_with("copying"))
}

/// Whether a file of this name is a licence, or says whose work it is.
fn is_notice_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    names_a_licence(name) || (is_text(name) && ["notice", "copyright", "authors"].iter().any(|w| lower.starts_with(w)))
}

/// The text in `path`, without the differences that show nowhere. A file that only holds the name of another is a link, as
/// Windows gets it from git.
pub(crate) fn read_text(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    // An older text has one byte to a letter.
    let text = String::from_utf8(bytes).unwrap_or_else(|e| e.as_bytes().iter().map(|b| char::from(*b)).collect());
    let text = tidy(&text);
    if text.is_empty() {
        return Err("it is empty".into());
    }
    if !text.contains('\n') && text.len() < 200 {
        let other = path.with_file_name(&text);
        if other.is_file() && other != path {
            return read_text(&other);
        }
    }
    Ok(text)
}

/// `text` with plain line ends, no spaces at the end of a line and no empty lines round it.
fn tidy(text: &str) -> String {
    let lines: Vec<&str> = text.trim_start_matches('\u{feff}').lines().map(str::trim_end).collect();
    let first = lines.iter().position(|l| !l.is_empty()).unwrap_or(lines.len());
    let last = lines.iter().rposition(|l| !l.is_empty()).map_or(first, |l| l + 1);
    lines[first..last].join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::licences::{ByHand, LeftOut, rows_of_others};

    const STANDARD: &str = "<html><body><h1>The Rust Standard Library</h1>\n<p><b>License:</b> MIT &#34;or&#34; Apache-2.0</p><pre>\nQuoted &#60;once&#62;\n</pre>\n<pre>Quoted &#60;once&#62;</pre></body></html>";
    const TABLE: &str = "| Asset | Author | Source | Licence | Notes |\n|---|---|---|---|---|\n\
        | `a.ttf` | Someone | [A font](https://example.com/font) | OFL-1.1 (`fonts/OFL.txt`) | |\n\
        | `b.ttf` | Someone | [A font](https://example.com/font) | OFL-1.1 (`fonts/OFL.txt`) | |\n\
        | `licenses/by-hand/` | Someone | [by-hand](https://example.com) | MIT | |\n";

    /// A checkout with what one package needs by hand, and the packages in a folder beside it.
    struct Place(tempfile::TempDir);

    impl Place {
        fn new() -> Self {
            let place = Self(tempfile::Builder::new().prefix("ecad-xtask-texts-").tempdir().unwrap());
            place.file("fonts/OFL.txt", "The font's licence\n");
            place.file("licenses/by-hand/LICENSE", "The MIT licence");
            place.file("licenses/by-hand/NOTICE.md", "Acknowledgements\nof by-hand");
            place.file("packages/by-hand/src/lib.rs", "");
            place.file("packages/plain/LICENSE-MIT", "\nThe MIT licence  \r\n");
            place.file("packages/plain/src/part/COPYING", "Part of plain");
            place.file("packages/plain/src/license.rs", "code");
            place.file("packages/plain/tests/LICENSE", "only for the tests");
            place
        }

        fn file(&self, at: &str, text: &str) {
            let path = self.0.path().join(at);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }

        fn package(&self, name: &str, version: &str, licence: &str, repository: Option<&str>) -> Package {
            Package {
                name: name.into(),
                version: version.into(),
                licence: Some(licence.into()),
                shipped: true,
                source: Some("registry+x".into()),
                repository: repository.map(str::to_string),
                folder: self.0.path().join("packages").join(name),
                way: Vec::new(),
            }
        }

        fn gather(&self, packages: &[Package], list: &List) -> Gathered {
            gather(self.0.path(), packages, list, &rows_of_others(TABLE), STANDARD)
        }
    }

    fn by_hand(package: &str) -> Vec<ByHand> {
        vec![ByHand { packages: vec![package.into()], folder: "by-hand".into() }]
    }

    fn list(texts: Vec<ByHand>, left_out: Vec<LeftOut>) -> List {
        let mut list = List::default();
        (list.texts, list.left_out) = (texts, left_out);
        list
    }

    /// The file `ecad-app` reads in its own test, written from packages, a font and the page of the standard library.
    #[test]
    fn the_file_holds_each_thing_with_its_texts_as_about_reads_them() {
        let place = Place::new();
        let mut ours = place.package("ours", "1.2.3", "MIT", None);
        ours.source = None;
        let mut builds = place.package("only-builds", "1.0.0", "MIT", None);
        builds.shipped = false;
        let packages = [
            place.package("plain", "2.0.0", "MIT OR Apache-2.0", None),
            ours,
            builds,
            place.package("by-hand", "1.0.0", "MIT", Some("https://example.com/by-hand")),
        ];
        let list = list(by_hand("by-hand 1.0.0"), vec![]);
        let found = place.gather(&packages, &list);
        assert_eq!((found.faults, found.unused), (vec![], vec![]));
        let example = crate::ecad_root().unwrap().join("crates/ecad-app/tests/all/shell/licences.txt");
        assert_eq!(found.document.write("ECADCraft 1.2.3 for a-system").unwrap(), std::fs::read_to_string(example).unwrap());
    }

    #[test]
    fn a_package_without_a_licence_text_or_with_a_gpl_one_is_a_fault() {
        let place = Place::new();
        let faults = |name: &str, version: &str, list: &List| place.gather(&[place.package(name, version, "MIT", None)], list).faults;
        let none = List::default();
        assert!(faults("plain", "2.0.0", &none).is_empty());
        assert!(faults("by-hand", "1.0.0", &none)[0].contains("by-hand 1.0.0 (MIT) brings no licence text"));
        // The texts were read for another version.
        let old = list(by_hand("by-hand 0.9.0"), vec![]);
        assert_eq!(faults("by-hand", "1.0.0", &old).len(), 1);
        // A notice, or the licence of a part, is not the package's licence.
        place.file("packages/part/NOTICE", "who made it");
        place.file("packages/part/inner/LICENSE", "of the part");
        assert_eq!(faults("part", "1.0.0", &none).len(), 1);
        place.file("packages/plain/LICENSE-GPL", "\n   GNU GENERAL PUBLIC LICENSE\n   Version 2, June 1991\n");
        assert!(faults("plain", "2.0.0", &none)[0].contains("LICENSE-GPL is a GPL"));
        let left_out = list(vec![], vec![LeftOut { package: "plain".into(), file: "LICENSE-GPL".into() }]);
        assert!(faults("plain", "2.0.0", &left_out).is_empty());
    }

    #[test]
    fn what_the_list_says_by_hand_and_no_package_needs_is_named() {
        let place = Place::new();
        let list = list(by_hand("by-hand 0.9.0"), vec![LeftOut { package: "plain".into(), file: "COPYING".into() }]);
        assert_eq!(place.gather(&[place.package("plain", "2.0.0", "MIT", None)], &list).unused.len(), 2);
    }

    /// A package from git has the licence of its repository, but not when it is another author's, kept in `vendor`.
    #[test]
    fn a_package_from_git_has_the_texts_of_its_repository() {
        let place = Place::new();
        place.file("packages/.git/HEAD", "");
        place.file("packages/LICENSE", "of the repository");
        for (folder, faults) in [("crates/one", 0), ("vendor/other", 1)] {
            place.file(&format!("packages/{folder}/src/lib.rs"), "");
            let mut package = place.package(folder, "1.0.0", "MIT", None);
            package.source = Some("git+https://example.com".into());
            assert_eq!(place.gather(&[package], &List::default()).faults.len(), faults, "{folder}");
        }
    }

    /// Windows gets a link of a git repository as a file with the name of the other.
    #[test]
    fn a_file_that_is_a_link_is_read_as_the_other() {
        let place = Place::new();
        place.file("packages/LICENSE", "of the repository");
        place.file("packages/linked/LICENSE", "../LICENSE");
        assert_eq!(read_text(&place.0.path().join("packages/linked/LICENSE")).unwrap(), "of the repository");
        place.file("packages/empty/LICENSE", " \n");
        assert!(read_text(&place.0.path().join("packages/empty/LICENSE")).is_err());
    }

    #[test]
    fn what_is_added_to_the_file_keeps_the_numbers_of_its_texts() {
        let found = |name: &str, text: &str| Found { name: name.into(), licence: "MIT".into(), from: "x".into(), texts: vec![text.into()] };
        let file = Document::of(vec![found("a", "of a"), found("c", "of c")]).write("x").unwrap();
        let more = with_more(&file, vec![found("B", "of b")]).unwrap();
        assert!(more.contains("\na | MIT | 1 | x\nB | MIT | 3 | x\nc | MIT | 2 | x\n"), "{more}");
        assert!(more.ends_with("\n===== TEXT 2 =====\nof c\n\n===== TEXT 3 =====\nof b\n"), "{more}");
        assert!(with_more("no list", vec![]).is_err());
    }

    #[test]
    fn a_part_that_would_break_the_file_is_refused() {
        let found = |name: &str, text: &str| vec![Found { name: name.into(), licence: "MIT".into(), from: "x".into(), texts: vec![text.into()] }];
        assert!(Document::of(found("a", "text")).write("x").is_ok());
        assert!(Document::of(found("a | b", "text")).write("x").is_err());
        assert!(Document::of(found("a", "x\n===== TEXT 9 =====")).write("x").is_err());
    }
}
