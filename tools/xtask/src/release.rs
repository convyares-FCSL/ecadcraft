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
use crate::unpacked::each_inside;
use crate::{ecad_root, exe, release_dir, run};

/// The programs a person installs.
pub(crate) const PROGRAMS: [&str; 2] = ["ecad-desktop", "ecad-mcp"];
/// The folder of the sample projects, in the checkout and beside the programs, and the list in it.
pub(crate) const SAMPLES: &str = "samples";
const SAMPLE_LIST: &str = "samples.json";
/// How cargo separates the compiler flags in `CARGO_ENCODED_RUSTFLAGS`, so a path with a space stays one flag.
const FLAG_SEPARATOR: &str = "\u{1f}";
/// The SolidCraft plugin: its workspace in the checkout, the package that is its module, and what that is built for.
const PLUGIN_FOLDER: &str = "plugins/solidcraft";
pub(crate) const PLUGIN: &str = "ecad-solidcraft-plugin";
pub(crate) const PLUGIN_TARGET: &str = "wasm32-unknown-unknown";

/// The folders that are kept out of what is given to other people.
pub(crate) struct Private {
    home: PathBuf,
    cargo_home: PathBuf,
    repo: PathBuf,
    /// The name of this computer, where it says one.
    computer: Option<String>,
}

impl Private {
    pub(crate) fn of(repo: &Path) -> Result<Self, String> {
        let home = std::env::home_dir().filter(|h| h.parent().is_some()).ok_or("no user folder to keep out of the programs")?;
        let cargo_home = std::env::var_os("CARGO_HOME").map_or_else(|| home.join(".cargo"), PathBuf::from);
        Ok(Self { home, cargo_home, repo: repo.to_path_buf(), computer: computer_name() })
    }

    /// A release build in `folder` that gives these folders neutral names, with the compiler's `flags` besides.
    fn build(&self, folder: &Path, flags_besides: &[&str]) -> Command {
        // The last flag that matches a path wins, so the folders inside the user's come after it.
        let mut flags: Vec<String> = std::env::var("RUSTFLAGS").unwrap_or_default().split_whitespace().map(str::to_string).collect();
        for (folder, name) in [(&self.home, "home"), (&self.cargo_home, "cargo"), (&self.repo, "ecadcraft")] {
            flags.push(format!("--remap-path-prefix={}={name}", folder.display()));
        }
        flags.extend(flags_besides.iter().map(ToString::to_string));
        let mut build = Command::new(env!("CARGO"));
        build.args(["build", "--release", "--locked"]).env("CARGO_ENCODED_RUSTFLAGS", flags.join(FLAG_SEPARATOR)).current_dir(folder);
        build
    }

    /// [`Private::check`] every file in `folder`.
    pub(crate) fn check_all(&self, folder: &Path) -> Result<(), String> {
        crate::package::files_in(folder)?.iter().try_for_each(|file| self.check(file))
    }

    /// Read `file` back: an error when it still names the user's folder, the checkout or this computer.
    pub(crate) fn check(&self, file: &Path) -> Result<(), String> {
        let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
        self.no_folder(&file.display(), &bytes)?;
        self.no_computer(&file.display(), &bytes)?;
        println!("release: {} names neither the user folder, the checkout nor this computer", file.display());
        Ok(())
    }

    /// [`Private::check`] for a file whose inside is compressed: what it holds is unpacked, in `work`, and that is read.
    pub(crate) fn check_packed(&self, file: &Path, work: &Path) -> Result<(), String> {
        let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
        self.no_folder(&file.display(), &bytes)?;
        drop(bytes);
        each_inside(file, work, &mut |(what, bytes)| {
            let what = format!("{}, {what}", file.display());
            self.no_folder(&what, &bytes)?;
            self.no_computer(&what, &bytes)
        })?;
        println!("release: what is in {} names neither the user folder, the checkout nor this computer", file.display());
        Ok(())
    }

    fn no_folder(&self, what: &dyn std::fmt::Display, bytes: &[u8]) -> Result<(), String> {
        for folder in [&self.home, &self.repo] {
            let found = mentions(bytes, folder);
            if found > 0 {
                return Err(format!("{what} holds {} {found} times: do not give it to anyone", folder.display()));
            }
        }
        Ok(())
    }

    fn no_computer(&self, what: &dyn std::fmt::Display, bytes: &[u8]) -> Result<(), String> {
        match &self.computer {
            Some(computer) if names(bytes, computer) => Err(format!("{what} names this computer, {computer}: do not give it to anyone")),
            _ => Ok(()),
        }
    }
}

/// The address of our repository.
const REPOSITORY: &str = env!("CARGO_PKG_REPOSITORY");

/// What builds the desktop program with the way to OPC UA servers, which is left out else.
const WITH_OPC_UA: &str = "--opcua";
/// What cargo is asked then.
pub(crate) const OPC_UA: [&str; 2] = ["--features", "ecad-desktop/opcua"];
/// Our own licence and the notices, from the checkout's folder to the programs'.
pub(crate) const OWN_LICENCE: [&str; 3] = ["LICENSE-MIT", "LICENSE-APACHE", "NOTICE"];

/// What builds Microsoft's runtime into a program in Windows, so that nothing has to be installed beside it.
const RUNTIME_INSIDE: [&str; 2] = ["-C", "target-feature=+crt-static"];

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
    let mut build = private.build(&root, if cfg!(windows) { &RUNTIME_INSIDE } else { &[] });
    // Names for a debugger are a third of a program's size.
    build.args(features).env("CARGO_PROFILE_RELEASE_STRIP", "symbols");
    for p in PROGRAMS {
        build.args(["--package", p, "--bin", p]);
    }
    run(&mut build)?;
    for p in PROGRAMS {
        let program = to.join(exe(p));
        private.check(&program)?;
        let bytes = std::fs::read(&program).map_err(|e| format!("{}: {e}", program.display()))?;
        if let Some(file) = runtime_asked_for(&bytes) {
            return Err(format!("{} asks for {file}, which a computer may not have", program.display()));
        }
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
    run(private.build(&workspace, &[]).args(["--target", PLUGIN_TARGET, "--package", PLUGIN, "--target-dir"]).arg(&builds))?;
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

/// The file of Microsoft's runtime that a program still asks Windows for, if any.
fn runtime_asked_for(program: &[u8]) -> Option<&'static str> {
    ["vcruntime140", "msvcp140"].into_iter().find(|name| mentions(program, Path::new(&format!("{name}.dll"))) > 0)
}

/// The name this computer has on a network.
fn computer_name() -> Option<String> {
    let of_windows = std::env::var("COMPUTERNAME").ok();
    let name = of_windows.or_else(|| std::fs::read_to_string("/proc/sys/kernel/hostname").ok())?;
    Some(name.trim().to_string()).filter(|n| !n.is_empty())
}

/// Whether `bytes` holds `name` as a word of its own, in any letter case, with one byte or two to a letter. The address of our repository
/// is public, so a name that is part of it there does not count.
fn names(bytes: &[u8], name: &str) -> bool {
    let (name, address) = (name.to_ascii_lowercase(), REPOSITORY.to_ascii_lowercase());
    let in_address: Vec<usize> = address.match_indices(&name).map(|(at, _)| at).collect();
    [1, 2].into_iter().any(|step| {
        let part_of_word = |at: Option<usize>| at.and_then(|at| bytes.get(at)).is_some_and(u8::is_ascii_alphanumeric);
        let of_address = |at: usize| {
            let starts = in_address.iter().filter_map(|before| at.checked_sub(before * step));
            starts.filter_map(|start| bytes.get(start..)).any(|rest| starts_with(rest, &spread(&address, step)))
        };
        places(bytes, &spread(&name, step))
            .any(|at| !part_of_word(at.checked_sub(step)) && !part_of_word(Some(at + name.len() * step)) && !of_address(at))
    })
}

/// How many times `bytes` names `folder`, in any letter case, with either slash, and with one byte or two to a letter.
fn mentions(bytes: &[u8], folder: &Path) -> usize {
    let folder = folder.to_string_lossy();
    if folder.is_empty() { 0 } else { [1, 2].into_iter().map(|step| places(bytes, &spread(&folder, step)).count()).sum() }
}

/// The letters of `text` as [`starts_with`] compares them, with `step` bytes to each.
fn spread(text: &str, step: usize) -> Vec<u8> {
    text.bytes().flat_map(|b| std::iter::once(plain(b)).chain(std::iter::repeat_n(0, step - 1))).collect()
}

/// Where `wanted`, which is not empty, is in `bytes`.
fn places<'a>(bytes: &'a [u8], wanted: &'a [u8]) -> impl Iterator<Item = usize> + 'a {
    let first = wanted.first().copied();
    bytes.iter().enumerate().filter(move |(_, b)| Some(plain(**b)) == first).map(|(at, _)| at).filter(move |at| starts_with(&bytes[*at..], wanted))
}

fn starts_with(bytes: &[u8], wanted: &[u8]) -> bool {
    bytes.len() >= wanted.len() && bytes.iter().zip(wanted).all(|(a, b)| plain(*a) == *b)
}

/// A letter in lower case, and a slash the one way round.
fn plain(b: u8) -> u8 {
    if b == b'\\' { b'/' } else { b.to_ascii_lowercase() }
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
        let private = Private {
            home: "/home/someone".into(),
            cargo_home: "/home/someone/.cargo".into(),
            repo: "/work/ecadcraft".into(),
            computer: Some("desk7".into()),
        };
        for (holds, fine) in [
            ("built on desk7", false),
            ("desk70", true),
            ("d\0e\0s\0k\x007\0", false),
            ("cargo/registry/x.rs", true),
            ("/home/someone/.cargo/registry/x.rs", false),
            ("/work/ecadcraft/y.rs", false),
        ] {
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

    /// A packed file is read as what comes out of it: a name that only its compressed bytes spell stops nothing, and one in a file, in a
    /// path or of an owner does.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_name_inside_a_packed_file_is_found_and_one_its_compressed_bytes_spell_is_not() {
        let dir = tempfile::tempdir().unwrap();
        let tree = dir.path().join("tree");
        let private = |computer: &str| Private {
            home: "/home/someone".into(),
            cargo_home: "/home/someone/.cargo".into(),
            repo: "/work/ecadcraft".into(),
            computer: Some(computer.into()),
        };
        let write = |path: &str, text: &str| crate::package::write(&tree.join(path), text).unwrap();
        // Numbers that follow no order, so that much is left of them when they are compressed.
        let numbers: Vec<String> = (1..20_000_u64).map(|n| (n * n * 7919 % 1_000_003).to_string()).collect();
        write("DEBIAN/control", "Package: made-up\nVersion: 1\nArchitecture: all\nMaintainer: nobody\nDescription: made up\n");
        write("usr/numbers.txt", &numbers.join(" "));

        let work = dir.path().join("work");
        let pack = |owner: &str| {
            let (tar, deb) = (dir.path().join("made-up.tar.gz"), dir.path().join("made-up.deb"));
            let folder = tar.parent().unwrap();
            run(Command::new("tar").arg(format!("--owner={owner}:0")).arg("-C").arg(folder).arg("-czf").arg(&tar).arg("tree")).unwrap();
            run(Command::new("dpkg-deb").args(["--root-owner-group", "--build"]).arg(&tree).arg(&deb)).unwrap();
            [tar, deb]
        };
        for file in pack("nobody") {
            let bytes = std::fs::read(&file).unwrap();
            // Two letters that stand alone somewhere in what is compressed.
            let letters = |w: &&[u8]| w[1].is_ascii_lowercase() && w[2].is_ascii_lowercase() && !w[0].is_ascii_alphanumeric();
            let alone = bytes[1_000..].windows(4).filter(letters).find(|w| !w[3].is_ascii_alphanumeric()).unwrap();
            let computer = String::from_utf8(alone[1..3].to_vec()).unwrap();
            let private = private(&computer);
            assert!(private.check(&file).is_err(), "the compressed bytes spell {computer}");
            assert_eq!(private.check_packed(&file, &work), Ok(()));
        }
        for (path, text) in [("usr/note.txt", "built on desk7"), ("usr/desk7/note.txt", "fine"), ("usr/note.txt", "/home/someone/x.rs")] {
            write(path, text);
            for file in pack("nobody") {
                assert!(private("desk7").check_packed(&file, &work).is_err(), "{path} in {}", file.display());
            }
            std::fs::remove_file(tree.join(path)).unwrap();
            let _ = std::fs::remove_dir(tree.join("usr/desk7"));
        }
        let [tar, _] = pack("desk7");
        assert!(private("desk7").check_packed(&tar, &work).is_err(), "the owner of a file");
    }

    #[test]
    fn a_computer_named_as_a_part_of_the_repositorys_address_is_found_elsewhere_only() {
        let part = REPOSITORY.rsplit(['/', '-']).next().unwrap();
        assert!(!names(format!("see {REPOSITORY}/issues").as_bytes(), part));
        assert!(!names(&spread(REPOSITORY, 2), part));
        assert!(names(format!("see {REPOSITORY}, built on {part}").as_bytes(), part));
    }

    #[test]
    fn a_program_that_asks_for_microsofts_runtime_is_found() {
        assert_eq!(runtime_asked_for(b"KERNEL32.dll\0VCRUNTIME140.dll\0"), Some("vcruntime140"));
        assert_eq!(runtime_asked_for(b"KERNEL32.dll\0ntdll.dll\0"), None);
    }

    #[test]
    fn a_folder_is_found_in_any_case_and_with_either_slash() {
        let program = br"..C:\Users\Someone\.cargo\x.rs..c:/users/someone/y.rs..C:\Users\Other\z.rs";
        assert_eq!(mentions(program, Path::new(r"C:\Users\Someone")), 2);
        let wide: Vec<u8> = r"D:\c:\users\someone\z".bytes().flat_map(|b| [b, 0]).collect();
        assert_eq!(mentions(&wide, Path::new(r"C:\Users\Someone")), 1);
        assert_eq!(mentions(b"cargo/registry/x.rs", Path::new(r"C:\Users\Someone")), 0);
    }
}
