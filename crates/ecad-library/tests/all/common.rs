//! Libraries in memory, and what is found in them as lines.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::Path;
use std::sync::LazyLock;

use ecad_library::file::{LibraryFile, build};
use ecad_library::findings::Weight;
use ecad_library::source::{Entry, Folder, Opened, What, read};
use ecad_library::{With, check};

/// A folder kept in memory, which counts what is asked of it.
#[derive(Debug, Default, Clone)]
pub(crate) struct Memory {
    pub(crate) files: BTreeMap<String, Vec<u8>>,
    pub(crate) links: BTreeSet<String>,
    /// Sizes that are not those of the files.
    pub(crate) said: BTreeMap<String, u64>,
    pub(crate) lists: Cell<usize>,
    pub(crate) reads: Cell<usize>,
    pub(crate) bytes: Cell<usize>,
}

impl Memory {
    pub(crate) fn with(mut self, file: &str, text: &str) -> Memory {
        self.files.insert(file.into(), text.as_bytes().to_vec());
        self
    }
}

impl Folder for Memory {
    fn list(&self, folder: &str) -> io::Result<Vec<Entry>> {
        self.lists.set(self.lists.get() + 1);
        let top = if folder.is_empty() { String::new() } else { format!("{folder}/") };
        let mut out = BTreeMap::new();
        for (path, bytes) in &self.files {
            let Some(rest) = path.strip_prefix(&top) else { continue };
            let (name, is) = match rest.split_once('/') {
                Some((name, _)) => (name, What::Folder),
                None if self.links.contains(path) => (rest, What::Link),
                None => (rest, What::File(self.said.get(path).copied().unwrap_or(bytes.len() as u64))),
            };
            out.insert(name.to_string(), is);
        }
        Ok(out.into_iter().map(|(name, is)| Entry { name, is }).collect())
    }

    fn read(&self, file: &str, most: u64) -> io::Result<Vec<u8>> {
        let bytes = self.files.get(file).ok_or(io::ErrorKind::NotFound)?;
        let read: Vec<u8> = bytes.iter().copied().take(usize::try_from(most).unwrap()).collect();
        self.reads.set(self.reads.get() + 1);
        self.bytes.set(self.bytes.get() + read.len());
        Ok(read)
    }
}

/// The files of a folder of the repository.
pub(crate) fn disk(root: &Path) -> Memory {
    fn into(dir: &Path, under: &str, out: &mut Memory) {
        for e in std::fs::read_dir(dir).unwrap().map(Result::unwrap) {
            let path = format!("{under}{}", e.file_name().to_str().unwrap());
            if e.file_type().unwrap().is_dir() {
                into(&e.path(), &format!("{path}/"), out);
            } else {
                out.files.insert(path, std::fs::read(e.path()).unwrap());
            }
        }
    }
    let mut out = Memory::default();
    into(root, "", &mut out);
    out
}

/// The made-up library of the tests.
pub(crate) fn example() -> Memory {
    disk(&Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("example"))
}

pub(crate) const PARTS: &str = "[source]\nfrom = \"Made up\"\n";

/// The header of a made-up library: its ID is `id` over and over.
pub(crate) fn header(id: char, more: &str) -> String {
    let id = id.to_string().repeat(32);
    format!("format = 1\nid = \"{id}\"\nshort = \"made_up\"\nname = \"Made up\"\nversion = \"1.0\"\nlicence = \"CC0-1.0\"\n{more}")
}

/// A library of parts with nothing in it.
pub(crate) fn empty() -> Memory {
    Memory::default().with("library.toml", &header('a', PARTS))
}

/// A symbol with the terminals `points`.
pub(crate) fn symbol(key: &str, number: u32, points: &[&str], more: &str) -> String {
    let points: Vec<String> = points.iter().map(|p| format!("{{ key = \"{p}\", at = [0, 5] }}")).collect();
    format!(
        "format = 1\nkey = \"{key}\"\nnumber = {number}\nversion = 1\nname = \"Made up\"\ngroup = \"other\"\njoins = \"device\"\n{more}\n\
         terminals = [{}]\ndrawing = [{{ line = [0, 0, 0, 5] }}]\n",
        points.join(", ")
    )
}

/// The findings as lines, each after its weight.
pub(crate) fn lines(l: &Opened) -> Vec<String> {
    let word = |w| match w {
        Weight::Refused => "refused",
        Weight::NoStandard => "no standard",
        Weight::LeftOut => "left out",
        Weight::Note => "note",
    };
    l.findings.kept().iter().map(|f| format!("{}: {f}", word(f.weight))).collect()
}

/// ISO and the base it stands on, as a program has them inside.
pub(crate) fn built_in() -> &'static [LibraryFile] {
    static OPEN: LazyLock<Vec<LibraryFile>> = LazyLock::new(|| {
        let dir = tempfile::tempdir().unwrap();
        let one = |folder: Memory, file: &str| {
            let path = dir.path().join(file);
            build(&folder, &read(&folder), &path, "a test").unwrap();
            LibraryFile::in_program(std::fs::read(&path).unwrap().leak()).unwrap()
        };
        vec![one(iso(), "iso.ecadlib"), one(base(), "base.ecadlib")]
    });
    &OPEN
}

/// The source folder of ISO.
pub(crate) fn iso() -> Memory {
    disk(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../library/iso"))
}

/// The source folder of the base.
pub(crate) fn base() -> Memory {
    disk(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../library/base"))
}

/// The libraries read and checked together, with a built-in one beside them.
pub(crate) fn checked(folders: &[&Memory], with: &With) -> Vec<Opened> {
    let mut read: Vec<Opened> = folders.iter().map(|f| read(*f)).collect();
    check(&mut read, &With { built_in: built_in(), ..*with });
    read
}

/// What is found in one library alone.
pub(crate) fn found(folder: &Memory) -> Vec<String> {
    checked(&[folder], &With::default()).iter().flat_map(lines).collect()
}
