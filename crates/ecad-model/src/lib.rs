//! ecad-model: the authoritative ECAD document.
//!
//! Objects with stable typed identities, the ops that change them, atomic transactions, and the append-only
//! history that undo and redo extend. One folder per area:
//!
//! - [`document`]: the typed document and how it changes: pages and sheets, ops and their effects, the
//!   invariants (checked in full or scoped to what a transaction touched), the reverse indexes, and the ledger
//!   (transactions applied in place with rollback, project-wide undo and redo, unsaved state).
//! - [`objects`]: the objects on pages: devices and their types, PLC, wires, routes, drawing aids, panel layout
//!   (enclosures, panel items, datasheet values), title blocks and styles.
//! - [`connectivity`]: nets, kept up to date by every op; wire order, wire numbers, potentials and labels.
//! - [`naming`]: ids, tags, prefixes, numbering, property keys, words and checked text.
//! - [`geometry`]: points, units, colours and connection point names.
//! - [`look`]: the kinds of text and the [`look::Look`] trait the rules ask how a text or a frame looks through.
//! - [`merge`]: the three-way merge of two branches' states.
//! - [`registry`]: the defaults registry's mechanism (entries, levels, resolution, the built-in data sets) and the
//!   style catalogues' fields and hooks.
//! - [`palette`]: the canvas palette: sheet colours, markers, wire colours and dashes, line weights, the sheet font.
//! - `error`: the crate's error type ([`ModelError`], [`ParseError`]).
//!
//! This crate contains **no** drawing engine, UI, file encoding or I/O, and does not know the canvas, so a
//! change of the canvas cannot alter the document, its history or replay.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]

pub mod connectivity;
mod dev;
pub mod document;
pub(crate) mod error;
pub mod geometry;
pub mod look;
pub mod merge;
pub mod naming;
pub mod objects;
pub mod palette;
pub mod registry;

pub use crate::connectivity::{Connectivity, NetData, NetKey, Node};
pub use crate::document::book::PageNo;
pub use crate::document::doc::Properties;
pub use crate::document::doc::cable::{Cable, CableEnds, CableForm, Core, CoreLabel, CorePosition, MAX_CORE_LABEL, Purpose};
pub use crate::document::doc::definition::{
    Definition, DefinitionName, Join, MAX_DEFINITION_NAME, NotASlotText, SlotText, SymbolDefault, SymbolDefaultError, SymbolDefaults, SymbolFamily,
    TextSlot,
};
pub use crate::document::doc::device::{
    Accepts, ConnectionPoint, ConnectionPointDef, ConnectionPointOwner, Device, MAX_PIN_HEADING, MAX_POINT_LABEL, PinHeading, PointLabel, PointRole,
    Polarity,
};
pub use crate::document::doc::document::{Document, DocumentParts};
pub use crate::document::doc::drawing::{
    Bulge, Bulges, Color, FillPattern, Folder, FolderName, Form, Item, ItemKind, Layer, LayerName, LinetypeName, MAX_DESCRIPTION, MAX_FOLDER_NAME,
    MAX_LAYER_NAME, Page, Primitive, ReferenceDescription, Representation, ShapeFill, Style, Subject, SymbolInstance, TextHAlign, TextVAlign,
};
pub use crate::document::doc::settings::{ContactMirror, ContentHash, LengthUnit, Origin, ProjectSettings, ReferenceStyle};
pub use crate::document::doc::text_places::{Compass8, Justify, Place, TextPlace, TextPlaces, TextTurn};
pub use crate::document::invariant::Touched;
pub use crate::document::ledger::recorded::{OpSide, RecordedChange, RecordedOp, RecordedTx};
pub use crate::document::ledger::types::{Author, Base, BranchPoint, Check, History, MAX_TX_LABEL, StepPoint, Transaction, TxKind, TxLabel};
pub use crate::document::ledger::{Ledger, Pass, Passes};
pub use crate::document::op::{ObjectRef, Op};
pub use crate::document::page::{GenKind, PageKind, PageTitle};
pub use crate::document::project::{
    CustomField, Descriptions, DesignationEntry, Function, HighMark, InfoField, Language, ListDescription, ListEntry, ListTag, Location, Project,
    ProjectInfo, RevField, RevValue, Revision,
};
pub use crate::document::rev::{
    LetterSet, PointKind, PointName, Rev, RevError, RevKind, RevPrefix, RevScheme, RevSchemeError, RevStage, StageKindWord, StageWords, VersionName,
};
pub use crate::document::sheet::{GridLabels, PageColumn, PageRow, SheetSpec};
pub use crate::document::symbols_here::SymbolsHere;
pub use crate::error::{ModelError, Noun, ParseError, Parsed, Result};
pub use crate::geometry::geom::{Placement, Pt};
pub use crate::geometry::point::{ChannelRole, Compass, PointKey};
pub use crate::naming::id::{
    AidId, AttachmentId, BomGroupId, CableId, ConductorId, ConnectionPointId, CoreId, DefinitionId, DeviceId, EnclosureId, FolderId, FunctionId,
    IdAllocator, ImageId, ItemId, LayerId, LibraryId, LinkId, LocationId, LoosePartId, NetId, OutputSetId, PageId, PanelItemId, PlacedImageId,
    PotentialId, ProjectId, ReportId, RepresentationId, RouteId, StripItemId, TxId, UnderlayId, WireId, hex_id,
};
pub use crate::naming::words::{Side, Word};
pub use crate::objects::aid::{Aid, AidKind, BoxLabel, LocationBox, NodeOverview, RevisionRow};
pub use crate::objects::attachment::Attachment;
pub use crate::objects::behaviour::Graphic;
pub use crate::objects::device_front::{DeviceEdge, DeviceShape, Seat, ShapeBlock, ShapeKind};
pub use crate::objects::devices::{DeviceGroup, DeviceType, TextField};
pub use crate::objects::image::{Image, PlacedImage};
pub use crate::objects::library::{LayerCopy, LayerList, Libraries, Library, LibraryGroup, RowKey, StandIn};
pub use crate::objects::panel::{Datasheet, Enclosure, Face, FacePt, PanelItem, PanelItemKind, PanelPlacement, Scale};
pub use crate::objects::panel_labels::PanelLabels;
pub use crate::objects::panel_looks::{ItemFill, ItemLook, PanelLooks};
pub use crate::objects::panel_side::{DrawnFor, PanelSide};
pub use crate::objects::role::{PartPlace, PartRole, Role};
pub use crate::objects::route::{Route, RouteEnd};
pub use crate::objects::single_line::{
    SingleLine, SingleLineBusbar, SingleLineEnd, SingleLineLine, SingleLineSupply, SingleLineSymbol, SingleLineWay,
};
pub use crate::objects::styles::{StyleCatalogue, StyleCatalogues, StyleLayer, StyleRecord, StyleRef};
pub use crate::objects::underlay::Underlay;
pub use crate::objects::user::{DeviceLink, LinkKind, UserFieldKind, UserFieldNo, UserText, UserValues};
pub use crate::objects::wire::{End, Wire};
