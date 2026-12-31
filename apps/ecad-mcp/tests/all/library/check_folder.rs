//! `ecad-mcp --check-library`, as docs/agents/libraries.md ("Checking a library") has it.

use std::path::{Path, PathBuf};
use std::process::Command;

fn run(args: &[&str]) -> (Option<i32>, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_ecad-mcp")).arg("--check-library").args(args).output().unwrap();
    let text = |b: Vec<u8>| String::from_utf8(b).unwrap().replace("\r\n", "\n");
    (out.status.code(), text(out.stdout), text(out.stderr))
}

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

fn example() -> PathBuf {
    repository().join("crates").join("ecad-library").join("tests").join("example")
}

/// A library with a header and the parts file `parts`.
fn made_up(dir: &Path, parts: &str) {
    std::fs::copy(example().join("library.toml"), dir.join("library.toml")).unwrap();
    std::fs::create_dir(dir.join("parts")).unwrap();
    std::fs::write(dir.join("parts").join("a.csv"), parts).unwrap();
}

#[test]
fn libraries_with_nothing_wrong_are_checked_together() {
    let (iso, example) = (repository().join("library").join("iso"), example());
    let (code, out, err) = run(&[iso.to_str().unwrap(), example.to_str().unwrap()]);
    assert_eq!((code, err.as_str()), (Some(0), ""), "{out}");
    assert!(out.contains("Example Works 1.2 (") && out.contains("It has: symbols 1, terminal types 3, parts 5, terminals of parts 4."), "{out}");
    assert!(!out.contains("Left out") && !out.contains("Notes"), "{out}");
    let (code, out, _) = run(&[example.to_str().unwrap(), "--missing"]);
    assert_eq!(code, Some(0));
    assert!(out.contains("Notes: 5\n") && out.contains("parts/relays.csv, row 3: 1 part has no symbol."), "{out}");
}

#[test]
fn a_fault_is_named_with_its_place_and_the_exit_code_says_so() {
    let dir = tempfile::tempdir().unwrap();
    made_up(dir.path(), "manufacturer_part_no,rated_current\nEX-1,6\n");
    std::fs::write(dir.path().join("defaults.toml"), "[values]\n\"symbol.coil.prefix\" = 4\n").unwrap();
    let (code, out, _) = run(&[dir.path().to_str().unwrap()]);
    assert_eq!(code, Some(3), "{out}");
    assert!(out.contains("  Left out: 2\n"), "{out}");
    assert!(out.contains("    parts/a.csv, column 2: rated_current has no unit. Write rated_current (A).\n"), "{out}");
    assert!(out.contains("    defaults.toml, line 2: `symbol.coil.prefix` should be "), "{out}");
}

#[test]
fn a_wrong_command_line_or_a_folder_that_is_not_there_says_so() {
    for args in [&[][..], &["--missing"], &["a", "--write"]] {
        let (code, out, err) = run(args);
        assert_eq!((code, out.as_str()), (Some(2), ""));
        assert!(err.starts_with("--check-library "), "{err}");
    }
    let dir = tempfile::tempdir().unwrap();
    let (code, _, err) = run(&[dir.path().join("none").to_str().unwrap()]);
    assert_eq!(code, Some(1));
    assert!(err.contains("can't be opened"), "{err}");
    let (code, out, _) = run(&[dir.path().to_str().unwrap()]);
    assert_eq!(code, Some(3));
    assert!(out.contains("The library is refused: 1\n    library.toml: it is not there."), "{out}");
}

/// Links are made without special rights on Linux only; the rule itself is tested on every system in `ecad-library`.
#[cfg(unix)]
#[test]
fn a_link_out_of_the_folder_is_refused_and_not_followed() {
    let (dir, other) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    made_up(dir.path(), "manufacturer_part_no\nEX-1\n");
    std::fs::write(other.path().join("secret.csv"), "do-not-show\n").unwrap();
    std::os::unix::fs::symlink(other.path().join("secret.csv"), dir.path().join("parts").join("b.csv")).unwrap();
    std::os::unix::fs::symlink(other.path(), dir.path().join("symbols")).unwrap();
    let (code, out, _) = run(&[dir.path().to_str().unwrap()]);
    assert_eq!(code, Some(3));
    assert!(out.contains("The library is refused: 2\n") && !out.contains("do-not-show"), "{out}");
    assert!(out.contains("parts/b.csv: it is a link") && out.contains("symbols: it is a link"), "{out}");
}
