//! `cargo xtask licences`: the licence of every package ECAD is built from, and the notices of what is copied into it.
//!
//! - **Packages:** all those `cargo metadata` resolves for the platforms we ship ([`PLATFORMS`]), those in the shipped
//!   programs told apart from those used only to build or test. Each declares a licence expression, which must hold
//!   with the licences of [`LIST`]. A package may use another licence only as an exception by name, with its reason
//!   and whether it is agreed. A licence of the GPL family is never accepted, also not by the list.
//! - **The loader of an AppImage,** a separate program in front of ours, has a list of its own ([`mod@crate::appimage`]).
//! - **Their texts:** every package in the programs brings its licence text, or has it in `licenses/`; `--write` puts them
//!   in one file beside the programs, as a release build does ([`mod@crate::licence_texts`]).
//! - **The list only holds what is needed:** a licence, an exception or a text by hand no package needs fails.
//! - **Copied things:** each row of `ATTRIBUTION.md` for another author's work names a notice file that is there.
//!
//! It reads only what is on this machine: `cargo fetch --locked` brings the packages of the other platforms.

use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use crate::licence_texts::{self, Found, gather};
use crate::{appimage, ecad_root, release, release_dir};

/// The platforms the programs are built for.
const PLATFORMS: [&str; 3] = ["x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu", "x86_64-pc-windows-msvc"];
/// The licences allowed, and the exceptions, from the checkout's folder.
pub(crate) const LIST: &str = "licenses/allowed.json";
/// The table of things copied from others.
const ATTRIBUTION: &str = "ATTRIBUTION.md";
/// The author of our own work in [`ATTRIBUTION`].
const OURS: &str = "ECADCraft contributors";
/// The one licence there that asks for no notice.
const NO_NOTICE: &str = "CC0-1.0";

/// Writes the file of licences as well, for the programs built on this computer.
const WRITE: &str = "--write";

/// Checks the packages and the notices, and prints what was found.
pub(crate) fn licences(args: &[String]) -> Result<(), String> {
    let root = ecad_root()?;
    match args {
        [] => {}
        [write] if write == WRITE => return write_texts(&root, &[], &release_dir(&root)),
        _ => return Err(format!("usage: cargo xtask licences [{WRITE}]")),
    }
    let read = |file: &str| std::fs::read_to_string(root.join(file)).map_err(|e| format!("{file}: {e}"));
    let list = List::read(&read(LIST)?)?;
    let mut found: BTreeMap<String, Package> = BTreeMap::new();
    let mut with_all = BTreeMap::new();
    for platform in PLATFORMS {
        add_packages(&mut found, &metadata(&root, platform, &[])?, &release::PROGRAMS)?;
        // A release may be built with OPC UA, and its texts are asked for then.
        add_packages(&mut with_all, &metadata(&root, platform, &release::OPC_UA)?, &release::PROGRAMS)?;
    }
    let packages: Vec<Package> = found.into_values().collect();
    let mut faults = package_faults(&packages, &list);
    let attribution = read(ATTRIBUTION)?;
    faults.extend(notice_faults(&attribution, &root));
    let with_all: Vec<Package> = with_all.into_values().collect();
    let texts = gather(&root, &with_all, &list, &rows_of_others(&attribution), &licence_texts::standard_library(&root)?);
    faults.extend(texts.faults);
    faults.extend(texts.unused);
    faults.extend(of_the_loader(&root).err());

    for (shipped, title) in [(true, "in the programs"), (false, "only to build or test")] {
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for p in packages.iter().filter(|p| p.shipped == shipped) {
            *counts.entry(p.licence.as_deref().unwrap_or("no licence")).or_default() += 1;
        }
        println!("licences: {} packages {title}", counts.values().sum::<usize>());
        for (licence, n) in counts {
            println!("  {n:4}  {licence}");
        }
    }
    let (things, different) = texts.document.counts();
    println!("licences: {different} different texts of {things} things in the programs");
    for e in list.exceptions.iter().filter(|e| e.waiting) {
        println!("waiting for the owner's yes: {} ({}): {}", e.package, e.licences.join(", "), e.reason);
    }
    if faults.is_empty() {
        println!("licences: OK, with {} exceptions waiting for the owner's yes", list.exceptions.iter().filter(|e| e.waiting).count());
        Ok(())
    } else {
        Err(format!("licence problems:\n  {}", faults.join("\n  ")))
    }
}

/// Writes [`licence_texts::FILE`] in the folder `to`, for programs built on this computer with `features`.
///
/// # Errors
/// This is no platform we ship for, a package's licence is not accepted or brings no text, or the file cannot be written.
pub(crate) fn write_texts(root: &Path, features: &[&str], to: &Path) -> Result<(), String> {
    let here = format!("{}-", std::env::consts::ARCH);
    let here = PLATFORMS.iter().find(|p| p.starts_with(&here) && p.contains(std::env::consts::OS));
    let platform = here.ok_or("the programs are not given out for this system, so it has no file of licences")?;
    let read = |file: &str| std::fs::read_to_string(root.join(file)).map_err(|e| format!("{file}: {e}"));
    let list = List::read(&read(LIST)?)?;
    let mut found = BTreeMap::new();
    add_packages(&mut found, &metadata(root, platform, features)?, &release::PROGRAMS)?;
    let packages: Vec<Package> = found.into_values().filter(|p| p.shipped).collect();
    let mut faults = licence_faults(&packages, &list);
    let attribution = read(ATTRIBUTION)?;
    faults.extend(notice_faults(&attribution, root));
    let texts = gather(root, &packages, &list, &rows_of_others(&attribution), &licence_texts::standard_library(root)?);
    faults.extend(texts.faults);
    if !faults.is_empty() {
        return Err(format!("licence problems:\n  {}", faults.join("\n  ")));
    }
    let version = packages.iter().find(|p| p.name == release::PROGRAMS[0]).map_or("", |p| &p.version);
    let file = to.join(licence_texts::FILE);
    std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    write_document(&texts.document, &format!("ECADCraft {version} for {platform}"), &file)
}

/// Writes in the file `to` what the SolidCraft plugin holds from others: the packages compiled into its module, those of its
/// own workspace in `folder`, and what is copied into that folder.
///
/// # Errors
/// A package's licence is not accepted or brings no text, a notice is missing, or the file cannot be written.
pub(crate) fn write_plugin_texts(root: &Path, folder: &str, to: &Path) -> Result<(), String> {
    let read = |file: &str| std::fs::read_to_string(root.join(file)).map_err(|e| format!("{file}: {e}"));
    let list = List::read(&read(LIST)?)?;
    let mut found = BTreeMap::new();
    add_packages(&mut found, &metadata(&root.join(folder), release::PLUGIN_TARGET, &[])?, &[release::PLUGIN])?;
    let packages: Vec<Package> = found.into_values().filter(|p| p.shipped).collect();
    let attribution = read(ATTRIBUTION)?;
    let rows: Vec<Row<'_>> = rows_of_others(&attribution).into_iter().filter(|r| r.is_in(folder)).collect();
    let mut faults = licence_faults(&packages, &list);
    faults.extend(notice_faults(&attribution, root));
    let texts = gather(root, &packages, &list, &rows, &licence_texts::standard_library(root)?);
    faults.extend(texts.faults);
    if !faults.is_empty() {
        return Err(format!("licence problems of the SolidCraft plugin:\n  {}", faults.join("\n  ")));
    }
    let version = packages.iter().find(|p| p.name == release::PLUGIN).map_or("", |p| &p.version);
    write_document(&texts.document, &format!("The ECAD plugin {version} for SolidCraft, of ECADCraft"), to)
}

/// Writes `document`, which goes along with `program`, in `file`.
fn write_document(document: &licence_texts::Document, program: &str, file: &Path) -> Result<(), String> {
    std::fs::write(file, document.write(program)?).map_err(|e| format!("{}: {e}", file.display()))?;
    println!("licences: {} things and their texts in {}", document.counts().0, file.display());
    Ok(())
}

/// What the loader of an AppImage holds ([`appimage::holds`]), for the checkout at `root`.
///
/// # Errors
/// A licence of it is not accepted, or a text is missing.
pub(crate) fn of_the_loader(root: &Path) -> Result<Vec<Found>, String> {
    let list = List::read(&std::fs::read_to_string(root.join(LIST)).map_err(|e| format!("{LIST}: {e}"))?)?;
    appimage::holds(root, &|licence| list.allowed.iter().any(|l| l == licence))
}

/// `cargo metadata` with everything resolved for `platform`, as the lock file has it and without the network. One platform
/// at a time: asked for several, cargo follows a package of one into its dependencies on another, which no build has.
fn metadata(root: &Path, platform: &str, features: &[&str]) -> Result<Value, String> {
    let mut cargo = Command::new(env!("CARGO"));
    cargo.args(["metadata", "--format-version", "1", "--locked", "--offline", "--filter-platform", platform]).args(features).current_dir(root);
    let out = cargo.output().map_err(|e| format!("cargo metadata: {e}"))?;
    if !out.status.success() {
        let said = String::from_utf8_lossy(&out.stderr);
        return Err(format!("cargo metadata failed (`cargo fetch --locked` brings packages that are missing here):\n{}", said.trim()));
    }
    serde_json::from_slice(&out.stdout).map_err(|e| format!("cargo metadata: {e}"))
}

/// A licence expression. `X WITH Y` is one licence with that whole name.
#[derive(Debug, PartialEq)]
enum Expression {
    Licence(String),
    All(Vec<Expression>),
    Any(Vec<Expression>),
}

impl Expression {
    /// Reads `text`: `AND` binds closer than `OR`, and the older `/` between licences means `OR`.
    ///
    /// # Errors
    /// `text` is not an expression.
    fn read(text: &str) -> Result<Self, String> {
        let spaced = text.replace('(', " ( ").replace(')', " ) ").replace('/', " OR ");
        let mut words = spaced.split_whitespace().collect::<VecDeque<_>>();
        let read = Self::any(&mut words)?;
        words.front().map_or(Ok(read), |w| Err(format!("{w:?} is not expected there")))
    }

    fn any(words: &mut VecDeque<&str>) -> Result<Self, String> {
        let mut parts = vec![Self::all(words)?];
        while words.pop_front_if(|w| *w == "OR").is_some() {
            parts.push(Self::all(words)?);
        }
        Ok(if parts.len() == 1 { parts.remove(0) } else { Self::Any(parts) })
    }

    fn all(words: &mut VecDeque<&str>) -> Result<Self, String> {
        let mut parts = vec![Self::one(words)?];
        while words.pop_front_if(|w| *w == "AND").is_some() {
            parts.push(Self::one(words)?);
        }
        Ok(if parts.len() == 1 { parts.remove(0) } else { Self::All(parts) })
    }

    fn one(words: &mut VecDeque<&str>) -> Result<Self, String> {
        if words.pop_front_if(|w| *w == "(").is_some() {
            let inner = Self::any(words)?;
            return words.pop_front_if(|w| *w == ")").map(|_| inner).ok_or_else(|| "a bracket is not closed".into());
        }
        let licence = Self::name(words)?;
        if words.pop_front_if(|w| *w == "WITH").is_some() {
            return Ok(Self::Licence(format!("{licence} WITH {}", Self::name(words)?)));
        }
        Ok(Self::Licence(licence.to_string()))
    }

    fn name<'a>(words: &mut VecDeque<&'a str>) -> Result<&'a str, String> {
        words.pop_front_if(|w| !matches!(*w, "AND" | "OR" | "WITH" | "(" | ")")).ok_or_else(|| "a licence is missing".into())
    }

    /// Whether the expression holds when `allowed` says which licences are.
    fn holds(&self, allowed: &dyn Fn(&str) -> bool) -> bool {
        match self {
            Self::Licence(name) => allowed(name),
            Self::All(parts) => parts.iter().all(|p| p.holds(allowed)),
            Self::Any(parts) => parts.iter().any(|p| p.holds(allowed)),
        }
    }
}

/// GPL, LGPL and AGPL in every version, with or without an exception of their own.
fn is_gpl(licence: &str) -> bool {
    licence.to_ascii_uppercase().contains("GPL")
}

/// Whether `text` is a licence of that family, by the title it starts with.
pub(crate) fn is_gpl_title(text: &str) -> bool {
    let start: Vec<String> = text.split_whitespace().take(12).map(str::to_ascii_uppercase).collect();
    let start = start.join(" ");
    ["GNU GENERAL PUBLIC LICENSE", "GNU LESSER GENERAL PUBLIC LICENSE", "GNU LIBRARY GENERAL PUBLIC LICENSE", "GNU AFFERO GENERAL PUBLIC LICENSE"]
        .iter()
        .any(|title| start.contains(title))
}

/// The licence texts of packages that bring none, from their authors' own repository.
#[derive(Debug)]
pub(crate) struct ByHand {
    /// Each with its version, as the texts were read for that one: `name 1.0.0`.
    pub(crate) packages: Vec<String>,
    /// The folder in `licenses/`.
    pub(crate) folder: String,
}

/// A file of a package that is not given out with its texts.
#[derive(Debug)]
pub(crate) struct LeftOut {
    pub(crate) package: String,
    pub(crate) file: String,
}

/// A package that may use licences not on the list.
#[derive(Debug)]
struct Exception {
    package: String,
    licences: Vec<String>,
    reason: String,
    /// Not agreed yet.
    waiting: bool,
}

/// What [`LIST`] holds.
#[derive(Debug, Default)]
pub(crate) struct List {
    allowed: Vec<String>,
    exceptions: Vec<Exception>,
    pub(crate) texts: Vec<ByHand>,
    pub(crate) left_out: Vec<LeftOut>,
}

impl List {
    /// # Errors
    /// `text` is not such a list, an exception lacks its reason or its answer, or a licence is of the GPL family.
    fn read(text: &str) -> Result<Self, String> {
        let wrong = |what: &str| format!("{LIST}: {what}");
        let json: Value = serde_json::from_str(text).map_err(|e| wrong(&e.to_string()))?;
        let names = |v: &Value, what: &str| {
            let names: Option<Vec<String>> = v.as_array().and_then(|a| a.iter().map(|n| n.as_str().map(str::to_string)).collect());
            let names = names.filter(|n| !n.is_empty()).ok_or_else(|| wrong(&format!("{what} names no licences")))?;
            match names.iter().find(|n| is_gpl(n)) {
                Some(gpl) => Err(wrong(&format!("{what} names {gpl}: a GPL, LGPL or AGPL licence is never accepted"))),
                None => Ok(names),
            }
        };
        let mut exceptions = Vec::new();
        for e in json["exceptions"].as_array().ok_or_else(|| wrong("no list of exceptions"))? {
            let package = e["package"].as_str().filter(|p| !p.is_empty()).ok_or_else(|| wrong("an exception names no package"))?;
            let reason = e["reason"].as_str().filter(|r| !r.trim().is_empty()).ok_or_else(|| wrong(&format!("{package} has no reason")))?;
            let waiting = match e["owner"].as_str() {
                Some("waiting") => true,
                Some("yes") => false,
                _ => return Err(wrong(&format!("{package}: the owner's answer is \"waiting\" or \"yes\""))),
            };
            exceptions.push(Exception { package: package.into(), licences: names(&e["licences"], package)?, reason: reason.into(), waiting });
        }
        let rows = |key: &str| json[key].as_array().into_iter().flatten();
        let word = |e: &Value, key: &str, of: &str| {
            let word = e[key].as_str().map(str::trim).filter(|w| !w.is_empty());
            word.map(str::to_string).ok_or_else(|| wrong(&format!("a row of {of} has no {key}")))
        };
        let mut texts = Vec::new();
        for e in rows("texts") {
            word(e, "source", "texts")?;
            let packages: Option<Vec<String>> = e["packages"].as_array().and_then(|a| a.iter().map(|n| n.as_str().map(str::to_string)).collect());
            let packages = packages.filter(|p| !p.is_empty()).ok_or_else(|| wrong("a row of texts names no packages"))?;
            texts.push(ByHand { packages, folder: word(e, "folder", "texts")? });
        }
        let mut left_out = Vec::new();
        for e in rows("left_out") {
            word(e, "reason", "left_out")?;
            left_out.push(LeftOut { package: word(e, "package", "left_out")?, file: word(e, "file", "left_out")? });
        }
        Ok(Self { allowed: names(&json["allowed"], "the allowed list")?, exceptions, texts, left_out })
    }
}

/// A package of the workspace or one it uses.
#[derive(Debug)]
pub(crate) struct Package {
    pub(crate) name: String,
    pub(crate) version: String,
    pub(crate) licence: Option<String>,
    /// Compiled into a program we ship, on at least one platform.
    pub(crate) shipped: bool,
    /// Where it is taken from, as cargo writes it; `None` for one of ours.
    pub(crate) source: Option<String>,
    /// The address it gives for its code.
    pub(crate) repository: Option<String>,
    /// Where it is on this computer.
    pub(crate) folder: PathBuf,
    /// The shortest way to it, from a crate of ours.
    pub(crate) way: Vec<String>,
}

/// Adds to `found`, by id, every package of `meta` that is used, those reached from `programs` as shipped.
///
/// # Semantics
/// A program holds its normal dependencies and theirs. A build or test dependency, and a procedural macro with all it
/// uses, runs on the builder's machine and is not in the program.
///
/// # Errors
/// `meta` is not the metadata of a resolved workspace, or lacks a program.
fn add_packages(found: &mut BTreeMap<String, Package>, meta: &Value, programs: &[&str]) -> Result<(), String> {
    let list = |v: &Value, what: &str| v.as_array().cloned().ok_or(format!("cargo metadata: no {what}"));
    let packages = list(&meta["packages"], "packages")?;
    let nodes = list(&meta["resolve"]["nodes"], "resolve graph")?;
    let members = list(&meta["workspace_members"], "workspace members")?;
    let by_id = |all: &[Value]| all.iter().filter_map(|v| Some((v["id"].as_str()?.to_string(), v.clone()))).collect::<BTreeMap<_, _>>();
    let (packages, nodes) = (by_id(&packages), by_id(&nodes));
    let name = |id: &str| packages.get(id).and_then(|p| p["name"].as_str()).unwrap_or(id).to_string();
    let is_macro = |id: &str| {
        let targets = packages.get(id).and_then(|p| p["targets"].as_array());
        targets.into_iter().flatten().any(|t| t["kind"].as_array().is_some_and(|k| k.iter().any(|k| k == "proc-macro")))
    };
    let members: Vec<&str> = members.iter().filter_map(Value::as_str).collect();
    let mut starts = Vec::new();
    for program in programs {
        starts.push(*members.iter().find(|id| name(id) == *program).ok_or(format!("cargo metadata: no package {program}"))?);
    }

    for (shipped, starts) in [(true, starts), (false, members)] {
        let mut queue: VecDeque<(String, Vec<String>)> = starts.iter().map(|id| (id.to_string(), Vec::new())).collect();
        // What this pass has been to: the second goes through the packages of the first again, for their build dependencies.
        let mut seen: std::collections::BTreeSet<String> = queue.iter().map(|(id, _)| id.clone()).collect();
        while let Some((id, mut way)) = queue.pop_front() {
            way.push(name(&id));
            for dep in nodes.get(&id).and_then(|n| n["deps"].as_array()).into_iter().flatten() {
                let Some(to) = dep["pkg"].as_str() else { continue };
                let normal = dep["dep_kinds"].as_array().into_iter().flatten().any(|k| k["kind"].is_null());
                if (!shipped || (normal && !is_macro(to))) && seen.insert(to.to_string()) {
                    queue.push_back((to.to_string(), way.clone()));
                }
            }
            let package = packages.get(&id).ok_or(format!("cargo metadata: nothing about {id}"))?;
            // Shipped on one platform is shipped, whatever another platform uses it for.
            if found.get(&id).is_none_or(|p| shipped && !p.shipped) {
                let text = |key: &str| package[key].as_str().map(str::trim).filter(|t| !t.is_empty()).map(str::to_string);
                let (name, version) = (text("name").unwrap_or_default(), text("version").unwrap_or_default());
                let folder = text("manifest_path").and_then(|m| Path::new(&m).parent().map(Path::to_path_buf)).unwrap_or_default();
                let (licence, source, repository) = (text("license"), text("source"), text("repository"));
                found.insert(id, Package { name, version, licence, shipped, source, repository, folder, way });
            }
        }
    }
    Ok(())
}

/// What is wrong with the licences of `packages`.
fn licence_faults(packages: &[Package], list: &List) -> Vec<String> {
    read_licences(packages, list).1
}

/// The licences of `packages` that can be read, and what is wrong with them.
fn read_licences<'a>(packages: &'a [Package], list: &List) -> (Vec<(&'a Package, Expression)>, Vec<String>) {
    let mut out = Vec::new();
    let mut read: Vec<(&Package, Expression)> = Vec::new();
    for p in packages {
        let mut fault = |what: String| {
            let place = if p.shipped { "in the programs" } else { "only to build or test" };
            out.push(format!("{} {} ({place}, brought in by {}): {what}", p.name, p.version, p.way.join(" > ")));
        };
        let Some(licence) = &p.licence else {
            fault("it declares no licence".into());
            continue;
        };
        match Expression::read(licence) {
            Err(e) => fault(format!("its licence {licence:?} cannot be read: {e}")),
            Ok(e) if !e.holds(&|l| !is_gpl(l)) => fault(format!("{licence}: a GPL, LGPL or AGPL licence is never accepted")),
            Ok(e) => {
                if !e.holds(&|l| accepted(list, p, l)) {
                    fault(format!("{licence} is not allowed by {LIST}"));
                }
                read.push((p, e));
            }
        }
    }
    (read, out)
}

/// What is wrong with the licences of `packages`, and what `list` holds that none of them needs.
fn package_faults(packages: &[Package], list: &List) -> Vec<String> {
    let (read, mut out) = read_licences(packages, list);
    // Needed: with this one licence taken out, a package that uses it is refused.
    let needed = |only: Option<&str>, licence: &str| {
        let mut of = read.iter().filter(|(p, _)| only.is_none_or(|name| p.name == name));
        of.any(|(p, e)| e.holds(&|l| accepted(list, p, l)) && !e.holds(&|l| l != licence && accepted(list, p, l)))
    };
    for licence in list.allowed.iter().filter(|l| !needed(None, l)) {
        out.push(format!("{LIST}: no package needs {licence}; take it out"));
    }
    for e in &list.exceptions {
        for licence in e.licences.iter().filter(|l| !needed(Some(&e.package), l)) {
            out.push(format!("{LIST}: the exception of {} for {licence} is not needed; take it out", e.package));
        }
    }
    out
}

/// Whether `list` lets `package` use `licence`.
fn accepted(list: &List, package: &Package, licence: &str) -> bool {
    let exceptions = list.exceptions.iter().filter(|e| e.package == package.name).flat_map(|e| &e.licences);
    list.allowed.iter().chain(exceptions).any(|l| l == licence)
}

/// A row of [`ATTRIBUTION`].
pub(crate) struct Row<'a> {
    /// Its line in the file.
    pub(crate) line: usize,
    text: &'a str,
    asset: &'a str,
    author: &'a str,
    source: &'a str,
    licence: &'a str,
}

impl<'a> Row<'a> {
    /// Whether it is about a package the programs use, which brings its own texts.
    pub(crate) fn of_a_package(&self) -> bool {
        self.asset.contains("(dependency") || self.asset.trim_matches('`').starts_with("licenses/")
    }

    /// Whether it is about a file in `folder` of the repository.
    fn is_in(&self, folder: &str) -> bool {
        Path::new(self.asset.trim_matches('`')).starts_with(folder)
    }

    /// The name and the address of the first link to where it is from.
    pub(crate) fn link(&self) -> Option<(&'a str, &'a str)> {
        let (name, rest) = self.source.split_once('[')?.1.split_once("](")?;
        Some((name, rest.split_once(')')?.0))
    }

    /// Its licence, without where the text is.
    pub(crate) fn licence_name(&self) -> &'a str {
        self.licence.split_once(" (").map_or(self.licence, |(name, _)| name)
    }

    /// The notice files it names.
    pub(crate) fn notices(&self) -> Vec<&'a str> {
        self.text.split('`').skip(1).step_by(2).filter(|p| is_notice(p)).collect()
    }
}

/// The rows of `table`, those without their five cells as the number of their line.
fn rows(table: &str) -> impl Iterator<Item = Result<Row<'_>, usize>> {
    table.lines().enumerate().filter(|(_, l)| l.starts_with('|')).skip(2).map(|(n, text)| {
        let cells: Vec<&str> = text.trim().trim_matches('|').split('|').map(str::trim).collect();
        let [asset, author, source, licence, _] = cells[..] else { return Err(n + 1) };
        Ok(Row { line: n + 1, text, asset, author, source, licence })
    })
}

/// The rows of `table` for another author's work.
pub(crate) fn rows_of_others(table: &str) -> Vec<Row<'_>> {
    rows(table).flatten().filter(|r| r.author != OURS).collect()
}

/// The rows of `table` for another author's work whose notice is not named, or not under `root`.
fn notice_faults(table: &str, root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut any = false;
    for row in rows(table) {
        any = true;
        let row = match row {
            Ok(row) => row,
            Err(line) => {
                out.push(format!("{ATTRIBUTION}:{line}: a row has five cells"));
                continue;
            }
        };
        let (place, asset) = (format!("{ATTRIBUTION}:{}", row.line), row.asset);
        if row.author == OURS || row.licence == NO_NOTICE {
            continue;
        }
        let notices = row.notices();
        if notices.is_empty() {
            out.push(format!("{place}: {asset} names no notice file"));
        }
        for notice in notices {
            let path = root.join(notice);
            let there = path.is_file() || std::fs::read_dir(&path).is_ok_and(|mut files| files.next().is_some());
            if !there {
                out.push(format!("{place}: {asset}: its notice {notice} is not there"));
            }
        }
    }
    if !any {
        out.push(format!("{ATTRIBUTION}: no table found"));
    }
    out
}

/// Whether `path`, as [`ATTRIBUTION`] names it, is a licence text or a notice.
fn is_notice(path: &str) -> bool {
    let file = path.rsplit('/').next().unwrap_or(path);
    path.starts_with("licenses/") || matches!(file, "OFL.txt" | "NOTICE") || file.starts_with("LICENSE")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const PROGRAM: &str = "program";

    fn list(allowed: &[&str], exceptions: Value) -> List {
        List::read(&json!({"allowed": allowed, "exceptions": exceptions}).to_string()).unwrap()
    }

    /// A workspace of `program` and `tool`; each row is a package, its licence, who uses it, and how (`null`, `dev`, `build`).
    fn workspace(rows: &[(&str, Value, &str, Value)]) -> Value {
        let package = |name: &str, licence: &Value| {
            let kind = if name.ends_with("-macro") { "proc-macro" } else { "lib" };
            json!({"id": name, "name": name, "version": "1.0.0", "license": licence, "targets": [{"kind": [kind]}]})
        };
        let ours = [PROGRAM, "tool"];
        let mut packages: Vec<Value> = ours.iter().map(|n| package(n, &json!("MIT"))).collect();
        packages.extend(rows.iter().map(|(name, licence, _, _)| package(name, licence)));
        let node = |name: &str| {
            let deps = rows.iter().filter(|(_, _, by, _)| *by == name).map(|(to, _, _, kind)| json!({"pkg": to, "dep_kinds": [{"kind": kind}]}));
            json!({"id": name, "deps": deps.collect::<Vec<_>>()})
        };
        let nodes: Vec<Value> = ours.iter().copied().chain(rows.iter().map(|r| r.0)).map(node).collect();
        json!({"packages": packages, "workspace_members": ours, "resolve": {"nodes": nodes}})
    }

    /// The packages of `platforms`, one after another.
    fn packages(platforms: &[Value]) -> Vec<Package> {
        let mut found = BTreeMap::new();
        for meta in platforms {
            add_packages(&mut found, meta, &[PROGRAM]).unwrap();
        }
        found.into_values().collect()
    }

    fn faults(rows: &[(&str, Value, &str, Value)], list: &List) -> Vec<String> {
        package_faults(&packages(&[workspace(rows)]), list)
    }

    /// What is copied into the plugin's folder goes in its list, and nothing else that is copied.
    #[test]
    fn a_row_is_of_the_folder_its_file_is_in() {
        let table = "| Asset | Author | Source | Licence | Notes |\n|---|---|---|---|---|\n\
            | `plugins/one/wit/a.wit` | Someone | [A](https://example.com) | MIT | `plugins/one/NOTICE` |\n\
            | `plugins/one-more/b.wit` | Someone | [B](https://example.com) | MIT | `plugins/one-more/NOTICE` |\n\
            | `c.ttf` | Someone | [C](https://example.com) | OFL-1.1 (`OFL.txt`) | |\n";
        let of: Vec<usize> = rows_of_others(table).iter().filter(|r| r.is_in("plugins/one")).map(|r| r.line).collect();
        assert_eq!(of, [3]);
    }

    #[test]
    fn an_expression_holds_as_its_words_say() {
        let allowed = |l: &str| ["MIT", "Zlib", "Apache-2.0 WITH LLVM-exception"].contains(&l);
        let rows = [
            ("MIT", true),
            ("Other", false),
            ("Other OR MIT", true),
            ("Other AND MIT", false),
            ("Zlib AND MIT", true),
            ("Other/MIT", true),
            ("Other / MIT", true),
            ("Other AND Zlib OR MIT", true),
            ("MIT OR Zlib AND Other", true),
            ("(MIT OR Zlib) AND Other", false),
            ("(Other OR MIT) AND (Zlib)", true),
            ("Apache-2.0 WITH LLVM-exception", true),
            ("Apache-2.0", false),
            ("Apache-2.0 WITH Other-exception", false),
            ("MIT WITH LLVM-exception", false),
            ("Apache-2.0 WITH LLVM-exception AND MIT", true),
        ];
        for (text, holds) in rows {
            assert_eq!(Expression::read(text).unwrap().holds(&allowed), holds, "{text}");
        }
        for text in ["", "MIT OR", "AND MIT", "MIT Zlib", "(MIT", "MIT)", "MIT WITH", "MIT WITH (Zlib)", "()"] {
            assert!(Expression::read(text).is_err(), "{text}");
        }
    }

    #[test]
    fn a_package_without_an_allowed_licence_is_refused_and_says_who_brings_it_in() {
        let mit = list(&["MIT"], json!([]));
        let rows = [
            (json!("MIT"), None),
            (json!("MIT OR GPL-3.0-only"), None),
            (json!("MPL-2.0"), Some("not allowed")),
            (json!("Made-Up-1.0"), Some("not allowed")),
            (json!("MIT AND MPL-2.0"), Some("not allowed")),
            (Value::Null, Some("declares no licence")),
            (json!(" "), Some("declares no licence")),
            (json!("MIT MIT"), Some("cannot be read")),
            (json!("GPL-2.0-or-later"), Some("never accepted")),
            (json!("LGPL-2.1-only"), Some("never accepted")),
            (json!("AGPL-3.0 OR LGPL-3.0"), Some("never accepted")),
            (json!("MIT AND GPL-2.0-only WITH Classpath-exception-2.0"), Some("never accepted")),
        ];
        for (licence, fault) in rows {
            let said = faults(&[("middle", json!("MIT"), PROGRAM, Value::Null), ("deep", licence.clone(), "middle", Value::Null)], &mit);
            match fault {
                None => assert!(said.is_empty(), "{licence}: {said:?}"),
                Some(words) => {
                    assert_eq!(said.len(), 1, "{licence}: {said:?}");
                    assert!(said[0].contains(words) && said[0].contains("program > middle > deep"), "{licence}: {said:?}");
                }
            }
        }
    }

    #[test]
    fn what_is_in_the_programs_is_told_apart_from_what_builds_and_tests_them() {
        let mit = || json!("MIT");
        let rows = [
            ("library", mit(), PROGRAM, Value::Null),
            ("deeper", mit(), "library", Value::Null),
            ("builder", mit(), "library", json!("build")),
            ("under-builder", mit(), "builder", Value::Null),
            ("tester", mit(), PROGRAM, json!("dev")),
            ("a-macro", mit(), PROGRAM, Value::Null),
            ("under-macro", mit(), "a-macro", Value::Null),
            ("tool-library", mit(), "tool", Value::Null),
        ];
        let found = packages(&[workspace(&rows)]);
        assert_eq!(found.len(), rows.len() + 2);
        let shipped: Vec<&str> = found.iter().filter(|p| p.shipped).map(|p| p.name.as_str()).collect();
        assert_eq!(shipped, ["deeper", "library", PROGRAM]);
        // Those that only build or test are checked too.
        for (name, ..) in &rows {
            let bad: Vec<_> = rows.iter().map(|r| (r.0, if r.0 == *name { json!("MPL-2.0") } else { mit() }, r.2, r.3.clone())).collect();
            assert_eq!(faults(&bad, &list(&["MIT"], json!([]))).len(), 1, "{name}");
        }
        assert!(add_packages(&mut BTreeMap::new(), &workspace(&rows), &["not-there"]).is_err());
    }

    #[test]
    fn a_package_in_the_programs_on_one_platform_counts_as_in_them() {
        let on = |kind: Value| workspace(&[("both", json!("MIT"), PROGRAM, kind)]);
        for platforms in [[on(json!("dev")), on(Value::Null)], [on(Value::Null), on(json!("dev"))]] {
            assert!(packages(&platforms).iter().any(|p| p.name == "both" && p.shipped));
        }
    }

    #[test]
    fn an_exception_is_for_one_package_and_its_named_licence() {
        let exception = list(&["MIT"], json!([{"package": "special", "licences": ["MPL-2.0"], "owner": "waiting", "reason": "why"}]));
        assert!(exception.exceptions[0].waiting);
        let used = |name: &'static str, licence: &str| faults(&[(name, json!(licence), PROGRAM, Value::Null)], &exception);
        assert!(used("special", "MPL-2.0").is_empty());
        assert!(used("special", "MPL-2.0 AND MIT").is_empty());
        // The other package is refused, and the exception is left without a use.
        assert_eq!(used("other", "MPL-2.0").len(), 2);
        assert_eq!(used("special", "MPL-2.0 AND Made-Up-1.0").len(), 2);
        // The package no longer needs it.
        assert_eq!(used("special", "MIT OR MPL-2.0").len(), 1);
    }

    #[test]
    fn a_licence_no_package_needs_is_refused_in_the_list() {
        let both = list(&["MIT", "Zlib"], json!([]));
        assert!(faults(&[("a", json!("Zlib"), PROGRAM, Value::Null)], &both).is_empty());
        let said = faults(&[("a", json!("Zlib OR MIT"), PROGRAM, Value::Null)], &both);
        assert!(said.len() == 1 && said[0].contains("no package needs Zlib"), "{said:?}");
    }

    #[test]
    fn a_list_that_is_not_complete_or_names_a_gpl_licence_is_refused() {
        let exception = |licence: &str, owner: &str, reason: &str| json!({"allowed": ["MIT"], "exceptions": [{"package": "x", "licences": [licence], "owner": owner, "reason": reason}]});
        assert!(List::read(&exception("MPL-2.0", "yes", "why").to_string()).is_ok_and(|l| !l.exceptions[0].waiting));
        for (json, what) in [
            (exception("MPL-2.0", "yes", ""), "no reason"),
            (exception("MPL-2.0", "", "why"), "no answer"),
            (exception("LGPL-3.0-only", "yes", "why"), "a GPL licence as an exception"),
            (json!({"allowed": ["GPL-3.0-only"], "exceptions": []}), "a GPL licence as allowed"),
            (json!({"allowed": [], "exceptions": []}), "nothing allowed"),
            (json!({"allowed": ["MIT"]}), "no exceptions list"),
        ] {
            assert!(List::read(&json.to_string()).is_err(), "{what}");
        }
    }

    #[test]
    fn what_is_copied_from_others_names_a_notice_that_is_there() {
        let tmp = tempfile::Builder::new().prefix("ecad-xtask-notices-").tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("licenses/thing")).unwrap();
        std::fs::create_dir_all(tmp.path().join("licenses/empty")).unwrap();
        std::fs::write(tmp.path().join("licenses/thing/LICENSE-MIT"), "text").unwrap();
        let rows = [
            ("| `a.ttf` | Someone | x | MIT (`licenses/thing/LICENSE-MIT`) | |", 0, "its notice is there"),
            ("| `licenses/thing/` | Someone | x | MIT | |", 0, "a folder of notices"),
            ("| `licenses/empty/` | Someone | x | MIT | |", 1, "an empty folder"),
            ("| `a.ttf` | Someone | x | MIT | see `fonts/README.md` |", 1, "no notice named"),
            ("| `a.ttf` | Someone | x | OFL-1.1 (`fonts/OFL.txt`) | |", 1, "a notice that is not there"),
            ("| `a.icc` | Someone | x | CC0-1.0 | |", 0, "a licence that asks for none"),
            ("| `a.png` | ECADCraft contributors | x | MIT OR Apache-2.0 | |", 0, "our own"),
            ("| `a.rs` | Someone; adapted by ECADCraft contributors | x | MIT | |", 1, "only partly our own"),
            ("| `a.png` | Someone |", 1, "a broken row"),
        ];
        for (row, n, what) in rows {
            let table = format!("text\n\n| Asset | Author | Source | Licence | Notes |\n|---|---|---|---|---|\n{row}\n");
            assert_eq!(notice_faults(&table, tmp.path()).len(), n, "{what}");
        }
        assert_eq!(notice_faults("no table", tmp.path()).len(), 1);
    }

    /// The packages themselves are left to the command: a build has only those of its own platform at hand.
    #[test]
    fn this_repository_has_a_good_list_and_all_its_notices() {
        let root = ecad_root().unwrap();
        let read = |file: &str| std::fs::read_to_string(root.join(file)).unwrap();
        List::read(&read(LIST)).unwrap();
        assert_eq!(notice_faults(&read(ATTRIBUTION), &root), Vec::<String>::new());
        let loader = of_the_loader(&root).unwrap();
        assert!(loader.iter().any(|f| f.name.starts_with("libfuse ") && f.texts.iter().any(|t| is_gpl_title(t))));
    }
}
