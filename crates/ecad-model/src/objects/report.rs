//! Reports: a list ECAD knows with the choices made on it kept: what it lists, its columns, which rows, their order, their
//! headings and the place it is of.
//!
//! # Semantics
//! - A [`Report`] holds the choices alone. Its rows, its count and its sheets are worked out from the project whenever it is
//!   shown, printed or written, and never stored. The screen, the page in the book and the files all read the same report.
//! - What a report lists says which columns there are ([`Lists`]): a wire list cannot name a column of another list.
//! - **Ready-made reports** ([`ready_made`]) are the same record, shipped filled in, each under an id that is the same in every
//!   project. The project stores one only once it is changed; without its record it is as shipped ([`report`]).
//! - The reports are kept in `Document.reports`: `CreateReport` and `DeleteReport` record a whole report, `ModifyReport` its
//!   choices before and after. Deleting the record of a ready-made one brings back what is shipped.
//! - A report names a location by its id, so it follows a new tag. One that is no longer in the project lists nothing.
//!
//! This module excludes working the rows out (`ecad-electrical`'s `reports`).

use std::borrow::Cow;
use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::Document;
use crate::naming::id::{LocationId, ReportId};
use crate::naming::text::Text;
use crate::naming::words::Word;
use crate::objects::fields::FieldId;

/// What a cell says where its column does not apply to its row. A blank cell is one still to be filled.
pub const NOT_APPLICABLE: &str = "- - -";

/// A report's name.
pub type ReportName = Text<40>;
/// A column heading of a person's own.
pub type ReportHeading = Text<40>;
/// A value a row is compared with.
pub type FilterValue = Text<200>;

/// Most columns a report is sorted by.
pub const MAX_SORT: usize = 3;

crate::word_enum! {
    /// A column of the wire list, by what it shows. Its word is its key in an agent's rows.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum WireColumn {
        WireNumber,
        From,
        /// The device its From end lands on.
        FromDevice,
        FromLocation,
        To,
        /// The device its To end lands on.
        ToDevice,
        ToLocation,
        CrossSection,
        Colour,
        Potential,
        WireType,
        /// The run length, in metres.
        Length,
        /// The cable it is a core of, or the terminal strip it is a wire bridge of.
        Cable,
        Core,
        /// The ferrule its wire type names.
        Ferrule,
        Page,
        #[strum(serialize = "wire.user_1")]
        User1,
        #[strum(serialize = "wire.user_2")]
        User2,
        #[strum(serialize = "wire.user_3")]
        User3,
        #[strum(serialize = "wire.user_4")]
        User4,
        #[strum(serialize = "wire.user_5")]
        User5,
    }
}

impl WireColumn {
    /// The column's header.
    pub fn header(self) -> &'static str {
        match self {
            WireColumn::WireNumber => "Wire number",
            WireColumn::From => "From",
            WireColumn::FromDevice => "From device",
            WireColumn::FromLocation => "From location",
            WireColumn::To => "To",
            WireColumn::ToDevice => "To device",
            WireColumn::ToLocation => "To location",
            WireColumn::CrossSection => FieldId::WireSize.label(),
            WireColumn::Colour => "Colour",
            WireColumn::Potential => "Potential",
            WireColumn::WireType => FieldId::WireType.label(),
            WireColumn::Length => "Length (m)",
            WireColumn::Cable => "Cable",
            WireColumn::Core => "Core",
            WireColumn::Ferrule => "Ferrules",
            WireColumn::Page => "Page",
            // Shown only with a name of its own, which heads it.
            WireColumn::User1 | WireColumn::User2 | WireColumn::User3 | WireColumn::User4 | WireColumn::User5 => {
                self.user_field().map_or("", FieldId::word)
            }
        }
    }

    /// The user field the column shows, if it is one.
    pub fn user_field(self) -> Option<FieldId> {
        FieldId::parse(self.word()).filter(|f| f.user_no().is_some())
    }
}

crate::word_enum! {
    /// The level of locations a report is rolled up to: every location its own, or the locations
    /// under one of that level read as that one.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum RollUp {
        #[default]
        All,
        #[strum(serialize = "1")]
        One,
        #[strum(serialize = "2")]
        Two,
        #[strum(serialize = "3")]
        Three,
        #[strum(serialize = "4")]
        Four,
        #[strum(serialize = "5")]
        Five,
        #[strum(serialize = "6")]
        Six,
        #[strum(serialize = "7")]
        Seven,
        #[strum(serialize = "8")]
        Eight,
    }
}

impl RollUp {
    /// The level it stops at, from 1; `None`: every one.
    pub fn level(self) -> Option<usize> {
        <RollUp as crate::Word>::ALL.iter().position(|r| *r == self).filter(|n| *n > 0)
    }

    /// Whether it is every location its own.
    pub fn is_all(&self) -> bool {
        *self == RollUp::All
    }
}

/// A column by its word, for what is said of a report before the list it is of is known. The list then reads it
/// ([`Lists::with`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ColumnWord(Cow<'static, str>);

impl ColumnWord {
    pub fn of<C: Word>(column: C) -> ColumnWord {
        ColumnWord(Cow::Borrowed(column.word()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The columns of one list a report can be of. Each list has a type of its own, so a report cannot name a column of another
/// list.
pub trait ListColumn: Word + PartialEq + std::fmt::Debug {
    /// The ready-made report of the list: what its page shows with nothing chosen.
    const READY_MADE: ReportId;

    /// The choices of `lists`, when it is this list.
    fn choices(lists: &Lists) -> Option<&Choices<Self>>;
}

impl ListColumn for WireColumn {
    const READY_MADE: ReportId = WIRE_LIST;

    fn choices(lists: &Lists) -> Option<&Choices<Self>> {
        if let Lists::Wires(c) = lists { Some(c) } else { None }
    }
}

impl ListColumn for WireTypeColumn {
    const READY_MADE: ReportId = WIRE_TYPES;

    fn choices(lists: &Lists) -> Option<&Choices<Self>> {
        if let Lists::WireTypes(c) = lists { Some(c) } else { None }
    }
}

impl ListColumn for FuseColumn {
    const READY_MADE: ReportId = FUSES;

    fn choices(lists: &Lists) -> Option<&Choices<Self>> {
        if let Lists::Fuses(c) = lists { Some(c) } else { None }
    }
}

impl ListColumn for CableColumn {
    const READY_MADE: ReportId = CABLE_LIST;

    fn choices(lists: &Lists) -> Option<&Choices<Self>> {
        if let Lists::Cables(c) = lists { Some(c) } else { None }
    }
}

impl ListColumn for PartColumn {
    const READY_MADE: ReportId = PARTS_LIST;

    fn choices(lists: &Lists) -> Option<&Choices<Self>> {
        if let Lists::Parts(c) = lists { Some(c) } else { None }
    }
}

impl ListColumn for ConnectorColumn {
    const READY_MADE: ReportId = CONNECTOR_PLAN;

    fn choices(lists: &Lists) -> Option<&Choices<Self>> {
        if let Lists::ConnectorPins(c) = lists { Some(c) } else { None }
    }
}

impl ListColumn for DeviceColumn {
    const READY_MADE: ReportId = DEVICE_LIST;

    fn choices(lists: &Lists) -> Option<&Choices<Self>> {
        if let Lists::Devices(c) = lists { Some(c) } else { None }
    }
}

impl ListColumn for TerminalColumn {
    const READY_MADE: ReportId = TERMINAL_LIST;

    fn choices(lists: &Lists) -> Option<&Choices<Self>> {
        if let Lists::Terminals(c) = lists { Some(c) } else { None }
    }
}

impl ListColumn for ChannelColumn {
    const READY_MADE: ReportId = IO_LIST;

    fn choices(lists: &Lists) -> Option<&Choices<Self>> {
        if let Lists::PlcChannels(c) = lists { Some(c) } else { None }
    }
}

impl ListColumn for CableTypeColumn {
    const READY_MADE: ReportId = CABLE_TYPES;

    fn choices(lists: &Lists) -> Option<&Choices<Self>> {
        if let Lists::CableTypes(c) = lists { Some(c) } else { None }
    }
}

crate::word_enum! {
    /// A column of the cable type list, by what it shows.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum CableTypeColumn {
        /// The cable type's name.
        Type,
        Description,
        Manufacturer,
        ManufacturerPartNo,
        Supplier,
        SupplierPartNo,
        /// The sum of its cables' lengths.
        UsedLength,
        /// How many cables have it.
        Cables,
    }
}

crate::word_enum! {
    /// A column of the wire type list, by what it shows. Its word is its key in an agent's rows.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum WireTypeColumn {
        WireType,
        Description,
        Manufacturer,
        ManufacturerPartNo,
        Size,
        Colour,
        /// How many wires are of it.
        Wires,
        /// The sum of the lengths typed on them.
        RunLength,
        /// The metres the BOM counts.
        Estimate,
    }
}

crate::word_enum! {
    /// A column of the fuse list, by what it shows.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum FuseColumn {
        /// The row's number in the list.
        Item,
        /// The fuse, or a fuse bank's output.
        Fuse,
        /// What it supplies.
        Description,
        /// What the fuse insert is.
        DeviceType,
        Rating,
        Manufacturer,
        ManufacturerPartNo,
        Supplier,
        SupplierPartNo,
        Location,
    }
}

crate::word_enum! {
    /// A column of the cable list, by what it shows.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum CableColumn {
        Tag,
        /// Its cable type's name, else its type as typed.
        Type,
        /// Its own words, else its part line's.
        Description,
        Cores,
        /// The location of its From end.
        FromLocation,
        ToLocation,
        /// How many of its cores are used.
        Used,
        /// Its cores less the used ones.
        Spare,
        /// Its From end: the location and the devices there.
        From,
        To,
        Manufacturer,
        ManufacturerPartNo,
        Supplier,
        SupplierPartNo,
        /// Its length, in metres.
        Length,
        /// Each end's gland size.
        Glands,
        Shield,
        /// Where each end is planned to go.
        PlannedFrom,
        PlannedTo,
        /// Whether it is on a page.
        Drawn,
        #[strum(serialize = "cable.user_1")]
        User1,
        #[strum(serialize = "cable.user_2")]
        User2,
        #[strum(serialize = "cable.user_3")]
        User3,
        #[strum(serialize = "cable.user_4")]
        User4,
        #[strum(serialize = "cable.user_5")]
        User5,
    }
}

impl CableColumn {
    /// The column's header.
    pub fn header(self) -> &'static str {
        match self {
            CableColumn::Tag => "Tag",
            CableColumn::Type => FieldId::CableType.label(),
            CableColumn::Description => FieldId::CableDescription.label(),
            CableColumn::Cores => "Cores",
            CableColumn::FromLocation => "From location",
            CableColumn::ToLocation => "To location",
            CableColumn::Used => "Used",
            CableColumn::Spare => "Spare",
            CableColumn::From => "From",
            CableColumn::To => "To",
            CableColumn::Manufacturer => FieldId::CableMaker.label(),
            CableColumn::ManufacturerPartNo => FieldId::CableNumber.label(),
            CableColumn::Supplier => FieldId::CableSupplier.label(),
            CableColumn::SupplierPartNo => FieldId::CableOrderCode.label(),
            CableColumn::Length => "Length (m)",
            CableColumn::Glands => "Glands",
            CableColumn::Shield => "Shield",
            CableColumn::PlannedFrom => "Planned from",
            CableColumn::PlannedTo => "Planned to",
            CableColumn::Drawn => "Drawn",
            // Shown only with a name of its own, which heads it.
            CableColumn::User1 | CableColumn::User2 | CableColumn::User3 | CableColumn::User4 | CableColumn::User5 => {
                self.user_field().map_or("", FieldId::word)
            }
        }
    }

    /// The user field the column shows, if it is one.
    pub fn user_field(self) -> Option<FieldId> {
        match self {
            CableColumn::User1 => Some(FieldId::CableUser1),
            CableColumn::User2 => Some(FieldId::CableUser2),
            CableColumn::User3 => Some(FieldId::CableUser3),
            CableColumn::User4 => Some(FieldId::CableUser4),
            CableColumn::User5 => Some(FieldId::CableUser5),
            _ => None,
        }
    }
}

crate::word_enum! {
    /// A column of the parts list, by what it shows.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum PartColumn {
        /// The row's number in the list, which a BOM ref on a drawing points to.
        Item,
        /// The tags of what has the part.
        Tags,
        /// The same, three or more in a row as the first and the last (`-X1…-X5`).
        TagRuns,
        Description,
        /// What the part is on its device: its main part, or what an accessory is.
        PartType,
        Manufacturer,
        ManufacturerPartNo,
        Supplier,
        SupplierPartNo,
        /// With its unit, where no column shows the unit.
        Qty,
        /// What to buy.
        OrderQty,
        Unit,
        PackSize,
        Location,
        Function,
        DeviceType,
        Datasheet,
        Link,
        /// Whether it is among the Consumables.
        Consumable,
        /// The group a person put it in.
        ItemGroup,
        /// The length one piece is sold in, in metres.
        StockLength,
        /// The cuts to make from the pieces, longest first.
        CutLengths,
        RatingApparentPower,
        RatingBackplaneCapacity,
        RatingBackplaneCurrentDrawn,
        RatingBreaking,
        RatingChannels,
        RatingClass,
        RatingColour,
        RatingConditionalShortCircuit,
        RatingConnection,
        RatingControl,
        RatingCrossSectionMax,
        RatingCurrent,
        RatingCurrentRange,
        RatingCurve,
        RatingDuty,
        RatingEfficiency,
        RatingEfficiencyClass,
        RatingFrequency,
        RatingImpedanceVoltage,
        RatingInputCurrent,
        RatingInsulationClass,
        RatingInsulationVoltage,
        RatingIpRating,
        RatingMotor,
        RatingNoLoadCurrent,
        RatingOperationalVoltage,
        RatingOutputCurrent,
        RatingOutputs,
        RatingPhases,
        RatingPoles,
        RatingPower,
        RatingPowerFactor,
        RatingResidual,
        RatingResidualType,
        RatingSettings,
        RatingSignal,
        RatingSize,
        RatingSpeed,
        RatingStarting,
        RatingSupply,
        RatingThermalCurrent,
        RatingTripClass,
        RatingVoltage,
        RatingVoltages,
        #[strum(serialize = "device.user_1")]
        DeviceUser1,
        #[strum(serialize = "device.user_2")]
        DeviceUser2,
        #[strum(serialize = "device.user_3")]
        DeviceUser3,
        #[strum(serialize = "device.user_4")]
        DeviceUser4,
        #[strum(serialize = "device.user_5")]
        DeviceUser5,
        #[strum(serialize = "item.user_1")]
        ItemUser1,
        #[strum(serialize = "item.user_2")]
        ItemUser2,
        #[strum(serialize = "item.user_3")]
        ItemUser3,
        #[strum(serialize = "item.user_4")]
        ItemUser4,
        #[strum(serialize = "item.user_5")]
        ItemUser5,
        #[strum(serialize = "enclosure.user_1")]
        EnclosureUser1,
        #[strum(serialize = "enclosure.user_2")]
        EnclosureUser2,
        #[strum(serialize = "enclosure.user_3")]
        EnclosureUser3,
        #[strum(serialize = "enclosure.user_4")]
        EnclosureUser4,
        #[strum(serialize = "enclosure.user_5")]
        EnclosureUser5,
        #[strum(serialize = "cable.user_1")]
        CableUser1,
        #[strum(serialize = "cable.user_2")]
        CableUser2,
        #[strum(serialize = "cable.user_3")]
        CableUser3,
        #[strum(serialize = "cable.user_4")]
        CableUser4,
        #[strum(serialize = "cable.user_5")]
        CableUser5,
    }
}

impl PartColumn {
    /// The rating field the column shows, if it is one.
    pub fn rating(self) -> Option<&'static str> {
        self.word().strip_prefix("rating_")
    }

    /// The user field the column shows, if it is one: of the devices, and of whatever else has a field of that name.
    pub fn user_field(self) -> Option<FieldId> {
        FieldId::parse(self.word()).filter(|f| f.user_no().is_some())
    }
}

crate::word_enum! {
    /// A column of the list of connector pins, by what it shows: the socket's, the pin, then the plug's, mirrored about the pin.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ConnectorColumn {
        /// The connector's tag.
        Connector,
        /// The socket half's location.
        SocketLocation,
        /// What the socket's wires come from.
        SocketFrom,
        /// The cable its wire is a core of, and which core.
        SocketCable,
        SocketCore,
        SocketSize,
        SocketColour,
        SocketWireNumber,
        /// The pin, by the connector's tag and its name (`-X10:1`).
        Pin,
        /// What the pin carries.
        PinDescription,
        PlugWireNumber,
        PlugColour,
        PlugSize,
        PlugCore,
        PlugCable,
        /// Where the plug's wires go.
        PlugTo,
        PlugLocation,
        /// The potential on the pin.
        Potential,
        /// Where the pin is drawn.
        Page,
        #[strum(serialize = "connector.user_1")]
        User1,
        #[strum(serialize = "connector.user_2")]
        User2,
        #[strum(serialize = "connector.user_3")]
        User3,
        #[strum(serialize = "connector.user_4")]
        User4,
        #[strum(serialize = "connector.user_5")]
        User5,
    }
}

impl ConnectorColumn {
    /// The column's header.
    pub fn header(self) -> &'static str {
        match self {
            ConnectorColumn::Connector => "Connector",
            ConnectorColumn::Pin => "Pin",
            ConnectorColumn::PinDescription => "Description",
            ConnectorColumn::SocketFrom => "Socket: from",
            ConnectorColumn::SocketWireNumber => "Socket wire",
            ConnectorColumn::SocketSize => "Socket size",
            ConnectorColumn::SocketColour => "Socket colour",
            ConnectorColumn::SocketCable => "Socket cable",
            ConnectorColumn::SocketCore => "Socket core",
            ConnectorColumn::SocketLocation => "Socket location",
            ConnectorColumn::PlugTo => "Plug: to",
            ConnectorColumn::PlugWireNumber => "Plug wire",
            ConnectorColumn::PlugSize => "Plug size",
            ConnectorColumn::PlugColour => "Plug colour",
            ConnectorColumn::PlugCable => "Plug cable",
            ConnectorColumn::PlugCore => "Plug core",
            ConnectorColumn::PlugLocation => "Plug location",
            ConnectorColumn::Potential => "Potential",
            ConnectorColumn::Page => "Page",
            // Shown only with a name of its own, which heads it.
            ConnectorColumn::User1 | ConnectorColumn::User2 | ConnectorColumn::User3 | ConnectorColumn::User4 | ConnectorColumn::User5 => {
                self.user_field().map_or("", FieldId::word)
            }
        }
    }

    /// The user field the column shows, if it is one.
    pub fn user_field(self) -> Option<FieldId> {
        FieldId::parse(self.word()).filter(|f| f.user_no().is_some())
    }
}

crate::word_enum! {
    /// A column of the device list, by what it shows.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum DeviceColumn {
        Tag,
        Description,
        DeviceType,
        Function,
        Location,
        /// The main part's.
        Manufacturer,
        ManufacturerPartNo,
        Supplier,
        SupplierPartNo,
        /// How many lines its part set has.
        Parts,
        /// What it is rated or set at.
        Rating,
        /// What it gives off at its rated load, in watts.
        HeatLoss,
        /// Its own size, width by height by depth.
        Size,
        /// What it is mounted on.
        Mounting,
        /// Whether the parts list has its main part.
        InPartsList,
        Symbol,
        /// Where it is drawn, each symbol.
        Page,
        Datasheet,
        Link,
        #[strum(serialize = "device.user_1")]
        User1,
        #[strum(serialize = "device.user_2")]
        User2,
        #[strum(serialize = "device.user_3")]
        User3,
        #[strum(serialize = "device.user_4")]
        User4,
        #[strum(serialize = "device.user_5")]
        User5,
    }
}

impl DeviceColumn {
    /// The user field the column shows, if it is one.
    pub fn user_field(self) -> Option<FieldId> {
        FieldId::parse(self.word()).filter(|f| f.user_no().is_some())
    }
}

crate::word_enum! {
    /// A column of the terminal list, by what it shows: clamp 1's, the terminal, then clamp 2's, mirrored about the terminal.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum TerminalColumn {
        /// The strip's tag.
        Strip,
        /// The strip's location.
        Location,
        /// Where the wires on clamp 1 go.
        Clamp1Target,
        Clamp1Cable,
        Clamp1Core,
        Clamp1Wire,
        /// The terminal's number, with its level where it has several.
        Terminal,
        /// The jumper bars that join it.
        JumperBars,
        /// The wire bridges it is on.
        Bridges,
        /// Those of clamp 2 and any clamp after it.
        Clamp2Wire,
        Clamp2Core,
        Clamp2Cable,
        Clamp2Target,
        Potential,
        TerminalType,
        /// Drawn, free or spare.
        State,
        /// A fuse terminal's.
        Rating,
        Manufacturer,
        ManufacturerPartNo,
        Supplier,
        SupplierPartNo,
        /// Where it is drawn.
        Page,
        #[strum(serialize = "terminal_block.user_1")]
        User1,
        #[strum(serialize = "terminal_block.user_2")]
        User2,
        #[strum(serialize = "terminal_block.user_3")]
        User3,
        #[strum(serialize = "terminal_block.user_4")]
        User4,
        #[strum(serialize = "terminal_block.user_5")]
        User5,
    }
}

impl TerminalColumn {
    /// The user field the column shows, if it is one.
    pub fn user_field(self) -> Option<FieldId> {
        FieldId::parse(self.word()).filter(|f| f.user_no().is_some())
    }
}

crate::word_enum! {
    /// A column of the I/O list, by what it shows: its node's and slot's, then the channel's.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ChannelColumn {
        Node,
        /// The node's location.
        Location,
        Network,
        NetworkAddress,
        /// The slot's number in its node.
        Slot,
        SlotTag,
        PlcType,
        /// The slot's.
        Manufacturer,
        ManufacturerPartNo,
        Channel,
        /// The input or the output address; a channel with both has its input address here.
        Address,
        OutputAddress,
        PlcVariable,
        Description,
        Signal,
        /// What the value of an analogue channel stands for: `0..10 bar`.
        Range,
        /// Outputs only.
        SafeState,
        Safety,
        /// The test pulse it gives or expects.
        TestPulse,
        /// The printed terminals of the channel on its slot.
        Terminal,
        /// The number of the wire on the terminal.
        Wire,
        /// The devices and connection points it goes to.
        GoesTo,
        /// Where the channel is drawn.
        Page,
        /// Used, reserved, spare or not used.
        State,
        /// Whether its address was typed.
        Typed,
        Drawn,
        /// The tag of its signal's kind: `DI`.
        ChannelType,
        NotUsed,
        /// Where its terminals are read from.
        TerminalsFrom,
        #[strum(serialize = "plc.user_1")]
        User1,
        #[strum(serialize = "plc.user_2")]
        User2,
        #[strum(serialize = "plc.user_3")]
        User3,
        #[strum(serialize = "plc.user_4")]
        User4,
        #[strum(serialize = "plc.user_5")]
        User5,
    }
}

impl ChannelColumn {
    /// The user field the column shows, if it is one.
    pub fn user_field(self) -> Option<FieldId> {
        FieldId::parse(self.word()).filter(|f| f.user_no().is_some())
    }
}

crate::word_enum! {
    /// How a report's page draws its rows.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum Form {
        /// A line under each row.
        #[default]
        List,
        /// Boxed by column rules, with the column headings again under each heading.
        Ruled,
    }
}

impl Form {
    /// Whether it is the plain list.
    pub fn is_list(&self) -> bool {
        *self == Form::List
    }
}

/// How a row's value is compared. Capitals make no difference. A value that is not known is blank.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Test {
    Is(FilterValue),
    IsNot(FilterValue),
    Contains(FilterValue),
    IsBlank,
    IsNotBlank,
}

/// One column shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReportColumn<C> {
    pub field: C,
    /// Its heading, where a person changed it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heading: Option<ReportHeading>,
}

/// One line of the filter: rows whose `field` passes `test`, or with no field, rows any column of which does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FilterLine<C> {
    /// The column; left out for any column of the list, those not shown too.
    #[serde(default = "none::<C>", skip_serializing_if = "Option::is_none")]
    pub field: Option<C>,
    pub test: Test,
}

/// One column the rows are sorted by.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SortLine<C> {
    pub field: C,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub descending: bool,
}

/// The column the rows are put under headings by.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GroupLine<C> {
    pub field: C,
    /// Each heading starts a new sheet of the page.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub new_sheet: bool,
}

/// The choices made on a list whose columns are `C`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choices<C> {
    /// The columns, in order.
    pub columns: Vec<ReportColumn<C>>,
    /// Lines that must all hold; left out while there is none.
    #[serde(default = "Vec::new", skip_serializing_if = "Vec::is_empty")]
    pub filter: Vec<FilterLine<C>>,
    /// The columns sorted by, the first first: at most [`MAX_SORT`]; left out while there is none.
    #[serde(default = "Vec::new", skip_serializing_if = "Vec::is_empty")]
    pub sort: Vec<SortLine<C>>,
    #[serde(default = "none", skip_serializing_if = "Option::is_none")]
    pub group: Option<GroupLine<C>>,
}

fn none<T>() -> Option<T> {
    None
}

impl<C> Choices<C> {
    /// The same choices of columns named otherwise.
    ///
    /// # Errors
    /// The first column `f` does not know.
    fn map<D, E>(&self, f: impl Fn(&C) -> Result<D, E>) -> Result<Choices<D>, E> {
        Ok(Choices {
            columns: self.columns.iter().map(|c| Ok(ReportColumn { field: f(&c.field)?, heading: c.heading.clone() })).collect::<Result<_, E>>()?,
            filter: self
                .filter
                .iter()
                .map(|l| Ok(FilterLine { field: l.field.as_ref().map(&f).transpose()?, test: l.test.clone() }))
                .collect::<Result<_, E>>()?,
            sort: self.sort.iter().map(|s| Ok(SortLine { field: f(&s.field)?, descending: s.descending })).collect::<Result<_, E>>()?,
            group: self.group.as_ref().map(|g| Ok(GroupLine { field: f(&g.field)?, new_sheet: g.new_sheet })).transpose()?,
        })
    }
}

impl<C: Word> Choices<C> {
    /// The choices with each column by its word.
    pub fn words(&self) -> Choices<ColumnWord> {
        let word = |c: &C| Ok::<_, std::convert::Infallible>(ColumnWord::of(*c));
        match self.map(word) {
            Ok(c) => c,
            Err(never) => match never {},
        }
    }

    /// The choices `said` by word.
    ///
    /// # Errors
    /// A word that is no column of the list.
    fn read(said: &Choices<ColumnWord>) -> Result<Choices<C>, NoColumn> {
        said.map(|w| C::parse(w.as_str()).ok_or_else(|| NoColumn { word: w.clone(), columns: C::WORDS }))
    }
}

/// A word that is no column of the list a report is of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoColumn {
    pub word: ColumnWord,
    /// The words of the list's columns.
    pub columns: &'static [&'static str],
}

/// What a report lists, with the choices made on it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lists {
    /// Every wire from end to end. A busbar's runs are no wires to connect and are on no wire list.
    Wires(Choices<WireColumn>),
    /// Every cable type the cables take, with their lengths added up. In a place: of the cables with an end in it.
    CableTypes(Choices<CableTypeColumn>),
    /// Every wire type, size and colour the wires to cut have, with their lengths added up. A cable's cores are not in it.
    WireTypes(Choices<WireTypeColumn>),
    /// Every fuse, a fuse bank's outputs one by one.
    Fuses(Choices<FuseColumn>),
    /// The cables, drawn or not.
    Cables(Choices<CableColumn>),
    /// What there is to buy, one row per part in each group. What has nothing bought is on the page alone.
    Parts(Choices<PartColumn>),
    /// Every pin of every connector with a socket and a plug, spare or not: what lands on each half.
    ConnectorPins(Choices<ConnectorColumn>),
    /// Every device, drawn or not, as the Devices list has them.
    Devices(Choices<DeviceColumn>),
    /// Every terminal of every strip, spare or not, a level of a terminal a row of its own.
    Terminals(Choices<TerminalColumn>),
    /// Every channel of every PLC slot, drawn or not.
    PlcChannels(Choices<ChannelColumn>),
}

impl Lists {
    /// The choices with each column by its word.
    pub fn words(&self) -> Choices<ColumnWord> {
        match self {
            Lists::Wires(c) => c.words(),
            Lists::CableTypes(c) => c.words(),
            Lists::WireTypes(c) => c.words(),
            Lists::Fuses(c) => c.words(),
            Lists::Cables(c) => c.words(),
            Lists::Parts(c) => c.words(),
            Lists::ConnectorPins(c) => c.words(),
            Lists::Devices(c) => c.words(),
            Lists::Terminals(c) => c.words(),
            Lists::PlcChannels(c) => c.words(),
        }
    }

    /// The same list with the choices `said`.
    ///
    /// # Errors
    /// A word that is no column of the list.
    pub fn with(&self, said: &Choices<ColumnWord>) -> Result<Lists, NoColumn> {
        Ok(match self {
            Lists::Wires(_) => Lists::Wires(Choices::read(said)?),
            Lists::CableTypes(_) => Lists::CableTypes(Choices::read(said)?),
            Lists::WireTypes(_) => Lists::WireTypes(Choices::read(said)?),
            Lists::Fuses(_) => Lists::Fuses(Choices::read(said)?),
            Lists::Cables(_) => Lists::Cables(Choices::read(said)?),
            Lists::Parts(_) => Lists::Parts(Choices::read(said)?),
            Lists::ConnectorPins(_) => Lists::ConnectorPins(Choices::read(said)?),
            Lists::Devices(_) => Lists::Devices(Choices::read(said)?),
            Lists::Terminals(_) => Lists::Terminals(Choices::read(said)?),
            Lists::PlcChannels(_) => Lists::PlcChannels(Choices::read(said)?),
        })
    }

    /// The same list with every column it has, every row and no order of its own.
    pub fn whole(&self) -> Lists {
        match self {
            Lists::Wires(_) => Lists::Wires(plain(Word::ALL, &[])),
            Lists::CableTypes(_) => Lists::CableTypes(plain(Word::ALL, &[])),
            Lists::WireTypes(_) => Lists::WireTypes(plain(Word::ALL, &[])),
            Lists::Fuses(_) => Lists::Fuses(plain(Word::ALL, &[])),
            Lists::Cables(_) => Lists::Cables(plain(Word::ALL, &[])),
            Lists::Parts(_) => Lists::Parts(plain(Word::ALL, &[])),
            Lists::ConnectorPins(_) => Lists::ConnectorPins(plain(Word::ALL, &[])),
            Lists::Devices(_) => Lists::Devices(plain(Word::ALL, &[])),
            Lists::Terminals(_) => Lists::Terminals(plain(Word::ALL, &[])),
            Lists::PlcChannels(_) => Lists::PlcChannels(plain(Word::ALL, &[])),
        }
    }
}

/// The place a report is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    /// The whole project.
    #[default]
    Project,
    /// This location and all in it. A wire is in it when both its ends are, a cable when one is, a connector's
    /// pin when either half is, a fuse and a device by their own location, a terminal by its strip's, a channel by its node's.
    Location(LocationId),
    /// What runs from one cabinet to another in no cable; of wires alone.
    BetweenCabinets,
}

impl Place {
    fn is_project(&self) -> bool {
        *self == Place::Project
    }
}

/// One report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ecad_merge_derive::Merge3)]
#[serde(deny_unknown_fields)]
pub struct Report {
    pub name: ReportName,
    #[merge(with = crate::merge::report::lists)]
    pub lists: Lists,
    /// Where; left out while it is the whole project.
    #[serde(default, skip_serializing_if = "Place::is_project")]
    #[merge(label = "where")]
    pub place: Place,
    /// The level its locations are rolled up to; left out while every location is its own.
    #[serde(default, skip_serializing_if = "RollUp::is_all")]
    #[merge(label = "roll up to level")]
    pub roll_up: RollUp,
    /// How its page draws it; left out while it is a list.
    #[serde(default, skip_serializing_if = "Form::is_list")]
    #[merge(label = "form")]
    pub form: Form,
    /// Whether a release writes it; left out while it is as a report of its kind has it ([`Report::released`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[merge(label = "in a release")]
    pub release: Option<bool>,
    /// Whether rows that say the same in every column shown are one row; left out while each is its own.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[merge(label = "alike rows joined")]
    pub join: bool,
}

impl Report {
    /// Whether a release writes report `id`, which this is: as ticked, else those of [`IN_A_RELEASE`].
    pub fn released(&self, id: ReportId) -> bool {
        self.release.unwrap_or_else(|| IN_A_RELEASE.contains(&id))
    }

    /// Tick report `id`, which this is, for a release, or take its tick off.
    pub fn set_released(&mut self, id: ReportId, on: bool) {
        self.release = (on != IN_A_RELEASE.contains(&id)).then_some(on);
    }
}

/// The project's reports: those a person made and the ready-made ones that were changed.
pub type Reports = BTreeMap<ReportId, Report>;

/// The ready-made wire list: every wire, in the order a panel is wired.
pub const WIRE_LIST: ReportId = ReportId(1);
/// The ready-made list of the wires between two cabinets that are in no cable.
pub const BETWEEN_CABINETS: ReportId = ReportId(2);
/// The ready-made cable list: every cable, drawn or not.
pub const CABLE_LIST: ReportId = ReportId(3);
/// The ready-made list of the cable types to order.
pub const CABLE_TYPES: ReportId = ReportId(4);
/// The ready-made list of the wire types to order.
pub const WIRE_TYPES: ReportId = ReportId(5);
/// The ready-made fuse list.
pub const FUSES: ReportId = ReportId(6);
/// The ready-made parts list (the BOM): one row per part at each location, with the tags that use it.
pub const PARTS_LIST: ReportId = ReportId(7);
/// The ready-made purchase list: one row per part, whatever uses it.
pub const PURCHASE_LIST: ReportId = ReportId(8);
/// The ready-made connector plan: every pin, with what lands on the socket and on the plug.
pub const CONNECTOR_PLAN: ReportId = ReportId(9);
/// The ready-made device list: every device, with its part and where it is drawn.
pub const DEVICE_LIST: ReportId = ReportId(10);
/// The ready-made terminal list: every terminal under its strip, with what lands on each clamp.
pub const TERMINAL_LIST: ReportId = ReportId(11);
/// The ready-made I/O list: every channel under its slot.
pub const IO_LIST: ReportId = ReportId(12);
/// Every ready-made report, in the order they are offered.
pub const READY_MADE: [ReportId; 12] = [
    PARTS_LIST,
    PURCHASE_LIST,
    DEVICE_LIST,
    CABLE_LIST,
    CABLE_TYPES,
    TERMINAL_LIST,
    CONNECTOR_PLAN,
    WIRE_LIST,
    BETWEEN_CABINETS,
    WIRE_TYPES,
    FUSES,
    IO_LIST,
];

/// The ready-made reports a release writes until their tick is taken off. Any other report is written once it is ticked.
pub const IN_A_RELEASE: [ReportId; 8] = [PARTS_LIST, DEVICE_LIST, WIRE_LIST, WIRE_TYPES, CABLE_LIST, TERMINAL_LIST, CONNECTOR_PLAN, IO_LIST];

/// The name the ready-made report `id` is shipped with.
pub fn shipped_name(id: ReportId) -> Option<&'static str> {
    match id {
        CABLE_LIST => Some("Cable schedule"),
        CABLE_TYPES => Some("Cable types"),
        WIRE_LIST => Some("Wire list"),
        BETWEEN_CABINETS => Some("Wires between cabinets"),
        WIRE_TYPES => Some("Wire types"),
        FUSES => Some("Fuses"),
        PARTS_LIST => Some("Parts list"),
        PURCHASE_LIST => Some("Purchase list"),
        CONNECTOR_PLAN => Some("Connector plan"),
        DEVICE_LIST => Some("Device list"),
        TERMINAL_LIST => Some("Terminal list"),
        IO_LIST => Some("I/O list"),
        _ => None,
    }
}

/// The choices of `columns`, each under its own heading, sorted by `sort`.
fn plain<C: Copy>(columns: &[C], sort: &[C]) -> Choices<C> {
    Choices {
        columns: columns.iter().map(|c| ReportColumn { field: *c, heading: None }).collect(),
        filter: Vec::new(),
        sort: sort.iter().map(|field| SortLine { field: *field, descending: false }).collect(),
        group: None,
    }
}

/// The ready-made report `id` as it is shipped.
pub fn ready_made(id: ReportId) -> Option<Report> {
    let (place, lists) = match id {
        CABLE_LIST => {
            use CableColumn as C;
            let part = [C::Tag, C::Type, C::Description, C::Manufacturer, C::ManufacturerPartNo];
            let columns = [&part[..], &[C::Cores, C::Used, C::Spare, C::From, C::To, C::Length]].concat();
            (Place::Project, Lists::Cables(plain(&columns, &[])))
        }
        CABLE_TYPES => {
            use CableTypeColumn as C;
            (
                Place::Project,
                Lists::CableTypes(plain(&[C::Type, C::Description, C::Manufacturer, C::ManufacturerPartNo, C::UsedLength, C::Cables], &[])),
            )
        }
        WIRE_LIST | BETWEEN_CABINETS => {
            use WireColumn as W;
            const SORT: [W; 3] = [W::FromLocation, W::From, W::To];
            if id == BETWEEN_CABINETS {
                let columns = [W::WireNumber, W::FromLocation, W::From, W::ToLocation, W::To, W::CrossSection, W::Colour, W::WireType, W::Page];
                (Place::BetweenCabinets, Lists::Wires(plain(&columns, &SORT)))
            } else {
                let columns = [
                    W::WireNumber,
                    W::Potential,
                    W::FromLocation,
                    W::From,
                    W::ToLocation,
                    W::To,
                    W::CrossSection,
                    W::Colour,
                    W::WireType,
                    W::Length,
                    W::Cable,
                    W::Core,
                    W::Ferrule,
                    W::Page,
                ];
                (Place::Project, Lists::Wires(plain(&columns, &SORT)))
            }
        }
        WIRE_TYPES => (Place::Project, Lists::WireTypes(plain(WireTypeColumn::ALL, &[]))),
        FUSES => {
            use FuseColumn as F;
            let columns = [F::Item, F::Fuse, F::Description, F::DeviceType, F::Rating, F::Manufacturer, F::ManufacturerPartNo, F::Location];
            (Place::Project, Lists::Fuses(plain(&columns, &[])))
        }
        PARTS_LIST => {
            use PartColumn as P;
            let columns = [P::Item, P::Tags, P::Description, P::Qty, P::OrderQty, P::Manufacturer, P::ManufacturerPartNo];
            let group = Some(GroupLine { field: P::Location, new_sheet: false });
            (Place::Project, Lists::Parts(Choices { group, ..plain(&columns, &[]) }))
        }
        PURCHASE_LIST => {
            use PartColumn as P;
            let part = [P::Item, P::Manufacturer, P::ManufacturerPartNo, P::Description, P::Supplier, P::SupplierPartNo];
            let columns = [&part[..], &[P::Qty, P::OrderQty]].concat();
            (Place::Project, Lists::Parts(plain(&columns, &[])))
        }
        CONNECTOR_PLAN => {
            use ConnectorColumn as C;
            // Mirrored about the pin, so a wire is traced straight across.
            let socket = [C::SocketFrom, C::SocketCable, C::SocketCore, C::SocketSize, C::SocketColour, C::SocketWireNumber];
            let plug = [C::PlugWireNumber, C::PlugColour, C::PlugSize, C::PlugCore, C::PlugCable, C::PlugTo];
            let columns = [&socket[..], &[C::Pin, C::PinDescription], &plug].concat();
            let group = Some(GroupLine { field: C::Connector, new_sheet: false });
            (Place::Project, Lists::ConnectorPins(Choices { group, ..plain(&columns, &[]) }))
        }
        DEVICE_LIST => {
            use DeviceColumn as D;
            let columns = [D::Tag, D::Description, D::Location, D::Function, D::Manufacturer, D::ManufacturerPartNo, D::Rating, D::Page];
            (Place::Project, Lists::Devices(plain(&columns, &[])))
        }
        TERMINAL_LIST => {
            use TerminalColumn as T;
            let above = [T::Clamp1Target, T::Clamp1Cable, T::Clamp1Core, T::Clamp1Wire];
            let below = [T::Clamp2Wire, T::Clamp2Core, T::Clamp2Cable, T::Clamp2Target];
            let columns = [&above[..], &[T::Terminal, T::JumperBars], &below, &[T::Potential, T::Page]].concat();
            let group = Some(GroupLine { field: T::Strip, new_sheet: false });
            (Place::Project, Lists::Terminals(Choices { group, ..plain(&columns, &[]) }))
        }
        IO_LIST => {
            use ChannelColumn as C;
            let channel = [C::Channel, C::Address, C::OutputAddress, C::PlcVariable, C::Description, C::Signal, C::Range, C::SafeState, C::Safety];
            let columns = [&channel[..], &[C::Terminal, C::Wire, C::GoesTo, C::Page]].concat();
            let group = Some(GroupLine { field: C::SlotTag, new_sheet: false });
            (Place::Project, Lists::PlcChannels(Choices { group, ..plain(&columns, &[]) }))
        }
        _ => return None,
    };
    // Drawn as a drawing pack has them, each cell boxed.
    let form = if matches!(id, CABLE_LIST | IO_LIST) { Form::Ruled } else { Form::List };
    Some(Report { name: ReportName::new(shipped_name(id)?).ok()?, lists, place, roll_up: RollUp::All, form, release: None, join: false })
}

/// Report `id` of `doc`: the project's own record, else the ready-made one, with a column more for each user field of what
/// it lists that prints ([`crate::objects::fields::prints`]). A record has the columns a person left in it.
pub fn report(doc: &Document, id: ReportId) -> Option<Cow<'_, Report>> {
    doc.reports().get(&id).map(Cow::Borrowed).or_else(|| as_shipped(doc, id).map(Cow::Owned))
}

/// The ready-made report `id` as `doc` has it with no record of its own.
pub fn as_shipped(doc: &Document, id: ReportId) -> Option<Report> {
    ready_made(id).map(|r| with_printed(doc, id, r))
}

/// `report`, which is `id` as shipped, with the user fields that print after its own columns.
fn with_printed(doc: &Document, id: ReportId, mut report: Report) -> Report {
    fn add<C: Word>(doc: &Document, columns: &mut Vec<ReportColumn<C>>) {
        let standard = doc.standard().map(|s| &s.fields);
        let prints = |c: &&C| FieldId::parse(c.word()).is_some_and(|f| crate::objects::fields::prints(standard, &doc.settings().fields, f).0);
        columns.extend(C::ALL.iter().filter(prints).map(|c| ReportColumn { field: *c, heading: None }));
    }
    match &mut report.lists {
        Lists::Wires(c) => add(doc, &mut c.columns),
        Lists::Cables(c) => add(doc, &mut c.columns),
        Lists::Terminals(c) => add(doc, &mut c.columns),
        // What is bought is on two lists: the fields are on the parts list, and a cable's on the cable list.
        Lists::Parts(c) if id == PARTS_LIST => {
            let own = c.columns.len();
            add(doc, &mut c.columns);
            let kept = c
                .columns
                .split_off(own)
                .into_iter()
                .filter(|c| c.field.user_field().is_some_and(|f| f.object() != crate::objects::fields::Object::Cable));
            c.columns.extend(kept.collect::<Vec<_>>());
        }
        // A connector's and a slot's print beside their symbols, as a device's.
        Lists::Parts(_)
        | Lists::CableTypes(_)
        | Lists::WireTypes(_)
        | Lists::Fuses(_)
        | Lists::ConnectorPins(_)
        | Lists::Devices(_)
        | Lists::PlcChannels(_) => {}
    }
    report
}
