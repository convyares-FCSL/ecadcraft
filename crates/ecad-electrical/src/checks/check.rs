//! One row of the Checks list: what is wrong, where, and what its fix button does.

use std::collections::HashMap;

use ecad_model::naming::numbering::Places;
use ecad_model::objects::checks::{About, CheckKind as Kind, Finding, Severity};
use ecad_model::{CableId, ConnectionPointId, DeviceId, PageId, Pt, RouteId, WireId};
use serde_json::Value;

use super::about::Object;
use super::sentence::Sentence;
use crate::commands::input::Point;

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
    /// **Show in Settings**: Settings ▸ Project: the project's details, its functions and locations.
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
    /// **Go to** Settings ▸ Standard at this catalogue (`text`, `wire`…).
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
    /// **Choose a table**, **Set project bundling**: Settings ▸ Panel and power at the rating table.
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
    /// **Open the heat table**: Settings ▸ Panel and power at the heat-transfer table.
    OpenPowerStandards,
    /// **Open potentials**: Wiring ▸ Potentials.
    OpenPotentials,
}

/// Whether `k` is one of the rated kinds.
fn is_rating_kind(k: Kind) -> bool {
    matches!(
        k,
        Kind::RatingUnder
            | Kind::RatingTooHot
            | Kind::RatingLoadOver
            | Kind::RatingLoadMissing
            | Kind::VoltdropOver
            | Kind::VoltdropLoad
            | Kind::RatingBundlingUnset
            | Kind::RatingDeviceMissing
            | Kind::RatingNoDevice
            | Kind::RatingFedBreakers
            | Kind::RatingTwoDevices
            | Kind::RatingDeviceUnread
            | Kind::RatingNamedDevice
            | Kind::RatingNoData
            | Kind::RatingNoTable
            | Kind::RatingTableBadRow
            | Kind::RatingTableOdd
            | Kind::RatingAssumed
            | Kind::RatingNoCurrent
            | Kind::VoltdropMissing
            | Kind::RatingBadValue
            | Kind::RatingCableVoltage
            | Kind::RatingSupplyMixed
            | Kind::RatingSupplyNoVoltage
    )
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
            | Kind::PartDiffers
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
            | Kind::FieldMisfit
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
            k if is_rating_kind(k) && !self.said.is_empty() => Some(&self.said),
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
