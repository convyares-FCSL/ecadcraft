//! The ECAD project as a canvas document owner.
//!
//! [`Project`] holds the authoritative [`Ledger`] and one view per page. A page that is open in the
//! engine is a canvas document whose drawing is a projection of the ECAD document; the
//! [`HandleMap`] relates its handles to ECAD IDs and lives only in the session.

use crate::ProjectError;
use crate::styles::draw::DrawApply as _;
use std::any::Any;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex, Weak};

use ecad_canvas::doc::{Block, Common, Drawing, Entity, EntityKind, EntityStore, Group, Handle, Layer as CLayer, Lineweight, Text};
use ecad_canvas::ext::{Commit, DocumentOwner, OwnerRef, Standing, Start, Verdict};
use ecad_canvas::{EngineError, Session};

use crate::access::{Pages, PagesRef, ProjectHandle};
use crate::dev::snapshot::{LiveFacts, PageInfo};
use crate::history::event_log::{EventKind, EventLog};
use ecad_electrical::CmdError;
use ecad_model::{
    Author, CableId, ConnectionPointId, DeviceId, Document, End, Form, IdAllocator, ItemKind, Layer, LayerId, Ledger, LengthUnit, Op, Page, PageId,
    ProjectId, ProjectSettings, Pt, RepresentationId, Subject, WireId,
};
use ecad_store::MemoryBackend;
use serde_json::{Value, json};

pub use crate::cables::views::View;
use crate::convert::{ECAD_PREFIX, MARKER_LAYER, entity_for, kind_for_primitive, marker_entity};
use crate::translate;
use ecad_electrical::pages::frames::AsOf;
use ecad_electrical::pages::laid_out::ReportPages;
use ecad_electrical::reports::kept::ReportModels;

pub mod autosave;
mod changes;
mod daily_copy;
mod handle_map;
mod history_check;
pub mod journal;
mod open;
pub mod save_as;
pub(crate) use open::Fresh;
pub use open::Opening;
mod owner;
mod page_tree;
mod parts;
pub use parts::{BeforeStep, ConnectorChoice, Extras, SAVE_TYPE, SavedPiece, SavedType, Spent};
mod persistence;

pub use changes::Change;
use changes::Path;
pub use handle_map::{HandleMap, Mapped};
pub use page_tree::{PageRow, PageView, TreeRow, tree_rows};
pub(crate) use persistence::ClipSnapshot;
pub use persistence::{Faults, MemoryStore};
pub use persistence::{Persistence, SAVE_UNAVAILABLE};

/// An ECAD project attached to a canvas session.
pub struct Project {
    pub name: String,
    /// The project's file path once it has one; every page document carries it, so the engine's
    /// Save goes to the owner and a never-saved project gets Save As.
    pub path: Option<String>,
    pub ledger: Ledger,
    pub ids: IdAllocator,
    /// The project's stable identity (the file header records it).
    pub id: ProjectId,
    pub pages: BTreeMap<PageId, PageView>,
    pub events: EventLog,
    pub(crate) clips: BTreeMap<u64, ClipSnapshot>,
    pub faults: Faults,
    /// Distance within which a point lands on a terminal.
    pub tolerance: f64,
    /// Layer used for new ECAD-drawn geometry.
    pub default_layer: LayerId,
    me: Weak<Mutex<Project>>,
    /// The devices whose stored value differs from what the last
    /// placement, move or box proposed, waiting for Move or Leave (Leave by default; any other
    /// edit leaves them).
    pub conflicts: Vec<ecad_electrical::symbols::proposals::Conflict>,
    /// The refusal of the last ECAD command, as its type. A command's error crosses the canvas's
    /// session as text (`EngineError`), so the typed refusal travels beside it here, for
    /// [`crate::commands::take_refusal`] to read back. Every ECAD command clears it when it starts
    /// ([`crate::commands::clear_refusal`]), so it only ever holds the refusal of the command that
    /// ran last.
    pub(crate) last_refusal: Option<ecad_electrical::CmdError>,
    /// What OOPS may bring back on each page document ([`crate::translate::oops`]).
    oops: crate::translate::oops::Records,
    /// The merge last prepared (its states and scope), kept while nothing it read changes
    pub(crate) merge_cache: Option<Arc<crate::history::merging::Prepared>>,
    /// Every derived view, updated by the one commit pipeline.
    pub(crate) derived: ecad_electrical::views::Views,
    /// The builds of the Checks list and the report models off the thread.
    pub warm: crate::warm::Warm,
    /// The file side: where the project is saved and what opening reported.
    pub storage: parts::Storage,
    /// What this session shows (never in the ledger or the file).
    pub display: parts::Display,
    /// The change log and the counts that say what could differ.
    pub counts: parts::Counts,
    /// The active page's frame as last drawn.
    pub frame: parts::FrameCache,
    /// What is read from the log as it grows.
    pub(crate) indexes: parts::Indexes,
    /// This session's prompt defaults.
    pub defaults: parts::Defaults,
    /// What a command asks of the desktop app, and its answers.
    pub asks: parts::AppAsks,
    /// Who is calling, and what the call may record.
    pub caller: parts::Caller,
}

/// The derived views of `doc`, built with this engine's inputs.
pub(crate) fn views_for(doc: &Document) -> ecad_electrical::views::Views {
    let mut views = engine_views();
    views.rebuild(doc);
    views
}

/// The derived views with this engine's inputs, none built yet: for [`Views::detached`] where no
/// project is at hand.
///
/// [`Views::detached`]: ecad_electrical::views::Views::detached
pub fn engine_views() -> ecad_electrical::views::Views {
    ecad_electrical::views::Views::new(ecad_electrical::views::EngineInputs {
        look: Arc::new(crate::styles::draw::LOOK),
        registry: &ecad_drawing_style::REGISTRY,
        lost_images: Arc::default(),
    })
}

/// A new project's first page: titled and numbered `1`.
fn first_page() -> Result<Page, ecad_model::naming::text::TextError> {
    let mut p = Page::titled("1")?;
    p.number = ecad_model::PageNo::parse("1");
    Ok(p)
}

/// What this program records about itself in a file header and a writer lock.
pub fn writer() -> String {
    format!("ecad {}", env!("CARGO_PKG_VERSION"))
}

/// A project's name from its file path: the file name without `.ecadproj`.
fn file_stem(path: &str) -> String {
    std::path::Path::new(path).file_stem().map_or_else(|| path.to_string(), |s| s.to_string_lossy().into_owned())
}

/// Milliseconds since the epoch (`None` for a clock set before it): the wall clock the engine
/// stamps branches and revisions with, and the app's default host reads until the program
/// installs its own.
pub fn now_ms() -> Option<u64> {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok().map(|d| d.as_millis() as u64)
}

/// A seed for IDs that differs for every call: a per-process counter mixed with the clock and,
/// the process id. Two projects created in the same millisecond still get different ID streams.
pub fn session_seed() -> u64 {
    static CALLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let pid = u64::from(std::process::id());
    // SplitMix64 finaliser over the combined inputs, so nearby values give unrelated seeds.
    let mut z = now_ms().unwrap_or(0x5EED) ^ pid.rotate_left(40) ^ n.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// The reserved layer of cable drawings (slash texts, fan views, references; plots), in the drawing's ink like a symbol.
fn cables_layer() -> CLayer {
    CLayer::new(crate::cables::views::LAYER)
}

/// One computed part of a cable's drawing as an entity on the reserved layer:
/// a line for two points, else a polyline; an arc; a text. Trunk and spine carry the cable
/// lineweight, the trunk and what a slash is drawn on by the cable's line type; bends, tails and
/// frames the wire lineweight, text the layer's. A text takes its height and style from `draw`: a
/// reference end's text is a reference and its description a reference caption, every other one
/// cable text.
pub(crate) fn part_entity(draw: &crate::styles::draw::DrawStyles, part: &ecad_electrical::cables::layout::Part, handle: Handle) -> Entity {
    use ecad_electrical::cables::layout::{Role, Shape, Weight};
    use ecad_model::look::TextKind;
    let text_kind = match part.role {
        Role::ReferenceText => TextKind::Reference,
        Role::ReferenceDescription => TextKind::ContinuationCaption,
        Role::LengthBeside => TextKind::CableLength,
        _ => TextKind::CableText,
    };
    use ecad_model::Primitive;
    let kind = match &part.shape {
        Shape::Path { points, closed: false } if points.len() == 2 => match points.as_slice() {
            [a, b] => kind_for_primitive(&Primitive::Line { a: *a, b: *b }),
            _ => kind_for_primitive(&Primitive::Polyline { vertices: points.clone(), closed: false, bulges: ecad_model::Bulges::STRAIGHT }),
        },
        Shape::Path { points, closed } => {
            kind_for_primitive(&Primitive::Polyline { vertices: points.clone(), closed: *closed, bulges: ecad_model::Bulges::STRAIGHT })
        }
        Shape::Arc { center, radius, start, end } => {
            kind_for_primitive(&Primitive::Arc { center: *center, radius: *radius, start: *start, end: *end })
        }
        Shape::Text { at, rotation, value } => kind_for_primitive(&Primitive::Text {
            at: *at,
            height: draw.style(text_kind).height,
            rotation: ecad_model::geometry::units::Radians(*rotation),
            value: value.clone(),
            halign: Default::default(),
            valign: Default::default(),
            width: None,
        }),
    };
    let lineweight = match part.weight {
        Weight::Cable => Lineweight::Mm100(draw.cable_weight),
        Weight::Wire => Lineweight::Mm100(ecad_electrical::cables::words::WIRE_WEIGHT),
        Weight::Text => Lineweight::ByLayer,
    };
    let color = part.color.map_or(ecad_canvas::doc::color::Color::ByLayer, ecad_canvas::doc::color::Color::Index);
    let mut e = Entity { handle, common: Common { layer: crate::cables::views::LAYER.into(), lineweight, color, ..Common::default() }, kind };
    if matches!(part.role, Role::Trunk | Role::SlashReach) {
        e.common.linetype = draw.cable_linetype.into();
    }
    if matches!(part.shape, Shape::Text { .. }) {
        draw.apply(&mut e, text_kind);
    }
    e
}

/// One part of a device cross-reference as an entity on the tags layer: a text, or a
/// line (the table's bar at the wire lineweight).
/// A text part is drawn in its kind's text style (font, weight, colour), as every
/// other derived text is.
pub(crate) fn device_reference_entity(
    draw: &crate::styles::draw::DrawStyles, part: &ecad_electrical::references::devices::table::Part, handle: Handle,
) -> Entity {
    let mut e = match &part.shape {
        ecad_electrical::references::devices::table::Shape::Text { kind, at, value, height, halign, valign, rotation } => {
            let mut e = crate::devices::draw::text_entity_with(
                value,
                *at,
                *height,
                crate::references::draw::devices::engine_halign(*halign),
                crate::references::draw::devices::engine_valign(*valign),
                handle,
                ecad_electrical::devices::TAG_LAYER,
            );
            // A continuation's reference reads along its wire; every other part
            // keeps 0, so its entity is unchanged.
            if let EntityKind::Text(t) = &mut e.kind {
                t.rotation = *rotation;
            }
            draw.apply(&mut e, *kind);
            e
        }
        ecad_electrical::references::devices::table::Shape::Line(a, b) => Entity {
            handle,
            common: Common { layer: ecad_electrical::devices::TAG_LAYER.into(), ..Common::default() },
            kind: kind_for_primitive(&ecad_model::Primitive::Line { a: *a, b: *b }),
        },
    };
    if part.bar {
        e.common.lineweight = Lineweight::Mm100(ecad_electrical::cables::words::WIRE_WEIGHT);
    }
    if let Some(aci) = part.aci {
        e.common.color = ecad_canvas::doc::color::Color::Index(aci);
    } else if part.place && !matches!(e.common.color, ecad_canvas::doc::color::Color::True(_)) {
        // A colour of the text's own style, set above, comes first.
        e.common.color = ecad_canvas::doc::color::Color::True(crate::cables::draw::rgb(draw.sheet.color(ecad_model::palette::Meaning::Place)));
    }
    e
}

/// One piece of a jumper bar on the jumper bar layer: a dashed segment of its line, or a dot.
pub(crate) fn jumper_bar_entity(part: &ecad_electrical::terminal_strips::jumper_bars::JumperBarPart, handle: Handle) -> Entity {
    let (kind, linetype) = match part.dot {
        Some(radius) => (dot_kind(part.a, radius), "Continuous"),
        None => (kind_for_primitive(&ecad_model::Primitive::Line { a: part.a, b: part.b }), ecad_electrical::locations::LINETYPE),
    };
    Entity {
        handle,
        common: Common {
            layer: ecad_electrical::terminal_strips::jumper_bars::LAYER.into(),
            linetype: linetype.into(),
            ltscale: ecad_electrical::terminal_strips::jumper_bars::DASH_SCALE,
            lineweight: Lineweight::Mm100(ecad_electrical::cables::words::WIRE_WEIGHT),
            ..Common::default()
        },
        kind,
    }
}

/// A dash of a symbol link: a line in the wire weight on the link layer, in ink.
pub(crate) fn symbol_link_entity(part: &ecad_electrical::devices::commands::symbol_links::LinkDash, handle: Handle) -> Entity {
    Entity {
        handle,
        common: Common {
            layer: ecad_electrical::devices::commands::symbol_links::LAYER.into(),
            lineweight: Lineweight::Mm100(ecad_electrical::cables::words::WIRE_WEIGHT),
            ..Common::default()
        },
        kind: kind_for_primitive(&ecad_model::Primitive::Line { a: part.a, b: part.b }),
    }
}

/// [`base_drawing`] for a page of `doc`, with the steps of its symbols in its unit.
pub(crate) fn page_base(doc: &ecad_model::Document) -> Drawing {
    let mut d = base_drawing();
    let step = ecad_electrical::symbols::symbol_step(doc);
    d.header.set("SNAPUNIT", ecad_canvas::doc::HVal::Point(ecad_canvas::geom::Vec3::new(step, step, 0.0)));
    d
}

/// An empty document, for what is drawn and shown with no project at hand: it is read by the program's own libraries.
pub fn no_project() -> &'static Document {
    static EMPTY: std::sync::LazyLock<Document> = std::sync::LazyLock::new(Document::default);
    &EMPTY
}

pub(crate) fn base_drawing() -> Drawing {
    let mut d = Drawing::new_metric();
    if d.layer(MARKER_LAYER).is_none() {
        let mut l = CLayer::new(MARKER_LAYER);
        l.plot = false;
        l.color = ecad_canvas::doc::color::Color::Index(8);
        d.layers.push(l);
    }
    // The starter symbols' terminals lie on a 5 mm grid (`ecad.symbol-grid`): snap follows it, and the page's grid, with no
    // spacing of its own, follows the snap.
    let step = ecad_electrical::symbols::SYMBOL_GRID_MM;
    d.header.set("SNAPUNIT", ecad_canvas::doc::HVal::Point(ecad_canvas::geom::Vec3::new(step, step, 0.0)));
    d.header.set("GRIDUNIT", ecad_canvas::doc::HVal::Point(ecad_canvas::geom::Vec3::ZERO));
    // An ECAD page has no user coordinate system to show: no UCS icon (UCSICON off).
    d.header.set("UCSICON", ecad_canvas::doc::HVal::Int(0));
    d
}

/// What the name of a contact table's group starts with, after [`ECAD_PREFIX`]; the head's representation follows.
pub(crate) const TABLE_GROUP: &str = "table";
/// The same of a PLC node's overview; its representation follows.
pub(crate) const OVERVIEW_GROUP: &str = "overview";
/// The same of a symbol, a line or a busbar of a single-line page; its representation follows.
pub(crate) const SINGLE_LINE_GROUP: &str = "singleline";

/// The derived parts of what is on single-line page `page`, by what they belong to.
pub(crate) fn single_line_parts(doc: &Document, page: PageId) -> BTreeMap<RepresentationId, Vec<ecad_electrical::references::devices::table::Part>> {
    let mut out: BTreeMap<RepresentationId, Vec<_>> = BTreeMap::new();
    for part in ecad_electrical::single_line::draw::parts_on_page(doc, page, &crate::styles::draw::LOOK) {
        out.entry(part.rep).or_default().push(part);
    }
    out
}

/// The most pages whose texts the Checks list looks at in one frame of the window.
const TEXT_PAGES_AT_ONCE: usize = 4;

/// The label an unavailable page shows instead of its drawing.
pub const PLACEHOLDER_TEXT: &str =
    "PAGE UNAVAILABLE: its drawing could not be rebuilt. The project is intact and can be saved. Close this page and reopen it.";
/// Appended to an unavailable page's title.
pub const UNAVAILABLE_SUFFIX: &str = " [unavailable]";

/// The drawing an unavailable page shows: one label, not editable (every change is refused).
fn placeholder_drawing() -> Drawing {
    let mut d = base_drawing();
    let handle = d.new_handle();
    // The built-in `Free` text style; the page could not be read.
    let free = ecad_drawing_style::text::text_style(&ecad_model::Document::default(), ecad_model::look::TextKind::Free);
    let text = Text {
        insert: ecad_canvas::geom::Vec3::new(0.0, 0.0, 0.0),
        align_pt: None,
        height: free.height,
        value: PLACEHOLDER_TEXT.into(),
        rotation: 0.0,
        width_factor: 1.0,
        oblique: 0.0,
        style: free.style_name.into(),
        halign: Default::default(),
        valign: Default::default(),
        backwards: false,
        upside_down: false,
    };
    let mut store = EntityStore::new();
    store.push(Entity { handle, common: Common { layer: "0".into(), ..Common::default() }, kind: EntityKind::Text(text) });
    d.model = store;
    d
}

/// Project one page of `doc` onto `base` (a drawing whose tables and header are kept), reusing
/// handles from `prev` for objects that are still there, in the colours of the paper sheet. Its images and the pictures
/// from 3D of its panel show from the files `base` holds ([`Project::images_for`]). Pages
/// drawn from the report models use `reports` ([`crate::pages::generated::parts_of`]).
///
/// # Errors
/// An item that cannot be drawn (missing layer or definition).
pub fn project_page(
    doc: &Document, page: PageId, base: &Drawing, prev: &HandleMap, reports: Option<&ReportPages>,
) -> Result<(Drawing, HandleMap), ProjectError> {
    project_page_with(doc, page, base, prev, &BTreeSet::new(), 0.0, reports, &ecad_model::palette::sheet::PAPER)
}

/// [`project_page`] with cable views: each cable in `fan` whose fan can be drawn on
/// the page is shown as its fan ([`crate::cables::views::fan_on_page`], with tolerance `tol`) on layer
/// [`crate::cables::views::LAYER`] instead of its member routes and slashes. Everything else is projected
/// exactly as by [`project_page`], in the colours of sheet `colours` (paper or dark). Both draw
/// each cable reference's derived text on that layer too
/// ([`ecad_electrical::references::cables::markers_on_page`]).
///
/// # Errors
/// As [`project_page`].
#[allow(clippy::too_many_arguments)]
pub fn project_page_with(
    doc: &Document, page: PageId, base: &Drawing, prev: &HandleMap, fan: &BTreeSet<CableId>, tol: f64, reports: Option<&ReportPages>,
    colours: &'static ecad_model::palette::Sheet,
) -> Result<(Drawing, HandleMap), ProjectError> {
    project_page_framed(doc, page, base, prev, fan, tol, &crate::pages::generated::parts_of(doc, page, reports), Extras::default(), reports, colours)
}

/// [`project_page_with`] with the sheet frame's parts already worked out (the project keeps them
/// between edits that do not change them).
///
/// # Errors
/// As [`project_page`].
#[allow(clippy::too_many_arguments)]
pub(crate) fn project_page_framed(
    doc: &Document, page: PageId, base: &Drawing, prev: &HandleMap, fan: &BTreeSet<CableId>, tol: f64, frame: &[crate::pages::frame::Part],
    extras: Extras, reports: Option<&ReportPages>, colours: &'static ecad_model::palette::Sheet,
) -> Result<(Drawing, HandleMap), ProjectError> {
    let plc = reports.map(|o| &o.rows.plc);
    project_page_kept(doc, page, base, prev, fan, tol, frame, extras, reports, plc, colours)
}

/// [`project_page_with`] as the page window shows it: with Show Hidden Text, the project's pending
/// flag (the frame's Rev box and the cover show the pending marker as the project draws them) and
/// only sheet `sheet` of a generated page ([`crate::pages::generated::shown_parts`]).
///
/// # Errors
/// As [`project_page`].
#[allow(clippy::too_many_arguments)]
pub fn project_page_pending(
    doc: &Document, page: PageId, base: &Drawing, prev: &HandleMap, fan: &BTreeSet<CableId>, tol: f64, extras: Extras, when: AsOf, sheet: usize,
    reports: Option<&ReportPages>, colours: &'static ecad_model::palette::Sheet,
) -> Result<(Drawing, HandleMap), ProjectError> {
    let frame = crate::pages::generated::shown_parts(doc, page, reports, when, sheet);
    // The PLC addresses are read from `doc` itself: `reports` may be of an earlier state of it, as the window's were.
    project_page_kept(doc, page, base, prev, fan, tol, &frame, extras, reports, None, colours)
}

/// The part of a T that is its dot.
const TEE_DOT: u8 = 0;
/// The part of a line's end that is the dot where it parts from a line it runs along.
const PARTED_DOT: u8 = 1;
/// The first part number of a T's strokes, after its dot.
const TEE_STROKE: u8 = 8;
/// The part of a T that covers the last piece of a line that turns there.
const TEE_COVER: u8 = 10;
/// How wide the cover is: wider than the widest wire.
const TEE_COVER_MM: f64 = 1.2;
/// How far from the T the cover starts: so little that no end of the line shows beside the line it lands on, drawn thin or in
/// its weight.
const TEE_COVER_FROM_MM: f64 = 0.08;

/// [`project_page_framed`] with Show Hidden Text (see [`project_page_pending`]), the report models a panel layout page's
/// BOM refs and cable entries read, and the PLC model its channels' addresses read (none: worked out here).
///
/// # Errors
/// As [`project_page`].
#[allow(clippy::too_many_arguments)]
pub(crate) fn project_page_kept(
    doc: &Document, page: PageId, base: &Drawing, prev: &HandleMap, fan: &BTreeSet<CableId>, tol: f64, frame: &[crate::pages::frame::Part],
    extras: Extras, kept: Option<&ReportPages>, plc: Option<&ecad_electrical::plc::kept::Plc>, colours: &'static ecad_model::palette::Sheet,
) -> Result<(Drawing, HandleMap), ProjectError> {
    let mut d = base.clone();
    crate::locations::draw::add_linetype(doc, &mut d);
    for l in doc.layers().values() {
        if d.layer(&l.name).is_none() {
            // A box or an outline drawn by two corners stays upright when a grip of it is dragged.
            let keeps_rectangles = l.name.as_str() == ecad_electrical::locations::LAYER;
            d.layers.push(CLayer { keeps_rectangles, ..CLayer::new(&l.name) });
        }
    }
    if d.layer(MARKER_LAYER).is_none() {
        let mut l = CLayer::new(MARKER_LAYER);
        l.plot = false;
        d.layers.push(l);
    }
    if d.layer(crate::cables::views::LAYER).is_none() {
        d.layers.push(cables_layer());
    }
    if d.layer(ecad_electrical::devices::TAG_LAYER).is_none() {
        d.layers.push(CLayer::new(ecad_electrical::devices::TAG_LAYER));
    }
    if d.layer(ecad_electrical::wires::LABEL_LAYER).is_none() {
        let mut l = CLayer::new(ecad_electrical::wires::LABEL_LAYER);
        l.color = ecad_canvas::doc::color::Color::Index(ecad_electrical::wires::LABEL_ACI);
        d.layers.push(l);
    }
    if d.layer(ecad_electrical::pages::frames::LAYER).is_none() {
        d.layers.push(crate::pages::frame::layer());
    }
    crate::locations::draw::add_linetype(no_project(), &mut d);
    if d.layer(ecad_electrical::terminal_strips::jumper_bars::LAYER).is_none() {
        d.layers.push(CLayer::new(ecad_electrical::terminal_strips::jumper_bars::LAYER));
    }
    if d.layer(ecad_electrical::devices::commands::symbol_links::LAYER).is_none() {
        d.layers.push(CLayer::new(ecad_electrical::devices::commands::symbol_links::LAYER));
    }
    for name in [
        ecad_electrical::pages::generated::LAYER,
        ecad_electrical::terminal_strips::pages::PE_LAYER,
        ecad_electrical::terminal_strips::pages::PE_SECOND_LAYER,
    ] {
        if d.layer(name).is_none() {
            let mut l = CLayer::new(name);
            l.locked = true;
            d.layers.push(l);
        }
    }
    if d.layer(crate::panel::draw::LAYER).is_none() {
        d.layers.push(crate::panel::draw::layer());
        d.layers.push(ecad_canvas::doc::Layer::new(crate::panel::draw::LABEL_LAYER));
    }
    if d.layer(crate::underlay::draw::LAYER).is_none() {
        d.layers.push(crate::underlay::draw::layer());
    }
    for h in prev.handles() {
        d.bump_handseed(h);
    }
    // Blocks for the definitions shown on this page.
    let used: BTreeMap<String, ecad_model::ItemId> = doc
        .items_on(page)
        .filter_map(|(id, i)| match &i.kind {
            ItemKind::Symbol(s) => Some((format!("{ECAD_PREFIX}{}", doc.picture_key(id, s.definition)), id)),
            ItemKind::Primitive(_) => None,
        })
        .collect();
    d.blocks.retain(|name, _| !name.starts_with(ECAD_PREFIX) || used.contains_key(name));
    let lines = Lineweight::Mm100(ecad_electrical::defaults::lines::symbol_lines(doc));
    for (name, item) in used {
        // A kept block is as its symbol is; only the weight of its lines can have changed.
        if d.blocks.get(&name).is_some_and(|b| b.entities.iter().find(|e| e.common.layer == "0").is_none_or(|e| e.common.lineweight == lines)) {
            continue;
        }
        let def = doc.drawn_symbol(item).ok_or_else(|| format!("the symbol of item {item} is missing")).map_err(ProjectError::refused)?;
        let mut b = Block::new(&name);
        for g in ecad_electrical::symbols::catalogue::on_page(def) {
            let h = d.new_handle();
            let common = Common { layer: "0".into(), color: ecad_canvas::doc::color::Color::ByBlock, lineweight: lines, ..Common::default() };
            b.entities.push(Entity { handle: h, common, kind: kind_for_primitive(g) });
        }
        for t in &def.connection_points {
            let h = d.new_handle();
            b.entities.push(marker_entity(t.at, h));
        }
        d.blocks.insert(name, Arc::new(b));
    }
    // The wires the page's lines stand for: each net is read once for everything drawn here.
    let lines = ecad_electrical::wires::routes::LineWires::new(doc);
    let (fans, mut hidden) =
        ecad_electrical::cables::layout::cables_drawn(doc, &lines, page, fan, tol, &crate::cables::draw::font_width, &crate::styles::draw::LOOK);
    // A revision cloud is shown with its triangle.
    hidden.extend(ecad_electrical::releases::clouds::hidden(doc, page, &frame.iter().filter_map(|p| p.cloud).collect()));
    // A twisted pair's lines, drawn bent across each other (their stored routes stay as they are).
    let bent: BTreeMap<ecad_model::ItemId, &Vec<ecad_model::Pt>> = fans.values().flat_map(|f| f.bent.iter().map(|(i, p)| (*i, p))).collect();
    // A single-line page's lines, drawn to where the symbols and busbars they end on are now.
    let followed: BTreeMap<ecad_model::ItemId, Vec<ecad_model::Pt>> =
        ecad_electrical::single_line::lines_on(doc, page).map(|l| (l.item, l.path)).collect();
    let busbars: BTreeSet<ecad_model::ItemId> = ecad_electrical::single_line::busbars_on(doc, page).map(|b| b.item).collect();
    let mut map = HandleMap::sized_as(prev);
    let mut ents: Vec<Entity> = Vec::new();
    // What lies under everything drafted on the page, in drawing order whatever the handles: a device's blank area hides
    // only what is behind the device.
    let mut under: Vec<Arc<Entity>> = Vec::new();
    let draw = crate::styles::draw::DrawStyles::new(doc, colours);
    // A background drawing: from its read copy, under everything else on the page.
    let underlay = crate::underlay::draw::parts_on_page(doc, page);
    if !underlay.is_empty() {
        crate::underlay::draw::add_linetype(&mut d);
    }
    for part in &underlay {
        let of = crate::panel::draw::PanelObject::Underlay(part.of);
        let h = prev.panel(of, map.panel_parts(of).len()).unwrap_or_else(|| d.new_handle());
        under.push(Arc::new(crate::underlay::draw::entity(&draw.lines, part, h, colours)));
        map.add_panel(of, &[h]);
    }
    for (id, item) in doc.items_on(page).filter(|(id, _)| !hidden.contains(id)) {
        let h = prev.item(id).unwrap_or_else(|| d.new_handle());
        let mut e = entity_for(doc, Some(id), item, h).ok_or_else(|| format!("item {id} cannot be drawn")).map_err(ProjectError::refused)?;
        if let Some(path) = bent.get(&id) {
            e.kind = piece_kind((*path).clone());
        } else if let Some(path) = followed.get(&id) {
            e.kind = piece_kind(path.clone());
        } else if busbars.contains(&id) {
            e.common.lineweight = Lineweight::Mm100(ecad_electrical::single_line::draw::BUSBAR_WEIGHT);
        }
        ents.push(e);
        map.insert_item(id, h);
    }
    // The project's wire types, read once for every wire of the page.
    let draws = ecad_electrical::styles::wire::WireDraws::new(doc);
    // Wire routes in their wire type's line type and weight, before the dashes of a second colour, which take the weight.
    crate::wires::draw::style_routes(doc, &lines, page, &draws, &mut ents, |i| map.item(i));
    // Wires and cores in their colours, those of several colours with dashes (wires.rs).
    crate::wires::draw::colour_routes(doc, &lines, page, &mut d, &mut ents, &mut map, prev, colours, &draws);
    // Cable slashes in the project's line for a cable.
    crate::cables::draw::style_slashes(doc, page, &mut ents, |i| map.item(i));
    // Location box outlines in their location style.
    crate::locations::draw::style_boxes(doc, page, &mut ents, |i| map.item(i), colours);
    // A core line under a twist mark is drawn broken across the mark, which draws the crossing: the line keeps its
    // first piece, and each further piece is drawn as a copy of it (its colour and line type). Never stored.
    for (item, pieces) in ecad_electrical::cables::cable_marks::breaks(doc, page) {
        let Some(h) = map.item(item) else { continue };
        let Some(at) = ents.iter().position(|e| e.handle == h) else { continue };
        let mut pieces = pieces.into_iter();
        let Some(e) = ents.get_mut(at) else { continue };
        let template = e.clone();
        e.kind = piece_kind(pieces.next().unwrap_or_default());
        for (n, p) in (1_u32..).zip(pieces) {
            let mut more = template.clone();
            more.handle = prev.piece(item, n).unwrap_or_else(|| d.new_handle());
            more.kind = piece_kind(p);
            map.insert_piece(item, n, more.handle);
            ents.push(more);
        }
    }
    let mut groups = Vec::new();
    for (rid, r) in doc.representations_on(page).filter(|(_, r)| matches!(r.form, Form::Drawn | Form::CableEnd { .. })) {
        let mut members: Vec<Handle> = r.items.iter().filter_map(|i| map.item(*i)).collect();
        for (t, at) in &r.connection_points {
            let h = prev.marker(rid, *t).unwrap_or_else(|| d.new_handle());
            ents.push(marker_entity(*at, h));
            map.insert_marker(rid, *t, h);
            members.push(h);
        }
        if matches!(r.subject, Subject::Device(_)) && members.len() > 1 {
            groups.push(Group { name: format!("{ECAD_PREFIX}{:032x}", rid.0), description: String::new(), selectable: true, members });
        }
    }
    // The project's text styles, for every derived text of the page.
    for (k, f) in &fans {
        map.quiet.extend(f.quiet.iter().copied());
        for (i, part) in f.parts.iter().enumerate() {
            // A reference end's text (its live text) is mapped to its
            // reference, so hover, Go to Reference and erasing it act on the reference.
            if part.role == ecad_electrical::cables::layout::Role::ReferenceText
                && let Some(r) = part.reference
            {
                let h = prev.ref_text(r).unwrap_or_else(|| d.new_handle());
                ents.push(part_entity(&draw, part, h));
                map.insert_ref_text(r, h);
                continue;
            }
            let index = u32::try_from(i).map_err(|_| "a cable drawing has too many parts").map_err(ProjectError::refused)?;
            let h = prev.fan(*k, index).unwrap_or_else(|| d.new_handle());
            ents.push(part_entity(&draw, part, h));
            map.insert_part(*k, index, h, f.is_fan(), part.core, part.reference);
            if part.role == ecad_electrical::cables::layout::Role::LengthBeside {
                map.insert_length(*k, h);
            }
        }
    }
    // Device tags and terminal labels: derived on every draw, never stored, in the
    // project's text styles.
    crate::styles::draw::install_draw(&mut d, &draw);
    if extras.hidden_text {
        crate::styles::draw::add_hidden_layer(&mut d);
    }
    // The symbols that show a connection point label: a level of a terminal block among them needs no level tick.
    let mut labelled: BTreeSet<RepresentationId> = BTreeSet::new();
    let references = crate::references::draw::devices::parts_on_page(doc, page);
    let texts = ecad_electrical::devices::texts::texts_beside(doc, page, plc, &references, &crate::styles::draw::LOOK);
    for t in &texts {
        if t.shown && matches!(t.text.of, ecad_electrical::devices::texts::TextOf::ConnectionPoint(_)) {
            labelled.insert(t.text.rep);
        }
        if !t.shown && !extras.hidden_text {
            continue;
        }
        // An object's own text style in a font of its own.
        if let Some(f) = t.text.own.as_ref().and_then(|o| o.family.as_deref()) {
            crate::styles::draw::install_family(&mut d, doc, f);
        }
        let h = prev.tag_text(t.text.rep, t.text.of).unwrap_or_else(|| d.new_handle());
        let mut e = crate::devices::draw::text_entity(&draw, &t.text, h);
        if !t.shown {
            crate::styles::draw::dim_hidden(&mut e);
        }
        ents.push(e);
        map.insert_tag_text(t.text.rep, t.text.of, h);
    }
    // Device cross-references: texts under contacts and tables under heads, derived
    // on every draw of the page, never stored.
    // A head's contact table is one object: its parts are one selectable group, so a click picks the whole table and
    // a drag moves it (`translate`).
    let mut tables: BTreeMap<RepresentationId, Vec<Handle>> = BTreeMap::new();
    for part in &references {
        let h = prev.reference(part.rep, part.index).unwrap_or_else(|| d.new_handle());
        ents.push(device_reference_entity(&draw, part, h));
        map.insert_device_reference(part.rep, part.index, h);
        if ecad_electrical::references::devices::classify::shows_contact_table(doc, part.rep) {
            tables.entry(part.rep).or_default().push(h);
        }
    }
    for (rid, members) in tables.into_iter().filter(|(_, m)| m.len() > 1) {
        groups.push(Group { name: format!("{ECAD_PREFIX}{TABLE_GROUP}{:032x}", rid.0), description: String::new(), selectable: true, members });
    }
    // PLC slot frames: derived on every draw, never stored; mapped like the device reference parts.
    for part in crate::plc::draw::slot::parts_on_page(doc, page) {
        let h = prev.reference(part.rep, part.index).unwrap_or_else(|| d.new_handle());
        ents.push(device_reference_entity(&draw, &part, h));
        map.insert_device_reference(part.rep, part.index, h);
    }
    // The overviews of PLC nodes: derived the same way, each one object with its point, so a click picks the whole of it
    // and a drag moves it.
    for o in ecad_electrical::plc::drawn_overview::on_page(doc, page) {
        let mut members: Vec<Handle> = map.item(o.item).into_iter().collect();
        for (i, part) in (0u32..).zip(crate::plc::draw::sheets::node_overview(doc, &draw, page, o.node, o.at)) {
            let h = prev.reference(o.rep, i).unwrap_or_else(|| d.new_handle());
            ents.push(crate::pages::frame::entity(&part, h));
            map.insert_device_reference(o.rep, i, h);
            members.push(h);
        }
        groups.push(Group { name: format!("{ECAD_PREFIX}{OVERVIEW_GROUP}{:032x}", o.rep.0), description: String::new(), selectable: true, members });
    }
    // What is on a single-line page: the texts and marks of each symbol, line and busbar are derived the same way and are one
    // object with it.
    for (rid, parts) in &single_line_parts(doc, page) {
        let item = doc.representations().get(rid).and_then(|r| r.items.first()).and_then(|i| map.item(*i));
        let mut members: Vec<Handle> = item.into_iter().collect();
        for part in parts {
            let h = prev.reference(part.rep, part.index).unwrap_or_else(|| d.new_handle());
            ents.push(device_reference_entity(&draw, part, h));
            map.insert_device_reference(part.rep, part.index, h);
            members.push(h);
        }
        groups.push(Group { name: format!("{ECAD_PREFIX}{SINGLE_LINE_GROUP}{:032x}", rid.0), description: String::new(), selectable: true, members });
    }
    // Level ticks of terminal block levels whose label is hidden: derived the same way.
    for part in ecad_electrical::terminal_strips::level_ticks::level_ticks(doc, page, &labelled) {
        let h = prev.reference(part.rep, part.index).unwrap_or_else(|| d.new_handle());
        ents.push(device_reference_entity(&draw, &part, h));
        map.insert_device_reference(part.rep, part.index, h);
    }
    // The cross on each connection point marked not used, derived the same way.
    for part in ecad_electrical::devices::commands::point_not_used::crosses_on_page(doc, page) {
        let h = prev.reference(part.rep, part.index).unwrap_or_else(|| d.new_handle());
        ents.push(device_reference_entity(&draw, &part, h));
        map.insert_device_reference(part.rep, part.index, h);
    }
    // The headings over groups of connection points, derived the same way.
    let headings = ecad_electrical::devices::commands::point_heading::headings_on_page(doc, page, &texts, &crate::styles::draw::LOOK);
    for part in &headings {
        let h = prev.reference(part.rep, part.index).unwrap_or_else(|| d.new_handle());
        ents.push(device_reference_entity(&draw, part, h));
        map.insert_device_reference(part.rep, part.index, h);
    }
    // Jumper bar lines: derived on every draw, never stored.
    let mut seen: BTreeMap<(DeviceId, u32), u32> = BTreeMap::new();
    for part in ecad_electrical::terminal_strips::jumper_bars::parts_on_page(doc, page) {
        let i = seen.entry((part.strip, part.n)).or_default();
        let h = prev.jumper_bar(part.strip, part.n, *i).unwrap_or_else(|| d.new_handle());
        ents.push(jumper_bar_entity(&part, h));
        map.insert_jumper_bar(part.strip, part.n, *i, h);
        *i += 1;
    }
    // Symbol links: the dashed line between a device's linked symbols, derived on every draw, never stored.
    let mut seen: BTreeMap<(DeviceId, u32), u32> = BTreeMap::new();
    for part in ecad_electrical::devices::commands::symbol_links::parts_on_page(doc, page) {
        let i = seen.entry((part.device, part.group)).or_default();
        let h = prev.symbol_link(part.device, part.group, *i).unwrap_or_else(|| d.new_handle());
        ents.push(symbol_link_entity(&part, h));
        map.insert_symbol_link(part.device, part.group, *i, h);
        *i += 1;
    }
    // A panel layout page: drawn from its records on every draw, never stored.
    // A label is one object: its parts are one selectable group, so a click picks the whole of it and a drag moves it
    // (`translate`). So is every device and panel item, with the blank area under it: a click takes the whole of it.
    let views = crate::panel::views::Views::of(doc, page, &d.picture_files);
    let drawn = crate::panel::draw::drawn_on_page(doc, page, &draw, &views, kept.map(|o| &o.rows));
    let parts: Vec<&crate::panel::draw::PanelPart> = drawn.iter().collect();
    under.reserve(parts.len());
    // One object's parts follow each other, so its handles are looked up once for them all.
    for run in parts.chunk_by(|a, b| a.of == b.of) {
        let Some(of) = run.first().map(|p| p.of) else { continue };
        let first = map.panel_parts(of).len();
        let before = prev.panel_parts(of).get(first..).unwrap_or(&[]);
        let handles: Vec<Handle> = (0..run.len()).map(|i| before.get(i).copied().unwrap_or_else(|| d.new_handle())).collect();
        crate::panel::draw::entities(&draw, run, &handles, &base.model, colours, &mut under);
        map.add_panel(of, &handles);
    }
    let (labels, others): (Vec<_>, Vec<_>) =
        map.panel_objects().filter(|(_, m)| m.len() > 1).partition(|(of, _)| matches!(of, crate::panel::draw::PanelObject::Label(_)));
    let mut covering: Vec<(String, &[Handle])> =
        others.into_iter().filter_map(|(of, m)| Some((crate::panel::draw::group_name(doc, of)?, m))).collect();
    covering.sort();
    for (name, members) in covering {
        groups.push(Group { name: format!("{ECAD_PREFIX}{name}"), description: String::new(), selectable: true, members: members.to_vec() });
    }
    for (n, (_, members)) in labels.into_iter().enumerate() {
        groups.push(Group { name: format!("{ECAD_PREFIX}label{n}"), description: String::new(), selectable: true, members: members.to_vec() });
    }
    // T's: where a route ends on another route, derived on every draw of the page, never stored; in the T route's own
    // colour, layer and weight. A route hidden by a fan view draws none. A T is a dot, or in a project that draws angles
    // the strokes that say which way its wires run, with the line's last piece left out.
    // What is drawn just above one other entity, which it hides: an inline label's parts, the cover of a T.
    let mut above: Vec<(Handle, Vec<Handle>)> = Vec::new();
    let strokes = ecad_electrical::wires::tee_marks::strokes_on_page(doc, page);
    let dot = ecad_electrical::defaults::wires::dot_radius(doc);
    for (r, end, at) in ecad_electrical::wires::routes::tees_on_page(doc, page) {
        let Some((_, item, _)) = ecad_electrical::wires::routes::route_item(doc, r) else { continue };
        if hidden.contains(&item) {
            continue;
        }
        let common = map
            .item(item)
            .and_then(|h| ents.iter().find(|e| e.handle == h))
            .map(|e| Common { linetype: "Continuous".into(), ..e.common.clone() })
            .unwrap_or_default();
        let turns: Vec<_> = strokes.iter().filter(|s| (s.route, s.end) == (r, end)).collect();
        if let Some(from) = turns.first().map(|s| s.from) {
            // The line, or the piece of a broken one, that has the T's end.
            let drawn = map.item(item).into_iter().chain((1..).map_while(|n| map.piece(item, n)));
            let line = drawn.into_iter().find(|h| ents.iter().any(|e| e.handle == *h && line_end(&e.kind, at).is_some()));
            if extras.finished {
                if let Some(e) = line.and_then(|h| ents.iter_mut().find(|e| e.handle == h)) {
                    end_line_at(&mut e.kind, at, from);
                }
            } else if let Some(line) = line {
                let h = prev.tee(r, end, TEE_COVER).unwrap_or_else(|| d.new_handle());
                let color = ecad_canvas::doc::color::Color::True(crate::cables::draw::rgb(colours.sheet));
                ents.push(Entity { handle: h, common: Common { color, ..common.clone() }, kind: tee_cover(at, from) });
                map.insert_tee(r, end, TEE_COVER, h);
                above.push((line, vec![h]));
            }
        }
        if turns.is_empty() {
            let h = prev.tee(r, end, TEE_DOT).unwrap_or_else(|| d.new_handle());
            ents.push(Entity { handle: h, common: common.clone(), kind: dot_kind(at, dot) });
            map.insert_tee(r, end, TEE_DOT, h);
        }
        for s in turns {
            let part = TEE_STROKE + s.towards;
            let h = prev.tee(r, end, part).unwrap_or_else(|| d.new_handle());
            let kind = kind_for_primitive(&ecad_model::Primitive::Line { a: s.from, b: s.to });
            ents.push(Entity { handle: h, common: common.clone(), kind });
            map.insert_tee(r, end, part, h);
        }
    }
    // Lines that run together have a dot where they part, on the colour, layer and weight of the line that leaves.
    let shown = |r| ecad_electrical::wires::routes::route_item(doc, r).is_some_and(|(_, i, _)| !hidden.contains(&i));
    for (r, end, at) in ecad_electrical::wires::parted::parted_on_page(doc, page, shown) {
        let handle = ecad_electrical::wires::routes::route_item(doc, r).and_then(|(_, i, _)| map.item(i));
        let common = handle
            .and_then(|h| ents.iter().find(|e| e.handle == h))
            .map(|e| Common { linetype: "Continuous".into(), ..e.common.clone() })
            .unwrap_or_default();
        let h = prev.tee(r, end, PARTED_DOT).unwrap_or_else(|| d.new_handle());
        ents.push(Entity { handle: h, common, kind: dot_kind(at, dot) });
        map.insert_tee(r, end, PARTED_DOT, h);
    }
    // Location box labels: derived on every draw, never stored.
    for l in ecad_electrical::locations::labels_on_page(doc, page) {
        let rep = l.rep;
        let h = prev.tag_text(rep, ecad_electrical::devices::texts::TextOf::Tag).unwrap_or_else(|| d.new_handle());
        if let Some(f) = ecad_drawing_style::catalogues::location::label_family(doc, rep) {
            crate::styles::draw::install_family(&mut d, doc, &f);
        }
        ents.push(crate::locations::draw::styled_label_entity(doc, &draw, &l, h));
        map.insert_tag_text(rep, ecad_electrical::devices::texts::TextOf::Tag, h);
    }
    // Looks-connected marks: derived with the page, after its quiet ends.
    map.draws = ecad_electrical::wires::joining::looks_connected_on_page(doc, page, &map.quiet);
    // Wire labels: derived on every draw of the page, never stored.
    // A cable in fan view hides its members' routes, and their labels with them:
    // display only, nothing is written.
    let drawn =
        ecad_electrical::wires::labels::Drawn { texts: Some(&texts), references: Some(&references), headings: Some(&headings), cables: Some(&fans) };
    for l in crate::wires::draw::labels_on_page_with(doc, &lines, page, &hidden, drawn, &draws) {
        if let Some(f) = l.own.as_ref().and_then(|o| o.family.as_deref()) {
            crate::styles::draw::install_family(&mut d, doc, f);
        }
        let mut parts = Vec::new();
        for part in 0..l.parts() {
            let key = crate::project::HandleMap::label_key(l.which.number(), part);
            let h = prev.label(l.rep, key).unwrap_or_else(|| d.new_handle());
            if let Some(e) = crate::wires::draw::label_part_entity(&draw, &l, part, h) {
                ents.push(e);
                map.insert_label(l.rep, key, l.conductor, h);
                parts.push(h);
            }
        }
        if matches!(l.shape, ecad_electrical::wires::labels::LabelShape::Inline(_))
            && let Some(line) = doc.representations().get(&l.rep).and_then(|r| r.items.first()).and_then(|i| map.item(*i))
        {
            above.push((line, parts));
        }
    }
    // Potentials' names at open ends: derived on every draw, never stored.
    for (n, mut e) in crate::wires::draw::end_names(doc, page, map.quiet_ends(), &draw) {
        e.handle = prev.end_name(n.route, n.end).unwrap_or_else(|| d.new_handle());
        map.insert_end_name(n.route, n.end, e.handle);
        ents.push(e);
    }
    if extras.wire_order {
        for (n, mut e) in crate::wires::draw::order_numbers(doc, page, &hidden, &draw, colours) {
            e.handle = prev.wire_order(n.route, n.end).unwrap_or_else(|| d.new_handle());
            map.insert_wire_order(n.route, n.end, e.handle);
            ents.push(e);
        }
    }
    // From back to front, and in the order they were made where nobody chose.
    let order: BTreeMap<Handle, i32> =
        doc.items_on(page).filter(|(_, i)| i.order != 0).filter_map(|(id, i)| Some((map.item(id)?, i.order))).collect();
    ents.sort_by_key(|e| (order.get(&e.handle).copied().unwrap_or_default(), e.handle));
    let mut store = EntityStore::new();
    // The images, first of all: a click finds whatever lies on one before it.
    for (id, placed) in ecad_electrical::images::on_page(doc, page) {
        let h = prev.image(id).unwrap_or_else(|| d.new_handle());
        let e = crate::images::draw::entity(doc, placed, h, &d.picture_files)
            .ok_or_else(|| ProjectError::refused(format!("image {id} cannot be drawn")))?;
        store.push(e);
        map.insert_image(id, h);
    }
    // The sheet frame and title block: derived, never stored, and drawn first so
    // everything else lies on top of it (picks find the drawing, not the frame).
    // The frame style's line colour, on the frame's own lines (ink otherwise).
    let frame_rgb = crate::pages::frame::line_colour(doc, page, colours);
    for (i, part) in frame.iter().enumerate() {
        let index = u32::try_from(i).map_err(|_| "the frame has too many parts").map_err(ProjectError::refused)?;
        let h = prev.frame_part(index).unwrap_or_else(|| d.new_handle());
        let mut e = crate::pages::frame::styled_entity(part, h, frame_rgb, colours);
        if let EntityKind::Picture(p) = &mut e.kind {
            p.source.bytes = d.picture_files.get(&p.source.key).cloned();
        }
        crate::styles::draw::printable(&d, &mut e);
        store.push(e);
        map.insert_frame(index, h);
    }
    // What a person drafted stays as they wrote it: an edit of it on the page is stored.
    let drafted: BTreeSet<Handle> = doc.items_on(page).filter_map(|(id, _)| map.item(id)).collect();
    for mut e in under {
        if matches!(e.kind, EntityKind::Text(_)) {
            crate::styles::draw::printable(&d, Arc::make_mut(&mut e));
        }
        store.push(e);
    }
    for mut e in ents {
        if !drafted.contains(&e.handle) {
            crate::styles::draw::printable(&d, &mut e);
        }
        store.push(e);
    }
    // The last of the dashes that lie over a wire of several colours: what hides the wire hides them too.
    let mut dashed: std::collections::HashMap<Handle, Handle> = std::collections::HashMap::new();
    for dash in map.dash_handles() {
        if let Some(line) = map.route_of_dash(dash).filter(|line| order.get(line).copied().unwrap_or_default() <= 0) {
            dashed.entry(line).and_modify(|last| *last = dash.max(*last)).or_insert(dash);
        }
    }
    // An inline label and a T's cover just above their own wire (the order of what is drawn, not of what was made): they
    // hide the wire under them, and the model's last entity stays the last one made.
    for (line, parts) in above {
        let mut under = dashed.get(&line).copied().unwrap_or(line);
        for h in parts {
            if store.move_next_to(h, under, true) {
                under = h;
            }
        }
    }
    d.model = store;
    d.groups.retain(|g| !g.name.starts_with(ECAD_PREFIX));
    d.groups.extend(groups);
    Ok((d, map))
}

impl Project {
    /// Project `page` with this project's cable views and its frame (worked out again only when
    /// the frame's update map says it may differ, or for another page).
    fn project(&mut self, page: PageId, base: &Drawing, prev: &HandleMap) -> Result<(Drawing, HandleMap), ProjectError> {
        crate::underlay::cache::warm(&self.ledger, page);
        let base = &Drawing { picture_files: self.images_on(page), ..base.clone() };
        let now = self.drawn_as_of(page, self.page_models());
        self.frame.stale |= now != self.frame.models;
        let parts = self.frame_parts(page);
        self.frame.models = now;
        let doc = self.ledger.document();
        // A page with PLC channel cells reads its addresses from the kept PLC model.
        let plc = ecad_electrical::plc::page_has_cells(doc, page).then(|| self.derived.plc(doc));
        project_page_kept(
            self.ledger.document(),
            page,
            base,
            prev,
            &self.display.views,
            self.tolerance,
            &parts,
            self.display.extras,
            self.page_models(),
            plc,
            self.display.sheet,
        )
    }

    /// The report models a page in the window is drawn from: as they were last brought up to date, worked out now when
    /// they never were and a page needs them. What opens or shows a page drawn from them brings them up to date first
    /// ([`Project::follow_reports`]).
    pub(crate) fn page_models(&self) -> Option<&ReportPages> {
        self.last_reports().or_else(|| self.derived.page_reports(self.ledger.document()))
    }

    /// The lines of the sheet shown of report page `page` that have a row in the list it is made from
    /// ([`crate::pages::generated::lines`]).
    pub fn page_lines(&self, page: PageId) -> Vec<crate::pages::generated::Line> {
        crate::pages::generated::lines(self.ledger.document(), page, self.page_models(), self.sheet_index(page))
    }

    /// The report that report page `page` shows, worked out as the page is drawn.
    pub fn page_report(&self, page: PageId) -> Option<Arc<ecad_electrical::reports::kept::Listed>> {
        let doc = self.ledger.document();
        self.page_models()?.rows.listed(doc, doc.pages().get(&page)?.kind.report()?)
    }

    /// The build of the reports the pages are drawn from; `None` before there is one.
    pub fn pages_drawn_from(&self) -> Option<u64> {
        self.page_models().map(|o| o.rows.build_id)
    }

    /// What decides whether `page` shows something else than when it was drawn: the build of the report models and, for a
    /// cover or a list of revisions, which read the project itself, the change it was drawn at.
    fn drawn_as_of(&self, page: PageId, models: Option<&ReportPages>) -> (Option<u64>, u64) {
        use ecad_electrical::pages::generated::{kind_of, shows_reports};
        let doc = self.ledger.document();
        let reads_project = kind_of(doc, page).is_some() && !shows_reports(doc, page);
        (models.map(|o| o.rows.build_id), if reads_project { self.change_count() } else { 0 })
    }

    /// What decides whether a window showing `page` as last drawn shows something else now, beside the page's own changes:
    /// the report models last brought up to date and, for a page that reads the project itself, its change count.
    pub fn shown_as_of(&self, page: PageId) -> (Option<u64>, u64) {
        self.drawn_as_of(page, self.last_reports())
    }

    /// The build of the report models the page in the window was drawn from.
    pub fn front_build(&self) -> Option<u64> {
        self.frame.models.0
    }

    /// Whether `page` is drawn from the report models, and these are older than the project.
    pub fn page_behind(&self, page: PageId) -> bool {
        !self.derived.reports_current() && ecad_electrical::pages::generated::shows_reports(self.ledger.document(), page)
    }

    /// Bring the report models up to date when `page` is drawn from them.
    fn read_page_reports(&self, page: PageId) {
        if self.page_behind(page) {
            self.reports();
        }
    }

    /// Draw the page in the window again when the report models were brought up to date since it was drawn and it shows
    /// something else now: its rows, or the number of pages in its frame; a cover or a list of revisions, when the project
    /// changed. With `read`, a page drawn from them brings them up to date first (whoever reads the drawing: an agent, a
    /// picture); without it, whoever shows it does so off the thread ([`Project::pump_reports`]).
    pub(crate) fn follow_reports(&mut self, pg: &mut Pages<'_>, read: bool) {
        let Some(page) = self.active_page() else { return };
        if read {
            self.read_page_reports(page);
        }
        let now = self.drawn_as_of(page, self.last_reports());
        if now == self.frame.models {
            return;
        }
        self.frame.stale = true;
        if !ecad_electrical::pages::generated::shows_reports(self.ledger.document(), page) {
            let was = self.frame.drawn.as_ref().map(|(_, _, parts)| parts.clone());
            let parts = self.frame_parts(page);
            if was.is_some_and(|w| Arc::ptr_eq(&w, &parts)) {
                self.frame.models = now;
                return;
            }
        }
        self.redraw_window(pg, None);
    }

    /// The frame parts of `page` (its shown sheet), from the kept copy when nothing it shows can
    /// have changed.
    fn frame_parts(&mut self, page: PageId) -> Arc<Vec<crate::pages::frame::Part>> {
        let sheet = self.sheet_index(page);
        if let Some((p, s, parts)) = &self.frame.drawn
            && *p == page
            && *s == sheet
            && !self.frame.stale
        {
            return parts.clone();
        }
        if !self.frame.pending_known {
            self.refresh_pending();
        }
        let doc = self.ledger.document();
        let (input, total) = crate::pages::generated::input_of(doc, page, self.page_models());
        let input = input.as_of(doc, page, self.frame.as_of);
        self.frame.stale = false;
        let generated = ecad_electrical::pages::generated::kind_of(doc, page).is_some();
        if let Some((p, s, parts)) = &self.frame.drawn
            && *p == page
            && *s == sheet
            && self.derived.frame().shown().is_some_and(|(q, old)| q == page && *old == input.0)
            && !generated
        {
            return parts.clone();
        }
        self.counts.frame_builds += 1;
        let parts = Arc::new(crate::pages::generated::sheet_parts(doc, page, &input, self.page_models(), total, sheet));
        self.frame.drawn = Some((page, sheet, parts.clone()));
        self.derived.frame_mut().show(page, input.0);
        parts
    }

    /// The view `cable` is shown in.
    pub fn view_of(&self, cable: CableId) -> View {
        if self.display.views.contains(&cable) { View::Fan } else { View::Traditional }
    }

    /// Show `cable` in `view`: presentation only, so no transaction, no head move, no
    /// unsaved change. Every open page is redrawn through the same path as after an undo, and the
    /// fan-view set is remembered in the display's `view_settings` ([`Project::display`]). Returns whether the view changed and,
    /// when it changed, whether it was remembered (else why not).
    pub(crate) fn set_view(&mut self, pg: &mut Pages<'_>, cable: CableId, view: View) -> (bool, Result<(), ProjectError>) {
        let changed = match view {
            View::Fan => self.display.views.insert(cable),
            View::Traditional => self.display.views.remove(&cable),
        };
        if !changed {
            return (false, Ok(()));
        }
        // IDs no longer at the head are dropped from what is remembered.
        let doc = self.ledger.document();
        self.display.views.retain(|k| doc.cables().contains_key(k));
        // A view is drawn on every page showing the cable: the active page is redrawn, every
        // other page when it becomes active.
        self.record_change(None, ecad_electrical::devices::device_list::DeviceTouch::default(), Some(BTreeSet::new()), false);
        self.redraw_window(pg, Some("cableview"));
        (true, self.display.view_settings.store(self.id, &self.display.views))
    }

    /// Turn Show Hidden Text on or off: display only, like a cable view:
    /// no transaction, no head move, no unsaved change. The open page is redrawn now, the others
    /// when they become active. Returns whether it changed.
    pub(crate) fn set_hidden_text(&mut self, pg: &mut Pages<'_>, on: bool) -> bool {
        self.set_extras(pg, Extras { hidden_text: on, ..self.display.extras }, "hiddentext")
    }

    /// Turn Wire order on or off: display only, as [`Project::set_hidden_text`], but a print and a DXF made while it is on
    /// have it too. Returns whether it changed.
    pub(crate) fn set_wire_order(&mut self, pg: &mut Pages<'_>, on: bool) -> bool {
        self.set_extras(pg, Extras { wire_order: on, ..self.display.extras }, "showwireorder")
    }

    fn set_extras(&mut self, pg: &mut Pages<'_>, extras: Extras, command: &'static str) -> bool {
        if self.display.extras == extras {
            return false;
        }
        self.display.extras = extras;
        self.record_change(None, ecad_electrical::devices::device_list::DeviceTouch::default(), Some(BTreeSet::new()), false);
        self.redraw_window(pg, Some(command));
        true
    }

    fn owner_ref(&self) -> Option<OwnerRef> {
        let strong = self.me.upgrade()?;
        let r: OwnerRef = strong;
        Some(r)
    }

    /// Whether the project holds changes its file does not have yet: head versus persisted position,
    /// or, with no persistence, head versus the position it was created at. A new
    /// project that was never edited (only its creation transaction) and has no file has
    /// nothing to lose; once a file exists, head versus persisted applies strictly.
    pub fn unsaved(&self) -> bool {
        self.unsaved_transactions() > 0
    }

    /// How many changes the file does not have yet.
    pub fn unsaved_transactions(&self) -> u64 {
        let from = match self.storage.persistence {
            Persistence::TestStore => self.ledger.persisted(),
            Persistence::File if self.storage.file.bound() => self.ledger.persisted(),
            Persistence::File => self.ledger.persisted().max(self.storage.baseline),
            Persistence::Unavailable => self.storage.baseline,
        };
        self.ledger.head().saturating_sub(from)
    }

    /// The page shown by engine document `uid`.
    pub fn page_of(&self, uid: u64) -> Option<PageId> {
        self.pages.iter().find(|(_, v)| v.uid == Some(uid)).map(|(p, _)| *p)
    }

    /// The functions and locations list with its counts, as `designations` answers (Settings ▸
    /// Project info). Catches the use index up first.
    pub fn designation_rows(&mut self) -> ecad_electrical::locations::commands::designations::DesignationsReply {
        self.indexes.designation_uses.catch_up(&self.ledger);
        ecad_electrical::locations::commands::designations::rows(self.ledger.document(), &self.indexes.designation_uses, None)
    }

    /// How many pages are open.
    pub fn open_pages(&self) -> usize {
        self.pages.values().filter(|v| v.uid.is_some()).count()
    }

    /// The page window's title: `demo - page 2: Field`.
    fn page_title(&self, page: PageId) -> String {
        let doc = self.ledger.document();
        let t = doc.pages().get(&page).map(|p| p.title.to_string()).unwrap_or_default();
        format!("{} - page {}: {t}", self.name, ecad_electrical::references::cables::page_number(doc, page))
    }

    /// The page shown in the page window (the active page), if the window is open.
    pub fn active_page(&self) -> Option<PageId> {
        self.display.active.filter(|p| self.pages.get(p).is_some_and(|v| v.uid.is_some()))
    }

    /// The page window: the active page and the engine document showing it.
    pub fn window(&self) -> Option<(PageId, u64)> {
        let page = self.active_page()?;
        Some((page, self.pages.get(&page)?.uid?))
    }

    /// The Project panel's page rows: every page in book order with the
    /// number it is shown with and its title. Reads pages and folders only: O(pages + folders),
    /// never O(items).
    pub fn page_rows(&self) -> Vec<PageRow> {
        self.tree_rows()
            .into_iter()
            .filter_map(|r| match r {
                TreeRow::Page(p) => Some(p),
                TreeRow::Folder { .. } => None,
            })
            .collect()
    }

    /// The Pages tree: folders and pages in book order, each with its depth.
    /// Reads pages and folders only: O(pages + folders).
    pub fn tree_rows(&self) -> Vec<TreeRow> {
        tree_rows(self.ledger.document(), |id| self.pages.get(&id).is_some_and(|v| v.unavailable))
    }

    /// Bring the tag numbering up to date with the log.
    fn catch_up_tags(&mut self) {
        self.indexes.tag_high.catch_up(&self.ledger);
    }

    /// Record one change and the pages it could change.
    ///
    /// The tag numbering ([`ecad_electrical::devices::tags::TagHigh`]) reads the transactions this change added,
    /// so reads (prompts, previews, pick lists) never read the log. The Pages tree's version moves
    /// only with a change of its update map (`tree`, or pages added or removed).
    /// Work out the pending flag again: O(1) on an ordinary edit, the walk
    /// stops at the first decisive transaction. A flip redraws the frame.
    pub(crate) fn refresh_pending(&mut self) {
        let now = self.as_of();
        if self.frame.pending_known && now != self.frame.as_of {
            self.frame.stale = true;
        }
        self.frame.as_of = now;
        self.frame.pending_known = true;
    }

    /// How the project's pages are drawn now: whether it changed since its newest issue, and today.
    pub fn as_of(&self) -> AsOf {
        AsOf {
            pending: ecad_electrical::releases::revisions::is_pending(&self.ledger),
            date: crate::pages::commands::sheets::today_date(),
            marks: None,
        }
    }

    /// Make `page` the active page: it is projected into the project's one page window,
    /// which is opened if it is closed. The page shown before keeps its view for this session; a
    /// page shown before gets its view back, one shown for the first time is zoomed to its
    /// extents. A page already active is only brought to the front.
    ///
    /// A page drawn from the report models shows them as they were last brought up to date, and whoever shows it follows
    /// them from there ([`Project::follow_reports`]): opening works them out only when they never were.
    ///
    /// # Errors
    /// Unknown page or projection failure; the page shown before stays shown.
    pub(crate) fn open_page(&mut self, pg: &mut Pages<'_>, page: PageId) -> Result<u64, ProjectError> {
        if !self.ledger.document().pages().contains_key(&page) {
            return Err(ProjectError::NoPage(page));
        }
        if let Some(uid) = self.pages.get(&page).and_then(|v| v.uid)
            && pg.activate(uid)
        {
            self.follow_reports(pg, false);
            return Ok(uid);
        }
        let (d, map) = self.project(page, &page_base(self.ledger.document()), &HandleMap::default())?;
        let empty = d.model.is_empty();
        let title = self.page_title(page);
        let window = self.window().filter(|(_, uid)| pg.doc(*uid).is_some());
        let uid = match window {
            Some((old, uid)) => {
                let Some(st) = pg.doc_mut(uid) else { return Err(ProjectError::refused("no document")) };
                let left = st.shown.take();
                st.doc = Arc::new(d);
                st.title = title.clone();
                st.selection.clear();
                st.previous_selection.clear();
                st.view_history.clear();
                st.undo.clear();
                st.redo.clear();
                st.revision += 1;
                self.display.page_views.extend(left.map(|v| (old, v)));
                // What OOPS kept belongs to the page drawn there before.
                self.oops.stale_doc(uid);
                if let Some(v) = self.pages.get_mut(&old) {
                    *v = PageView::default();
                }
                pg.activate(uid);
                uid
            }
            None => {
                let owner = self.owner_ref().ok_or(ProjectError::refused("project is not shared"))?;
                pg.open(d, &title, self.path.clone(), owner).ok_or(ProjectError::refused("no document"))?
            }
        };
        let remembered = self.display.page_views.get(&page).copied();
        let has_view = remembered.is_some();
        let last = match pg.doc_mut(uid) {
            Some(st) => {
                if remembered.is_some() {
                    st.shown = remembered;
                }
                Some(st.doc.clone())
            }
            None => None,
        };
        if !has_view && !empty {
            pg.zoom_extents();
        }
        let was = self.pages.insert(page, PageView { uid: Some(uid), map, last, unavailable: false });
        if was.is_some_and(|v| v.unavailable) {
            self.counts.page_list_version += 1;
        }
        self.display.active = Some(page);
        self.events.record(EventKind::PageOpened, None, self.ledger.head(), Some(page), title);
        self.sync_saved(pg);
        Ok(uid)
    }

    /// The sheet (0-based) `page` was last asked to show, before clamping to its sheets.
    pub(crate) fn sheet_index(&self, page: PageId) -> usize {
        self.display.sheets.get(&page).copied().unwrap_or(0)
    }

    /// The sheet (0-based) the page window shows of `page` and how many it has: one for an
    /// ordinary page; a generated page's count from the report models as they were last brought up to date (one before
    /// they ever were).
    pub fn shown_sheet(&self, page: PageId) -> (usize, usize) {
        let n = ecad_electrical::pages::generated::sheets_of(self.ledger.document(), page, self.last_reports()).max(1);
        (self.sheet_index(page).min(n - 1), n)
    }

    /// Make sheet `sheet` (0-based, clamped to its sheets) the one `page` shows in the page
    /// window, redrawing the window when it shows `page` and the sheet changed. Display only:
    /// nothing is recorded, and the view is kept, since every sheet lies at the origin. How many there are goes by the
    /// report models as they were last brought up to date; with `read` they are first (an answer that counts them).
    pub(crate) fn set_sheet(&mut self, pg: &mut Pages<'_>, page: PageId, sheet: usize, read: bool) {
        if read {
            self.read_page_reports(page);
        }
        let (shown, n) = self.shown_sheet(page);
        let sheet = sheet.min(n - 1);
        if sheet == shown {
            return;
        }
        if sheet == 0 {
            self.display.sheets.remove(&page);
        } else {
            self.display.sheets.insert(page, sheet);
        }
        if self.active_page() == Some(page) {
            self.redraw_window(pg, Some("openpage"));
        }
        self.counts.page_list_version += 1;
    }

    /// The sheet (0-based) of `page` that point `at` of its side-by-side layout lies on (as Print
    /// Book draws it, [`ecad_electrical::pages::generated::sheet_at`]) and the point on that sheet
    /// as the page window shows it: what a go-to opens, by the rows the page opens with ([`Project::open_page`]). An
    /// ordinary page's point is unchanged.
    pub fn sheet_at(&self, page: PageId, at: Pt) -> (usize, Pt) {
        ecad_electrical::pages::generated::sheet_at(self.ledger.document(), page, self.page_models(), at)
    }

    fn take_projection_fault(&mut self) -> bool {
        if self.faults.fail_projections > 0 {
            self.faults.fail_projections -= 1;
            true
        } else {
            false
        }
    }

    /// The report models: the BOM, wire, cable, terminal strip and PLC lists, brought up to date by being read. An edit
    /// never works them out; whoever opens, prints, exports, releases or answers from one reads it here.
    pub fn reports(&self) -> &ReportModels {
        self.derived.reports(self.ledger.document())
    }

    /// The report models with the sheets of their pages, brought up to date by being read: what a page is drawn and counted from.
    pub fn reports_with_pages(&self) -> &ReportPages {
        self.derived.reports_with_pages(self.ledger.document())
    }

    /// The report models as they were last brought up to date, if they ever were: what page numbers and sheet counts go by
    /// between those moments. Never for a value somebody reads ([`Project::reports`]).
    pub fn last_reports(&self) -> Option<&ReportPages> {
        self.derived.last_reports()
    }

    /// The Checks list, built whole on its first show and brought up to date by being read, the rows about the generated
    /// pages too ([`ecad_electrical::views::Views::checks`]).
    pub fn checks(&mut self) -> &ecad_electrical::checks::kept::Checks {
        self.derived.checks(self.ledger.document(), self.tolerance)
    }

    /// Bring the Checks list, the rating results and the load tree up to date with what changed since they last were, as
    /// far as they are built: what the window does in a frame after an edit. The rows about the generated pages follow
    /// when the reports they read are up to date.
    pub fn catch_up(&mut self) {
        let start = std::time::Instant::now();
        let doc = self.ledger.document();
        self.derived.catch_up(doc);
        self.derived.catch_up_texts(doc, TEXT_PAGES_AT_ONCE);
        if self.derived.reports_current() || !ecad_electrical::checks::follow_reports(doc) {
            self.derived.check_pages(doc);
        }
        self.counts.spent.checks += start.elapsed();
    }

    /// Whether [`Project::catch_up`] has more pages to look at for text that prints over something: a change that reaches
    /// every page is followed over several frames.
    pub fn texts_are_behind(&self) -> bool {
        self.kept_checks().is_some_and(|c| !c.texts_are_read())
    }

    /// What changed in the Checks list since this was last asked, for the window's copy of its rows
    /// ([`ecad_electrical::checks::kept::Checks::follow`]).
    pub fn follow_checks(&mut self) -> Option<ecad_electrical::checks::kept::Followed> {
        self.derived.follow_checks()
    }

    /// Mark the check rows as they are now. `false` when the Checks list is not built yet, and nothing is marked.
    pub(crate) fn mark_checks(&mut self) -> bool {
        self.derived.mark_checks(self.ledger.document())
    }

    /// The open check rows, before and now, of what changed since [`Project::mark_checks`].
    pub(crate) fn moved_checks(&mut self) -> Option<ecad_electrical::checks::kept::Moved> {
        let moved = self.derived.moved_checks(self.ledger.document())?;
        self.counts.checks_compared = moved.before.len() + moved.now.len();
        Some(moved)
    }

    /// The wire and cable rating results, built on their first show and kept after that by the
    /// views' pipeline (`ecad_electrical::views::RatingView`).
    pub fn rating(&mut self) -> &ecad_electrical::circuits::kept::Kept {
        self.derived.rating(self.ledger.document())
    }

    /// The volt drop added up from the supply to the far end of a wire or cable, worked out now.
    pub fn from_supply(&mut self, s: ecad_electrical::circuits::RatedSubject) -> Option<ecad_electrical::circuits::from_supply::Dropped> {
        self.derived.from_supply(self.ledger.document(), s)
    }

    /// The load tree Project ▸ Power shows, built on its first show and kept after that by the views'
    /// pipeline (`ecad_electrical::views::PowerView`).
    /// `f` gets the document with it.
    pub fn power<R>(&mut self, f: impl FnOnce(&ecad_model::Document, &ecad_electrical::circuits::power_view::PowerView) -> R) -> R {
        let doc = self.ledger.document();
        f(doc, self.derived.power(doc))
    }

    /// The load tree, with the current each net carries and each device draws, as last caught up with
    /// ([`Project::catch_up`]), if kept (it is built with the Checks list).
    pub fn kept_power(&self) -> Option<&ecad_electrical::circuits::power_view::PowerView> {
        self.derived.last_power()
    }

    /// The Checks list as last caught up with ([`Project::catch_up`]), if built.
    pub fn kept_checks(&self) -> Option<&ecad_electrical::checks::kept::Checks> {
        self.derived.kept_checks()
    }

    /// Restore the last projection of `page` after a refusal.
    fn restore(&self, pg: &mut Pages<'_>, uid: u64, page: PageId) {
        if let (Some(st), Some(last)) = (pg.doc_mut(uid), self.pages.get(&page).and_then(|v| v.last.clone())) {
            st.doc = last;
            st.selection.clear();
            st.revision += 1;
        }
    }

    /// The report models the page in the window is drawn from, to check the drawing with: worked out from scratch while
    /// they are up to date, so the check does not trust the kept ones; between those moments as they last were.
    pub(crate) fn drawn_from(&self) -> Option<ReportPages> {
        self.reports_behind().or_else(|| self.derived.report_models(self.ledger.document()))
    }

    /// The report models as they last were, when they are behind the project.
    pub(crate) fn reports_behind(&self) -> Option<ReportPages> {
        self.last_reports().filter(|_| !self.derived.reports_current()).cloned()
    }

    /// Facts for an inspection snapshot: per open page, whether the drawing equals a fresh
    /// projection with the same handles.
    pub fn live_facts(&self, pg: &PagesRef<'_>) -> LiveFacts {
        let doc = self.ledger.document();
        let reports = self.drawn_from();
        let pages = doc
            .page_order()
            .iter()
            .map(|p| {
                let view = self.pages.get(p);
                let st = view.and_then(|v| v.uid).and_then(|u| pg.doc(u));
                let matches = match (view, st) {
                    (Some(v), Some(st)) => Some(
                        project_page_pending(
                            doc,
                            *p,
                            &st.doc,
                            &v.map,
                            &self.display.views,
                            self.tolerance,
                            self.display.extras,
                            self.frame.as_of,
                            self.sheet_index(*p),
                            reports.as_ref(),
                            self.display.sheet,
                        )
                        .map(|(d, m)| d.model == st.doc.model && m == v.map && v.map.is_consistent())
                        .unwrap_or(false),
                    ),
                    _ => None,
                };
                PageInfo {
                    id: *p,
                    title: doc.pages().get(p).map(|x| x.title.to_string()).unwrap_or_default(),
                    open: st.is_some(),
                    projection_matches: matches,
                    mapped_handles: view.filter(|_| st.is_some()).map(|v| v.map.len()),
                }
            })
            .collect();
        LiveFacts { pages, persistence: Some(self.file_facts().to_json()) }
    }

    /// A JSON snapshot (live when `at` is `None`).
    ///
    /// # Errors
    /// See [`crate::dev::snapshot::snapshot`].
    pub fn snapshot(&self, pg: &PagesRef<'_>, at: Option<u64>) -> Result<Value, ProjectError> {
        let facts = self.live_facts(pg);
        crate::dev::snapshot::snapshot(&self.name, &self.ledger, at, &self.events, at.is_none().then_some(&facts)).map_err(ProjectError::from)
    }

    /// Positions of attached route ends that follow the dragged terminals (drag preview, M2).
    fn following_routes(&self, page: PageId, moved: &dyn Fn(ConnectionPointId) -> Option<Pt>) -> Vec<ecad_canvas::doc::EntityKind> {
        let doc = self.ledger.document();
        let mut out = Vec::new();
        for r in doc.routes_on(page) {
            let Some(route) = doc.routes().get(&r) else { continue };
            let mut points = route.points.clone();
            let mut any = false;
            for (end, landed) in End::BOTH.into_iter().zip(route.ends) {
                let slot = if end == End::A { points.first_mut() } else { points.last_mut() };
                if let (Some(to), Some(p)) = (landed.point().and_then(moved), slot) {
                    *p = to;
                    any = true;
                }
            }
            if any {
                out.push(kind_for_primitive(&ecad_model::Primitive::Polyline {
                    vertices: points,
                    closed: false,
                    bulges: ecad_model::Bulges::STRAIGHT,
                }));
            }
        }
        out
    }
}

/// The end of a drawn line that is at `at`: 0 its start, 1 its end.
fn line_end(kind: &ecad_canvas::doc::EntityKind, at: ecad_model::Pt) -> Option<u8> {
    use ecad_canvas::doc::EntityKind as K;
    let ends = match kind {
        K::Line(l) => [(l.a.x, l.a.y), (l.b.x, l.b.y)],
        K::LwPolyline(p) if !p.closed => [p.vertices.first()?, p.vertices.last()?].map(|v| (v.p.x, v.p.y)),
        _ => return None,
    };
    (0u8..).zip(ends).find(|(_, (x, y))| ecad_model::Pt::new(*x, *y).near(at, 1e-6)).map(|(n, _)| n)
}

/// End a drawn line that ends at `at` at `to` instead.
fn end_line_at(kind: &mut ecad_canvas::doc::EntityKind, at: ecad_model::Pt, to: ecad_model::Pt) {
    use ecad_canvas::doc::EntityKind as K;
    let Some(end) = line_end(kind, at) else { return };
    match kind {
        K::Line(l) => {
            let p = if end == 0 { &mut l.a } else { &mut l.b };
            (p.x, p.y) = (to.x, to.y);
        }
        K::LwPolyline(l) => {
            if let Some(v) = if end == 0 { l.vertices.first_mut() } else { l.vertices.last_mut() } {
                (v.p.x, v.p.y) = (to.x, to.y);
            }
        }
        _ => {}
    }
}

/// A filled dot: a closed line round the middle of its radius, as wide as the radius, so the dot is of its line's colour
/// on screen, in print and in a DXF.
pub(crate) fn dot_kind(center: ecad_model::Pt, radius: f64) -> ecad_canvas::doc::EntityKind {
    let side = |x: f64| ecad_model::Pt::new(center.x + x, center.y);
    let mut kind = kind_for_primitive(&ecad_model::Primitive::Polyline {
        vertices: vec![side(-radius / 2.0), side(radius / 2.0)],
        closed: true,
        bulges: ecad_model::Bulges::from_values([1.0, 1.0]),
    });
    if let ecad_canvas::doc::EntityKind::LwPolyline(p) = &mut kind {
        p.const_width = radius;
    }
    kind
}

/// What covers the last piece of a line that turns at the T `at`, back to where its stroke starts: a wide line in the
/// colour of the sheet.
pub(crate) fn tee_cover(at: ecad_model::Pt, from: ecad_model::Pt) -> ecad_canvas::doc::EntityKind {
    let clear = (TEE_COVER_FROM_MM / at.dist(from).max(TEE_COVER_FROM_MM * 2.0)).min(0.5);
    let start = ecad_model::Pt::new(at.x + (from.x - at.x) * clear, at.y + (from.y - at.y) * clear);
    let mut kind = piece_kind(vec![start, from]);
    if let ecad_canvas::doc::EntityKind::LwPolyline(p) = &mut kind {
        p.const_width = TEE_COVER_MM;
    }
    kind
}

/// A piece of a broken core line as drawn: an open polyline.
pub(crate) fn piece_kind(vertices: Vec<ecad_model::Pt>) -> ecad_canvas::doc::EntityKind {
    kind_for_primitive(&ecad_model::Primitive::Polyline { vertices, closed: false, bulges: ecad_model::Bulges::STRAIGHT })
}
