//! `cargo xtask release`: the programs as they are given to other people, without the path of the user's folder or the
//! checkout's.
//!
//! The compiler writes each source file's full path into a program (panic messages name it), and most of ECAD's
//! dependencies are compiled from cargo's folder, which is in the user's own folder. A plain release build therefore
//! holds the builder's user name. This build gives those folders neutral names, then reads the programs back and fails
//! when one still holds the user's folder or the checkout's. The sample projects go in a folder beside them.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{ecad_root, exe, release_dir, run};

/// The programs a person installs.
pub(crate) const PROGRAMS: [&str; 2] = ["ecad-desktop", "ecad-mcp"];
/// The folder of the sample projects, in the checkout and beside the programs, and the list in it.
const SAMPLES: &str = "samples";
const SAMPLE_LIST: &str = "samples.json";
/// How cargo separates the compiler flags in `CARGO_ENCODED_RUSTFLAGS`, so a path with a space stays one flag.
const FLAG_SEPARATOR: &str = "\u{1f}";

/// Build [`PROGRAMS`] in release without the user's folder or the checkout's in them, and check them.
pub(crate) fn release(args: &[String]) -> Result<(), String> {
    if !args.is_empty() {
        return Err("usage: cargo xtask release".into());
    }
    let root = ecad_root()?;
    let repo = root.as_path();
    let home = std::env::home_dir().filter(|h| h.parent().is_some()).ok_or("no user folder to keep out of the programs")?;
    let cargo_home = std::env::var_os("CARGO_HOME").map_or_else(|| home.join(".cargo"), PathBuf::from);

    // The last flag that matches a path wins, so the folders inside the user's come after it.
    let mut flags: Vec<String> = std::env::var("RUSTFLAGS").unwrap_or_default().split_whitespace().map(str::to_string).collect();
    for (folder, name) in [(home.as_path(), "home"), (cargo_home.as_path(), "cargo"), (repo, "ecadcraft")] {
        flags.push(format!("--remap-path-prefix={}={name}", folder.display()));
    }
    let mut build = Command::new(env!("CARGO"));
    build.args(["build", "--release", "--locked"]).env("CARGO_ENCODED_RUSTFLAGS", flags.join(FLAG_SEPARATOR)).current_dir(&root);
    for p in PROGRAMS {
        build.args(["--package", p, "--bin", p]);
    }
    run(&mut build)?;

    for p in PROGRAMS {
        let file = release_dir(&root).join(exe(p));
        let bytes = std::fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        for folder in [home.as_path(), repo] {
            let found = mentions(&bytes, folder);
            if found > 0 {
                return Err(format!("{} holds {} {found} times: do not give it to anyone", file.display(), folder.display()));
            }
        }
        println!("release: {} holds neither the user folder nor the checkout path", file.display());
    }
    let to = release_dir(&root).join(SAMPLES);
    let copied = copy_samples(&root.join(SAMPLES), &to)?;
    println!("release: {copied} sample projects in {}", to.display());
    Ok(())
}

/// Copy the list in `from` and the samples it names to `to`, in place of what is there. How many samples there are.
fn copy_samples(from: &Path, to: &Path) -> Result<usize, String> {
    let said = |p: &Path, e: &dyn std::fmt::Display| format!("{}: {e}", p.display());
    let list = from.join(SAMPLE_LIST);
    let text = std::fs::read_to_string(&list).map_err(|e| said(&list, &e))?;
    let read: serde_json::Value = serde_json::from_str(&text).map_err(|e| said(&list, &e))?;
    let samples = read["samples"].as_array().ok_or_else(|| said(&list, &"no samples in it"))?;
    let files: Option<Vec<&str>> = samples.iter().map(|s| s["file"].as_str()).collect();
    let files = files.ok_or_else(|| said(&list, &"a sample without its file"))?;
    if to.exists() {
        std::fs::remove_dir_all(to).map_err(|e| said(to, &e))?;
    }
    std::fs::create_dir_all(to).map_err(|e| said(to, &e))?;
    for name in files.iter().copied().chain([SAMPLE_LIST]) {
        std::fs::copy(from.join(name), to.join(name)).map_err(|e| said(&from.join(name), &e))?;
    }
    Ok(files.len())
}

/// How many times `bytes` names `folder`, in any letter case and with either slash.
fn mentions(bytes: &[u8], folder: &Path) -> usize {
    let plain = |b: u8| if b == b'\\' { b'/' } else { b.to_ascii_lowercase() };
    let wanted: Vec<u8> = folder.to_string_lossy().bytes().map(plain).collect();
    if wanted.is_empty() {
        return 0;
    }
    bytes.windows(wanted.len()).filter(|w| w.iter().zip(&wanted).all(|(a, b)| plain(*a) == *b)).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_samples_listed_are_copied_and_one_that_is_missing_is_said() {
        let dir = std::env::temp_dir().join(format!("ecad-xtask-samples-{}", std::process::id()));
        let (from, to) = (dir.join("from"), dir.join("to"));
        std::fs::create_dir_all(&from).unwrap();
        std::fs::create_dir_all(&to).unwrap();
        std::fs::write(to.join("old.ecadproj"), "old").unwrap();
        std::fs::write(from.join("a.ecadproj"), "a").unwrap();
        std::fs::write(from.join("notes.txt"), "not listed").unwrap();
        std::fs::write(from.join(SAMPLE_LIST), r#"{"samples": [{"file": "a.ecadproj"}]}"#).unwrap();
        assert_eq!(copy_samples(&from, &to), Ok(1));
        let mut there: Vec<_> = std::fs::read_dir(&to).unwrap().map(|e| e.unwrap().file_name()).collect();
        there.sort();
        assert_eq!(there, ["a.ecadproj", SAMPLE_LIST]);
        std::fs::write(from.join(SAMPLE_LIST), r#"{"samples": [{"file": "b.ecadproj"}]}"#).unwrap();
        assert!(copy_samples(&from, &to).unwrap_err().contains("b.ecadproj"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_folder_is_found_in_any_case_and_with_either_slash() {
        let program = br"..C:\Users\Someone\.cargo\x.rs..c:/users/someone/y.rs..C:\Users\Other\z.rs";
        assert_eq!(mentions(program, Path::new(r"C:\Users\Someone")), 2);
        assert_eq!(mentions(b"cargo/registry/x.rs", Path::new(r"C:\Users\Someone")), 0);
    }
}
