//! ecad-bench
//!
//! The project load benchmark, run on demand with `cargo xtask bench` (release
//! build). It generates synthetic projects ([`mod@generate`]), writes them as `.ecadproj` files, times
//! opening, deriving, the first page and saving one change ([`measure`]), prints a table and
//! writes the results as JSON to `target/bench/` ([`report`]).
//!
//! It is **not** run by `cargo xtask ci`, `cargo test --workspace` or GitHub CI: only this
//! crate's small unit tests of the generator's shape are. It sets no budgets and has no pass or
//! fail beyond the projects opening cleanly.
//!
//! This crate intentionally contains no file format, op or document code of its own: projects
//! are made of existing ops and opened, derived, projected and saved by the product crates. The
//! generator does not use the canvas; only the first-page timing does (through `ecad-engine`).
//! Peak memory is not measured (it cannot be read cheaply on Windows without new dependencies).
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

pub(crate) mod bom;
pub mod cables;
pub mod calls;
pub mod compare;
pub mod connectors;
pub mod container;
pub mod follow;
pub mod generate;
pub(crate) mod history;
pub mod measure;
pub mod one_key;
pub mod pages;
pub mod panel;
pub mod per_edit;
pub(crate) mod plc;
pub mod power;
pub mod ratings;
pub(crate) mod release;
pub mod report;
pub(crate) mod reports;
pub mod rich;
pub mod save_as;
pub mod saves;
pub mod simulation;
pub(crate) mod strips;
pub mod styles;
pub mod supplied;
pub mod symbols;
pub mod template;
pub mod text;
pub mod title_blocks;
pub mod tried;
pub(crate) mod underlay;
pub mod views;
pub mod window;
pub mod wires_nets;

use std::path::{Path, PathBuf};

pub use generate::{Generated, PRINT_TIER, TIERS, Tier, Variant, generate, tier};

/// What `cargo xtask bench` accepts.
pub const USAGE: &str = "usage: cargo xtask bench [--tier small|medium|large|print|all|<list>] [--keep <folder>] \
                         [--projects <folder>] [--compare <earlier.json>] [--runs N]\n  --tier     tiers to \
                         measure, comma-separated (default small,medium,print; print is the 25-page project Print \
                         Book and release are timed on)\n  --keep     write the generated projects to <folder> and \
                         keep them\n  --projects measure the projects an earlier --keep wrote to <folder> instead \
                         of generating them, so two builds measure the same files\n  --compare  print the change \
                         per row against an earlier results file, and whether both measured the same project\n  \
                         --runs     runs per measurement, the median is reported (default 5)";

/// Parsed options.
#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    pub tiers: Vec<Tier>,
    pub keep: Option<PathBuf>,
    /// Measure the projects in this folder (as `--keep` writes them) instead of generating them.
    pub projects: Option<PathBuf>,
    pub compare: Option<PathBuf>,
    pub runs: usize,
    /// Measure Print Book and release on the 25-page project ([`PRINT_TIER`]).
    pub print: bool,
}

/// Parse the command-line options.
///
/// # Errors
/// An unknown option or tier, a missing or bad value.
pub fn parse(args: &[String]) -> Result<Options, String> {
    let mut o = Options { tiers: Vec::new(), keep: None, projects: None, compare: None, runs: measure::RUNS, print: false };
    let mut tiers = "small,medium,print".to_string();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = || it.next().cloned().ok_or_else(|| format!("{a} needs a value\n{USAGE}"));
        match a.as_str() {
            "--tier" | "--tiers" => tiers = value()?,
            "--keep" => o.keep = Some(PathBuf::from(value()?)),
            "--projects" => o.projects = Some(PathBuf::from(value()?)),
            "--compare" => o.compare = Some(PathBuf::from(value()?)),
            "--runs" => {
                let v = value()?;
                o.runs = v
                    .trim()
                    .parse::<usize>()
                    .ok()
                    .filter(|n| (1..=measure::MAX_RUNS).contains(n))
                    .ok_or_else(|| format!("--runs must be a whole number from 1 to {}\n{USAGE}", measure::MAX_RUNS))?;
            }
            "-h" | "--help" => return Err(USAGE.into()),
            other => return Err(format!("unknown option {other}\n{USAGE}")),
        }
    }
    for name in tiers.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        if name == "all" {
            o.tiers = TIERS.to_vec();
            o.print = true;
            break;
        }
        if name == PRINT_TIER.name {
            o.print = true;
            continue;
        }
        let t = tier(name).ok_or_else(|| format!("unknown tier {name}\n{USAGE}"))?;
        if !o.tiers.contains(&t) {
            o.tiers.push(t);
        }
    }
    if o.keep.is_some() && o.projects.is_some() {
        return Err(format!("--keep writes generated projects and --projects measures given ones: use one\n{USAGE}"));
    }
    if o.tiers.is_empty() && !o.print {
        return Err(format!("no tier given\n{USAGE}"));
    }
    Ok(o)
}

/// The checkout a run is of: the one around `given` (the folder cargo runs this program from), else the one around
/// `current`. Never the folder it was compiled in, which is another checkout when two share a build folder.
///
/// # Errors
/// Neither is in an ECAD checkout.
pub fn ecad_root(given: Option<&Path>, current: &Path) -> Result<PathBuf, String> {
    let around = |folder: &Path| {
        let is_ours = |p: &&Path| p.join("Cargo.toml").is_file() && p.join("tools").join("ecad-bench").join("Cargo.toml").is_file();
        folder.ancestors().find(is_ours).map(Path::to_path_buf)
    };
    given
        .and_then(around)
        .or_else(|| around(current))
        .ok_or_else(|| format!("no ECAD checkout found in {} or a folder above it; run ecad-bench inside the checkout to measure", current.display()))
}

/// The file one tier and variant is written to, in `folder`.
pub fn project_file(folder: &Path, tier: Tier, variant: Variant) -> PathBuf {
    folder.join(format!("{}-{}.{}", tier.name, variant.name(), ecad_file::binding::ENDING))
}

/// Copy the project an earlier `--keep` wrote to `from` to `to`, to measure the copy.
fn copy_given(from: &Path, tier: Tier, variant: Variant, to: &Path) -> Result<(), String> {
    let source = project_file(from, tier, variant);
    if !source.is_file() {
        return Err(format!("{}: no such project; write it first with --keep", source.display()));
    }
    eprintln!("{} {}: copying {} to measure it…", tier.name, variant.name(), source.display());
    std::fs::copy(&source, to).map(|_| ()).map_err(|e| format!("copying {} to {}: {e}", source.display(), to.display()))
}

/// A copy of `file` in `scratch` to measure, replacing an earlier one.
fn measured_copy(file: &Path, scratch: &Path) -> Result<PathBuf, String> {
    let name = file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    measure::copied(file, scratch, &format!("measured-{name}"))
}

/// Measure one tier, lean and churned. With `given`, the projects an earlier `--keep` wrote there are copied
/// into `folder` and the copies measured, so two builds measure the same files; otherwise both are generated,
/// checked to end in the same document, and written to `folder`. Each row records its project's
/// [`report::Workload`], taken before anything opens the file.
///
/// # Errors
/// A given project is missing; generation fails, the two histories end differently (before anything is
/// measured), a target file is open in another session, or a measurement fails.
pub fn run_tier(tier: Tier, folder: &Path, given: Option<&Path>, scratch: &Path, runs: usize) -> Result<Vec<report::Row>, String> {
    let mut paths = Vec::new();
    if let Some(from) = given {
        for variant in [Variant::Lean, Variant::Churned] {
            let path = project_file(folder, tier, variant);
            copy_given(from, tier, variant, &path)?;
            paths.push((variant, path));
        }
    } else {
        eprintln!("{}: generating the lean and churned projects…", tier.name);
        let lean = generate(tier, Variant::Lean)?;
        let churned = generate(tier, Variant::Churned)?;
        if lean.ledger.document() != churned.ledger.document() {
            return Err(format!("tier {}: the lean and churned histories end in different documents", tier.name));
        }
        for g in [&lean, &churned] {
            // Written straight in the format the app opens; an earlier file there is replaced.
            let path = project_file(folder, tier, g.variant);
            measure::claim(&path)?;
            eprintln!("{} {}: writing {}…", tier.name, g.variant.name(), path.display());
            container::write(g, &path)?;
            paths.push((g.variant, path));
        }
    }
    let mut rows = Vec::new();
    for (variant, kept) in paths {
        let workload = report::Workload::of(&kept)?;
        // Some measurements open the file writable, which changes its bytes: they measure a copy, so a kept
        // project stays as it was written and two builds given it measure the same file.
        let path = measured_copy(&kept, scratch)?;
        eprintln!("{} {}: measuring {} ({runs} runs of each)…", tier.name, variant.name(), path.display());
        let measured = measure::measure(&path, runs, scratch);
        // The opens leave an empty lock file beside the measured copy: remove it once released.
        measure::release_lock_file(&path);
        let (measured, _) = measured?;
        eprintln!("{} {}: measuring version 2…", tier.name, variant.name());
        let v2_path = path.clone();
        let v2m = container::measure(&v2_path, runs, scratch);
        measure::release_lock_file(&v2_path);
        let compression = container::compression(&v2_path)?;
        eprintln!("{} {}: measuring history and branches…", tier.name, variant.name());
        let hist = history::measure(&v2_path, runs, scratch);
        measure::release_lock_file(&v2_path);
        eprintln!("{} {}: measuring locations, reports and printing…", tier.name, variant.name());
        let outs = reports::measure(&v2_path, runs, scratch);
        measure::release_lock_file(&v2_path);
        eprintln!("{} {}: measuring terminal strips and cable cores…", tier.name, variant.name());
        let strips = strips::measure(&v2_path, runs, scratch);
        measure::release_lock_file(&v2_path);
        eprintln!("{} {}: measuring text placement and styles…", tier.name, variant.name());
        let text = text::measure(&v2_path, runs, scratch);
        eprintln!("{} {}: measuring the pre-release check and the release…", tier.name, variant.name());
        let rel = release::measure(&v2_path, runs, scratch);
        measure::release_lock_file(&v2_path);
        eprintln!("{} {}: measuring wire joins, cable continuation and wire labels…", tier.name, variant.name());
        let wires = wires_nets::measure(&v2_path, runs, scratch);
        measure::release_lock_file(&v2_path);
        eprintln!("{} {}: measuring PLC nodes and slots…", tier.name, variant.name());
        let plc = plc::measure(&v2_path, runs, scratch);
        measure::release_lock_file(&v2_path);
        eprintln!("{} {}: measuring whole calls, and a wire by hand…", tier.name, variant.name());
        let calls = calls::measure(&v2_path, scratch);
        let by_hand = window::measure(&v2_path, scratch);
        rows.push(report::Row {
            tier: tier.name.into(),
            variant: variant.name().into(),
            workload: Some(workload),
            measured,
            v2: Some(v2m?),
            compression: Some(compression),
            history: Some(hist?),
            reports: Some(outs?),
            strips: Some(strips?),
            release: Some(rel?),
            text: Some(text?),
            wires: Some(wires?),
            plc: Some(plc?),
            calls: Some(calls?),
            by_hand: Some(by_hand?),
        });
    }
    Ok(rows)
}

/// Measure one group of rows (`measure`, `container`, `history`, `reports`, `strips`, `text`, `wires`, `plc`, `panel`,
/// `underlay`, `release`, `calls`, `follow`, `window` or `simulation`) on the written project at `path`, or look there for
/// lines joined to the wrong contact block (`one-key`), and return them as text.
///
/// # Errors
/// An unknown group, or the measurement failed.
pub fn measure_part(part: &str, path: &Path) -> Result<String, String> {
    // It measures nothing and leaves the file, and what is beside it, alone.
    if part == "one-key" {
        return one_key::of_file(path);
    }
    let scratch = measure::scratch_dir("part")?;
    let runs = measure::RUNS;
    let r = match part {
        "measure" => measure::measure(path, runs, &scratch).map(|(m, _)| format!("{m:#?}")),
        "container" => container::measure(path, runs, &scratch).map(|m| format!("{m:#?}")),
        "compare" => compare::measure(path, runs, &scratch).map(|m| format!("{m:#?}")),
        "history" => history::measure(path, runs, &scratch).map(|m| format!("{m:#?}")),
        "reports" => reports::measure(path, runs, &scratch).map(|m| format!("{m:#?}")),
        "strips" => strips::measure(path, runs, &scratch).map(|m| format!("{m:#?}")),
        "text" => text::measure(path, runs, &scratch).map(|m| format!("{m:#?}")),
        "wires" => wires_nets::measure(path, runs, &scratch).map(|m| format!("{m:#?}")),
        "plc" => plc::measure(path, runs, &scratch).map(|m| format!("{m:#?}")),
        "panel" => panel::measure(path, runs, &scratch).map(|m| format!("{m:#?}")),
        "underlay" => underlay::measure(path, runs, &scratch).map(|m| format!("{m:#?}")),
        "release" => release::measure(path, runs, &scratch).map(|m| format!("{m:#?}")),
        "print" => release::whole_book(path, &scratch),
        "sizes" => {
            let started = std::time::Instant::now();
            let sizes = ecad_inspector::sizes::of_file(path, false, &|| false).map_err(|e| e.to_string());
            let took = started.elapsed().as_millis();
            sizes?;
            let sizes = ecad_inspector::sizes::of_file(path, true, &|| false).map_err(|e| e.to_string())?.unwrap_or_default();
            Ok(format!("{}\nThe first table took {took} ms.", ecad_inspector::sizes::text(&sizes)))
        }
        "calls" => calls::measure(path, &scratch).map(|m| format!("{m:#?}")),
        "follow" => follow::measure(path, &scratch).map(|m| format!("{m:#?}")),
        "window" => window::measure(path, &scratch).map(|m| format!("{m:#?}")),
        "template" => template::measure(path, &scratch).map(|m| format!("{m:#?}")),
        "simulation" => simulation::measure(path, runs, &scratch).map(|m| m.to_string()),
        other => Err(format!("unknown part {other}")),
    };
    measure::release_lock_file(path);
    let _ = std::fs::remove_dir_all(&scratch);
    r
}

/// Generate the 25-page project (lean) and write it, or with `given` copy the one an earlier `--keep` wrote
/// there, and time Print Book and release on it.
///
/// # Errors
/// A given project is missing; generation, writing or a measurement failed.
pub fn measure_print(folder: &Path, given: Option<&Path>, scratch: &Path, runs: usize) -> Result<release::MeasuredPrint, String> {
    let v2_path = project_file(folder, PRINT_TIER, Variant::Lean);
    if let Some(from) = given {
        copy_given(from, PRINT_TIER, Variant::Lean, &v2_path)?;
    } else {
        eprintln!("{}: generating the 25-page project…", PRINT_TIER.name);
        let g = generate(PRINT_TIER, Variant::Lean)?;
        measure::claim(&v2_path)?;
        container::write(&g, &v2_path)?;
    }
    eprintln!("{}: measuring Print Book and release ({runs} runs)…", PRINT_TIER.name);
    let measured = measured_copy(&v2_path, scratch)?;
    let m = release::measure_print(&measured, runs, scratch);
    measure::release_lock_file(&v2_path);
    m
}

/// The whole benchmark: what `cargo xtask bench` runs.
///
/// # Errors
/// Bad options, an unreadable `--compare` file, or any step failed.
pub fn main_with(args: &[String]) -> Result<(), String> {
    let o = parse(args)?;
    // Read the earlier results first, so a bad path fails before a long run.
    let earlier = match &o.compare {
        Some(c) => {
            let text = std::fs::read_to_string(c).map_err(|e| format!("{}: {e}", c.display()))?;
            let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("{}: not a results file: {e}", c.display()))?;
            if v.get("rows").and_then(serde_json::Value::as_array).is_none() {
                return Err(format!("{}: not a results file (no `rows`)", c.display()));
            }
            Some(v)
        }
        None => None,
    };
    let given = std::env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from);
    let current = std::env::current_dir().map_err(|e| format!("the current folder cannot be read: {e}"))?;
    let root = ecad_root(given.as_deref(), &current)?;
    let scratch = measure::scratch_dir("work")?;
    // Given projects are copied into the scratch folder and the copies measured: the files given are never opened.
    let folder = match &o.keep {
        Some(k) => {
            std::fs::create_dir_all(k).map_err(|e| format!("{}: {e}", k.display()))?;
            k.clone()
        }
        None => scratch.clone(),
    };
    let result = (|| {
        let mut rows = Vec::new();
        for t in &o.tiers {
            rows.extend(run_tier(*t, &folder, o.projects.as_deref(), &scratch, o.runs)?);
        }
        let print = if o.print { Some(measure_print(&folder, o.projects.as_deref(), &scratch, o.runs)?) } else { None };
        Ok::<_, String>((rows, print))
    })();
    let _ = std::fs::remove_dir_all(&scratch);
    let (rows, print) = result?;
    println!("{}", report::table(&rows, o.runs, print.as_ref()));
    let commit = report::commit(&root);
    let (stem, when) = report::stem_and_time(&commit);
    let out_dir = root.join("target").join("bench");
    std::fs::create_dir_all(&out_dir).map_err(|e| format!("{}: {e}", out_dir.display()))?;
    // Never overwrite an earlier run, which may be the one being compared with.
    let out = report::unused_path(&out_dir, &stem);
    let value = report::json(&rows, o.runs, &commit, &when, print.as_ref());
    let text = serde_json::to_string_pretty(&value).map_err(|e| e.to_string())?;
    std::fs::write(&out, text).map_err(|e| format!("{}: {e}", out.display()))?;
    println!("Results written to {}", out.display());
    if let Some(k) = &o.keep {
        println!("Projects kept in {} (open them in the desktop app with Open project…).", k.display());
    }
    if let Some(earlier) = &earlier {
        println!("{}", report::compare(&rows, earlier)?);
    }
    Ok(())
}
