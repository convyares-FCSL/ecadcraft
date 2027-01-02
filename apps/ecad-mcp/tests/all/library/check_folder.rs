//! `ecad-mcp --check-library`, `--build-library` and `--write-library`, as docs/agents/libraries.md has them.

use std::path::{Path, PathBuf};
use std::process::Command;

use ecad_engine::cables::views::SETTINGS_ENV;

fn run(args: &[&str]) -> (Option<i32>, String, String) {
    with("--check-library", args)
}

fn with(option: &str, args: &[&str]) -> (Option<i32>, String, String) {
    let settings = tempfile::tempdir().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_ecad-mcp")).env(SETTINGS_ENV, settings.path()).arg(option).args(args).output().unwrap();
    assert_eq!(std::fs::read_dir(settings.path()).unwrap().count(), 0, "a library is checked without a word in the settings folder");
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
    assert!(
        out.contains("Example Works 1.2 (") && out.contains("It has: symbols 1, terminal types 3, parts 6, terminals of parts 4, default values 2."),
        "{out}"
    );
    assert!(!out.contains("Left out") && !out.contains("Notes"), "{out}");
    let (code, out, _) = run(&[example.to_str().unwrap(), "--missing"]);
    assert_eq!(code, Some(0));
    assert!(out.contains("Notes: 5\n") && out.contains("parts/other.csv, row 2: 2 parts, this one the first, have no symbol."), "{out}");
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

/// As "Making one file of it" and "Writing it out as text" have it: a folder, a file, and a folder with the same files again.
#[test]
fn a_folder_is_made_a_file_of_and_written_out_again() {
    let dir = tempfile::tempdir().unwrap();
    let at = |name: &str| dir.path().join(name).to_str().unwrap().to_string();
    let (file, text, from) = (at("example.ecadlib"), at("text"), example().to_str().unwrap().to_string());
    let (code, out, err) = with("--build-library", &[&from, &file]);
    assert_eq!((code, err.as_str()), (Some(0), ""), "{out}");
    assert!(out.ends_with(&format!("  Made: {file}\n")), "{out}");
    // The check says of the file what it says of the folder.
    let (code, out, _) = run(&[&file]);
    assert_eq!(code, Some(0), "{out}");
    assert!(out.contains("It has: symbols 1, terminal types 3, parts 6, terminals of parts 4, default values 2."), "{out}");
    let (code, out, err) = with("--write-library", &[&file, &text]);
    assert_eq!((code, err.as_str()), (Some(0), ""), "{out}");
    assert!(out.starts_with("Example Works 1.2 is text in "), "{out}");
    let parts = |folder: &Path| std::fs::read_to_string(folder.join("parts").join("load.csv")).unwrap().replace("\r\n", "\n");
    assert_eq!(parts(Path::new(&text)), parts(&example()));
    // Nothing is written over.
    let (code, _, err) = with("--write-library", &[&file, &text]);
    assert_eq!(code, Some(1));
    assert!(err.contains("the folder has something in it"), "{err}");
    let (code, _, err) = with("--build-library", &[repository().join("library").join("iso").to_str().unwrap(), &file]);
    assert_eq!(code, Some(1));
    assert!(err.contains("the file that is there is another library, Example Works"), "{err}");
    for (option, args) in [("--build-library", &["a"][..]), ("--write-library", &["a", "b", "c"]), ("--build-library", &["a", "--write"])] {
        let (code, _, err) = with(option, args);
        assert_eq!(code, Some(2));
        assert!(err.starts_with(option), "{err}");
    }
}

/// As "A standard that stands on the base" has it: each value that is missing is a fault, by its key, and no file is made.
#[test]
fn a_standard_on_the_base_says_every_value_that_the_base_does_not() {
    let dir = tempfile::tempdir().unwrap();
    let header = std::fs::read_to_string(repository().join("library").join("iso").join("library.toml")).unwrap();
    let header = header.replace("0000ecad00185ea10000000000000001", &"d".repeat(32)).replace("\"iso\"", "\"north\"").replace("\"ISO\"", "\"North\"");
    std::fs::write(dir.path().join("library.toml"), header).unwrap();
    let values = std::fs::read_to_string(repository().join("library").join("iso").join("defaults.toml")).unwrap();
    let write = |text: &str| std::fs::write(dir.path().join("defaults.toml"), text).unwrap();
    write(&values);
    let folder = dir.path().to_str().unwrap();
    let (code, out, _) = run(&[folder]);
    assert_eq!(code, Some(0), "{out}");
    let gone = ["\"page.sheet\"", "max_temperature", "size = \"M12\""];
    write(&values.lines().filter(|l| !gone.iter().any(|g| l.starts_with(g))).map(|l| format!("{l}\n")).collect::<String>());
    let (code, out, _) = run(&[folder]);
    assert_eq!(code, Some(3), "{out}");
    assert!(out.contains("  It can't be a standard: 3\n"), "{out}");
    let made = tempfile::tempdir().unwrap();
    let file = made.path().join("north.ecadlib");
    let (code, built, _) = with("--build-library", &[folder, file.to_str().unwrap()]);
    assert_eq!((code, file.exists()), (Some(3), false), "{built}");
    for key in ["page.sheet", "fields.cable.max_temperature", "styles.gland.m12.size"] {
        let line = format!("`{key}` has no value in this library or in the one it stands on. Give one.");
        assert!(out.contains(&line) && built.contains(&line), "{key}: {out}");
    }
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
