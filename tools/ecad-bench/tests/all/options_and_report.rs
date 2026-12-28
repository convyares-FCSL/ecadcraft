//! The bench's options and report from the outside: the options and `--compare` behave as
//! `cargo xtask bench` documents them.

use ecad_bench::measure::Measured;
use ecad_bench::report::{Row, compare, json};
use ecad_bench::{TIERS, parse};

fn args(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

#[test]
fn options_are_parsed_as_documented() {
    let names = |o: ecad_bench::Options| o.tiers.iter().map(|t| t.name).collect::<Vec<_>>();
    assert_eq!(names(parse(&[]).unwrap()), ["small", "medium"], "default small,medium");
    assert_eq!(names(parse(&args(&["--tier", "small"])).unwrap()), ["small"]);
    assert_eq!(names(parse(&args(&["--tier", "all"])).unwrap()).len(), TIERS.len());
    assert_eq!(names(parse(&args(&["--tier", "large,small,small"])).unwrap()), ["large", "small"]);
    let o = parse(&args(&["--keep", "C:\\some dir\\kept", "--compare", "x.json"])).unwrap();
    assert_eq!(o.keep.unwrap().to_str(), Some("C:\\some dir\\kept"));
    let o = parse(&args(&["--projects", "kept"])).unwrap();
    assert_eq!(o.projects.unwrap().to_str(), Some("kept"));
    assert!(parse(&args(&["--keep", "a", "--projects", "b"])).is_err(), "--keep and --projects together refused");
    for bad in [&["--tier", "huge"][..], &["--tier"], &["--keep"], &["--projects"], &["--frobnicate"], &["--tier", ","]] {
        assert!(parse(&args(bad)).is_err(), "{bad:?} refused");
    }
}

fn row(variant: &str, open_ms: f64) -> Row {
    Row {
        tier: "small".into(),
        variant: variant.into(),
        workload: None,
        v2: None,
        compression: None,
        history: None,
        reports: None,
        strips: None,
        release: None,
        text: None,
        wires: None,
        calls: None,
        by_hand: None,
        plc: None,
        measured: Measured {
            bytes: 1000,
            transactions: 10,
            open_ms,
            derive_ms: 1.0,
            reference_ms: None,
            first_page_ms: 2.0,
            edit_ms: 0.5,
            save_ms: 0.0,
            draw_move_ms: 3.0,
            draw_window_ms: 4.0,
            draw_wire_ms: 1.5,
            switch_ms: 2.5,
            preview_ms: 6.0,
            panel_ms: 0.05,
            devices_ms: 3.0,
            goto_ms: 2.0,
            devupd_ms: 0.1,
            place_ms: 1.0,
            join_ms: 1.0,
            tag_ms: 0.5,
            nets_ms: 1.0,
            netupd_ms: 0.5,
            netcut_ms: 1.0,
            netcut_size: 3,
            rail_ms: 2.0,
            pnum_ms: 0.5,
            frame_ms: 0.1,
            tbupd_ms: 0.5,
            gridchange_ms: 1.0,
            revopen_ms: 10.0,
            numbering: Default::default(),
            xbuild_ms: 1.0,
            xmove_ms: 1.0,
            xrenum_ms: 1.0,
            xmirror_ms: 1.0,
        },
    }
}

#[test]
fn compare_prints_the_change_per_row_and_refuses_a_foreign_file() {
    let earlier = json(&[row("lean", 10.0)], 5, "abc1234", "2026-11-07T00:00:00Z", None);
    let text = compare(&[row("lean", 15.0), row("churned", 1.0)], &earlier).unwrap();
    assert!(text.contains("abc1234"), "{text}");
    assert!(text.contains("10.0 → 15.0 (+50%)"), "{text}");
    assert!(text.contains("(not in the earlier run)"), "{text}");
    assert!(compare(&[row("lean", 1.0)], &serde_json::json!({"hello": 1})).is_err());
}

/// `--compare` says whether both runs measured the same project file, and what differs when not.
#[test]
fn compare_says_whether_both_runs_measured_the_same_project() {
    let with = |sha: &str, bytes: u64| {
        let mut r = row("lean", 10.0);
        r.workload = Some(ecad_bench::report::Workload { sha256: sha.into(), bytes });
        r
    };
    let earlier = json(&[with("aa", 100)], 5, "abc1234", "2026-11-07T00:00:00Z", None);
    let same = compare(&[with("aa", 100)], &earlier).unwrap();
    assert!(same.contains("small lean: the same project file"), "{same}");
    let other = compare(&[with("bb", 120)], &earlier).unwrap();
    assert!(other.contains("small lean: DIFFERENT projects: 120 bytes, was 100"), "{other}");
    let unknown = compare(&[with("aa", 100)], &json(&[row("lean", 10.0)], 5, "abc1234", "2026-11-07T00:00:00Z", None)).unwrap();
    assert!(unknown.contains("the projects may differ"), "{unknown}");
}

/// The checkout is the one cargo runs the program from, then the one around the current folder; outside both it is said.
#[test]
fn the_checkout_is_found_when_the_program_runs() {
    let base = std::env::temp_dir().join(format!("ecad-bench-root-{}", std::process::id()));
    let checkout = |name: &str| {
        let root = base.join(name);
        let package = root.join("tools").join("ecad-bench");
        std::fs::create_dir_all(&package).unwrap();
        std::fs::write(root.join("Cargo.toml"), "[workspace]\n").unwrap();
        std::fs::write(package.join("Cargo.toml"), "[package]\n").unwrap();
        (root, package)
    };
    let ((one, one_package), (two, two_package)) = (checkout("one"), checkout("two"));
    assert_eq!(ecad_bench::ecad_root(Some(&one_package), &two), Ok(one));
    assert_eq!(ecad_bench::ecad_root(None, &two_package), Ok(two));
    assert!(ecad_bench::ecad_root(None, &base).unwrap_err().contains("no ECAD checkout found"));
    std::fs::remove_dir_all(&base).unwrap();
}
