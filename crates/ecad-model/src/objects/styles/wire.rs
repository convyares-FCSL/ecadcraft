//! Wire types: the `wire` catalogue's typed record.
//!
//! A wire type is a library entry a wire refers to: the potential it is the default for, its size,
//! colours and insulation, its BOM part, its ferrule, its allowance, its datasheet rating and its drawn line.
//! Every field is optional: an absent field inherits from the next layer (the standard, the
//! built-in type, the catalogue's defaults).
//!
//! What the fields mean (how a wire's look and rating are worked out) is `ecad-electrical`'s
//! (`styles::wire`, `rating`). Excluded: a wire's own overrides (`Wire`).

#![deny(clippy::wildcard_enum_match_arm)]

use ecad_merge_derive::Merge3;
use serde::{Deserialize, Serialize};

use crate::geometry::colour::ConductorColour;
use crate::geometry::units::{Amps, Celsius, Metres, Mm};
use crate::naming::text::Text;
use crate::naming::web::WebAddress;
use crate::objects::parts::PartLine;
use crate::objects::styles::cable::CableVoltage;
use crate::objects::styles::wire_sizes::WireSizes;
use crate::objects::wire::{Colours, WireSize};

crate::word_enum! {
    /// How a wire type's line (and a location box's outline) is drawn.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum LineType {
        Continuous,
        Dashed,
        Dashdot,
    }
}

crate::word_enum! {
    /// Which routes a wire type labels: the project's rule, once per net, each route, or none.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum RouteLabels {
        Project,
        Net,
        Each,
        None,
    }
}

crate::word_enum! {
    /// How a wire type draws its labels: as the project does, above the wire, or inline in a box across it.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum RouteLabelForm {
        Project,
        Above,
        Inline,
    }
}

crate::word_enum! {
    /// A conductor material.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Material {
        Cu,
    }
}

crate::word_enum! {
    /// A conductor class (IEC 60228): solid, stranded, flexible, highly flexible.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ConductorClass {
        #[strum(serialize = "1")]
        One,
        #[strum(serialize = "2")]
        Two,
        #[strum(serialize = "5")]
        Five,
        #[strum(serialize = "6")]
        Six,
    }
}

impl ConductorClass {
    /// Its number (1, 2, 5, 6).
    pub fn number(self) -> u8 {
        match self {
            ConductorClass::One => 1,
            ConductorClass::Two => 2,
            ConductorClass::Five => 5,
            ConductorClass::Six => 6,
        }
    }
}

crate::word_enum! {
    /// A conductor's insulation compound.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Insulation {
        /// Polyvinyl chloride.
        Pvc,
        /// Cross-linked polyethylene.
        Xlpe,
        /// Ethylene propylene rubber.
        Epr,
        /// Natural or synthetic rubber.
        Rubber,
        /// Silicone rubber.
        Silicone,
        /// Polytetrafluoroethylene.
        Ptfe,
        /// A low-smoke, zero-halogen compound.
        Lszh,
    }
}

/// What a wire type's route is drawn in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineColour {
    /// The wire's insulation colour.
    Wire,
    /// The drawing's ink.
    Ink,
    /// One base colour.
    Colour(ConductorColour),
}

impl LineColour {
    /// The value `text` names: `wire`, `ink`, or one colour in any of its forms, any case.
    pub fn parse(text: &str) -> Option<LineColour> {
        let t = text.trim();
        if t.eq_ignore_ascii_case("wire") {
            Some(LineColour::Wire)
        } else if t.eq_ignore_ascii_case("ink") {
            Some(LineColour::Ink)
        } else {
            ConductorColour::parse(t).map(LineColour::Colour)
        }
    }

    /// Its stored word: `wire`, `ink`, or the colour's 2-letter code.
    pub fn word(self) -> &'static str {
        match self {
            LineColour::Wire => "wire",
            LineColour::Ink => "ink",
            LineColour::Colour(c) => c.forms().code2.as_str(),
        }
    }
}

impl Serialize for LineColour {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.word())
    }
}

impl schemars::JsonSchema for LineColour {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        "LineColour".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({"type": "string", "description": "wire (the insulation's colour), ink, or a 2-letter colour code", "maxLength": 8})
    }
}

impl<'de> Deserialize<'de> for LineColour {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        // Strict: the stored form only.
        LineColour::parse(&text)
            .filter(|c| c.word() == text)
            .ok_or_else(|| serde::de::Error::custom(format!("{text:?} is not a line colour (wire, ink or a 2-letter colour code)")))
    }
}

/// How a wire is drawn: its line, and its labels. Each part is its own to say; one left out is the next layer's.
///
/// A wire type has one, and a potential may say any part over its wire type's.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, schemars::JsonSchema, Merge3)]
#[serde(deny_unknown_fields)]
pub struct LineLook {
    /// What the line is drawn in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_colour: Option<LineColour>,
    /// Continuous, dashed or dash-dot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_type: Option<LineType>,
    /// Its thickness, 0.13 to 2.11 mm.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line_weight: Option<Mm>,
    /// Which lines are labelled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_rule: Option<RouteLabels>,
    /// How a label is drawn.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_form: Option<RouteLabelForm>,
}

impl LineLook {
    /// Whether it says nothing.
    pub fn is_empty(&self) -> bool {
        *self == LineLook::default()
    }

    /// The parts it says, as `(key, stored text)`.
    pub fn entries(&self) -> Vec<(&'static str, String)> {
        use crate::naming::words::Word;
        let said = [
            ("line_colour", self.line_colour.map(|v| v.word().to_string())),
            ("line_type", self.line_type.map(|v| v.word().to_string())),
            ("line_weight", self.line_weight.map(|v| v.0.to_string())),
            ("label_rule", self.label_rule.map(|v| v.word().to_string())),
            ("label_form", self.label_form.map(|v| v.word().to_string())),
        ];
        said.into_iter().filter_map(|(k, v)| Some((k, v?))).collect()
    }
}

crate::word_enum! {
    /// What a wire type's amps are for.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum AmpsAre {
        /// Carried all day: what a check reads.
        Continuous,
        /// Carried for a short time only: shown, and read by no check.
        Peak,
    }
}

/// The longest part number, manufacturer or description.
pub(crate) const MAX_PART_TEXT: usize = 64;

/// A conductor's datasheet rating: shared by wire types and cable
/// types.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConductorRating {
    /// The rated current at `rated_at`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rated_current: Option<Amps>,
    /// The ambient temperature the rated current is given at.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rated_at: Option<Celsius>,
    /// The conductor's highest operating temperature.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_temperature: Option<Celsius>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<Material>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conductor_class: Option<ConductorClass>,
}

impl ConductorRating {
    /// Whether it sets nothing.
    pub fn is_empty(&self) -> bool {
        *self == ConductorRating::default()
    }
}

/// A field of a wire type's ferrule: its key on the type, and the key of the part field it is.
macro_rules! ferrule {
    ($key:literal) => {
        (concat!("ferrule_", $key), $key)
    };
}

/// The fields of a wire type's ferrule, in order: each one's key on the type (`ferrule_manufacturer_part_no`), and the key of its
/// [`PartLine`] field.
pub const FERRULE: [(&str, &str); 8] = [
    ferrule!("manufacturer"),
    ferrule!("manufacturer_part_no"),
    ferrule!("supplier"),
    ferrule!("supplier_part_no"),
    ferrule!("description"),
    ferrule!("datasheet"),
    ferrule!("link"),
    ferrule!("pack_size"),
];

/// A wire type: what a standard, a project or the built-in data says about one
/// wire type. `None` inherits.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WireType {
    /// The potential this type is the default for (a row of the potentials table; one type per potential).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub potential: Option<crate::naming::id::PotentialId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<WireSize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colours: Option<Colours>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub insulation: Option<Insulation>,
    /// How its wires are drawn.
    #[serde(default, skip_serializing_if = "LineLook::is_empty")]
    pub look: LineLook,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer_part_no: Option<Text<MAX_PART_TEXT>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer: Option<Text<MAX_PART_TEXT>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<Text<MAX_PART_TEXT>>,
    /// Extra length per wire for the cut list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allowance: Option<Metres>,
    /// The manufacturer's page or document about it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub datasheet: Option<WebAddress>,
    /// The company's own place for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<WebAddress>,
    /// The lengths its reels are sold in, in metres.
    #[serde(default, skip_serializing_if = "crate::objects::bom::PackSizes::is_empty")]
    pub pack_size: crate::objects::bom::PackSizes,
    /// Whether the BOM lists its wires; blank: as the BOM's setup says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_bom: Option<bool>,
    /// The ferrule its wires are ended with, one at each end that lands on a point: a consumable. Left out: none is bought.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ferrule: Option<PartLine>,
    #[serde(default, skip_serializing_if = "ConductorRating::is_empty")]
    pub rating: ConductorRating,
    /// Its rated voltage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rated_voltage: Option<CableVoltage>,
    /// What the amps of its sizes are for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amps_are: Option<AmpsAre>,
    /// The sizes it is made in.
    #[serde(default, skip_serializing_if = "WireSizes::is_empty")]
    pub sizes: WireSizes,
}

impl WireType {
    /// The fields it sets, as `(key, stored text)`, in field order: for messages and the
    /// inspector.
    pub fn entries(&self) -> Vec<(&'static str, String)> {
        let r = &self.rating;
        let mut out: Vec<(&'static str, String)> = Vec::new();
        let mut put = |k: &'static str, v: Option<String>| {
            if let Some(v) = v {
                out.push((k, v));
            }
        };
        put("potential", self.potential.as_ref().map(ToString::to_string));
        put("size", self.size.map(|v| v.to_string()));
        put("colours", self.colours.as_ref().map(ToString::to_string));
        put("insulation", self.insulation.map(|v| crate::naming::words::Word::word(v).to_string()));
        for (key, v) in self.look.entries() {
            put(key, Some(v));
        }
        put("manufacturer_part_no", self.manufacturer_part_no.as_ref().map(ToString::to_string));
        put("manufacturer", self.manufacturer.as_ref().map(ToString::to_string));
        put("datasheet", self.datasheet.as_ref().map(ToString::to_string));
        put("link", self.link.as_ref().map(ToString::to_string));
        put("description", self.description.as_ref().map(ToString::to_string));
        put("allowance", self.allowance.map(|v| v.0.to_string()));
        put("pack_size", (!self.pack_size.is_empty()).then(|| self.pack_size.to_string()));
        put("on_bom", self.on_bom.map(|v| crate::naming::words::flag_word(v).to_string()));
        for (key, part) in FERRULE {
            put(key, self.ferrule.as_ref().and_then(|f| f.text(part)));
        }
        put("rated_current", r.rated_current.map(|v| v.0.to_string()));
        put("rated_at", r.rated_at.map(|v| v.0.to_string()));
        put("max_temperature", r.max_temperature.map(|v| v.0.to_string()));
        put("material", r.material.map(|v| crate::naming::words::Word::word(v).to_string()));
        put("conductor_class", r.conductor_class.map(|v| crate::naming::words::Word::word(v).to_string()));
        put("rated_voltage", self.rated_voltage.map(|v| v.to_string()));
        put("amps_are", self.amps_are.map(|v| crate::naming::words::Word::word(v).to_string()));
        for l in self.sizes.lines() {
            put("sizes", Some(l.to_string()));
        }
        out
    }
}
