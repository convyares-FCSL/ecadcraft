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
//! | any op that changes a net | the open lines and the wires with a row on it, named by it; its connection points with a row, or with nothing on them when it has no wire |
//! | the same | the wiring rows ([`miswired`]) of the devices with two points on it, and of those that had such a row |
//! | the same | the supplies that go nowhere: at the devices touched, and at those whose last trace visited a net it changed (the nets are kept) |
//! | the same | the signals between two supplies ([`signals`]): at the slots touched, and at those whose last trace visited a net it changed; their rows when those signals changed, or a net of the returns they run between |
//! | the same | the test pulses ([`pulses`]): of the devices touched that give or expect one, and of those whose last trace visited a net it changed or one at a PLC slot touched |
//! | the same | the potentials joined on a strip: at that net, and at those whose last trace visited it |
//! | the same | the terminals not linked: at the strips on the changed nets, and at those whose last trace visited one |
//! | the same | the devices whose rated voltage is held against their supply: at the devices touched, and at those whose last trace visited a net it changed |
//! | the same | the device connected the wrong way round: at the devices touched, and at those whose last trace visited a net it changed |
//! | `AddRoute` / `RemoveRoute` / `ModifyRoute` | that route (open end, loose route, looks connected, drawn away); free route ends near its old and new path; the connection points it lands on before and after |
//! | `AddConnectionPoint` / `RemoveConnectionPoint` / `ModifyConnectionPoint` (its role and polarity) | that point, its device and its net |
//! | `CreateDevice` / `DeleteDevice` / `SetProperty` component | that component (its contact count against its part's `contacts`); its points' nets; continuations with its name (partners) |
//! | a cable's cores or tag | the nets of its cores, whose rows name each core with no line in the wire list ([`cable_lines`]) |
//! | `SetProperty` conductor | that conductor's net, and the nets sharing its old and new number |
//! | `AddItem` / `ModifyItem` / `RemoveItem` / representation ops of a route | that route |
//! | the same of a component symbol | the nets of the points it shows and of those with their label (it may join them inside the device); routes landing on its points ("drawn away"); continuations with its name |
//! | `EmbedDefinition` / `RemoveDefinition` | components using it and their points |
//! | a device link made or removed; a symbol of a device | also the devices linked to it and its sub-parts, whose contacts its coil may work |
//! | `SetProjectSettings` changing the numbering or potentials (`wiring` scheme, digits, prefix, table) | every net (rare and explicit) |
//! | `SetProjectSettings` marking the neutral and earth bond, or that point made or deleted | the nets with neutral on earth, and those of the marked points |
//! | `SetProjectSettings` changing anything else (label looks, tags, sheet, reference style) | nothing (sheet and reference style: rows are copied again) |
//! | representation ops of a cable (reference ends), `CreateCable` / `DeleteCable` / cable ops | that cable's reference ends (orphan) |
//! | `RemovePage` | the cables with a reference end on it (orphan) |
//! | `CreateImage` / `ModifyImage` / `DeleteImage` and the ops of a placed image | the rows of lost pictures |
//! | any op on an object holding stored values, or on what they are read against | its stored values ([`stored`]) |
//! | a device's location, an enclosure, the tree of locations | the wires at the devices that are in another enclosure for it ([`between_enclosures`]) |
//! | the parts of a strip's terminals, or the project's for every strip | the wires on that strip, or on every strip ([`wire_fits`]) |
//! | the wire label settings, a text style, a wire type | every page's own rows |
//! | a device's symbol or a line on a page | that page's wires that pass a connection point ([`passes_point`]) |
//! | a wire's number | the pages its net is on |
//! | what is drawn on a page, or a value a text on it shows | that page's texts that print over something ([`text_over`]); every page for a style, a setting or a project default |
//! | pages, layers, versions | nothing else (page texts are worked out when shown) |
//!
//! This module reads the document; it changes nothing.

use ecad_model::naming::numbering::Places;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use ecad_model::connectivity::name_key;
use ecad_model::connectivity::wiring;
use ecad_model::document::effect::Effect;
use ecad_model::document::project::ChecksLeftOut;
use ecad_model::{CableId, ConnectionPointId, DeviceId, Document, End, NetData, NetKey, ObjectRef, PageId, Pt, RouteEnd, RouteId, Subject, WireId};
use serde_json::Value;

use crate::commands::input::Point;

use crate::wires::{self, ON_WIRE};
use ecad_model::look::Look;

mod between_enclosures;
pub(crate) mod bought;
mod cable_lines;
pub mod cables;
pub mod choice;
pub mod coils;
pub mod counted;
pub(crate) mod devices;
mod grid;
pub mod images;
mod joined;
pub mod kept;
pub mod marks;
pub(crate) mod miswired;
pub mod nets;
pub mod open_ends;
mod passes_point;
mod reversed;
pub use reversed::is_swapped;
mod sentence;
pub mod shown;
mod signals;
pub(crate) use sentence::KNOWN_LOADS_ONLY;
pub use sentence::{English, Fill, Sentence, Tongue, placeholders};
pub mod commands;
pub(crate) mod places;
mod pulses;
pub mod stored;
mod text_over;
pub(crate) mod view;
mod wire_fits;
pub mod words_check;

/// The grid cell size of the geometric checks, in millimetres.
pub const GRID_MM: f64 = 10.0;
/// Most rows `checks` returns per call by default, and at most.
pub const DEFAULT_LIMIT: usize = 200;
pub const MAX_LIMIT: usize = 2000;

pub use ecad_model::objects::checks::{About, CheckGroup, CheckKind as Kind, Finding, Severity};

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

impl Object {
    /// The object by its id; `None` for a row that points at nothing.
    pub fn about(self) -> Option<About> {
        match self {
            Object::Wire(x) => Some(About::Wire(x)),
            Object::Route(x) => Some(About::Route(x)),
            Object::ConnectionPoint(x) => Some(About::ConnectionPoint(x)),
            Object::Device(x) => Some(About::Device(x)),
            Object::Aid(x) => Some(About::Aid(x)),
            Object::Reference(x) => Some(About::Symbol(x)),
            Object::Cable(x) => Some(About::Cable(x)),
            Object::Enclosure(x) => Some(About::Enclosure(x)),
            Object::PanelItem(x) => Some(About::PanelItem(x)),
            Object::None => None,
        }
    }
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
    /// **Show in Settings**: Settings ▸ Project info: the project's details, its functions and locations.
    ShowDesignations,
    /// Open Reports on the BOM tab with Only ? on.
    ShowReports,
    /// **Update from library**: `starterupdate`, every out-of-date built-in symbol.
    UpdateStarters,
    /// The poles the row names, or the same ones the other way round (`poles`).
    MarkPoles(DeviceId),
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
    /// Jumper bar `n` crossing the partition after position index `at`: **Split jumper bar at**
    /// (`jumperbar split_at`) or **Remove partition** (`accessory remove [partition]`).
    JumperBarAcrossPartition(DeviceId, u16, u16),
    /// Place what the strip's rule asks for (`placebyrule`).
    PlaceByRule(DeviceId),
    /// Jumper bar `n` names missing positions: **Drop missing positions** or **Delete jumper bar**.
    JumperBarOrphan(DeviceId, u16),
    /// **Move table…** starts `mirrormove` for the device.
    MoveTable(DeviceId),
    /// **Make main symbol**: `mainsymbol` on this additional main symbol.
    MainSymbol(ecad_model::RepresentationId),
    /// **This is the bond**: mark this connection point as the project's neutral and earth bond (`wiresettings
    /// neutral_earth_bond`).
    MarkBond(ConnectionPointId),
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
    /// **Use A-0110 for all**: the most common supplier part number of the part of line
    /// `n` of the device, or of the item (`partfield`).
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
    UseSize(WireId, ecad_model::objects::wire::WireSize),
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
    /// **Show in Heat**: Project ▸ Power ▸ Heat with the enclosure's slot selected.
    ShowHeat(ecad_model::EnclosureId),
    /// **Choose heat transfer**: the enclosure's Conditions in Project ▸ Power ▸ Heat.
    ChooseHeatTransfer(ecad_model::EnclosureId),
    /// **Update from 3D**: take the drawing 3D last sent of the enclosure, or answer its questions.
    UpdateFrom3d(ecad_model::EnclosureId),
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
    /// are Warnings there, Note elsewhere.
    pub fn release_severity(&self) -> Severity {
        match self.kind {
            Kind::CableNotDrawn | Kind::NotInPanel => Severity::Warning,
            _ => self.severity(),
        }
    }

    /// What makes it the same row after an edit: its check, the objects it is about by their ids, and the facts it
    /// reports (`docs/design/checks.md`). Names, places and page numbers are no part of it.
    pub fn finding(&self) -> Finding {
        let (mut about, mut facts) = (Vec::new(), Vec::new());
        about.extend(self.object.about());
        self.said.state(&mut about, &mut facts);
        // A row about a page and nothing on it.
        if about.is_empty() {
            about.extend(self.page.map(About::Page));
        }
        // Nothing to know it by but its words.
        if about.is_empty() && facts.is_empty() {
            facts.push(self.which());
        }
        Finding::new(self.kind, about, facts)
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
            | Kind::NothingWorksIt
            | Kind::SecondCoil
            | Kind::CoilOpen
            | Kind::SignalNoReturn
            | Kind::PulsesJoined
            | Kind::PulseUnexpected
            | Kind::PulseMissing
            | Kind::PulseAtStandardInput
            | Kind::NeutralEarth
            | Kind::ConnectorPinTwoWires
            | Kind::ConnectorFamily
            | Kind::ConnectorSize
            | Kind::ConnectorLonePin
            | Kind::ConnectorOver
            | Kind::StyleUnknown
            | Kind::StyleLimits
            | Kind::WireUnderMinimum
            | Kind::WireSizeNotTaken
            | Kind::WireAllowance
            | Kind::PageTypeUnknown
            | Kind::FolderStartUnknown
            | Kind::FolderRunsOverlap
            | Kind::CoverLegendCut
            | Kind::TitleValueCut
            | Kind::TextOver
            | Kind::TitleBindingUnknown
            | Kind::FrameSheetDiffers
            | Kind::CableEndOffPlan
            | Kind::CableEndPlaces
            | Kind::WireListShort
            | Kind::WireBetweenEnclosures
            | Kind::PassesPoint
            | Kind::NoGland
            | Kind::GlandUnsuited
            | Kind::CableBadValue
            | Kind::CableDrainUnshielded
            | Kind::StripOnePosition
            | Kind::DefaultsDamaged
            | Kind::ValueUnread
            | Kind::RailFull
            | Kind::RailOverlap
            | Kind::OffFace
            | Kind::FaceNotShown
            | Kind::DepthClash
            | Kind::FootprintOverlap
            | Kind::FootprintLocation
            | Kind::NoSize
            | Kind::NotInPanel
            | Kind::PanelTooBig
            | Kind::PlateTooBig
            | Kind::DimensionOrphan
            | Kind::BusbarOffRail
            | Kind::BusbarTwoRails
            | Kind::PanelNoteNotShown
            | Kind::LooseAndDrawn
            | Kind::ConnectorPartTwice
            | Kind::CutTooLong
            | Kind::OrderQtyChanged
            | Kind::PowerOver
            | Kind::PowerAboveWarn
            | Kind::PowerPeakOver
            | Kind::PowerLoadMissing
            | Kind::PowerTwoSources
            | Kind::PowerLoadUnreached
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
            | Kind::LoadShorted
            | Kind::SupplyDeadEnd
            | Kind::SupplyShorted
            | Kind::Reversed
            | Kind::NoPoles
            | Kind::StripNotJoined
            | Kind::StripRuleNotFollowed
            | Kind::ContactBypassed
            | Kind::DiffersFrom3d
            | Kind::LeftOutOf3dUpdate
            | Kind::PictureOutOfDate
            | Kind::ViewLost
            | Kind::ImageLost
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
    /// `places` is shared by every row of a list, so the book is read once for them all.
    pub fn locator(&self, places: &mut Places<'_>) -> String {
        match (self.page, self.at) {
            (None, _) => String::new(),
            (Some(page), Some(at)) => places.text(page, at),
            (Some(page), None) => places.page_number(page),
        }
    }

    /// Book order: severity, then page, then position (top to bottom, left to right). The notes of one kind stand together,
    /// in book order among themselves.
    pub fn order_key(&self, order: &HashMap<PageId, usize>) -> (Severity, Option<Kind>, usize, i64, i64, Kind, Object) {
        let page = self.page.and_then(|p| order.get(&p).copied()).unwrap_or(usize::MAX);
        let (y, x) = self.at.map_or((0, 0), |a| ((-a.y * 1000.0) as i64, (a.x * 1000.0) as i64));
        let severity = self.severity();
        (severity, (severity == Severity::Note).then_some(self.kind), page, y, x, self.kind, self.object)
    }

    /// The row as `checks` answers it; `places` as for [`Check::locator`].
    pub fn row(&self, places: &mut Places<'_>) -> CheckRow {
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
        let place = self.page.zip(self.at).and_then(|(p, a)| places.place(p, a));
        CheckRow {
            kind: self.kind.name().to_string(),
            severity: self.severity().name().to_string(),
            page: self.page.map(|p| places.page_number(p)),
            column: place.as_ref().map(|p| p.column_label.clone()),
            row: place.as_ref().map(|p| p.row_label.clone()),
            at: self.at.map(Point),
            object,
            text: self.what(),
            which: self.which(),
            place: self.locator(places),
            finding: self.finding(),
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
    pub fn to_json(&self, places: &mut Places<'_>) -> Value {
        serde_json::to_value(self.row(places)).unwrap_or(Value::Null)
    }
}

/// A Checks row as `checks` answers it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub struct CheckRow {
    /// The kind of check.
    pub kind: String,
    /// Error, Warning or Note.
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
    /// What makes it the same row after an edit: what `ignorecheck` takes.
    pub finding: Finding,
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
    /// A DC device connected the wrong way round ([`reversed`]).
    Reversed(DeviceId),
    /// A protective device whose poles are not marked ([`crate::symbols::poles`]).
    Poles(DeviceId),
    /// A device whose rating does not suit its supply ([`crate::devices::supply`]).
    Supply(DeviceId),
    /// A slot's signals between two supplies ([`signals`]): no rows of its own, but the nets they were read from.
    Signals(DeviceId),
    /// The rows of the supplies such signals run between.
    SignalReturns,
    /// The test pulses a device gives and expects ([`pulses`]).
    Pulses(DeviceId),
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
    /// The texts of a page that print over something ([`text_over`]).
    Texts(PageId),
    /// The style rows (unknown styles, old settings, limits).
    Styles,
    /// The rows about the generated pages (a table grown over another page's number, a cover's cut legend, an order typed
    /// for another quantity), read with the reports.
    ReportPages,
    /// A rated subject's own rows.
    Rating(crate::circuits::RatedSubject),
    /// A load's volt drop from the supply ([`crate::circuits::load_drop`]).
    LoadDrop(DeviceId),
    /// The count rows, unread devices and the rating table's own rows.
    RatingSummary,
    /// The title block rows (cut values, unknown fields, sheets that differ).
    TitleBlocks,
    /// The panel layout rows (rails, trunking, footprints, devices still to place).
    Panel,
    /// What meets inside an enclosure with its door shut.
    InDepth(ecad_model::EnclosureId),
    /// The comb busbars laid in an enclosure that also join devices on another rail ([`crate::panel::busbar_rails`]).
    BusbarRails(ecad_model::EnclosureId),
    /// The Power rows of a device ([`crate::circuits::power_checks`]): of its data, as each source it is, and as a load.
    PowerOf(DeviceId),
    /// The Heat rows of an enclosure.
    Heat(ecad_model::EnclosureId),
    /// The Power rows that count over the project, and those of its potentials.
    Power,
    /// The images whose picture is lost ([`images`]).
    Images,
    /// The rows of panels that took a drawing from 3D, and those of their lost part views ([`crate::panel::from_3d`]).
    From3d,
    PartViews,
    /// An object's or the project's stored values the program cannot use ([`stored`]).
    Stored(stored::Holder),
    /// A device's parts ([`bought`]).
    Bought(DeviceId),
    /// A loose part's.
    Item(ecad_model::LoosePartId),
    /// An enclosure's parts, and those of the runs on it.
    Enclosure(ecad_model::EnclosureId),
    /// A cable's cores against its type, its length and its glands.
    Cores(CableId),
    /// A terminal strip's positions, offer and accessories.
    Strip(DeviceId),
    /// A page's location boxes.
    Boxes(PageId),
    /// One part number under two supplier part numbers, kept under the first that buys it.
    Article(crate::reports::Owner, u8),
    /// The parts' rows that count over the project.
    BoughtCounts,
    /// One row per required field left blank.
    Required,
    /// A PLC node's or slot's rows, and those of all of them together.
    Plc(DeviceId),
    PlcProject,
}

impl Key {
    /// Whether its rows stay on pages whose type has checks and references off: they are about the project's own records,
    /// not the drawing.
    fn kept_on_pages_off(self) -> bool {
        matches!(
            self,
            Key::Images
                | Key::Stored(_)
                | Key::ReportPages
                | Key::Bought(_)
                | Key::Item(_)
                | Key::Enclosure(_)
                | Key::Cores(_)
                | Key::Strip(_)
                | Key::Boxes(_)
                | Key::Article(..)
                | Key::BoughtCounts
                | Key::Required
                | Key::Plc(_)
                | Key::PlcProject
        ) || PROJECT_SOURCES.iter().any(|s| s.key() == self && s.kept_on_pages_off())
    }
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
pub const PROJECT_SOURCES: [&dyn CheckSource; 4] = [
    &crate::styles::checks::StyleRows,
    &crate::title_blocks::checks::TitleBlockRows,
    &crate::panel::checks::PanelRows,
    &crate::panel::from_3d::rows::From3dRows,
];

/// Whether `effect` can change how every wire label of the project reads or how large it is: a setting, a text style or a
/// wire type, not a wire's own.
fn changes_every_label(effect: &Effect<'_>) -> bool {
    use ecad_model::naming::keys::Area;
    matches!(effect, Effect::Prop { object: ObjectRef::Project | ObjectRef::Standard, key, .. } if matches!(key.area, Area::Wiring | Area::Text))
        || matches!(effect, Effect::Settings { before, after } if before.wiring != after.wiring && before.rewired(after).is_none())
        || matches!(effect, Effect::Style { catalogue: ecad_model::StyleCatalogue::Wire | ecad_model::StyleCatalogue::Text, .. })
        || matches!(effect, Effect::Standard { .. })
}

/// Whether `effect` can change what any text of the project reads, how large it is or where it stands.
fn changes_every_text(effect: &Effect<'_>) -> bool {
    use ecad_model::naming::keys::Area;
    // A default of the connectors is drawn on no page, or on those of its connectors.
    matches!(effect, Effect::Prop { object: ObjectRef::Project | ObjectRef::Standard, key, .. } if key.area != Area::Connector)
        || matches!(effect, Effect::Style { .. } | Effect::Standard { .. })
        // The wire of a potential is on the pages of its own wires only ([`Scope::note_rewired`]).
        || matches!(effect, Effect::Settings { before, after } if before.rewired(after).is_none())
        // An arrow and the rows of a contact table are drawn from a definition too, not only a device.
        || matches!(effect, Effect::Definition { before: Some(_), .. })
}

/// The pages `effect` draws on or takes something from, the page it changes a value of, and the pages of the PLC slots that say
/// what it changes.
fn pages_drawn_on(doc: &Document, effect: &Effect<'_>) -> Vec<PageId> {
    use crate::locations::designations::{Aspect, changed_entries, inherited_key};
    use crate::plc::terminals::pages_naming;
    match effect {
        Effect::Item { id, before, after } => {
            let of = doc.representation_of_item(*id).map(|(_, r)| pages_naming(doc, r)).unwrap_or_default();
            before.iter().chain(after.iter()).map(|i| i.page).chain(of).collect()
        }
        Effect::Rep { before, after, .. } => {
            before.iter().chain(after.iter()).flat_map(|r| pages_naming(doc, r).into_iter().chain([r.page])).collect()
        }
        Effect::Device { id, before: Some(b), after: Some(a) } if crate::plc::is_plc(b) || crate::plc::is_plc(a) => {
            crate::plc::pages_modified(doc, None, *id, b, a)
        }
        Effect::Prop { object: ObjectRef::Device(c), key, after, .. } => crate::plc::pages_touched(doc, None, *c, key.raw, *after),
        // What a page is in is left out of its tags.
        Effect::Designation { .. } => {
            let mut out = Vec::new();
            for a in Aspect::ALL {
                let changed = changed_entries(doc, effect, a);
                if !changed.is_empty() {
                    out.extend(doc.pages().keys().copied().filter(|p| inherited_key(doc, *p, a).is_some_and(|k| changed.contains(&k))));
                }
            }
            out
        }
        Effect::Route { before, after, .. } => before.iter().chain(after.iter()).map(|r| r.page).collect(),
        Effect::Page { id, .. } | Effect::Prop { object: ObjectRef::Page(id), .. } => vec![*id],
        Effect::Aid { id, .. } => doc.representations_of(Subject::Aid(*id)).map(|(_, r)| r.page).collect(),
        // Seen by the devices, wires and cables they name ([`Scope::pages_of_texts`]).
        Effect::Device { .. }
        | Effect::DeviceDefinition { .. }
        | Effect::DeviceLink { .. }
        | Effect::ConnectionPoint { .. }
        | Effect::Wire { .. }
        | Effect::Cable { .. }
        | Effect::Prop { .. }
        | Effect::Project { .. } => Vec::new(),
        // Every page ([`changes_every_text`]).
        Effect::Definition { .. } | Effect::Settings { .. } | Effect::Style { .. } | Effect::Standard { .. } => Vec::new(),
        // A folder's page numbers are read in the references ([`Scope::note_references`]).
        Effect::Folder { .. } => Vec::new(),
        // No text of a drawn page.
        Effect::Layer { .. }
        | Effect::Version { .. }
        | Effect::FieldRule { .. }
        | Effect::CheckChoice
        | Effect::BomOrder
        | Effect::OutputSet
        | Effect::Report
        | Effect::LoosePart { .. }
        | Effect::Enclosure { .. }
        | Effect::PanelItem { .. }
        | Effect::Underlay { .. }
        | Effect::Image { .. }
        | Effect::Attachment { .. }
        | Effect::PlacedImage { .. } => Vec::new(),
    }
}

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
    /// Pages with a line changed, their slashes' cables already in `cables`.
    slash_pages: BTreeSet<PageId>,
    /// Pages with a device's symbol changed.
    symbol_pages: BTreeSet<PageId>,
    /// What every wire label of the project looks like: the pages' own rows measure them.
    labels: bool,
    /// Pages with something drawn, moved or taken away, or with a value of their own changed.
    text_pages: BTreeSet<PageId>,
    /// A setting or a style any text of the project may follow.
    all_texts: bool,
    /// Wires with another number, which the whole of their nets shows.
    renumbered: BTreeSet<WireId>,
    /// The style rows (`crate::styles::checks::touches`).
    pub(crate) styles: bool,
    /// The title block rows (`crate::title_blocks::checks::touches`).
    pub(crate) title_blocks: bool,
    /// The panel layout rows (`crate::panel::checks::touches`).
    pub(crate) panel: bool,
    /// The neutral and earth bond: every net with a row about neutral on earth.
    bond: bool,
    /// The enclosures to look into again for what meets with the door shut and for busbars on two rails
    /// (`crate::panel::checks::in_depth`).
    in_depth: BTreeSet<ecad_model::EnclosureId>,
    /// Every Power and Heat row (`crate::circuits::power_checks::touches`).
    pub(crate) power: bool,
    /// The rows of lost pictures ([`images`]).
    pub(crate) images: bool,
    /// An enclosure, or the tree of locations: a location may be in another enclosure than before.
    enclosures: bool,
    /// The holders of stored values to check again.
    stored: stored::Touched,
    /// What the project buys, its strips, its cores and its PLC nodes and slots.
    bought: bought::Scope,
    /// The tags, with no sign, of the locations and functions that read otherwise: a row whose text holds one names it,
    /// whatever the row is about.
    renamed: BTreeSet<String>,
}

impl Scope {
    /// Whether the whole list is built again: a numbering or potentials setting, or the pages with
    /// checks off, changed.
    pub fn is_all(&self) -> bool {
        self.all
    }

    /// Add what `other`, a later change, names.
    pub fn extend(&mut self, other: Scope) {
        self.all |= other.all;
        self.relocate |= other.relocate;
        self.bond |= other.bond;
        self.nodes.extend(other.nodes);
        self.old_nets.extend(other.old_nets);
        self.numbers.extend(other.numbers);
        self.wires.extend(other.wires);
        self.routes.extend(other.routes);
        self.connection_points.extend(other.connection_points);
        self.devices.extend(other.devices);
        self.aids.extend(other.aids);
        self.cable_references.extend(other.cable_references);
        self.cables.extend(other.cables);
        self.slash_pages.extend(other.slash_pages);
        self.symbol_pages.extend(other.symbol_pages);
        self.labels |= other.labels;
        self.text_pages.extend(other.text_pages);
        self.all_texts |= other.all_texts;
        self.renumbered.extend(other.renumbered);
        self.styles |= other.styles;
        self.title_blocks |= other.title_blocks;
        self.panel |= other.panel;
        self.in_depth.extend(other.in_depth);
        self.power |= other.power;
        self.images |= other.images;
        self.enclosures |= other.enclosures;
        self.stored.all |= other.stored.all;
        self.stored.holders.extend(other.stored.holders);
        self.bought.extend(other.bought);
        self.renamed.extend(other.renamed);
    }

    /// Read again whatever has a row under `key`, whose text names something that is called otherwise now.
    fn reread(&mut self, key: Key) {
        match key {
            Key::Net(id) => _ = self.old_nets.insert(id),
            Key::Wire(w) => _ = self.wires.insert(w),
            Key::Route(r) => _ = self.routes.insert(r),
            Key::ConnectionPoint(t) => _ = self.connection_points.insert(t),
            Key::Device(c) | Key::LoadDrop(c) => _ = self.devices.insert(c),
            Key::Aid(a) => _ = self.aids.insert(a),
            Key::CableReferences(k) => _ = self.cable_references.insert(k),
            Key::Cable(k) => _ = self.cables.insert(k),
            Key::Styles => self.styles = true,
            Key::TitleBlocks => self.title_blocks = true,
            Key::Panel | Key::From3d | Key::PartViews => self.panel = true,
            Key::InDepth(e) | Key::BusbarRails(e) => _ = self.in_depth.insert(e),
            Key::PowerOf(_) | Key::Heat(_) | Key::Power => self.power = true,
            Key::Images => self.images = true,
            Key::Stored(h) => _ = self.stored.holders.insert(h),
            Key::Bought(c) | Key::Strip(c) => _ = self.bought.devices.insert(c),
            Key::Item(i) => _ = self.bought.loose.insert(i),
            Key::Enclosure(e) => _ = self.bought.enclosures.insert(e),
            Key::Cores(k) => _ = self.bought.cables.insert(k),
            Key::Boxes(p) => _ = self.bought.boxes.insert(p),
            Key::Texts(p) => _ = self.text_pages.insert(p),
            // Traced rows and rating rows are read again by their key ([`kept::Checks::update`]); the others name no
            // location or function, or are read again whenever the list is.
            Key::Miswired(_)
            | Key::DeadEnd(_)
            | Key::Reversed(_)
            | Key::Poles(_)
            | Key::Supply(_)
            | Key::Signals(_)
            | Key::SignalReturns
            | Key::Pulses(_)
            | Key::StripLinks(_)
            | Key::Rating(_)
            | Key::RatingSummary
            | Key::Project
            | Key::Page(_)
            | Key::ReportPages
            | Key::Article(..)
            | Key::BoughtCounts
            | Key::Required
            | Key::Plc(_)
            | Key::PlcProject => {}
        }
    }

    /// Devices with another shown name: their rows, those of the nets at their points, and those of the cables with a core
    /// on a line there, which say where it is landed.
    fn renamed_with(&mut self, doc: &Document, devices: impl IntoIterator<Item = DeviceId>) {
        let conn = doc.connectivity();
        for c in devices {
            self.in_depth.extend(crate::panel::checks::stands_on(doc, c));
            self.component(doc, c);
            self.stored.holders.insert(stored::Holder::Device(c));
            for (t, _) in doc.connection_points_of(c) {
                self.cables.extend(doc.routes_at(t).flat_map(|r| doc.cables_on_route(r)));
                self.old_nets.extend(conn.net_of_connection_point(t));
                self.nodes.insert(ecad_model::Node::ConnectionPoint(t));
                self.wires.extend(doc.ends_at(t).into_iter().map(|(w, _)| w));
            }
        }
    }

    /// The wires that take their type, colour or size from another potential, or from one whose wire changed: their own rows,
    /// those of their nets, and what is bought for them.
    pub(crate) fn note_rewired(&mut self, doc: &Document, rewired: &crate::wires::given::Rewired) {
        self.wires.extend(&rewired.wires);
        self.old_nets.extend(rewired.wires.iter().filter_map(|w| doc.connectivity().net_of_conductor(*w)));
        self.bought.wires.extend(&rewired.wires);
        self.text_pages.extend(&rewired.pages);
    }

    /// The pages whose references read otherwise.
    pub(crate) fn note_references(&mut self, pages: &ecad_model::document::view::PageSet) {
        match pages.as_option() {
            Some(pages) => self.text_pages.extend(pages),
            None => self.all_texts = true,
        }
    }

    /// The pages on which some text may read otherwise or stand elsewhere, on `doc`, the state after the changes: those drawn
    /// on, and those that show a device, a cable, an arrow or a wire that changed.
    fn pages_of_texts(&self, doc: &Document) -> BTreeSet<PageId> {
        if self.all_texts {
            return doc.pages().keys().copied().collect();
        }
        let shown = |s: Subject| doc.representations_of(s).map(|(_, r)| r.page);
        let mut out = self.text_pages.clone();
        out.extend(self.devices.iter().flat_map(|c| shown(Subject::Device(*c))));
        out.extend(self.aids.iter().flat_map(|a| shown(Subject::Aid(*a))));
        out.extend(self.cables.iter().flat_map(|k| shown(Subject::Cable(*k))));
        out.extend(self.wires.iter().flat_map(|w| wires::routes::wire_pages(doc, *w)));
        out
    }

    /// Add the rows of the PLC model when `reached`: some effect changes it ([`crate::plc::kept::touched`]).
    pub(crate) fn note_plc(&mut self, reached: bool) {
        self.bought.plc |= reached;
    }

    /// Add what one effect names, looked up in `doc` (call once on the state before, once after).
    ///
    /// Whether the PLC model is among it is told apart, once for all the effects ([`Scope::note_plc`]).
    pub fn note(&mut self, doc: &Document, effect: &Effect<'_>) {
        use ecad_model::Node;
        self.styles |= crate::styles::checks::touches(effect);
        self.labels |= changes_every_label(effect);
        self.all_texts |= changes_every_text(effect);
        self.text_pages.extend(pages_drawn_on(doc, effect));
        self.title_blocks |= crate::title_blocks::checks::touches(effect);
        self.panel |= crate::panel::checks::touches(doc, effect);
        crate::panel::checks::in_depth(doc, effect, &mut self.in_depth);
        self.power |= crate::circuits::power_checks::touches(effect);
        stored::note(&mut self.stored, effect);
        self.bought.note(doc, effect);
        // The set of pages with checks off may change (then everything is checked
        // again).
        self.all |= crate::pages::page_types::checks_changed(doc, effect);
        match effect {
            Effect::Wire { id, before: Some(before), after: Some(after) } => {
                self.node(doc, Node::Wire(*id));
                self.wires.insert(*id);
                // A busbar's "not drawn" row follows its runs.
                self.devices.extend([before.busbar, after.busbar].into_iter().flatten());
                self.numbers.extend([before, after].into_iter().filter_map(|w| w.number_text().map(str::to_string)));
                if before.number_text() != after.number_text() {
                    self.renumbered.insert(*id);
                }
            }
            // Made or deleted.
            Effect::Wire { id, before, after } => {
                self.devices.extend(before.iter().chain(after.iter()).filter_map(|w| w.busbar));
                // A member's ends decide its cable's open cores.
                self.cables.extend(doc.cables_of(*id));
                self.wires.insert(*id);
                self.node(doc, Node::Wire(*id));
                for t in before.iter().chain(after.iter()).flat_map(|w| w.ends.iter()) {
                    self.connection_points.insert(*t);
                    self.node(doc, Node::ConnectionPoint(*t));
                    self.component_of(doc, *t);
                }
            }
            // Added, removed, or both (a relabel).
            Effect::ConnectionPoint { id, before, after } => {
                self.connection_points.insert(*id);
                self.bond |= doc.settings().wiring.neutral_earth_bond == Some(*id) && before.is_some() != after.is_some();
                self.devices.extend(before.iter().chain(after.iter()).filter_map(|t| t.device()));
                self.node(doc, Node::ConnectionPoint(*id));
                self.wires.extend(doc.ends_at(*id).into_iter().map(|(w, _)| w));
            }
            // Another definition may bridge other points.
            Effect::DeviceDefinition { id, .. } => {
                self.devices.insert(*id);
                for (t, _) in doc.connection_points_of(*id) {
                    self.node(doc, Node::ConnectionPoint(t));
                }
            }
            Effect::Device { id, before, after } => {
                // The outlines round it, which name one that is there or gone.
                self.aids.extend(doc.outlines_of(*id));
                for device in before.iter().chain(after.iter()) {
                    self.tag_holders(doc, device.tag_key());
                }
                // The others at an address it has or had.
                if before.map(|d| &d.network_connections) != after.map(|d| &d.network_connections) {
                    for place in before.iter().chain(after.iter()).flat_map(|d| &d.network_connections).map(|x| x.place()) {
                        if place.is_addressed() {
                            self.devices.extend(doc.connections_at(&place).map(|(d, _)| d));
                        }
                    }
                }
                // The cables at its ports, which may name one it has no more.
                self.cables.extend(doc.cables_at_ports_of(*id));
                // A sub-part's rows read its device and its siblings' names; a device gone or made a
                // sub-part, the rows of every sub-part below it.
                for p in before.iter().chain(after.iter()).filter_map(|d| d.part_of.as_ref()) {
                    self.devices.insert(p.device);
                    self.devices.extend(doc.sub_parts_of(p.device));
                }
                // A device given another place: its sub-parts with none of their own go with it.
                if before.map(crate::locations::sub_parts_read) != after.map(crate::locations::sub_parts_read) {
                    self.devices.extend(doc.all_sub_parts_of(*id));
                }
                // Where it is says which enclosure its wires end in, and those of its sub-parts.
                if before.map(|d| (&d.location, &d.part_locations, &d.part_of)) != after.map(|d| (&d.location, &d.part_locations, &d.part_of)) {
                    let placed = std::iter::once(*id).chain(doc.all_sub_parts_of(*id));
                    self.wires.extend(placed.flat_map(|c| between_enclosures::wires_at(doc, c)));
                }
                if before.zip(*after).is_some_and(|(b, a)| wire_fits::terminals_differ(b, a)) {
                    self.wires.extend(between_enclosures::wires_at(doc, *id));
                }
                self.component(doc, *id);
                for (t, _) in doc.connection_points_of(*id) {
                    self.node(doc, Node::ConnectionPoint(t));
                }
                // Its name is its tag, or its name in the device or the slot it is in; its sub-parts and the slots in its
                // slots are named by its tag.
                if let (Some(before), Some(after)) = (before, after) {
                    if before.tag != after.tag {
                        self.renamed_with(doc, std::iter::once(*id).chain(crate::devices::tags::named_by(doc, *id)));
                    } else if before.part_of != after.part_of || before.device_type != after.device_type {
                        self.renamed_with(doc, std::iter::once(*id).chain(doc.all_sub_parts_of(*id)));
                    }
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
                    let placed = std::iter::once(*c).chain(doc.all_sub_parts_of(*c));
                    self.wires.extend(placed.flat_map(|c| between_enclosures::wires_at(doc, c)));
                    for (t, _) in doc.connection_points_of(*c) {
                        for (w, _) in doc.ends_at(t) {
                            self.cables.extend(doc.cables_of(w));
                        }
                    }
                }
                self.component(doc, *c);
                for (t, _) in doc.connection_points_of(*c) {
                    self.node(doc, Node::ConnectionPoint(t));
                }
            }
            // A cable is written whole (`ModifyCable`); a property on one is refused.
            Effect::Prop { object: ObjectRef::Cable(_), .. } => {}
            Effect::Prop { object: ObjectRef::Wire(c), .. } => {
                self.node(doc, Node::Wire(*c));
                self.wires.insert(*c);
            }
            Effect::Cable { id: k, before, after } => {
                // A new or deleted cable, or its tag (the orphan row's words).
                self.cable_references.insert(*k);
                cable_lines::touched(*before, *after).for_each(|n| self.node(doc, n));
                // The cable's own rows, and every holder of the tags it had or has.
                self.cables.insert(*k);
                // The devices at whose network ports it is or was.
                let ports = before.iter().chain(after.iter()).flat_map(|c| [&c.ends.from.port, &c.ends.to.port]);
                self.devices.extend(ports.flatten().map(|p| p.device));
                self.tag_holders(doc, before.iter().chain(after.iter()).filter_map(|c| c.tag_key()));
                // A cable's tag and cores are part of its members' words.
                if let Some(cable) = doc.cables().get(k) {
                    self.wires.extend(cable.cores.iter().filter_map(|m| m.wire()));
                }
                let cores: Vec<_> = before.iter().chain(after.iter()).flat_map(|c| c.cores.iter()).filter_map(|m| m.wire()).collect();
                // A wire that becomes a core, or is one no more, has a smallest size or none: only a typed size has a row.
                for w in cores.iter().filter(|w| doc.wires().get(*w).is_some_and(|x| x.size.is_some())) {
                    self.node(doc, Node::Wire(*w));
                }
                self.wires.extend(cores);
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
                self.node(doc, Node::Route(*id));
                // The lines it ended on, or ends on now: how many hang from each says whether its free ends are open.
                for on in before.iter().chain(after.iter()).flat_map(|r| r.ends).filter_map(|e| e.route()) {
                    self.routes.insert(on);
                    self.node(doc, Node::Route(on));
                }
                cable_lines::led_by(doc, *id).for_each(|n| self.node(doc, n));
                // The cables with a core on it: their core rows.
                self.cables.extend(doc.cables_on_route(*id));
                // A slash on its page may meet it, or miss it, now.
                for page in before.iter().chain(after.iter()).map(|r| r.page) {
                    if self.slash_pages.insert(page) {
                        let slashes = doc.representations_on(page).filter(|(_, r)| r.form.slash().is_some());
                        self.cables.extend(slashes.filter_map(|(_, r)| match r.subject {
                            Subject::Cable(k) => Some(k),
                            _ => None,
                        }));
                    }
                }
                for t in before.iter().chain(after.iter()).flat_map(|r| cables::route_points(doc, r)) {
                    self.connection_points.insert(t);
                    self.node(doc, Node::ConnectionPoint(t));
                }
            }
            Effect::Definition { id, .. } => {
                for c in doc.components_using(*id) {
                    self.devices.insert(c);
                    for (t, _) in doc.connection_points_of(c) {
                        self.connection_points.insert(t);
                        self.node(doc, Node::ConnectionPoint(t));
                    }
                }
            }
            // Another wire for a potential: its wires are named apart ([`Scope::note_rewired`]).
            Effect::Settings { before, after } if before.rewired(after).is_some() => {}
            // Only the numbering and potential settings change what checks find; sheet, page
            // numbering and reference style change where rows say they are; label looks
            // (colour style, height), tag settings and units change nothing here.
            Effect::Settings { before, after } => {
                // A contact table may enter or leave the title block when the project's sheet, or where its tables go, changes.
                if before.sheet != after.sheet || before.contact_mirror != after.contact_mirror {
                    self.devices.extend(crate::references::devices::read::with_tables(doc));
                }
                if before.strips.terminal_parts != after.strips.terminal_parts {
                    self.wires.extend(wire_fits::on_strips(doc));
                }
                let (b, a) = (&before.wiring, &after.wiring);
                if b.neutral_earth_bond != a.neutral_earth_bond {
                    self.bond = true;
                    for t in b.neutral_earth_bond.iter().chain(&a.neutral_earth_bond) {
                        self.node(doc, Node::ConnectionPoint(*t));
                    }
                }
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
            // A removed page's reference ends go with it. A page moved is removed and added, and an object drawn on several
            // pages is at the first of them.
            Effect::Page { id, before: Some(_), .. } => {
                self.relocate = true;
                for (_, r) in doc.representations_on(*id) {
                    match r.subject {
                        Subject::Cable(k) => {
                            self.cable_references.insert(k);
                            self.cables.insert(k);
                        }
                        Subject::Device(c) => {
                            self.devices.insert(c);
                        }
                        Subject::Wire(w) => {
                            self.wires.insert(w);
                        }
                        Subject::Route(r) => self.wires.extend(crate::wires::routes::wires_of_route(doc, r)),
                        Subject::Aid(_) => {}
                    }
                }
            }
            // The voltage tolerance: every device with a rated voltage is checked again.
            Effect::Prop { object: ObjectRef::Project | ObjectRef::Standard, key, .. }
                if key.raw == crate::defaults::rating::SUPPLY_TOLERANCE.key =>
            {
                self.relocate = true;
                self.devices.extend(doc.devices().iter().filter(|(_, d)| crate::devices::supply::is_compared(&d.device_type)).map(|(c, _)| *c));
            }
            // What every contact table prints, and how far down it stands: whether it reaches the title block.
            Effect::Prop { object: ObjectRef::Project | ObjectRef::Standard, key, .. }
                if crate::references::devices::read::every_table_key(key.raw) || crate::references::devices::read::table_text_key(key.raw) =>
            {
                self.relocate = true;
                self.devices.extend(crate::references::devices::read::with_tables(doc));
            }
            // How cables are drawn: a cable drawn as text has no slash to check.
            // The numbers stored on the cores of cables show, or do no more.
            Effect::Prop { object: ObjectRef::Project | ObjectRef::Standard, key, .. }
                if key.raw == ecad_model::connectivity::wiring::NUMBER_CORES_KEY =>
            {
                self.relocate = true;
                let numbered = |w: &ecad_model::WireId| doc.wires().get(w).is_some_and(|x| x.number.is_some());
                for w in doc.cables().values().flat_map(|c| c.cores.iter().filter_map(|m| m.wire())).filter(numbered) {
                    self.node(doc, Node::Wire(w));
                }
            }
            Effect::Prop { object: ObjectRef::Project | ObjectRef::Standard, key, .. } if key.raw == crate::defaults::wires::CABLE_FORM.key => {
                self.relocate = true;
                self.cables.extend(doc.cables().keys().copied());
            }
            // How a sub-part and a slot in a node are named.
            Effect::Prop { object: ObjectRef::Project | ObjectRef::Standard, key, .. } if crate::devices::tags::names_by_device(key.raw) => {
                self.relocate = true;
                let named = |d: &ecad_model::Device| d.part_of.is_some() || matches!(d.device_type, ecad_model::DeviceType::PlcSlot(_));
                self.renamed_with(doc, doc.devices().iter().filter(|(_, d)| named(d)).map(|(c, _)| *c));
            }
            // Page numbers, folders and the page order change where rows say they are,
            // not what they find: the rows are copied again.
            Effect::Page { before: None, .. }
            | Effect::Folder { .. }
            | Effect::Prop { object: ObjectRef::Page(_) | ObjectRef::Project | ObjectRef::Standard, .. } => self.relocate = true,
            // No check or report reads a device link yet.
            // An auxiliary block's contacts are worked by the device it is linked to.
            Effect::DeviceLink { before, after, .. } => self.devices.extend(before.iter().chain(after.iter()).flat_map(|l| [l.a, l.b])),
            // A box's values are a context for the devices on its pages; a
            // continuation's names join nets.
            Effect::Aid { id, before, after } => {
                self.aid(doc, *id, before.iter().chain(after.iter()).copied());
                for n in before.iter().chain(after.iter()).filter_map(|a| a.continuation_name()) {
                    self.node(doc, Node::Name(name_key(n.as_str())));
                }
                // Made or deleted: its points.
                if before.is_none() || after.is_none() {
                    for (t, _) in doc.connection_points_of(*id) {
                        self.connection_points.insert(t);
                        self.node(doc, Node::ConnectionPoint(t));
                    }
                }
            }
            // What it buys (`bought` above).
            Effect::LoosePart { .. } => {}
            // The panel rows are their own source (`panel` above).
            Effect::Enclosure { .. } => self.enclosures = true,
            Effect::PanelItem { .. } | Effect::Underlay { .. } => {}
            // The rows of lost pictures say what the images are called and where they are.
            Effect::Image { .. } | Effect::PlacedImage { .. } => self.images = true,
            // No check reads a test.
            Effect::Attachment { .. } => {}
            // The project's default context for every device (rare).
            Effect::Project { before, after } => {
                use crate::locations::designations::{Aspect, default_key};
                if Aspect::ALL.into_iter().any(|a| default_key(before, a) != default_key(after, a)) {
                    self.relocate = true;
                    self.devices.extend(doc.devices().keys().copied());
                }
            }
            // The objects storing an entry that reads otherwise, with their boxes.
            Effect::Designation { before, after } => {
                use crate::locations::designations::{Aspect, changed_entries};
                self.enclosures = true;
                if let Some(b) = before.filter(|b| !after.is_some_and(|a| b.reads_as(a))) {
                    self.renamed.insert(b.tag().as_str().trim_start_matches(['+', '=']).to_string());
                }
                for a in Aspect::ALL {
                    let changed = changed_entries(doc, effect, a);
                    if !changed.is_empty() {
                        self.relocate = true;
                    }
                    for entry in &changed {
                        // The cables planning an end there (their rows name its tag).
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
            // A cable type's cores, diameter, shield and armour reach its users' rows.
            Effect::Style { catalogue: ecad_model::StyleCatalogue::Cable, id, .. } => {
                self.cables.extend(crate::styles::cable::users(doc, id));
                // The size its cores have is one a terminal takes or not.
                self.wires.extend(wire_fits::of_cable_type(doc, id));
            }
            // A PLC part's terminals say what the channels of its slots return to.
            Effect::Style { catalogue: ecad_model::StyleCatalogue::PlcPart, .. } => {
                let slot = |d: &ecad_model::Device| matches!(d.device_type, ecad_model::DeviceType::PlcSlot(_));
                self.devices.extend(doc.devices().iter().filter(|(_, d)| slot(d)).map(|(c, _)| *c));
            }
            // A gland type may be chosen for any cable.
            Effect::Style { catalogue: ecad_model::StyleCatalogue::Gland, .. } => self.cables.extend(doc.cables().keys().copied()),
            // The size among a wire's own values.
            Effect::Style { catalogue: ecad_model::StyleCatalogue::Wire, id, before, after, .. }
                if before.iter().chain(after.iter()).any(|r| r.kind == ecad_model::objects::styles::RecordKind::Custom) =>
            {
                for (_, of) in crate::styles::explicit_users(doc, &crate::styles::wire::CATALOGUE, id) {
                    if let ObjectRef::Wire(w) = of {
                        self.node(doc, Node::Wire(w));
                    }
                }
            }
            // What the ferrule of each size takes.
            Effect::Style { catalogue: ecad_model::StyleCatalogue::Wire, id, .. } => self.wires.extend(wire_fits::of_type(doc, id)),
            Effect::Standard { .. } => self.wires.extend(doc.wires().keys().copied()),
            // Other style records reach only the style rows (above).
            Effect::Style { .. } | Effect::FieldRule { .. } | Effect::CheckChoice | Effect::BomOrder | Effect::OutputSet | Effect::Report => {}
        }
    }

    /// The net of `n` in `doc`, with the numbers it carries.
    fn node(&mut self, doc: &Document, n: ecad_model::Node) {
        let conn = doc.connectivity();
        if let Some(id) = conn.net_of(&n) {
            self.old_nets.insert(id);
            if let Some(net) = conn.net(id) {
                self.numbers.extend(net.numbers.keys().cloned());
            }
        }
        self.nodes.insert(n);
    }

    /// A drawing aid made, removed or changed: a box's pages' devices (their contexts); a
    /// continuation, its partners by its names and the one it is linked with.
    fn aid<'a>(&mut self, doc: &Document, id: ecad_model::AidId, aids: impl IntoIterator<Item = &'a ecad_model::Aid>) {
        self.aids.insert(id);
        let aids: Vec<&ecad_model::Aid> = aids.into_iter().collect();
        for k in aids.iter().filter_map(|a| ecad_model::connectivity::continuation_key(a)) {
            self.aids.extend(doc.continuations_named(&k));
        }
        self.aids.extend(aids.iter().filter_map(|a| a.continuation_link()));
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
                // The page's lines may pass its points.
                self.symbol_pages.insert(r.page);
                // Its points moved: the routes landing on them may now be drawn away.
                self.component(doc, c);
                // Its coil works the contacts of its sub-parts and of an auxiliary block linked to it.
                self.devices.extend(doc.all_sub_parts_of(c));
                self.devices.extend(doc.links_of(c).map(|(_, l)| l.other(c)));
                // Inside the device, the symbol may join a point it shows to those with its label: their nets may be others.
                let labels: BTreeSet<_> = r.connection_points.keys().filter_map(|t| doc.connection_points().get(t)?.label.as_ref()).collect();
                for (t, x) in doc.connection_points_of(c) {
                    self.routes.extend(doc.routes_at(t));
                    if x.label.as_ref().is_some_and(|l| labels.contains(l)) {
                        self.node(doc, ecad_model::Node::ConnectionPoint(t));
                    }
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
    let order = book_order(doc);
    rows.sort_by_cached_key(|c| c.order_key(&order));
    rows
}

/// Each page's place in the book ([`Check::order_key`]).
pub fn book_order(doc: &Document) -> HashMap<PageId, usize> {
    doc.page_order().iter().enumerate().map(|(i, p)| (*p, i)).collect()
}

/// Every open row of `doc`, worked out from scratch, in book order, measuring text with `m`
/// (ecad-engine's `crate::checks::all` passes the canvas's fonts).
pub fn all_measured(doc: &Document, tol: f64, m: &dyn Look, registry: &ecad_model::registry::data::Registry) -> Vec<Check> {
    listed(doc, tol, m, registry, &images::LostImages::new()).open
}

/// The rows of a document: the open ones and the ignored ones, each in book order.
#[derive(Debug, Clone, Default)]
pub struct Listed {
    pub open: Vec<Check>,
    pub ignored: Vec<choice::IgnoredRow>,
}

impl Listed {
    /// Each list in book order.
    pub fn sort(&mut self, doc: &Document) {
        let order = book_order(doc);
        self.open.sort_by_cached_key(|c| c.order_key(&order));
        self.ignored.sort_by_cached_key(|r| r.check.order_key(&order));
    }

    /// What the open rows do not say of `doc`: how many rows are ignored, which checks are off, and which
    /// potentials are left out.
    pub fn left_out(&self, doc: &Document) -> ChecksLeftOut {
        ChecksLeftOut {
            ignored: u32::try_from(self.ignored.len()).unwrap_or(u32::MAX),
            off: choice::off(doc),
            potentials: choice::potentials_left_out(doc),
        }
    }
}

/// As [`all_measured`], with the rows of the pictures in `lost` and the ignored rows.
pub fn listed(doc: &Document, tol: f64, m: &dyn Look, registry: &ecad_model::registry::data::Registry, lost: &images::LostImages) -> Listed {
    let power = crate::circuits::power_view::PowerView::build(doc);
    let rating = crate::circuits::kept::Kept::build_with(doc, power.loads().clone());
    let plc = crate::plc::kept::Plc::build_with(doc, m);
    let mut kept = kept::Checks::build_with(doc, tol, m, registry, &rating, &power, &plc);
    kept.set_lost_images(doc, &std::sync::Arc::new(lost.clone()));
    let reports = follow_reports(doc).then(|| crate::reports::kept::ReportModels::build_with(doc, m));
    kept.set_pages(page_rows(doc, reports.as_ref(), m));
    let mut out = Listed { open: kept.rows().cloned().collect(), ignored: kept.ignored().collect() };
    out.sort(doc);
    out
}

/// Whether some row of `doc` reads the reports: a page is drawn from them, or an order is typed on a row of the BOM.
pub fn follow_reports(doc: &Document) -> bool {
    !doc.bom_orders().is_empty() || crate::pages::generated::has_bom_page(doc)
}

/// The rows about the generated pages, as the report models `reports` have them ([`Key::ReportPages`]).
pub(crate) fn page_rows(doc: &Document, reports: Option<&crate::reports::kept::ReportModels>, m: &dyn Look) -> Vec<Check> {
    let mut out = match reports {
        Some(o) => o.page_checks().to_vec(),
        None => crate::pages::generated::continuation_checks(doc, None),
    };
    out.extend(crate::pages::front::check_rows(doc, m));
    out
}
