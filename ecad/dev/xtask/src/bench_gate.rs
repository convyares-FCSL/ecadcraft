//! The bench ratio gate: `cargo xtask bench-gate` measures the medium tier and fails when a step is
//! slower than this machine's recorded baseline by more than [`RATIO`]. Both sides measure the same
//! project files: `cargo xtask bench-gate record` keeps the projects it generated beside the baseline,
//! and the gate measures those files (`ecad-bench --projects`), never a newly generated project, so a
//! change to the generator cannot pass for a change in speed. A step over the ratio is measured once
//! more and fails only if it is over in both runs. The baseline lives under
//! `ecad/target/bench/` (timings belong to one machine) and is never committed. It needs a quiet machine:
//! another build or test run at the same time slows the steps it measures as much as a slowdown would.

use super::*;

/// How much slower than its baseline a step may be before the gate fails. Medians of the bench's runs
/// on one machine still move by up to about a third between runs (other programs, the disk cache,
/// the CPU clock), so a step must be half as slow again before the gate calls it a slowdown. A single
/// run still puts a few 2 to 6 ms steps over it now and then (1.6× on unchanged code), so a step over
/// it is measured again and fails only if both runs are over ([`confirmed`]).
pub(crate) const RATIO: f64 = 1.5;

/// A step must also be this many milliseconds slower: a step that takes a fraction of a millisecond
/// doubles from timer noise alone.
pub(crate) const FLOOR_MS: f64 = 1.0;

/// The tier the gate measures: large enough for a slowdown to show, quick enough to run while building.
const TIER: &str = "medium";

/// `cargo xtask bench-gate [record]`.
pub(crate) fn bench_gate(args: &[String]) -> Result<(), String> {
    let out_dir = ecad_root().join("target").join("bench");
    let baseline = out_dir.join(format!("baseline-{TIER}.json"));
    let projects = out_dir.join(format!("baseline-{TIER}"));
    match args {
        [r] if r == "record" => {
            let _ = std::fs::remove_dir_all(&projects);
            let results = bench_results(&out_dir, &["--tier", TIER, "--keep", &projects.to_string_lossy()])?;
            std::fs::copy(&results, &baseline).map_err(|e| format!("{}: {e}", baseline.display()))?;
            println!("bench-gate: baseline recorded in {} with its projects in {}", baseline.display(), projects.display());
            Ok(())
        }
        [] => {
            let was = read_json(&baseline)
                .map_err(|e| format!("{e}\nbench-gate: no baseline on this machine; record one first: cargo xtask bench-gate record"))?;
            let args = ["--tier", TIER, "--projects", &projects.to_string_lossy()];
            let first = slower_steps(&was, &read_json(&bench_results(&out_dir, &args)?)?)?;
            if first.is_empty() {
                println!("bench-gate: no step is more than {RATIO}× its baseline");
                return Ok(());
            }
            println!(
                "bench-gate: {} steps over {RATIO}×; measuring again to confirm:
  {}",
                first.len(),
                first.join(
                    "
  "
                )
            );
            let second = slower_steps(&was, &read_json(&bench_results(&out_dir, &args)?)?)?;
            let slower = confirmed(&first, &second);
            if slower.is_empty() {
                println!("bench-gate: none was over {RATIO}× again: no step is slower");
                return Ok(());
            }
            Err(format!(
                "bench-gate: {} steps are more than {RATIO}× their baseline ({}):\n  {}",
                slower.len(),
                baseline.display(),
                slower.join("\n  ")
            ))
        }
        _ => Err(format!("bench-gate: unknown arguments {args:?}\n{USAGE}")),
    }
}

/// Runs the bench in release with `args` and returns the results file it wrote.
fn bench_results(out_dir: &Path, args: &[&str]) -> Result<PathBuf, String> {
    let before = newest_json(out_dir);
    run(Command::new(env!("CARGO")).args(["run", "--release", "--package", "ecad-bench", "--"]).args(args).current_dir(ecad_root()))?;
    match newest_json(out_dir) {
        Some(p) if Some(&p) != before.as_ref() => Ok(p),
        _ => Err(format!("bench-gate: the bench wrote no results file in {}", out_dir.display())),
    }
}

/// The most recently written results file in `dir`, the baseline itself left out.
fn newest_json(dir: &Path) -> Option<PathBuf> {
    std::fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|x| x == "json") && !e.file_name().to_string_lossy().starts_with("baseline-"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .max()
        .map(|(_, p)| p)
}

fn read_json(path: &Path) -> Result<Value, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: not a results file: {e}", path.display()))
}

/// The steps of `now` slower than in `was` by more than [`RATIO`] and [`FLOOR_MS`], as
/// `tier variant step: was → now ms`. Every step is a number named `…_ms` in a row, nested objects
/// included.
///
/// # Errors
/// A row of `now` is missing from `was`, or the two measured different project files: the gate
/// compares like with like or not at all.
pub(crate) fn slower_steps(was: &Value, now: &Value) -> Result<Vec<String>, String> {
    let rows = |v: &Value| v.get("rows").and_then(Value::as_array).cloned().ok_or("a results file without `rows`");
    let (old, new) = (rows(was)?, rows(now)?);
    let key = |r: &Value, k: &str| r.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let mut out = Vec::new();
    for r in &new {
        let name = format!("{} {}", key(r, "tier"), key(r, "variant"));
        let before = old
            .iter()
            .find(|o| key(o, "tier") == key(r, "tier") && key(o, "variant") == key(r, "variant"))
            .ok_or_else(|| format!("{name}: not in the baseline; record it again"))?;
        let sha = |v: &Value| v.pointer("/workload/sha256").and_then(Value::as_str).map(str::to_string);
        if sha(r).is_none() || sha(r) != sha(before) {
            return Err(format!("{name}: the baseline measured a different project file; record it again"));
        }
        let mut steps = Vec::new();
        ms_values("", before, &mut steps);
        let mut now_steps = Vec::new();
        ms_values("", r, &mut now_steps);
        for (step, w) in steps {
            let Some((_, n)) = now_steps.iter().find(|(s, _)| *s == step) else { continue };
            if *n > w * RATIO && *n - w > FLOOR_MS {
                out.push(format!("{name} {step}: {w:.1} → {n:.1} ms"));
            }
        }
    }
    Ok(out)
}

/// The steps over in both runs, with the second run's figures: a step is the text before its `:`.
pub(crate) fn confirmed(first: &[String], second: &[String]) -> Vec<String> {
    let step = |s: &String| s.split(':').next().unwrap_or_default().to_string();
    let once: BTreeSet<String> = first.iter().map(step).collect();
    second.iter().filter(|s| once.contains(&step(s))).cloned().collect()
}

/// Every number named `…_ms` under `v`, with its path (`nets_ms`, `bom.bomline_ms`).
fn ms_values(prefix: &str, v: &Value, out: &mut Vec<(String, f64)>) {
    let Some(map) = v.as_object() else { return };
    for (k, x) in map {
        let path = if prefix.is_empty() { k.clone() } else { format!("{prefix}.{k}") };
        match x {
            Value::Object(_) if k != "workload" => ms_values(&path, x, out),
            Value::Number(n) if k.ends_with("_ms") => out.extend(n.as_f64().map(|n| (path, n))),
            _ => {}
        }
    }
}
