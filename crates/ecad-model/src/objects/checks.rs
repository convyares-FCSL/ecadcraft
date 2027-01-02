//! The checks: every kind there is, which of them a project keeps on, and the findings a person ignored.
//!
//! # Semantics
//! - A [`CheckKind`] is one check: its stored name, its group, how serious it is and its words. The table below is the
//!   only list; Settings, the Checks screen and the commands read it.
//! - A level (the project's standard, the project) may switch a check on or off ([`CheckSwitches`]); the project's
//!   choice goes over the standard's, and a check no level names is on ([`check_on`]).
//! - A [`Finding`] is what makes a row the same row: the check, the objects it is about by their ids, and the facts it
//!   reports. A name (a tag, a page number, a place) is no part of it (`docs/design/checks.md`).
//! - An [`Ignore`] is held per finding ([`Ignored`]). When an object a finding is about is deleted, the ignore goes in
//!   the same transaction ([`orphaned`]).
//!
//! This module excludes working the checks out: that is `ecad-electrical`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::document::doc::document::Document;
use crate::naming::id::{
    AidId, CableId, ConnectionPointId, DeviceId, EnclosureId, FolderId, FunctionId, LocationId, PageId, PanelItemId, PotentialId, RepresentationId,
    RouteId, WireId,
};
use crate::naming::text::Text;
use crate::objects::fields::{RuleLevel, RuleSource};

/// A group of checks, as Settings and the guide list them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CheckGroup {
    Faults,
    Wires,
    Devices,
    Parts,
    Ratings,
    TerminalStrips,
    Cables,
    Plc,
    Connectors,
    Pages,
    Panel,
    Power,
}

impl CheckGroup {
    /// Every group, in the order shown.
    pub const ALL: [CheckGroup; 12] = [
        CheckGroup::Faults,
        CheckGroup::Wires,
        CheckGroup::Devices,
        CheckGroup::Parts,
        CheckGroup::Ratings,
        CheckGroup::TerminalStrips,
        CheckGroup::Cables,
        CheckGroup::Plc,
        CheckGroup::Connectors,
        CheckGroup::Pages,
        CheckGroup::Panel,
        CheckGroup::Power,
    ];

    /// Its heading (an English key).
    pub fn label(self) -> &'static str {
        match self {
            CheckGroup::Faults => "Wiring that can't work",
            CheckGroup::Wires => "Wires, nets and numbers",
            CheckGroup::Devices => "Devices, tags, locations and functions",
            CheckGroup::Parts => "Parts and the BOM",
            CheckGroup::Ratings => "Ratings",
            CheckGroup::TerminalStrips => "Terminal strips",
            CheckGroup::Cables => "Cables",
            CheckGroup::Plc => "PLC",
            CheckGroup::Connectors => "Connectors",
            CheckGroup::Pages => "Pages, styles and title blocks",
            CheckGroup::Panel => "Panel layout",
            CheckGroup::Power => "Power and heat",
        }
    }
}

/// How serious a check is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warning,
    Note,
}

impl Severity {
    pub fn name(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Note => "note",
        }
    }
}

/// One row per check kind: its variant, its JSON name
/// (persisted: never renamed), its group, severity, the words of the Show list and, after them, `count`
/// for a row that shows a count rather than a place (`12 wires`). Generates [`CheckKind`],
/// [`CheckKind::ALL`] (in table order), [`CheckKind::name`], [`CheckKind::severity`], [`CheckKind::words`] and
/// [`CheckKind::is_count`]; a new check is one row here plus its source module.
macro_rules! check_kinds {
    ($($(#[$doc:meta])* $kind:ident = $name:literal, $group:ident, $severity:ident, $words:expr $(, $count:ident)?;)*) => {
        /// What a check found (in the table's order).
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum CheckKind {
            $($(#[$doc])* $kind,)*
        }

        impl CheckKind {
            /// Every kind, in table order (the Show list's order).
            pub const ALL: [CheckKind; [$(stringify!($kind)),*].len()] = [$(CheckKind::$kind),*];

            /// The JSON name.
            pub fn name(self) -> &'static str {
                match self {
                    $(CheckKind::$kind => $name,)*
                }
            }

            /// The words of the Show list.
            pub fn words(self) -> &'static str {
                match self {
                    $(CheckKind::$kind => $words,)*
                }
            }

            /// The group it is listed under in Settings and in the guide.
            pub fn group(self) -> CheckGroup {
                match self {
                    $(CheckKind::$kind => CheckGroup::$group,)*
                }
            }

            pub fn severity(self) -> Severity {
                match self {
                    $(CheckKind::$kind => Severity::$severity,)*
                }
            }

            /// Whether the kind's row shows a count rather than a place (`12 wires`).
            pub fn is_count(self) -> bool {
                match self {
                    $(CheckKind::$kind => check_kinds!(@count $($count)?),)*
                }
            }
        }

        /// Written as its JSON name.
        impl serde::Serialize for CheckKind {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.serialize_str(self.name())
            }
        }

        /// Read from its JSON name.
        impl<'de> serde::Deserialize<'de> for CheckKind {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let text = <String as serde::Deserialize>::deserialize(d)?;
                CheckKind::ALL.iter().copied().find(|k| k.name() == text).ok_or_else(|| serde::de::Error::custom(format!("unknown check kind `{text}`")))
            }
        }

        impl schemars::JsonSchema for CheckKind {
            fn schema_name() -> std::borrow::Cow<'static, str> {
                "CheckKind".into()
            }

            fn json_schema(_generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
                let names: Vec<&str> = CheckKind::ALL.iter().map(|k| k.name()).collect();
                schemars::json_schema!({"type": "string", "enum": names})
            }
        }
    };
    (@count count) => {
        true
    };
    (@count) => {
        false
    };
}

#[rustfmt::skip]
check_kinds! {
    JoinsPotentials = "joins-potentials", Wires, Error, "Net joins two potentials";
    /// Two potentials joined on a terminal strip that may be one supply ([`joined`]).
    PotentialsToCheck = "potentials-to-check", Wires, Warning, "Potentials joined that may be one supply";
    /// Neutral and earth on one conductor, but at the project's one neutral and earth bond.
    NeutralEarth = "neutral-earth", Wires, Warning, "Neutral joined to earth";
    SharedNumber = "shared-number", Wires, Error, "Two nets share a number";
    TwoFixed = "two-fixed", Wires, Error, "One net, two fixed numbers";
    OpenEnd = "open-end", Wires, Warning, "Open end";
    LooseWire = "loose-wire", Wires, Warning, "Loose wire";
    LooksConnected = "looks-connected", Wires, Warning, "Looks connected";
    /// A wire over a connection point of a symbol that it is not joined to.
    PassesPoint = "passes-point", Wires, Warning, "Wire runs through a symbol without connecting to it";
    DrawnAway = "drawn-away", Wires, Warning, "End drawn away from its connection point";
    SinglePoint = "single-point", Wires, Warning, "Net with a single connection point";
    Unconnected = "unconnected", Wires, Note, "Connection point not connected";
    /// A connection point with more wires than it accepts.
    OverCount = "over-count", Wires, Error, "Connection point has more wires than it accepts";
    /// A coil, lamp, two-point load or three-winding motor with two of its points on one net.
    LoadShorted = "load-shorted", Faults, Error, "Load with both sides on one net";
    /// A pole of a contact or protective device with both sides on one net.
    ContactBypassed = "contact-bypassed", Faults, Warning, "Contact with both sides on one net";
    /// A pole wired on one side only, whose supply comes to no load.
    SupplyDeadEnd = "supply-dead-end", Faults, Warning, "Supply that goes nowhere";
    /// A coil, or a solid-state relay's input, with a wire on one side only.
    CoilOpen = "coil-open", Faults, Warning, "Coil with one side open";
    /// PLC signals between two supplies whose 0 V are joined nowhere.
    SignalNoReturn = "signal-no-return", Faults, Warning, "Signal between supplies with no common 0 V";
    /// Two different test pulses joined, by what always conducts or through contacts.
    PulsesJoined = "pulses-joined", Faults, Error, "Two test pulses joined";
    /// A safety input that another test pulse comes to than the one it expects.
    PulseUnexpected = "pulse-unexpected", Faults, Error, "Test pulse at the wrong input";
    /// An input that expects a test pulse, with a way to a supply and no pulse on it.
    PulseMissing = "pulse-missing", Faults, Error, "Safety input fed with no test pulse";
    /// A test pulse at a PLC input that is stated to be a standard one.
    PulseAtStandardInput = "pulse-at-standard-input", Faults, Warning, "Test pulse at a standard input";
    /// Terminals of one strip and one potential on separate nets, one fed, the other coming only to loads.
    StripNotJoined = "strip-not-joined", Faults, Warning, "Terminals of one potential not joined";
    /// A supply's two outputs on one net.
    SupplyShorted = "supply-shorted", Faults, Error, "Supply with its outputs joined";
    /// A DC device's + on a return, or its - on a line.
    Reversed = "reversed", Faults, Error, "DC device connected the wrong way round";
    LonelyContinuation = "lonely-continuation", Wires, Note, "Reference without partner";
    /// An arrow with a wire on its tail and another on its tip (a wire lands on one place of an arrow, never both).
    ArrowLandedTwice = "arrow-landed-twice", Wires, Warning, "Arrow with wires on both its tail and its tip";
    MixedPotentials = "mixed-potentials", Wires, Note, "Mixed potentials in one net";
    Unnumbered = "unnumbered", Wires, Note, "Unnumbered nets", count;
    UnknownName = "unknown-name", Wires, Warning, "Reference name not a potential";
    /// Two cables, or a cable and a device, share a tag (one namespace).
    DuplicateTag = "duplicate-tag", Devices, Error, "Two cables share a tag";
    /// A provisional tag.
    ProvisionalTag = "provisional-tag", Devices, Warning, "Provisional tag";
    /// Nets without a number while provisional tags are on: one summary row.
    ProvisionalWires = "provisional-wires", Wires, Warning, "Wire numbers provisional", count;
    /// A device's stored location is the context of none of its
    /// symbols.
    LocationUnused = "location-unused", Devices, Warning, "Location used by none of its symbols";
    /// The same for its function.
    FunctionUnused = "function-unused", Devices, Warning, "Function used by none of its symbols";
    /// A device whose location was set by hand has a symbol inside a
    /// location box of another location; one row on every placed symbol of the device.
    TiedLocations = "symbol-tied-locations", Devices, Error, "Symbol tied to multiple locations";
    /// The same for its function.
    TiedFunctions = "symbol-tied-functions", Devices, Error, "Symbol tied to multiple functions";
    /// A stored function or location names no entry of the project's list.
    DesignationMissing = "designation-missing", Devices, Warning, "Function or location no longer in the list";
    /// A device with two heads (only a merge makes them).
    TwoHeads = "two-heads", Devices, Warning, "A device with two heads";
    /// A coil drawn again under a tag that has one.
    SecondCoil = "second-coil", Devices, Warning, "A second coil under one tag";
    /// A device drawn with additional main symbols and no main symbol (its main symbol was deleted).
    AdditionalAlone = "additional-alone", Devices, Warning, "Additional main symbol without a main symbol";
    /// A relay, contactor or solid-state relay with contacts drawn and no coil or input.
    NothingWorksIt = "nothing-works-it", Devices, Warning, "Contacts that nothing works";
    /// A busbar none of whose runs is drawn.
    BusbarNotDrawn = "busbar-not-drawn", Devices, Note, "Busbar not drawn";
    /// A location box outline crosses itself.
    BoxCrosses = "box-crosses", Devices, Warning, "Location box outline crosses itself";
    /// A main part that says another kind than the symbol of its device.
    KindsDiffer = "kinds-differ", Devices, Note, "Part and symbol say different kinds";
    /// A delayed contact drawn for another timer than its device has, or on a device that is no timer.
    DelayDiffers = "delay-differs", Devices, Warning, "Delayed contact that does not fit its timer";
    /// A device's outline whose device is no longer in the project.
    OutlineAlone = "outline-alone", Devices, Warning, "Outline of a device that is gone";
    /// Two location boxes overlap without nesting.
    BoxesOverlap = "boxes-overlap", Devices, Note, "Location boxes overlap without nesting";
    /// A location box inside a box of another branch of the project's locations.
    BoxOtherBranch = "box-other-branch", Devices, Note, "Location box inside a box of another branch";
    /// Required fields left blank: one count row per field the project requires (Settings ▸ Checks).
    RequiredBlank = "required-blank", Parts, Note, "Required fields left blank", count;
    /// A value of a user field that is not of the field's kind: not a number, or not one of its list.
    FieldMisfit = "field-misfit", Parts, Note, "Value does not fit its field";
    /// A value typed on a device that is not what its part says in the library it came from.
    PartDiffers = "part-differs", Parts, Note, "Typed value differs from the part";
    /// A device with more contacts of a kind drawn than its part offers.
    TooManyContacts = "too-many-contacts", Devices, Warning, "More contacts than the part offers";
    /// A device whose group has typed rating fields, none
    /// set (a rating note does not count).
    /// A protective device with no point on its load side.
    NoPoles = "no-poles", Ratings, Error, "Protective device with no poles marked";
    NoRating = "no-rating", Ratings, Warning, "Device with no rating";
    /// A device whose rated voltage, or a motor's frequency, differs from the supply typed on the potentials that feed it.
    SupplyMismatch = "supply-mismatch", Ratings, Warning, "Rating differs from its supply";
    /// A device whose stored data differs from what its symbol draws (a fuse bank's ways, a
    /// protective earth point).
    SymbolMismatch = "symbol-mismatch", Devices, Warning, "Data differs from its symbol";
    /// A strip with more terminals drawn than it offers.
    TooManyTerminalBlocks = "too-many-terminal-blocks", TerminalStrips, Warning, "More terminals than the strip offers";
    /// A terminal strip with one terminal drawn.
    StripOnePosition = "strip-one-position", TerminalStrips, Warning, "Terminal strip with one terminal";
    /// Two terminals of one strip with one label.
    TerminalBlockTwice = "terminal-block-twice", TerminalStrips, Error, "Terminal drawn twice";
    /// A cable with more members than cores offered.
    TooManyCores = "too-many-cores", Cables, Warning, "More cores used than the cable offers";
    /// Two members of one cable with one core label.
    CoreTwice = "core-twice", Cables, Warning, "Core used by two wires";
    /// A cable reference end with no other end.
    OrphanReference = "orphan-reference", Cables, Warning, "Cable reference with no other end";
    /// An accessory placed after or on a position the strip lacks.
    /// A jumper bar spanning a partition.
    JumperBarAcrossPartition = "jumper-bar-across-partition", TerminalStrips, Warning, "Jumper bar crosses a partition";
    /// A strip without the end stops, end plates or partitions its rule places.
    StripRuleNotFollowed = "strip-rule-not-followed", TerminalStrips, Warning, "Strip without the accessories its rule places";
    /// A jumper bar naming positions the strip does not have.
    JumperBarOrphan = "jumper-bar-orphan", TerminalStrips, Warning, "Jumper bar names positions the strip lacks";
    /// A contact table the user placed overlaps the title block.
    TableOverTitle = "table-over-title", Devices, Warning, "Contact table over the title block";
    /// A generated page grew onto another page's number.
    ContinuationClash = "continuation-clash", Pages, Warning, "Report pages run into another page's number";
    /// A sub-part whose device no longer exists, or belongs to it in turn.
    SubpartOrphan = "subpart-orphan", Devices, Error, "Sub-part without its device";
    /// Two sub-parts of one device with one name.
    SubpartTwice = "subpart-twice", Devices, Error, "Sub-part name used twice on one device";
    /// A level of a multi-level position drawn twice.
    LevelTwice = "level-twice", TerminalStrips, Error, "Terminal level drawn twice";
    /// A terminal level drawn with fewer than two clamps: where its conductors land cannot be told apart.
    LevelOneClamp = "level-one-clamp", TerminalStrips, Error, "Terminal level with one clamp";
    /// A position whose levels are drawn by symbols of two types.
    PositionMixed = "position-mixed", TerminalStrips, Warning, "Position mixes terminal types";
    /// A jumper bar naming a level its position does not have.
    LevelMissing = "level-missing", TerminalStrips, Warning, "Jumper bar names a level the position lacks";
    /// A strip whose offer or terminal parts name a terminal type the project's libraries do not have.
    TerminalTypeUnknown = "terminal-type-unknown", TerminalStrips, Warning, "Strip names a terminal type no library has";
    /// Fuse terminals that are devices of their own (one count row).
    FuseDevice = "fuse-device", TerminalStrips, Note, "Fuse terminals that are devices of their own";
    /// Built-in symbols the project embeds in an older version than the library's (one count row).
    StarterOutOfDate = "starter-out-of-date", Pages, Note, "Built-in symbols older than the library", count;
    /// Fuse positions with no rating (one count row).
    NoFuseRating = "no-fuse-rating", TerminalStrips, Note, "Fuse positions without a rating";
    /// A page with more dashes of wires of several colours than it draws (one row per page).
    DashesLeftOut = "dashes-left-out", Wires, Warning, "Wires of several colours drawn in one (too many dashes on the page)";
    /// Two slots with one number in a node.
    SlotTwice = "slot-twice", Plc, Error, "Slot number given twice in one node";
    /// A node with more than one CPU.
    SecondCpu = "second-cpu", Plc, Warning, "Two CPUs in one PLC node";
    /// A slot naming a node that is not in the project.
    NodeMissing = "node-missing", Plc, Warning, "Slot names a node that is not in the project";
    /// A slot with a number its node does not have (or in a node but with no number).
    SlotRange = "slot-range", Plc, Warning, "Slot number its node does not have";
    /// PLC slots in no node (one count row).
    NoNode = "no-node", Plc, Note, "PLC slots in no node", count;
    /// One channel drawn twice.
    ChannelTwice = "channel-twice", Plc, Error, "Channel drawn twice";
    /// A channel drawn beyond its slot's channel count.
    ChannelOver = "channel-over", Plc, Warning, "Channel beyond the slot's count";
    /// A channel drawn by a symbol of another PLC type.
    ChannelType = "channel-type", Plc, Warning, "Channel drawn as another PLC type";
    /// A common of a slot with no wire though a channel it serves has one.
    CommonUnwired = "common-unwired", Plc, Warning, "PLC common with no wire";
    /// Two slots' address blocks overlap.
    AddressOverlap = "address-overlap", Plc, Warning, "Address blocks overlap";
    /// One address given to two channels (one typed).
    AddressTwice = "address-twice", Plc, Warning, "Address given twice";
    /// A block past byte 65 535.
    AddressOverflow = "address-overflow", Plc, Warning, "Address block past byte 65535";
    /// A channel whose range ends at or below where it starts.
    ChannelRange = "channel-range", Plc, Warning, "Channel range with the same minimum and maximum";
    /// Used channels with no address (one count row).
    NoAddress = "no-address", Plc, Note, "Used channels with no address";
    /// A wire that runs on through a PLC slot to another point.
    WireThroughSlot = "wire-through-slot", Plc, Warning, "Wire runs through a PLC slot";
    /// A wire on a PLC slot whose leg there is too short for its label in the slot's row of labels.
    NoLabelRoom = "no-label-room", Plc, Note, "No room for a wire's number at a PLC slot";
    /// A run's texts are wider or deeper than its cells at the
    /// project's text styles (Note; nothing is shrunk).
    PlcTextWide = "plc-text-wide", Plc, Note, "PLC texts too large for their cells";
    /// A connector pin drawn twice on one half.
    ConnectorPinTwice = "connector-pin-twice", Connectors, Error, "Connector pin drawn twice on one half";
    /// One pin of a half on two pages, each with a wire of its own.
    ConnectorPinTwoWires = "connector-pin-two-wires", Connectors, Error, "Connector pin drawn on two pages with different wires";
    /// A connector whose whole halves are of two families.
    ConnectorFamily = "connector-family", Connectors, Warning, "Connector halves of two families";
    /// A connector whose whole halves differ in size.
    ConnectorSize = "connector-size", Connectors, Warning, "Connector halves of two sizes";
    /// A connector's pins with no mate (one count row per connector).
    ConnectorLonePin = "connector-lone-pin", Connectors, Note, "Connector pins without a mate";
    /// A connector pin numbered beyond its `pins`.
    ConnectorOver = "connector-over", Connectors, Note, "Connector pin beyond its pin count";
    /// Fuses (of banks, strips and fuse terminals) that no part line serves (one count row).
    FuseNoInsert = "fuse-no-insert", Parts, Note, "Fuses without an insert", count;
    /// One part number with two supplier part numbers.
    ArticleConflict = "article-conflict", Parts, Warning, "One part, two Supplier Part Nos";
    /// A part line's `for` names a fuse or position the device does not have.
    PartForMissing = "part-for-missing", Parts, Warning, "Part line names a fuse or position the device lacks";
    /// A device lists one part on two or more lines that serve the same thing: two of a part is quantity 2 on one line.
    PartTwice = "part-twice", Parts, Warning, "Same part listed twice on one device";
    /// A connector has a part for the whole and parts for its halves: all of them are on the BOM, so it may be bought twice.
    ConnectorPartTwice = "connector-part-twice", Parts, Warning, "Part on a whole connector and on its halves";
    /// A length to cut that is longer than the stock length its part is sold in: it cannot be one piece.
    /// An Order qty was typed on a BOM row whose Qty is another one now, or that the BOM does not have now.
    OrderQtyChanged = "order-qty-changed", Parts, Note, "Order qty typed for another Qty";
    CutTooLong = "cut-too-long", Parts, Warning, "Cut longer than its stock length";
    /// Something on the BOM with nothing bought: a device with no main part, a drawn connector half with none, or an
    /// enclosure, rail, trunking run or busbar with none. A BOM lists what is bought, so it has no BOM row; this is
    /// where it shows.
    NoPart = "no-part", Parts, Note, "No part chosen";
    /// A `part.` key, or an item's `qty` or `unit`, ECAD does not read.
    /// An object's style choice names no style (drawn with the next level's).
    StyleUnknown = "style-unknown", Pages, Note, "Style not found; drawn without it";
    /// A value the project holds that ECAD cannot use: text it does not read, a number past its limits, a potential or a
    /// busbar that is gone. What is used instead is the next value down.
    ValueUnread = "value-unread", Pages, Warning, "Stored value ECAD cannot use";
    /// Style records past the bounds, ignored.
    StyleLimits = "style-limits", Pages, Note, "Style records past the limits are ignored";
    /// A wire's own wire type, or a potential's, names no wire type (drawn without one).
    WireTypeUnknown = "wire-type-unknown", Wires, Note, "Wire type not found; drawn without one";
    /// A size typed on a panel wire is below the smallest size of its potential, or of the one that feeds it: one row per wire.
    WireUnderMinimum = "wire-under-minimum", Wires, Warning, "Wire smaller than the minimum size of its potential";
    /// A terminal a wire lands on, or the ferrule for it, does not take its size: one row for each.
    WireSizeNotTaken = "wire-size-not-taken", Wires, Warning, "Wire of a size its terminal or ferrule does not take";
    /// A wire type with a part number has no allowance: its BOM row has no length.
    WireAllowance = "wire-allowance", Wires, Note, "Wire length not set (set an allowance in its wire type)";
    /// A page's `page.type` names no page type.
    PageTypeUnknown = "page-type-unknown", Pages, Warning, "Page type not found; drawn as its usual type";
    /// A `folder.<id>.start` names no folder or is not 1–6 digits.
    FolderStartUnknown = "folder-start-unknown", Pages, Note, "Folder start number not read";
    /// A folder's run of numbers reaches another run's.
    FolderRunsOverlap = "folder-runs-overlap", Pages, Warning, "A folder's page numbers run into another folder's";
    /// The cover's symbol legend shows fewer symbols than are
    /// used.
    CoverLegendCut = "cover-legend-cut", Pages, Note, "The cover's symbol legend does not show every symbol";
    /// Stored cover notes past the bounds, read cut.
    CoverNotesCut = "cover-notes-cut", Pages, Warning, "The cover's notes are past 40 notes of 400 characters; the rest are not shown";
    RatingUnder = "rating-under", Ratings, Error, "Wire or cable rated below its protective device";
    RatingTooHot = "rating-too-hot", Ratings, Error, "Conductor at or above its maximum temperature";
    RatingLoadOver = "rating-load-over", Ratings, Warning, "Current drawn above the protective device's rating";
    /// The load on a device's wires and cables is not all known, so it is not checked against its rating: one row per device.
    RatingLoadMissing = "rating-load-missing", Ratings, Note, "Current drawn not checked against the protective device's rating (a current is not known)";
    VoltdropOver = "voltdrop-over", Ratings, Warning, "Volt drop over its limit";
    /// All that drops on the way from the supply to a load, added up: one row per load.
    VoltdropLoad = "voltdrop-load", Ratings, Warning, "Volt drop from the supply to the load over its limit";
    RatingBundlingUnset = "rating-bundling-unset", Ratings, Warning, "Panel wires with no bundling factor";
    RatingDeviceMissing = "rating-device-missing", Ratings, Warning, "Protected by names no device";
    RatingNoDevice = "rating-no-device", Ratings, Note, "Rated wires and cables with no protective device";
    /// The wires of a DC power supply that feed protective devices only are judged by those, not by all it can give: one row
    /// per supply.
    RatingFedBreakers = "rating-fed-breakers", Ratings, Note, "Wires sized for the breakers they feed, not for the power supply";
    RatingTwoDevices = "rating-two-devices", Ratings, Note, "Fed by two protective devices";
    RatingDeviceUnread = "rating-device-unread", Ratings, Note, "Device rating has no readable current";
    RatingNamedDevice = "rating-named-device", Ratings, Note, "Protected by a device that is not a protective kind";
    RatingNoData = "rating-no-data", Ratings, Note, "Wires with no rating data";
    RatingNoTable = "rating-no-table", Ratings, Note, "No rating table value for this subject";
    RatingTableBadRow = "rating-table-bad-row", Ratings, Note, "Rating table rows not read";
    RatingTableOdd = "rating-table-odd", Ratings, Note, "Rating table values out of order";
    RatingAssumed = "rating-assumed", Ratings, Note, "Cables with no cable type (values assumed)";
    RatingNoCurrent = "rating-no-current", Ratings, Note, "Cables with no known current and no device (no volt drop)";
    /// Rated wires and cables whose volt drop cannot be worked out: one row for each thing missing, wires and cables apart.
    VoltdropMissing = "voltdrop-missing", Ratings, Note, "Wires and cables with no volt drop (a value is missing)";
    /// A cable whose rated voltage is below that of a supply its cores are on, or come from.
    RatingCableVoltage = "rating-cable-voltage", Ratings, Warning, "Cable rated below its supply's voltage";
    /// A cable whose cores' line potentials are on different supplies.
    RatingSupplyMixed = "rating-supply-mixed", Ratings, Note, "Cable cores on different supplies";
    /// A cable on one line of a three-phase supply with no line-to-neutral voltage typed (no volt drop).
    RatingSupplyNoVoltage = "rating-supply-no-voltage", Ratings, Note, "Cable supply with no line-to-neutral voltage";
    RatingBadValue = "rating-bad-value", Ratings, Note, "Rating value ECAD does not read";
    /// A cable core not connected at both ends, not marked spare: a warning, as a spare core is normal until marked.
    CoreOpen = "core-open", Cables, Warning, "Cable core not assigned (slash or add a wire, or mark it spare)";
    /// A bound value is cut in the title block on at least one page.
    TitleValueCut = "title-value-cut", Pages, Note, "A value is cut in the title block";
    /// A text over another text, a wire or an arrow of its page.
    TextOver = "text-over", Pages, Warning, "Text prints over something else, or past the frame";
    /// A frame has fields this build cannot fill, or items past the bounds.
    TitleBindingUnknown = "title-binding-unknown", Pages, Note, "Title block fields this build cannot fill";
    /// A page's own sheet differs from its frame's; the frame wins.
    FrameSheetDiffers = "frame-sheet-differs", Pages, Warning, "Page sheet differs from its frame's; the frame wins";
    /// A cable built in Project ▸ Cables that is not in the drawing yet
    /// (Note; Warning in the release check).
    CableNotDrawn = "cable-not-drawn", Cables, Note, "Cable not in the drawing yet";
    /// A cable with no length (one row per cable) while the project requires one (`cable.length`): its cable type's
    /// used length leaves it out.
    CableNoLength = "cable-no-length", Cables, Note, "Cable with no length";
    /// A core on a line with one end landed: it moves onto a wire when
    /// the other end lands.
    CoreOneEnd = "core-one-end", Cables, Warning, "Core landed at one end only";
    /// A slash names a core whose line it does not meet, even drawn on to it: the wire was moved clear of it, or it was
    /// moved clear of the wire.
    SlashMissesCore = "slash-misses-core", Cables, Warning, "Cable line does not meet a core it shows";
    /// A core's stored place is not where the drawing puts it (a file made elsewhere): reading never
    /// works it out, so it is reported.
    CorePlaceStale = "core-place-stale", Cables, Error, "Core's stored place disagrees with the drawing";
    /// A drawn cable end differs from that end's planned location.
    CableEndOffPlan = "cable-end-off-plan", Cables, Warning, "Cable end drawn away from its plan";
    /// A drawn cable whose cores land in more than one place at one end, or one core that runs apart from the others: a
    /// cable has two ends.
    CableEndPlaces = "cable-end-places", Cables, Warning, "Cable cores do not run between the same two places";
    /// A cable's core, or a line beside one, that the wire list has no line for: a net has one wire fewer than its points.
    WireListShort = "wire-list-short", Cables, Warning, "Line missing from the wire list";
    /// A wire between two enclosures that is in no cable.
    WireBetweenEnclosures = "wire-between-enclosures", Cables, Warning, "Wire between two enclosures in no cable";
    /// A drawn cable end no gland type suits, by the cable's outer diameter, shield and armour.
    NoGland = "no-gland", Cables, Note, "Cable end no gland type suits";
    /// A gland picked by hand that does not suit its cable: its diameter, its shield or its armour.
    GlandUnsuited = "gland-unsuited", Cables, Warning, "Gland that does not suit its cable";
    /// A cable value ECAD does not read (out of bounds); it is ignored.
    CableBadValue = "cable-bad-value", Cables, Warning, "Cable value ECAD does not read";
    /// A cable with a drain core and no screen.
    CableDrainUnshielded = "cable-drain-unshielded", Cables, Warning, "Drain core on a cable with no shield";
    /// Two network connections have one address on one network.
    NetworkAddressTwice = "network-address-twice", Devices, Error, "Network address given twice";
    /// A network port with the end of more than one cable.
    NetworkPortTwice = "network-port-twice", Devices, Error, "Network port with two cables";
    /// A cable's end at a network port that its device does not have.
    NetworkPortGone = "network-port-gone", Devices, Error, "Cable at a network port that is gone";
    /// An address that no device on a network of its type has.
    NetworkAddressWrong = "network-address-wrong", Devices, Warning, "Address its network does not have";
    /// Two channels of one PLC share a tag (without case).
    PlcVariableTwice = "plc-variable-twice", Plc, Error, "PLC variable given twice in one PLC";
    /// A tag an export leaves out (a control character, too long).
    PlcVariableChars = "plc-variable-chars", Plc, Warning, "PLC variable an export leaves out";
    /// A built-in default failed to load (not reachable in a tested
    /// build); the affected entries use their kind's safe value.
    DefaultsDamaged = "defaults-damaged", Pages, Warning, "Built-in defaults damaged: safe values used";
    /// The footprints on a rail need more than its length, or reach past its end.
    RailFull = "rail-full", Panel, Warning, "Rail too full";
    /// Two footprints on one rail overlap.
    RailOverlap = "rail-overlap", Panel, Warning, "Devices overlap on a rail";
    /// A footprint, run or cut-out not wholly on its face.
    OffFace = "off-face", Panel, Warning, "Off its side";
    /// A face of an enclosure with something on it that no page shows (one row per face).
    FaceNotShown = "face-not-shown", Panel, Warning, "Side on no page";
    /// Two things on different faces of an enclosure that would be in one place with its door shut, or one that reaches through the door.
    DepthClash = "depth-clash", Panel, Warning, "Things meet with the door shut";
    /// Two footprints overlap off a shared rail, or a footprint overlaps a run.
    FootprintOverlap = "footprint-overlap", Panel, Warning, "Footprints overlap";
    /// A footprint whose device has another location than its enclosure.
    FootprintLocation = "footprint-location", Panel, Warning, "Placed in another location's panel";
    /// A placed device with no size: drawn at the placeholder size.
    NoSize = "no-size", Panel, Note, "Placed device with no size";
    /// Devices of an enclosure's location still to place (one row per enclosure).
    NotInPanel = "not-in-panel", Panel, Note, "Devices not in the panel yet";
    /// An enclosure's faces do not fit the sheet at its page's scale.
    PanelTooBig = "panel-too-big", Panel, Warning, "Panel does not fit the sheet at its scale";
    /// An enclosure's mounting plate is wider or taller than the enclosure itself.
    PlateTooBig = "plate-too-big", Panel, Warning, "Mounting plate too large for its enclosure";
    /// A dimension whose anchor is gone.
    DimensionOrphan = "dimension-orphan", Panel, Note, "A dimension lost its end";
    /// A laid busbar with nothing to lie across on its rail: an end device that left it, or with Auto ends no device its runs join.
    BusbarOffRail = "busbar-off-rail", Panel, Warning, "Comb busbar not drawn: a device left its rail";
    /// A laid busbar whose runs also join devices on another rail: the BOM counts the piece on its own rail only (one row per other rail).
    BusbarTwoRails = "busbar-two-rails", Panel, Warning, "Comb busbar on two rails, counted on one";
    /// A panel item's note that a page showing the item has no room for (one row per page).
    PanelNoteNotShown = "panel-note-not-shown", Panel, Warning, "Panel note does not fit its page";
    /// A loose part with the part number of a drawn rail, trunking run or enclosure: counted twice on
    /// the BOM.
    LooseAndDrawn = "loose-and-drawn", Panel, Note, "Loose part also drawn on a panel";
    /// A source running more than its capacity.
    PowerOver = "power-over", Power, Error, "Current drawn above the supply's capacity";
    /// A source running above the warn level of its capacity.
    PowerAboveWarn = "power-above-warn", Power, Warning, "Supply above its warn level";
    /// A source's inrush above its boost.
    PowerPeakOver = "power-peak-over", Power, Warning, "Inrush above the supply's boost";
    /// A source with a load whose current is not known, so it is not checked against its capacity: one row per source.
    PowerLoadMissing = "power-load-missing", Power, Note, "Supply not checked against its capacity (a load's current is not known)";
    /// A load fed by more than one source.
    PowerTwoSources = "power-two-sources", Power, Warning, "Load fed by two sources";
    /// A load with a wire on it that no source reaches: it counts nowhere.
    PowerLoadUnreached = "power-load-unreached", Power, Note, "Load reached by no source";
    /// A source with loads and no rated current.
    PowerNoCapacity = "power-no-capacity", Power, Note, "Supply with loads but no rated current";
    /// Loads under sources with no current and no power (one count row).
    PowerNoLoadData = "power-no-load-data", Power, Note, "Loads with no current data", count;
    /// A motor with power and no rated current.
    PowerMotorNoCurrent = "power-motor-no-current", Power, Note, "Motor with no rated current";
    /// A potential that sources feed with no supply typed.
    PowerNoSupply = "power-no-supply", Power, Note, "Potential with no supply typed";
    /// A potential's loose nets reach no source.
    PowerPotentialUnfed = "power-potential-unfed", Power, Note, "Potential nets reach no supply";
    /// A power or heat value out of range in a file made elsewhere: it is not used.
    PowerValueIgnored = "power-value-ignored", Power, Note, "Power value out of range, not used";
    /// Sources that feed each other in a loop: the looping draw is left out.
    PowerLoop = "power-loop", Power, Warning, "Supplies feed each other in a loop";
    /// A source's trace stopped at its bound.
    PowerTraceBounded = "power-trace-bounded", Power, Note, "Supply trace stopped at its bound";
    /// A power supply or transformer with no connection point given a role.
    PowerNoSupplySide = "power-no-supply-side", Power, Note, "Power supply with no supply side";
    /// A potential's Fed by names a device no longer in the project.
    PowerFedByMissing = "power-fed-by-missing", Power, Warning, "Potential fed by a device that is gone";
    /// an enclosure whose heat loss is above its capacity.
    HeatOver = "heat-over", Power, Error, "Heat loss above the enclosure's capacity";
    /// An enclosure whose heat loss is above the warn level of its capacity.
    HeatAboveWarn = "heat-above-warn", Power, Warning, "Enclosure heat loss above its warn level";
    /// An enclosure whose heat rests on a load whose current is not known, so it is not checked against its capacity.
    HeatLoadMissing = "heat-load-missing", Power, Note, "Enclosure not checked against its capacity (a load's current is not known)";
    /// A heated enclosure whose heaters give less than it needs.
    HeatHeaterShort = "heat-heater-short", Power, Warning, "Enclosure heater too small";
    /// An enclosure whose inside limit is not above its ambient.
    HeatLimitBelowAmbient = "heat-limit-below-ambient", Power, Error, "Enclosure limit not above its ambient";
    /// An enclosure with heat conditions and no heat transfer chosen.
    HeatNoTransfer = "heat-no-transfer", Power, Note, "Enclosure with no heat transfer chosen";
    /// An enclosure's devices with no heat loss typed (one row per enclosure).
    HeatNoLoss = "heat-no-loss", Power, Note, "Devices with no heat loss typed";
    /// An image whose picture's bytes are gone from the project file, or damaged.
    ImageLost = "image-lost", Pages, Warning, "Picture missing or damaged";
    /// A panel that follows a 3D design and has devices or runs that stand elsewhere, or have another size or part, there (one row per
    /// enclosure).
    DiffersFrom3d = "differs-from-3d", Panel, Warning, "Panel not as in 3D";
    /// Parts of the 3D design the last update did not put on the panel, or drew plainer than asked (one row per enclosure).
    LeftOutOf3dUpdate = "left-out-of-3d-update", Panel, Warning, "Left out by the last update from 3D";
    /// A device drawn as a rectangle because its size changed since its picture was taken in 3D.
    PictureOutOfDate = "picture-out-of-date", Panel, Note, "Picture from 3D of another size";
    /// A part view of a panel from 3D whose bytes are gone from the project file, or damaged (one row per enclosure).
    ViewLost = "view-lost", Panel, Warning, "Picture from 3D missing or damaged";
}

impl CheckKind {
    /// The kind a JSON name gives.
    pub fn parse(text: &str) -> Option<CheckKind> {
        CheckKind::ALL.into_iter().find(|k| k.name() == text.trim())
    }
}

/// One level's switches: `true` on, `false` off; a check it does not name takes the level below's.
pub type CheckSwitches = BTreeMap<CheckKind, bool>;

/// Whether `check` is on, and which level said so: `project` over `standard` over on.
pub fn check_on(standard: Option<&CheckSwitches>, project: &CheckSwitches, check: CheckKind) -> (bool, RuleSource) {
    if let Some(on) = project.get(&check) {
        return (*on, RuleSource::Project);
    }
    match standard.and_then(|s| s.get(&check)) {
        Some(on) => (*on, RuleSource::Standard),
        None => (true, RuleSource::Builtin),
    }
}

/// An object a finding is about, by its id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum About {
    Wire(WireId),
    /// A drawn line.
    Route(RouteId),
    ConnectionPoint(ConnectionPointId),
    Device(DeviceId),
    /// A continuation or a location box.
    Aid(AidId),
    /// A drawn symbol or a cable's reference end.
    Symbol(RepresentationId),
    Cable(CableId),
    Enclosure(EnclosureId),
    /// A rail, trunking run, cut-out or dimension.
    PanelItem(PanelItemId),
    Page(PageId),
    Folder(FolderId),
    /// A row of the Potentials table.
    Potential(PotentialId),
    /// An entry of the location list.
    Location(LocationId),
    /// An entry of the function list.
    Function(FunctionId),
}

impl About {
    /// Whether the project still has it.
    pub fn exists(self, doc: &Document) -> bool {
        match self {
            About::Wire(x) => doc.wires().contains_key(&x),
            About::Route(x) => doc.routes().contains_key(&x),
            About::ConnectionPoint(x) => doc.connection_points().contains_key(&x),
            About::Device(x) => doc.devices().contains_key(&x),
            About::Aid(x) => doc.aids().contains_key(&x),
            About::Symbol(x) => doc.representations().contains_key(&x),
            About::Cable(x) => doc.cables().contains_key(&x),
            About::Enclosure(x) => doc.enclosures().contains_key(&x),
            About::PanelItem(x) => doc.panel_items().contains_key(&x),
            About::Page(x) => doc.pages().contains_key(&x),
            About::Folder(x) => doc.folders().contains_key(&x),
            About::Potential(x) => doc.settings().wiring.potentials.iter().any(|p| p.id == x),
            About::Location(x) => doc.project().location(x).is_some(),
            About::Function(x) => doc.project().function(x).is_some(),
        }
    }
}

/// Longest fact kept, in characters: a longer one is cut.
pub const MAX_FACT: usize = 255;
/// Most objects, and most facts, one finding keeps.
pub const MAX_FINDING: usize = 256;
/// Longest reason, in characters.
pub const MAX_REASON: usize = 255;

/// What makes a row of Checks the same row (see the module docs).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Finding {
    pub check: CheckKind,
    /// The objects it is about.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub about: Vec<About>,
    /// The facts it reports, as text.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub facts: Vec<Text<MAX_FACT>>,
}

impl Finding {
    /// A finding of `check` about `about` (each once, in id order) reporting `facts` (blank ones left out).
    pub fn new(check: CheckKind, about: impl IntoIterator<Item = About>, facts: impl IntoIterator<Item = String>) -> Self {
        let about: std::collections::BTreeSet<About> = about.into_iter().collect();
        let clean = |f: String| {
            let f: String = f.chars().filter(|c| !c.is_control()).collect::<String>().trim().chars().take(MAX_FACT).collect();
            Text::new(f.trim()).ok()
        };
        Finding {
            check,
            about: about.into_iter().take(MAX_FINDING).collect(),
            facts: facts.into_iter().filter_map(clean).take(MAX_FINDING).collect(),
        }
    }

    /// Whether every object it is about still exists.
    pub fn stands(&self, doc: &Document) -> bool {
        self.about.iter().all(|a| a.exists(doc))
    }
}

/// That a finding is ignored, and why.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ignore {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<Text<MAX_REASON>>,
}

/// The ignored findings.
pub type Ignored = BTreeMap<Finding, Ignore>;

/// [`Ignored`] as a list of `{check, about, facts, reason}`, in order.
pub mod as_list {
    use super::{About, CheckKind, Finding, Ignore, Ignored, MAX_FACT, MAX_REASON, Text};
    use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

    #[derive(Serialize)]
    struct RowRef<'a> {
        check: CheckKind,
        #[serde(skip_serializing_if = "<[About]>::is_empty")]
        about: &'a [About],
        #[serde(skip_serializing_if = "<[Text<MAX_FACT>]>::is_empty")]
        facts: &'a [Text<MAX_FACT>],
        #[serde(skip_serializing_if = "Option::is_none")]
        reason: Option<&'a Text<MAX_REASON>>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Row {
        check: CheckKind,
        #[serde(default)]
        about: Vec<About>,
        #[serde(default)]
        facts: Vec<Text<MAX_FACT>>,
        #[serde(default)]
        reason: Option<Text<MAX_REASON>>,
    }

    /// # Errors
    /// The serializer's own.
    pub fn serialize<S: Serializer>(v: &Ignored, s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(v.iter().map(|(f, i)| RowRef { check: f.check, about: &f.about, facts: &f.facts, reason: i.reason.as_ref() }))
    }

    /// # Errors
    /// A row that does not read, or one finding listed twice.
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Ignored, D::Error> {
        let mut out = Ignored::new();
        for r in Vec::<Row>::deserialize(d)? {
            let f = Finding { check: r.check, about: r.about, facts: r.facts };
            if out.insert(f, Ignore { reason: r.reason }).is_some() {
                return Err(D::Error::custom("one finding is ignored twice"));
            }
        }
        Ok(out)
    }
}

/// The ops that take away the ignores about an object the project no longer has.
pub fn orphaned(doc: &Document) -> Vec<crate::Op> {
    let gone = doc.ignored().iter().filter(|(f, _)| !f.stands(doc));
    gone.map(|(f, i)| crate::Op::SetIgnore { finding: f.clone(), before: Some(i.clone()), after: None }).collect()
}

/// The switches of `level`; `None` when the project has no standard to hold them.
pub fn switches(doc: &Document, level: RuleLevel) -> Option<&CheckSwitches> {
    match level {
        RuleLevel::Project => Some(&doc.settings().checks),
        RuleLevel::Standard => doc.company().map(|s| &s.checks),
    }
}
