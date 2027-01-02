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
    /// The ID of the library it stands on, so that it can be a standard; blank for one that is only picked from.
    pub stands_on: &'static str,
    /// It has a symbol of its own for every key of the program but these. `None`: only the symbols above and those in `files`.
    pub every_key_but: Option<&'static [&'static str]>,
    /// Other files of its folder, each with its text.
    pub files: Vec<(&'static str, String)>,
}

/// Values of a made-up standard beside ISO: every one that the base does not have, and each that can be is another than ISO's.
const NORTHERN: &str = "[values]
\"busbar.prefix\" = \"BB\"
\"cable.prefix\" = \"CB\"
\"line.thicknesses\" = \"0.2, 0.4, 0.6\"
\"page.sheet\" = \"A4\"
\"page.title_block.text_sizes\" = \"2, 3, 4\"
\"panel.enclosure.size\" = \"500x700x200\"
\"panel.placeholder\" = \"50x80\"
\"panel.trunking.sizes\" = \"30x30, 30x60\"
\"print.date_format\" = \"dmy\"
\"print.reference_style\" = \"page-column\"
\"rating.load_vd_limit\" = 3
\"rating.method\" = \"C\"
\"rating.vd_limit\" = 2
\"tags.dash\" = \"no\"
\"underlay.scales\" = \"1, 0.5, 0.2\"
\"wiring.colour_style\" = \"name\"
\"wiring.usual_colours\" = \"RD,BK\"
\"wiring.digits\" = 4

[fields.cable]
conductor_class = \"2\"
max_temperature = 90

[styles.text.tag]
height = 3
";

/// The ID of ISO.
pub const ON_ISO: &str = "0000ecad00185ea10000000000000001";
/// The ID of the base, which ISO stands on too.
pub const ON_BASE: &str = "0000ecad00185ea10000000000000002";
/// The ID of [`MadeUp::second_standard`].
pub const ON_SECOND: &str = "dddddddddddddddddddddddddddddddd";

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
            stands_on: "",
            every_key_but: None,
            files: Vec::new(),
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

/// A coil with the key `key` and the tag letter `letter`, a wider one than ISO's; `more` is what else it says at the top.
fn coil(key: &str, name: &str, number: usize, letter: &str, more: &str) -> String {
    format!(
        "format = 1\nkey = \"{key}\"\nnumber = {number}\nversion = 1\nname = \"{name}\"\nsearch = [\"gadget\"]\ngroup = \"actuators\"\n\
         letter = \"{letter}\"\njoins = \"device\"\n{more}part = \"head\"\ndevice = {{ switching = {{ operator = {{ coil = {{}} }} }} }}\n\
         terminals = [{{ key = \"A1\", at = [0, 5] }}, {{ key = \"A2\", at = [0, -5] }}]\n\
         drawing = [{{ shape = [[-5, -2.5], [5, -2.5], [5, 2.5], [-5, 2.5]] }}, {{ line = [0, 2.5, 0, 5] }}, {{ line = [0, -2.5, 0, -5] }}]\n"
    )
}

impl MadeUp {
    /// A made-up standard beside ISO: it stands on the base, and has a coil, sheets and sizes of its own, and every value that the base does
    /// not have.
    #[must_use]
    pub fn second_standard() -> MadeUp {
        let size = |of: &str, key: &str, field: &str, is: &str| format!("\n[styles.{of}.{key}]\n{field} = \"{is}\"\n");
        let sheets = [("sheet_a2", "A2"), ("sheet_a3", "A3"), ("sheet_a4", "A4")].map(|(key, is)| size("frame", key, "sheet", is));
        let metric = ["12", "16", "20", "25", "32", "40", "50", "63"].map(|n| size("gland", &format!("m{n}"), "size", &format!("M{n}")));
        let pg = ["7", "9", "11", "13.5", "16", "21", "29", "36", "42", "48"];
        let pg = pg.map(|n| size("gland", &format!("pg{}", n.replace('.', "_")), "size", &format!("PG{n}")));
        let values = format!("{NORTHERN}{}{}{}", sheets.concat(), metric.concat(), pg.concat());
        let coil = coil("coil", "Northern coil", 101, "CR", "");
        MadeUp {
            id: 'd',
            short: "north",
            name: "Northern Standard",
            version: "1.0",
            symbols: 2,
            stands_on: ON_BASE,
            files: vec![("defaults.toml", values), ("symbols/actuators/coil.toml", coil)],
            ..MadeUp::default()
        }
    }

    /// [`MadeUp::second_standard`] with a symbol of its own for every key of the program but `lacks`. They are ISO's under other names, but for its
    /// coil, its terminal, which is larger, and its open reference arrow, which is longer.
    #[must_use]
    pub fn whole_standard(lacks: &'static [&'static str]) -> MadeUp {
        MadeUp { symbols: 0, every_key_but: Some(lacks), ..MadeUp::second_standard() }
    }

    /// It without the values of `keys`, each a key of `[values]`.
    #[must_use]
    pub fn without(mut self, keys: &[&str]) -> MadeUp {
        for (_, text) in self.files.iter_mut().filter(|(at, _)| *at == "defaults.toml") {
            let stays = |line: &&str| !keys.iter().any(|k| line.starts_with(&format!("\"{k}\"")));
            *text = text.lines().filter(stays).map(|line| format!("{line}\n")).collect();
        }
        self
    }

    /// A made-up company's library on the library `stands_on`: a coil in the place of the one below, and values that it says otherwise.
    #[must_use]
    pub fn house(stands_on: &'static str) -> MadeUp {
        let values = "[values]\n\"wiring.digits\" = 5\n\"page.sheet\" = \"A2\"\n\n[styles.text.tag]\nheight = 4\n";
        let coil = coil("wide_coil", "House coil", 102, "KR", "replaces = \"coil\"\n");
        MadeUp {
            id: 'e',
            short: "house",
            name: "Example House Style",
            version: "2.0",
            symbols: 1,
            stands_on,
            files: vec![("defaults.toml", values.into()), ("symbols/actuators/wide_coil.toml", coil)],
            ..MadeUp::default()
        }
    }
}

/// Builds the source folder `folder` as the library file `file`.
///
/// # Errors
/// It can't be read or written, or something in it is refused.
pub fn built(folder: &Path, file: &Path) -> io::Result<()> {
    let files = ecad_library::disk::Disk::open(folder)?;
    let opened = ecad_library::source::read(&files);
    ecad_library::file::build(&files, &opened, file, "a test").map_err(|e| io::Error::other(e.to_string()))
}

/// The text of a library's source folder, kept in memory.
struct Files(Texts);

/// The text of each file, by its path in the folder.
type Texts = BTreeMap<String, String>;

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

/// Adds to `files` a symbol for every key of the program, each in the place of ISO's, but for the keys `lacks`.
fn every_key(lacks: &[&str], files: &mut Texts) -> io::Result<()> {
    let of = |text: Vec<u8>| String::from_utf8(text).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e));
    let iso = ecad_library::disk::Disk::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../library/iso"))?;
    for group in iso.list("symbols")? {
        for file in iso.list(&format!("symbols/{}", group.name))? {
            let at = format!("symbols/{}/{}", group.name, file.name);
            let key = file.name.trim_end_matches(".toml");
            if lacks.contains(&key) || files.contains_key(&at) {
                continue;
            }
            let text = of(iso.read(&at, u64::MAX)?)?.replacen("\nname = \"", "\nname = \"Northern ", 1);
            let text = match key {
                "terminal_block" => text
                    .replace("[0, 1]", "[0, 1.5]")
                    .replace("[1, 0]", "[1.5, 0]")
                    .replace("[0, -1]", "[0, -1.5]")
                    .replace("[-1, 0]", "[-1.5, 0]")
                    .replace("[0, 0, 1]", "[0, 0, 1.5]"),
                "continuation" => text.replace("0, -5]", "0, -7.5]").replace("-2.5]", "-5]"),
                _ => text,
            };
            files.insert(at, text);
        }
    }
    Ok(())
}

impl MadeUp {
    /// Writes it as the library file `file`, in place of one that is there.
    ///
    /// # Errors
    /// It can't be written.
    pub fn write(&self, file: &Path) -> io::Result<()> {
        let id = self.id.to_string().repeat(32);
        let stands_on = if self.stands_on.is_empty() { String::new() } else { format!("stands_on = \"{}\"\n", self.stands_on) };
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
        if self.parts > 0 {
            let rows = (0..self.parts).map(|n| format!("{},EX-{n},Example relay,switching.coil\n", self.name));
            let table = format!("manufacturer,manufacturer_part_no,description,device_type\n{}", rows.collect::<String>());
            files.insert("parts/example.csv".into(), table);
        }
        files.extend(self.files.iter().map(|(at, text)| ((*at).to_string(), text.clone())));
        if let Some(lacks) = self.every_key_but {
            every_key(lacks, &mut files)?;
        }
        if disk::exists(file) {
            disk::remove_file(file)?;
        }
        let files = Files(files);
        let opened = ecad_library::source::read(&files);
        ecad_library::file::build(&files, &opened, file, "a test").map_err(|e| io::Error::other(e.to_string()))
    }
}
