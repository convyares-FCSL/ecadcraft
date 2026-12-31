//! Required fields: which fields a complete object needs, and the names fields are shown by.
//!
//! [`FieldId`] names each checkable field of docs/reference/fields.md (identity fields, always
//! needed, are not in it). A [`FieldRule`] sets either half or both; [`FieldRules`] is held by the
//! project's standard (the company's values) and by the project ([`crate::ProjectSettings`]), and
//! each half resolves Project, then Standard, then the built-in ([`FieldId::builtin_required`], the
//! field's own label). A blank field is always valid to store: Required only lists it in Checks.
//!
//! The user fields (`device.user_1` to `_5`, and the same for a cable, enclosure, loose item, page, wire, terminal block,
//! connector, PLC node or slot and location) are fields here too: a rule gives one its name, its kind ([`UserFieldKind`]) and
//! whether it prints, and one without a name is not shown.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::objects::user::{UserFieldKind, UserFieldNo};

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
        TerminalBlock,
        Connector,
        Plc,
        Page,
        Designation,
        Project,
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
            Object::TerminalBlock => "Terminal",
            Object::Connector => "Connector",
            Object::Plc => "PLC node, slot, channel",
            Object::Page => "Page",
            Object::Designation => "Location, function",
            Object::Project => "Project",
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

            /// Its word, `part.supplier_part_no`: how it is written in the file and typed in commands.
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
    DeviceDatasheet, Device, "device.datasheet", "Datasheet", false;
    DeviceUser1, Device, "device.user_1", "User field 1", false;
    DeviceUser2, Device, "device.user_2", "User field 2", false;
    DeviceUser3, Device, "device.user_3", "User field 3", false;
    DeviceUser4, Device, "device.user_4", "User field 4", false;
    DeviceUser5, Device, "device.user_5", "User field 5", false;

    PartMaker, Part, "part.manufacturer", "Manufacturer", true;
    ManufacturerPartNo, Part, "part.manufacturer_part_no", "Manufacturer Part No", true;
    PartSupplier, Part, "part.supplier", "Supplier", false;
    PartOrderCode, Part, "part.supplier_part_no", "Supplier Part No", false;
    PartDescription, Part, "part.description", "Description", false;
    AccessoryDescription, Part, "accessory.description", "Description", true;
    PartQuantity, Part, "part.qty", "Qty", true;
    PartUnit, Part, "part.unit", "Unit", true;
    PartPack, Part, "part.pack_size", "Pack size", false;

    ItemTag, Item, "item.tag", "Tag", false;
    ItemDescription, Item, "item.description", "Description", true;
    ItemMaker, Item, "item.manufacturer", "Manufacturer", true;
    ItemNumber, Item, "item.manufacturer_part_no", "Manufacturer Part No", true;
    ItemSupplier, Item, "item.supplier", "Supplier", false;
    ItemOrderCode, Item, "item.supplier_part_no", "Supplier Part No", false;
    ItemQuantity, Item, "item.qty", "Qty", true;
    ItemUnit, Item, "item.unit", "Unit", true;
    ItemPack, Item, "item.pack_size", "Pack size", false;
    ItemLocation, Item, "item.location", "Location", false;
    ItemFunction, Item, "item.function", "Function", false;
    ItemUser1, Item, "item.user_1", "User field 1", false;
    ItemUser2, Item, "item.user_2", "User field 2", false;
    ItemUser3, Item, "item.user_3", "User field 3", false;
    ItemUser4, Item, "item.user_4", "User field 4", false;
    ItemUser5, Item, "item.user_5", "User field 5", false;

    PanelMaker, PanelPart, "panel.manufacturer", "Manufacturer", false;
    PanelNumber, PanelPart, "panel.manufacturer_part_no", "Manufacturer Part No", false;
    PanelSupplier, PanelPart, "panel.supplier", "Supplier", false;
    PanelOrderCode, PanelPart, "panel.supplier_part_no", "Supplier Part No", false;
    PanelDescription, PanelPart, "panel.description", "Description", false;
    PanelPack, PanelPart, "panel.pack_size", "Pack size", false;
    EnclosureUser1, PanelPart, "enclosure.user_1", "User field 1", false;
    EnclosureUser2, PanelPart, "enclosure.user_2", "User field 2", false;
    EnclosureUser3, PanelPart, "enclosure.user_3", "User field 3", false;
    EnclosureUser4, PanelPart, "enclosure.user_4", "User field 4", false;
    EnclosureUser5, PanelPart, "enclosure.user_5", "User field 5", false;

    WireNumber, Wire, "wire.number", "Wire number", true;
    WireType, Wire, "wire.type", "Wire type", false;
    WireSize, Wire, "wire.size", "Size", true;
    WireColours, Wire, "wire.colours", "Colours", true;
    WirePotential, Wire, "wire.potential", "Potential", false;
    WireUser1, Wire, "wire.user_1", "User field 1", false;
    WireUser2, Wire, "wire.user_2", "User field 2", false;
    WireUser3, Wire, "wire.user_3", "User field 3", false;
    WireUser4, Wire, "wire.user_4", "User field 4", false;
    WireUser5, Wire, "wire.user_5", "User field 5", false;

    CableDescription, Cable, "cable.description", "Description", false;
    CableType, Cable, "cable.type", "Cable type", true;
    CableCores, Cable, "cable.cores", "Cores", true;
    CableShield, Cable, "cable.shield", "Shield", false;
    CableLength, Cable, "cable.length", "Run length", true;
    CableMaker, Cable, "cable.manufacturer", "Manufacturer", true;
    CableNumber, Cable, "cable.manufacturer_part_no", "Manufacturer Part No", true;
    CableSupplier, Cable, "cable.supplier", "Supplier", false;
    CableOrderCode, Cable, "cable.supplier_part_no", "Supplier Part No", false;
    CableEndLocation, Cable, "cable.end_location", "End location", true;
    CableGland, Cable, "cable.gland", "Gland", false;
    CableUser1, Cable, "cable.user_1", "User field 1", false;
    CableUser2, Cable, "cable.user_2", "User field 2", false;
    CableUser3, Cable, "cable.user_3", "User field 3", false;
    CableUser4, Cable, "cable.user_4", "User field 4", false;
    CableUser5, Cable, "cable.user_5", "User field 5", false;

    TypeMaker, CableType, "cable_type.manufacturer", "Manufacturer", true;
    TypeNumber, CableType, "cable_type.manufacturer_part_no", "Manufacturer Part No", true;
    TypeSupplier, CableType, "cable_type.supplier", "Supplier", false;
    TypeOrderCode, CableType, "cable_type.supplier_part_no", "Supplier Part No", false;
    TypeDescription, CableType, "cable_type.description", "Description", false;
    TypeSize, CableType, "cable_type.size", "Size", true;
    TypeCores, CableType, "cable_type.cores", "Cores offered", true;
    TypeColours, CableType, "cable_type.colours", "Core colours", true;
    TypeShield, CableType, "cable_type.shield", "Shield", false;
    TypeDiameter, CableType, "cable_type.outer_diameter", "Outer diameter", false;

    StripOffer, Strip, "strip.offer", "Offer", false;
    StripMaker, Strip, "strip.manufacturer", "Manufacturer", true;
    StripNumber, Strip, "strip.manufacturer_part_no", "Manufacturer Part No", true;
    StripSupplier, Strip, "strip.supplier", "Supplier", false;
    StripOrderCode, Strip, "strip.supplier_part_no", "Supplier Part No", false;
    StripLevelLabel, Strip, "strip.level_label", "Label per level", false;
    StripAccessoryNumber, Strip, "strip.accessory_manufacturer_part_no", "Manufacturer Part No", true;

    TerminalBlockUser1, TerminalBlock, "terminal_block.user_1", "User field 1", false;
    TerminalBlockUser2, TerminalBlock, "terminal_block.user_2", "User field 2", false;
    TerminalBlockUser3, TerminalBlock, "terminal_block.user_3", "User field 3", false;
    TerminalBlockUser4, TerminalBlock, "terminal_block.user_4", "User field 4", false;
    TerminalBlockUser5, TerminalBlock, "terminal_block.user_5", "User field 5", false;

    ConnectorFamily, Connector, "connector.family", "Family", false;
    ConnectorSize, Connector, "connector.size", "Size", false;
    ConnectorLocation, Connector, "connector.half_location", "Location per half", false;
    ConnectorUser1, Connector, "connector.user_1", "User field 1", false;
    ConnectorUser2, Connector, "connector.user_2", "User field 2", false;
    ConnectorUser3, Connector, "connector.user_3", "User field 3", false;
    ConnectorUser4, Connector, "connector.user_4", "User field 4", false;
    ConnectorUser5, Connector, "connector.user_5", "User field 5", false;

    SlotNumber, Plc, "plc.slot_number", "Node and slot number", true;
    PlcType, Plc, "plc.plc_type", "PLC type", true;
    SlotAddress, Plc, "plc.slot_address", "Slot address", false;
    ChannelText, Plc, "plc.channel_text", "Channel text", true;
    ChannelAddress, Plc, "plc.channel_address", "Channel address", false;
    PlcVariable, Plc, "plc.plc_variable", "PLC variable", false;
    ChannelSafeState, Plc, "plc.channel_safe_state", "Safe state", false;
    PlcUser1, Plc, "plc.user_1", "User field 1", false;
    PlcUser2, Plc, "plc.user_2", "User field 2", false;
    PlcUser3, Plc, "plc.user_3", "User field 3", false;
    PlcUser4, Plc, "plc.user_4", "User field 4", false;
    PlcUser5, Plc, "plc.user_5", "User field 5", false;

    PageTitle, Page, "page.title", "Description", true;
    PageFolder, Page, "page.folder", "Folder", false;
    PageType, Page, "page.page_type", "Page type", false;
    PageLocation, Page, "page.location", "Location", false;
    PageFunction, Page, "page.function", "Function", false;
    PageUser1, Page, "page.user_1", "User field 1", false;
    PageUser2, Page, "page.user_2", "User field 2", false;
    PageUser3, Page, "page.user_3", "User field 3", false;
    PageUser4, Page, "page.user_4", "User field 4", false;
    PageUser5, Page, "page.user_5", "User field 5", false;

    DesignationDescription, Designation, "designation.description", "Description", true;
    LocationUser1, Designation, "location.user_1", "User field 1", false;
    LocationUser2, Designation, "location.user_2", "User field 2", false;
    LocationUser3, Designation, "location.user_3", "User field 3", false;
    LocationUser4, Designation, "location.user_4", "User field 4", false;
    LocationUser5, Designation, "location.user_5", "User field 5", false;

    ProjectTitle, Project, "project.title", "Project title", false;
    ProjectNumber, Project, "project.project_number", "Project number", false;
    ProjectDrawingNumber, Project, "project.drawing_number", "Drawing number", false;
    ProjectCustomer, Project, "project.customer", "Customer", false;
    ProjectSite, Project, "project.site", "Site", false;
    ProjectCompany, Project, "project.company", "Company", false;
    ProjectStatus, Project, "project.status", "Status", false;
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

    /// The project detail it is, for a field of the project.
    pub fn info(self) -> Option<crate::InfoField> {
        (self.object() == Object::Project).then(|| self.word().strip_prefix("project.").and_then(<crate::InfoField as crate::Word>::parse)).flatten()
    }

    /// Which user field of its object it is, if it is one. Its rule never holds `required`: a user field
    /// with no name is not shown, and one left blank is never listed.
    pub fn user_no(self) -> Option<UserFieldNo> {
        self.word().rsplit_once(".user_").and_then(|(_, n)| <UserFieldNo as crate::Word>::parse(n))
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

/// What one level sets for a field. A rule that sets nothing is never stored; `kind` and `prints` are a user field's alone,
/// and `required` any other's ([`rule_problem`]).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldRule {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<FieldName>,
    /// What a user field's values are; left out where the level says nothing, and at no level it is text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<UserFieldKind>,
    /// Whether a user field is printed without being picked ([`prints`]). Never a device's or a page's: a device's is the
    /// default `text.user_1.show`, and a page's prints where a title block has it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prints: Option<bool>,
}

impl FieldRule {
    /// Whether it sets nothing.
    pub fn is_empty(&self) -> bool {
        self.required.is_none() && self.name.is_none() && self.kind.is_none() && self.prints.is_none()
    }
}

/// Whether a rule says whether user field `field` prints: not a device's, whose default `text.user_1.show` says it, nor a
/// page's, which prints where a title block has it.
pub fn rule_has_prints(field: FieldId) -> bool {
    field.user_no().is_some() && !matches!(field.object(), Object::Device | Object::Page)
}

/// Why `rule` is none that `field` can have, if it is not: it sets nothing, it says whether a user field is required, or it
/// gives a kind or a print choice to a field that has none.
pub fn rule_problem(field: FieldId, rule: &FieldRule) -> Option<String> {
    if rule.is_empty() {
        return Some(format!("an empty rule for {} is stored as none", field.word()));
    }
    if field.user_no().is_some() && rule.required.is_some() {
        return Some(format!("{} is a user field: it has a name and is never required", field.word()));
    }
    if field.user_no().is_none() && rule.kind.is_some() {
        return Some(format!("{} is no user field: it has no kind of its own", field.word()));
    }
    if rule.prints.is_some() && !rule_has_prints(field) {
        return Some(format!("{} has no print choice in its rule", field.word()));
    }
    rule.kind.as_ref().and_then(UserFieldKind::problem).map(|p| format!("{}: {p}", field.word()))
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

/// The kind of user field `field`, and which level said so: `project` over `standard`, else text.
pub fn kind<'a>(standard: Option<&'a FieldRules>, project: &'a FieldRules, field: FieldId) -> (&'a UserFieldKind, RuleSource) {
    if let Some(k) = project.get(&field).and_then(|r| r.kind.as_ref()) {
        return (k, RuleSource::Project);
    }
    match standard.and_then(|s| s.get(&field)).and_then(|r| r.kind.as_ref()) {
        Some(k) => (k, RuleSource::Standard),
        None => (&UserFieldKind::Text, RuleSource::Builtin),
    }
}

/// Whether user field `field` prints as its rules say, and which level said so: `project` over `standard`, else not.
pub fn prints(standard: Option<&FieldRules>, project: &FieldRules, field: FieldId) -> (bool, RuleSource) {
    if let Some(p) = project.get(&field).and_then(|r| r.prints) {
        return (p, RuleSource::Project);
    }
    standard.and_then(|s| s.get(&field)).and_then(|r| r.prints).map_or((false, RuleSource::Builtin), |p| (p, RuleSource::Standard))
}
