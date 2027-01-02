//! The libraries that go in what people download, from a folder with a list and the files it names.
//!
//! The list ([`LIST`]) has a line for each: its name as the installer shows it, the group it stands under, its file, its version and the
//! SHA-256 of the file. A new library is a line there and a file beside it, and no code. Packing stops when a file is another than the line
//! says, or when the library itself says that it may not be passed on. ISO is in the program and has no line.
//!
//! For the installer of Windows the lines become the parts a person ticks ([`Packed::write_choices`]), which
//! `packaging/windows/ecadcraft.wxs` takes in.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// The list, in the folder with the files.
const LIST: &str = "libraries.json";
const FORMAT: &str = "ecad-packed-libraries/1";
/// The folder of the libraries beside the programs, as `ecad_engine::libraries` looks for it.
pub(crate) const FOLDER: &str = "libraries";
/// What tells the program that they are offered only when somebody turns them on, as it reads it there.
const INSTALLED: &str = "installed.json";
const OFF_AT_FIRST: &str = "{ \"format\": \"ecad-installed-libraries/1\", \"offered\": false }\n";
/// How many lines fit under each heading of the installer's page.
const LINES: usize = 7;
/// Where the first line stands, how far apart they are, and where each group's column starts, in the units of Windows' dialogs.
const TOP: usize = 112;
const APART: usize = 15;
const COLUMNS: [usize; 2] = [20, 195];

/// The heading a library stands under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Group {
    Library,
    Manufacturer,
}

/// A line of the list.
#[derive(Debug, PartialEq)]
struct Line {
    name: String,
    group: Group,
    file: String,
    version: String,
    sha256: String,
}

impl Line {
    /// What the installer knows it by, and a command line names it by (`ADDLOCAL=us`): the name of its file.
    fn id(&self) -> &str {
        self.file.split('.').next().unwrap_or_default()
    }

    /// The installer's word for its tick.
    fn tick(&self) -> String {
        format!("PICK_{}", self.id().to_ascii_uppercase())
    }
}

/// What is packed.
#[derive(Debug)]
pub(crate) struct Packed {
    from: PathBuf,
    lines: Vec<Line>,
}

impl Packed {
    /// Reads the list in `folder`, and checks every file it names. `ecad_mcp` is the program that reads a library.
    ///
    /// # Errors
    /// The list does not read, or a file is not the one it says or may not be passed on.
    pub(crate) fn read(folder: &Path, ecad_mcp: &Path, work: &Path) -> Result<Self, String> {
        let list = folder.join(LIST);
        let text = std::fs::read_to_string(&list).map_err(|e| format!("{}: {e}", list.display()))?;
        let lines = lines(&text).map_err(|e| format!("{}: {e}", list.display()))?;
        for line in &lines {
            let file = folder.join(&line.file);
            let is = crate::sha256(&file)?;
            if is != line.sha256 {
                return Err(format!("{}: the SHA-256 of {} is {is}, not what the list says", list.display(), line.file));
            }
            let text = work.join(line.id());
            let said =
                Command::new(ecad_mcp).arg("--write-library").arg(&file).arg(&text).output().map_err(|e| format!("{}: {e}", ecad_mcp.display()))?;
            if !said.status.success() {
                return Err(format!("{} is not a whole library: {}", line.file, String::from_utf8_lossy(&said.stderr).trim()));
            }
            let header = text.join("library.toml");
            let header = std::fs::read_to_string(&header).map_err(|e| format!("{}: {e}", header.display()))?;
            if may_go(line, &header)?.is_none() {
                println!("package: {} does not say whether it may be passed on (`may_be_shared`)", line.file);
            }
        }
        Ok(Self { from: folder.to_path_buf(), lines })
    }

    /// Puts the files in `to`, and `INSTALLED`, by which the program offers none of them until somebody turns it on. Nothing when there are none.
    pub(crate) fn put(&self, to: &Path) -> Result<(), String> {
        for line in &self.lines {
            crate::package::copy(&self.from.join(&line.file), &to.join(&line.file))?;
        }
        if self.lines.is_empty() { Ok(()) } else { crate::package::write(&to.join(INSTALLED), OFF_AT_FIRST) }
    }

    /// Writes what the installer's source takes in to the folder `to`: the parts that can be installed (`parts.wxi`), their ticks on the page
    /// (`ticks.wxi`), what a tick does (`picks.wxi`), and what ticks those that are installed already (`installed.wxi`). Without `pages` the
    /// file goes along by which none is offered at first.
    ///
    /// # Errors
    /// More under a heading than fit on the page, or a file that can't be written.
    pub(crate) fn write_choices(&self, to: &Path, pages: bool) -> Result<(), String> {
        let (mut parts, mut ticks, mut picks, mut installed) = (String::new(), String::new(), String::new(), String::new());
        if !pages && !self.lines.is_empty() {
            parts += &format!(
                "  <Component Id=\"OffAtFirst\" Directory=\"LIBRARIES\">\n    \
                 <File Id=\"OffAtFirstFile\" Source=\"$(var.BinDir)\\{FOLDER}\\{INSTALLED}\" KeyPath=\"yes\" />\n  </Component>\n"
            );
        }
        for (group, heading, x) in [(Group::Library, "Libraries", COLUMNS[0]), (Group::Manufacturer, "Manufacturers", COLUMNS[1])] {
            let of_group: Vec<&Line> = self.lines.iter().filter(|l| l.group == group).collect();
            // ISO has the first line of its group.
            let iso = usize::from(group == Group::Library);
            if of_group.len() + iso > LINES {
                return Err(format!("the installer's page has room for {} under {heading}, and the list has {}", LINES - iso, of_group.len()));
            }
            if of_group.len() + iso > 0 {
                let y = TOP - APART;
                ticks += &format!(
                    "  <Control Id=\"{heading}\" Type=\"Text\" X=\"{x}\" Y=\"{y}\" Width=\"150\" Height=\"12\" Text=\"{{\\Strong}}{heading}\" />\n"
                );
            }
            for (n, line) in of_group.iter().enumerate() {
                let (id, tick, name, y) = (line.id(), line.tick(), xml(&format!("{} {}", line.name, line.version)), TOP + (n + iso) * APART);
                let (title, file) = (xml(&line.name), xml(&line.file));
                parts += &format!(
                    "  <Feature Id=\"{id}\" Title=\"{title}\" Level=\"$(var.Ticked)\" AllowAdvertise=\"no\" InstallDefault=\"local\">\n    \
                     <Component Id=\"Library_{id}\" Directory=\"LIBRARIES\">\n      \
                     <File Id=\"LibraryFile_{id}\" Source=\"$(var.BinDir)\\{FOLDER}\\{file}\" KeyPath=\"yes\" />\n    </Component>\n  </Feature>\n"
                );
                ticks += &format!(
                    "  <Control Id=\"Tick_{id}\" Type=\"CheckBox\" X=\"{x}\" Y=\"{y}\" Width=\"150\" Height=\"12\" Property=\"{tick}\" CheckBoxValue=\"1\" Text=\"{name}\" />\n"
                );
                picks += &format!(
                    "  <Publish Event=\"AddLocal\" Value=\"{id}\" Condition=\"{tick}\" />\n  \
                     <Publish Event=\"Remove\" Value=\"{id}\" Condition=\"NOT {tick} AND (!{id}=3 OR &amp;{id}=3)\" />\n"
                );
                installed += &format!(
                    "  <SetProperty Id=\"{tick}\" Value=\"1\" After=\"MigrateFeatureStates\" Sequence=\"ui\" Condition=\"&amp;{id}=3 OR (!{id}=3 AND NOT &amp;{id}=2)\" />\n"
                );
            }
        }
        for (name, text) in [("parts", parts), ("ticks", ticks), ("picks", picks), ("installed", installed)] {
            let text = format!("<Include xmlns=\"http://wixtoolset.org/schemas/v4/wxs\">\n{text}</Include>\n");
            crate::package::write(&to.join(format!("{name}.wxi")), &text)?;
        }
        Ok(())
    }
}

fn lines(text: &str) -> Result<Vec<Line>, String> {
    let list: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    if list["format"].as_str() != Some(FORMAT) {
        return Err(format!("its format is not {FORMAT}"));
    }
    let mut out: Vec<Line> = Vec::new();
    for (n, l) in list["libraries"].as_array().ok_or("no list of libraries")?.iter().enumerate() {
        let word = |key: &str| {
            let word = l[key].as_str().map(str::trim).filter(|w| !w.is_empty());
            word.map(str::to_string).ok_or_else(|| format!("line {} has no {key}", n + 1))
        };
        let group = match word("group")?.as_str() {
            "library" => Group::Library,
            "manufacturer" => Group::Manufacturer,
            other => return Err(format!("line {}: the group is library or manufacturer, not {other}", n + 1)),
        };
        let line = Line { name: word("name")?, group, file: word("file")?, version: word("version")?, sha256: word("sha256")?.to_ascii_lowercase() };
        // The installer's own words allow no other signs, and no more than 38 of them.
        let plain = |id: &str| {
            id.len() <= 30 && id.starts_with(|c: char| c.is_ascii_lowercase()) && id.chars().all(|c| matches!(c, 'a'..='z' | '0'..='9' | '_'))
        };
        if line.file != format!("{}.ecadlib", line.id()) || !plain(line.id()) {
            return Err(format!("{}: the file is named in small letters, digits and _, and ends in .ecadlib", line.file));
        }
        if out.iter().any(|o| o.file == line.file) {
            return Err(format!("{} is there twice", line.file));
        }
        out.push(line);
    }
    Ok(out)
}

/// Whether the library with this `header` may be passed on, as far as it says.
///
/// # Errors
/// It may not, or it has another version than its `line` says.
fn may_go(line: &Line, header: &str) -> Result<Option<bool>, String> {
    // The program writes a header in one form: a word, an equals sign and the value in quotes.
    let said =
        |key: &str| header.lines().find_map(|l| l.strip_prefix(key)?.trim_start().strip_prefix('=')?.trim().trim_matches('"').to_string().into());
    let version: Option<String> = said("version");
    if version.as_deref() != Some(&line.version) {
        return Err(format!("{} has the version {}, and the list says {}", line.file, version.unwrap_or_default(), line.version));
    }
    match said("may_be_shared").as_deref() {
        Some("no") => Err(format!("{} says that it may not be passed on (`may_be_shared = \"no\"`), so it is not packed", line.file)),
        Some("yes") => Ok(Some(true)),
        _ => Ok(None),
    }
}

/// `text` inside an attribute of XML, where the installer would also read `[` and `&` as its own signs.
fn xml(text: &str) -> String {
    let signs = [("&", "&amp;&amp;"), ("<", "&lt;"), (">", "&gt;"), ("\"", "&quot;"), ("[", "("), ("]", ")")];
    signs.iter().fold(text.to_string(), |t, (sign, written)| t.replace(sign, written))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(lines: &str) -> String {
        format!(r#"{{"format": "{FORMAT}", "libraries": [{lines}]}}"#)
    }

    fn line(name: &str, group: &str, file: &str) -> String {
        format!(r#"{{"name": "{name}", "group": "{group}", "file": "{file}", "version": "1.2", "sha256": "AB"}}"#)
    }

    #[test]
    fn a_line_says_all_of_its_library_or_is_refused() {
        let all = list(&[line("US", "library", "us.ecadlib"), line("Example Works", "manufacturer", "example.ecadlib")].join(","));
        let read = lines(&all).unwrap();
        assert_eq!((read[0].id(), read[0].tick().as_str(), read[1].group, read[0].sha256.as_str()), ("us", "PICK_US", Group::Manufacturer, "ab"));
        for wrong in [
            line("US", "other", "us.ecadlib"),
            line("", "library", "us.ecadlib"),
            line("US", "library", "../us.ecadlib"),
            line("US", "library", "US works.ecadlib"),
            line("US", "library", "us.zip"),
            [line("US", "library", "us.ecadlib"), line("US 2", "library", "us.ecadlib")].join(","),
        ] {
            assert!(lines(&list(&wrong)).is_err(), "{wrong}");
        }
        assert!(lines("{}").is_err());
    }

    #[test]
    fn a_library_that_may_not_be_passed_on_or_of_another_version_is_not_packed() {
        let line = &lines(&list(&line("US", "library", "us.ecadlib"))).unwrap()[0];
        let header = |version: &str, more: &str| format!("format = 1\nversion = \"{version}\"\n\n[source]\n{more}");
        assert_eq!(may_go(line, &header("1.2", "may_be_shared = \"yes\"\n")), Ok(Some(true)));
        assert_eq!(may_go(line, &header("1.2", "")), Ok(None));
        assert!(may_go(line, &header("1.2", "may_be_shared = \"no\"\n")).unwrap_err().contains("may not be passed on"));
        assert!(may_go(line, &header("1.3", "")).is_err());
    }

    /// The list in the checkout, which the installer and the packages of a release are made from.
    #[test]
    fn our_own_list_reads() {
        let folder = crate::ecad_root().unwrap().join("packaging").join("libraries");
        let text = std::fs::read_to_string(folder.join(LIST)).unwrap();
        for line in lines(&text).unwrap() {
            assert!(folder.join(&line.file).is_file(), "{}", line.file);
        }
    }

    #[test]
    fn the_installer_has_a_tick_for_each_library_and_no_heading_over_nothing() {
        let dir = tempfile::Builder::new().prefix("ecad-xtask-choices-").tempdir().unwrap();
        let written = |list: &str, pages: bool| {
            Packed { from: PathBuf::new(), lines: lines(list).unwrap() }.write_choices(dir.path(), pages)?;
            let read = |name: &str| std::fs::read_to_string(dir.path().join(name)).unwrap();
            Ok::<_, String>([read("parts.wxi"), read("ticks.wxi"), read("picks.wxi"), read("installed.wxi")])
        };
        let [parts, ticks, ..] = written(&list(""), true).unwrap();
        assert!(!parts.contains("Feature") && ticks.contains("\"Libraries\"") && !ticks.contains("Manufacturers"), "{ticks}");
        let both = list(&[line("US", "library", "us.ecadlib"), line("A & B", "manufacturer", "a_b.ecadlib")].join(","));
        let [parts, ticks, picks, installed] = written(&both, true).unwrap();
        assert!(!parts.contains(INSTALLED) && written(&both, false).unwrap()[0].contains(INSTALLED));
        for id in ["us", "a_b"] {
            assert!(parts.contains(&format!("<Feature Id=\"{id}\"")) && ticks.contains(&format!("\"Tick_{id}\"")));
            assert!(picks.contains(&format!("Value=\"{id}\"")) && installed.contains(&format!("&amp;{id}=3")));
        }
        assert!(ticks.contains("Manufacturers") && ticks.contains("A &amp;&amp; B 1.2"));
        let many: Vec<String> = (0..LINES).map(|n| line("US", "library", &format!("us{n}.ecadlib"))).collect();
        assert!(written(&list(&many.join(",")), true).unwrap_err().contains("room for"));
    }
}
