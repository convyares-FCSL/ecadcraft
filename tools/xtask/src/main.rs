//! ECAD workspace checks.
//!
//! - `layers`: the layer table (Core, Engine, UI kit, App, Programs, Dev): Core
//!   uses no canvas and no UI toolkit, and Core crates depend only on Core crates before
//!   them; the canvas (`ecad-canvas`) uses no other ECAD crate, and its window comes only through its
//!   `view` feature.
//!   Developer tools (`tools/`) are kept apart from product code: no product
//!   crate depends on one except through its own `dev` feature, dev features are read only in a
//!   crate's `dev` module, and no product source reads a file under `tools/`. ECAD's interface kit
//!   (class UiKit) uses egui and the drawing style only, and ECAD UI sources do not
//!   style locally. Core crates other than
//!   `ecad-store` reach no OS (file system, environment, processes, network, clock). The crate
//!   rules: `anyhow` only in Programs, xtask and ecad-bench, `tokio` and the OPC UA library only in `ecad-opcua`, `rayon` only where
//!   the work is. Every workspace member has a README with the standard sections. Each family of
//!   rules is a module: [`mod@layers`], [`electrical_layers`], [`ui_style`], [`drawn_text`], [`errors`], [`readme`] and the
//!   `*_guards` modules; this file holds the shared source helpers and the commands.
//! - `licences`: the licence of every package ECAD is built from, and the notices of what is copied into it
//!   (see [`mod@licences`]), with every licence text of what is in the programs (see [`mod@licence_texts`]) and of what the
//!   loader of an AppImage holds (see [`mod@appimage`]).
//! - `lint`: every check of `ci` except the tests. `doc`: the API docs with every rustdoc warning an error, run by
//!   hand (before a docs change lands, and at the end gate), not part of `lint` or `ci`.
//! - `ci`: fmt, clippy `-D warnings`, tests (the slow set included), layers, licences. ECAD is
//!   desktop-only, so there is no wasm build.
//! - `bench`: the project load benchmark, release build, run on demand only. It is
//!   deliberately not part of `ci`; arguments after `bench` are passed to `ecad-bench`.
//! - `bench-gate`: the medium and the large project against the figures recorded for this machine
//!   (`bench_gate`).
//! - `test-changed`: the fast tests of the crates changed since the last push (the upstream
//!   branch; `--base` for another ref), and with `--with-dependents` of every crate that depends
//!   on them. The worker's default check; CI's quick
//!   check runs it with `--base origin/dev --with-dependents` on pull requests into dev.
//! - `i18n`: ECAD's message catalogs: the completeness report, the review sheet out and back in, and
//!   folding the pending files (see [`mod@i18n`]).
//! - `release`: the programs as they are given to other people, without the user's folder in them; `release-plugin`: the
//!   SolidCraft plugin's package, likewise (see [`mod@release`]).
//! - `package`: the files people download, made from that build (see [`mod@package`]).
//! - `clean-builds`: delete the build folders of every checkout under a folder, skipping those in
//!   use, and remove worktrees whose branch is merged into `origin/dev` (see [`clean`]).

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use serde_json::Value;
use sha2::{Digest, Sha256};

use drawn_text::*;
use errors::*;
use layers::*;
use readme::*;
use readme_shots::{exe, release_dir};
use ui_style::*;

mod appimage;
mod bench_gate;
mod clean;
mod defaults_guards;
mod drawn_text;
mod electrical_layers;
mod ending_guards;
mod engine_guards;
mod errors;
mod guide_pictures;
mod history_guards;
mod i18n;
mod layers;
mod licence_texts;
mod licences;
mod package;
mod packed_libraries;
mod pin_guards;
mod readme;
mod readme_shots;
mod release;
mod settings_guards;
mod starter_guards;
mod test_paths;
mod types_guards;
mod ui_style;
mod ui_text;
mod unpacked;
mod unsafe_guards;
mod views_guards;
mod wire_name_guards;

/// The checkout a command works on: the one cargo runs this program from, else the one around the current folder. Never
/// the folder it was compiled in, which is another checkout when two share a build folder.
///
/// # Errors
/// Neither is in an ECAD checkout.
fn ecad_root() -> Result<PathBuf, String> {
    let current = std::env::current_dir().map_err(|e| format!("the current folder cannot be read: {e}"))?;
    let given = std::env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from);
    given.as_deref().and_then(checkout_around).or_else(|| checkout_around(&current)).map(Path::to_path_buf).ok_or_else(|| {
        format!("no ECAD checkout found in {} or a folder above it; run cargo xtask inside the checkout to work on", current.display())
    })
}

/// The first folder from `folder` upwards that holds this workspace: its manifest, and this program's package.
fn checkout_around(folder: &Path) -> Option<&Path> {
    let is_ours = |p: &&Path| {
        let package = std::fs::read_to_string(p.join("tools").join("xtask").join("Cargo.toml"));
        p.join("Cargo.toml").is_file() && package.is_ok_and(|t| t.lines().any(|l| l.trim() == "name = \"ecad-xtask\""))
    };
    folder.ancestors().find(is_ours)
}

/// The SHA-256 of `file`, in small letters.
fn sha256(file: &Path) -> Result<String, String> {
    let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect())
}

fn run(cmd: &mut Command) -> Result<(), String> {
    let status = cmd.status().map_err(|e| format!("{cmd:?}: {e}"))?;
    if status.success() { Ok(()) } else { Err(format!("{cmd:?} failed ({status})")) }
}

/// The lines of `code` (the comment-stripped lines of `text`) that contain one of `patterns`
/// where a name starts (not inside a longer name: `fs::` does not match `ecad_fs::`), as
/// `rel:line: text`.
fn name_places(rel: &str, text: &str, code: &[&str], patterns: &[&str]) -> Vec<String> {
    let starts_name = |l: &str, i: usize| l.get(..i).and_then(|s| s.chars().next_back()).is_none_or(|c| !(c.is_alphanumeric() || c == '_'));
    code.iter()
        .enumerate()
        .filter(|(_, l)| patterns.iter().any(|p| l.match_indices(p).any(|(i, _)| starts_name(l, i))))
        .map(|(i, _)| format!("{rel}:{}: {}", i + 1, text.lines().nth(i).unwrap_or_default().trim()))
        .collect()
}

/// The packages of `meta` with their class and folder (packages not in [`TABLE`] are skipped;
/// [`layer_violations`] reports them).
fn classed_packages(meta: &Value) -> Result<Vec<(&str, Class, Option<PathBuf>, &Value)>, String> {
    Ok(meta["packages"]
        .as_array()
        .ok_or("cargo metadata: no packages")?
        .iter()
        .filter_map(|p| {
            let name = p["name"].as_str().unwrap_or_default();
            let dir = p["manifest_path"].as_str().map(PathBuf::from).and_then(|m| m.parent().map(Path::to_path_buf));
            class_of(name).map(|c| (name, c, dir, p))
        })
        .collect())
}

/// The lines of `text` (outside `//` comments) that contain one of `patterns`, as `rel:line: text`.
fn places_matching(rel: &str, text: &str, patterns: &[&str]) -> Vec<String> {
    let code = strip_line_comments(text);
    code.lines()
        .enumerate()
        .filter(|(_, l)| patterns.iter().any(|p| l.contains(p)))
        .map(|(i, _)| format!("{rel}:{}: {}", i + 1, text.lines().nth(i).unwrap_or_default().trim()))
        .collect()
}

/// A path as components, `.` and `..` resolved (never above the start).
fn normalise(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// `text` without `//` comments (a `//` inside a string literal is kept).
fn strip_line_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let mut in_str = false;
        let mut prev = '\0';
        let mut cut = line.len();
        for (i, c) in line.char_indices() {
            if c == '"' && prev != '\\' {
                in_str = !in_str;
            } else if !in_str && c == '/' && prev == '/' {
                cut = i - 1;
                break;
            }
            prev = c;
        }
        out.push_str(line.get(..cut).unwrap_or(line));
        out.push('\n');
    }
    out
}

/// The string literals in `span`, in order.
fn literals(span: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur: Option<String> = None;
    let mut prev = '\0';
    for c in span.chars() {
        match (&mut cur, c) {
            (None, '"') => cur = Some(String::new()),
            (Some(s), '"') if prev != '\\' => {
                out.push(std::mem::take(s));
                cur = None;
            }
            (Some(s), c) => s.push(c),
            (None, _) => {}
        }
        prev = c;
    }
    out
}

/// Every `.rs` file under `dir`.
fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            rust_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// `cargo metadata` of the ECAD workspace, without dependencies.
fn metadata() -> Result<Value, String> {
    let out = Command::new(env!("CARGO"))
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .current_dir(ecad_root()?)
        .output()
        .map_err(|e| e.to_string())?;
    serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())
}

fn layers() -> Result<(), String> {
    let meta = metadata()?;
    let mut v = layer_violations(&meta)?;
    v.extend(source_violations(&meta)?);
    v.extend(path_violations(&meta)?);
    v.extend(pin_guards::violations(&meta)?);
    v.extend(dependency_rule_violations(&meta)?);
    v.extend(os_violations(&meta)?);
    v.extend(readme_violations(&meta)?);
    v.extend(string_error_violations(&meta)?);
    v.extend(drawn_text_violations(&meta)?);
    v.extend(types_guards::violations(&meta)?);
    v.extend(views_guards::violations(&meta)?);
    v.extend(wire_name_guards::violations(&meta)?);
    v.extend(engine_guards::violations(&meta)?);
    v.extend(electrical_layers::violations(&meta)?);
    v.extend(starter_guards::violations(&meta)?);
    v.extend(settings_guards::violations(&meta)?);
    v.extend(defaults_guards::violations(&meta)?);
    v.extend(history_guards::violations(&meta)?);
    v.extend(test_paths::violations(&meta)?);
    v.extend(unsafe_guards::violations(&ecad_root()?)?);
    v.extend(ending_guards::violations(&ecad_root()?)?);
    if v.is_empty() {
        println!("layers: OK");
        Ok(())
    } else {
        Err(format!("layering violations:\n  {}", v.join("\n  ")))
    }
}

/// Every check of [`ci`] except the tests: formatting, clippy with all targets and features and
/// with the default ones, layers and licences. The QA gate's CI runs this in one job
/// and the tests in sharded nextest jobs (`.github/workflows/ci.yml`), so a check added here
/// reaches CI without a workflow change.
fn lint() -> Result<(), String> {
    let root = ecad_root()?;
    let cargo = env!("CARGO");
    run(Command::new(cargo).args(["fmt", "--all", "--check"]).current_dir(&root))?;
    run(Command::new(cargo).args(["clippy", "--workspace", "--all-targets", "--all-features", "--", "-D", "warnings"]).current_dir(&root))?;
    run(Command::new(cargo).args(["clippy", "--workspace", "--", "-D", "warnings"]).current_dir(&root))?;
    layers()?;
    // The licence check reads the packages of every platform; a build brings only those of its own.
    run(Command::new(cargo).args(["fetch", "--locked"]).current_dir(&root))?;
    licences::licences(&[])
}

/// The workspace's API docs with every rustdoc warning an error: private items included, as most
/// items are `pub(crate)`, so a link to one resolves and is not a warning. Run by hand, not part of [`lint`].
fn doc() -> Result<(), String> {
    run(Command::new(env!("CARGO"))
        .args(["doc", "--workspace", "--no-deps", "--document-private-items", "--keep-going"])
        .env("RUSTDOCFLAGS", DOC_FLAGS)
        .current_dir(ecad_root()?))
}

/// The rustdoc flags of [`doc`]: warnings fail, links from public docs to private items do not.
const DOC_FLAGS: &str = "-D warnings -A rustdoc::private_intra_doc_links";

fn ci() -> Result<(), String> {
    lint()?;
    // All features: the fault-injection containment tests run in CI, never in normal builds.
    // The slow set too (`#[ignore = "slow: …"]`): this is the QA gate's full suite.
    run(Command::new(env!("CARGO")).args(["test", "--workspace", "--all-features", "--", "--include-ignored"]).current_dir(ecad_root()?))
}

const USAGE: &str = "usage: cargo xtask <layers|licences|lint|doc|ci|bench|bench-gate|demo|sample|readme-shots|guide-pictures|package|release|release-plugin|test-changed|clean-builds|i18n>
  i18n report [--lang fr|de] [--all] | export --lang fr|de [--out PATH] [--csv] | import --lang fr|de PATH [--dry-run] | fold-pending [--dry-run] | rekey [--dry-run]
        the interface catalogs: what each lacks (never fails), the review sheet out, the checked
        sheet back in (docs/developer/localization.md)
  test-changed [--base <ref>] [--with-dependents] [--dry-run] [-- <test arguments>]
        fast tests of the crates changed since <ref> (default: the branch's upstream, so what
        was not pushed yet; for a branch never pushed, since its merge base with origin/dev;
        committed or not); never the slow set (#[ignore = \"slow: …\"]), which runs at the QA
        gate; --with-dependents also tests every crate that depends on them (CI runs that on
        pull requests into dev, so workers leave it off); --dry-run only names the crates
  lint
        every check of ci except the tests: fmt, clippy (all features and default), layers,
        licences (after cargo fetch, for the packages of the other platforms)
  licences [--write]
        the licence of every package in the programs, and of those that only build or test them, on
        Linux and Windows, against licenses/allowed.json; that each in the programs has its text; and
        the notices ATTRIBUTION.md names; --write puts the texts of the programs for this system in
        licences.txt in the release folder, as release does
  doc
        the API docs (private items included) with every rustdoc warning an error; run by
        hand before a docs change lands and at the end gate, not part of lint
  clean-builds --root <folder> [--dry-run]
        delete target in each folder under <folder> and under <folder>/_tmp,
        skipping folders a cargo or rustc is using; remove git worktrees whose branch is merged
        into origin/dev (never with uncommitted changes); print the space freed
  demo [<path.ecadproj>] [--force]
        write the demo project (default demo.ecadproj in ECADCraft in your
        Documents folder) from examples/demo/commands.jsonl; an existing file needs --force
  sample <name> [<path.ecadproj>] [--force]
        write the sample project samples/<name>.ecadproj from samples/<name>/commands.jsonl;
        an existing file needs --force
  readme-shots [--out <folder>]
        retake the main README's pictures from the demo (release build; opens a window and drives it
        over the control channel): the control page as it prints, the window, the panel layout,
        the parts list; default folder docs/images
  guide-pictures [--out <folder>]
        retake the pictures of the user guides, each cut to what its words are about, from the demo and from
        a new project; opens no window; default folder docs/images/guides
  package [--built] [--out <folder>] [--libraries <folder>] [--no-pages] [--appimage <appimagetool> <runtime>]
        the files people download, for this system, from what release builds (--built: from what is
        there): in Windows an installer (needs WiX 5.0.2) and a zip, on Linux a .tar.gz, a .deb and,
        with its tool and runtime, an AppImage; default folder packages in the release folder
  release
        build ecad-desktop and ecad-mcp as they are given to other people: the paths of this machine
        (the user's folder, cargo's, the checkout's) get neutral names, and the build fails when a
        program still holds one; with the samples, our licence and every licence text beside them
  release-plugin
        build the SolidCraft plugin the same way and make its package, in solidcraft-plugin in the
        release folder, with every licence text in it (needs the wasm32-unknown-unknown target)
  bench [--tier small|medium|large|all] [--keep <folder>] [--projects <folder>] [--compare <earlier.json>]
        project load benchmark (release build), run on demand only; not part of ci
  bench-gate <machine> [--results <file>] [--record <version>]
        the medium and the large project against the figures recorded for that machine in
        docs/reference/benchmarks.md: which steps are above them and by how much";

/// The demo project (`ecad-demo`, built from `examples/demo/commands.jsonl` through the MCP
/// `execute` tool), with `args` passed through: `[<path.ecadproj>] [--force]`.
fn demo(args: &[String]) -> Result<(), String> {
    run(Command::new(env!("CARGO"))
        .args(["run", "--release", "--package", "ecad-mcp", "--bin", "ecad-demo", "--"])
        .args(args)
        .current_dir(ecad_root()?))
}

/// A sample project (`ecad-sample`) from its list `samples/<name>/commands.jsonl`, with the other `args` passed through:
/// `<name> [<path.ecadproj>] [--force]`.
fn sample(args: &[String]) -> Result<(), String> {
    let name = args.first().filter(|a| !a.starts_with('-')).ok_or("usage: cargo xtask sample <name> [<path.ecadproj>] [--force]")?;
    let list = Path::new("samples").join(name).join("commands.jsonl");
    run(Command::new(env!("CARGO"))
        .args(["run", "--release", "--package", "ecad-mcp", "--bin", "ecad-sample", "--"])
        .arg(list)
        .args(&args[1..])
        .current_dir(ecad_root()?))
}

/// The load benchmark in release, with `args` passed through. Never called by [`ci`]. It times whole calls through the
/// `ecad-mcp` program, which is built first.
fn bench(args: &[String]) -> Result<(), String> {
    run(Command::new(env!("CARGO")).args(["build", "--release", "--package", "ecad-mcp", "--bin", "ecad-mcp"]).current_dir(ecad_root()?))?;
    run(Command::new(env!("CARGO")).args(["run", "--release", "--package", "ecad-bench", "--"]).args(args).current_dir(ecad_root()?))
}

/// Files that change every crate's build: the workspace manifest and lock file, cargo's
/// configuration and the toolchain file; and at the repository root, cargo's
/// configuration (merged into every build below it) and the toolchain file. `path` is lower case, relative to the repository root; `workspace` is the workspace
/// folder the same way, with a trailing `/` (empty at the root).
fn affects_everything(path: &str, workspace: &str) -> bool {
    let build = |p: &str| matches!(p, "cargo.toml" | "rust-toolchain.toml" | "rust-toolchain") || p.starts_with(".cargo/");
    path.strip_prefix(workspace).is_some_and(|p| build(p) || p == "cargo.lock") || build(path)
}

/// Folders and files of the workspace that belong to no package but are read into one at build time
/// (`include_str!`), with the package that reads them: a change there selects every package that does.
const READ_BY: &[(&str, &str)] = &[
    // The libraries in the program.
    ("library/iso/", "ecad-iso"),
    ("library/base/", "ecad-iso"),
    // The few default values and the two lists that the model computes with.
    ("library/iso/defaults.toml", "ecad-model"),
    ("library/base/defaults.toml", "ecad-model"),
    ("library/iso/potentials.csv", "ecad-model"),
    ("library/base/conductor_colours.csv", "ecad-model"),
    // The demo's command list, embedded by `ecad-mcp`'s demo module (`cargo xtask demo`).
    ("examples/", "ecad-mcp"),
    // The samples: `ecad-engine` opens each, and `ecad-mcp` makes them from their lists (`cargo xtask sample`).
    ("samples/", "ecad-engine"),
    ("samples/", "ecad-mcp"),
    // The guides and their pictures, embedded by `ecad-app`'s Help, whose tests read them.
    ("docs/user/", "ecad-app"),
    ("docs/images/guides/", "ecad-app"),
];

/// The workspace members whose tests to run after `changed` (paths relative to the repository
/// root `repo`).
///
/// # Semantics
///
/// A changed file selects the innermost local package whose folder holds it; then, with
/// `with_dependents`, every workspace member that depends on a selected package, directly or not,
/// through any kind of dependency (dev included), is selected too. A crate outside the workspace used by path is a package in
/// `meta`, so a change there selects the crates that use it. The files [`affects_everything`] names
/// (the workspace manifest and lock file, the repository root manifest, cargo configuration and
/// toolchain files) select every member. Markdown files and files in no package
/// (docs, tools, CI) select nothing, except the folders [`READ_BY`] names, which select the
/// package that reads them. `meta` is `cargo metadata --format-version 1` output with
/// its resolve graph. The result is sorted by name.
///
/// # Errors
///
/// `meta` has no package list or no resolve graph.
fn crates_to_test(meta: &Value, repo: &str, changed: &[String], with_dependents: bool) -> Result<Vec<String>, String> {
    let norm = |s: &str| s.replace('\\', "/").trim_end_matches('/').to_lowercase();
    let repo = norm(repo);
    let relative = |dir: &str| dir.strip_prefix(&repo).map(|r| format!("{}/", r.trim_start_matches('/')));
    let workspace_root = norm(meta["workspace_root"].as_str().ok_or("cargo metadata: no workspace root")?);
    let workspace = relative(&workspace_root).map(|w| if w == "/" { String::new() } else { w }).unwrap_or_default();
    let pkgs = meta["packages"].as_array().ok_or("cargo metadata: no packages")?;
    let members: BTreeSet<&str> = meta["workspace_members"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    // (id, name, folder relative to the repository root with a trailing `/`) of each local package.
    let mut local: Vec<(&str, &str, String)> = Vec::new();
    for p in pkgs.iter().filter(|p| p["source"].is_null()) {
        let (Some(id), Some(name), Some(manifest)) = (p["id"].as_str(), p["name"].as_str(), p["manifest_path"].as_str()) else {
            continue;
        };
        let manifest = norm(manifest);
        let dir = manifest.strip_suffix("/cargo.toml").unwrap_or(&manifest);
        if let Some(rel) = relative(dir) {
            local.push((id, name, rel));
        }
    }
    let mut hit: BTreeSet<&str> = BTreeSet::new();
    for path in changed.iter().map(|p| norm(p)) {
        let rest = path.strip_prefix(workspace.as_str());
        let readers: Vec<&str> = READ_BY.iter().filter(|(at, _)| rest.is_some_and(|p| p.starts_with(at))).map(|(_, reader)| *reader).collect();
        if !readers.is_empty() {
            hit.extend(local.iter().filter(|(_, name, _)| readers.contains(name)).map(|(id, _, _)| id));
            continue;
        }
        if path.ends_with(".md") {
            continue;
        }
        if affects_everything(&path, &workspace) {
            hit.extend(members.iter().copied());
            continue;
        }
        let owner = local.iter().filter(|(_, _, dir)| path.starts_with(dir.as_str())).max_by_key(|(_, _, dir)| dir.len());
        if let Some((id, _, _)) = owner {
            hit.insert(id);
        }
    }
    // With dependents: everything that depends on a selected package, to a fixed point (the
    // graph is finite and each pass adds at least one package, so this ends).
    let nodes = meta["resolve"]["nodes"].as_array().ok_or("cargo metadata: no resolve graph")?;
    if with_dependents {
        loop {
            let before = hit.len();
            for n in nodes {
                let Some(id) = n["id"].as_str() else { continue };
                let deps = n["deps"].as_array().into_iter().flatten().filter_map(|d| d["pkg"].as_str());
                if !hit.contains(id) && deps.clone().any(|d| hit.contains(d)) {
                    hit.insert(id);
                }
            }
            if hit.len() == before {
                break;
            }
        }
    }
    let mut out: Vec<String> =
        local.iter().filter(|(id, _, _)| hit.contains(id) && members.contains(id)).map(|(_, name, _)| name.to_string()).collect();
    out.sort();
    out.dedup();
    Ok(out)
}

/// `git <args>` in `dir`, its output split into lines. Paths are printed as they are, not quoted
/// (`core.quotepath=off`), so a non-ASCII file name still matches its package.
fn git_lines(dir: &Path, args: &[&str]) -> Result<Vec<String>, String> {
    let out =
        Command::new("git").args(["-c", "core.quotepath=off"]).args(args).current_dir(dir).output().map_err(|e| format!("git {args:?}: {e}"))?;
    if !out.status.success() {
        return Err(format!("git {args:?} failed: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).lines().map(str::to_string).filter(|l| !l.is_empty()).collect())
}

/// What the name of a program that made room for its next build ends with.
const ASIDE: &str = ".aside";

/// Make room for the next build of the running `program`: rename its file, and the one in `deps` beside it that cargo links it
/// from, which Windows allows while it runs. Files renamed so by runs that have ended are deleted; the next build makes the
/// program again.
///
/// # Errors
/// A file is there and cannot be renamed.
fn step_aside(program: &Path) -> std::io::Result<()> {
    let (Some(folder), Some(name)) = (program.parent(), program.file_name().and_then(|n| n.to_str())) else { return Ok(()) };
    for (folder, name) in [(folder.to_path_buf(), name.to_string()), (folder.join("deps"), name.replace('-', "_"))] {
        let ours = |n: &str| n.starts_with(&name) && n.ends_with(ASIDE);
        for old in std::fs::read_dir(&folder).into_iter().flatten().flatten().filter(|e| e.file_name().to_str().is_some_and(ours)) {
            // One that still runs stays.
            let _ = std::fs::remove_file(old.path());
        }
        match std::fs::rename(folder.join(&name), folder.join(format!("{name}.{}{ASIDE}", std::process::id()))) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    Ok(())
}

/// `cargo xtask test-changed [--base <ref>] [--with-dependents] [--dry-run] [-- <test arguments>]`:
/// runs `cargo test --all-features` for [`crates_to_test`] of the files changed since the merge
/// base with `<ref>` (default: the branch's upstream, `@{upstream}`, so what was not pushed yet;
/// without one, `origin/dev`, so everything since the branch left it), committed, staged,
/// unstaged or untracked. Dependents only with `--with-dependents`.
fn test_changed(args: &[String]) -> Result<(), String> {
    let (ours, passed) = match args.iter().position(|a| a == "--") {
        Some(i) => (args.get(..i).unwrap_or_default(), args.get(i + 1..).unwrap_or_default()),
        None => (args, &[][..]),
    };
    let mut base: Option<&str> = None;
    let mut dry_run = false;
    let mut with_dependents = false;
    let mut it = ours.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--base" => base = Some(it.next().ok_or("--base needs a git ref")?),
            "--dry-run" => dry_run = true,
            "--with-dependents" => with_dependents = true,
            other => return Err(format!("test-changed: unknown argument {other:?}\n{USAGE}")),
        }
    }
    let root = ecad_root()?;
    let repo = root.as_path();
    let base = match base {
        Some(b) => b.to_string(),
        // The upstream (what was not pushed yet); a branch never pushed: since it left `origin/dev`
        // (the diff below is from the merge base).
        None => ["@{upstream}", "origin/dev", "HEAD"]
            .into_iter()
            .find(|b| git_lines(repo, &["rev-parse", "--verify", "--quiet", b]).is_ok())
            .ok_or("test-changed: no upstream, no origin/dev and no HEAD; pass --base <ref>")?
            .to_string(),
    };
    let mut changed: BTreeSet<String> = BTreeSet::new();
    changed.extend(git_lines(repo, &["diff", "--no-renames", "--name-only", &format!("{base}...HEAD")])?);
    changed.extend(git_lines(repo, &["diff", "--no-renames", "--name-only", "HEAD"])?);
    changed.extend(git_lines(repo, &["ls-files", "--others", "--exclude-standard"])?);
    let out = Command::new(env!("CARGO")).args(["metadata", "--format-version", "1"]).current_dir(&root).output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!("cargo metadata failed: {}", String::from_utf8_lossy(&out.stderr)));
    }
    let meta: Value = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
    let changed: Vec<String> = changed.into_iter().collect();
    let crates = crates_to_test(&meta, &repo.to_string_lossy(), &changed, with_dependents)?;
    let scope = if with_dependents { "crates and their dependents" } else { "crates" };
    println!("test-changed: {} files changed since {base}; {scope}: {}", changed.len(), crates.join(" "));
    if crates.is_empty() {
        println!("test-changed: nothing to test");
        return Ok(());
    }
    if dry_run {
        return Ok(());
    }
    // Windows lets no program that runs be replaced, and cargo may build this one again for its own tests.
    if cfg!(windows) && crates.iter().any(|c| c == env!("CARGO_PKG_NAME")) {
        let program = std::env::current_exe().map_err(|e| format!("test-changed: this program's own file is not known: {e}"))?;
        step_aside(&program).map_err(|e| format!("test-changed: {} cannot be renamed: {e}", program.display()))?;
    }
    let mut cmd = Command::new(env!("CARGO"));
    cmd.args(["test", "--all-features"]).current_dir(&root);
    for c in &crates {
        cmd.args(["-p", c]);
    }
    if !passed.is_empty() {
        cmd.arg("--").args(passed);
    }
    run(&mut cmd)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match work(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

/// Runs the command `args` names, after saying which checkout it works on.
fn work(args: &[String]) -> Result<(), String> {
    let root = ecad_root()?;
    eprintln!("ecad-xtask: works on {}", root.display());
    let rest = args.get(1..).unwrap_or_default();
    match args.first().map(String::as_str).unwrap_or_default() {
        "layers" => layers(),
        "licences" => licences::licences(rest),
        "lint" => lint(),
        "doc" => doc(),
        "ci" => ci(),
        "bench" => bench(rest),
        "bench-gate" => bench_gate::bench_gate(rest),
        "demo" => demo(rest),
        "sample" => sample(rest),
        "guide-pictures" => guide_pictures::guide_pictures(rest),
        "readme-shots" => readme_shots::readme_shots(rest),
        "package" => package::package(rest),
        "release" => release::release(rest),
        "release-plugin" => release::release_plugin(rest),
        "test-changed" => test_changed(rest),
        "clean-builds" => clean::clean_builds(rest, &root),
        "i18n" => i18n::run(rest),
        _ => Err(USAGE.into()),
    }
}

#[cfg(test)]
mod tests {
    /// Literal text styling in drawing code is found; styles, bounds, comments and the
    /// test module are not.
    #[test]
    fn drawn_text_guard_finds_literal_text_styling() {
        let cases: &[(&str, usize)] = &[
            ("fn f() { let t = Text { height: 2.5, style: x }; }", 1),
            ("fn f() { let t = Text { height: -1.0 }; }", 1),
            ("fn f() { t.style = \"Standard\".into(); }", 1),
            ("fn f() { let s = STYLE_BOLD; }", 1),
            ("pub const XREF_TEXT_MM: f64 = 2.5;", 1),
            ("const FULL_HEIGHT_MM: f64 = 260.0;", 1),
            ("const MAX_TEXT_MM: f64 = 10.0;", 0),
            ("fn f() { let t = Text { height: style.height }; }", 0),
            ("// height: 2.5 in a comment", 0),
            ("const GAP_MM: f64 = 1.0;", 0),
            (
                "fn f() {}
#[cfg(test)]
mod tests {
    fn t() { let h = Text { height: 2.5 }; }
}",
                0,
            ),
        ];
        for (text, n) in cases {
            assert_eq!(drawn_text_places("x.rs", text).len(), *n, "{text}");
        }
    }

    use super::*;

    /// A product crate may depend on a `tools/` crate only
    /// optionally, through its own `dev` feature, never on by default (except the desktop app); a
    /// crate is under `tools/` exactly when its class is Dev.
    #[test]
    fn product_crates_reach_developer_tools_only_through_their_dev_feature() {
        let pkg = |name: &str, dir: &str, deps: Value, features: Value| serde_json::json!({"name": name, "manifest_path": format!("C:\\w\\{dir}\\Cargo.toml"), "dependencies": deps, "features": features});
        let insp = |optional: bool, kind: Option<&str>| serde_json::json!([{"name": "ecad-inspector", "kind": kind, "optional": optional}]);
        let rows: &[(Value, usize, &str)] = &[
            (pkg("ecad-file", "crates\\ecad-file", insp(false, None), serde_json::json!({})), 1, "a plain dependency"),
            (pkg("ecad-file", "crates\\ecad-file", insp(false, Some("dev")), serde_json::json!({})), 1, "a dev-dependency"),
            (pkg("ecad-file", "crates\\ecad-file", insp(true, None), serde_json::json!({"dev": ["dep:ecad-inspector"]})), 0, "optional, by `dev`"),
            (
                pkg(
                    "ecad-file",
                    "crates\\ecad-file",
                    insp(true, None),
                    serde_json::json!({"dev": ["dep:ecad-inspector"], "extra": ["ecad-inspector/x"]}),
                ),
                1,
                "also enabled by another feature",
            ),
            (
                pkg(
                    "ecad-file",
                    "crates\\ecad-file",
                    insp(true, None),
                    serde_json::json!({"ecad-inspector": ["dep:ecad-inspector"], "dev": ["ecad-inspector"]}),
                ),
                1,
                "an implicit feature named after it",
            ),
            (
                pkg("ecad-file", "crates\\ecad-file", insp(true, None), serde_json::json!({"default": ["dev"], "dev": ["dep:ecad-inspector"]})),
                1,
                "dev on by default",
            ),
            (
                pkg("ecad-app", "crates\\ecad-app", insp(true, None), serde_json::json!({"default": ["dev"], "dev": ["dep:ecad-inspector"]})),
                0,
                "the desktop app's dev on by default (Q1)",
            ),
            (pkg("ecad-inspector", "crates\\ecad-inspector", serde_json::json!([]), serde_json::json!({})), 1, "a Dev crate outside tools/"),
            (pkg("ecad-file", "tools\\ecad-file", serde_json::json!([]), serde_json::json!({})), 1, "a product crate inside tools/"),
            (
                pkg("ecad-inspector", "tools\\ecad-inspector", serde_json::json!([{"name": "egui", "kind": null}]), serde_json::json!({})),
                0,
                "a Dev crate may use anything",
            ),
        ];
        for (p, want, what) in rows {
            let meta = serde_json::json!({"workspace_root": "C:\\w", "packages": [p]});
            let v = layer_violations(&meta).unwrap();
            assert_eq!(v.len(), *want, "{what}: {v:?}");
        }
    }

    /// Rule 2 (and 4): dev features are read only in the crate's `dev` module, or on the attribute
    /// line before a one-line hook into it.
    #[test]
    fn dev_features_are_read_only_in_the_dev_slot() {
        let rows: &[(&str, &str, usize)] = &[
            ("crates/c/src/dev.rs", "fn f() -> bool { cfg!(feature = \"verify-invariants\") }", 0),
            ("crates/c/src/dev/oracle.rs", "#[cfg(feature = \"fault-injection\")]\nfn big() {\n}\n", 0),
            ("crates/c/src/lib.rs", "#[cfg(feature = \"test-ops\")]\nmod dev;\n", 0),
            ("crates/c/src/ledger.rs", "    #[cfg(feature = \"fault-injection\")]\n    crate::dev::maybe_panic(at);\n", 0),
            ("crates/c/src/ledger.rs", "    #[cfg(feature = \"fault-injection\")]\n    if crate::dev::fail() {\n        return;\n    }\n", 1),
            ("crates/c/src/ledger.rs", "fn f() -> bool { cfg!(feature = \"verify-invariants\") }", 1),
            ("crates/c/src/ledger.rs", "#[cfg(any(test, feature=\"dev\"))]\nfn helper() {}\n", 1),
            ("crates/c/src/ledger.rs", "// #[cfg(feature = \"dev\")] in a comment\n#[cfg(feature = \"serde\")]\nfn f() {}\n", 0),
        ];
        for (rel, text, want) in rows {
            let v = dev_feature_places(rel, text);
            assert_eq!(v.len(), *want, "{rel}: {text:?}: {v:?}");
        }
    }

    /// Rule 3 (and 4): no product source reads a file under `tools/`.
    #[test]
    fn product_sources_do_not_read_files_under_dev() {
        let root = Path::new("C:/w");
        let krate = Path::new("C:/w/apps/ecad-mcp");
        let file = Path::new("C:/w/apps/ecad-mcp/src/demo.rs");
        let rows: &[(&str, usize)] = &[
            // The path on the next line, `include!`, and a path built on the crate
            // folder.
            ("pub const T: &str = include_str!(\n    \"../../../tools/ecad-inspector/page/index.html\"\n);", 1),
            ("include!(\"../../../tools/ecad-inspector/src/text.rs\");", 1),
            ("const P: &str = include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/../../tools/ecad-inspector/page/index.html\"));", 1),
            ("const Q: &str = include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/../../examples/demo/commands.jsonl\"));", 0),
            ("let url = \"http://x\"; // include_str!(\"../../../tools/x\")", 0),
            ("pub const C: &str = include_str!(\"../../../examples/demo/commands.jsonl\");", 0),
            ("pub const P: &str = include_str!(\"../../../tools/ecad-inspector/page/index.html\");", 1),
            ("static B: &[u8] = include_bytes!(\"../../../tools/x.bin\");", 1),
            ("#[path = \"../../../tools/ecad-inspector/src/text.rs\"]", 1),
            ("// include_str!(\"../../../tools/x\") in a comment", 0),
        ];
        for (text, want) in rows {
            assert_eq!(dev_file_reads(root, krate, file, text).len(), *want, "{text}");
        }
    }

    /// Every `layers` rule on this workspace: no violation, and every allowlist entry is still needed.
    #[test]
    fn this_workspace_keeps_developer_tools_apart() {
        let root = ecad_root().unwrap();
        let out = Command::new(env!("CARGO")).args(["metadata", "--format-version", "1", "--no-deps"]).current_dir(&root).output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        let meta: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(layer_violations(&meta).unwrap(), Vec::<String>::new());
        assert_eq!(source_violations(&meta).unwrap(), Vec::<String>::new());
        assert_eq!(path_violations(&meta).unwrap(), Vec::<String>::new());
        assert_eq!(dependency_rule_violations(&meta).unwrap(), Vec::<String>::new());
        assert_eq!(os_violations(&meta).unwrap(), Vec::<String>::new());
        assert_eq!(readme_violations(&meta).unwrap(), Vec::<String>::new());
    }

    /// A small graph: `core` ← `mid` ← `app`, `mid` ← `bench` (dev only), `lone`, and a crate
    /// outside the workspace, `up` ← `mid`; the workspace is in `ws/`.
    fn graph() -> Value {
        let pkg = |name: &str, dir: &str| serde_json::json!({"id": name, "name": name, "source": null, "manifest_path": format!("C:\\r\\{dir}\\Cargo.toml")});
        let node =
            |id: &str, deps: &[&str]| serde_json::json!({"id": id, "deps": deps.iter().map(|d| serde_json::json!({"pkg": d})).collect::<Vec<_>>()});
        serde_json::json!({
            "packages": [
                pkg("core", "ws\\crates\\core"), pkg("mid", "ws\\crates\\mid"), pkg("app", "ws\\apps\\app"),
                pkg("bench", "ws\\crates\\bench"), pkg("lone", "ws\\apps\\lone"), pkg("up", "crates\\up"),
                {"id": "serde", "name": "serde", "source": "registry", "manifest_path": "C:\\cargo\\serde\\Cargo.toml"}
            ],
            "workspace_root": "C:\\r\\ws",
            "workspace_members": ["core", "mid", "app", "bench", "lone"],
            "resolve": {"nodes": [
                node("core", &["serde"]), node("mid", &["core", "up"]), node("app", &["mid"]),
                node("bench", &["mid"]), node("lone", &["serde"]), node("up", &[]), node("serde", &[])
            ]}
        })
    }

    #[test]
    fn test_changed_picks_changed_crates_and_their_dependents() {
        let rows: &[(&[&str], &[&str])] = &[
            (&["ws/crates/core/src/lib.rs"], &["app", "bench", "core", "mid"]),
            (&["ws/apps/lone/src/main.rs"], &["lone"]),
            (&["ws/apps/app/tests/all/x.rs"], &["app"]),
            (&["crates/up/src/lib.rs"], &["app", "bench", "mid"]),
            (&["ws/Cargo.lock"], &["app", "bench", "core", "lone", "mid"]),
            (&["ws/.cargo/config.toml"], &["app", "bench", "core", "lone", "mid"]),
            // The repository root: cargo's configuration reaches every build.
            (&["Cargo.toml"], &["app", "bench", "core", "lone", "mid"]),
            (&[".cargo/config.toml"], &["app", "bench", "core", "lone", "mid"]),
            (&["Cargo.lock"], &[]),
            // A file moved between crates: with `--no-renames` git lists both paths, and both count.
            (&["ws/apps/lone/src/moved.rs", "ws/crates/core/src/moved.rs"], &["app", "bench", "core", "lone", "mid"]),
            (&["ws/crates/core/README.md", "ws/docs/x.rs", ".github/workflows/ci.yml"], &[]),
            (&["WS\\Apps\\Lone\\src\\main.rs"], &["lone"]),
        ];
        for (changed, want) in rows {
            let changed: Vec<String> = changed.iter().map(|s| s.to_string()).collect();
            assert_eq!(crates_to_test(&graph(), "c:/r/", &changed, true).unwrap(), *want, "{changed:?}");
        }
    }

    /// Without `--with-dependents` (the worker's default), only the changed crates themselves.
    #[test]
    fn test_changed_without_dependents_picks_only_the_changed_crates() {
        let rows: &[(&[&str], &[&str])] = &[
            (&["ws/crates/core/src/lib.rs"], &["core"]),
            (&["crates/up/src/lib.rs"], &[]),
            (&["ws/apps/app/tests/all/x.rs", "ws/crates/mid/src/m.rs"], &["app", "mid"]),
            (&["ws/Cargo.lock"], &["app", "bench", "core", "lone", "mid"]),
        ];
        for (changed, want) in rows {
            let changed: Vec<String> = changed.iter().map(|s| s.to_string()).collect();
            assert_eq!(crates_to_test(&graph(), "c:/r/", &changed, false).unwrap(), *want, "{changed:?}");
        }
    }

    /// A program that runs makes room for its next build, and what an ended run left is deleted.
    #[test]
    fn a_running_program_makes_room_for_its_next_build() {
        let tmp = tempfile::Builder::new().prefix("ecad-xtask-aside-").tempdir().unwrap();
        let name = format!("ecad-made-up{}", std::env::consts::EXE_SUFFIX);
        let (program, deps) = (tmp.path().join(&name), tmp.path().join("deps"));
        let twin = deps.join(name.replace('-', "_"));
        std::fs::create_dir_all(&deps).unwrap();
        std::fs::copy(std::env::current_exe().unwrap(), &twin).unwrap();
        std::fs::hard_link(&twin, &program).unwrap();
        std::fs::write(tmp.path().join(format!("{name}.1{ASIDE}")), "left").unwrap();
        // This test's own program, which waits as the child.
        let mut start = Command::new(&program);
        start.args(["--exact", "tests::child_waits_for_its_input_to_end", "--ignored", "--nocapture"]).env("ECAD_TEST_CHILD", "1");
        start.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped());
        let mut child = loop {
            match start.spawn() {
                // A child another test starts meanwhile holds the copy open for writing until it runs its own program.
                Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy => std::thread::yield_now(),
                started => break started.unwrap(),
            }
        };
        let mut said = std::io::BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        while !line.contains("waits") {
            line.clear();
            assert!(std::io::BufRead::read_line(&mut said, &mut line).unwrap() > 0, "the child runs");
        }
        step_aside(&program).unwrap();
        for file in [&program, &twin] {
            assert!(!file.exists(), "{}", file.display());
            std::fs::write(file, "the next build").unwrap();
        }
        assert!(!tmp.path().join(format!("{name}.1{ASIDE}")).exists(), "an ended run's is deleted");
        assert!(child.try_wait().unwrap().is_none(), "it still runs");
        drop(child.stdin.take());
        std::io::copy(&mut said, &mut std::io::sink()).unwrap();
        assert!(child.wait().unwrap().success());
    }

    #[test]
    #[ignore = "run by a_running_program_makes_room_for_its_next_build in a child process"]
    fn child_waits_for_its_input_to_end() {
        if std::env::var_os("ECAD_TEST_CHILD").is_none() {
            return;
        }
        use std::io::Write as _;
        writeln!(std::io::stdout(), "\nwaits").unwrap();
        std::io::copy(&mut std::io::stdin(), &mut std::io::sink()).unwrap();
    }

    /// `test-changed` on the real workspace graph.
    #[test]
    fn test_changed_on_this_workspace() {
        let root = ecad_root().unwrap();
        let out = Command::new(env!("CARGO")).args(["metadata", "--format-version", "1"]).current_dir(&root).output().unwrap();
        assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        let meta: Value = serde_json::from_slice(&out.stdout).unwrap();
        let repo = root.to_string_lossy().to_string();
        let pick = |f: &str| crates_to_test(&meta, &repo, &[f.to_string()], true).unwrap();
        assert_eq!(
            pick("crates/ecad-model/src/lib.rs"),
            [
                "ecad-app",
                "ecad-bench",
                "ecad-desktop",
                "ecad-drawing-style",
                "ecad-electrical",
                "ecad-engine",
                "ecad-file",
                "ecad-inspector",
                "ecad-iso",
                "ecad-library",
                "ecad-mcp",
                "ecad-model",
                "ecad-simulation",
                "ecad-widgets"
            ]
        );
        assert_eq!(pick("crates/ecad-app/src/lib.rs"), ["ecad-app", "ecad-bench", "ecad-desktop", "ecad-mcp"]);
        assert_eq!(
            pick("crates/ecad-store/src/lib.rs"),
            [
                "ecad-app",
                "ecad-bench",
                "ecad-desktop",
                "ecad-drawing-style",
                "ecad-electrical",
                "ecad-engine",
                "ecad-file",
                "ecad-inspector",
                "ecad-iso",
                "ecad-library",
                "ecad-mcp",
                "ecad-simulation",
                "ecad-store"
            ]
        );
        assert_eq!(pick("crates/ecad-canvas/src/lib.rs"), ["ecad-app", "ecad-bench", "ecad-canvas", "ecad-desktop", "ecad-engine", "ecad-mcp"]);
        assert!(pick("docs/developer/build.md").is_empty());
        // The built-in symbols are made a library file of while ecad-iso is built.
        assert_eq!(pick("library/iso/symbols/contacts/no.toml"), pick("crates/ecad-iso/src/lib.rs"));
        assert!(pick("library/iso/symbols/contacts/no.toml").iter().any(|c| c == "ecad-electrical"));
        assert!(pick("library/base/defaults.toml").iter().any(|c| c == "ecad-model"));
        // The guides and their pictures are embedded by ecad-app.
        for guide in ["docs/user/quick-start.md", "docs/images/guides/quick-start-circuit.png"] {
            assert_eq!(pick(guide), pick("crates/ecad-app/src/lib.rs"), "{guide}");
        }
        // The demo's command list is embedded by ecad-mcp.
        assert_eq!(pick("examples/demo/commands.jsonl"), ["ecad-bench", "ecad-mcp"]);
        // The samples are opened by ecad-engine's tests and made by ecad-mcp's.
        assert!(
            pick("samples/basic/commands.jsonl").iter().any(|c| c == "ecad-mcp") && pick("samples/samples.json").iter().any(|c| c == "ecad-engine")
        );
        assert_eq!(pick("Cargo.toml").len(), meta["workspace_members"].as_array().map_or(0, Vec::len));
    }

    /// #53: a dev-dependency is held to the layer order too: no crate depends on a layer above it, not even in tests.
    #[test]
    fn dev_dependencies_may_not_reach_a_layer_above() {
        let one = |name: &str, dep: &str, kind: Value| serde_json::json!({"packages": [{"name": name, "dependencies": [{"name": dep, "kind": kind}]}], "workspace_root": ""});
        let rows: &[(&str, &str, Value, usize, &str)] = &[
            ("ecad-app", "ecad-mcp", serde_json::json!("dev"), 1, "App tests using a program"),
            ("ecad-app", "ecad-desktop", serde_json::json!("dev"), 1, "App tests using a program"),
            ("ecad-mcp", "ecad-app", serde_json::json!("dev"), 0, "a program's tests use the app"),
            ("ecad-electrical", "ecad-engine", serde_json::json!("dev"), 1, "Core tests using the engine"),
            ("ecad-simulation", "ecad-engine", serde_json::json!("dev"), 1, "Core tests using the engine"),
            ("ecad-engine", "ecad-model", serde_json::json!("dev"), 0, "the engine's tests use Core"),
        ];
        for (name, dep, kind, n, what) in rows {
            let v = layer_violations(&one(name, dep, kind.clone())).unwrap();
            assert_eq!(v.len(), *n, "{what}: {v:?}");
        }
    }

    /// The UiKit crate may use egui, epaint and
    /// ecad-model only (dev-dependencies aside); another ECAD crate is a violation.
    #[test]
    fn the_ui_kit_uses_egui_and_the_tokens_only() {
        let kit = |deps: Value| serde_json::json!({"packages": [{"name": "ecad-widgets", "dependencies": deps}], "workspace_root": ""});
        let rows: &[(Value, usize, &str)] = &[
            (
                serde_json::json!([{"name": "egui", "kind": null}, {"name": "epaint", "kind": null}, {"name": "ecad-model", "kind": null}]),
                0,
                "allowed",
            ),
            (serde_json::json!([{"name": "egui_kittest", "kind": "dev"}]), 0, "a test-only dependency"),
            (serde_json::json!([{"name": "egui_extras", "kind": null}]), 1, "another toolkit crate"),
            (serde_json::json!([{"name": "ecad-file", "kind": null}]), 1, "another ECAD crate"),
            (serde_json::json!([{"name": "eframe", "kind": null}]), 1, "an app shell"),
        ];
        for (deps, n, what) in rows {
            let v = layer_violations(&kit(deps.clone())).unwrap();
            assert_eq!(v.len(), *n, "{what}: {v:?}");
        }
    }

    /// ECAD UI sources take colours, sizes and fonts from the
    /// tokens; local styling is found, comments are not.
    #[test]
    fn local_styling_is_found() {
        let rows: &[(&str, usize)] = &[
            ("let c = egui::Color32::from_rgb(1, 2, 3);", 1),
            (
                "let c = Color32::from_gray(9);
let f = FontId::new(12.0, FontFamily::Proportional);",
                2,
            ),
            ("let r = egui::CornerRadius::same(4);", 1),
            ("let c = egui::Color32::from_rgba_unmultiplied(1, 2, 3, 4);", 1),
            ("let f = egui::FontId::proportional(12.0);", 1),
            ("let f = egui::FontId::monospace(12.0);", 1),
            ("let r = egui::Rounding::same(2.0);", 1),
            ("let c = theme::Colours::get().text;", 1),
            (
                "// Color32::from_rgb(1, 2, 3) in a comment
let c = ecad_widgets::color(SHELL.text);",
                0,
            ),
            ("let c = theme::tokens().text; // not Color32::from_rgb", 0),
        ];
        for (text, n) in rows {
            assert_eq!(local_style_places("crates/ecad-app/src/x.rs", text).len(), *n, "{text}");
        }
    }

    /// The UI, its kit and the canvas write no colour in, and fade one by a named step; the tables, colours made of what
    /// another holds, tests and comments are not counted.
    #[test]
    fn written_in_colours_and_fades_are_found() {
        let rows: &[(&str, usize)] = &[
            ("let c = Color32::from_rgb(1, 2, 3);", 1),
            ("let c = Color32::from_rgba_unmultiplied(\n    0x10,\n    c.g,\n    c.b,\n    c.a);", 1),
            ("let c = Color32::from_rgb(c.0, c.1, c.2);", 0),
            ("let c = egui::Color32::BLACK;", 1),
            ("let c = Color32::LIGHT_BLUE;", 1),
            ("let c = Color32::TRANSPARENT; let d = Color32::PLACEHOLDER;", 0),
            ("fn f(c: Color32) -> Color32 { c }", 0),
            ("let c = Color32::from_black_alpha(shade);", 1),
            ("let c = Color32::from_white_alpha(120);", 1),
            ("let c = Color::hex(0x112233);", 1),
            ("let c = Rgb(0, 0, 0);", 1),
            ("let Rgb(r, g, b) = c; let d = Rgb(r, g, b);", 0),
            ("let c = ink.gamma_multiply(0.6);", 1),
            ("let c = ink.gamma_multiply(fade::QUIET);", 0),
            ("let c = ink.at_percent(18);", 1),
            ("let c = ink.at_percent(s.pill_percent);", 0),
            ("// Color32::BLACK", 0),
            ("fn f() {}\n#[cfg(test)]\nmod tests {\n    const C: Color32 = Color32::WHITE;\n}", 0),
        ];
        for (text, n) in rows {
            for rel in ["crates/ecad-app/src/x.rs", "crates/ecad-widgets/src/x.rs", "crates/ecad-canvas/src/view/x.rs"] {
                assert_eq!(written_colour_places(rel, text).len(), *n, "{rel}: {text}");
            }
            for table in ["crates/ecad-widgets/src/tokens/shell.rs", "crates/ecad-canvas/src/view/theme.rs"] {
                assert_eq!(written_colour_places(table, text).len(), 0, "{table}: {text}");
            }
        }
    }

    /// The text-error counter counts lines, outside comments.
    #[test]
    fn text_errors_are_counted_by_line() {
        let text = "fn a() -> Result<u8, String> {
    Err(format!(\"x\"))
}
// fn b() -> Result<(), String>
fn c() -> std::result::Result<Vec<u8>,String> { Ok(vec![]) }
";
        assert_eq!(string_error_counts(text), (2, 1));
    }

    /// Direct OS access in Core and the app, and disk access in the engine, is found where a name
    /// starts, outside comments and the test module; the app may read the monotonic clock.
    #[test]
    fn os_access_is_found_outside_comments_and_tests() {
        let rows: &[(&str, usize)] = &[
            ("let b = std::fs::read(p)?;", 1),
            ("use std::fs;\nlet b = fs::read(p)?;", 2),
            ("let v = std::env::var(\"X\");", 1),
            ("let v = env::var(\"X\");", 1),
            ("let id = std::process::id();", 1),
            ("let t = std::time::SystemTime::now();", 1),
            ("let t = Instant::now();", 1),
            ("let t = chrono::Utc::now();", 1),
            ("let r = prefs::get();", 0),
            ("if path.is_file() {", 1),
            ("if !dir.exists() {", 1),
            ("let m = path.metadata()?;", 1),
            ("if ecad_store::disk::exists(dir) {", 0),
            ("// std::fs::read in a comment", 0),
            ("let a = 1;\n#[cfg(test)]\nmod tests {\n    fn t() { std::fs::read(\"x\"); }\n}", 0),
        ];
        for (text, n) in rows {
            assert_eq!(os_places(Class::Core, "crates/ecad-model/src/x.rs", text).len(), *n, "{text}");
        }
        let app: &[(&str, usize)] = &[
            ("let t = Instant::now();", 0),
            ("let t = std::time::Instant::now();", 0),
            ("let t = std::time::SystemTime::now();", 1),
            ("let b = std::fs::read(p)?;", 1),
            ("let t = chrono::Local::now();", 1),
        ];
        for (text, n) in app {
            assert_eq!(os_places(Class::App, "crates/ecad-app/src/x.rs", text).len(), *n, "{text}");
        }
        let engine: &[(&str, usize)] = &[
            ("let b = std::fs::read(p)?;", 1),
            ("if folder.exists() {", 1),
            ("let v = std::env::var_os(\"HOME\");", 0),
            ("let t = std::time::SystemTime::now();", 0),
            ("let b = ecad_store::disk::read(p)?;", 0),
        ];
        for (text, n) in engine {
            assert_eq!(os_places(Class::Engine, "crates/ecad-engine/src/x.rs", text).len(), *n, "{text}");
        }
    }

    /// `anyhow` only in Programs, xtask and ecad-bench, `tokio` only in ecad-opcua,
    /// `rayon` only in model, file, electrical and engine as a plain dependency.
    #[test]
    fn the_dependency_rules() {
        let dep = |name: &str, kind: Value, target: Value| serde_json::json!({"name": name, "kind": kind, "target": target});
        let opt = |name: &str| serde_json::json!({"name": name, "kind": null, "target": null, "optional": true});
        let none = serde_json::json!({});
        let opc_ua = |req: &str, features: &[&str], kind: Value| serde_json::json!({"name": "async-opcua", "kind": kind, "target": null, "req": req, "features": features, "uses_default_features": false});
        let by_feature = serde_json::json!({"opcua": ["dep:ecad-opcua"]});
        let by_default = serde_json::json!({"opcua": ["dep:ecad-opcua"], "default": ["opcua"]});
        let by_another = serde_json::json!({"opcua": ["dep:ecad-opcua"], "all": ["opcua"], "default": ["all"]});
        let wasm: Value = "cfg(not(target_arch = \"wasm32\"))".into();
        let rows: &[(&str, Value, &Value, usize, &str)] = &[
            ("ecad-model", dep("anyhow", Value::Null, Value::Null), &none, 1, "anyhow in a library"),
            ("ecad-model", dep("anyhow", "dev".into(), Value::Null), &none, 0, "anyhow in a library's tests"),
            ("ecad-desktop", dep("anyhow", Value::Null, Value::Null), &none, 0, "anyhow in a program"),
            ("ecad-mcp", dep("anyhow", Value::Null, Value::Null), &none, 0, "anyhow in a program"),
            ("ecad-app", dep("anyhow", Value::Null, Value::Null), &none, 1, "anyhow in the app library"),
            ("ecad-engine", dep("anyhow", Value::Null, Value::Null), &none, 1, "anyhow in the Engine"),
            ("ecad-xtask", dep("anyhow", Value::Null, Value::Null), &none, 0, "anyhow in xtask"),
            ("ecad-bench", dep("anyhow", Value::Null, Value::Null), &none, 0, "anyhow in ecad-bench"),
            ("ecad-inspector", dep("anyhow", Value::Null, Value::Null), &none, 1, "anyhow in another Dev crate"),
            ("ecad-desktop", dep("tokio", Value::Null, Value::Null), &none, 1, "tokio in a program"),
            ("ecad-store", dep("tokio", "dev".into(), Value::Null), &none, 1, "tokio in tests"),
            ("ecad-opcua", dep("tokio", Value::Null, Value::Null), &none, 0, "tokio in the way to OPC UA servers"),
            ("ecad-opcua", opc_ua("=0.20.1", &["client"], Value::Null), &none, 0, "the OPC UA client"),
            ("ecad-opcua", opc_ua("=0.20.1", &["client", "server"], "dev".into()), &none, 0, "its server in tests"),
            ("ecad-opcua", opc_ua("=0.20.1", &["client", "server"], Value::Null), &none, 1, "its server in the program"),
            ("ecad-opcua", opc_ua("^0.20.1", &["client"], Value::Null), &none, 1, "a version that can move"),
            ("ecad-opcua", opc_ua("=0.21.0", &["client"], Value::Null), &none, 1, "another version"),
            ("ecad-desktop", opc_ua("=0.20.1", &["client"], Value::Null), &none, 1, "the OPC UA library in a program"),
            ("ecad-opcua", dep("async-opcua-client", Value::Null, Value::Null), &none, 1, "a part of it by itself"),
            ("ecad-desktop", opt("ecad-opcua"), &by_feature, 0, "OPC UA by its feature"),
            ("ecad-desktop", opt("ecad-opcua"), &by_default, 1, "OPC UA by default"),
            ("ecad-desktop", opt("ecad-opcua"), &by_another, 1, "OPC UA by default, through another feature"),
            ("ecad-desktop", dep("ecad-opcua", Value::Null, Value::Null), &none, 1, "OPC UA always"),
            ("ecad-model", dep("rayon", Value::Null, Value::Null), &none, 0, "rayon in the model"),
            ("ecad-electrical", dep("rayon", Value::Null, Value::Null), &none, 0, "rayon in the rules"),
            ("ecad-engine", dep("rayon", Value::Null, Value::Null), &none, 0, "rayon in the Engine"),
            ("ecad-file", dep("rayon", Value::Null, wasm.clone()), &none, 1, "rayon in a target table"),
            ("ecad-file", dep("rayon", "dev".into(), Value::Null), &none, 1, "rayon as a dev-dependency"),
            ("ecad-file", opt("rayon"), &none, 1, "rayon optional"),
            ("ecad-app", dep("rayon", Value::Null, Value::Null), &none, 1, "rayon in the app"),
            ("ecad-store", dep("rayon", Value::Null, Value::Null), &none, 1, "rayon in the store"),
            ("ecad-model", dep("serde", Value::Null, Value::Null), &none, 0, "anything else"),
        ];
        for (pkg, d, features, n, what) in rows {
            let meta = serde_json::json!({"packages": [{"name": pkg, "dependencies": [d], "features": features}]});
            assert_eq!(dependency_rule_violations(&meta).unwrap().len(), *n, "{what}: {pkg}: {d}");
        }
    }

    /// The Engine's sources name no view, nor do `ecad-mcp`'s, ecad-electrical's and ecad-simulation's no drawing
    /// crate at all; comments and longer names do not count, and the app and the desktop program are free.
    #[test]
    fn forbidden_paths_are_found_in_app_programs_and_the_rules() {
        let rows: &[(&str, &str, usize)] = &[
            ("ecad-engine", "use ecad_canvas::view::CadApp;", 1),
            ("ecad-mcp", "use ecad_canvas::view::CadApp;", 1),
            ("ecad-engine", "// ecad_canvas::view::CadApp in a comment", 0),
            ("ecad-app", "use ecad_canvas::view::CadApp;", 0),
            ("ecad-desktop", "use ecad_canvas::view::CadApp;", 0),
            ("ecad-electrical", "use ecad_canvas::doc::Entity;", 1),
            ("ecad-simulation", "use ecad_canvas::doc::Entity;", 1),
            ("ecad-electrical", "let m = ecad_engine_like::x();", 0),
            ("ecad-electrical", "use ecad_model::Document; // not ecad_canvas", 0),
            ("ecad-engine", "use ecad_canvas::doc::Entity;", 0),
            ("ecad-bench", "use ecad_canvas::doc::Entity;", 0),
        ];
        for (krate, text, n) in rows {
            let class = class_of(krate).unwrap();
            assert_eq!(forbidden_path_places(krate, class, "x.rs", text).len(), *n, "{krate}: {text}");
        }
    }

    /// A Core crate other than ecad-store, and the app, may not depend on a crate that finds
    /// the user's folders; ecad-store, the Programs and tests may.
    #[test]
    fn core_crates_and_the_app_do_not_find_the_users_folders() {
        let rows: &[(&str, &str, Value, usize)] = &[
            ("ecad-model", "dirs", Value::Null, 1),
            ("ecad-electrical", "directories", Value::Null, 1),
            ("ecad-simulation", "directories", Value::Null, 1),
            ("ecad-file", "dirs", "dev".into(), 0),
            ("ecad-store", "dirs", Value::Null, 0),
            ("ecad-app", "dirs", Value::Null, 1),
            ("ecad-desktop", "dirs", Value::Null, 0),
            ("ecad-model", "serde", Value::Null, 0),
        ];
        for (krate, dep, kind, n) in rows {
            let meta = serde_json::json!({"workspace_root": "", "packages": [{"name": krate, "dependencies": [{"name": dep, "kind": kind}]}]});
            assert_eq!(os_violations(&meta).unwrap().len(), *n, "{krate} -> {dep}");
        }
    }

    /// A README starts with `# <crate name>`, has the standard sections in order and
    /// names the crate's layer; headings in code blocks do not count.
    #[test]
    fn a_readme_has_the_standard_sections_and_the_layer() {
        let sections =
            "## Purpose\nx\n## What it is not\n## How it works together\n## Contents\n## Must not depend on\n## Key types\n## How to test\n";
        let good = format!("# ecad-model\n\nLayer: Core\n\n{sections}");
        let long_title = format!("# ecad-model: the model\nLayer: Core\n{sections}");
        let no_layer = format!("# ecad-model\n{sections}");
        let (no_limits, no_path) = (good.replace("## What it is not\n", ""), good.replace("## How it works together\n", ""));
        let fenced = format!("# ecad-model\nLayer: Core\n## Purpose\n```sh\n{sections}```\n");
        let kit = format!("# ecad-widgets\nLayer: UI kit\n{sections}");
        let xtask = format!("# ecad-xtask\nLayer: Dev\n{sections}");
        let rows: &[(&str, Class, Option<&str>, bool, &str)] = &[
            ("ecad-model", Class::Core, Some(&good), true, "the template"),
            ("ecad-model", Class::Core, None, false, "no README"),
            ("ecad-model", Class::Engine, Some(&good), false, "the wrong layer"),
            ("ecad-store", Class::Core, Some(&good), false, "another crate's title"),
            ("ecad-model", Class::Core, Some(&long_title), false, "a longer title"),
            (
                "ecad-model",
                Class::Core,
                Some(
                    "# ecad-model\nLayer: Core\n## Contents\n## Purpose\n## What it is not\n## How it works together\n## Must not depend on\n## Key types\n## How to test\n",
                ),
                false,
                "sections out of order",
            ),
            (
                "ecad-model",
                Class::Core,
                Some(
                    "# ecad-model\nLayer: Core\n## Purpose\n## What it is not\n## How it works together\n## Contents\n## Must not depend on\n## How to test\n",
                ),
                false,
                "a section missing",
            ),
            ("ecad-model", Class::Core, Some(&no_limits), false, "not what it is not"),
            ("ecad-model", Class::Core, Some(&no_path), false, "not how it works together"),
            ("ecad-model", Class::Core, Some(&no_layer), false, "no Layer line"),
            (
                "ecad-model",
                Class::Core,
                Some(
                    "# ecad-model\nLayer: Core\n## Purpose\n### Detail\n## What it is not\n## Notes\n## How it works together\n## Contents\n## Must not depend on\n## Key types\n## How to test\n",
                ),
                true,
                "extra headings between",
            ),
            ("ecad-model", Class::Core, Some(&fenced), false, "sections only in a code block"),
            ("ecad-widgets", Class::UiKit, Some(&kit), true, "the UI kit"),
            ("ecad-xtask", Class::Exempt, Some(&xtask), true, "xtask is Dev"),
        ];
        for (krate, class, text, ok, what) in rows {
            let p = readme_problem(krate, *class, *text);
            assert_eq!(p.is_none(), *ok, "{what}: {p:?}");
        }
    }

    /// A README's Contents names its files and folders in backticks; other backticked words, paths elsewhere
    /// (`docs/…`) and the other sections are not read.
    #[test]
    fn readme_contents_paths_are_read() {
        let text =
            "# c\n## Purpose\n`purpose.rs`\n## Contents\n- `cables/`: cables; `lib.rs`, `Kind`, `docs/`\n- `a b.rs`\n## Key types\n`keys.rs`\n";
        assert_eq!(readme_contents_paths(text), vec!["cables/", "lib.rs"]);
        assert!(readme_contents_paths("# c\n## Purpose\n`x.rs`\n").is_empty());
    }

    /// The README allowlist only shrinks: an unlisted failure fails, a listed one
    /// does not, and a listed crate that passes or is gone must be removed.
    #[test]
    fn the_readme_allowlist_only_shrinks() {
        let fail = || Some("no README".to_string());
        let rows: Vec<(Vec<(&str, Option<String>)>, &[&str], usize, &str)> = vec![
            (vec![("a", None), ("b", None)], &[], 0, "all pass"),
            (vec![("a", fail()), ("b", None)], &[], 1, "an unlisted failure"),
            (vec![("a", fail()), ("b", None)], &["a"], 0, "a listed failure"),
            (vec![("a", None)], &["a"], 1, "a listed crate that passes"),
            (vec![("a", None)], &["gone"], 1, "a listed crate that is gone"),
            (vec![("a", fail()), ("b", fail())], &["a"], 1, "one listed, one not"),
        ];
        for (results, allow, n, what) in rows {
            assert_eq!(readme_ratchet(&results, allow).len(), n, "{what}");
        }
    }

    /// Every crate keeps to the layer order, the Canvas under all but Core and the UI kit.
    #[test]
    fn a_crate_uses_only_the_layers_before_its_own() {
        let rows: &[(&str, &str, Value, usize, &str)] = &[
            ("ecad-app", "ecad-canvas", Value::Null, 0, "the app on the Canvas"),
            ("ecad-canvas", "ecad-model", Value::Null, 1, "the Canvas on Core"),
            ("ecad-canvas", "ecad-engine", Value::Null, 1, "the Canvas on the Engine"),
            ("ecad-model", "ecad-canvas", Value::Null, 1, "Core on the Canvas"),
            ("ecad-model", "ecad-canvas", "dev".into(), 1, "Core's tests on the Canvas"),
            ("ecad-widgets", "ecad-canvas", Value::Null, 1, "the UI kit on the Canvas"),
            ("ecad-app", "ecad-desktop", Value::Null, 1, "the app on a program"),
            ("ecad-app", "ecad-desktop", "dev".into(), 1, "the app's tests on a program"),
            ("ecad-desktop", "ecad-app", Value::Null, 0, "a program on the app"),
            ("ecad-mcp", "ecad-desktop", Value::Null, 0, "a program on another program"),
            ("ecad-engine", "ecad-canvas", Value::Null, 0, "the Engine on the Canvas"),
            ("ecad-engine", "ecad-app", Value::Null, 1, "the Engine on the app"),
            ("ecad-engine", "ecad-mcp", Value::Null, 1, "the Engine on a program"),
            ("ecad-electrical", "ecad-engine", Value::Null, 1, "Core on the Engine"),
            ("ecad-simulation", "ecad-engine", Value::Null, 1, "Core on the Engine"),
            ("ecad-model", "ecad-app", Value::Null, 1, "Core on the app"),
            ("ecad-model", "ecad-mcp", Value::Null, 1, "Core on a program"),
        ];
        for (krate, dep, kind, n, what) in rows {
            let meta = serde_json::json!({"packages": [{"name": krate, "manifest_path": if matches!(*krate, "ecad-xtask" | "ecad-bench") { "/tools/x/Cargo.toml" } else { "" }, "dependencies": [{"name": dep, "kind": kind}]}], "workspace_root": ""});
            assert_eq!(layer_violations(&meta).unwrap().len(), *n, "{what}: {krate} -> {dep}");
        }
    }

    /// The way to TwinCAT stands alone, that to OPC UA servers uses the link whose driver it is, and only the desktop program uses them, tests included.
    #[test]
    fn the_system_crate_stands_alone_and_only_the_desktop_program_uses_it() {
        let rows: &[(&str, &str, Value, usize)] = &[
            ("twincat-ads", "thiserror", Value::Null, 0),
            ("twincat-ads", "ecad-plc-link", Value::Null, 1),
            ("twincat-ads", "ecad-model", "dev".into(), 1),
            ("ecad-desktop", "twincat-ads", Value::Null, 0),
            ("ecad-mcp", "twincat-ads", Value::Null, 1),
            ("ecad-app", "twincat-ads", "dev".into(), 1),
            ("ecad-plc-link", "twincat-ads", Value::Null, 1),
            ("ecad-bench", "twincat-ads", Value::Null, 1),
            ("ecad-opcua", "ecad-plc-link", Value::Null, 0),
            ("ecad-opcua", "ecad-model", Value::Null, 1),
            ("ecad-opcua", "twincat-ads", Value::Null, 1),
            ("ecad-desktop", "ecad-opcua", Value::Null, 0),
            ("ecad-app", "ecad-opcua", "dev".into(), 1),
            ("ecad-mcp", "ecad-opcua", Value::Null, 1),
        ];
        for (krate, dep, kind, n) in rows {
            let manifest = if *krate == "ecad-bench" { "/tools/x/Cargo.toml" } else { "" };
            let meta = serde_json::json!({"packages": [{"name": krate, "manifest_path": manifest, "dependencies": [{"name": dep, "kind": kind}]}], "workspace_root": ""});
            assert_eq!(layer_violations(&meta).unwrap().len(), *n, "{krate} -> {dep}");
        }
    }

    /// The window comes only through the Canvas's `view` feature: the Canvas takes a UI toolkit as an optional
    /// dependency of that feature, and only the app and the desktop program turn it on (and tests).
    #[test]
    fn the_window_comes_only_through_the_canvas_view() {
        let on = |krate: &str, kind: Value| serde_json::json!({"name": krate, "dependencies": [{"name": "ecad-canvas", "kind": kind, "features": ["view"]}]});
        let canvas = |optional: bool, features: Value| serde_json::json!({"name": "ecad-canvas", "dependencies": [{"name": "egui", "kind": null, "optional": optional}], "features": features});
        let by_view = serde_json::json!({"view": ["dep:egui"]});
        let rows: Vec<(Value, usize, &str)> = vec![
            (on("ecad-app", Value::Null), 0, "the app"),
            (on("ecad-desktop", Value::Null), 0, "the desktop program"),
            (on("ecad-mcp", Value::Null), 1, "the MCP server"),
            (on("ecad-mcp", "dev".into()), 0, "the MCP server's tests"),
            (on("ecad-engine", Value::Null), 1, "the engine"),
            (on("ecad-engine", "dev".into()), 0, "the engine's tests"),
            (canvas(true, by_view.clone()), 0, "optional, by view"),
            (canvas(false, by_view), 1, "always there"),
            (canvas(true, serde_json::json!({"view": ["dep:egui"], "more": ["dep:egui"]})), 1, "by another feature too"),
            (canvas(true, serde_json::json!({"default": ["view"], "view": ["dep:egui"]})), 1, "on by default"),
        ];
        for (package, n, what) in rows {
            let meta = serde_json::json!({"packages": [package], "workspace_root": ""});
            assert_eq!(layer_violations(&meta).unwrap().len(), n, "{what}");
        }
    }

    /// The Macro crate uses no workspace crate and only the macro toolkit, and only crates that call
    /// `tr!` depend on it (the real ecad-app does; a crate with no sources does not).
    #[test]
    fn the_macro_crate_stands_alone_and_only_its_callers_use_it() {
        let app = format!("{}/crates/ecad-app/Cargo.toml", ecad_root().unwrap().display());
        let rows: &[(&str, &str, &str, Value, usize, &str)] = &[
            ("ecad-text-macros", "", "serde_json", Value::Null, 0, "the macro on the catalog reader"),
            ("ecad-text-macros", "", "syn", Value::Null, 0, "the macro on the macro toolkit"),
            ("ecad-text-macros", "", "ecad-model", Value::Null, 1, "the macro on a workspace crate"),
            ("ecad-text-macros", "", "thiserror", Value::Null, 1, "the macro on anything else"),
            ("ecad-app", &app, "ecad-text-macros", Value::Null, 0, "the app, which calls tr!"),
            ("ecad-model", "", "ecad-text-macros", Value::Null, 1, "a crate that calls no tr!"),
            ("ecad-model", "", "ecad-text-macros", "dev".into(), 0, "a crate's tests"),
        ];
        for (krate, manifest, dep, kind, n, what) in rows {
            let meta = serde_json::json!({"packages": [{"name": krate, "manifest_path": manifest, "dependencies": [{"name": dep, "kind": kind}]}], "workspace_root": ""});
            assert_eq!(layer_violations(&meta).unwrap().len(), *n, "{what}: {krate} -> {dep}");
        }
    }

    /// A UI file that styles locally fails `layers`, whichever file it is.
    #[test]
    fn a_ui_file_that_styles_locally_fails_layers() {
        let tmp = tempfile::Builder::new().prefix("ecad-xtask-style-").tempdir().unwrap();
        let root = tmp.path().to_path_buf();
        let src = root.join("crates").join("ecad-app").join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(
            src.join("new_panel.rs"),
            "fn f() -> egui::Color32 { egui::Color32::from_rgb(1, 2, 3) }
",
        )
        .unwrap();
        std::fs::write(
            {
                let d = src.join("pages");
                std::fs::create_dir_all(&d).unwrap();
                d.join("preview.rs")
            },
            "fn f() -> egui::Color32 { egui::Color32::from_gray(7) }
",
        )
        .unwrap();
        let meta = serde_json::json!({
            "workspace_root": root.to_string_lossy(),
            "packages": [{"name": "ecad-app", "manifest_path": root.join("crates").join("ecad-app").join("Cargo.toml").to_string_lossy(), "dependencies": []}],
        });
        let v = source_violations(&meta).unwrap();
        assert!(v.iter().any(|m| m.starts_with("crates/ecad-app/src/new_panel.rs:1:") && m.contains("no local styling")), "{v:?}");
        assert!(
            v.iter().any(|m| m.starts_with("crates/ecad-app/src/pages/preview.rs:1:") && m.contains("no local styling")),
            "no file is exempt: {v:?}"
        );
    }

    /// A plain number in a sizing call is found; tokens, named consts, zero, comments and tests are not.
    #[test]
    fn literal_sizes_are_found_and_tokens_are_not() {
        let rows: &[(&str, usize)] = &[
            ("ui.add_space(4.0);", 1),
            ("let s = Stroke::new(1.0, c);", 1),
            ("let r = Rect::from_min_size(p, vec2(12.0, h));", 1),
            ("let r = egui::vec2(w, -3.5);", 1),
            ("let v = egui::Vec2::splat(8.0);", 1),
            ("let v = Vec2::new(2.0_f32, 0.0);", 1),
            ("ui.add_space(space::M);", 0),
            ("let s = Stroke::new(line::HAIRLINE_PX, c);", 0),
            ("let v = vec2(0.0, 0.0);", 0),
            ("let v = vec2(2.0 * space::S, w - 1.0);", 0),
            ("let v = my_vec2(4.0);", 0),
            ("// ui.add_space(4.0);", 0),
            ("const SLOT: egui::Vec2 = egui::vec2(400.0, 80.0);", 0),
            (
                "pub(crate) const TICK: [egui::Vec2; 2] = [
    egui::vec2(1.0, 0.0),
    egui::vec2(-1.0, 2.0),
];
ui.add_space(6.0);",
                1,
            ),
            (
                "fn f() {}
#[cfg(test)]
mod tests {
    fn t() { ui.add_space(4.0); }
}",
                0,
            ),
        ];
        for (text, n) in rows {
            assert_eq!(literal_size_places("x.rs", text).len(), *n, "{text}");
        }
        assert_eq!(
            literal_size_places(
                "x.rs",
                "const A: f32 = 1.0;
ui.add_space(4.0);"
            )[0],
            "x.rs:2: ui.add_space(4.0);"
        );
    }

    /// The gate names a step above the lowest figure of its row and by how much, lets a figure stand that has its reason,
    /// and holds nothing against another machine's list.
    #[test]
    fn the_bench_gate_holds_a_build_against_the_list_of_its_machine() {
        let doc = |reason: &str| {
            let table =
                format!("| Step | 1.0 | 1.1 | Reason |\n| --- | ---: | ---: | --- |\n| nets | 6.00 | 9.00 | {reason} |\n| bom.line | – | 0.20 | |\n");
            format!(
                "# Speed\n\n## Machine: desk\n\nSystem: windows\n\n### medium\n\n{table}\n### large\n\n{table}\n## Machine: shelf\n\nSystem: linux\n"
            )
        };
        let results = |os: &str, nets: f64| {
            let row = |tier: &str, nets: f64| serde_json::json!({"tier": tier, "variant": "churned", "nets_ms": nets, "pages": 99, "bom": {"line_ms": 0.45, "new_ms": 1.0}});
            serde_json::json!({"profile": "release", "machine": {"os": os}, "rows": [row("medium", 6.5), row("large", nets)]})
        };
        let list = |reason: &str| bench_gate::List::of(&doc(reason), "desk").unwrap();
        // 6.5 is within the mark, and so is a quarter of a millisecond, whatever the ratio.
        let said = list("").judge(&results("windows", 6.5)).unwrap();
        assert!(said.contains("bom.new"), "a step without a figure is named: {said}");
        let above = list("").judge(&results("windows", 9.5)).unwrap_err();
        assert!(above.contains("large nets: 9.50 ms, 3.50 above the 6.00 of 1.0") && !above.contains("medium nets"), "{above}");
        assert!(list("1.1: it does more").judge(&results("windows", 9.5)).is_ok());
        assert!(list("1.1: it does more").judge(&results("windows", 12.0)).is_err());
        assert!(bench_gate::List::of(&doc("it does more"), "desk").is_err(), "a reason says whose figure stands");
        let other = list("").judge(&results("linux", 6.5)).unwrap_err();
        assert!(other.contains("desk") && other.contains("windows") && other.contains("linux"), "{other}");
        assert!(bench_gate::List::of(&doc(""), "bench").unwrap_err().contains("desk, shelf"));
        // A recorded run is a column more, and is read back as it was written.
        let mut l = list("");
        l.record(&results("windows", 5.0), "1.2").unwrap();
        let written = l.written(&doc(""));
        assert_eq!(bench_gate::List::of(&written, "desk").unwrap(), l);
        assert!(written.contains("| nets | 6.00 | 9.00 | 5.00 | |") && written.ends_with("System: linux\n"), "{written}");
        assert!(l.judge(&results("windows", 6.5)).is_err(), "the lowest figure is the target");
    }

    /// The recorded list itself is laid out as the gate reads it.
    #[test]
    fn the_recorded_figures_are_read() {
        let text = std::fs::read_to_string(ecad_root().unwrap().join("docs/reference/benchmarks.md")).unwrap();
        let list = bench_gate::List::of(&text, "windows-pc").unwrap();
        assert_eq!(list.written(&text), text);
    }

    /// Any UI file that uses `egui::TextEdit`, a `ComboBox` or egui's own tick box fails `layers`: no file is exempt.
    #[test]
    fn a_new_ui_file_with_a_raw_text_edit_fails_layers() {
        let tmp = tempfile::Builder::new().prefix("ecad-xtask-raw-").tempdir().unwrap();
        let root = tmp.path().to_path_buf();
        let src = root.join("crates").join("ecad-app").join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("new_panel.rs"), "fn f(ui: &mut egui::Ui, s: &mut String) { ui.add(egui::TextEdit::singleline(s)); }\n").unwrap();
        std::fs::write(
            {
                let d = src.join("library");
                std::fs::create_dir_all(&d).unwrap();
                d.join("search.rs")
            },
            "fn f(ui: &mut egui::Ui, s: &mut String) { ui.add(egui::TextEdit::singleline(s)); }\n",
        )
        .unwrap();
        let meta = serde_json::json!({
            "workspace_root": root.to_string_lossy(),
            "packages": [{"name": "ecad-app", "manifest_path": root.join("crates").join("ecad-app").join("Cargo.toml").to_string_lossy(), "dependencies": []}],
        });
        let v = source_violations(&meta).unwrap();
        assert!(v.iter().any(|m| m.starts_with("crates/ecad-app/src/new_panel.rs:1:") && m.contains("no raw egui value controls")), "{v:?}");
        assert!(v.iter().any(|m| m.contains("library/search.rs:1:") && m.contains("raw egui value controls")), "no file is exempt: {v:?}");
        assert_eq!(
            raw_control_places("x.rs", "// egui::ComboBox::from_id_salt(1)\nlet c = ecad_widgets::control::Select::new(&mut i, &o, \"n\");").len(),
            0
        );
        let ticks = "fn f(ui: &mut egui::Ui) {\nui.checkbox(&mut a, \"A\");\nui.add(egui::Checkbox::new(&mut a, \"A\"));\necad_widgets::prim::Checkbox::new(&mut a, \"A\").show(ui);\n}";
        assert_eq!(raw_control_places("x.rs", ticks).len(), 2, "egui's own tick boxes, not ours");
    }

    /// Core and Engine crates may not depend on ECAD's UI kit or the egui family.
    #[test]
    fn core_and_engine_crates_may_not_use_the_ui_kit() {
        let rows: &[(&str, &str, usize)] = &[
            ("ecad-model", "ecad-widgets", 1),
            ("ecad-engine", "ecad-widgets", 1),
            ("ecad-engine", "epaint", 1),
            ("ecad-mcp", "egui_extras", 0),
            ("ecad-model", "ecad-widgets", 1),
            // The Core order: forward edges only.
            ("ecad-file", "ecad-store", 0),
            ("ecad-electrical", "ecad-file", 0),
            ("ecad-file", "ecad-electrical", 1),
            ("ecad-simulation", "ecad-electrical", 0),
            ("ecad-electrical", "ecad-simulation", 1),
            ("ecad-model", "ecad-store", 1),
            ("ecad-engine", "ecad-widgets", 1),
            ("ecad-app", "ecad-widgets", 0),
            ("ecad-desktop", "ecad-widgets", 0),
        ];
        for (krate, dep, n) in rows {
            let meta = serde_json::json!({"packages": [{"name": krate, "manifest_path": if *krate == "ecad-xtask" { "/tools/xtask/Cargo.toml" } else { "" }, "dependencies": [{"name": dep, "kind": null}]}], "workspace_root": ""});
            assert_eq!(layer_violations(&meta).unwrap().len(), *n, "{krate} -> {dep}");
        }
    }
}
