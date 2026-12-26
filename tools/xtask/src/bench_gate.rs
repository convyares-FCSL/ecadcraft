//! The speed gate: `cargo xtask bench-gate <machine>` times the medium and the large project and holds each step against
//! the figures recorded for that machine in `docs/reference/benchmarks.md`.
//!
//! - The recorded figures are the targets: a step's target is the lowest figure on its row. A reason on the row
//!   (`0.2.7: …`) lets the figure of that version stand: only figures from it on count.
//! - A step is above its target when it is over by more than [`RATIO`] and [`FLOOR_MS`]; less is what two runs of one
//!   build differ by.
//! - A list belongs to one machine. Its name is given on purpose, the results must come from its system, and no other
//!   list is ever used instead.
//! - `--results` holds a results file the bench wrote earlier against the list instead of measuring; `--record` also
//!   writes the figures into the document, as the column of a version.

use super::*;

/// How much over its target a step may be: the mark the recorded list itself was read with.
const RATIO: f64 = 1.2;
/// It must also be this many ms over: a step of a fraction of a millisecond doubles from timer noise alone.
const FLOOR_MS: f64 = 0.3;
/// The projects the list has, and the history they were timed with.
const TIERS: [&str; 2] = ["medium", "large"];
const VARIANT: &str = "churned";
/// The heading a machine's list has, before its name.
const HEADING: &str = "## Machine: ";
/// The line that says its operating system, as [`std::env::consts::OS`] names it.
const SYSTEM: &str = "System: ";
/// A cell without a figure.
const NONE: &str = "–";

/// `cargo xtask bench-gate <machine> [--results <file>] [--record <version>]`.
pub(crate) fn bench_gate(args: &[String]) -> Result<(), String> {
    let (mut machine, mut results, mut record) = (None, None, None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--results" => results = Some(PathBuf::from(it.next().ok_or("--results needs a file")?)),
            "--record" => record = Some(it.next().ok_or("--record needs a version")?.clone()),
            name if machine.is_none() && !name.starts_with('-') => machine = Some(name.to_string()),
            other => return Err(format!("bench-gate: unknown argument {other}\n{USAGE}")),
        }
    }
    let path = ecad_root()?.join("docs").join("reference").join("benchmarks.md");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let machine = machine.ok_or_else(|| format!("bench-gate: say which machine this is; there are lists for {}", machines(&text).join(", ")))?;
    let mut list = List::of(&text, &machine)?;
    let results = match results {
        Some(r) => r,
        None => {
            // Before the long measuring, not after.
            list.belongs_to(std::env::consts::OS)?;
            measured()?
        }
    };
    let now = std::fs::read_to_string(&results).map_err(|e| format!("{}: {e}", results.display()))?;
    let now: Value = serde_json::from_str(&now).map_err(|e| format!("{}: not a results file: {e}", results.display()))?;
    let said = list.judge(&now);
    if let Some(version) = record {
        list.record(&now, &version)?;
        std::fs::write(&path, list.written(&text)).map_err(|e| format!("{}: {e}", path.display()))?;
        println!("bench-gate: the figures are in {} as {version}", path.display());
    }
    println!("{}", said?);
    Ok(())
}

/// Times both projects in release and returns the results file.
fn measured() -> Result<PathBuf, String> {
    let dir = ecad_root()?.join("target").join("bench");
    let before = newest_json(&dir);
    bench(&["--tier".into(), TIERS.join(",")])?;
    newest_json(&dir)
        .filter(|p| Some(p) != before.as_ref())
        .ok_or_else(|| format!("bench-gate: the bench wrote no results file in {}", dir.display()))
}

/// The most recently written results file in `dir`.
fn newest_json(dir: &Path) -> Option<PathBuf> {
    std::fs::read_dir(dir)
        .ok()?
        .filter_map(Result::ok)
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .max()
        .map(|(_, p)| p)
}

fn machines(text: &str) -> Vec<&str> {
    text.lines().filter_map(|l| l.strip_prefix(HEADING)).map(str::trim).collect()
}

/// The figures recorded for one machine.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct List {
    machine: String,
    system: String,
    /// One for each of [`TIERS`].
    tables: [Table; 2],
}

/// The figures of one project by version, cells as they are written.
#[derive(Debug, Clone, PartialEq, Default)]
struct Table {
    versions: Vec<String>,
    /// The step, a cell for each version, and the reason a higher figure stands.
    rows: Vec<(String, Vec<String>, String)>,
}

fn figure(cell: &str) -> Result<Option<f64>, String> {
    if cell == NONE { Ok(None) } else { cell.parse().map(Some).map_err(|_| format!("{cell:?} is no figure")) }
}

/// `ms` as the list writes it: three figures, never more than two decimals.
fn cell(ms: f64) -> String {
    let places = if ms < 9.995 {
        2
    } else if ms < 99.95 {
        1
    } else {
        0
    };
    format!("{ms:.places$}")
}

impl Table {
    /// The table under heading `### tier` in `section`.
    fn of(section: &str, tier: &str) -> Result<Table, String> {
        let heading = format!("### {tier}");
        let mut lines =
            section.lines().skip_while(|l| l.trim() != heading).skip(1).skip_while(|l| !l.starts_with('|')).take_while(|l| l.starts_with('|'));
        let cells = |l: &str| l.trim().trim_matches('|').split('|').map(|c| c.trim().to_string()).collect::<Vec<_>>();
        let head = lines.next().map(cells).ok_or_else(|| format!("no table under {heading:?}"))?;
        let [step, versions @ .., reason] = head.as_slice() else { return Err(format!("{tier}: the table has no columns")) };
        if step != "Step" || reason != "Reason" {
            return Err(format!("{tier}: the table goes from Step to Reason"));
        }
        let mut t = Table { versions: versions.to_vec(), rows: Vec::new() };
        for line in lines.skip(1) {
            let row = cells(line);
            let [step, figures @ .., reason] = row.as_slice() else { return Err(format!("{tier}: {line}")) };
            if figures.len() != t.versions.len() {
                return Err(format!("{tier} {step}: {} figures for {} versions", figures.len(), t.versions.len()));
            }
            t.rows.push((step.clone(), figures.to_vec(), reason.clone()));
            t.target(t.rows.len() - 1).map_err(|e| format!("{tier} {step}: {e}"))?;
        }
        Ok(t)
    }

    /// The figure row `i` is held to, and its version; `None` when none is recorded.
    fn target(&self, i: usize) -> Result<Option<(f64, &str)>, String> {
        let Some((_, figures, reason)) = self.rows.get(i) else { return Ok(None) };
        let from = match reason.split_once(':') {
            _ if reason.is_empty() => 0,
            Some((version, why)) if !why.trim().is_empty() => {
                self.versions.iter().position(|v| v == version.trim()).ok_or_else(|| format!("the reason names {version:?}, which is no column"))?
            }
            _ => return Err("a reason starts with the version whose figure stands: `0.2.7: why`".into()),
        };
        let mut best: Option<(f64, &str)> = None;
        for (c, v) in figures.iter().zip(&self.versions).skip(from) {
            if let Some(ms) = figure(c)?
                && best.is_none_or(|(b, _)| ms < b)
            {
                best = Some((ms, v));
            }
        }
        Ok(best)
    }

    fn written(&self) -> String {
        let line = |step: &str, cells: &[String], reason: &str| format!("| {step} | {} | {reason} |\n", cells.join(" | "));
        let mut out = line("Step", &self.versions, "Reason");
        out.push_str(&format!("| --- |{} --- |\n", " ---: |".repeat(self.versions.len())));
        for (step, cells, reason) in &self.rows {
            out.push_str(&line(step, cells, reason).replace("|  |", "| |"));
        }
        out
    }
}

impl List {
    /// The list of `machine` in the document `text`.
    ///
    /// # Errors
    /// There is none of that name, or it is not laid out as this module reads it.
    pub(crate) fn of(text: &str, machine: &str) -> Result<List, String> {
        let section = section(text, machine)
            .ok_or_else(|| format!("bench-gate: no list is recorded for {machine}; there are lists for {}", machines(text).join(", ")))?;
        let system = section.lines().find_map(|l| l.strip_prefix(SYSTEM)).ok_or_else(|| format!("{machine}: no line starts with {SYSTEM:?}"))?;
        let [medium, large] = TIERS.map(|t| Table::of(section, t));
        Ok(List { machine: machine.into(), system: system.trim().into(), tables: [medium?, large?] })
    }

    /// Refuses a machine with another system than the list's.
    pub(crate) fn belongs_to(&self, os: &str) -> Result<(), String> {
        if os == self.system {
            return Ok(());
        }
        Err(format!(
            "bench-gate: the list {} belongs to a {} machine and these times are from a {os} one: times from two machines cannot be compared",
            self.machine, self.system
        ))
    }

    /// Holds the results `now` against the list: what was judged, in words.
    ///
    /// # Errors
    /// Another machine's results or a debug build's; a project that was not measured; or the steps above their target,
    /// each with by how much.
    pub(crate) fn judge(&self, now: &Value) -> Result<String, String> {
        self.belongs_to(now.pointer("/machine/os").and_then(Value::as_str).unwrap_or("unknown"))?;
        if now.get("profile").and_then(Value::as_str) != Some("release") {
            return Err("bench-gate: the results are not from a release build".into());
        }
        let (mut above, mut notes, mut judged) = (Vec::new(), Vec::new(), 0);
        for (tier, table) in TIERS.iter().zip(&self.tables) {
            let Some(steps) = steps(now, tier) else {
                above.push(format!("{tier}: not measured"));
                continue;
            };
            let mut missing = Vec::new();
            for (i, (step, ..)) in table.rows.iter().enumerate() {
                let Some((target, version)) = table.target(i)? else { continue };
                let Some(ms) = steps.get(step) else {
                    missing.push(step.as_str());
                    continue;
                };
                judged += 1;
                if *ms > target * RATIO && ms - target > FLOOR_MS {
                    above.push(format!("{tier} {step}: {} ms, {} above the {} of {version}", cell(*ms), cell(ms - target), cell(target)));
                }
            }
            let recorded = |s: &String| table.rows.iter().enumerate().any(|(i, r)| r.0 == *s && table.target(i).is_ok_and(|t| t.is_some()));
            let new: Vec<&str> = steps.keys().filter(|s| !recorded(s)).map(String::as_str).collect();
            for (what, names) in [("recorded and not measured", missing), ("measured with nothing recorded yet", new)] {
                if !names.is_empty() {
                    notes.push(format!("{tier}, {what}: {}", names.join(", ")));
                }
            }
        }
        let notes = notes.iter().map(|n| format!("\n  {n}")).collect::<String>();
        if above.is_empty() {
            return Ok(format!("bench-gate: {judged} steps, none above the list of {}{notes}", self.machine));
        }
        Err(format!(
            "bench-gate: of {judged} steps held against the list of {}, these do not pass; a higher figure stands only with its reason in \
             docs/reference/benchmarks.md:\n  {}{notes}",
            self.machine,
            above.join("\n  ")
        ))
    }

    /// Puts the figures of `now` in the column `version`, a new one unless there is one; steps the list lacks are added.
    ///
    /// # Errors
    /// Results of another machine or a debug build.
    pub(crate) fn record(&mut self, now: &Value, version: &str) -> Result<(), String> {
        self.belongs_to(now.pointer("/machine/os").and_then(Value::as_str).unwrap_or("unknown"))?;
        if now.get("profile").and_then(Value::as_str) != Some("release") {
            return Err("bench-gate: only a release build's figures are recorded".into());
        }
        for (tier, table) in TIERS.iter().zip(&mut self.tables) {
            let Some(steps) = steps(now, tier) else { continue };
            let at = table.versions.iter().position(|v| v == version).unwrap_or_else(|| {
                table.versions.push(version.into());
                table.rows.iter_mut().for_each(|r| r.1.push(NONE.into()));
                table.versions.len() - 1
            });
            for (step, ms) in steps {
                let row = table.rows.iter().position(|r| r.0 == step).unwrap_or_else(|| {
                    table.rows.push((step, vec![NONE.into(); table.versions.len()], String::new()));
                    table.rows.len() - 1
                });
                if let Some(c) = table.rows.get_mut(row).and_then(|r| r.1.get_mut(at)) {
                    *c = cell(ms);
                }
            }
        }
        Ok(())
    }

    /// The document `text` with this list's tables in it.
    pub(crate) fn written(&self, text: &str) -> String {
        let Some(old) = section(text, &self.machine) else { return text.into() };
        let mut new = String::new();
        let mut table = None;
        for line in old.split_inclusive('\n') {
            if let Some(i) = line.strip_prefix("### ").and_then(|h| TIERS.iter().position(|t| *t == h.trim())) {
                table = self.tables.get(i);
            }
            if !line.starts_with('|') {
                new.push_str(line);
            } else if let Some(t) = table.take() {
                new.push_str(&t.written());
            }
        }
        text.replacen(old, &new, 1)
    }
}

/// The part of `text` about `machine`, without its heading.
fn section<'a>(text: &'a str, machine: &str) -> Option<&'a str> {
    let heading = format!("{HEADING}{machine}\n");
    let rest = text.split_once(&heading)?.1;
    Some(rest.split_once("\n## ").map_or(rest, |(s, _)| s))
}

/// The steps `now` has for project `tier`, by name without `_ms`; `None` when it was not measured.
fn steps(now: &Value, tier: &str) -> Option<BTreeMap<String, f64>> {
    let is = |r: &Value, k: &str, v: &str| r.get(k).and_then(Value::as_str) == Some(v);
    let row = now.get("rows")?.as_array()?.iter().find(|r| is(r, "tier", tier) && is(r, "variant", VARIANT))?;
    let mut out = BTreeMap::new();
    ms_values("", row, &mut out);
    Some(out)
}

/// Every number named `…_ms` under `v`, by its path without the ending (`nets`, `bom.bomline`).
fn ms_values(prefix: &str, v: &Value, out: &mut BTreeMap<String, f64>) {
    for (k, x) in v.as_object().into_iter().flatten() {
        let path = |k: &str| if prefix.is_empty() { k.to_string() } else { format!("{prefix}.{k}") };
        if x.is_object() {
            ms_values(&path(k), x, out);
        } else if let (Some(step), Some(ms)) = (k.strip_suffix("_ms"), x.as_f64()) {
            out.insert(path(step), ms);
        }
    }
}
