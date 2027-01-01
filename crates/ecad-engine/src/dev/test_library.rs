//! Made-up library files for tests, behind the `test-support` cargo feature; never in a release or the desktop app.

use std::collections::BTreeMap;
use std::io;
use std::path::Path;

use ecad_library::source::{Entry, Folder, What};
use ecad_store::disk;

/// A made-up library to write as a file.
#[derive(Debug, Clone)]
pub struct MadeUp {
    /// The digit its ID is made of.
    pub id: char,
    pub short: &'static str,
    pub name: &'static str,
    pub version: &'static str,
    pub symbols: usize,
    pub parts: usize,
    /// Two symbols with one number, which the check leaves out.
    pub faults: bool,
    /// It stands on ISO, so that it can be a standard.
    pub stands_on_iso: bool,
    /// The text of its title block, `title_blocks/works.toml`.
    pub title_block: Option<&'static str>,
}

impl Default for MadeUp {
    fn default() -> Self {
        MadeUp {
            id: 'a',
            short: "example",
            name: "Example Works",
            version: "1.4",
            symbols: 3,
            parts: 0,
            faults: false,
            stands_on_iso: false,
            title_block: None,
        }
    }
}

/// Symbol `n` of a made-up library: `part_<n>`, called `Example part <n>`, with two points.
fn symbol(n: usize, number: usize) -> String {
    format!(
        "format = 1\nkey = \"part_{n}\"\nnumber = {number}\nversion = 1\nname = \"Example part {n}\"\nsearch = [\"gadget\"]\ngroup = \"actuators\"\n\
         letter = \"M\"\njoins = \"device\"\ndevice = {{ load = {{}} }}\n\
         terminals = [{{ key = \"L\", at = [0, 5] }}, {{ key = \"N\", at = [0, -5] }}]\n\
         drawing = [{{ shape = [[-2.5, -2.5], [2.5, -2.5], [2.5, 2.5], [-2.5, 2.5]] }}, {{ line = [0, 2.5, 0, 5] }}, {{ line = [0, -2.5, 0, -5] }}]\n"
    )
}

/// The text of a library's source folder, kept in memory.
struct Files(BTreeMap<String, String>);

impl Folder for Files {
    fn list(&self, folder: &str) -> io::Result<Vec<Entry>> {
        let top = if folder.is_empty() { String::new() } else { format!("{folder}/") };
        let inside = self.0.iter().filter_map(|(path, text)| Some((path.strip_prefix(&top)?, text)));
        let all: BTreeMap<&str, What> =
            inside.map(|(rest, text)| rest.split_once('/').map_or((rest, What::File(text.len() as u64)), |(name, _)| (name, What::Folder))).collect();
        Ok(all.into_iter().map(|(name, is)| Entry { name: name.to_string(), is }).collect())
    }

    fn read(&self, file: &str, most: u64) -> io::Result<Vec<u8>> {
        let text = self.0.get(file).ok_or(io::ErrorKind::NotFound)?;
        Ok(text.bytes().take(usize::try_from(most).unwrap_or(usize::MAX)).collect())
    }
}

impl MadeUp {
    /// Writes it as the library file `file`, in place of one that is there.
    ///
    /// # Errors
    /// It can't be written.
    pub fn write(&self, file: &Path) -> io::Result<()> {
        let id = self.id.to_string().repeat(32);
        let stands_on = if self.stands_on_iso { "stands_on = \"0000ecad00185ea10000000000000001\"\n" } else { "" };
        let header = format!(
            "format = 1\nid = \"{id}\"\nshort = \"{}\"\nname = \"{}\"\nversion = \"{}\"\nmade_by = \"{}\"\nlanguage = \"english\"\n{stands_on}\
             licence = \"CC0-1.0\"\n\n[source]\nfrom = \"Made up\"\nmay_be_shared = \"yes\"\n",
            self.short, self.name, self.version, self.name
        );
        let mut files = BTreeMap::from([("library.toml".to_string(), header)]);
        let twice: &[usize] = if self.faults { &[900_001, 900_002] } else { &[] };
        for (n, number) in (1..=self.symbols).map(|n| (n, n)).chain(twice.iter().map(|n| (*n, 900_001))) {
            files.insert(format!("symbols/actuators/part_{n}.toml"), symbol(n, number));
        }
        if let Some(text) = self.title_block {
            files.insert("title_blocks/works.toml".into(), text.into());
        }
        if self.parts > 0 {
            let rows = (0..self.parts).map(|n| format!("{},EX-{n},Example relay,switching.coil\n", self.name));
            let table = format!("manufacturer,manufacturer_part_no,description,device_type\n{}", rows.collect::<String>());
            files.insert("parts/example.csv".into(), table);
        }
        if disk::exists(file) {
            disk::remove_file(file)?;
        }
        let files = Files(files);
        let opened = ecad_library::source::read(&files);
        ecad_library::file::build(&files, &opened, file, "a test").map_err(|e| io::Error::other(e.to_string()))
    }
}
