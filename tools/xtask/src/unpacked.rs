//! What is inside a packed file: its streams as they were before they were compressed.
//!
//! In compressed bytes any short word turns up by chance, and a name that is really in there can't be read. So a file people download is
//! read as what comes out of it: the archives of a `.tar.gz` and a `.deb`, which name the owners and the paths, and the files of the others
//! with their paths.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::package::{files_in, fresh, said};

/// The name of one file in a `.deb` is in a line of this length before it.
const AR_LINE: usize = 60;
/// How a `.deb` starts.
const AR_MARK: usize = 8;
/// How the end of a zip starts, where its list of files is told.
const ZIP_END: &[u8] = b"PK\x05\x06";
/// The bytes before the name of a file in a `.gz`, and the longest name looked at.
const GZ_START: usize = 10;
const GZ_NAMED: usize = 256;

/// One thing that is read: what it is, for a message, and its bytes.
pub(crate) type Stream = (String, Vec<u8>);

/// Give `each` every stream inside `file`, unpacked in `work` where it has to be.
pub(crate) fn each_inside(file: &Path, work: &Path, each: &mut dyn FnMut(Stream) -> Result<(), String>) -> Result<(), String> {
    let name = file.file_name().and_then(|n| n.to_str()).ok_or_else(|| said(file, &"no name"))?;
    let bytes = || std::fs::read(file).map_err(|e| said(file, &e));
    if name.ends_with(".tar.gz") {
        each(("its start".into(), gz_start(&bytes()?).to_vec()))?;
        each(("its archive".into(), output(Command::new("gzip").arg("-dc").arg(file))?))
    } else if name.ends_with(".deb") {
        each(("its list of parts".into(), ar_lines(&bytes()?).ok_or_else(|| said(file, &"is no .deb"))?))?;
        for part in ["--ctrl-tarfile", "--fsys-tarfile"] {
            each((part.trim_start_matches('-').into(), output(Command::new("dpkg-deb").arg(part).arg(file))?))?;
        }
        Ok(())
    } else if name.ends_with(".AppImage") {
        // The loader in front is a program as any other; it says itself where it ends, and takes out what stands after it.
        let end = output(Command::new(file).arg("--appimage-offset"))?;
        let end: usize = String::from_utf8_lossy(&end).trim().parse().map_err(|e| said(file, &e))?;
        each(("its loader".into(), bytes()?.get(..end).ok_or_else(|| said(file, &"ends in its loader"))?.to_vec()))?;
        fresh(work)?;
        output(Command::new(file).arg("--appimage-extract").current_dir(work))?;
        each_file(work, each)
    } else if name.ends_with(".zip") {
        each(("its list of files".into(), zip_list(&bytes()?).ok_or_else(|| said(file, &"is no zip"))?.to_vec()))?;
        fresh(work)?;
        output(Command::new(windows_own("tar.exe")?).arg("-xf").arg(file).arg("-C").arg(work))?;
        each_file(work, each)
    } else if name.ends_with(".msi") {
        fresh(work)?;
        if let Err(why) = unpack_installer(file, work) {
            println!("package: {} is read as it is, packed: {why}", file.display());
            return each(("packed".into(), bytes()?));
        }
        each_file(work, each)
    } else {
        each(("it".into(), bytes()?))
    }
}

/// Every file in `folder`, with its path there.
fn each_file(folder: &Path, each: &mut dyn FnMut(Stream) -> Result<(), String>) -> Result<(), String> {
    let files = files_in(folder)?;
    if files.is_empty() {
        return Err(said(folder, &"nothing came out of the packed file"));
    }
    for file in files {
        let path = file.strip_prefix(folder).unwrap_or(&file).display().to_string();
        // A link is read as where it points to.
        let bytes = match std::fs::read_link(&file) {
            Ok(to) => to.display().to_string().into_bytes(),
            Err(_) => std::fs::read(&file).map_err(|e| said(&file, &e))?,
        };
        each((format!("the path {path}"), path.clone().into_bytes()))?;
        each((path, bytes))?;
    }
    Ok(())
}

/// What `command` writes, an error when it fails.
fn output(command: &mut Command) -> Result<Vec<u8>, String> {
    let done = command.output().map_err(|e| format!("{}: {e}", command.get_program().to_string_lossy()))?;
    let what = || format!("{}: {}", command.get_program().to_string_lossy(), String::from_utf8_lossy(&done.stderr).trim());
    if done.status.success() { Ok(done.stdout) } else { Err(what()) }
}

/// A program of Windows itself; another of the same name may come before it on the path.
pub(crate) fn windows_own(program: &str) -> Result<PathBuf, String> {
    let system = std::env::var_os("SystemRoot").ok_or("Windows does not say where it is (SystemRoot)")?;
    Ok(Path::new(&system).join("System32").join(program))
}

/// Have Windows write what the installer `file` holds to `work`, with the installer itself without its packed files. Nothing is installed.
#[cfg(windows)]
fn unpack_installer(file: &Path, work: &Path) -> Result<(), String> {
    use std::os::windows::process::CommandExt as _;
    // Its own way of quoting: the value of a property, not the whole argument.
    let asked = format!("/a \"{}\" /qn TARGETDIR=\"{}\"", file.display(), work.display());
    output(Command::new(windows_own("msiexec.exe")?).raw_arg(asked)).map(drop)
}

/// An installer is made, and so read back, in Windows alone.
#[cfg(not(windows))]
fn unpack_installer(file: &Path, _: &Path) -> Result<(), String> {
    Err(said(file, &"only Windows reads an installer back"))
}

/// The start of a `.gz`, with the name of a file where it gives one.
fn gz_start(bytes: &[u8]) -> &[u8] {
    let named = bytes.get(3).is_some_and(|flags| flags & 0b1_1100 != 0);
    &bytes[..bytes.len().min(if named { GZ_START + GZ_NAMED } else { GZ_START })]
}

/// The lines that name the parts of a `.deb`, with their owners.
fn ar_lines(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut lines = Vec::new();
    let mut at = AR_MARK;
    while at < bytes.len() {
        let line = bytes.get(at..at + AR_LINE)?;
        lines.extend_from_slice(line);
        let size: usize = std::str::from_utf8(&line[48..58]).ok()?.trim().parse().ok()?;
        at += AR_LINE + size + size % 2;
    }
    Some(lines)
}

/// The list at the end of a zip: paths, what is noted of each file, and the remark on the whole.
fn zip_list(bytes: &[u8]) -> Option<&[u8]> {
    let end = bytes.windows(ZIP_END.len()).rposition(|w| w == ZIP_END)?;
    let start = u32::from_le_bytes(bytes.get(end + 16..end + 20)?.try_into().ok()?);
    bytes.get(usize::try_from(start).ok()?..)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_of_a_zip_is_found_from_its_end() {
        let mut zip = b"packed bytes".to_vec();
        zip.extend_from_slice(b"PK\x01\x02 a/file.txt");
        zip.extend_from_slice(ZIP_END);
        zip.extend_from_slice(&[0; 12]);
        zip.extend_from_slice(&12u32.to_le_bytes());
        zip.extend_from_slice(b"\0\0");
        assert!(zip_list(&zip).unwrap().starts_with(b"PK\x01\x02 a/file.txt"));
        assert_eq!(zip_list(b"no zip"), None);
    }

    #[test]
    fn the_start_of_a_gz_has_its_name_where_there_is_one() {
        let bytes = |flags: u8| [&[0x1f, 0x8b, 8, flags, 0, 0, 0, 0, 0, 3][..], b"desk7.tar\0packed"].concat();
        assert_eq!(gz_start(&bytes(0)).len(), GZ_START);
        assert!(gz_start(&bytes(8)).ends_with(b"desk7.tar\0packed"));
    }
}
