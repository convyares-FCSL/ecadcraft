//! `cargo xtask release`: the programs as they are given to other people, without the path of the user's folder or the
//! checkout's.
//!
//! The compiler writes each source file's full path into a program (panic messages name it), and most of ECAD's
//! dependencies are compiled from cargo's folder, which is in the user's own folder. A plain release build therefore
//! holds the builder's user name. This build gives those folders neutral names, then reads the programs back and fails
//! when one still holds the user's folder or the checkout's. The sample projects go in a folder beside them, and so do our
//! own licence, the notices and the licences of everything in the programs ([`mod@crate::licence_texts`]): a licence that is
//! missing or not accepted stops the build before it starts.
//!
//! `cargo xtask release-plugin` does the same for the SolidCraft plugin and makes its package, with the licences of what is in it.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::licences::{write_plugin_texts, write_texts};
use crate::{ecad_root, exe, release_dir, run};

/// The programs a person installs.
pub(crate) const PROGRAMS: [&str; 2] = ["ecad-desktop", "ecad-mcp"];
/// The folder of the sample projects, in the checkout and beside the programs, and the list in it.
const SAMPLES: &str = "samples";
const SAMPLE_LIST: &str = "samples.json";
/// How cargo separates the compiler flags in `CARGO_ENCODED_RUSTFLAGS`, so a path with a space stays one flag.
const FLAG_SEPARATOR: &str = "\u{1f}";
/// The SolidCraft plugin: its workspace in the checkout, the package that is its module, and what that is built for.
const PLUGIN_FOLDER: &str = "plugins/solidcraft";
pub(crate) const PLUGIN: &str = "ecad-solidcraft-plugin";
pub(crate) const PLUGIN_TARGET: &str = "wasm32-unknown-unknown";

/// The folders that are kept out of what is given to other people.
struct Private {
    home: PathBuf,
    cargo_home: PathBuf,
    repo: PathBuf,
}

impl Private {
    fn of(repo: &Path) -> Result<Self, String> {
        let home = std::env::home_dir().filter(|h| h.parent().is_some()).ok_or("no user folder to keep out of the programs")?;
        let cargo_home = std::env::var_os("CARGO_HOME").map_or_else(|| home.join(".cargo"), PathBuf::from);
        Ok(Self { home, cargo_home, repo: repo.to_path_buf() })
    }

    /// A release build in `folder` that gives these folders neutral names.
    fn build(&self, folder: &Path) -> Command {
        // The last flag that matches a path wins, so the folders inside the user's come after it.
        let mut flags: Vec<String> = std::env::var("RUSTFLAGS").unwrap_or_default().split_whitespace().map(str::to_string).collect();
        for (folder, name) in [(&self.home, "home"), (&self.cargo_home, "cargo"), (&self.repo, "ecadcraft")] {
            flags.push(format!("--remap-path-prefix={}={name}", folder.display()));
        }
        let mut build = Command::new(env!("CARGO"));
        build.args(["build", "--release", "--locked"]).env("CARGO_ENCODED_RUSTFLAGS", flags.join(FLAG_SEPARATOR)).current_dir(folder);
        build
    }

    /// Read `file` back: an error when it still names the user's folder or the checkout.
    fn check(&self, file: &Path) -> Result<(), String> {
        let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
        for folder in [&self.home, &self.repo] {
            let found = mentions(&bytes, folder);
            if found > 0 {
                return Err(format!("{} holds {} {found} times: do not give it to anyone", file.display(), folder.display()));
            }
        }
        println!("release: {} holds neither the user folder nor the checkout path", file.display());
        Ok(())
    }

    /// [`Self::check`] of every file in `folder` and below it.
    fn check_all(&self, folder: &Path) -> Result<(), String> {
        for entry in std::fs::read_dir(folder).map_err(|e| format!("{}: {e}", folder.display()))? {
            let path = entry.map_err(|e| format!("{}: {e}", folder.display()))?.path();
            if path.is_dir() { self.check_all(&path)? } else { self.check(&path)? }
        }
        Ok(())
    }
}

/// What builds the desktop program with the way to OPC UA servers, which is left out else.
const WITH_OPC_UA: &str = "--opcua";
/// What cargo is asked then.
pub(crate) const OPC_UA: [&str; 2] = ["--features", "ecad-desktop/opcua"];
/// Our own licence and the notices, from the checkout's folder to the programs'.
const OWN_LICENCE: [&str; 3] = ["LICENSE-MIT", "LICENSE-APACHE", "NOTICE"];

/// Build [`PROGRAMS`] in release without the user's folder or the checkout's in them, and check them.
pub(crate) fn release(args: &[String]) -> Result<(), String> {
    let features: &[&str] = match args {
        [] => &[],
        [with] if with == WITH_OPC_UA => &OPC_UA,
        _ => return Err(format!("usage: cargo xtask release [{WITH_OPC_UA}]")),
    };
    let root = ecad_root()?;
    let private = Private::of(&root)?;
    let to = release_dir(&root);
    // The licences are read from the packages, which a computer that never built ECAD does not have yet.
    run(Command::new(env!("CARGO")).args(["fetch", "--locked"]).current_dir(&root))?;
    write_texts(&root, features, &to)?;
    for file in OWN_LICENCE {
        std::fs::copy(root.join(file), to.join(file)).map_err(|e| format!("{file}: {e}"))?;
    }
    let mut build = private.build(&root);
    build.args(features);
    for p in PROGRAMS {
        build.args(["--package", p, "--bin", p]);
    }
    run(&mut build)?;
    for p in PROGRAMS {
        private.check(&to.join(exe(p)))?;
    }
    private.check(&to.join(crate::licence_texts::FILE))?;
    let to = to.join(SAMPLES);
    let copied = copy_samples(&root.join(SAMPLES), &to)?;
    println!("release: {copied} sample projects in {}", to.display());
    Ok(())
}

/// Build the SolidCraft plugin and its package the same way, in `solidcraft-plugin` in the release folder, with the licences
/// of all that is compiled into it, and check every file of it. The plugin is a workspace of its own, so its build files go in
/// a folder of their own.
pub(crate) fn release_plugin(args: &[String]) -> Result<(), String> {
    if !args.is_empty() {
        return Err("usage: cargo xtask release-plugin".into());
    }
    let root = ecad_root()?;
    let private = Private::of(&root)?;
    let workspace = root.join(PLUGIN_FOLDER);
    let to = release_dir(&root).join("solidcraft-plugin");
    let to = std::path::absolute(&to).map_err(|e| format!("{}: {e}", to.display()))?;
    let builds = to.join("build");
    std::fs::create_dir_all(&builds).map_err(|e| format!("{}: {e}", builds.display()))?;
    run(Command::new(env!("CARGO")).args(["fetch", "--locked"]).current_dir(&workspace))?;
    let licences = builds.join(crate::licence_texts::FILE);
    write_plugin_texts(&root, PLUGIN_FOLDER, &licences)?;
    run(private.build(&workspace).args(["--target", PLUGIN_TARGET, "--package", PLUGIN, "--target-dir"]).arg(&builds))?;
    let module = builds.join(PLUGIN_TARGET).join("release").join("ecad_solidcraft_plugin.wasm");
    let mut pack = Command::new(env!("CARGO"));
    pack.args(["run", "--locked", "--package", "ecad-solidcraft-pack", "--target-dir"]).arg(&builds).arg("--").arg(&module).arg(&to).arg(&licences);
    run(pack.current_dir(&workspace))?;
    private.check_all(&to.join("ecad-panel"))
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
    fn a_file_that_names_the_user_folder_or_the_checkout_is_refused() {
        let file = std::env::temp_dir().join(format!("ecad-xtask-private-{}", std::process::id()));
        let private = Private { home: "/home/someone".into(), cargo_home: "/home/someone/.cargo".into(), repo: "/work/ecadcraft".into() };
        for (holds, fine) in [("cargo/registry/x.rs", true), ("/home/someone/.cargo/registry/x.rs", false), ("/work/ecadcraft/y.rs", false)] {
            std::fs::write(&file, holds).unwrap();
            assert_eq!(private.check(&file).is_ok(), fine, "{holds}");
        }
        std::fs::remove_file(file).unwrap();
        let folder = std::env::temp_dir().join(format!("ecad-xtask-private-{}-folder", std::process::id()));
        std::fs::create_dir_all(folder.join("icons")).unwrap();
        std::fs::write(folder.join("plugin.json"), "{}").unwrap();
        assert!(private.check_all(&folder).is_ok());
        std::fs::write(folder.join("icons/a.svg"), "/home/someone/a.svg").unwrap();
        assert!(private.check_all(&folder).unwrap_err().contains("a.svg"));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_folder_is_found_in_any_case_and_with_either_slash() {
        let program = br"..C:\Users\Someone\.cargo\x.rs..c:/users/someone/y.rs..C:\Users\Other\z.rs";
        assert_eq!(mentions(program, Path::new(r"C:\Users\Someone")), 2);
        assert_eq!(mentions(b"cargo/registry/x.rs", Path::new(r"C:\Users\Someone")), 0);
    }
}
