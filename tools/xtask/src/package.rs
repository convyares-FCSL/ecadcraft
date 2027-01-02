//! `cargo xtask package`: the files people download, made from what `cargo xtask release` builds.
//!
//! In Windows an installer (`packaging/windows/ecadcraft.wxs`, made by WiX) and a zip to run from any folder; on Linux a `.tar.gz`, a
//! `.deb` and, when it is given the two programs that make it, an AppImage. Each is written twice: under a name with the version in it,
//! and under one that never changes, so that one address always gets the newest. Nothing that goes in them may name this computer
//! ([`Private::check`]), and neither may the files themselves.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::appimage::check_loader;
use crate::licences::of_the_loader;
use crate::packed_libraries::{self, Packed};
use crate::release::{OWN_LICENCE, PROGRAMS, Private, SAMPLES, release};
use crate::{ecad_root, exe, licence_texts, release_dir, run};

/// How the command is called.
const USAGE: &str = "usage: cargo xtask package [--built] [--out <folder>] [--libraries <folder>] [--no-pages] [--appimage <appimagetool> <runtime>]";
/// The version the files are of.
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The name the files begin with, and of the folder and the package in them.
const NAME: &str = "ecadcraft";
/// The name the window gives itself, which its launcher entry and its icon must have.
const APP_ID: &str = "ecad-desktop";
/// The sizes of the icon a Linux desktop is given, in pixels.
const ICON_SIZES: [u32; 8] = [16, 20, 24, 32, 48, 64, 128, 256];

/// What the command is asked for.
#[derive(Debug, Default, PartialEq)]
struct Asked {
    /// Pack the programs that are there, without building them.
    built: bool,
    /// Where the files go, in place of `packages` in the release folder.
    out: Option<PathBuf>,
    /// The folder of the libraries that go with the programs, in place of `packaging/libraries`.
    libraries: Option<PathBuf>,
    /// The installer of Windows has no pages: every library is installed, and none offered until a person turns it on.
    no_pages: bool,
    /// `appimagetool` and the runtime it puts in an AppImage.
    appimage: Option<(PathBuf, PathBuf)>,
}

fn asked(args: &[String]) -> Result<Asked, String> {
    let mut asked = Asked::default();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let mut next = || args.next().map(PathBuf::from).ok_or(USAGE);
        match arg.as_str() {
            "--built" => asked.built = true,
            "--out" => asked.out = Some(next()?),
            "--libraries" => asked.libraries = Some(next()?),
            "--no-pages" => asked.no_pages = true,
            "--appimage" => asked.appimage = Some((next()?, next()?)),
            _ => return Err(USAGE.into()),
        }
    }
    Ok(asked)
}

/// Build the programs, unless they are there already, and make every file for this system from them.
pub(crate) fn package(args: &[String]) -> Result<(), String> {
    let asked = asked(args)?;
    let root = ecad_root()?;
    let appimage = asked.appimage.map(|(tool, runtime)| Ok::<_, String>((absolute(&tool)?, absolute(&runtime)?))).transpose()?;
    if let Some((_, loader)) = &appimage {
        check_loader(&root, loader)?;
    }
    if !asked.built {
        release(&[])?;
    }
    let built = release_dir(&root);
    let out = absolute(&asked.out.unwrap_or_else(|| built.join("packages")))?;
    let work = absolute(&built.join("package-work"))?;
    fresh(&work)?;
    make_dir(&out)?;
    let private = Private::of(&root)?;
    let from = asked.libraries.unwrap_or_else(|| root.join("packaging").join(packed_libraries::FOLDER));
    let libraries = Packed::read(&from, &absolute(&built.join(exe(PROGRAMS[1])))?, &work.join("headers"))?;
    let to = Job { root: &root, work: &work, out: &out, private: &private, libraries: &libraries, pages: !asked.no_pages };
    let system = format!("{}-{}", std::env::consts::OS, if cfg!(windows) { "x64" } else { std::env::consts::ARCH });
    let folder = work.join(format!("{NAME}-{VERSION}-{system}"));
    stage(&built, &folder)?;
    libraries.put(&folder.join(packed_libraries::FOLDER))?;
    let files = if cfg!(windows) { to.windows(&folder)? } else { to.linux(&folder, appimage.as_ref())? };
    for file in files {
        private.check(&file)?;
        let name = file.file_name().and_then(|n| n.to_str()).ok_or("a file without a name")?;
        let always = always_named(name);
        copy(&file, &out.join(&always))?;
        println!("package: {name}, and as {always}");
    }
    println!("package: in {}", out.display());
    Ok(())
}

/// The name without the version, which is the same for every version.
fn always_named(name: &str) -> String {
    name.replacen(&format!("-{VERSION}"), "", 1)
}

/// What is packed, and where to.
struct Job<'a> {
    root: &'a Path,
    work: &'a Path,
    out: &'a Path,
    private: &'a Private,
    libraries: &'a Packed,
    /// The installer has its pages.
    pages: bool,
}

impl Job<'_> {
    /// The installer and the zip, of what is in `folder`.
    fn windows(&self, folder: &Path) -> Result<Vec<PathBuf>, String> {
        self.private.check_all(folder)?;
        let name = name_of(folder)?;
        let choices = self.work.join("choices");
        self.libraries.write_choices(&choices, self.pages)?;
        let installer = self.out.join(format!("{name}.msi"));
        let mut wix = Command::new("wix");
        wix.arg("build").arg(self.root.join("packaging").join("windows").join("ecadcraft.wxs")).args(["-arch", "x64", "-pdbtype", "none", "-wx8601"]);
        for (what, value) in [
            ("Version", three_numbers(VERSION).to_string()),
            ("BinDir", folder.display().to_string()),
            ("Choices", choices.display().to_string()),
            ("Pages", if self.pages { "yes" } else { "no" }.to_string()),
            ("Libraries", if folder.join(packed_libraries::FOLDER).exists() { "yes" } else { "no" }.to_string()),
            ("Icon", self.root.join("assets").join("icon").join("ecadcraft.ico").display().to_string()),
        ] {
            wix.arg("-d").arg(format!("{what}={value}"));
        }
        run(wix.arg("-o").arg(&installer))?;

        // Windows' own `tar` writes a zip; another `tar` may come before it on the path, and can't.
        let zip = self.out.join(format!("{name}-portable.zip"));
        remove(&zip)?;
        let system = std::env::var_os("SystemRoot").ok_or("Windows does not say where it is (SystemRoot)")?;
        let mut tar = Command::new(Path::new(&system).join("System32").join("tar.exe"));
        run(tar.args(["-a", "-c", "-f"]).arg(&zip).arg("-C").arg(self.work).arg(name))?;
        Ok(vec![installer, zip])
    }

    /// The `.tar.gz`, the `.deb` and, with its tool and runtime, the AppImage, of what is in `folder`.
    fn linux(&self, folder: &Path, appimage: Option<&(PathBuf, PathBuf)>) -> Result<Vec<PathBuf>, String> {
        let name = name_of(folder)?;
        let ours = self.root.join("packaging").join("linux");
        let share = folder.join("share");
        let entry = format!("{APP_ID}.desktop");
        copy(&ours.join(&entry), &share.join("applications").join(&entry))?;
        let kind = "ecadcraft-project.xml";
        copy(&ours.join(kind), &share.join("mime").join("packages").join(kind))?;
        for size in ICON_SIZES {
            let icon = self.root.join("assets").join("icon").join(format!("icon-{size}.png"));
            copy(&icon, &share.join("icons").join("hicolor").join(format!("{size}x{size}")).join("apps").join(format!("{APP_ID}.png")))?;
        }
        self.private.check_all(folder)?;
        // In the folder and the AppImage a script starts the program and adds it to the launcher, which a `.deb` does by itself.
        copy(&ours.join(NAME), &folder.join(NAME))?;
        open_to_read(folder)?;
        let mut files = vec![self.deb(folder, &share, name)?];

        let tar = self.out.join(format!("{name}.tar.gz"));
        run(Command::new("tar").args(["--owner=0", "--group=0", "--numeric-owner", "-C"]).arg(self.work).arg("-czf").arg(&tar).arg(name))?;
        files.push(tar);

        if let Some((tool, runtime)) = appimage {
            let inside = self.work.join("AppDir");
            copy_tree(folder, &inside)?;
            std::fs::rename(inside.join(NAME), inside.join("AppRun")).map_err(|e| said(&inside, &e))?;
            copy(&share.join("applications").join(&entry), &inside.join(&entry))?;
            let listed = inside.join(licence_texts::FILE);
            let list = std::fs::read_to_string(&listed).map_err(|e| said(&listed, &e))?;
            write(&listed, &licence_texts::with_more(&list, of_the_loader(self.root)?)?)?;
            copy(&self.root.join("assets").join("icon").join("icon-256.png"), &inside.join(format!("{APP_ID}.png")))?;
            let file = self.out.join(format!("{name}.AppImage"));
            let mut make = Command::new(tool);
            make.env("ARCH", std::env::consts::ARCH).env("APPIMAGE_EXTRACT_AND_RUN", "1");
            open_to_read(&inside)?;
            run(make.args(["--no-appstream", "--runtime-file"]).arg(runtime).arg(&inside).arg(&file))?;
            files.push(file);
        }
        Ok(files)
    }

    /// The package for Debian, Ubuntu and what is made from them, with `share` of `folder` where the system looks for it.
    fn deb(&self, folder: &Path, share: &Path, name: &str) -> Result<PathBuf, String> {
        let tree = self.work.join("deb");
        let (usr, programs) = (tree.join("usr"), tree.join("usr").join("lib").join(NAME));
        copy_tree(folder, &programs)?;
        std::fs::remove_dir_all(programs.join("share")).map_err(|e| said(&programs, &e))?;
        remove(&programs.join(NAME))?;
        copy_tree(share, &usr.join("share"))?;
        let libraries = programs.join(packed_libraries::FOLDER);
        if libraries.exists() {
            copy_tree(&libraries, &usr.join("share").join(NAME).join(packed_libraries::FOLDER))?;
            std::fs::remove_dir_all(&libraries).map_err(|e| said(&libraries, &e))?;
        }
        copy(&folder.join("NOTICE"), &usr.join("share").join("doc").join(NAME).join("copyright"))?;
        make_dir(&usr.join("bin"))?;
        let mut glibc = (2, 0);
        for p in PROGRAMS {
            let bytes = std::fs::read(programs.join(p)).map_err(|e| said(&programs.join(p), &e))?;
            glibc = glibc.max(newest_glibc(&bytes));
            run(Command::new("ln").arg("-s").arg(format!("../lib/{NAME}/{p}")).arg(usr.join("bin").join(p)))?;
        }
        let arch = match std::env::consts::ARCH {
            "x86_64" => "amd64",
            "aarch64" => "arm64",
            other => return Err(format!("no .deb is made for {other}")),
        };
        let size = size_of(&usr)? / 1024;
        let (major, minor) = glibc;
        // What the window opens by name when it starts, so the programs themselves do not ask for it.
        let control = format!(
            "Package: {NAME}\nVersion: {}\nArchitecture: {arch}\nMaintainer: ECADCraft contributors\nInstalled-Size: {size}\nSection: electronics\n\
             Priority: optional\nDepends: libc6 (>= {major}.{minor}), libgcc-s1, libxkbcommon0, libxkbcommon-x11-0, libvulkan1 | libegl1\n\
             Description: Electrical CAD\n Draws electrical schematics and panels, with their lists and checks.\n",
            VERSION.replacen('-', "~", 1)
        );
        write(&tree.join("DEBIAN").join("control"), &control)?;
        open_to_read(&tree)?;
        let file = self.out.join(format!("{name}.deb"));
        run(Command::new("dpkg-deb").args(["--root-owner-group", "--build"]).arg(&tree).arg(&file))?;
        Ok(file)
    }
}

/// Put what a person gets in `folder`: the programs, their licences and the samples.
fn stage(built: &Path, folder: &Path) -> Result<(), String> {
    for program in PROGRAMS {
        copy(&built.join(exe(program)), &folder.join(exe(program)))?;
    }
    for file in OWN_LICENCE.into_iter().chain([licence_texts::FILE]) {
        copy(&built.join(file), &folder.join(file))?;
    }
    copy_tree(&built.join(SAMPLES), &folder.join(SAMPLES))
}

/// The three numbers of `version`, which is all Windows Installer compares.
fn three_numbers(version: &str) -> &str {
    version.split(['-', '+']).next().unwrap_or(version)
}

/// The newest version of the C library that `program` asks for, as it names it: `GLIBC_2.35`.
fn newest_glibc(program: &[u8]) -> (u32, u32) {
    const MARK: &[u8] = b"GLIBC_";
    let number = |bytes: &[u8]| -> (Option<u32>, usize) {
        let digits = bytes.iter().take_while(|b| b.is_ascii_digit()).count();
        (std::str::from_utf8(&bytes[..digits]).ok().and_then(|d| d.parse().ok()), digits)
    };
    let versions = program.windows(MARK.len()).enumerate().filter(|(_, w)| *w == MARK).filter_map(|(at, _)| {
        let rest = program.get(at + MARK.len()..)?;
        let (major, digits) = number(rest);
        let (minor, _) = number(rest.get(digits..)?.strip_prefix(b".")?);
        Some((major?, minor?))
    });
    versions.max().unwrap_or((2, 0))
}

/// Let everybody read what is in `folder` and its owner alone change it, whatever this computer's rule for new files is.
fn open_to_read(folder: &Path) -> Result<(), String> {
    run(Command::new("chmod").args(["-R", "u=rwX,go=rX"]).arg(folder))
}

fn said(path: &Path, e: &dyn std::fmt::Display) -> String {
    format!("{}: {e}", path.display())
}

fn absolute(path: &Path) -> Result<PathBuf, String> {
    std::path::absolute(path).map_err(|e| said(path, &e))
}

fn name_of(folder: &Path) -> Result<&str, String> {
    folder.file_name().and_then(|n| n.to_str()).ok_or_else(|| said(folder, &"no name"))
}

fn make_dir(folder: &Path) -> Result<(), String> {
    std::fs::create_dir_all(folder).map_err(|e| said(folder, &e))
}

/// Make `folder` with nothing in it.
fn fresh(folder: &Path) -> Result<(), String> {
    if folder.exists() {
        std::fs::remove_dir_all(folder).map_err(|e| said(folder, &e))?;
    }
    make_dir(folder)
}

fn remove(file: &Path) -> Result<(), String> {
    if file.exists() { std::fs::remove_file(file).map_err(|e| said(file, &e)) } else { Ok(()) }
}

pub(crate) fn write(file: &Path, text: &str) -> Result<(), String> {
    file.parent().map_or(Ok(()), make_dir)?;
    std::fs::write(file, text).map_err(|e| said(file, &e))
}

/// Copy a file with its permissions, and make the folder it goes in.
pub(crate) fn copy(from: &Path, to: &Path) -> Result<(), String> {
    to.parent().map_or(Ok(()), make_dir)?;
    std::fs::copy(from, to).map(drop).map_err(|e| said(from, &e))
}

fn copy_tree(from: &Path, to: &Path) -> Result<(), String> {
    for file in files_in(from)? {
        let inside = file.strip_prefix(from).map_err(|e| said(&file, &e))?;
        copy(&file, &to.join(inside))?;
    }
    Ok(())
}

fn size_of(folder: &Path) -> Result<u64, String> {
    files_in(folder)?.iter().map(|f| std::fs::symlink_metadata(f).map(|m| m.len()).map_err(|e| said(f, &e))).sum()
}

/// Every file in `folder` and the folders in it.
pub(crate) fn files_in(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).map_err(|e| said(&folder, &e))? {
            let entry = entry.map_err(|e| said(&folder, &e))?;
            let is_folder = entry.file_type().map_err(|e| said(&entry.path(), &e))?.is_dir();
            if is_folder { folders.push(entry.path()) } else { files.push(entry.path()) }
        }
    }
    files.sort();
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_asked_is_read_and_anything_else_is_refused() {
        let read = |args: &[&str]| asked(&args.iter().map(|a| (*a).to_string()).collect::<Vec<_>>());
        assert_eq!(read(&[]), Ok(Asked::default()));
        let all = Asked {
            built: true,
            out: Some("out".into()),
            libraries: Some("in".into()),
            no_pages: true,
            appimage: Some(("tool".into(), "runtime".into())),
        };
        assert_eq!(read(&["--built", "--out", "out", "--libraries", "in", "--no-pages", "--appimage", "tool", "runtime"]), Ok(all));
        for wrong in [&["--out"][..], &["--appimage", "tool"], &["more"]] {
            assert_eq!(read(wrong), Err(USAGE.to_string()));
        }
    }

    #[test]
    fn the_second_name_of_a_file_is_the_same_for_every_version() {
        assert_eq!(always_named(&format!("ecadcraft-{VERSION}-windows-x64-portable.zip")), "ecadcraft-windows-x64-portable.zip");
        assert_eq!(three_numbers("0.6.1-dev"), "0.6.1");
    }

    #[test]
    fn a_package_asks_for_the_newest_c_library_its_programs_name() {
        assert_eq!(newest_glibc(b"..GLIBC_2.9\0GLIBC_2.35\0GLIBC_2.17\0GLIBC_PRIVATE\0"), (2, 35));
        assert_eq!(newest_glibc(b"none"), (2, 0));
    }
}
