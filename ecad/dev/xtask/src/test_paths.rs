//! Tests are filed by the feature they check and named by what they check, so a reader finds a test where the
//! code is and reads its name as a sentence about the product. Where a test came from (the work order, the step,
//! the round of checks, the case letter) is history: it lives in git and `docs/archive/`.
//!
//! Over every workspace member's `tests/` and the `#[test]` functions in its `src/` and `tests/`, this guard
//! refuses:
//! - an integration test outside `tests/all/` (each crate has one test executable, `tests/all/main.rs`);
//! - a test file or folder named for its origin rather than its feature, and an acceptance file beside the plain
//!   file of the same feature (`draw_acceptance.rs` beside `draw.rs`, `acceptance.rs` beside `contracts.rs`);
//! - a test named for its origin ([`origin`]): a step id, a round of checks, a case letter, or a work-order
//!   number inside the name. The unit tests below list the forms.
//!
//! Textual, like the other guards. Counts in names are domain, not history: a three-digit number that does not
//! start with 0 (`fence_across_300_wires`). A leading `a_` is the article, `n_` a count, and `x`, `y`, `z` are axes.

use std::path::{Path, PathBuf};

use serde_json::Value;

/// Crates whose tests are not renamed yet: their test paths and names are not checked. A listed crate whose tests
/// pass the guard fails until it leaves the list, so the list only shrinks.
#[rustfmt::skip]
const NOT_YET_RENAMED: &[(&str, &str)] = &[
    ("ecad-app", "its screen and panel tests are renamed after the app's conflicts are resolved"),
    ("ecad-mcp", "its flat contract files move into feature folders with the app's renames"),
    ("ecad-desktop", "renamed with the app"),
];

/// Whether `word` is a step id: one or two letters, then digits, then at most one letter.
fn step_id(word: &str) -> bool {
    let letters = word.chars().take_while(char::is_ascii_lowercase).count();
    let rest = word.get(letters..).unwrap_or_default();
    let digits = rest.chars().take_while(char::is_ascii_digit).count();
    let tail = rest.get(digits..).unwrap_or_default();
    (1..=2).contains(&letters) && digits > 0 && tail.chars().count() <= 1 && tail.chars().all(|c| c.is_ascii_lowercase())
}

/// Whether `word` is a work-order number: three digits starting with 0, then at most one letter.
fn brief_number(word: &str) -> bool {
    let digits = word.chars().take_while(char::is_ascii_digit).count();
    let tail = word.get(digits..).unwrap_or_default();
    digits == 3 && word.starts_with('0') && tail.chars().count() <= 1 && tail.chars().all(|c| c.is_ascii_lowercase())
}

/// Whether `word` is a single case letter: `b` to `w`, except `n` (a count). `a` is the article; `x`, `y`, `z` are axes.
fn case_letter(word: &str) -> bool {
    word.len() == 1 && word.chars().all(|c| ('b'..='w').contains(&c) && c != 'n')
}

/// What in the test name `name` says where the test came from, if anything.
pub(crate) fn origin(name: &str) -> Option<&'static str> {
    let words: Vec<&str> = name.split('_').collect();
    let first = words.first().copied().unwrap_or_default();
    if first == "tester" {
        return Some("a tester's round");
    }
    if words.windows(2).any(|w| w[0] == "lane" && (w[1].chars().all(|c| c.is_ascii_digit()) || w[1].len() == 1)) || first == "lane" {
        return Some("a lane");
    }
    if step_id(first) && words.len() > 1 {
        return Some("a step id");
    }
    // A case letter leads the name.
    if case_letter(first) && words.len() > 1 {
        return Some("a case letter");
    }
    if words.iter().any(|w| brief_number(w)) {
        return Some("a brief number");
    }
    if words.iter().skip(1).any(|w| (w.starts_with("ac") || w.starts_with("fp")) && step_id(w)) {
        return Some("a step id");
    }
    None
}

/// The `#[test]` functions of `text`: `(line, name)`.
fn test_names(text: &str) -> Vec<(usize, String)> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        if l.trim() != "#[test]" {
            continue;
        }
        let Some((j, f)) = lines
            .iter()
            .enumerate()
            .skip(i + 1)
            .map(|(j, l)| (j, l.trim()))
            .find(|(_, l)| !(l.starts_with("#[") || l.starts_with("///") || l.starts_with("//") || l.is_empty()))
        else {
            continue;
        };
        let f = f.trim_start_matches("pub(crate) ").trim_start_matches("pub ").trim_start_matches("async ");
        if let Some(name) = f.strip_prefix("fn ").and_then(|r| r.split(['(', '<']).next()) {
            out.push((j + 1, name.to_string()));
        }
    }
    out
}

/// Every file under `dir`, recursively.
fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            files(&p, out);
        } else {
            out.push(p);
        }
    }
}

/// The problems with the test paths under a crate's `tests/` (paths relative to the crate, `/`-separated).
fn path_problems(paths: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for p in paths.iter().filter(|p| p.ends_with(".rs")) {
        let Some(inside) = p.strip_prefix("tests/all/") else {
            out.push(format!("{p}: a test outside tests/all/; make it a module of tests/all/main.rs in its feature folder"));
            continue;
        };
        let parts: Vec<&str> = inside.split('/').collect();
        if parts.iter().any(|s| *s == "lanes" || s.starts_with("lane_") || s.starts_with("tester_")) {
            out.push(format!("{p}: a test file named for its lane or tester; name it for what it checks, in its feature folder"));
        }
        let (dir, file) = p.rsplit_once('/').unwrap_or(("", p));
        let stem = file.trim_end_matches(".rs");
        let plain = match stem {
            "acceptance" => Some("contracts".to_string()),
            s => s.strip_suffix("_acceptance").map(str::to_string),
        };
        if let Some(plain) = plain
            && (paths.contains(&format!("{dir}/{plain}.rs")) || paths.iter().any(|q| q.starts_with(&format!("{dir}/{plain}/"))))
        {
            out.push(format!("{p}: an acceptance file beside {dir}/{plain}.rs; merge it into the feature's file"));
        }
    }
    out
}

/// The guard's problems, if any.
pub(crate) fn violations(meta: &Value) -> Result<Vec<String>, String> {
    let root = PathBuf::from(meta["workspace_root"].as_str().ok_or("cargo metadata: no workspace root")?);
    let mut out = Vec::new();
    for (name, _, dir, _) in super::classed_packages(meta)? {
        let Some(dir) = dir else { continue };
        let rel_dir = dir.strip_prefix(&root).unwrap_or(&dir).to_string_lossy().replace('\\', "/");
        let mut found = Vec::new();
        let mut tests = Vec::new();
        files(&dir.join("tests"), &mut tests);
        let rel: Vec<String> = tests.iter().map(|f| f.strip_prefix(&dir).unwrap_or(f).to_string_lossy().replace('\\', "/")).collect();
        found.extend(path_problems(&rel).into_iter().map(|p| format!("{rel_dir}/{p}")));
        let mut sources = Vec::new();
        super::rust_files(&dir.join("src"), &mut sources);
        sources.extend(tests.into_iter().filter(|f| f.extension().is_some_and(|x| x == "rs")));
        sources.sort();
        for f in sources {
            let text = std::fs::read_to_string(&f).map_err(|e| format!("{}: {e}", f.display()))?;
            let file = f.strip_prefix(&root).unwrap_or(&f).to_string_lossy().replace('\\', "/");
            for (line, test) in test_names(&text) {
                if let Some(kind) = origin(&test) {
                    found.push(format!("{file}:{line}: the test `{test}` is named for where it came from ({kind}); name it for what it checks"));
                }
            }
        }
        match NOT_YET_RENAMED.iter().find(|(n, _)| *n == name) {
            Some((_, why)) if found.is_empty() => {
                out.push(format!("{name}: in NOT_YET_RENAMED ({why}) but its tests pass; remove the entry"));
            }
            Some(_) => {}
            None => out.extend(found),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_that_say_where_a_test_came_from_are_found() {
        for name in [
            "ac3_a_cable_is_drawn",
            "t12_wires_join",
            "fp3_no_record_resolves",
            "r05_save_and_reopen",
            "b13_a_rack",
            "tester_025_offer_labels",
            "tester_contracts",
            "lane_064_references",
            "defaults_registry_lists_lane_w_keys",
            "b_two_racks_need_a_name",
            "f_g_import_an_io_list",
            "b_to_d_placing_accessories",
            "a_028_project_opens_unchanged",
            "provisional_items_follow_026s_choice",
            "tester_045a_plcslot",
            "compact_symbols_follow_fp7",
        ] {
            assert!(origin(name).is_some(), "{name}");
        }
    }

    #[test]
    fn names_that_say_what_a_test_checks_pass() {
        for name in [
            "a_page_takes_its_types_sheet",
            "an_unknown_category_draws_without_one",
            "fence_across_300_wires_is_refused",
            "a_card_at_180_keeps_its_name_block_upright",
            "a_999_terminal_strip_builds_quickly",
            "jumper_bars_run_in_lanes",
            "a_panel_wire_on_the_table_basis_uses_b1_only",
            "x_and_y_follow_the_grid",
            "n_parallel_wires_give_one_cable_of_exactly_n",
            "every_op_kind_renders_raw_and_readable",
        ] {
            assert_eq!(origin(name), None, "{name}");
        }
    }

    #[test]
    fn a_test_function_is_read_past_its_attributes_and_docs() {
        let text = "#[test]\n#[ignore = \"slow\"]\n/// Doc.\nfn ac1_slow() {}\n\nfn helper() {}\n#[test]\npub(crate) fn plain() {}\n";
        assert_eq!(test_names(text), [(4, "ac1_slow".to_string()), (8, "plain".to_string())]);
    }

    #[test]
    fn test_paths_outside_all_lanes_and_acceptance_beside_plain_are_refused() {
        let paths: Vec<String> = [
            "tests/disk_contracts.rs",
            "tests/all/main.rs",
            "tests/all/lanes/lane_064.rs",
            "tests/all/tester_contracts.rs",
            "tests/all/cables/draw.rs",
            "tests/all/cables/draw_acceptance.rs",
            "tests/all/cables/routes_acceptance.rs",
            "tests/all/numbering/contracts.rs",
            "tests/all/numbering/acceptance.rs",
            "tests/golden/project.ecad",
        ]
        .map(str::to_string)
        .to_vec();
        let got = path_problems(&paths);
        let refused: Vec<&str> = got.iter().filter_map(|l| l.split(':').next()).collect();
        assert_eq!(
            refused,
            [
                "tests/disk_contracts.rs",
                "tests/all/lanes/lane_064.rs",
                "tests/all/tester_contracts.rs",
                "tests/all/cables/draw_acceptance.rs",
                "tests/all/numbering/acceptance.rs"
            ],
            "{got:?}"
        );
    }
}
