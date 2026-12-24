//! Required fields: which fields a complete object needs, and the names fields are shown by.
//!
//! [`FieldId`] names each checkable field of docs/reference/fields.md (identity fields, always
//! needed, are not in it). A [`FieldRule`] sets either half or both; [`FieldRules`] is held by the
//! project's standard (the company's values) and by the project ([`crate::ProjectSettings`]), and
//! each half resolves Project, then Standard, then the built-in ([`FieldId::builtin_required`], the
//! field's own label). A blank field is always valid to store: Required only lists it in Checks.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// A display name: 1 to 40 characters, no control characters.
pub type FieldName = crate::naming::text::Text<40>;

crate::word_enum! {
    /// The object type a field belongs to: Settings ▸ Checks' groups, in its order.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum Object {
        Device,
        Part,
        Item,
        PanelPart,
        Wire,
        Cable,
        CableType,
        Strip,
        Connector,
        Plc,
        Page,
        Designation,
    }
}

impl Object {
    /// The group's heading (an English key).
    pub fn label(self) -> &'static str {
        match self {
            Object::Device => "Device",
            Object::Part => "Device part, accessory",
            Object::Item => "Loose BOM item",
            Object::PanelPart => "Enclosure, rail, trunking",
            Object::Wire => "Wire",
            Object::Cable => "Cable",
            Object::CableType => "Cable type",
            Object::Strip => "Terminal strip",
            Object::Connector => "Connector",
            Object::Plc => "PLC node, slot, channel",
            Object::Page => "Page",
            Object::Designation => "Location, function",
        }
    }
}

/// One row per field: variant, object, word (persisted: never renamed), label (an English key),
/// built-in Required.
macro_rules! field_ids {
    ($($variant:ident, $object:ident, $word:literal, $label:literal, $required:literal;)*) => {
        /// A field that may be required or renamed.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum FieldId {
            $($variant,)*
        }

        impl FieldId {
            /// Every field, in Settings ▸ Checks' order.
            pub const ALL: [FieldId; [$(stringify!($variant)),*].len()] = [$(FieldId::$variant),*];

            /// Its object type.
            pub fn object(self) -> Object {
                match self {
                    $(FieldId::$variant => Object::$object,)*
                }
            }

            /// Its word, `part.order_code`: how it is written in the file and typed in commands.
            pub fn word(self) -> &'static str {
                match self {
                    $(FieldId::$variant => $word,)*
                }
            }

            /// Its own name (an English key): the one source of the words a person sees for the field
            /// (docs/reference/fields.md, "Shown names"). A name two fields share says the same thing of two
            /// items; [`FieldId::item`] says which where a list has no heading.
            pub const fn label(self) -> &'static str {
                match self {
                    $(FieldId::$variant => $label,)*
                }
            }

            /// Whether it is required when no level says (docs/reference/fields.md).
            pub fn builtin_required(self) -> bool {
                match self {
                    $(FieldId::$variant => $required,)*
                }
            }
        }
    };
}

#[rustfmt::skip]
field_ids! {
    DeviceDescription, Device, "device.description", "Description", true;
    DeviceLocation, Device, "device.location", "Location", true;
    DeviceFunction, Device, "device.function", "Function", true;
    DeviceRating, Device, "device.rating", "Rating", true;
    DeviceTypeText, Device, "device.type_text", "Type text", false;
    DeviceDatasheet, Device, "device.datasheet", "Datasheet", false;

    PartMaker, Part, "part.maker", "Manufacturer", true;
    PartNumber, Part, "part.part_number", "Manufacturer Part No", true;
    PartSupplier, Part, "part.supplier", "Supplier", false;
    PartOrderCode, Part, "part.order_code", "Supplier Part No", false;
    PartDescription, Part, "part.description", "Description", false;
    AccessoryDescription, Part, "accessory.description", "Description", true;
    PartQuantity, Part, "part.quantity", "Qty", true;
    PartUnit, Part, "part.unit", "Unit", true;
    PartPack, Part, "part.pack", "Pack size", false;

    ItemDescription, Item, "item.description", "Description", true;
    ItemMaker, Item, "item.maker", "Manufacturer", true;
    ItemNumber, Item, "item.part_number", "Manufacturer Part No", true;
    ItemSupplier, Item, "item.supplier", "Supplier", false;
    ItemOrderCode, Item, "item.order_code", "Supplier Part No", false;
    ItemQuantity, Item, "item.quantity", "Qty", true;
    ItemUnit, Item, "item.unit", "Unit", true;
    ItemPack, Item, "item.pack", "Pack size", false;
    ItemLocation, Item, "item.location", "Location", false;
    ItemFunction, Item, "item.function", "Function", false;

    PanelMaker, PanelPart, "panel.maker", "Manufacturer", false;
    PanelNumber, PanelPart, "panel.part_number", "Manufacturer Part No", false;
    PanelSupplier, PanelPart, "panel.supplier", "Supplier", false;
    PanelOrderCode, PanelPart, "panel.order_code", "Supplier Part No", false;
    PanelDescription, PanelPart, "panel.description", "Description", false;
    PanelPack, PanelPart, "panel.pack", "Pack size", false;

    WireNumber, Wire, "wire.number", "Wire number", true;
    WireType, Wire, "wire.type", "Wire type", false;
    WireSize, Wire, "wire.size", "Size", true;
    WireColours, Wire, "wire.colours", "Colours", true;
    WirePotential, Wire, "wire.potential", "Potential", false;

    CableDescription, Cable, "cable.description", "Description", false;
    CableType, Cable, "cable.type", "Cable type", true;
    CableCores, Cable, "cable.cores", "Cores", true;
    CableShield, Cable, "cable.shield", "Shield", false;
    CableLength, Cable, "cable.length", "Run length", true;
    CableMaker, Cable, "cable.maker", "Manufacturer", true;
    CableNumber, Cable, "cable.part_number", "Manufacturer Part No", true;
    CableSupplier, Cable, "cable.supplier", "Supplier", false;
    CableOrderCode, Cable, "cable.order_code", "Supplier Part No", false;
    CableEndLocation, Cable, "cable.end_location", "End location", true;
    CableGland, Cable, "cable.gland", "Gland", false;

    TypeMaker, CableType, "cable_type.maker", "Manufacturer", true;
    TypeNumber, CableType, "cable_type.part_number", "Manufacturer Part No", true;
    TypeSupplier, CableType, "cable_type.supplier", "Supplier", false;
    TypeOrderCode, CableType, "cable_type.order_code", "Supplier Part No", false;
    TypeDescription, CableType, "cable_type.description", "Description", false;
    TypeSize, CableType, "cable_type.size", "Size", true;
    TypeCores, CableType, "cable_type.cores", "Cores offered", true;
    TypeColours, CableType, "cable_type.colours", "Core colours", true;
    TypeShield, CableType, "cable_type.shield", "Shield", false;
    TypeGland, CableType, "cable_type.gland", "Gland", false;
    TypeDiameter, CableType, "cable_type.outer_diameter", "Outer diameter", false;

    StripOffer, Strip, "strip.offer", "Offer", false;
    StripMaker, Strip, "strip.maker", "Manufacturer", true;
    StripNumber, Strip, "strip.part_number", "Manufacturer Part No", true;
    StripSupplier, Strip, "strip.supplier", "Supplier", false;
    StripOrderCode, Strip, "strip.order_code", "Supplier Part No", false;
    StripLevelLabel, Strip, "strip.level_label", "Label per level", false;
    StripAccessoryNumber, Strip, "strip.accessory_part_number", "Manufacturer Part No", true;

    ConnectorFamily, Connector, "connector.family", "Family", false;
    ConnectorSize, Connector, "connector.size", "Size", false;
    ConnectorLocation, Connector, "connector.half_location", "Location per half", false;

    CardSlot, Plc, "plc.card_slot", "Node and slot number", true;
    CardFunction, Plc, "plc.card_function", "PLC type", true;
    CardAddress, Plc, "plc.card_address", "Slot address", false;
    CardSupply, Plc, "plc.card_supply", "Slot supply", false;
    ChannelText, Plc, "plc.channel_text", "Channel text", true;
    ChannelAddress, Plc, "plc.channel_address", "Channel address", false;
    ChannelTag, Plc, "plc.channel_tag", "PLC variable", false;
    ChannelSafeState, Plc, "plc.channel_safe_state", "Safe state", false;

    PageTitle, Page, "page.title", "Title", true;
    PageFolder, Page, "page.folder", "Folder", false;
    PageType, Page, "page.page_type", "Page type", false;
    PageLocation, Page, "page.location", "Location", false;
    PageFunction, Page, "page.function", "Function", false;

    DesignationDescription, Designation, "designation.description", "Description", true;
    DesignationTag, Designation, "designation.tag", "Tag", false;
}

impl FieldId {
    /// The item within its object the field belongs to, when the object has more than one (an English key): a
    /// strip's terminals and its accessories, a device's accessory.
    pub fn item(self) -> Option<&'static str> {
        match self {
            FieldId::StripMaker | FieldId::StripNumber | FieldId::StripSupplier | FieldId::StripOrderCode => Some("Terminal"),
            FieldId::StripAccessoryNumber | FieldId::AccessoryDescription => Some("Accessory"),
            _ => None,
        }
    }

    /// The field written `word`.
    pub fn parse(word: &str) -> Option<FieldId> {
        FieldId::ALL.into_iter().find(|f| f.word() == word)
    }

    /// The fields of `object`, in order.
    pub fn of(object: Object) -> impl Iterator<Item = FieldId> {
        FieldId::ALL.into_iter().filter(move |f| f.object() == object)
    }
}

impl Serialize for FieldId {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.word())
    }
}

impl<'de> Deserialize<'de> for FieldId {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = <String as Deserialize>::deserialize(d)?;
        FieldId::parse(&text).ok_or_else(|| serde::de::Error::custom(format!("unknown field `{text}`")))
    }
}

/// What one level sets for a field: either half, or both. A rule with neither is never stored.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldRule {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<FieldName>,
}

impl FieldRule {
    /// Whether it sets nothing.
    pub fn is_empty(&self) -> bool {
        self.required.is_none() && self.name.is_none()
    }
}

/// One level's rules, by field.
pub type FieldRules = BTreeMap<FieldId, FieldRule>;

/// A level that holds rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleLevel {
    Standard,
    Project,
}

/// Where a resolved half came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleSource {
    Builtin,
    Standard,
    Project,
}

/// Whether `field` is required, and which level said so: `project` over `standard` over the built-in.
pub fn required(standard: Option<&FieldRules>, project: &FieldRules, field: FieldId) -> (bool, RuleSource) {
    if let Some(r) = project.get(&field).and_then(|r| r.required) {
        return (r, RuleSource::Project);
    }
    if let Some(r) = standard.and_then(|s| s.get(&field)).and_then(|r| r.required) {
        return (r, RuleSource::Standard);
    }
    (field.builtin_required(), RuleSource::Builtin)
}

/// The name a level gives `field`, and which level; `None`: the field's own label.
pub fn name<'a>(standard: Option<&'a FieldRules>, project: &'a FieldRules, field: FieldId) -> Option<(&'a FieldName, RuleSource)> {
    if let Some(n) = project.get(&field).and_then(|r| r.name.as_ref()) {
        return Some((n, RuleSource::Project));
    }
    standard.and_then(|s| s.get(&field)).and_then(|r| r.name.as_ref()).map(|n| (n, RuleSource::Standard))
}
