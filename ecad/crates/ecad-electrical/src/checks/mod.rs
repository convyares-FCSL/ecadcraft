//! The Checks list: open ends, loose wires, false-looking connections,
//! nets with one connection point, unconnected device points, number and potential conflicts.
//!
//! # Semantics
//! - Every check is derived from the document; nothing is stored.
//! - Checks belong to a **subject**: a net, a conductor, a connection point, a component, or the
//!   project (the unnumbered-nets row). `Checks` keeps the checks by subject and is built whole
//!   only on open, reload or first show (`Checks::build`); after that `Checks::update` re-checks
//!   only the subjects a transaction's ops could change (the update map below). The geometric
//!   checks use a per-page grid of route segments and loose ends ([`GRID_MM`] cells), built with
//!   the list and kept by the same updates.
//!
//! # Update map
//! | Op | Re-checked |
//! | --- | --- |
//! | `CreateWire` / `DeleteWire` (the commit's wire rewrite included) | that conductor; the connection points at its ends; their nets (before and after) and the nets sharing their numbers |
//! | any op that changes a net | the wiring rows ([`miswired`]) of the devices with two points on it, and of those that had such a row |
//! | the same | the supplies that go nowhere: at the devices touched, and at those whose last trace visited a net it changed (the nets are kept) |
//! | the same | the potentials joined on a strip: at that net, and at those whose last trace visited it |
//! | the same | the terminals not linked: at the strips on the changed nets, and at those whose last trace visited one |
//! | `AddRoute` / `RemoveRoute` / `ModifyRoute` | that route (open end, loose route, looks connected, drawn away); free route ends near its old and new path; the connection points it lands on before and after |
//! | `AddConnectionPoint` / `RemoveConnectionPoint` / `ModifyConnectionPoint` (its role) | that point, its device and its net |
//! | `CreateDevice` / `DeleteDevice` / `SetProperty` component | that component (its contact count against its part's `contacts`); its points' nets; continuations with its name (partners) |
//! | `SetProperty` conductor | that conductor's net, and the nets sharing its old and new number |
//! | `AddItem` / `ModifyItem` / `RemoveItem` / representation ops of a route | that route |
//! | the same of a component symbol | routes landing on its points ("drawn away"); continuations with its name |
//! | `EmbedDefinition` / `RemoveDefinition` | components using it and their points |
//! | `SetProjectSettings` changing the numbering or potentials (`wiring` scheme, digits, prefix, table) | every net (rare and explicit) |
//! | `SetProjectSettings` changing anything else (label looks, tags, sheet, reference style) | nothing (sheet and reference style: rows are copied again) |
//! | representation ops of a cable (reference ends), `CreateCable` / `DeleteCable` / cable ops | that cable's reference ends (orphan) |
//! | `RemovePage` | the cables with a reference end on it (orphan) |
//! | pages, layers, versions | nothing (page texts are worked out when shown) |
//!
//! This module reads the document; it changes nothing.

use ecad_model::naming::numbering::Places;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use ecad_model::connectivity::name_key;
use ecad_model::connectivity::wiring;
use ecad_model::document::effect::Effect;
use ecad_model::{CableId, ConnectionPointId, DeviceId, Document, End, NetData, NetKey, ObjectRef, PageId, Pt, RouteEnd, RouteId, Subject, WireId};
use serde_json::Value;

use crate::commands::input::Point;

use crate::wires::{self, ON_WIRE};
use ecad_model::look::Look;

pub mod cables;
pub(crate) mod devices;
mod grid;
mod joined;
pub mod kept;
pub(crate) mod miswired;
pub mod nets;
mod sentence;
pub use sentence::{English, Fill, Sentence, Tongue, placeholders};
pub(crate) mod places;
pub(crate) mod view;
pub mod words_check;

/// The grid cell size of the geometric checks, in millimetres.
pub const GRID_MM: f64 = 10.0;
/// Most rows `checks` returns per call by default, and at most.
pub const DEFAULT_LIMIT: usize = 200;
pub const MAX_LIMIT: usize = 2000;

/// How serious a check is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

impl Severity {
    pub fn name(self) -> &'static str {
        match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
        }
    }
}

/// One row per check kind: its variant, its JSON name
/// (persisted: never renamed), its severity, the words of the Show list and, after them, `count`
/// for a row that shows a count rather than a place (`12 wires`). Generates [`Kind`],
/// [`Kind::ALL`] (in table order), [`Kind::name`], [`Kind::severity`], [`Kind::words`] and
/// [`Kind::is_count`]; a new check is one row here plus its source module.
macro_rules! check_kinds {
    ($($(#[$doc:meta])* $kind:ident = $name:literal, $severity:ident, $words:expr $(, $count:ident)?;)*) => {
        /// What a check found (in the table's order).
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum Kind {
            $($(#[$doc])* $kind,)*
        }

        impl Kind {
            /// Every kind, in table order (the Show list's order).
            pub const ALL: [Kind; [$(stringify!($kind)),*].len()] = [$(Kind::$kind),*];

            /// The JSON name.
            pub fn name(self) -> &'static str {
                match self {
                    $(Kind::$kind => $name,)*
                }
            }

            /// The words of the Show list.
            pub fn words(self) -> &'static str {
                match self {
                    $(Kind::$kind => $words,)*
                }
            }

            pub fn severity(self) -> Severity {
                match self {
                    $(Kind::$kind => Severity::$severity,)*
                }
            }

            /// Whether the kind's row shows a count rather than a place (`12 wires`).
            pub fn is_count(self) -> bool {
                match self {
                    $(Kind::$kind => check_kinds!(@count $($count)?),)*
                }
            }
        }

        /// Written as its JSON name.
        impl serde::Serialize for Kind {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.serialize_str(self.name())
            }
        }

        /// Read from its JSON name.
        impl<'de> serde::Deserialize<'de> for Kind {
            fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let text = <String as serde::Deserialize>::deserialize(d)?;
                Kind::ALL.iter().copied().find(|k| k.name() == text).ok_or_else(|| serde::de::Error::custom(format!("unknown check kind `{text}`")))
            }
        }

        impl schemars::JsonSchema for Kind {
            fn schema_name() -> std::borrow::Cow<'static, str> {
                "CheckKind".into()
            }

            fn json_schema(_generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
                let names: Vec<&str> = Kind::ALL.iter().map(|k| k.name()).collect();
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
    JoinsPotentials = "joins-potentials", Error, "Net joins two potentials";
    /// Two potentials joined on a terminal strip that may be one supply ([`joined`]).
    PotentialsToCheck = "potentials-to-check", Warning, "Terminals of two potentials joined";
    SharedNumber = "shared-number", Error, "Two nets share a number";
    TwoFixed = "two-fixed", Error, "One net, two fixed numbers";
    OpenEnd = "open-end", Warning, "Open end";
    LooseWire = "loose-wire", Warning, "Loose wire";
    /// A drawn line with a free end carries no wire until both ends land.
    NoWireYet = "no-wire-yet", Info, "Line not connected at both ends: no wire yet";
    LooksConnected = "looks-connected", Warning, nets::looks_connected_words();
    DrawnAway = "drawn-away", Warning, "End drawn away from its connection point";
    SinglePoint = "single-point", Warning, "Net with a single connection point";
    Unconnected = "unconnected", Info, "Connection point not connected";
    /// A connection point with more wires than it accepts.
    OverCount = "over-count", Error, "Connection point has more wires than it accepts";
    /// A coil, lamp, two-point load or three-winding motor with two of its points on one net.
    LoadShorted = "load-shorted", Error, "Load with both sides on one net";
    /// A pole of a contact or protective device with both sides on one net.
    ContactBypassed = "contact-bypassed", Warning, "Contact with both sides on one net";
    /// A pole wired on one side only, whose supply comes to no load.
    SupplyDeadEnd = "supply-dead-end", Warning, "Supply that goes nowhere";
    /// Terminals of one strip and one potential on separate nets, one fed, the other coming only to loads.
    StripNotLinked = "strip-not-linked", Warning, "Terminals of one potential not linked";
    /// A supply's two outputs on one net.
    SupplyShorted = "supply-shorted", Error, "Supply with its outputs joined";
    LonelyContinuation = "lonely-continuation", Info, "Continuation without partner";
    /// An arrow with a wire on its tail and another on its tip (a wire lands on one place of an arrow, never both).
    ArrowLandedTwice = "arrow-landed-twice", Warning, "Arrow with wires on both its tail and its tip";
    MixedPotentials = "mixed-potentials", Info, "Mixed potentials in one net";
    Unnumbered = "unnumbered", Info, "Unnumbered nets", count;
    UnknownName = "unknown-name", Warning, "Continuation name not a potential";
    /// Two cables, or a cable and a device, share a tag (one namespace).
    DuplicateTag = "duplicate-tag", Error, "Two cables share a tag";
    /// A provisional tag.
    ProvisionalTag = "provisional-tag", Warning, "Provisional tag";
    /// Nets without a number while provisional tags are on: one summary row.
    ProvisionalWires = "provisional-wires", Warning, "Wire numbers provisional", count;
    /// A device's stored location is the context of none of its
    /// symbols.
    LocationUnused = "location-unused", Warning, "Location used by none of its symbols";
    /// The same for its function.
    FunctionUnused = "function-unused", Warning, "Function used by none of its symbols";
    /// A device whose location was set by hand has a symbol inside a
    /// location box of another location; one row on every placed symbol of the device.
    TiedLocations = "symbol-tied-locations", Error, "Symbol tied to multiple locations";
    /// The same for its function.
    TiedFunctions = "symbol-tied-functions", Error, "Symbol tied to multiple functions";
    /// A stored function or location names no entry of the project's list.
    DesignationMissing = "designation-missing", Warning, "Function or location no longer in the list";
    /// Two entries of one aspect share a code (only a branch merge makes them).
    DesignationDuplicate = "designation-duplicate", Warning, "Two entries share a code";
    /// A device with two heads (only a merge makes them).
    TwoHeads = "two-heads", Warning, "A device with two heads";
    /// A device drawn with additional main symbols and no main symbol (its main symbol was deleted).
    AdditionalAlone = "additional-alone", Warning, "Additional main symbol without a main symbol";
    /// A busbar none of whose runs is drawn.
    BusbarNotDrawn = "busbar-not-drawn", Info, "Busbar not drawn";
    /// A location box outline crosses itself.
    BoxCrosses = "box-crosses", Warning, "Location box outline crosses itself";
    /// Two location boxes overlap without nesting.
    BoxesOverlap = "boxes-overlap", Info, "Location boxes overlap without nesting";
    /// Required fields left blank: one count row per field the project requires (Settings ▸ Checks).
    RequiredBlank = "required-blank", Info, "Required fields left blank", count;
    /// A device with more contacts of a kind drawn than its part offers.
    TooManyContacts = "too-many-contacts", Warning, "More contacts than the part offers";
    /// A device whose group has typed rating fields, none
    /// set (a rating note does not count).
    NoRating = "no-rating", Warning, "Device with no rating";
    /// A motor whose rated voltage or frequency differs from the supply typed on its potentials.
    SupplyMismatch = "supply-mismatch", Warning, "Rating differs from its supply";
    /// A device whose stored data differs from what its symbol draws (a fuse bank's ways, a
    /// protective earth point).
    SymbolMismatch = "symbol-mismatch", Warning, "Data differs from its symbol";
    /// A strip with more terminals drawn than it offers.
    TooManyTerminalBlocks = "too-many-terminal-blocks", Warning, "More terminals than the strip offers";
    /// A terminal strip with one terminal drawn.
    StripOnePosition = "strip-one-position", Warning, "Terminal strip with one terminal";
    /// Two terminals of one strip with one label.
    TerminalBlockTwice = "terminal-block-twice", Error, "Terminal drawn twice";
    /// A cable with more members than cores offered.
    TooManyCores = "too-many-cores", Warning, "More cores used than the cable offers";
    /// Two members of one cable with one core label.
    CoreTwice = "core-twice", Warning, "Core used by two wires";
    /// A cable reference end with no other end.
    OrphanReference = "orphan-reference", Warning, "Cable reference with no other end";
    /// An accessory placed after or on a position the strip lacks.
    AccessoryOrphan = "accessory-orphan", Warning, "Accessory at a position the strip lacks";
    /// A jumper bar spanning a partition.
    JumperBarAcrossPartition = "jumper-bar-across-partition", Warning, "Jumper bar crosses a partition";
    /// A jumper bar naming positions the strip does not have.
    JumperBarOrphan = "jumper-bar-orphan", Warning, "Jumper bar names positions the strip lacks";
    /// A contact table the user placed overlaps the title block.
    TableOverTitle = "table-over-title", Warning, "Contact table over the title block";
    /// A generated page grew onto another page's number.
    ContinuationClash = "continuation-clash", Warning, "Report pages run into another page's number";
    /// A sub-part whose device no longer exists, or is itself a sub-part.
    SubpartOrphan = "subpart-orphan", Error, "Sub-part without its device";
    /// Two sub-parts of one device with one name.
    SubpartTwice = "subpart-twice", Error, "Sub-part name used twice on one device";
    /// A level of a multi-level position drawn twice.
    LevelTwice = "level-twice", Error, "Terminal level drawn twice";
    /// A terminal level drawn with fewer than two clamps: where its conductors land cannot be told apart.
    LevelOneClamp = "level-one-clamp", Error, "Terminal level with one clamp";
    /// A position whose levels are drawn by symbols of two types.
    PositionMixed = "position-mixed", Warning, "Position mixes terminal types";
    /// A jumper bar naming a level its position does not have.
    LevelMissing = "level-missing", Warning, "Jumper bar names a level the position lacks";
    /// A strip whose offer or terminal parts name a terminal type the project's libraries do not have.
    TerminalTypeUnknown = "terminal-type-unknown", Warning, "Strip names a terminal type no library has";
    /// Fuse terminals that are devices of their own (one count row).
    FuseDevice = "fuse-device", Info, "Fuse terminals that are devices of their own";
    /// Built-in symbols the project embeds in an older version than the library's (one count row).
    StarterOutOfDate = "starter-out-of-date", Info, "Built-in symbols older than the library", count;
    /// Fuse positions with no rating (one count row).
    NoFuseRating = "no-fuse-rating", Info, "Fuse positions without a rating";
    /// A wire or core colour code the app does not know (drawn in ink).
    UnknownColour = "unknown-colour", Info, "Colour code not defined (drawn in ink); define it in Standards";
    /// A page with more two-colour dashes than it draws (one row per page).
    DashesLeftOut = "dashes-left-out", Warning, "Two-colour wires drawn in one colour (too many dashes on the page)";
    /// Two cards in one slot of a rack.
    SlotTwice = "slot-twice", Error, "Two cards in one slot";
    /// A card naming a rack that is not in the project.
    RackMissing = "rack-missing", Warning, "Card names a rack that is not in the project";
    /// A card in a slot its rack does not have (or in a rack but no slot).
    SlotRange = "slot-range", Warning, "Card in a slot its rack does not have";
    /// PLC cards in no rack (one count row).
    Unracked = "unracked", Info, "PLC cards in no rack", count;
    /// One channel drawn twice.
    ChannelTwice = "channel-twice", Error, "Channel drawn twice";
    /// A channel drawn beyond its card's channel count.
    ChannelOver = "channel-over", Warning, "Channel beyond the card's count";
    /// A channel drawn by a symbol of another card type.
    ChannelType = "channel-type", Warning, "Channel drawn as another card type";
    /// Two cards' address blocks overlap.
    AddressOverlap = "address-overlap", Warning, "Address blocks overlap";
    /// One address given to two channels (one typed).
    AddressTwice = "address-twice", Warning, "Address given twice";
    /// A block past byte 65 535.
    AddressOverflow = "address-overflow", Warning, "Address block past byte 65535";
    /// Used channels with no address (one count row).
    NoAddress = "no-address", Info, "Used channels with no address";
    /// A wire that runs on through a PLC card to another point.
    WireThroughCard = "wire-through-card", Warning, "Wire runs through a PLC card";
    /// A run's texts are wider or deeper than its cells at the
    /// project's text styles (Info; nothing is shrunk).
    PlcTextWide = "plc-text-wide", Info, "PLC texts wider than their cells";
    /// A connector pin drawn twice on one half.
    ConnectorPinTwice = "connector-pin-twice", Error, "Connector pin drawn twice on one half";
    /// A connector whose whole halves are of two families.
    ConnectorFamily = "connector-family", Warning, "Connector halves of two families";
    /// A connector whose whole halves differ in size.
    ConnectorSize = "connector-size", Warning, "Connector halves of two sizes";
    /// A connector's pins with no mate (one count row per connector).
    ConnectorLonePin = "connector-lone-pin", Info, "Connector pins without a mate";
    /// A connector pin numbered beyond its `pins`.
    ConnectorOver = "connector-over", Info, "Connector pin beyond its pin count";
    /// Fuses (of banks, strips and fuse terminals) that no part line serves (one count row).
    FuseNoInsert = "fuse-no-insert", Info, "Fuses without an insert", count;
    /// One part number with two article numbers.
    ArticleConflict = "article-conflict", Warning, "One part, two Supplier Part Nos";
    /// A part line's `for` names a fuse or position the device does not have.
    PartForMissing = "part-for-missing", Warning, "Part line names a fuse or position the device lacks";
    /// A device lists one part on two or more lines that serve the same thing: two of a part is quantity 2 on one line.
    PartTwice = "part-twice", Warning, "Same part listed twice on one device";
    /// Something on the BOM with nothing bought: a device with no main part, a drawn connector half with none, or an
    /// enclosure, rail, trunking run or busbar with none. A BOM lists what is bought, so it has no BOM row; this is
    /// where it shows.
    NoPart = "no-part", Info, "No part chosen";
    /// A `part.` key, or an item's `qty` or `unit`, ECAD does not read.
    /// An object's style choice names no style (drawn with the next level's).
    StyleUnknown = "style-unknown", Info, "Style not found; drawn without it";
    /// Style records past the bounds, ignored.
    StyleLimits = "style-limits", Info, "Style records past the limits are ignored";
    /// A wire's own category names no category (drawn without one).
    CategoryUnknown = "category-unknown", Info, "Wire category not found; drawn without one";
    /// Two categories name one potential (the first by ID is used).
    CategoryPotentialTwice = "category-potential-twice", Warning, "Two wire categories are the default for one potential";
    /// A category with a part number has no allowance: its BOM row
    /// has no length.
    WireAllowance = "wire-allowance", Info, "Wire length not set (set an allowance in Standards)";
    /// A page's `page.type` names no page type.
    PageTypeUnknown = "page-type-unknown", Warning, "Page type not found; drawn as its usual type";
    /// A `folder.<id>.start` names no folder or is not 1–6 digits.
    FolderStartUnknown = "folder-start-unknown", Info, "Folder start number not read";
    /// A folder's run of numbers reaches another run's.
    FolderRunsOverlap = "folder-runs-overlap", Warning, "A folder's page numbers run into another folder's";
    /// The cover's symbol legend shows fewer symbols than are
    /// used.
    CoverLegendCut = "cover-legend-cut", Info, "The cover's symbol legend does not show every symbol";
    /// Stored cover notes past the bounds, read cut.
    CoverNotesCut = "cover-notes-cut", Warning, "The cover's notes are past 40 notes of 400 characters; the rest are not shown";
    RatingUnder = "rating-under", Error, "Wire or cable rated below its protective device";
    RatingTooHot = "rating-too-hot", Error, "Conductor at or above its maximum temperature";
    RatingLoadOver = "rating-load-over", Warning, "Load above the protective device's rating";
    /// The load on a device's wires and cables is not all known, so it is not checked against its rating: one row per device.
    RatingLoadMissing = "rating-load-missing", Info, "Load not checked against the protective device's rating (a current is not known)";
    VoltdropOver = "voltdrop-over", Warning, "Volt drop over its limit";
    RatingBundlingUnset = "rating-bundling-unset", Warning, "Panel wires with no bundling factor";
    RatingDeviceMissing = "rating-device-missing", Warning, "Protected by names no device";
    RatingNoDevice = "rating-no-device", Info, "Rated wires and cables with no protective device";
    RatingTwoDevices = "rating-two-devices", Info, "Fed by two protective devices";
    RatingDeviceUnread = "rating-device-unread", Info, "Device rating has no readable current";
    RatingNamedDevice = "rating-named-device", Info, "Protected by a device that is not a protective kind";
    RatingNoData = "rating-no-data", Info, "Protected wires with no rating data";
    RatingNoTable = "rating-no-table", Info, "No rating table value for this subject";
    RatingTableBadRow = "rating-table-bad-row", Info, "Rating table rows not read";
    RatingTableOdd = "rating-table-odd", Info, "Rating table values out of order";
    RatingAssumed = "rating-assumed", Info, "Cables with no cable type (values assumed)";
    RatingNoCurrent = "rating-no-current", Info, "Cables with no load and no device (no volt drop)";
    /// Rated wires and cables whose volt drop cannot be worked out: one row for each thing missing, wires and cables apart.
    VoltdropMissing = "voltdrop-missing", Info, "Wires and cables with no volt drop (a value is missing)";
    /// A cable whose cores' line potentials are on different supplies.
    RatingSupplyMixed = "rating-supply-mixed", Info, "Cable cores on different supplies";
    /// A cable on one line of a three-phase supply with no line-to-neutral voltage typed (no volt drop).
    RatingSupplyNoVoltage = "rating-supply-no-voltage", Info, "Cable supply with no line-to-neutral voltage";
    RatingBadValue = "rating-bad-value", Info, "Rating value ECAD does not read";
    /// A cable core not connected at both ends, not marked spare: a warning, as a spare core is normal until marked.
    CoreOpen = "core-open", Warning, "Cable core not assigned (slash or add a wire, or mark it spare)";
    /// A bound value is cut in the title block on at least one page.
    TitleValueCut = "title-value-cut", Info, "A value is cut in the title block";
    /// A frame has fields this build cannot fill, or items past the bounds.
    TitleBindingUnknown = "title-binding-unknown", Info, "Title block fields this build cannot fill";
    /// A page's own sheet differs from its frame's; the frame wins.
    FrameSheetDiffers = "frame-sheet-differs", Warning, "Page sheet differs from its frame's; the frame wins";
    /// A cable built in Project ▸ Cables that is not in the drawing yet
    /// (Info; Warning in the release check).
    CableNotDrawn = "cable-not-drawn", Info, "Cable not in the drawing yet";
    /// A cable with no length (one row per cable) while the project requires one (`cable.length`): its cable type's
    /// used length leaves it out.
    CableNoLength = "cable-no-length", Info, "Cable with no length";
    /// A core on a line with one end landed: it moves onto a wire when
    /// the other end lands.
    CoreOneEnd = "core-one-end", Warning, "Core landed at one end only";
    /// A core's stored place is not where the drawing puts it (a file made elsewhere): reading never
    /// works it out, so it is reported.
    CorePlaceStale = "core-place-stale", Error, "Core's stored place disagrees with the drawing";
    /// A drawn cable end differs from that end's planned location.
    CableEndOffPlan = "cable-end-off-plan", Warning, "Cable end drawn away from its plan";
    /// A drawn cable whose cores land in more than one place at one end, or one core that runs apart from the others: a
    /// cable has two ends.
    CableEndPlaces = "cable-end-places", Warning, "Cable cores do not run between the same two places";
    /// A drawn cable end with no gland size.
    NoGland = "no-gland", Info, "Cable end with no gland size";
    /// A cable value ECAD does not read (out of bounds); it is ignored.
    CableBadValue = "cable-bad-value", Warning, "Cable value ECAD does not read";
    /// A cable with a drain core and no screen.
    CableDrainUnshielded = "cable-drain-unshielded", Warning, "Drain core on a cable with no screen";
    /// Two channels of one PLC share a tag (without case).
    PlcTagTwice = "plc-tag-twice", Error, "PLC tag given twice in one PLC";
    /// A tag an export leaves out (a control character, too long).
    PlcTagChars = "plc-tag-chars", Warning, "PLC tag an export leaves out";
    /// A built-in default failed to load (not reachable in a tested
    /// build); the affected entries use their kind's safe value.
    DefaultsDamaged = "defaults-damaged", Warning, "Built-in defaults damaged: safe values used";
    /// The footprints on a rail need more than its length, or reach past its end.
    RailFull = "rail-full", Warning, "Rail too full";
    /// Two footprints on one rail overlap.
    RailOverlap = "rail-overlap", Warning, "Devices overlap on a rail";
    /// A trunking run's estimated fill is over its limit.
    TrunkingFill = "trunking-fill", Warning, "Trunking fill over its limit (estimated)";
    /// A wire beside a trunking run has a cross-section with no outer diameter in the standard.
    TrunkingFillNoData = "trunking-fill-no-data", Info, "Trunking fill not known: type outer diameters in Standards \u{25b8} Panel";
    /// A footprint, run or cut-out not wholly on its face.
    OffFace = "off-face", Warning, "Off the plate or door";
    /// Two footprints overlap off a shared rail, or a footprint overlaps a run.
    FootprintOverlap = "footprint-overlap", Warning, "Footprints overlap";
    /// A footprint whose device has another location than its enclosure.
    FootprintLocation = "footprint-location", Warning, "Placed in another location's panel";
    /// A placed device with no size: drawn at the placeholder size.
    NoSize = "no-size", Info, "Placed device with no size";
    /// Devices of an enclosure's location still to place (one row per enclosure).
    NotInPanel = "not-in-panel", Info, "Devices not in the panel yet";
    /// An enclosure's faces do not fit the sheet at its page's scale.
    PanelTooBig = "panel-too-big", Warning, "Panel does not fit the sheet at its scale";
    /// An enclosure's mounting plate is wider or taller than the enclosure itself.
    PlateTooBig = "plate-too-big", Warning, "Mounting plate bigger than its enclosure";
    /// A dimension whose anchor is gone.
    DimensionOrphan = "dimension-orphan", Info, "A dimension lost its end";
    /// A busbar with an end device not on its rail: it draws nothing and counts 0 on the BOM.
    BusbarOffRail = "busbar-off-rail", Warning, "Busbar not drawn: a device left its rail";
    /// A panel item's note that a page showing the item has no room for (one row per page).
    PanelNoteNotShown = "panel-note-not-shown", Warning, "Panel note does not fit its page";
    /// A loose part with the part number of a drawn rail, trunking run or enclosure: counted twice on
    /// the BOM.
    LooseAndDrawn = "loose-and-drawn", Info, "Loose part also drawn on a panel";
    /// A source running more than its capacity.
    PowerOver = "power-over", Error, "Supply runs over its capacity";
    /// A source running above the warn level of its capacity.
    PowerAboveWarn = "power-above-warn", Warning, "Supply above its warn level";
    /// A source's peak past its peak limit.
    PowerPeakOver = "power-peak-over", Warning, "Supply peak over its limit";
    /// A source with a load whose current is not known, so it is not checked against what it gives: one row per source.
    PowerLoadMissing = "power-load-missing", Info, "Supply not checked against its load (a load's current is not known)";
    /// A load fed by more than one source.
    PowerTwoSources = "power-two-sources", Warning, "Load fed by two sources";
    /// A source with loads and no rated current.
    PowerNoCapacity = "power-no-capacity", Info, "Supply with loads but no rated current";
    /// Loads under sources with no current, power or supply current (one count row).
    PowerNoLoadData = "power-no-load-data", Info, "Loads with no current data", count;
    /// A motor with power and no rated current.
    PowerMotorNoCurrent = "power-motor-no-current", Info, "Motor with no rated current";
    /// A potential that sources feed with no supply typed.
    PowerNoSupply = "power-no-supply", Info, "Potential with no supply typed";
    /// A potential's loose nets reach no source.
    PowerPotentialUnfed = "power-potential-unfed", Info, "Potential nets reach no supply";
    /// A power or heat value out of range in a file made elsewhere: it is not used.
    PowerValueIgnored = "power-value-ignored", Info, "Power value out of range, not used";
    /// Sources that feed each other in a loop: the looping draw is left out.
    PowerLoop = "power-loop", Warning, "Supplies feed each other in a loop";
    /// A source's trace stopped at its bound.
    PowerTraceBounded = "power-trace-bounded", Info, "Supply trace stopped at its bound";
    /// A power supply or transformer with no connection point given a role.
    PowerNoSupplySide = "power-no-supply-side", Info, "Power supply with no supply side";
    /// A potential's Fed by names a device no longer in the project.
    PowerFedByMissing = "power-fed-by-missing", Warning, "Potential fed by a device that is gone";
    /// An enclosure making more heat than it can lose at its limit.
    HeatOver = "heat-over", Error, "Enclosure makes more heat than it can lose";
    /// An enclosure above the warn level of what it can lose.
    HeatAboveWarn = "heat-above-warn", Warning, "Enclosure heat above its warn level";
    /// An enclosure whose heat rests on a load whose current is not known, so it is not checked against what it can lose.
    HeatLoadMissing = "heat-load-missing", Info, "Enclosure not checked against its heat (a load's current is not known)";
    /// A heated enclosure whose heaters give less than it needs.
    HeatHeaterShort = "heat-heater-short", Warning, "Enclosure heater too small";
    /// An enclosure whose inside limit is not above its ambient.
    HeatLimitBelowAmbient = "heat-limit-below-ambient", Error, "Enclosure limit not above its ambient";
    /// An enclosure with heat conditions and no heat transfer chosen.
    HeatNoTransfer = "heat-no-transfer", Info, "Enclosure with no heat transfer chosen";
    /// An enclosure's devices with no dissipation typed (one row per enclosure).
    HeatNoLoss = "heat-no-loss", Info, "Devices with no dissipation typed";
    /// A drawing from 3D whose map was built from another export of its enclosure.
    UnderlayOutOfDate = "underlay-out-of-date", Warning, "Drawing from 3D out of date";
    /// A drawing from 3D whose map names a device the project lacks (one row each).
    UnderlayUnknownDevice = "underlay-unknown-device", Info, "Drawing from 3D names a device not in the project";
}

impl Kind {
    /// The kind a JSON name gives.
    pub fn parse(text: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.name() == text.trim())
    }
}

/// What a row points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Object {
    Wire(WireId),
    /// A drawn route.
    Route(RouteId),
    ConnectionPoint(ConnectionPointId),
    Device(DeviceId),
    /// A drawing aid: a location box.
    Aid(ecad_model::AidId),
    /// A cable reference end.
    Reference(ecad_model::RepresentationId),
    Cable(ecad_model::CableId),
    Enclosure(ecad_model::EnclosureId),
    /// A rail, trunking run, cut-out or dimension.
    PanelItem(ecad_model::PanelItemId),
    None,
}

/// What a fix button on a row does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fix {
    /// `joinwires {at}` on the row's page (Looks connected: **Join**).
    Join(Pt),
    /// `renumberwires {scope: "unnumbered"}`.
    NumberThem,
    /// Open Finalise numbering: the Renumber dialog, not a direct write.
    Finalise,
    /// **Use +CP1**: set the device's value of the aspect to the one
    /// context all its symbols share (`setlocation`).
    UseContext(DeviceId, crate::locations::designations::Aspect),
    /// **Set location** / **Set function**: the inspector's row of that device or box.
    SetDesignation(DeviceId, crate::locations::designations::Aspect),
    /// **Show in Settings**: Settings ▸ Project info ▸ Functions and locations.
    ShowDesignations,
    /// Open Reports on the BOM tab with Only ? on.
    ShowReports,
    /// **Update from library**: `starterupdate`, every out-of-date built-in symbol.
    UpdateStarters,
    /// Offer the drawn count (`setprop terminal_blocks`, PE kept): Offer 14.
    OfferDrawn(DeviceId),
    /// Renumber the strip's terminal blocks (`renumber {kind: "terminal_blocks"}`).
    RenumberStrip(DeviceId),
    /// Focus Properties ▸ Cores on the cable.
    SetCores(ecad_model::CableId),
    /// Give the member the next free core (`cablecore`).
    NextFreeCore(WireId),
    /// Open Reports on the Cables tab with Only ? on.
    ShowCables,
    /// The strip's orphan key (index into its kept orphans): **Move to end** (items
    /// appended to `acc.end`, key cleared) or **Remove** (key cleared).
    AccessoryOrphan(DeviceId, u16),
    /// Jumper bar `n` crossing the partition after position index `at`: **Split jumper bar at**
    /// (`jumper split_at`) or **Remove partition** (`accessory remove [partition]`).
    JumperBarAcrossPartition(DeviceId, u16, u16),
    /// Jumper bar `n` names missing positions: **Drop missing positions** or **Delete jumper bar**.
    JumperBarOrphan(DeviceId, u16),
    /// **Move table…** starts `mirrormove` for the device.
    MoveTable(DeviceId),
    /// **Make main symbol**: `mainsymbol` on this additional main symbol.
    MainSymbol(ecad_model::RepresentationId),
    /// **Renumber…** opens this page's number field.
    RenumberPage(PageId),
    /// **Move to next free** (the level drawn twice, to the next position of its type
    /// with that level free; `terminalblocklabel {connection_point, move_to: "next"}`).
    MoveToNextFree(ConnectionPointId),
    /// **Move to new position** (the other type's levels; `terminalblocklabel {connection_point,
    /// move_to: "new"}`).
    MoveToNewPosition(ConnectionPointId),
    /// Jumper bar `n` names missing levels: **Drop missing levels** or **Delete jumper bar**.
    LevelMissing(DeviceId, u16),
    /// **Show** the fuse terminal devices, each with **Make strip position**
    /// (`toposition`).
    FuseDevices,
    /// A PLC row's buttons, from the kept PLC model
    /// (`crate::plc::Plc::fix_commands`).
    Plc(DeviceId, crate::plc::PlcFix),
    /// **Move to next free** (`pinlabel {terminal, to: "next"}`).
    ConnectorNextPin(ConnectionPointId),
    /// **Set pins to n** (`setprop pins`).
    SetPins(DeviceId, u32),
    /// **Place mates**: Place ▸ Connector on this connector, pin by pin, on the side
    /// the lone pins lack.
    PlaceMates(DeviceId, crate::symbols::Side),
    /// **Ignore** this warning on this connector (`setprop ignore.<kind> yes`).
    IgnoreConnector(DeviceId, Kind),
    /// **Use A-0110 for all**: the most common article number of the part of line
    /// `n` of the device, or of the item (`article`).
    UseArticle(crate::reports::Owner, u8),
    /// **Remove 9**: drop the names line `n`'s `for` lists that the device lacks
    /// (`partline set for`).
    DropMissingFor(DeviceId, u8),
    /// **Merge, quantity 2** (none when one line can't hold the sum) and **Remove the repeat**: the lines that repeat
    /// the device's part line `n` (0: its main part) become that one line (`partline {repeats}`).
    PartTwice(DeviceId, u8, Option<crate::reports::bom::Qty>),
    /// **Choose part**: go to what has nothing bought (a device, with its Parts (BOM) section open; an enclosure, rail,
    /// trunking run or busbar, on its panel page) to give it a part.
    ChoosePart(crate::reports::Owner),
    /// **Go to** Settings ▸ Standards at this catalogue (`text`, `wire`…).
    OpenStandards(ecad_model::StyleCatalogue),
    /// A page type or folder start row's fix.
    Page(crate::pages::page_types::PageFix),
    /// A panel layout row's fix.
    Panel(crate::panel::checks::PanelFix),
    /// **Show rating**: select the subject in Project ▸ Wires or Cables, Rating unfolded.
    ShowRating(crate::circuits::RatedSubject),
    /// **Use 2.5 mm²**: the conductor's own `cross_section`.
    UseSize(WireId, f64),
    /// **Change cable type…** filtered to this size (mm²).
    PickCableType(CableId, f64),
    /// **Use Datasheet** (`rating {basis}`).
    SetBasis(crate::circuits::RatedSubject, ecad_model::objects::wire::Basis),
    /// **Clear Protected by**.
    ClearProtectedBy(crate::circuits::RatedSubject),
    /// **Choose a table**, **Set project bundling**: Settings ▸ Standards ▸ Defaults at Rating.
    ChooseRatingTable,
    /// **Show** the rated wires (Project ▸ Wires).
    ShowRatedWires,
    /// An open core, by its place in [`crate::styles::cable::open_cores`]:
    /// **Mark spare** (one `setprop`) or **Go to the open end**.
    CoreOpen(CableId, u16),
    /// **Edit block** opens Library ▸ Title blocks on the page's frame with item `n` selected.
    EditTitleBlock(PageId, u16),
    /// **Clear the page's sheet** (`setprop` page `sheet` null).
    ClearPageSheet(PageId),
    /// **Assign in the drawing…** (the slash tool with the cable picked)
    /// or **Remove** (`cableremove`).
    AssignCable(CableId),
    /// **Use the drawing**: set that end's plan to its drawn location (one `cableedit`),
    /// or **Go to** that end.
    UseDrawing(CableId, crate::cables::Side),
    /// **Set gland** / **Show**: focus that row of the cable's Details pane.
    ShowCableField(CableId, crate::cables::CableField),
    /// **Show in Power**: Project ▸ Power ▸ Current with the source's (or load's source's) row selected.
    ShowPower(DeviceId),
    /// **Show in Heat**: Project ▸ Power ▸ Heat with the enclosure's card selected.
    ShowHeat(ecad_model::EnclosureId),
    /// **Choose heat transfer**: the enclosure's Conditions in Project ▸ Power ▸ Heat.
    ChooseHeatTransfer(ecad_model::EnclosureId),
    /// **Open Standards ▸ Power**: Settings ▸ Standards at the heat-transfer catalogue.
    OpenPowerStandards,
    /// **Open potentials**: Settings ▸ Pages and sheets at the Potentials table.
    OpenPotentials,
}

/// One row of the Checks list.
#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    pub kind: Kind,
    pub page: Option<PageId>,
    pub at: Option<Pt>,
    pub object: Object,
    /// What the row says of its own, or only which net, wire or point it names (`24V-01`, `-W01 3`, `-M01:PE`):
    /// English with its values, shown in the language chosen ([`Sentence`]).
    pub said: Sentence,
    pub fix: Option<Fix>,
}

impl Check {
    pub fn severity(&self) -> Severity {
        self.kind.severity()
    }

    /// The severity in the release check: a cable not drawn yet and devices not in their panel yet
    /// are Warnings there, Info elsewhere.
    pub fn release_severity(&self) -> Severity {
        match self.kind {
            Kind::CableNotDrawn | Kind::NotInPanel => Severity::Warning,
            _ => self.severity(),
        }
    }

    /// What the row says or names, in English (CSV, the agent, refusals).
    pub fn which(&self) -> String {
        self.said.english()
    }

    /// The row's text: its own sentence, or its kind's words.
    pub fn what(&self) -> String {
        self.own_sentence().map_or_else(|| self.kind.words().to_string(), Sentence::english)
    }

    /// The row's own sentence (`which`), for a kind whose row says one: a connector row names its connector
    /// (`-X10's halves differ: …`), a rating row says its values. `None` for a row whose text is its kind's words.
    pub fn own_sentence(&self) -> Option<&Sentence> {
        match self.kind {
            // Joined on a terminal strip: where, and what is joined.
            Kind::JoinsPotentials | Kind::PotentialsToCheck if !self.said.is_subject() => Some(&self.said),
            Kind::ConnectorPinTwice
            | Kind::ConnectorFamily
            | Kind::ConnectorSize
            | Kind::ConnectorLonePin
            | Kind::ConnectorOver
            | Kind::StyleUnknown
            | Kind::StyleLimits
            | Kind::CategoryPotentialTwice
            | Kind::WireAllowance
            | Kind::PageTypeUnknown
            | Kind::FolderStartUnknown
            | Kind::FolderRunsOverlap
            | Kind::CoverLegendCut
            | Kind::TitleValueCut
            | Kind::TitleBindingUnknown
            | Kind::FrameSheetDiffers
            | Kind::CableEndOffPlan
            | Kind::CableEndPlaces
            | Kind::NoGland
            | Kind::CableBadValue
            | Kind::CableDrainUnshielded
            | Kind::StripOnePosition
            | Kind::DefaultsDamaged
            | Kind::RailFull
            | Kind::RailOverlap
            | Kind::TrunkingFill
            | Kind::TrunkingFillNoData
            | Kind::OffFace
            | Kind::FootprintOverlap
            | Kind::FootprintLocation
            | Kind::NoSize
            | Kind::NotInPanel
            | Kind::PanelTooBig
            | Kind::PlateTooBig
            | Kind::DimensionOrphan
            | Kind::BusbarOffRail
            | Kind::PanelNoteNotShown
            | Kind::LooseAndDrawn
            | Kind::PowerOver
            | Kind::PowerAboveWarn
            | Kind::PowerPeakOver
            | Kind::PowerLoadMissing
            | Kind::PowerTwoSources
            | Kind::PowerNoCapacity
            | Kind::PowerNoLoadData
            | Kind::PowerMotorNoCurrent
            | Kind::PowerNoSupply
            | Kind::PowerPotentialUnfed
            | Kind::PowerTraceBounded
            | Kind::PowerLoop
            | Kind::PowerValueIgnored
            | Kind::PowerNoSupplySide
            | Kind::PowerFedByMissing
            | Kind::HeatOver
            | Kind::HeatAboveWarn
            | Kind::HeatLoadMissing
            | Kind::HeatHeaterShort
            | Kind::HeatLimitBelowAmbient
            | Kind::HeatNoTransfer
            | Kind::HeatNoLoss
            | Kind::UnderlayOutOfDate
            | Kind::LoadShorted
            | Kind::SupplyDeadEnd
            | Kind::SupplyShorted
            | Kind::StripNotLinked
            | Kind::ContactBypassed
            | Kind::UnderlayUnknownDevice
                if !self.said.is_empty() =>
            {
                Some(&self.said)
            }
            // Every rating row says its own sentence.
            k if crate::circuits::rows::is_rating_kind(k) && !self.said.is_empty() => Some(&self.said),
            _ => None,
        }
    }

    /// Where the row is, as references name a place (`3-D-5`, or `/3.D` in that style); the page
    /// number alone when it has no point; empty when it has no page.
    pub fn locator(&self, doc: &Document) -> String {
        let Some(page) = self.page else { return String::new() };
        match self.at.and_then(|a| ecad_model::connectivity::wiring::place(doc, page, a)) {
            Some(p) => p.text(doc.settings().reference_style()),
            None => ecad_model::document::book::page_number(doc, page),
        }
    }

    /// Book order: severity, then page, then position (top to bottom, left to right).
    pub fn order_key(&self, order: &HashMap<PageId, usize>) -> (Severity, usize, i64, i64, Kind, Object) {
        let page = self.page.and_then(|p| order.get(&p).copied()).unwrap_or(usize::MAX);
        let (y, x) = self.at.map_or((0, 0), |a| ((-a.y * 1000.0) as i64, (a.x * 1000.0) as i64));
        (self.severity(), page, y, x, self.kind, self.object)
    }

    /// The row as `checks` answers it.
    pub fn row(&self, doc: &Document) -> CheckRow {
        let object = match self.object {
            Object::Wire(c) => Some(RowObject::Wire(c)),
            Object::Route(r) => Some(RowObject::Route(r)),
            Object::ConnectionPoint(t) => Some(RowObject::ConnectionPoint(t)),
            Object::Device(c) => Some(RowObject::Device(c)),
            Object::Aid(a) => Some(RowObject::Aid(a)),
            Object::Reference(r) => Some(RowObject::Reference(r)),
            Object::Cable(k) => Some(RowObject::Cable(k)),
            Object::Enclosure(e) => Some(RowObject::Enclosure(e)),
            Object::PanelItem(i) => Some(RowObject::PanelItem(i)),
            Object::None => None,
        };
        let place = self.page.zip(self.at).and_then(|(p, a)| ecad_model::connectivity::wiring::place(doc, p, a));
        CheckRow {
            kind: self.kind.name().to_string(),
            severity: self.severity().name().to_string(),
            page: self.page.map(|p| ecad_model::document::book::page_number(doc, p)),
            column: place.as_ref().map(|p| p.column_label.clone()),
            row: place.as_ref().map(|p| p.row_label.clone()),
            at: self.at.map(Point),
            object,
            text: self.what(),
            which: self.which(),
            place: self.locator(doc),
            fix: match self.fix {
                Some(Fix::Page(f)) => {
                    let (command, params) = f.command();
                    Some(RowFix { label: f.label().to_string(), command: command.to_string(), params })
                }
                _ => None,
            },
        }
    }

    /// [`Check::row`] as JSON, for the release check's report.
    pub fn to_json(&self, doc: &Document) -> Value {
        serde_json::to_value(self.row(doc)).unwrap_or(Value::Null)
    }
}

/// A Checks row as `checks` answers it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct CheckRow {
    /// The kind of check.
    pub kind: String,
    /// Error, Warning or Info.
    pub severity: String,
    /// The page number as shown.
    pub page: Option<String>,
    /// The column there.
    pub column: Option<String>,
    /// The row there.
    pub row: Option<String>,
    /// Where on the page.
    pub at: Option<Point>,
    /// What the row points at.
    pub object: Option<RowObject>,
    /// What is wrong, in words.
    pub text: String,
    /// Which net, wire or point, in words (`24V-01`, `-W01 3`, `-M01:PE`).
    pub which: String,
    /// Where the row is, as references name a place (`3-D-5`).
    #[serde(rename = "where")]
    pub place: String,
    /// The command a page type or folder start fix runs.
    pub fix: Option<RowFix>,
}

/// What a Checks row points at.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RowObject {
    /// A wire.
    Wire(WireId),
    /// A drawn route.
    Route(RouteId),
    /// A connection point.
    ConnectionPoint(ConnectionPointId),
    /// A device.
    Device(DeviceId),
    /// A drawing aid.
    Aid(ecad_model::AidId),
    /// A cable reference end.
    Reference(ecad_model::RepresentationId),
    /// A cable.
    Cable(CableId),
    /// An enclosure.
    Enclosure(ecad_model::EnclosureId),
    /// A rail, trunking run, cut-out or dimension.
    PanelItem(ecad_model::PanelItemId),
}

/// The fix a page type or folder start row offers: a command and its parameters.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct RowFix {
    /// The button's label.
    pub label: String,
    /// The command it runs.
    pub command: String,
    /// That command's parameters.
    pub params: Value,
}

/// What a check belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Key {
    Net(NetKey),
    Wire(WireId),
    /// A drawn route's rows (open end, loose, looks connected, drawn away).
    Route(RouteId),
    ConnectionPoint(ConnectionPointId),
    Device(DeviceId),
    /// A device's wiring rows: a load shorted, a contact bypassed, a supply's outputs joined ([`miswired`]).
    Miswired(DeviceId),
    /// A device's poles where a supply goes nowhere ([`miswired`]).
    DeadEnd(DeviceId),
    /// A strip's terminals of one potential that are not linked ([`miswired`]).
    StripLinks(DeviceId),
    /// A continuation's rows (no partner).
    Aid(ecad_model::AidId),
    /// The reference ends of a cable (orphans).
    CableReferences(CableId),
    Cable(ecad_model::CableId),
    Project,
    /// A page's dash budget.
    Page(PageId),
    /// The style rows (unknown styles, old settings, limits).
    Styles,
    /// The cover's rows (legend cut, notes cut), refreshed when the cover changes.
    Cover,
    /// A rated subject's own rows.
    Rating(crate::circuits::RatedSubject),
    /// The count rows, unread devices and the rating table's own rows.
    RatingSummary,
    /// The project's list of functions and locations (duplicate codes).
    Designations,
    /// The title block rows (cut values, unknown fields, sheets that differ).
    TitleBlocks,
    /// The panel layout rows (rails, trunking fill, footprints, devices still to place).
    Panel,
    /// The Power and Heat rows (supplies, potentials, enclosures' heat), from the kept load tree.
    Power,
    /// The drawings from 3D's rows (out of date, unknown devices).
    Underlays,
}

/// An area that keeps whole-project rows under one [`Key`]: it emits them from its
/// own module, and `Checks` asks it on open and whenever a commit's [`Scope`] reaches it, so a new
/// area of this kind is one implementation plus a line in [`PROJECT_SOURCES`].
pub trait CheckSource: Sync {
    /// The key its rows are kept under.
    fn key(&self) -> Key;
    /// Whether a commit with `scope` may change its rows (its update map).
    fn touched(&self, scope: &Scope) -> bool;
    /// Whether its rows stay on pages whose type has checks and references off
    /// Rows about the project's own records rather than the drawing.
    fn kept_on_pages_off(&self) -> bool {
        false
    }
    /// Its rows, from scratch.
    fn checks(&self, doc: &Document, registry: &ecad_model::registry::data::Registry, look: &dyn Look) -> Vec<Check>;
}

/// The whole-project sources, in the order `Checks::build` asks them.
pub const PROJECT_SOURCES: [&dyn CheckSource; 6] = [
    &crate::styles::checks::StyleRows,
    &crate::pages::front::CoverRows,
    &devices::DesignationRows,
    &crate::title_blocks::checks::TitleBlockRows,
    &crate::panel::checks::PanelRows,
    &crate::panel::checks::UnderlayRows,
];

/// The subjects a transaction could change (see the module's update map).
#[derive(Debug, Clone, Default)]
pub struct Scope {
    all: bool,
    /// Only where rows are (page numbers, folders) changed: the revision moves, so copies of the
    /// rows are taken again.
    relocate: bool,
    nodes: BTreeSet<ecad_model::Node>,
    old_nets: BTreeSet<NetKey>,
    numbers: BTreeSet<String>,
    wires: BTreeSet<WireId>,
    routes: BTreeSet<RouteId>,
    connection_points: BTreeSet<ConnectionPointId>,
    devices: BTreeSet<DeviceId>,
    /// Aids to re-check: continuations made, removed or renamed, and their
    /// partners by name; boxes made, removed or changed.
    aids: BTreeSet<ecad_model::AidId>,
    /// Cables whose reference ends to re-check (orphans).
    cable_references: BTreeSet<CableId>,
    /// Cables to re-check (provisional and shared tags).
    cables: BTreeSet<ecad_model::CableId>,
    /// The style rows (`crate::styles::checks::touches`).
    pub(crate) styles: bool,
    /// The list's rows (an entry's code changed, added or removed).
    pub(crate) designations: bool,
    /// The title block rows (`crate::title_blocks::checks::touches`).
    pub(crate) title_blocks: bool,
    /// The panel layout rows (`crate::panel::checks::touches`).
    pub(crate) panel: bool,
    /// The Power and Heat rows (`crate::circuits::power_checks::touches`).
    pub(crate) power: bool,
}

impl Scope {
    /// Whether the whole list is built again: a numbering or potentials setting, or the pages with
    /// checks off, changed.
    pub fn is_all(&self) -> bool {
        self.all
    }

    /// Add what one effect names, looked up in `doc` (call once on the state before, once after).
    pub fn note(&mut self, doc: &Document, effect: &Effect<'_>) {
        use ecad_model::Node;
        let conn = doc.connectivity();
        let node = |s: &mut Scope, n: Node| {
            if let Some(id) = conn.net_of(&n) {
                s.old_nets.insert(id);
                if let Some(net) = conn.net(id) {
                    s.numbers.extend(net.numbers.keys().cloned());
                }
            }
            s.nodes.insert(n);
        };
        self.styles |= crate::styles::checks::touches(effect);
        self.title_blocks |= crate::title_blocks::checks::touches(effect);
        self.panel |= crate::panel::checks::touches(doc, effect);
        self.power |= crate::circuits::power_checks::touches(doc, effect);
        // The set of pages with checks off may change (then everything is checked
        // again).
        self.all |= crate::pages::page_types::checks_changed(doc, effect);
        match effect {
            Effect::Wire { id, before: Some(before), after: Some(after) } => {
                node(self, Node::Wire(*id));
                self.wires.insert(*id);
                // A busbar's "not drawn" row follows its runs.
                self.devices.extend([before.busbar, after.busbar].into_iter().flatten());
                self.numbers.extend([before, after].into_iter().filter_map(|w| w.number_text().map(str::to_string)));
            }
            // Made or deleted.
            Effect::Wire { id, before, after } => {
                self.devices.extend(before.iter().chain(after.iter()).filter_map(|w| w.busbar));
                // A member's ends decide its cable's open cores.
                self.cables.extend(doc.cables_of(*id));
                self.wires.insert(*id);
                node(self, Node::Wire(*id));
                for t in before.iter().chain(after.iter()).flat_map(|w| w.ends.iter()) {
                    self.connection_points.insert(*t);
                    node(self, Node::ConnectionPoint(*t));
                    self.component_of(doc, *t);
                }
            }
            // Added, removed, or both (a relabel).
            Effect::ConnectionPoint { id, before, after } => {
                self.connection_points.insert(*id);
                self.devices.extend(before.iter().chain(after.iter()).filter_map(|t| t.device()));
                node(self, Node::ConnectionPoint(*id));
            }
            // Another definition may bridge other points.
            Effect::DeviceDefinition { id, .. } => {
                self.devices.insert(*id);
                for (t, _) in doc.connection_points_of(*id) {
                    node(self, Node::ConnectionPoint(t));
                }
            }
            Effect::Device { id, before, after } => {
                for device in before.iter().chain(after.iter()) {
                    self.tag_holders(doc, device.tag_key());
                }
                // A sub-part's rows read its device and its siblings' names; a device gone or made a
                // sub-part, its own sub-parts' rows.
                for p in before.iter().chain(after.iter()).filter_map(|d| d.part_of.as_ref()) {
                    self.devices.insert(p.device);
                    self.devices.extend(doc.sub_parts_of(p.device));
                }
                // A device moved: its sub-parts with no location of their own move with it.
                if after.is_none()
                    || before.map(|b| &b.part_of) != after.map(|a| &a.part_of)
                    || before.map(|b| b.location) != after.map(|a| a.location)
                {
                    self.devices.extend(doc.sub_parts_of(*id));
                }
                self.component(doc, *id);
                for (t, _) in doc.connection_points_of(*id) {
                    node(self, Node::ConnectionPoint(t));
                }
                // A device's location and function are fields, where the cables
                // at its points are drawn (as the property arm below).
                if let (Some(before), Some(after)) = (before, after)
                    && (before.location != after.location || before.function != after.function)
                {
                    for (t, _) in doc.connection_points_of(*id) {
                        for (w, _) in doc.ends_at(t) {
                            self.cables.extend(doc.cables_of(w));
                        }
                    }
                }
            }
            Effect::Prop { object: ObjectRef::Device(c), key, before, after } => {
                let key = key.raw;
                if key == ecad_model::naming::tag::TAG_KEY {
                    // The op names the text only: the holders of it in either state.
                    use ecad_model::naming::tag::{Key, TagState};
                    let keys = [before, after].into_iter().flatten().flat_map(|t| [Key::of(t, TagState::Fixed), Key::of(t, TagState::Provisional)]);
                    self.tag_holders(doc, keys);
                }
                // A device's location or function is where the
                // cables at its points are drawn (`cable-end-off-plan`).
                if crate::locations::designations::Aspect::of_property(key).is_some() {
                    for (t, _) in doc.connection_points_of(*c) {
                        for (w, _) in doc.ends_at(t) {
                            self.cables.extend(doc.cables_of(w));
                        }
                    }
                }
                self.component(doc, *c);
                for (t, _) in doc.connection_points_of(*c) {
                    node(self, Node::ConnectionPoint(t));
                }
            }
            // A cable is written whole (`ModifyCable`); a property on one is refused.
            Effect::Prop { object: ObjectRef::Cable(_), .. } => {}
            Effect::Prop { object: ObjectRef::Wire(c), .. } => {
                node(self, Node::Wire(*c));
                self.wires.insert(*c);
            }
            Effect::Cable { id: k, before, after } => {
                // A new or deleted cable, or its tag (the orphan row's words).
                self.cable_references.insert(*k);
                // The cable's own rows, and every holder of the tags it had or has.
                self.cables.insert(*k);
                self.tag_holders(doc, before.iter().chain(after.iter()).filter_map(|c| c.tag_key()));
                // A cable's tag and cores are part of its members' words.
                if let Some(cable) = doc.cables().get(k) {
                    self.wires.extend(cable.cores.iter().filter_map(|m| m.wire()));
                }
                self.wires.extend(before.iter().chain(after.iter()).flat_map(|c| c.cores.iter()).filter_map(|m| m.wire()));
            }
            Effect::Item { id, .. } => self.item(doc, *id),
            Effect::Rep { before, after, .. } => {
                for r in before.iter().chain(after.iter()) {
                    self.rep(doc, r);
                }
            }
            // The route's own rows, and the points it lands on (connected or
            // not).
            // The commit's rewrite pass makes and removes wires at those points (and at the
            // points of a route it lands on), which the ops given to `scope` do not hold yet:
            // their nets as they were lose their rows.
            Effect::Route { id, before, after } => {
                self.routes.insert(*id);
                // The cables with a core on it: their core rows.
                self.cables.extend(doc.cables_on_route(*id));
                for t in before.iter().chain(after.iter()).flat_map(|r| cables::route_points(doc, r)) {
                    self.connection_points.insert(t);
                    node(self, Node::ConnectionPoint(t));
                }
            }
            Effect::Definition { id, .. } => {
                for c in doc.components_using(*id) {
                    self.devices.insert(c);
                    for (t, _) in doc.connection_points_of(c) {
                        self.connection_points.insert(t);
                        node(self, Node::ConnectionPoint(t));
                    }
                }
            }
            // Only the numbering and potential settings change what checks find; sheet, page
            // numbering and reference style change where rows say they are; label looks
            // (colour style, height), tag settings and units change nothing here.
            Effect::Settings { before, after } => {
                // A table the user placed may enter or leave the
                // title block when the project's sheet changes.
                if before.sheet != after.sheet {
                    self.devices.extend(crate::references::devices::read::placed_tables(doc));
                }
                let (b, a) = (&before.wiring, &after.wiring);
                if b.scheme != a.scheme || b.digits != a.digits || b.unclassified_prefix != a.unclassified_prefix || b.potentials != a.potentials {
                    self.all = true;
                } else if before.sheet != after.sheet
                    || before.page_number_step != after.page_number_step
                    || before.reference_style != after.reference_style
                {
                    self.relocate = true;
                }
            }
            // A page's sheet moves its frame, so the devices on it
            // are checked again for a table over the title block.
            // A page changed in place; its sheet moves its frame (as below), its
            // function or location is a context for the devices on it.
            Effect::Page { id: p, before: Some(before), after: Some(after), index_before: None, index_after: None } => {
                let ch = before.change(after);
                self.relocate = true;
                if ch.sheet {
                    for (_, r) in doc.representations_on(*p) {
                        if let Subject::Device(c) = r.subject {
                            self.devices.insert(c);
                        }
                    }
                }
                if ch.location || ch.function {
                    self.devices_on(doc, *p);
                }
            }
            // A removed page's reference ends go with it (a page moved too: it is
            // removed and added).
            Effect::Page { id, before: Some(_), .. } => {
                self.relocate = true;
                for (_, r) in doc.representations_on(*id) {
                    if let Subject::Cable(k) = r.subject {
                        self.cable_references.insert(k);
                    }
                }
            }
            // The motor voltage tolerance: every motor is checked again.
            Effect::Prop { object: ObjectRef::Project | ObjectRef::Standard, key, .. }
                if key.raw == crate::defaults::rating::SUPPLY_TOLERANCE.key =>
            {
                self.relocate = true;
                self.devices.extend(doc.devices().iter().filter(|(_, d)| matches!(d.device_type, ecad_model::DeviceType::Motor(_))).map(|(c, _)| *c));
            }
            // The project's glands: every cable's chosen gland.
            Effect::Prop { object: ObjectRef::Project | ObjectRef::Standard, key, .. } if key.raw == crate::defaults::wires::CABLE_GLANDS.key => {
                self.relocate = true;
                self.cables.extend(doc.cables().keys().copied());
            }
            // Page numbers, folders and the page order change where rows say they are,
            // not what they find: the rows are copied again.
            Effect::Page { before: None, .. }
            | Effect::Folder { .. }
            | Effect::Prop { object: ObjectRef::Page(_) | ObjectRef::Project | ObjectRef::Standard, .. } => self.relocate = true,
            // No check or report reads a device link yet.
            Effect::DeviceLink { .. } => {}
            // A box's values are a context for the devices on its pages; a
            // continuation's names join nets.
            Effect::Aid { id, before, after } => {
                self.aid(doc, *id, before.iter().chain(after.iter()).copied());
                for n in before.iter().chain(after.iter()).filter_map(|a| a.continuation_name()) {
                    node(self, Node::Name(name_key(n.as_str())));
                }
                // Made or deleted: its points.
                if before.is_none() || after.is_none() {
                    for (t, _) in doc.connection_points_of(*id) {
                        self.connection_points.insert(t);
                        node(self, Node::ConnectionPoint(t));
                    }
                }
            }
            // A loose part's checks (an item with no part number) are the BOM's,
            // kept by the report models (`ReportModels::bom_checks`); no drawing check reads one.
            Effect::LoosePart { .. } => {}
            // The panel rows are their own source (`panel` above).
            Effect::Enclosure { .. } | Effect::PanelItem { .. } | Effect::Underlay { .. } => {}
            // The project's default context for every device (rare);
            // the list's codes for the objects storing that entry, and the duplicate rows.
            Effect::Project { before, after } => {
                use crate::locations::designations::{Aspect, changed_codes, default_key};
                for a in Aspect::ALL {
                    if default_key(before, a) != default_key(after, a) {
                        self.relocate = true;
                        self.devices.extend(doc.devices().keys().copied());
                    }
                    let changed = changed_codes(before, after, a);
                    if !changed.is_empty() {
                        self.relocate = true;
                        self.designations = true;
                    }
                    for entry in &changed {
                        // The cables planning an end there (their rows name its code).
                        self.cables.extend(crate::cables::planning(doc, entry));
                        for (c, x) in doc.devices() {
                            if crate::locations::designations::device_keys(x).iter().any(|(_, v)| v == entry) {
                                self.devices.insert(*c);
                            }
                        }
                        for (b, x) in doc.aids() {
                            if x.as_box().is_some_and(|x| crate::locations::designations::box_key(x, a).as_deref() == Some(entry.as_str())) {
                                self.aids.insert(*b);
                            }
                        }
                    }
                }
            }
            Effect::Layer { .. } | Effect::Version { .. } => {}
            // A cable type's cores and gland reach its users' rows.
            Effect::Style { catalogue: ecad_model::StyleCatalogue::Cable, id, .. } => {
                self.cables.extend(crate::styles::cable::users(doc, id));
            }
            // Style records and the standard reach only the style rows (above).
            Effect::Style { .. } | Effect::Standard { .. } | Effect::FieldRule { .. } => {}
        }
    }

    /// A drawing aid made, removed or changed: a box's pages' devices (their contexts); a
    /// continuation and its partners by its names.
    fn aid<'a>(&mut self, doc: &Document, id: ecad_model::AidId, aids: impl IntoIterator<Item = &'a ecad_model::Aid>) {
        self.aids.insert(id);
        let aids: Vec<&ecad_model::Aid> = aids.into_iter().collect();
        for k in aids.iter().filter_map(|a| ecad_model::connectivity::continuation_key(a)) {
            self.aids.extend(doc.continuations_named(&k));
        }
        if aids.iter().any(|a| a.as_box().is_some()) {
            for p in doc.representations_of(Subject::Aid(id)).map(|(_, r)| r.page).collect::<Vec<_>>() {
                self.devices_on(doc, p);
            }
        }
    }

    /// Every device with a symbol on `page` (their contexts may have changed).
    fn devices_on(&mut self, doc: &Document, page: PageId) {
        for (_, r) in doc.representations_on(page) {
            if let Subject::Device(c) = r.subject
                && crate::locations::is_device(doc, c)
            {
                self.devices.insert(c);
            }
        }
    }

    /// Every device and cable holding one of `tags` (a shared tag's rows on both sides).
    fn tag_holders(&mut self, doc: &Document, tags: impl IntoIterator<Item = ecad_model::naming::tag::Key>) {
        for k in tags {
            self.devices.extend(doc.components_with(&k));
            self.cables.extend(doc.cables_with(&k));
        }
    }

    fn component_of(&mut self, doc: &Document, t: ConnectionPointId) {
        if let Some(c) = doc.connection_points().get(&t).and_then(|x| x.device()) {
            self.devices.insert(c);
        }
    }

    /// A component and its points.
    fn component(&mut self, doc: &Document, c: DeviceId) {
        self.devices.insert(c);
        for (t, _) in doc.connection_points_of(c) {
            self.connection_points.insert(t);
        }
    }

    /// An item's representation (a new item's representation op names it instead).
    fn item(&mut self, doc: &Document, id: ecad_model::ItemId) {
        if let Some((_, r)) = doc.representation_of_item(id) {
            let r = r.clone();
            self.rep(doc, &r);
        }
    }

    fn rep(&mut self, doc: &Document, r: &ecad_model::Representation) {
        match r.subject {
            Subject::Wire(c) => {
                self.wires.insert(c);
            }
            Subject::Route(x) => {
                self.routes.insert(x);
            }
            // A box drawn, moved or erased changes the contexts on its page.
            // A continuation's place moves its own and its partners' rows.
            Subject::Aid(a) => {
                if let Some(x) = doc.aids().get(&a) {
                    self.aid(doc, a, [x]);
                }
            }
            Subject::Device(c) => {
                // Its points moved: the routes landing on them may now be drawn away.
                self.component(doc, c);
                for (t, _) in doc.connection_points_of(c) {
                    self.routes.extend(doc.routes_at(t));
                }
            }
            // A cable's drawing moves its rows; a reference end linked, changed or
            // unlinked (its point an item op) re-derives its orphans.
            Subject::Cable(k) => {
                self.cables.insert(k);
                self.cable_references.insert(k);
            }
        }
    }
}

/// `rows` in book order.
pub fn sort(doc: &Document, mut rows: Vec<Check>) -> Vec<Check> {
    let order: HashMap<PageId, usize> = doc.page_order().iter().enumerate().map(|(i, p)| (*p, i)).collect();
    rows.sort_by_key(|c| c.order_key(&order));
    rows
}

/// Every check of the project with the report models already kept, measuring text with `m`
/// (ecad-engine's `crate::checks::all` and `crate::checks::all_with` pass CADCraft's fonts).
pub fn all_measured(
    doc: &Document, tol: f64, reports: &crate::reports::kept::ReportModels, m: &dyn Look, registry: &ecad_model::registry::data::Registry,
) -> Vec<Check> {
    let rating = crate::circuits::kept::Kept::build(doc);
    let tree = crate::circuits::load_tree::tree(doc);
    let mut rows: Vec<Check> = kept::Checks::build_with(doc, tol, m, registry, &rating, &tree).rows().cloned().collect();
    rows.extend(reports.checks());
    sort(doc, rows)
}
