//! Which column of a list is which field, told by its heading.
//!
//! A heading matches a field by the field's shown name in any language ECAD has, or by one of the other words in use
//! ([`ListField::also`]). Only a whole heading matches. A person may set any column otherwise ([`Wanted`]).

use std::collections::{BTreeMap, HashMap};

use ecad_model::Language;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::CmdError;
use crate::language::Prints;
use crate::lists::file::{MAX_COLUMNS, Sheet};

/// What a list lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ListKind {
    /// One device a row.
    #[default]
    Devices,
    /// One PLC channel a row, and the device it is for.
    Io,
    /// One cable a row.
    Cables,
    /// One drawn wire a row.
    Wires,
    /// One size of a wire type a row, or one size in one colour.
    WireTypes,
}

/// A field a column of a list can be.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ListField {
    /// A device's tag.
    Tag,
    /// What it is, in words.
    Description,
    /// The symbol it is drawn with, by its name or its key.
    Symbol,
    /// Its function (`=F1`).
    Function,
    /// Its location (`+CP1`).
    Location,
    /// Its main part's manufacturer.
    Manufacturer,
    /// Its main part's manufacturer part number.
    ManufacturerPartNo,
    /// Its main part's supplier.
    Supplier,
    /// Its main part's supplier part number.
    SupplierPartNo,
    /// Its rating as one text (`B16`).
    Rating,
    /// Its rated power, with its unit.
    RatedPower,
    /// Its rated voltage, in volts when no unit is given.
    RatedVoltage,
    /// Its rated current, in amperes when no unit is given.
    RatedCurrent,
    /// The PLC node a slot is in, by its tag.
    Node,
    /// A slot's number in its node.
    Slot,
    /// A slot's PLC type (`DI`), or a node's (`CPU`).
    PlcType,
    /// A channel's number, as its slot counts them.
    Channel,
    /// A channel's signal (`24 V DC`), or its kind (`DI`).
    Signal,
    /// A channel's range, with its unit.
    Range,
    /// A channel's address.
    Address,
    /// A channel's PLC variable.
    PlcVariable,
    /// A channel's safe state.
    SafeState,
    /// A cable's or a wire's type, by its name (`H07RN-F 4G1.5`).
    Type,
    /// The cores a cable has (`4G1.5`, `7`).
    Cores,
    /// The cross-section of a wire, or of a cable's cores.
    Size,
    /// A run length, in metres.
    Length,
    /// A cable's screen (`overall`).
    Shield,
    /// The location a cable is planned from.
    FromLocation,
    /// The location a cable is planned to.
    ToLocation,
    /// A wire's number.
    Number,
    /// The connection point a wire runs from (`-K1:A1`).
    From,
    /// The connection point it runs to.
    To,
    /// A wire's colours, or those a size of a wire type is sold in.
    Colour,
    /// The current a size of a wire type carries.
    Amps,
    /// Its resistance at 20 °C, in Ω/km when no unit is given.
    Resistance,
    /// Its diameter over the insulation, in mm when no unit is given.
    OutsideDiameter,
    /// What it weighs, in kg/km when no unit is given.
    Weight,
    /// The copper in it, in kg/km when no unit is given.
    Copper,
    /// The web address of its data sheet.
    Datasheet,
}

use ListField as F;

impl ListField {
    /// The fields of a device.
    const OF_DEVICES: [ListField; 13] = [
        F::Tag,
        F::Description,
        F::Symbol,
        F::Function,
        F::Location,
        F::Manufacturer,
        F::ManufacturerPartNo,
        F::Supplier,
        F::SupplierPartNo,
        F::Rating,
        F::RatedPower,
        F::RatedVoltage,
        F::RatedCurrent,
    ];

    /// The fields of a PLC channel and of the device it is for.
    const OF_IO: [ListField; 14] = [
        F::Node,
        F::Slot,
        F::PlcType,
        F::Channel,
        F::Address,
        F::PlcVariable,
        F::Description,
        F::Signal,
        F::Range,
        F::SafeState,
        F::Tag,
        F::Symbol,
        F::Function,
        F::Location,
    ];

    /// The fields of a cable: its type before its cores, which it gives where the list does not.
    const OF_CABLES: [ListField; 13] = [
        F::Tag,
        F::Description,
        F::Type,
        F::Cores,
        F::Size,
        F::Length,
        F::Shield,
        F::FromLocation,
        F::ToLocation,
        F::Manufacturer,
        F::ManufacturerPartNo,
        F::Supplier,
        F::SupplierPartNo,
    ];

    /// The fields of a wire.
    const OF_WIRES: [ListField; 7] = [F::Number, F::From, F::To, F::Type, F::Size, F::Colour, F::Length];

    /// The fields of a size of a wire type: its colour before the part number of it.
    const OF_WIRE_TYPES: [ListField; 11] = [
        F::Type,
        F::Size,
        F::Colour,
        F::ManufacturerPartNo,
        F::SupplierPartNo,
        F::OutsideDiameter,
        F::Weight,
        F::Copper,
        F::Amps,
        F::Resistance,
        F::Datasheet,
    ];

    /// The fields a list of `kind` has, in the order they are offered.
    pub fn of(kind: ListKind) -> &'static [ListField] {
        match kind {
            ListKind::Devices => &ListField::OF_DEVICES,
            ListKind::Io => &ListField::OF_IO,
            ListKind::Cables => &ListField::OF_CABLES,
            ListKind::Wires => &ListField::OF_WIRES,
            ListKind::WireTypes => &ListField::OF_WIRE_TYPES,
        }
    }

    /// Its shown name, in English.
    pub fn label(self) -> &'static str {
        match self {
            F::Tag => "Tag",
            F::Description => "Description",
            F::Symbol => "Symbol",
            F::Function => "Function",
            F::Location => "Location",
            F::Manufacturer => "Manufacturer",
            F::ManufacturerPartNo => "Manufacturer Part No",
            F::Supplier => "Supplier",
            F::SupplierPartNo => "Supplier Part No",
            F::Rating => "Rating",
            F::RatedPower => "Rated power",
            F::RatedVoltage => "Rated voltage",
            F::RatedCurrent => "Rated current",
            F::Node => "Node",
            F::Slot => "Slot",
            F::PlcType => "PLC type",
            F::Channel => "Channel",
            F::Signal => "Signal",
            F::Range => "Range",
            F::Address => "Address",
            F::PlcVariable => "PLC variable",
            F::SafeState => "Safe state",
            F::Type => "Type",
            F::Cores => "Cores",
            F::Size => "Size",
            F::Length => "Length",
            F::Shield => "Shield",
            F::FromLocation => "From location",
            F::ToLocation => "To location",
            F::Number => "Wire number",
            F::From => "From",
            F::To => "To",
            F::Colour => "Colour",
            F::Amps => "Amps",
            F::Resistance => "Resistance",
            F::OutsideDiameter => "Outside diameter",
            F::Weight => "Weight",
            F::Copper => "Copper",
            F::Datasheet => "Datasheet",
        }
    }

    /// Whether a device list's heading, as [`plain`] writes it, is this field's.
    pub(crate) fn is_headed(self, heading: &str) -> bool {
        let languages = [Language::English, Language::German, Language::French];
        self.also(ListKind::Devices).contains(&heading) || languages.iter().any(|l| plain(l.say(self.label())) == heading)
    }

    /// Other headings in use for it, in English, German and French, as [`plain`] writes them.
    fn also(self, kind: ListKind) -> &'static [&'static str] {
        match (self, kind) {
            (F::Tag, ListKind::Cables) => &[
                "tag",
                "cable",
                "cabletag",
                "cableno",
                "cablenumber",
                "designation",
                "kabel",
                "kabelnummer",
                "kabelnr",
                "bmk",
                "kennzeichen",
                "câble",
                "repère",
                "numérodecâble",
            ],
            (F::Tag, _) => &[
                "tag",
                "tagno",
                "tagnumber",
                "devicetag",
                "device",
                "designation",
                "referencedesignation",
                "equipmenttag",
                "instrumenttag",
                "motortag",
                "bmk",
                "betriebsmittel",
                "betriebsmittelkennzeichen",
                "betriebsmittelkennzeichnung",
                "kennzeichen",
                "kennzeichnung",
                "gerät",
                "repère",
                "repere",
                "appareil",
            ],
            (F::Description, _) => &[
                "description",
                "desc",
                "descriptiontext",
                "service",
                "text",
                "comment",
                "beschreibung",
                "bezeichnung",
                "benennung",
                "funktionstext",
                "désignation",
                "libellé",
                "libelle",
            ],
            (F::Symbol, ListKind::Devices) => {
                &["symbol", "type", "devicetype", "typeofdevice", "typ", "gerätetyp", "geräteart", "schaltzeichen", "symbole", "typedappareil"]
            }
            (F::Symbol, _) => &["symbol", "devicetype", "gerätetyp", "schaltzeichen", "symbole"],
            (F::Node, _) => &["node", "plc", "plcnode", "station", "rack", "cpu", "knoten", "sps", "noeud", "nœud", "automate"],
            (F::Slot, _) => {
                &["slot", "slotno", "slotnumber", "module", "moduleno", "card", "cardno", "steckplatz", "baugruppe", "modul", "emplacementmodule"]
            }
            (F::PlcType, _) => &["plctype", "type", "iotype", "moduletype", "cardtype", "typ", "eatyp", "baugruppentyp", "typeapi", "typees"],
            (F::Channel, _) => &["channel", "channelno", "channelnumber", "ch", "point", "kanal", "kanalnummer", "voie", "canal"],
            (F::Signal, _) => &["signal", "signaltype", "signaltyp", "signalart", "typedesignal"],
            (F::Range, _) => &["range", "signalrange", "measuringrange", "messbereich", "bereich", "plage", "plagedemesure"],
            (F::Address, _) => &["address", "ioaddress", "plcaddress", "adresse", "eaadresse", "spsadresse", "adressees"],
            (F::PlcVariable, _) => &["plcvariable", "variable", "variablename", "plctag", "tagname", "symbolname", "spsvariable", "variableapi"],
            (F::SafeState, _) => &["safestate", "failsafe", "failstate", "failsafestate", "sichererzustand", "etatsur", "étatsûr"],
            (F::Type, ListKind::Wires | ListKind::WireTypes) => &["type", "wiretype", "typ", "adertyp", "leitungstyp", "typedefil"],
            (F::Type, _) => &["type", "cabletype", "typ", "kabeltyp", "leitungstyp", "typedecâble"],
            (F::Cores, _) => &["cores", "coreno", "noofcores", "numberofcores", "corecount", "conductors", "adern", "aderzahl", "conducteurs"],
            (F::Size, _) => &[
                "size",
                "crosssection",
                "crosssectionalarea",
                "csa",
                "mm2",
                "mm²",
                "wiresize",
                "coresize",
                "gauge",
                "awg",
                "kcmil",
                "mcm",
                "querschnitt",
                "section",
            ],
            (F::Length, _) => &["length", "cablelength", "wirelength", "länge", "kabellänge", "longueur"],
            (F::Shield, _) => &["shield", "screen", "schirm", "blindage"],
            (F::FromLocation, _) => &["from", "fromlocation", "source", "von", "vonort", "quelle", "de", "origine"],
            (F::ToLocation, _) => &["to", "tolocation", "destination", "nach", "nachort", "ziel", "vers", "à"],
            (F::Number, _) => {
                &["number", "no", "wireno", "wirenumber", "wire", "nummer", "adernummer", "ader", "drahtnummer", "numéro", "numérodefil", "fil"]
            }
            (F::From, _) => &["from", "source", "fromterminal", "end1", "von", "quelle", "de", "origine"],
            (F::To, _) => &["to", "destination", "target", "toterminal", "end2", "nach", "ziel", "vers", "à"],
            (F::Amps, _) => &[
                "amps",
                "amperes",
                "ampacity",
                "current",
                "currentrating",
                "ratedcurrent",
                "currentcarryingcapacity",
                "strom",
                "strombelastbarkeit",
                "nennstrom",
                "courant",
                "courantadmissible",
                "intensité",
            ],
            (F::Resistance, _) => {
                &["resistance", "conductorresistance", "maxresistance", "dcresistance", "widerstand", "leiterwiderstand", "résistance"]
            }
            (F::OutsideDiameter, _) => &[
                "outsidediameter",
                "outerdiameter",
                "overalldiameter",
                "nominaldiameter",
                "nominaloveralldiameter",
                "diameter",
                "od",
                "aussendurchmesser",
                "außendurchmesser",
                "durchmesser",
                "diamètreextérieur",
                "diamètre",
            ],
            (F::Weight, _) => &["weight", "nominalweight", "cableweight", "mass", "gewicht", "leitungsgewicht", "poids", "masse"],
            (F::Copper, _) => &["copper", "copperweight", "coppercontent", "kupfer", "kupferzahl", "kupfergewicht", "cuivre", "poidsdecuivre"],
            (F::Datasheet, _) => &["datasheet", "weblink", "url", "datenblatt", "fichetechnique"],
            (F::Colour, _) => &["colour", "color", "wirecolour", "wirecolor", "farbe", "aderfarbe", "couleur"],
            (F::Function, _) => &["function", "funktion", "anlage", "fonction"],
            (F::Location, _) => {
                &["location", "mountinglocation", "installationlocation", "place", "ort", "einbauort", "standort", "emplacement", "lieu"]
            }
            (F::Manufacturer, _) => &["manufacturer", "make", "maker", "mfr", "brand", "vendor", "hersteller", "fabrikat", "fabricant", "marque"],
            (F::ManufacturerPartNo, _) => &[
                "manufacturerpartno",
                "manufacturerpartnumber",
                "partno",
                "partnumber",
                "mpn",
                "model",
                "modelno",
                "modelnumber",
                "typenumber",
                "herstellerteilenummer",
                "herstellernummer",
                "typnummer",
                "typennummer",
                "referencefabricant",
                "référencefabricant",
            ],
            (F::Supplier, _) => &["supplier", "distributor", "lieferant", "fournisseur"],
            (F::SupplierPartNo, _) => &[
                "supplierpartno",
                "supplierpartnumber",
                "ordernumber",
                "orderno",
                "ordercode",
                "articlenumber",
                "articleno",
                "artikelnummer",
                "artikelnr",
                "bestellnummer",
                "bestellnr",
                "référencefournisseur",
            ],
            (F::Rating, _) => &["rating", "bemessungswerte", "nennwerte", "nenndaten", "calibre"],
            (F::RatedPower, _) => {
                &["ratedpower", "power", "motorpower", "leistung", "nennleistung", "bemessungsleistung", "puissance", "puissancenominale"]
            }
            (F::RatedVoltage, _) => &["ratedvoltage", "voltage", "spannung", "nennspannung", "bemessungsspannung", "tension", "tensionnominale"],
            (F::RatedCurrent, _) => &[
                "ratedcurrent",
                "current",
                "fullloadcurrent",
                "flc",
                "strom",
                "nennstrom",
                "bemessungsstrom",
                "courant",
                "courantnominal",
                "intensité",
            ],
        }
    }
}

/// A heading as it is compared: its letters and digits, lower case, without a unit in brackets.
pub(crate) fn plain(heading: &str) -> String {
    let words = heading.split(['(', '[']).next().unwrap_or_default();
    words.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// The unit in a heading's brackets: `kW` of `Power (kW)`.
fn unit(heading: &str) -> Option<String> {
    let (_, rest) = heading.split_once(['(', '['])?;
    let unit = rest.split([')', ']']).next()?.trim();
    (!unit.is_empty() && unit.chars().all(char::is_alphabetic)).then(|| unit.to_string())
}

/// A unit as it is compared: lower case, no spaces or brackets, `ohm` for Ω.
pub(crate) fn unit_words(text: &str) -> String {
    let kept = text.chars().filter(|c| !c.is_whitespace() && !matches!(c, '(' | ')' | '[' | ']' | ','));
    kept.flat_map(char::to_lowercase).collect::<String>().replace(['\u{3c9}', '\u{2126}'], "ohm")
}

/// The heading of a column of wire figures in two: its words, and the unit it ends with, in brackets or not (`Weight kg/km`). A unit in
/// brackets that is not known is given as written, so that no figure is read in the wrong one.
fn heading_and_unit(heading: &str) -> (&str, Option<String>) {
    if let Some((words, rest)) = heading.split_once(['(', '[']) {
        let unit = unit_words(rest);
        return (words, (!unit.is_empty()).then_some(unit));
    }
    let ends = heading.char_indices().filter(|(_, c)| c.is_whitespace()).map(|(i, _)| i);
    for i in ends {
        let (words, rest) = heading.split_at(i);
        let unit = unit_words(rest);
        if crate::lists::wire_types::is_unit(&unit) {
            return (words, Some(unit));
        }
    }
    (heading, None)
}

/// One column of a list, and its field.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ListColumn {
    /// Its letter, as a spreadsheet shows it.
    pub column: String,
    /// Its heading, as written.
    pub heading: String,
    /// Its field; null when it is not used.
    pub field: Option<ListField>,
    /// The unit its heading gives.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// The first value under it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub example: Option<String>,
}

/// The letter of column `i`: A, B … Z, AA.
pub fn letter(i: usize) -> String {
    let last = char::from(b'A' + u8::try_from(i % 26).unwrap_or(0));
    match (i / 26).checked_sub(1) {
        None => last.to_string(),
        Some(before) => format!("{}{last}", letter(before)),
    }
}

/// What a person set: a column, by its letter or its heading, and its field (none: not used).
pub type Wanted = BTreeMap<String, Option<ListField>>;

/// A list's headings and which field each is.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Headings {
    /// The headings' row number.
    pub row: u32,
    pub columns: Vec<ListColumn>,
}

impl Headings {
    /// The column of `field`, by its place.
    pub fn at(&self, field: ListField) -> Option<usize> {
        self.columns.iter().position(|c| c.field == Some(field))
    }

    /// The columns with a heading or a value and no field, as a person names them.
    pub fn unused(&self) -> Vec<String> {
        let unused = self.columns.iter().filter(|c| c.field.is_none() && !(c.heading.is_empty() && c.example.is_none()));
        unused.map(|c| if c.heading.is_empty() { c.column.clone() } else { format!("{} ({})", c.column, c.heading) }).collect()
    }
}

/// The rows a heading is looked for in.
const HEADING_ROWS: usize = 20;

/// Match the columns of `sheet`, a list of `kind`; `row`: the row its headings are in, and `wanted`: what a person set.
///
/// # Errors
/// No such row or column, a field the list has not, or one field set for two columns.
pub(crate) fn match_columns(sheet: &Sheet, kind: ListKind, row: Option<u32>, wanted: &Wanted) -> Result<Headings, CmdError> {
    let mut known: HashMap<String, ListField> = HashMap::new();
    for f in ListField::of(kind) {
        for l in [Language::English, Language::German, Language::French] {
            known.entry(plain(l.say(f.label()))).or_insert(*f);
        }
    }
    for f in ListField::of(kind) {
        for w in f.also(kind) {
            known.entry((*w).to_string()).or_insert(*f);
        }
    }
    // A table of wire has units on its headings, which a list of things seldom has.
    let parted = |heading: &str| match kind {
        ListKind::WireTypes => {
            let (words, unit) = heading_and_unit(heading);
            (plain(words), unit)
        }
        ListKind::Devices | ListKind::Io | ListKind::Cables | ListKind::Wires => (plain(heading), unit(heading)),
    };
    let at = match row {
        Some(n) => sheet.rows.iter().position(|r| r.number == n).ok_or_else(|| CmdError::refused(format!("Row {n} has nothing in it.")))?,
        None => {
            let score = |i: usize| {
                let cells = sheet.rows.get(i).map(|r| r.cells.as_slice()).unwrap_or_default();
                cells.iter().filter_map(|c| known.get(&parted(c).0)).collect::<std::collections::BTreeSet<_>>().len()
            };
            // The first of equals.
            (0..sheet.rows.len().min(HEADING_ROWS)).rev().max_by_key(|i| score(*i)).unwrap_or(0)
        }
    };
    let head = sheet.rows.get(at).cloned().unwrap_or_default();
    let below = sheet.rows.get(at + 1..).unwrap_or_default();
    let mut width = head.cells.len();
    let mut examples: Vec<Option<String>> = vec![None; MAX_COLUMNS];
    for r in below {
        width = width.max(r.cells.len());
        for (e, c) in examples.iter_mut().zip(&r.cells).filter(|(e, _)| e.is_none()) {
            *e = Some(c.trim()).filter(|c| !c.is_empty()).map(|c| ecad_model::naming::text::clip(c, 60).to_string());
        }
    }
    let mut columns: Vec<ListColumn> = (0..width)
        .map(|i| {
            let heading = head.cell(i);
            ListColumn {
                column: letter(i),
                heading: ecad_model::naming::text::clip(heading, 60).to_string(),
                field: None,
                unit: parted(heading).1,
                example: examples.get(i).cloned().flatten(),
            }
        })
        .collect();
    let mut set = vec![false; width];
    for (name, field) in wanted {
        let i = columns
            .iter()
            .position(|c| c.column.eq_ignore_ascii_case(name.trim()))
            .or_else(|| columns.iter().position(|c| !c.heading.is_empty() && c.heading.eq_ignore_ascii_case(name.trim())))
            .ok_or_else(|| CmdError::refused(format!("The list has no column \"{}\".", ecad_model::naming::text::clip(name, 32))))?;
        if let Some(f) = field {
            if !ListField::of(kind).contains(f) {
                return Err(CmdError::refused(format!("{} is not a field of this list.", f.label())));
            }
            if let Some(other) = columns.iter().enumerate().find(|(j, c)| *j != i && c.field == Some(*f)) {
                return Err(CmdError::refused(format!(
                    "Columns {} and {} are both set to {}: a field is one column.",
                    other.1.column,
                    letter(i),
                    f.label()
                )));
            }
        }
        if let (Some(c), Some(s)) = (columns.get_mut(i), set.get_mut(i)) {
            c.field = *field;
            *s = true;
        }
    }
    let mut taken: std::collections::BTreeSet<ListField> = columns.iter().filter_map(|c| c.field).collect();
    for (c, _) in columns.iter_mut().zip(&set).filter(|(_, set)| !**set) {
        c.field = known.get(&parted(&c.heading).0).copied().filter(|f| taken.insert(*f));
    }
    Ok(Headings { row: head.number, columns })
}
