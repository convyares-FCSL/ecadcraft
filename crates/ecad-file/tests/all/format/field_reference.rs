//! `docs/reference/fields.md` names every field a project stores, by the word it is stored under, and no word that is not stored.
//!
//! What is stored is read from the golden fixture, which holds every kind of object with every field written out: the fixture is
//! serialised, and the name of each struct and of each of its fields is noted as serde gives it, a field left out while unset
//! among them.

use std::collections::{BTreeMap, BTreeSet};

use serde::ser::{self, Serialize};

/// The fields of each stored struct, by the struct's name; a struct inside an enum is `Enum::Variant`.
type Stored = BTreeMap<String, BTreeSet<String>>;

/// Notes the structs and fields of what is serialised into it.
struct Notes<'a>(&'a mut Stored);

/// One struct, list or map being noted: the fields of `of`, when it is a struct.
struct Open<'a> {
    stored: &'a mut Stored,
    of: Option<String>,
}

#[derive(Debug)]
struct Never;

impl std::fmt::Display for Never {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("not serialised")
    }
}

impl std::error::Error for Never {}

impl ser::Error for Never {
    fn custom<T: std::fmt::Display>(m: T) -> Self {
        panic!("{m}")
    }
}

type Done = Result<(), Never>;

impl<'a> Notes<'a> {
    fn open(self, of: Option<String>) -> Result<Open<'a>, Never> {
        if let Some(of) = &of {
            self.0.entry(of.clone()).or_default();
        }
        Ok(Open { stored: self.0, of })
    }
}

macro_rules! plain {
    ($($f:ident: $t:ty),*) => { $(fn $f(self, _: $t) -> Done { Ok(()) })* };
}

impl<'a> ser::Serializer for Notes<'a> {
    type Ok = ();
    type Error = Never;
    type SerializeSeq = Open<'a>;
    type SerializeTuple = Open<'a>;
    type SerializeTupleStruct = Open<'a>;
    type SerializeTupleVariant = Open<'a>;
    type SerializeMap = Open<'a>;
    type SerializeStruct = Open<'a>;
    type SerializeStructVariant = Open<'a>;

    plain!(serialize_bool: bool, serialize_i8: i8, serialize_i16: i16, serialize_i32: i32, serialize_i64: i64, serialize_u8: u8,
        serialize_u16: u16, serialize_u32: u32, serialize_u64: u64, serialize_f32: f32, serialize_f64: f64, serialize_char: char,
        serialize_str: &str, serialize_bytes: &[u8], serialize_unit_struct: &'static str);

    fn serialize_none(self) -> Done {
        Ok(())
    }
    fn serialize_some<T: ?Sized + Serialize>(self, v: &T) -> Done {
        v.serialize(self)
    }
    fn serialize_unit(self) -> Done {
        Ok(())
    }
    fn serialize_unit_variant(self, _: &'static str, _: u32, _: &'static str) -> Done {
        Ok(())
    }
    fn serialize_newtype_struct<T: ?Sized + Serialize>(self, _: &'static str, v: &T) -> Done {
        v.serialize(self)
    }
    fn serialize_newtype_variant<T: ?Sized + Serialize>(self, _: &'static str, _: u32, _: &'static str, v: &T) -> Done {
        v.serialize(self)
    }
    fn serialize_seq(self, _: Option<usize>) -> Result<Open<'a>, Never> {
        self.open(None)
    }
    fn serialize_tuple(self, _: usize) -> Result<Open<'a>, Never> {
        self.open(None)
    }
    fn serialize_tuple_struct(self, _: &'static str, _: usize) -> Result<Open<'a>, Never> {
        self.open(None)
    }
    fn serialize_tuple_variant(self, _: &'static str, _: u32, _: &'static str, _: usize) -> Result<Open<'a>, Never> {
        self.open(None)
    }
    fn serialize_map(self, _: Option<usize>) -> Result<Open<'a>, Never> {
        self.open(None)
    }
    fn serialize_struct(self, name: &'static str, _: usize) -> Result<Open<'a>, Never> {
        self.open(Some(name.to_string()))
    }
    fn serialize_struct_variant(self, name: &'static str, _: u32, variant: &'static str, _: usize) -> Result<Open<'a>, Never> {
        self.open(Some(format!("{name}::{variant}")))
    }
}

impl Open<'_> {
    fn value<T: ?Sized + Serialize>(&mut self, v: &T) -> Done {
        v.serialize(Notes(self.stored))
    }
    fn field(&mut self, key: &str) {
        if let Some(of) = &self.of {
            self.stored.entry(of.clone()).or_default().insert(key.to_string());
        }
    }
}

macro_rules! lists {
    ($($trait:ident $method:ident),*) => { $(impl ser::$trait for Open<'_> {
        type Ok = ();
        type Error = Never;
        fn $method<T: ?Sized + Serialize>(&mut self, v: &T) -> Done { self.value(v) }
        fn end(self) -> Done { Ok(()) }
    })* };
}
lists!(SerializeSeq serialize_element, SerializeTuple serialize_element, SerializeTupleStruct serialize_field, SerializeTupleVariant serialize_field);

impl ser::SerializeMap for Open<'_> {
    type Ok = ();
    type Error = Never;
    fn serialize_key<T: ?Sized + Serialize>(&mut self, k: &T) -> Done {
        self.value(k)
    }
    fn serialize_value<T: ?Sized + Serialize>(&mut self, v: &T) -> Done {
        self.value(v)
    }
    fn end(self) -> Done {
        Ok(())
    }
}

macro_rules! structs {
    ($($trait:ident),*) => { $(impl ser::$trait for Open<'_> {
        type Ok = ();
        type Error = Never;
        fn serialize_field<T: ?Sized + Serialize>(&mut self, key: &'static str, v: &T) -> Done {
            self.field(key);
            self.value(v)
        }
        fn skip_field(&mut self, key: &'static str) -> Done {
            self.field(key);
            Ok(())
        }
        fn end(self) -> Done { Ok(()) }
    })* };
}
structs!(SerializeStruct, SerializeStructVariant);

/// What the golden fixture holds none of: a value with every field that holds more than a word or a number.
fn not_in_the_fixture(notes: &mut Stored) {
    use ecad_model::objects as o;
    fn note<T: serde::de::DeserializeOwned + Serialize>(notes: &mut Stored, v: serde_json::Value) {
        let v: T = serde_json::from_value(v.clone()).unwrap_or_else(|e| panic!("{}: {e}: {v}", std::any::type_name::<T>()));
        v.serialize(Notes(notes)).unwrap();
    }
    use serde_json::json;
    let id = |n: u128| format!("{n:032x}");
    note::<ecad_model::Folder>(notes, json!({"name": "Control", "parent": null}));
    note::<o::user::DeviceLink>(notes, json!({"kind": "belong_together", "a": id(1), "b": id(2)}));
    note::<o::behaviour::Behaviour>(
        notes,
        json!({"main": {"kind": "relay", "points": {"coil": ["A1", "A2"]}, "ways": [{"pole": "no", "points": ["13", "14"]}], "figures": {"amps": 1.0}}}),
    );
    note::<o::behaviour::Said>(notes, json!({"main": {"kind": "timer", "figures": {"time_ms": 5000}}}));
    note::<o::behaviour::Said>(notes, json!({"main": {"kind": "selector", "figures": {"springs": [{"from": 2, "to": 1}]}}}));
    let figures = json!({"position_names": ["1", "0", "2"], "rest": 1});
    note::<o::behaviour::Said>(notes, json!({"main": {"kind": "selector", "figures": figures}}));
    note::<o::behaviour::Said>(notes, json!({"main": {"closed_in": {"1": [0, 2]}}}));
    note::<o::smart::Draws>(notes, json!({"count": 5, "contacts": [1, 3]}));
    let shape = json!({"Line": {"a": {"x": 0.0, "y": 0.0}, "b": {"x": 1.0, "y": 0.0}}});
    note::<ecad_model::Graphic>(notes, json!({"graphic": shape, "hidden_in": ["on"]}));
    let repeat = json!({"direction": "down", "spacing": 10.0, "allowed": {"fewest": 1, "most": 12}, "count": 2, "numbers": "by_tens"});
    let contacts = json!({"at": {"x": 0.0, "y": 0.0}, "spacing": 10.0, "worked_by": "turn"});
    let graphics = json!([{"piece": shape, "more": "repeats"}]);
    note::<o::smart::Smart>(notes, json!({"graphics": graphics, "points": [], "repeat": repeat, "contacts": contacts}));
    let mut drawn = serde_json::to_value(ecad_model::Definition::new("x".parse().unwrap())).unwrap();
    drawn["smart"] = json!({"graphics": [], "points": []});
    drawn["drawn_for"] = json!("single_line");
    let seats = json!({"1": {"edge": "top", "row": 1, "place": 1}});
    let size = json!({"width": 45.0, "height": 90.0, "depth": 75.0});
    let side = json!({"size": size, "shape": "round", "mounting": "door", "rail_at": 50.0, "cut_out": {"round": {"diameter": 22.5}}, "behind": 48.0, "seats": seats});
    note::<ecad_model::PanelSide>(notes, side.clone());
    drawn["panel"] = side;
    note::<ecad_model::Definition>(notes, drawn);
    note::<o::behaviour::SymbolStates>(
        notes,
        json!({"list": [{"key": "on", "name": "On", "when": "worked"}], "only_in": [{"states": ["on"], "graphic": shape}]}),
    );
    note::<ecad_model::SheetSpec>(
        notes,
        json!({"width": 420, "height": 297, "columns": 10, "rows": 6, "column_labels": "Numbers", "row_labels": "Letters"}),
    );
    note::<ecad_model::TextSlot>(notes, json!({"text": "tag", "at": {"x": 0.0, "y": 0.0}, "h": "left", "v": "top", "rotation": 0.0}));
    note::<ecad_model::LayerCopy>(notes, json!({"replaces": {"coil": {"key": "my_coil", "symbol": id(1)}}}));
    note::<o::wire::WireNumber>(notes, json!({"text": "101"}));
    note::<o::network::CablePort>(notes, json!({"device": id(1), "port": "X1"}));
    note::<ecad_model::DeviceShape>(notes, json!({"stepped": {"nose": 45.0, "shoulder": 44.0}}));
    note::<ecad_model::ProjectInfo>(notes, json!({}));
    note::<ecad_model::document::project::ChecksLeftOut>(notes, json!({}));
    note::<o::devices::RatedFrequency>(notes, json!({"low": 47.0, "high": 63.0}));
    note::<o::aid::Aid>(notes, json!({"continuation": {"name": "24V", "caption": null, "direction": "to"}}));
    note::<ecad_model::Form>(notes, json!({"CableEnd": {"direction": "from", "link": id(1)}}));
    note::<ecad_model::Primitive>(notes, json!({"Arc": {"center": {"x": 0.0, "y": 0.0}, "radius": 1.0, "start": 0.0, "end": 1.0}}));
    note::<ecad_model::FillPattern>(notes, json!({"Dots": {"spacing": 2.5}}));
    note::<o::styles::cable::CoreOffer>(notes, json!({"grouped": {"groups": 2, "per_group": 2}}));
    let by_size = json!([{"n": 2, "per_group": 2, "size": "0.5"}, {"n": 3, "earth": "with", "size": "1.5"}]);
    note::<o::styles::cable::CoreOffer>(notes, json!({ "by_size": by_size }));
    note::<o::panel::Crop>(notes, json!({"rect": {"lo": {"x": 0.0, "y": 0.0}, "hi": {"x": 9.0, "y": 9.0}}}));
    for climate in ["filter_fan", "heater", "air_conditioner", "heat_exchanger"] {
        note::<o::power::Climate>(notes, json!({climate: {}}));
    }
    note::<o::panel::Anchor>(notes, json!({"item": {"item": id(1), "point": "centre"}}));
    note::<o::styles::wire::ConductorRating>(notes, json!({}));
    note::<ecad_model::CorePosition>(notes, json!({"route": {"route": id(1), "landed": null}}));
    note::<ecad_model::PageKind>(notes, json!({"terminal_strip": {"strip": id(1)}}));
    let mut settings = serde_json::to_value(ecad_model::ProjectSettings::default()).unwrap();
    settings["tag_prefixes"] = json!([{"library": id(1), "definition": id(2), "prefix": "K"}]);
    note::<ecad_model::ProjectSettings>(notes, settings);
    note::<ecad_model::Primitive>(notes, json!({"Point": {"at": {"x": 0.0, "y": 0.0}}}));
    note::<o::route::RouteEnd>(notes, json!({"On": {"route": id(1), "at": {"x": 0.0, "y": 0.0}}}));
    note::<o::bom::RowPart>(notes, json!({"drawn": {"description": "Rail", "counts": "pieces"}}));
    note::<o::styles::StyleBody>(notes, json!({"location": {}}));
    note::<o::styles::StyleBody>(notes, json!({"page": {}}));
    note::<o::styles::StyleBody>(notes, json!({"text": {}}));
    note::<o::styles::StyleBody>(notes, json!({"ratingtable": {}}));
    let at = json!({"x": 0.0, "y": 0.0, "w": 10.0, "h": 5.0});
    let items = json!([
        {"kind": "line", "a": [0.0, 0.0], "b": [10.0, 0.0]},
        {"kind": "text", "at": at, "text": "Title", "draw": {"size": 2.5}},
        {"kind": "field", "at": at, "bind": "project:title", "draw": {"size": 2.5}},
        {"kind": "rev_table", "at": at, "rows": 3},
        {"kind": "logo", "at": at, "name": "Logo"},
    ]);
    note::<o::styles::StyleBody>(
        notes,
        json!({"frame": {"title_block": {
            "size": [180.0, 40.0], "items": items, "columns": [{"from": 0.0, "size": "rest", "least": 50.0}],
            "narrow": {"below": 150.0, "block": {"size": [100.0, 40.0], "items": []}},
        }}}),
    );
}

/// Every struct a project stores, and its fields.
fn stored() -> Stored {
    let mut out = Stored::new();
    crate::common::fixture().ledger.document().serialize(Notes(&mut out)).unwrap();
    not_in_the_fixture(&mut out);
    out
}

fn root() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The words in backticks in `text`.
fn quoted(text: &str) -> impl Iterator<Item = &str> {
    text.split('`').skip(1).step_by(2)
}

/// What the field reference says is stored: under a line "Stored as `Name`", the words in the "Stored as" column of the tables
/// up to the next such line or heading; in a table with an "Its fields" column, a struct a row.
fn listed(text: &str) -> Stored {
    let mut out = Stored::new();
    let mut of: Option<String> = None;
    // The columns that hold the name or the words, and the fields.
    let mut columns: (Option<usize>, Option<usize>) = (None, None);
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("Stored as ") {
            of = quoted(rest).next().map(str::to_string);
            out.entry(of.clone().expect("a name")).or_default();
        } else if line.starts_with('#') {
            of = None;
        }
        if !line.starts_with('|') {
            columns = (None, None);
            continue;
        }
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        if let Some(i) = cells.iter().position(|c| *c == "Stored as") {
            columns = (Some(i), cells.iter().position(|c| *c == "Its fields"));
            continue;
        }
        let cell = |i: Option<usize>| i.and_then(|i| cells.get(i)).copied().unwrap_or_default();
        let (name, words) = match columns.1 {
            Some(_) => (quoted(cell(columns.0)).next().map(str::to_string), cell(columns.1)),
            None => (of.clone(), cell(columns.0)),
        };
        if let Some(name) = name {
            out.entry(name).or_default().extend(quoted(words).map(str::to_string));
        }
    }
    out
}

#[test]
fn the_field_reference_lists_every_stored_field_and_no_other() {
    let text = std::fs::read_to_string(root().join("docs/reference/fields.md")).unwrap();
    let (stored, listed) = (stored(), listed(&text));
    let less = |a: &Stored, b: &Stored| -> Vec<String> {
        let none = BTreeSet::new();
        let fields = |(of, words): (&String, &BTreeSet<String>)| {
            let known = b.get(of).unwrap_or(&none);
            let mut out: Vec<String> = words.difference(known).map(|w| format!("{of}.{w}")).collect();
            if !b.contains_key(of) && words.is_empty() {
                out.push(of.clone());
            }
            out
        };
        a.iter().flat_map(fields).collect()
    };
    let (missing, stale) = (less(&stored, &listed), less(&listed, &stored));
    assert!(missing.is_empty(), "stored, with no line in docs/reference/fields.md: {missing:#?}");
    assert!(stale.is_empty(), "in docs/reference/fields.md, and not stored: {stale:#?}");
}

/// The rule words, their shown names and what is required by default, as the table of the reference has them; and each shown name
/// of a part's field is one of its settled names.
#[test]
fn the_field_reference_has_the_words_the_rules_use() {
    use ecad_model::objects::fields::{FieldId, Object};
    let text = std::fs::read_to_string(root().join("docs/reference/fields.md")).unwrap();
    let rows = |heading: &str| -> Vec<Vec<String>> {
        let part = text.split(heading).nth(1).unwrap().split("\n## ").next().unwrap();
        let cells = |l: &str| l.trim_matches('|').split('|').map(|c| c.trim().to_string()).collect();
        part.lines().filter(|l| l.starts_with('|')).skip(2).map(cells).collect()
    };
    let in_code: Vec<Vec<String>> = FieldId::ALL
        .into_iter()
        .filter(|f| f.user_no().is_none())
        .map(|f| vec![format!("`{}`", f.word()), f.label().to_string(), if f.builtin_required() { "yes" } else { "no" }.to_string()])
        .collect();
    assert_eq!(rows("\n## Words of the required-field rules\n"), in_code);
    let settled: BTreeSet<String> = rows("\n## Shown names\n").into_iter().map(|r| r[0].clone()).collect();
    for f in FieldId::of(Object::Part) {
        assert!(settled.contains(f.label()), "{:?} is no shown name", f.label());
    }
}

/// The structs and enums of `ecad-model` that are written, and are no value of a project: they are of its history, are worked out, or are
/// written in another form, which is what the reference lists.
const NOT_A_PROJECTS: [(&str, &str); 12] = [
    ("Op", "a transaction's (docs/reference/file-format.md)"),
    ("TxKind", "a transaction's"),
    ("BranchPoint", "a transaction's"),
    ("StepPoint", "a transaction's"),
    ("Transaction", "a transaction's"),
    ("Mismatch", "worked out"),
    ("Net", "worked out"),
    ("Finding", "written as RowRef"),
    ("Ignore", "written as RowRef"),
    ("Writes", "the same title block, lent to the writer"),
    ("RevStage", "written as StageWords"),
    ("StoredDraw", "written as TextDraw"),
];

/// The structs and the struct variants of enums in a source file that derive `Serialize`: `Name` or `Enum::Variant`.
fn written_types(source: &str) -> Vec<String> {
    let mut out = Vec::new();
    // The attributes over the next item, and the enum being read.
    let (mut over, mut within) = (String::new(), None::<String>);
    for line in source.lines() {
        if let Some(e) = &within {
            match line.strip_prefix("    ").and_then(|l| l.split_once(" {")) {
                Some((variant, _)) if variant.chars().all(char::is_alphanumeric) && variant.starts_with(char::is_uppercase) => {
                    out.push(format!("{e}::{variant}"));
                }
                _ if line == "}" => within = None,
                _ => {}
            }
            continue;
        }
        let item = line.strip_prefix("pub ").or_else(|| line.strip_prefix("pub(crate) ")).unwrap_or(line);
        let name = |rest: &str| rest.split(|c: char| !c.is_alphanumeric()).next().unwrap_or_default().to_string();
        let writes = over.contains("Serialize");
        if line.starts_with("#[") || (!over.is_empty() && line.starts_with([' ', ')'])) {
            over.push_str(line);
        } else if line.starts_with("//") {
        } else {
            if let Some(rest) = item.strip_prefix("struct ").filter(|r| writes && r.ends_with('{')) {
                out.push(name(rest));
            } else if let Some(rest) = item.strip_prefix("enum ").filter(|_| writes) {
                within = Some(name(rest));
            }
            over.clear();
        }
    }
    out
}

/// A struct added to the model is in what the reference is compared with, so that its fields cannot be left out of it.
#[test]
fn every_written_struct_of_the_model_is_compared() {
    fn files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()) {
            if e.is_dir() { files(&e, out) } else { out.push(e) }
        }
    }
    let mut sources = Vec::new();
    files(&root().join("crates/ecad-model/src"), &mut sources);
    let types: BTreeSet<String> = sources.iter().flat_map(|f| written_types(&std::fs::read_to_string(f).unwrap())).collect();
    assert!(types.len() > 100, "{types:?}");
    let plain = |s: &str| s.replace('_', "").to_lowercase();
    let stored: BTreeSet<String> = stored().keys().map(|k| plain(k)).collect();
    // An enum written with its variant as a field is one struct.
    let known = |t: &str| stored.contains(&plain(t)) || t.split_once("::").is_some_and(|(e, _)| stored.contains(&plain(e)));
    let left_out = |t: &str| NOT_A_PROJECTS.iter().any(|(n, _)| *n == t.split("::").next().unwrap_or(t));
    let unknown: Vec<&String> = types.iter().filter(|t| !known(t) && !left_out(t)).collect();
    assert!(unknown.is_empty(), "add a value of each to `not_in_the_fixture`, or its name to `NOT_A_PROJECTS`: {unknown:#?}");
}
