//! The libraries of the program checked with what each default value may be.

use std::io;
use std::path::Path;

use ecad_drawing_style::REGISTRY;
use ecad_library::disk::Disk;
use ecad_library::source::{Entry, Folder, read};
use ecad_library::{With, check};

/// A source folder with one text in one of its files written otherwise.
struct Changed {
    folder: Disk,
    file: &'static str,
    from: &'static str,
    to: &'static str,
}

impl Folder for Changed {
    fn list(&self, folder: &str) -> io::Result<Vec<Entry>> {
        self.folder.list(folder)
    }

    fn read(&self, file: &str, most: u64) -> io::Result<Vec<u8>> {
        let bytes = self.folder.read(file, most)?;
        if file != self.file {
            return Ok(bytes);
        }
        let text = String::from_utf8(bytes).unwrap();
        assert_eq!(text.matches(self.from).count(), 1, "`{}` stands once in {file}", self.from);
        Ok(text.replace(self.from, self.to).into_bytes())
    }
}

/// What the checker finds in ISO and the base, with `from` written as `to` in the file `path`, such as `base/defaults.toml`.
fn found(path: &'static str, from: &'static str, to: &'static str) -> Vec<String> {
    let (library, file) = path.split_once('/').unwrap();
    let mut both = ["iso", "base"].map(|name| {
        let folder = Disk::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../library").join(name)).unwrap();
        read(&Changed { folder, file: if name == library { file } else { "" }, from, to })
    });
    check(&mut both, &With { registry: Some(&REGISTRY), ..With::default() });
    ["iso", "base"].iter().zip(&both).flat_map(|(name, l)| l.findings.kept().iter().map(move |f| format!("{name}/{f}"))).collect()
}

/// The place a text has in a file of the base.
fn line(file: &str, text: &str) -> usize {
    let all = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../library").join(file)).unwrap();
    all.lines().position(|l| l.contains(text)).unwrap() + 1
}

#[test]
fn nothing_is_wrong_in_the_libraries_of_the_program() {
    assert_eq!(found("base/library.toml", "Base", "Base"), Vec::<String>::new());
}

/// Each fault is named with its file and its line, or its row.
#[test]
fn a_wrong_value_and_a_wrong_terminal_type_are_named() {
    let at = |text| format!("base/defaults.toml, line {}: ", line("base/defaults.toml", text));
    let range = found("base/defaults.toml", "\"bom.saw_cut\" = 0", "\"bom.saw_cut\" = -4");
    assert_eq!(range.len(), 2, "its value is out of range, and so there is none: {range:?}");
    assert!(range.iter().any(|f| f.starts_with(&at("bom.saw_cut")) && f.contains("out of range")), "{range:?}");

    let unknown = found("base/defaults.toml", "\"plc.slots\" = 32", "\"plc.slots\" = 32\n\"plc.slotz\" = 32");
    assert!(matches!(unknown.as_slice(), [one] if one.contains("`plc.slotz` is not a value that is known")), "{unknown:?}");

    let missing = found("base/defaults.toml", "\"symbol.point_grid\" = 5", "");
    assert!(matches!(missing.as_slice(), [one] if one.starts_with("iso/defaults.toml: ") && one.contains("`symbol.point_grid`")), "{missing:?}");
    let field = found("iso/defaults.toml", "max_temperature = 70", "");
    assert!(matches!(field.as_slice(), [one] if one.contains("`fields.cable.max_temperature`")), "{field:?}");

    let levels = found("iso/terminal_types.csv", "terminal_block3,\"1,2,3\",", "terminal_block3,\"1,2\",");
    let row = line("iso/terminal_types.csv", "terminal_block3,");
    assert!(
        matches!(levels.as_slice(), [one] if one.starts_with(&format!("iso/terminal_types.csv, row {row}: it has 2 levels, and its symbol `terminal_block3` draws 3"))),
        "{levels:?}"
    );
}

/// A figure of a style may be left open, as nobody has given it; a thickness is always there.
#[test]
fn a_figure_of_a_style_may_be_blank_and_a_length_may_not() {
    assert_eq!(found("base/defaults.toml", "rated_at = 30", "rated_at = \"\""), Vec::<String>::new());
    let weight = found("base/defaults.toml", "border_weight = 0.35", "border_weight = \"\"");
    assert!(weight.iter().any(|f| f.contains("`fields.frame.border_weight` should be a number")), "{weight:?}");
}

/// A row of a list of the program that can't be what it says is named with its file, its row and its column.
#[test]
fn a_wrong_colour_family_and_supply_of_the_program_are_named() {
    for (file, from, to, row, want) in [
        ("base/conductor_colours.csv", "blue,Blue,", "mauve,Mauve,", "mauve", ", column 1: key: `mauve` is not a colour that is known. Write black,"),
        (
            "base/connector_families.csv",
            "m8b,M8 B-coded,M8,5,",
            "m8b,M8 B-coded,M8,,",
            "m8b",
            ": the connector family `m8b` has no pins. Fill in pins, or one_piece.",
        ),
        (
            "iso/supplies.csv",
            "3,400,230,50,,1,",
            "3,230,400,50,,1,",
            "three_phase_400",
            ": A supply's line-to-neutral voltage is below its line-to-line voltage.",
        ),
        ("iso/supplies.csv", "3,400,230,50,,1,", "3,0,230,50,,1,", "three_phase_400", ": A supply's voltage is more than 0 and at most"),
    ] {
        let said = found(file, from, to);
        let before = if row == "mauve" { "blue," } else { row };
        let at = format!("{file}, row {}{want}", line(file, before));
        assert!(said.iter().any(|f| f.starts_with(&at)), "{at}\n{said:#?}");
    }
}

/// So are a value of a page, a paper and a ready-made report.
#[test]
fn a_wrong_line_paper_and_report_of_the_program_are_named() {
    for (file, from, to, at, want) in [
        ("base/defaults.toml", "\"line.dashed\" = \"2, 0.8\"", "\"line.dashed\" = \"2\"", "line.dashed", ", line {}: "),
        ("base/defaults.toml", "\"page.title_block.top_row\" = 15", "\"page.title_block.top_row\" = 40", "title_block.top_row", ", line {}: "),
        ("iso/defaults.toml", "0.13, 0.18, 0.25", "0.18, 0.13, 0.25", "line.thicknesses", ", line {}: "),
        ("iso/defaults.toml", "1, 0.8, 0.7071067811865476", "0.8, 1, 0.7071067811865476", "underlay.scales", ", line {}: "),
        ("base/papers.csv", "A3,420,297,", "A3,297,420,", "A3,", ", row {}"),
        ("base/reports/fuses.toml", "lists = \"fuses\"", "lists = \"pumps\"", "lists", ", line {}: `pumps` is nothing a report can list"),
    ] {
        let said = found(file, from, to);
        let at = format!("{file}{}", want.replace("{}", &line(file, at).to_string()));
        assert!(said.iter().any(|f| f.starts_with(&at)), "{at}\n{said:#?}");
    }
}

/// A project's copies have every style that comes with the program, one that says nothing as well. So what a later version of the program says of
/// it changes nothing in the project: here Plain, which the program says something of, was copied when it said nothing.
#[test]
fn a_style_that_says_nothing_is_in_the_projects_copy_and_stays_so() {
    use ecad_electrical::libraries::{of_program, taking};
    use ecad_model::registry::styles::field_of;
    use ecad_model::{Document, StyleCatalogue, StyleRecord, StyleRef};

    let mut libraries = of_program(&REGISTRY).unwrap();
    let id = |word: &str| StyleRef::Builtin(word.into());
    for c in REGISTRY.catalogues() {
        for b in c.builtins {
            let has = libraries
                .iter()
                .filter(|(_, l)| l.copy.as_ref().unwrap().styles.get(&c.catalogue).is_some_and(|s| s.contains_key(&id(b.id))))
                .count();
            assert!(has > 0, "{} {} is in no copy", c.catalogue, b.id);
        }
    }
    let pages = REGISTRY.catalogues().find(|c| c.catalogue == StyleCatalogue::Page).unwrap();
    let project = |libraries: &[_]| {
        let mut doc = Document::default();
        taking(&doc.clone(), libraries).iter().for_each(|op| op.apply(&mut doc).unwrap());
        doc
    };
    let zones = |doc: &Document, style: &str| field_of(doc, pages, &id(style), "zones", None).unwrap().text().to_string();
    let now = project(&libraries);
    assert_eq!((zones(&now, "plain").as_str(), zones(&now, "schematic").as_str()), ("no", "yes"));
    for (_, l) in &mut libraries {
        if let Some(r) = l.copy.as_mut().unwrap().styles.get_mut(&StyleCatalogue::Page).and_then(|s| s.get_mut(&id("plain"))) {
            *r = StyleRecord::empty(StyleCatalogue::Page);
        }
    }
    assert_eq!(zones(&project(&libraries), "plain"), "yes");
}
