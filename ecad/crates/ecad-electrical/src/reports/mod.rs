//! The report models: the BOM, the wire report and the cable
//! report, the device locations they show, and the location rows of the Checks list.
//!
//! # Semantics
//! - `ReportModels` keeps one row per device (a component with a tag and no `kind`), per conductor
//!   and per cable, and the BOM groups. It is built whole only on open, reload or first show
//!   (`kept::ReportModels::build_with`, by `derived::ReportsView`); after that `kept::ReportModels::update`
//!   recomputes only the rows a transaction's effects could change. Nothing here is stored or recorded.
//! - Cable cores are conductors and appear on the wire report with their cable. A terminal device counts once.
//! - **Wires and cables** are a section of the BOM for the whole project, after the parts: whether one is listed is its
//!   own tick, else its type's, else the BOM's setup (`bom.cables`, `bom.wires`; [`supply`]).
//! - What a row's Qty is says what the design needs. Its **Order qty** is what to buy: the one typed on the row, else whole
//!   packs of one size, as many as cover the Qty. The size is the one picked on the row, else the smallest the part comes
//!   in; 1, or no size known, is the Qty itself.
//! - What a panel layout draws is on the BOM as items: each enclosure by its part (one piece), and
//!   each rail and trunking run by its part in metres (its cut length; runs of one part add up).
//! - **Consumables**, what is cut or used up, are a group of their own after everything else that is bought, whichever
//!   way the BOM is grouped: rails, trunking runs and busbars, and any part line or item ticked so (the tick, on or
//!   off, wins over what the thing is).
//! - A part counted by its length that has a stock length is bought in whole pieces ([`cuts`]): the row's quantity is
//!   the pieces, with the cut lengths beside it.
//! - A missing value is `None` and shown as `?`; it is flagged and counted, never refused.
//!
//! # Update map
//! | Op (kind, target) | Recomputed |
//! | --- | --- |
//! | `CreateDevice` / `DeleteDevice` / `SetProperty` / terminal and representation ops of a device, its items moved | that device; the conductors at its connection points; their cables |
//! | the same of a location box on page P | P's box checks only: a device's location is stored, never derived from a box |
//! | `SetProperty(Page P, location)`, `AddPage` / `RemovePage` of P | conductors routed on P (their Page cell); no device row |
//! | `SetProperty(Page P, number)` | conductors routed on P |
//! | `SetProperty(Project, designation.<a>.<key>.code)` (a rename in the list) | the devices, connectors and items storing that key (the one wide case, by intent) |
//! | `CreateWire` / `DeleteWire` / `SetProperty` conductor (the commit's wire rewrite included) / route ops | that conductor and its net's conductors (before and after); their cables |
//! | `CreateCable` / `DeleteCable` / `ModifyCable` | that cable; its cores |
//! | `SetProperty` of a continuation's `name` | the cables with a member attached to its old or new name group: their core chains |
//! | `SetProjectSettings` changing the potentials table | conductors on the potentials whose row changed (potential index); with a row added or removed, also those with no potential |
//! | `SetProjectSettings` changing the sheet | conductors routed on pages that use the project's sheet (their Page cell and ends' places) |
//! | `SetProjectSettings` changing colour style or reference style | no row: rows keep codes and places, tables format them |
//! | `SetProperty(Device c, part.<n>.* / article_number)`, c a device or strip | c's entries (its main part and part lines) move between rows; the article index of their part keys; c's uncovered fuses |
//! | `CreateDevice` / `DeleteDevice` / `SetProperty` of an item | that item's entry |
//! | `SetProperty(Project, location)` | also the items whose location is the project's |
//! | `CreateEnclosure` / `ModifyEnclosure` / `DeleteEnclosure` | that enclosure's entry and its runs' entries |
//! | `CreatePanelItem` / `ModifyPanelItem` / `DeletePanelItem` | that run's entry (cut-outs and dimensions have none) |
//! | `SetProperty(Project, bom.*)` | no row: the tables and page re-read the view (`BomView`); the sheet count switches to the other kept count |
//! | `SetBomOrder` | no row: the typed orders are copied again, and put on the rows as they are read |
//! | anything else | nothing |
//!
//! This module reads the document; it changes nothing.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use ecad_model::document::effect::{Effect, Effects};
use ecad_model::objects::bom::{BomGroup, BomRowId, OrderAmount, OrderQty, PackSizes, RowCounts, RowOwner, RowPart, Section, Total, TypedOrder};
use ecad_model::objects::fields::FieldId;
use ecad_model::objects::loose_part::Pack;
use ecad_model::objects::parts::{ACCESSORY, MAIN_PART, OnBom, PartType};
use ecad_model::{CableId, DeviceId, Document, EnclosureId, LoosePartId, ObjectRef, Op, PageId, PanelItemId, Pt, RepresentationId, Subject, WireId};

use crate::checks::{Check, Fix, Kind, Object, Sentence};
use crate::error::CmdError;
use crate::locations::{self, BoxCache, Located};
use crate::reports::bom::Qty;

pub mod accessories;
pub mod bom;
pub mod cable_types;
pub mod commands;
pub mod cuts;
pub mod fuses;
pub mod kept;
pub mod repeats;
pub mod supply;
pub(crate) mod view;
pub mod wire_types;

/// Default and largest `limit` of `bom`, `wirelist`, `cablelist`.
pub const DEFAULT_LIMIT: usize = 500;
pub const MAX_LIMIT: usize = 5000;

fn clean(v: Option<impl AsRef<str>>) -> Option<String> {
    v.map(|s| s.as_ref().trim().to_string()).filter(|s| !s.is_empty())
}

/// Each page's position in the book and shown number, and the project's wire categories, worked
/// out once per build or update (O(pages + categories)), so a wire's row never reads the book
/// order or the category table again.
pub struct PageCx {
    pages: std::collections::HashMap<PageId, (usize, String)>,
    pub(crate) draws: crate::styles::wire::WireDraws,
}

impl PageCx {
    pub fn of(doc: &Document) -> PageCx {
        let b = ecad_model::document::book::Book::of(doc);
        PageCx {
            pages: b.order.iter().enumerate().map(|(i, p)| (*p, (i, b.number(doc, *p)))).collect(),
            draws: crate::styles::wire::WireDraws::new(doc),
        }
    }
    fn pos(&self, p: PageId) -> usize {
        self.pages.get(&p).map_or(usize::MAX, |x| x.0)
    }
    fn place(&self, doc: &Document, p: PageId, at: Pt) -> Option<ecad_model::connectivity::derive::Place> {
        let number = self.pages.get(&p)?.1.as_str();
        ecad_model::connectivity::derive::place_on(&ecad_model::document::sheet::Grid::of(doc, p), number, at)
    }

    /// The number page `p` is shown with (a connection point's Place, with its grid kept by
    /// the caller).
    pub(crate) fn number(&self, p: PageId) -> Option<&str> {
        self.pages.get(&p).map(|x| x.1.as_str())
    }
}

/// Where conductor `w`'s two ends are drawn: each at the first (in book order) route end landing
/// on its connection point.
pub fn end_points(doc: &Document, w: WireId, cx: &PageCx) -> [Option<(PageId, Pt)>; 2] {
    let Some(wire) = doc.wires().get(&w) else { return [None, None] };
    wire.ends.map(|t| crate::wires::routes::drawn_ends_at(doc, t).into_iter().min_by_key(|(p, _)| cx.pos(*p)))
}

/// One device as the reports see it.
#[derive(Debug, Clone, PartialEq)]
pub struct DeviceRow {
    pub component: DeviceId,
    pub tag: String,
    pub description: Option<String>,
    pub maker: Option<String>,
    pub part_number: Option<String>,
    /// Its main part's article number.
    pub article_number: Option<String>,
    /// Its stored location (never derived from boxes or pages).
    pub location: Located,
    /// Its stored function.
    pub function: Located,
    /// Where go-to lands ([`crate::symbols::reps::goto`]: its head, else its first symbol in drawing
    /// order): the symbol, its page and its anchor. Display only: it is in no scope.
    pub goto: Option<(RepresentationId, PageId, Option<Pt>)>,
}

/// Sort key of a tag: prefix, number, text.
fn tag_key(t: &str) -> (String, u64, String) {
    let (p, n) = ecad_model::naming::tag::parse(t).unwrap_or_else(|| (ecad_model::naming::tag::key(t), 0));
    (p, n, t.to_string())
}

/// What a BOM entry belongs to: a device (or strip), a loose part (an
/// item), or what a panel layout draws (an enclosure, a rail or trunking run). Devices sort first;
/// everything else is an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Owner {
    /// A device's main part (line 0) or one of its part lines.
    Device(DeviceId),
    /// An item: a loose part, always line 0.
    Loose(LoosePartId),
    /// An enclosure, by its own part, one piece.
    Enclosure(EnclosureId),
    /// A drawn rail or trunking run, by its part, its cut length in metres.
    PanelItem(PanelItemId),
    /// The gland at one end of a cable, by its gland type's part, one piece.
    Gland(CableId, crate::cables::Side),
}

impl Owner {
    /// The device, when it is one.
    pub fn device(self) -> Option<DeviceId> {
        match self {
            Owner::Device(c) => Some(c),
            Owner::Loose(_) | Owner::Enclosure(_) | Owner::PanelItem(_) | Owner::Gland(..) => None,
        }
    }

    /// The loose part, when it is one.
    pub fn loose(self) -> Option<LoosePartId> {
        match self {
            Owner::Loose(l) => Some(l),
            Owner::Device(_) | Owner::Enclosure(_) | Owner::PanelItem(_) | Owner::Gland(..) => None,
        }
    }
}

/// What the words about a device with no tag call it, as [`crate::devices::tags::tag_words`] does.
pub(crate) const UNTAGGED: &str = "(no tag)";

/// The key a BOM row is grouped by: one part is one manufacturer's one part number, in upper or lower case, whatever each
/// device calls it, and one unit (pieces and metres never add up). With no manufacturer to tell two
/// parts with one number apart, the description must agree too; an entry with no part number is a group of its own.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct PartKey(String, String, String, Option<(Owner, u8)>, Counts, Section);

/// What a quantity counts: pieces, metres, or pieces of one stock length.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Counts {
    Pieces,
    Metres,
    Stock(Qty),
}

impl PartKey {
    /// The same part, but a row of its own for entry `own` (the nested layout's device rows).
    fn alone(&self, own: (Owner, u8)) -> PartKey {
        PartKey(self.0.clone(), self.1.clone(), self.2.clone(), Some(own), self.4, self.5)
    }

    /// The key of what `maker` sells as `part_number`, in `section`; `None` with no part number.
    fn of(maker: &Option<String>, part_number: &Option<String>, description: &Option<String>, counts: Counts, section: Section) -> Option<PartKey> {
        let number = part_number.as_deref()?.trim().to_lowercase();
        Some(match maker.as_deref().map(str::trim).filter(|m| !m.is_empty()) {
            Some(m) => PartKey(m.to_lowercase(), number, String::new(), None, counts, section),
            None => PartKey(String::new(), number, lower(description), None, counts, section),
        })
    }
}

impl Counts {
    fn of(metres: bool, stock: Option<Qty>) -> Counts {
        match (stock, metres) {
            (Some(length), _) => Counts::Stock(length),
            (None, true) => Counts::Metres,
            (None, false) => Counts::Pieces,
        }
    }
}

/// The section of the BOM a part listed so is in; `None` when it is on none.
fn section_of(on: OnBom) -> Option<Section> {
    match on {
        OnBom::Listed => Some(Section::Parts),
        OnBom::Consumables => Some(Section::Consumables),
        OnBom::LeftOut => None,
    }
}

fn lower(v: &Option<String>) -> String {
    v.as_deref().unwrap_or("").to_lowercase()
}

/// One BOM entry, a line of a part set or an item.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// What the part is on its device; `None` for what is on none (an item, an enclosure, a drawn run).
    pub role: Option<Role>,
    /// The device or the loose part it lists.
    pub owner: Owner,
    /// 0 for a device's main part or an item, else the part line.
    pub line: u8,
    /// The device's tag (empty for an item, and for a device that has none).
    pub tag: String,
    /// An item's tags: the devices it lies across (a busbar's), in order, or the cable it is on (a gland's); empty for anything else.
    pub spans: Vec<String>,
    pub location: Option<String>,
    pub description: Option<String>,
    /// The words of `description`, when ECAD worked them out: they print in the drawing language.
    pub worked: Option<Sentence>,
    /// Whether `description` is the part's own words, not its device's or its symbol's.
    pub described: bool,
    pub maker: Option<String>,
    pub part_number: Option<String>,
    pub article_number: Option<String>,
    pub supplier: Option<String>,
    /// The sizes it is sold in.
    pub packs: PackSizes,
    /// A device's main part: its set rating fields as shown, by field word.
    pub ratings: Vec<(&'static str, String)>,
    /// Per device, or per sub-item when `for` names some.
    pub qty: Qty,
    pub metres: bool,
    /// The section of the BOM it is listed in.
    pub section: Section,
    /// The length one piece is sold in: `qty`, a length, is one cut from it.
    pub stock: Option<Qty>,
    pub kit: Option<String>,
    /// The sub-items `for` names that the device has, in `for` order.
    pub subs: Vec<String>,
    /// The sub-items `for` names that the device does not have (counted 0).
    pub missing: Vec<String>,
}

/// What a part is on its device: which of its lines, and what an accessory is.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    /// The device's main part, a terminal, or a connector half's own part.
    Main,
    /// An accessory, and its type when one was chosen.
    Accessory(Option<PartType>),
}

impl Role {
    /// Its words: a built-in's are translated when shown, a name somebody typed is not.
    pub fn said(&self) -> Sentence {
        match self {
            Role::Main => Sentence::new(MAIN_PART),
            Role::Accessory(None) => Sentence::new(ACCESSORY),
            Role::Accessory(Some(PartType::Custom(name))) => Sentence::subject(name.as_str()),
            Role::Accessory(Some(kind)) => Sentence::new(kind.label().unwrap_or(ACCESSORY)),
        }
    }
}

/// An entry's place in its row: tagged entries by tag, then items by description and part number.
type EntrySort = (bool, (String, u64, String), Owner, u8);

impl Entry {
    /// Whether it is an item (anything but a device: a loose part, an enclosure, a drawn run).
    pub fn is_item(&self) -> bool {
        !matches!(self.owner, Owner::Device(_))
    }
    /// Its grouping key. Drawn runs and enclosures with no part number group by their manufacturer and description
    /// (`DIN rail TS35 × 7.5`), so their lengths still add up, and so do glands of one maker and size; any other entry
    /// with none is alone.
    fn part_key(&self) -> PartKey {
        let counts = Counts::of(self.metres, self.stock);
        PartKey::of(&self.maker, &self.part_number, &self.description, counts, self.section).unwrap_or_else(|| {
            let own = match self.owner {
                Owner::Enclosure(_) | Owner::PanelItem(_) | Owner::Gland(..) => None,
                Owner::Device(_) | Owner::Loose(_) => Some((self.owner, self.line)),
            };
            PartKey(lower(&self.maker), String::new(), lower(&self.description), own, counts, self.section)
        })
    }
    fn loc_key(&self) -> LocKey {
        LocKey { section: self.section, ..loc_key(self.location.as_deref()) }
    }
    /// The cuts it makes from its stock length: one per sub-item named, or one.
    fn cuts(&self) -> impl Iterator<Item = Qty> {
        std::iter::repeat_n(self.qty, if self.per_sub() { self.subs.len() } else { 1 })
    }
    fn sort(&self) -> EntrySort {
        if self.is_item() {
            (true, (lower(&self.description), 0, lower(&self.part_number)), self.owner, self.line)
        } else {
            (false, tag_key(&self.tag), self.owner, self.line)
        }
    }
    /// Whether it is listed with the Consumables.
    pub fn consumable(&self) -> bool {
        self.section == Section::Consumables
    }
    /// Whether its `for` names sub-items (its quantity is per sub-item).
    fn per_sub(&self) -> bool {
        !self.subs.is_empty() || !self.missing.is_empty()
    }
    /// The quantity it adds to its row: per sub-item named (only those the device has), or once;
    /// `None` on overflow.
    pub fn total(&self) -> Option<Qty> {
        if self.per_sub() { self.qty.checked_mul(self.subs.len()) } else { Some(self.qty) }
    }
    /// The tags it shows: `-K03`, or `-F01:1, -F01:2` for a `for` line; for an item, the devices it spans.
    pub fn tags(&self) -> Vec<String> {
        if self.is_item() {
            return self.spans.clone();
        }
        if !self.per_sub() {
            return if self.tag.is_empty() { Vec::new() } else { vec![self.tag.clone()] };
        }
        self.subs.iter().map(|s| if self.tag.is_empty() { s.clone() } else { format!("{}:{s}", self.tag) }).collect()
    }
    /// The device it is for, in words: its tag, or that it has none.
    pub(crate) fn device_words(&self) -> String {
        if self.tag.is_empty() { UNTAGGED.to_string() } else { self.tag.clone() }
    }
}

/// A heading of the BOM by location, in order: the locations in tree order, no location (`?`) last, then the wires and
/// cables, then the Consumables' locations likewise.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct LocKey {
    section: Section,
    unknown: bool,
    natural: Vec<Vec<(String, u64)>>,
    text: String,
}

impl LocKey {
    /// The location, when it has one.
    fn location(&self) -> Option<String> {
        (!self.unknown).then(|| self.text.clone())
    }
}

fn loc_key(v: Option<&str>) -> LocKey {
    match v {
        Some(t) => LocKey { section: Section::Parts, unknown: false, natural: locations::designations::tree_key(t), text: t.to_string() },
        None => LocKey { section: Section::Parts, unknown: true, natural: Vec::new(), text: String::new() },
    }
}

/// What orders wires by their number and cables by their tag: naturally, those with none last.
fn name_key(v: Option<&str>) -> (bool, Vec<(String, u64)>, &str) {
    (v.is_none(), v.map(locations::natural_key).unwrap_or_default(), v.unwrap_or_default())
}

/// One end of a wire as the report shows it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EndCell {
    /// `-K01:A1`, `24V >`; `None` for a loose end.
    pub name: Option<String>,
    /// The device's location; `None` with `device` set means the device has none.
    pub location: Option<String>,
    pub device: Option<DeviceId>,
    /// (page position, column, row) of the end, for the From/To order.
    pub order: (usize, u32, u32),
    /// The end is a continuation (a core chain's inner end).
    pub continuation: bool,
}

impl EndCell {
    /// The end as shown, in reference style `style`.
    pub fn text(&self, _style: ecad_model::ReferenceStyle) -> Option<String> {
        self.name.clone()
    }
}

/// One conductor as the wire report shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct WireRow {
    pub conductor: WireId,
    pub wire_number: Option<String>,
    /// Whether it is given a wire number: false for a cable core while the project does not number cores
    /// (`wiring.number_cores`), which is named by its cable and core instead.
    pub takes_number: bool,
    /// Its two ends in the list's order (the end that sorts first is `from`).
    pub from: EndCell,
    pub to: EndCell,
    /// Whether `from` is the wire's end B (the ends were put in list order).
    pub ends_swapped: bool,
    pub cross_section: Option<String>,
    /// The colour as stored (IEC code or free text); the table writes it in the colour style.
    pub colour: Option<String>,
    pub potential: Option<String>,
    /// Its wire category (ID and name), and whether its colour and cross-section are
    /// its own (overriding the category's).
    pub category: Option<(ecad_model::StyleRef, String)>,
    pub colour_own: bool,
    pub cross_section_own: bool,
    /// What its wire type buys, when the type has a part number; none for a cable's core.
    pub part: Option<supply::WirePart>,
    /// Its run length as typed.
    pub length: Option<Qty>,
    pub cable: String,
    /// The busbar it is a run of: no wire number, size, colour or cut length is asked of it.
    pub busbar: Option<DeviceId>,
    /// Where its first route's midpoint is; the table writes it in the reference style.
    pub page: Option<ecad_model::connectivity::derive::Place>,
    /// Where to go: the midpoint of its first route.
    pub go: Option<(PageId, Pt)>,
}

/// One cable as the cable report shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct CableRow {
    pub cable: CableId,
    pub tag: Option<String>,
    pub kind: Option<String>,
    /// Its type is values typed for it alone (**Custom**): nothing asks for the ones left blank.
    pub custom: bool,
    pub cores: usize,
    pub from_location: Option<String>,
    pub to_location: Option<String>,
    /// Why From/To is `?`, if it is.
    pub location_reason: Option<String>,
    pub maker: Option<String>,
    /// Its own description, else its part line's (its own or its cable type's).
    pub description: Option<String>,
    /// Its part number (the cable's own `part_number`).
    pub part_number: Option<String>,
    /// Its part line's words, its own or its cable type's.
    pub type_description: Option<String>,
    /// How the BOM counts it.
    pub buys: supply::CableBuys,
    pub length: Option<String>,
    pub go: Option<(PageId, Pt)>,
    /// How its members meet its core offer.
    pub count: crate::cables::cores::CoreCount,
    /// The first member of each core chain (one member per chain without
    /// continuations), in member order, for the over and twice go-tos.
    pub members: Vec<WireId>,
    /// Their stored core labels, in member order.
    pub member_cores: Vec<Option<String>>,
    /// The last member of each core chain (its To), aligned with `members`.
    pub tails: Vec<WireId>,
    /// Per member, whether its wire runs From-last (its end B is the cable's From end).
    pub reversed: Vec<bool>,
    /// The devices and strips at its cores' ends in its From and To locations.
    pub from_devices: Vec<String>,
    pub to_devices: Vec<String>,
    /// Whether it is drawn (it has members or a representation); a cable built in
    /// Project ▸ Cables is not drawn until assigned.
    pub drawn: bool,
    /// Each end's planned function and location as shown (`=PUMP +CAB1`), from, to.
    pub planned: [Option<String>; 2],
    /// Each end's gland size, picked or chosen by the rule, from, to.
    pub glands: [Option<String>; 2],
    /// Its shield word, its own or its cable type's (`none` shown as absent).
    pub shield: Option<String>,
}

impl CableRow {
    /// The Cores cell: the offered count, else the member count.
    pub fn core_total(&self) -> usize {
        self.count.offer.as_ref().map_or(self.cores, Vec::len)
    }
}

ecad_model::word_enum! {
    /// BOM grouping.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub enum Group {
        #[default]
        Location,
        Part,
    }
}

/// A value of a BOM row whose entries each give their own: shown only when they all agree.
#[derive(Debug, Clone, PartialEq)]
pub enum Agreed {
    /// Every entry of the row has this value.
    All(String),
    /// The entries differ (another value, or none): which entry has which, in words, such as
    /// `Article numbers differ: A-0110 (-K03, -K04), A-0111 (-K05).`
    Differ(String),
}

impl Agreed {
    /// The cell's text: the shared value, or `?` when the entries differ.
    pub fn text(&self) -> &str {
        match self {
            Agreed::All(v) => v,
            Agreed::Differ(_) => "?",
        }
    }

    /// The value two rows of one part share, `a` of the devices `a_tags` and `b` of `b_tags`, or which have which.
    fn both(a: Option<Agreed>, a_tags: &[String], b: Option<Agreed>, b_tags: &[String], label: &str) -> Option<Agreed> {
        if a == b && !matches!(a, Some(Agreed::Differ(_))) {
            return a;
        }
        let head = format!("{label} differs: ");
        let of = |tags: &[String]| if tags.is_empty() { UNTAGGED.to_string() } else { tags.join(", ") };
        let words = |v: &Option<Agreed>, tags: &[String]| match v {
            Some(Agreed::Differ(w)) => w.trim_start_matches(&head).trim_end_matches('.').to_string(),
            other => format!("{} ({})", other.as_ref().map_or("none", Agreed::text), of(tags)),
        };
        Some(Agreed::Differ(format!("{head}{}, {}.", words(&a, a_tags), words(&b, b_tags))))
    }
}

/// One BOM row.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BomRow {
    /// By location: the location (`None`: `?`). By part: `+CP1 ×2, +FIELD ×1`.
    pub location: Option<String>,
    /// A count, or metres when `metres`.
    pub qty: Qty,
    pub metres: bool,
    /// The section of the BOM it is listed in.
    pub section: Section,
    /// The part is bought in pieces of one length and cut: `qty` counts the pieces.
    pub stock: Option<cuts::Stock>,
    /// The sum overflowed (never a panic): `qty` is its last good value, flagged.
    pub overflow: bool,
    pub tags: Vec<String>,
    pub devices: Vec<DeviceId>,
    /// Its part's own words, else what every device in it says ([`Words`]); `None` when they say different things.
    pub description: Option<String>,
    /// The words of `description`, when ECAD worked them out: they print in the drawing language.
    pub worked: Option<Sentence>,
    /// Whether `description` is the part's own words, not a device's or a default.
    pub described: bool,
    pub maker: Option<String>,
    pub part_number: Option<String>,
    /// How each line of a row of several writes the part; empty for a row of one line.
    pub words: Vec<Words>,
    /// The article number: the one all its entries share, or which entries differ; `None` when
    /// no entry has one.
    pub article: Option<Agreed>,
    /// The supplier: the one all its entries share, or which entries differ; `None` when no entry has one.
    pub supplier: Option<Agreed>,
    /// Every size its entries say the part is sold in.
    pub packs: PackSizes,
    /// A wire's or a cable's row: which.
    pub supply: Option<supply::Supply>,
    /// Which row of the BOM it is, for its Order qty; `None` for a line under its device, and for a row with no number
    /// and nothing said to know it by.
    pub id: Option<BomRowId>,
    /// What a person decided about its Order qty.
    pub order: Option<OrderQty>,
    /// Per rating field word any of its entries has: the value all of them share, or which differ.
    pub ratings: Vec<(&'static str, Agreed)>,
    /// The entries counted, `(component, line)`; empty for strip terminal and
    /// accessory rows.
    pub entries: Vec<(Owner, u8)>,
    /// What the part is on the devices it is for, each once: the main part here, a spare there.
    pub roles: BTreeSet<Role>,
    /// The row lists items only.
    pub item: bool,
    /// Nested layout: the part line this row lists under its device, and its kit.
    pub line: Option<u8>,
    pub kit: Option<String>,
    /// The accessory a strip's row counts (`end_stop`, `jumper`…); `None` for devices
    /// and terminals.
    pub accessory: Option<&'static str>,
    /// Its Item numbers on the BOM page, once numbered ([`kept::ReportModels::bom_table_numbered`]).
    pub items: Vec<usize>,
}

/// How one line of a BOM row writes the part it buys.
#[derive(Debug, Clone, PartialEq)]
pub struct Words {
    maker: Option<String>,
    part_number: Option<String>,
    description: Option<String>,
    worked: Option<Sentence>,
    /// Whether `description` is the part's own words.
    described: bool,
}

/// The spelling most of `v` have, the first of those as common.
fn most<'a>(v: impl Iterator<Item = &'a str>) -> Option<String> {
    let mut seen: Vec<(&str, usize)> = Vec::new();
    for s in v {
        match seen.iter_mut().find(|(x, _)| *x == s) {
            Some((_, n)) => *n += 1,
            None => seen.push((s, 1)),
        }
    }
    let top = seen.iter().map(|(_, n)| *n).max()?;
    seen.iter().find(|(_, n)| *n == top).map(|(s, _)| (*s).to_string())
}

/// The word people read for a quantity counted in pieces.
pub(crate) const EACH: &str = "each";
/// A part line under its device.
const NESTED: &str = "  \u{21b3} {description}";

impl BomRow {
    /// The part it buys ([`PartKey::of`]).
    fn part_key(&self) -> Option<PartKey> {
        let counts = Counts::of(self.metres, self.stock.as_ref().map(|s| s.length));
        PartKey::of(&self.maker, &self.part_number, &self.description, counts, self.section)
    }

    /// The heading it is listed under by location.
    fn loc_key(&self) -> LocKey {
        LocKey { section: self.section, ..loc_key(self.location.as_deref()) }
    }

    /// Whether it is listed with the Consumables.
    pub fn consumable(&self) -> bool {
        self.section == Section::Consumables
    }

    /// Which row of the BOM it is, listed in `group`.
    fn row_id(&self, group: BomGroup) -> Option<BomRowId> {
        // A text of a file past the bounds names no row.
        let text = |v: &Option<String>| v.as_deref().and_then(|t| ecad_model::objects::bom::RowText::new(&t.trim().to_lowercase()).ok());
        let counts = match (&self.stock, self.metres) {
            (Some(s), _) => RowCounts::Lengths(ecad_model::objects::loose_part::Qty(s.length.0)),
            (None, true) => RowCounts::Metres,
            (None, false) => RowCounts::Pieces,
        };
        let maker = text(&self.maker);
        let part = match (text(&self.part_number), &self.supply) {
            (Some(part_number), Some(supply::Supply::Wire { size, colour })) => {
                RowPart::Wire { maker, part_number, size: text(size), colour: text(colour) }
            }
            // With no manufacturer the description tells two parts of one number apart.
            (Some(part_number), _) => {
                let description = if maker.is_none() { text(&self.description) } else { None };
                RowPart::Number { maker, part_number, description, counts }
            }
            (None, Some(supply::Supply::Cable(k))) => RowPart::Of { owner: RowOwner::Cable(*k), description: None },
            (None, _) => match self.entries.first() {
                Some((Owner::Enclosure(_) | Owner::PanelItem(_) | Owner::Gland(..), _)) => {
                    RowPart::Drawn { maker, description: text(&self.description)?, counts }
                }
                Some((Owner::Loose(i), _)) => RowPart::Of { owner: RowOwner::Item(*i), description: None },
                Some((Owner::Device(c), 0)) => RowPart::Of { owner: RowOwner::Device(*c), description: None },
                // One of several lines of its device, terminal types of its strip, or halves of its connector.
                _ => RowPart::Of { owner: RowOwner::Device(*self.devices.first()?), description: Some(text(&self.description)?) },
            },
        };
        Some(BomRowId { section: self.section, group, part })
    }

    /// What it is called in a sentence: its part number, else its description.
    pub fn name(&self) -> String {
        self.part_number.clone().or_else(|| self.description.clone()).unwrap_or_else(|| "a part with no number".into())
    }

    /// Its Qty as an order is typed for it.
    pub fn total(&self) -> Option<Total> {
        if self.no_qty() { None } else { Total::new(self.qty.0) }
    }

    /// The sizes it is ordered in, smallest first: 1, singly, while none is known.
    fn sizes(&self) -> Vec<Pack> {
        if self.packs.is_empty() { vec![Pack::MIN] } else { self.packs.sizes().collect() }
    }

    /// The size it is ordered in: the one picked, while the part comes in it, else the smallest.
    fn size(&self) -> Pack {
        let sizes = self.sizes();
        let picked = match &self.order {
            Some(OrderQty::PacksOf(size)) => sizes.iter().find(|s| *s == size),
            _ => None,
        };
        picked.or(sizes.first()).copied().unwrap_or(Pack::MIN)
    }

    /// The whole packs of `size` that cover its Qty: `3 packs of 5`, `2 \u{d7} 100 m`; its Qty when bought singly.
    fn in_packs(&self, size: Pack) -> Sentence {
        if size == Pack::MIN || self.qty.0 == 0 {
            return Sentence::subject(self.qty_text());
        }
        match (self.qty.0.div_ceil(1000 * u64::from(size.get())), self.metres) {
            (n, true) => Sentence::subject(format!("{n} \u{d7} {size} m")),
            (1, false) => Sentence::new("1 pack of {size}").with("size", size.to_string()),
            (n, false) => Sentence::new("{n} packs of {size}").with("n", n).with("size", size.to_string()),
        }
    }

    /// The orders to pick from, one per size it comes in: the choice stored, and the words that say it now (`12 each`).
    /// None while its Qty is not known.
    pub fn order_choices(&self) -> Vec<(OrderQty, String)> {
        if self.total().is_none() {
            return Vec::new();
        }
        let words = |size: Pack| {
            let text = self.in_packs(size).english();
            if size == Pack::MIN && !self.metres && self.stock.is_none() { format!("{text} {EACH}") } else { text }
        };
        self.sizes().into_iter().map(|size| (OrderQty::PacksOf(size), words(size))).collect()
    }

    /// Which of its [`BomRow::order_choices`] its Order qty is; `None` for an order of the person's own.
    pub fn order_choice(&self) -> Option<OrderQty> {
        if self.own_order().is_some() { None } else { Some(OrderQty::PacksOf(self.size())) }
    }

    /// The order that `text`, typed on it, stands for: a pack size it comes in (`packs of 5`, or `3 packs of 5` when that
    /// is what covers its Qty), else the person's own. `None` when it is blank, too long, or 0.
    pub fn order_said(&self, text: &str) -> Option<OrderQty> {
        let bare = |t: &str| t.to_lowercase().replace('x', "\u{d7}").split_whitespace().collect::<String>();
        let t = bare(text);
        let names = |s: &Pack| t == format!("packsof{s}") || t == format!("packof{s}") || *s != Pack::MIN && t == bare(&self.in_packs(*s).english());
        if let Some(size) = self.sizes().into_iter().find(names) {
            return Some(OrderQty::PacksOf(size));
        }
        let amount = OrderAmount::parse(text, self.metres)?;
        Some(OrderQty::Typed(TypedOrder { amount, typed_for: self.total() }))
    }

    /// The order a person typed on it.
    pub fn own_order(&self) -> Option<&TypedOrder> {
        self.order.as_ref().and_then(OrderQty::typed)
    }

    /// The order typed on it, when its Qty is not the one that was typed for.
    pub fn order_changed(&self) -> Option<&TypedOrder> {
        self.own_order().filter(|o| o.typed_for != self.total())
    }

    /// The Order qty: the one typed, else the packs that cover its Qty.
    pub fn order_text(&self) -> String {
        self.ordered().english()
    }

    fn ordered(&self) -> Sentence {
        self.own_order().map_or_else(|| self.in_packs(self.size()), |o| Sentence::subject(o.amount.text(self.metres)))
    }

    /// The Order qty as it prints: one typed for another Qty says for which.
    pub fn order_printed(&self) -> Sentence {
        let order = self.ordered();
        match self.order_changed().map(|o| o.typed_for) {
            None => order,
            Some(None) => Sentence::new("{order} (typed with no Qty)").with("order", order),
            Some(Some(q)) => {
                Sentence::new("{order} (typed for {qty})").with("order", order).with("qty", format!("{q}{}", if self.metres { " m" } else { "" }))
            }
        }
    }

    /// How its lines write the part.
    fn words(&self) -> Vec<Words> {
        if !self.words.is_empty() {
            return self.words.clone();
        }
        let (maker, part_number) = (self.maker.clone(), self.part_number.clone());
        vec![Words { maker, part_number, description: self.description.clone(), worked: self.worked.clone(), described: self.described }]
    }

    /// Writes the part as its lines do: the manufacturer and part number as most of them spell it, and the part's own
    /// description, else the one all of them give.
    fn worded(&mut self, words: Vec<Words>) {
        self.maker = most(words.iter().filter_map(|w| w.maker.as_deref()));
        self.part_number = most(words.iter().filter_map(|w| w.part_number.as_deref()));
        let own = most(words.iter().filter(|w| w.described).filter_map(|w| w.description.as_deref()));
        self.described = own.is_some();
        self.description = own.or_else(|| {
            let said = || words.iter().filter_map(|w| w.description.as_deref());
            let one = said().map(str::to_lowercase).collect::<BTreeSet<_>>().len() == 1;
            one.then(|| most(said())).flatten()
        });
        self.worked = words.iter().find(|w| w.description == self.description).and_then(|w| w.worked.clone());
        self.words = words;
    }

    /// Takes in `r`, a row that buys the same part: the quantities add up (the cuts of a stock length are planned again,
    /// all together), and a value the two do not share is `?`.
    fn take_in(&mut self, r: BomRow) {
        let mut words = self.words();
        words.extend(r.words());
        self.worded(words);
        if let (Some(a), Some(b)) = (&mut self.stock, r.stock) {
            *a = cuts::Stock::new(a.length, a.saw, a.cuts.iter().copied().chain(b.cuts).collect());
            self.qty = Qty::count(a.pieces());
        } else {
            match self.qty.checked_add(r.qty) {
                Some(q) => self.qty = q,
                None => self.overflow = true,
            }
        }
        self.overflow |= r.overflow;
        self.article = Agreed::both(self.article.take(), &self.tags, r.article, &r.tags, FieldId::PartOrderCode.label());
        self.supplier = Agreed::both(self.supplier.take(), &self.tags, r.supplier, &r.tags, FieldId::PartSupplier.label());
        let words: BTreeSet<&'static str> = self.ratings.iter().chain(&r.ratings).map(|(w, _)| *w).collect();
        let of = |v: &[(&'static str, Agreed)], w: &str| v.iter().find(|(x, _)| *x == w).map(|(_, a)| a.clone());
        self.ratings = words
            .into_iter()
            .filter_map(|w| {
                let label = bom::rating_column_label(w);
                Some((w, Agreed::both(of(&self.ratings, w), &self.tags, of(&r.ratings, w), &r.tags, label)?))
            })
            .collect();
        self.tags.extend(r.tags);
        self.tags.sort_by(|a, b| locations::natural_key(a).cmp(&locations::natural_key(b)).then(a.cmp(b)));
        self.tags.dedup();
        for c in r.devices {
            if !self.devices.contains(&c) {
                self.devices.push(c);
            }
        }
        self.entries.extend(r.entries);
        self.roles.extend(r.roles);
        self.item &= r.item;
        self.packs.add(&r.packs);
        if self.accessory != r.accessory {
            self.accessory = None;
        }
    }

    /// Its Part type cell: what the part is on its devices, each once.
    pub fn part_type_said(&self) -> Sentence {
        let mut roles = self.roles.iter().map(Role::said);
        match (roles.next(), roles.next()) {
            (None, _) => Sentence::none(),
            (Some(one), None) => one,
            (Some(a), Some(b)) => Sentence::subject(crate::checks::Fill::Saids([a, b].into_iter().chain(roles).collect())),
        }
    }

    /// What its quantity counts: `m`, a stock length (`length of 2 m`), else `each`, on the page and in the CSV alike.
    pub fn unit_said(&self) -> Sentence {
        match &self.stock {
            Some(s) => Sentence::new("length of {length} m").with("length", s.length.to_string()),
            None if self.metres => Sentence::subject("m"),
            None => Sentence::new(EACH),
        }
    }

    /// The Qty cell as the window and the BOM page show it: `4`, `5.6 m`, `2 × 2 m` (two pieces of 2 m).
    pub fn qty_text(&self) -> String {
        if self.no_qty() {
            String::new()
        } else if let Some(s) = &self.stock {
            format!("{} \u{d7} {} m", self.qty, s.length)
        } else if self.metres {
            format!("{} m", self.qty)
        } else {
            self.qty.to_string()
        }
    }

    /// Wire and cable whose length is not known have no Qty (an empty cell, never "0 m"); the description says so.
    pub fn no_qty(&self) -> bool {
        self.supply.is_some() && self.qty.0 == 0
    }

    /// Its description; empty when its devices say different things, `None` when nothing gives it one.
    pub fn description_said(&self) -> Option<String> {
        self.description.clone().or_else(|| (self.words.len() > 1).then(String::new))
    }

    /// Its description as words: what a person typed as it is, what ECAD worked out to be translated.
    fn description_words(&self) -> Sentence {
        self.worked.clone().unwrap_or_else(|| Sentence::subject(self.description_said().unwrap_or_default()))
    }

    /// The Description as shown: a nested line indented with `\u{21b3}` and its kit.
    pub fn description_shown(&self) -> Sentence {
        let d = self.description_words();
        match (self.line, &self.kit) {
            (Some(_), Some(k)) => Sentence::new("  \u{21b3} {description} (kit: {kit})").with("description", d).with("kit", k.as_str()),
            (Some(_), None) => Sentence::new(NESTED).with("description", d),
            _ => d,
        }
    }
}

/// The BOM's report settings (`bom.column.article`, `bom.column.part_type`, `bom.column.rating`, `bom.lines`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BomView {
    pub article: bool,
    /// Whether its Part type column shows.
    pub part_type: bool,
    /// The rating columns: field words, in order.
    pub ratings: Vec<&'static str>,
    pub nested: bool,
    /// How it is made: the order, and the cables and wires it lists.
    pub setup: bom::Setup,
}

impl BomView {
    /// The project's settings.
    pub fn of(doc: &Document) -> BomView {
        BomView {
            article: bom::article_column(doc),
            part_type: bom::part_type_column(doc),
            ratings: bom::rating_columns(doc),
            nested: bom::lines_nested(doc),
            setup: bom::Setup::of(doc),
        }
    }
}

/// The rows of a report, as text cells for tables, CSV and generated pages.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Table {
    pub headers: Vec<&'static str>,
    pub rows: Vec<Vec<Cell>>,
    /// Per column, the name the project shows its field by when a level renamed it (Settings ▸ Checks);
    /// shorter than `headers`, or `None`, where the column keeps its own header. Shown in place of the
    /// header by the app and the CSV ([`Table::heading`]); `headers` stays the column's identity.
    pub names: Vec<Option<String>>,
}

/// One cell: its text and, when flagged (`?`), why.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Cell {
    pub text: String,
    pub flag: Option<String>,
    /// The words of `text`, when they are ECAD's own: they print in the drawing language ([`crate::language::Language::table`]).
    pub said: Option<Sentence>,
}

impl Cell {
    pub(crate) fn ok(t: impl Into<String>) -> Cell {
        Cell { text: t.into(), flag: None, said: None }
    }
    /// `?`, and why.
    pub(crate) fn unknown(why: String) -> Cell {
        Cell { text: "?".into(), flag: Some(why), said: None }
    }
    /// Words of ECAD's own.
    pub(crate) fn said(s: Sentence) -> Cell {
        Cell { text: s.english(), flag: None, said: Some(s) }
    }
    /// One word of ECAD's own, or nothing.
    pub(crate) fn word(english: &'static str) -> Cell {
        if english.is_empty() { Cell::default() } else { Cell::said(Sentence::new(english)) }
    }
    /// A value the row's entries must agree on: blank when none has one, `?` and flagged when
    /// they differ.
    fn agreed(v: Option<&Agreed>) -> Cell {
        match v {
            Some(Agreed::All(t)) => Cell::ok(t.clone()),
            Some(Agreed::Differ(why)) => Cell { text: "?".into(), flag: Some(why.clone()), said: None },
            None => Cell::ok(String::new()),
        }
    }
    fn opt(v: &Option<String>, why: impl FnOnce() -> String) -> Cell {
        match v {
            Some(t) => Cell::ok(t.clone()),
            None => Cell { text: "?".into(), flag: Some(why()), said: None },
        }
    }
}

impl Table {
    /// The heading column `i` is shown under: the project's name for its field, else its own header
    /// (an English key, translated where shown).
    pub fn heading(&self, i: usize) -> &str {
        match self.names.get(i) {
            Some(Some(n)) => n,
            _ => self.headers.get(i).copied().unwrap_or_default(),
        }
    }

    /// Whether column `i` shows a name the project gave (shown as typed, never translated).
    pub fn named(&self, i: usize) -> bool {
        matches!(self.names.get(i), Some(Some(_)))
    }

    /// The table with each of `columns`' fields that `names` renames shown by that name.
    pub(crate) fn with_names<C: ReportColumn>(mut self, columns: &[C], names: &BTreeMap<FieldId, String>) -> Table {
        self.names = columns.iter().map(|c| c.field().and_then(|f| names.get(&f).cloned())).collect();
        if self.names.iter().all(Option::is_none) {
            self.names.clear();
        }
        self
    }

    /// How many flagged cells.
    pub fn flagged(&self) -> usize {
        self.rows.iter().flatten().filter(|c| c.flag.is_some()).count()
    }

    /// A report table of `columns`, one row per item of `rows`, each cell from `cell`: the headers are the
    /// columns' and every row has one cell per column, in their order.
    pub(crate) fn of_columns<C: ReportColumn, R>(columns: &[C], rows: impl IntoIterator<Item = R>, mut cell: impl FnMut(C, &R) -> Cell) -> Table {
        Table {
            headers: columns.iter().map(|c| c.header()).collect(),
            rows: rows.into_iter().map(|r| columns.iter().map(|c| cell(*c, &r)).collect()).collect(),
            names: Vec::new(),
        }
    }
}

/// A column of a report table, by what it shows (the wire report's `WireColumn`, the cable report's
/// `CableColumn`, the BOM's `BomColumn`). One list of them makes a table's headers and cells
/// ([`Table::of_columns`]) and its rows' keys for an agent ([`rows`]).
pub trait ReportColumn: Copy {
    /// The header: the table, the CSV and the app show it (unless the project renamed its field).
    fn header(self) -> &'static str;
    /// The field the column shows, whose display name (Settings ▸ Checks) it is headed by when one is given.
    fn field(self) -> Option<FieldId> {
        None
    }
    /// The key of its cell in an agent's JSON row.
    fn key(self) -> Cow<'static, str>;
    /// Whether the JSON row gives its cell as a number when the cell reads as one (a count, or metres).
    fn number(self) -> bool {
        false
    }
}

/// What a transaction could change in the models (see the module's update map).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Scope {
    devices: BTreeSet<DeviceId>,
    /// Loose parts made, changed or removed (their BOM entries).
    loose: BTreeSet<LoosePartId>,
    /// Enclosures made, changed or removed (their BOM entries).
    enclosures: BTreeSet<EnclosureId>,
    /// Rails and trunking runs made, changed or removed, or whose enclosure changed (their BOM entries).
    panel_items: BTreeSet<PanelItemId>,
    pages: BTreeSet<PageId>,
    route_pages: BTreeSet<PageId>,
    wires: BTreeSet<WireId>,
    cables: BTreeSet<CableId>,
    project_location: bool,
    /// Entry keys of the project's list whose code changed.
    renamed: BTreeSet<String>,
    /// Potentials (lower case; `""`: none) whose table row changed.
    potentials: BTreeSet<String>,
    /// The project's sheet changed: pages without their own sheet.
    sheet: bool,
    /// Colour or reference style changed (no row work).
    styles: bool,
    /// Project `terminal_block.*` registry keys that changed (the strips inheriting them).
    strip_keys: BTreeSet<String>,
    /// The project's strip defaults before and after, when they changed (the strips reading what changed).
    pub(crate) strip_defaults: Option<(ecad_model::objects::devices::StripDefaults, ecad_model::objects::devices::StripDefaults)>,
    /// Project `connector.*` keys that changed (the connectors inheriting them).
    connector_keys: BTreeSet<String>,
    /// A `bom.*` report setting changed (no row work: the view is re-read).
    bom_view: bool,
    /// An Order qty was typed or cleared (no row work: the typed orders are copied again).
    orders: bool,
    /// The project's or standard's wire category choice, or a category it resolves
    /// to, changed: every wire row.
    all_wires: bool,
    /// Devices whose tag changed: their sub-parts and the cards named by their slot print it.
    retagged: BTreeSet<DeviceId>,
    /// How sub-parts or slot-named cards print changed: every such row.
    all_named: bool,
    /// A required-field rule or the standard changed: the required-blank rows read the rules again.
    rules: bool,
    /// The project's location or function list changed (the required-blank counts of its entries).
    lists: bool,
    /// A symbol definition was embedded, removed or changed (the out-of-date built-ins count).
    definitions: bool,
}

impl Scope {
    /// Whether nothing is in scope.
    pub fn is_empty(&self) -> bool {
        !self.project_location
            && self.renamed.is_empty()
            && self.devices.is_empty()
            && self.loose.is_empty()
            && self.enclosures.is_empty()
            && self.panel_items.is_empty()
            && self.pages.is_empty()
            && self.route_pages.is_empty()
            && self.wires.is_empty()
            && self.cables.is_empty()
            && self.potentials.is_empty()
            && !self.sheet
            && !self.styles
            && self.strip_keys.is_empty()
            && self.strip_defaults.is_none()
            && self.connector_keys.is_empty()
            && !self.bom_view
            && !self.orders
            && !self.all_wires
            && self.retagged.is_empty()
            && !self.all_named
            && !self.rules
            && !self.lists
            && !self.definitions
    }

    /// A drawing aid made, removed or changed: a box's pages.
    fn aid<'a>(&mut self, doc: &Document, id: ecad_model::AidId, aids: impl IntoIterator<Item = &'a ecad_model::Aid>) {
        if aids.into_iter().any(|a| a.as_box().is_some()) {
            self.pages.extend(doc.representations_of(Subject::Aid(id)).map(|(_, r)| r.page));
        }
    }

    fn subject(&mut self, doc: &Document, s: Subject, page: PageId) {
        match s {
            Subject::Aid(a) => {
                if doc.aids().get(&a).is_some_and(|x| x.as_box().is_some()) {
                    self.pages.insert(page);
                }
            }
            Subject::Device(c) => {
                self.devices.insert(c);
            }
            Subject::Wire(w) => {
                self.wires.insert(w);
            }
            Subject::Cable(k) => {
                self.cables.insert(k);
            }
            // A route's drawing: the wires at the points it lands on (where their ends are drawn).
            Subject::Route(r) => {
                if let Some(route) = doc.routes().get(&r) {
                    for t in route.points_landed() {
                        self.wires.extend(doc.ends_at(t).into_iter().map(|(w, _)| w));
                    }
                }
            }
        }
    }

    /// Collect what `ops` name on `doc` (call once on the state before, once after): each effect
    /// ([`Scope::note`]), then their net mates and the users of renamed entries
    /// ([`Scope::close`]).
    pub fn collect(&mut self, doc: &Document, ops: &[Op]) {
        for effect in &Effects::of(ops) {
            self.note(doc, effect);
        }
        self.close(doc);
    }

    /// Note what one effect names, looked up in `doc` (the state before or after it).
    pub fn note(&mut self, doc: &Document, effect: &Effect<'_>) {
        match effect {
            Effect::Device { id, before, after } => {
                self.devices.insert(*id);
                if let (Some(b), Some(a)) = (before, after)
                    && b.tag != a.tag
                {
                    self.retagged.insert(*id);
                }
                // A sub-part with no location set by hand is where its device is: it moves with it.
                if before.map(|d| d.location) != after.map(|d| d.location) {
                    self.devices.extend(doc.sub_parts_of(*id));
                }
                // A strip's own level labels name the wire rows ending on its terminals.
                let labels = |d: &Option<&ecad_model::Device>| {
                    d.and_then(|d| d.device_type.as_strip())
                        .map(|s| s.own_level_labels().into_iter().map(|((p, n), l)| (p.to_string(), n, l.clone())).collect::<Vec<_>>())
                };
                if labels(before) != labels(after) {
                    for (t, _) in doc.connection_points_of(*id) {
                        self.wires.extend(doc.ends_at(t).into_iter().map(|(w, _)| w));
                    }
                }
            }
            Effect::DeviceDefinition { id, .. } => {
                self.devices.insert(*id);
            }
            Effect::Prop { object: ObjectRef::Device(c), .. } => {
                self.devices.insert(*c);
            }
            Effect::Prop { object: ObjectRef::Wire(w), .. } | Effect::Wire { id: w, .. } => {
                self.wires.insert(*w);
            }
            // A cable is written whole (`ModifyCable`); `SetProperty` on one is refused.
            Effect::Prop { object: ObjectRef::Page(_) | ObjectRef::Cable(_), .. } => {}
            // No check or report reads a device link yet.
            Effect::DeviceLink { .. } => {}
            // A box's values are its pages' context; a continuation renamed
            // joins or breaks its name groups' cable core chains.
            Effect::Aid { id, before, after } => {
                self.aid(doc, *id, before.iter().chain(after.iter()).copied());
                if let (Some(b), Some(a)) = (before, after)
                    && ecad_model::connectivity::continuation_key(b) != ecad_model::connectivity::continuation_key(a)
                {
                    self.cables.extend(continuation_group_cables(doc, *id));
                }
            }
            // A loose part is an item on the BOM (its entry only).
            Effect::LoosePart { id, .. } => {
                self.loose.insert(*id);
            }
            // An enclosure and its runs are BOM items; its location reaches its runs' rows.
            Effect::Enclosure { id, .. } => {
                self.enclosures.insert(*id);
                self.panel_items.extend(doc.panel_items().iter().filter(|(_, it)| it.enclosure == *id).map(|(k, _)| *k));
            }
            Effect::PanelItem { id, .. } => {
                self.panel_items.insert(*id);
            }
            // An underlay is a drawing, never a BOM item.
            Effect::Underlay { .. } | Effect::Image { .. } | Effect::PlacedImage { .. } => {}
            Effect::Project { before, after } => {
                use crate::locations::designations::{Aspect, default_key};
                // An item without its own location shows the project's.
                if default_key(before, Aspect::Location) != default_key(after, Aspect::Location) {
                    self.project_location = true;
                }
            }
            Effect::Designation { .. } => {
                use crate::locations::designations::{Aspect, changed_entries};
                self.lists = true;
                // The boxes' rows read the branches of the locations.
                self.pages.extend(box_pages(doc));
                // A rename or a move re-keys the rows of its users, and of those of every entry under it.
                for k in Aspect::ALL.into_iter().flat_map(|a| changed_entries(doc, effect, a)) {
                    // The cables planning an end there show its new code.
                    self.cables.extend(crate::cables::planning(doc, &k));
                    self.renamed.insert(k);
                }
            }
            // A standard's value of a registry key reaches the same views.
            Effect::Prop { object: ObjectRef::Project | ObjectRef::Standard, key, .. } => {
                let area = key.area;
                let key = key.raw;
                // The project's or standard's wire category reaches every wire row, and so does whether cable cores
                // take wire numbers.
                if key == ecad_model::connectivity::wiring::WIRE_CATEGORY || key == ecad_model::connectivity::wiring::NUMBER_CORES_KEY {
                    self.all_wires = true;
                }
                // The registry's `terminal_block.*` defaults reach strips the same way.
                if area == ecad_model::naming::keys::Area::TerminalBlock {
                    self.strip_keys.insert(key.to_string());
                }
                // The registry's `connector.*` defaults reach connectors.
                if area == ecad_model::naming::keys::Area::Connector {
                    self.connector_keys.insert(key.to_string());
                }
                // The BOM's report settings.
                if area == ecad_model::naming::keys::Area::Bom {
                    self.bom_view = true;
                }
                // How sub-parts and slot-named cards print.
                if [crate::defaults::print::SUB_SEPARATOR.key, crate::defaults::plc::CARD_TAG.key, crate::defaults::plc::SLOT_NAME.key].contains(&key)
                {
                    self.all_named = true;
                }
            }
            // A wire category reaches the rows of the conductors
            // resolving to it: its explicit users, the wires of the potentials it names (before
            // and after), and every wire when it is the project's or standard's choice.
            Effect::Style { catalogue: ecad_model::StyleCatalogue::Wire, id, before, after, .. } => {
                for (_, o) in crate::styles::explicit_users(doc, &crate::styles::wire::CATALOGUE, id) {
                    if let ObjectRef::Wire(c) = o {
                        self.wires.insert(c);
                    }
                }
                for r in before.iter().chain(after.iter()) {
                    if let Some(pot) = r.body.wire().and_then(|w| w.potential) {
                        self.potentials.insert(doc.settings().wiring.potential_name(pot).to_lowercase());
                    }
                }
                if let Some(r) = ecad_model::registry::styles::field_of(doc, &crate::styles::wire::CATALOGUE, id, "potential", None) {
                    self.potentials.insert(r.text().trim().to_lowercase());
                }
                if ecad_model::registry::styles::chosen(doc, &crate::defaults::styles::WIRE_CATEGORY, ecad_model::registry::Scope::project()) == **id
                {
                    self.all_wires = true;
                }
            }
            // A cable type's cores, shield, armour and diameter reach its users' rows.
            Effect::Style { catalogue: ecad_model::StyleCatalogue::Cable, id, .. } => {
                self.cables.extend(crate::styles::cable::users(doc, id));
            }
            // A gland type may be chosen for any cable.
            Effect::Style { catalogue: ecad_model::StyleCatalogue::Gland, .. } => self.cables.extend(doc.cables().keys().copied()),
            // A part type's name is on the rows of the devices with an accessory of it.
            Effect::Style { catalogue: ecad_model::StyleCatalogue::PartType, id, .. } => {
                let users = crate::styles::explicit_users(doc, &crate::styles::parttype::CATALOGUE, id);
                self.devices.extend(users.into_iter().filter_map(|(_, o)| if let ObjectRef::Device(d) = o { Some(d) } else { None }));
            }
            // Other style records and the standard header change no report row.
            Effect::Standard { .. } | Effect::FieldRule { .. } | Effect::CheckChoice => self.rules = true,
            Effect::BomOrder => self.orders = true,
            Effect::Style { .. } => {}
            Effect::ConnectionPoint { id, before, after } => {
                self.devices.extend(before.iter().chain(after.iter()).filter_map(|t| t.device()));
                // A relabelled terminal (Remove + Add of one ID) renames its wires' ends.
                self.wires.extend(doc.ends_at(*id).into_iter().map(|(w, _)| w));
            }
            Effect::Rep { before, after, .. } => {
                for r in before.iter().chain(after.iter()) {
                    self.subject(doc, r.subject, r.page);
                }
            }
            Effect::Item { id, .. } => {
                if let Some((_, r)) = doc.representation_of_item(*id) {
                    self.subject(doc, r.subject, r.page);
                }
            }
            // A cable is made or deleted with its cores: their wires' rows.
            Effect::Cable { id, before, after } => {
                self.cables.insert(*id);
                self.wires.extend(before.iter().chain(after.iter()).flat_map(|c| c.cores.iter()).filter_map(|m| m.wire()));
            }
            // A route moved, added or removed moves where the wires at the
            // points it lands on are drawn.
            Effect::Route { before, after, .. } => {
                for t in before.iter().chain(after.iter()).flat_map(|r| r.points_landed()) {
                    self.wires.extend(doc.ends_at(t).into_iter().map(|(w, _)| w));
                }
            }
            Effect::Settings { before, after } => {
                let rows =
                    |w: &ecad_model::connectivity::wiring::WiringSettings| -> BTreeMap<String, ecad_model::connectivity::wiring::PotentialDef> {
                        w.potentials.iter().map(|p| (p.name.trim().to_lowercase(), p.clone())).collect()
                    };
                let (a, b) = (rows(&before.wiring), rows(&after.wiring));
                for k in a.keys().chain(b.keys()) {
                    if a.get(k) != b.get(k) {
                        self.potentials.insert(k.clone());
                        if !(a.contains_key(k) && b.contains_key(k)) {
                            self.potentials.insert(String::new());
                        }
                    }
                }
                self.sheet |= before.sheet != after.sheet;
                self.rules |= before.fields != after.fields;
                if before.strips != after.strips {
                    match &mut self.strip_defaults {
                        Some((_, a)) => *a = after.strips.clone(),
                        None => self.strip_defaults = Some((before.strips.clone(), after.strips.clone())),
                    }
                }
                self.styles |= before.reference_style != after.reference_style || before.wiring.colour_style() != after.wiring.colour_style();
            }
            // A page changed in place; its number and title are where rows say
            // they are.
            Effect::Page { id, before: Some(before), after: Some(after), index_before: None, index_after: None } => {
                if before.title != after.title || before.folder != after.folder {
                    self.pages.insert(*id);
                    self.route_pages.insert(*id);
                }
                if before.number != after.number {
                    self.route_pages.insert(*id);
                }
            }
            // Added, removed, or both (a move). A move also changes the go-to of the devices
            // drawn on the page (a device's first symbol in page order); the other pages keep
            // their order against each other.
            Effect::Page { id, index_before, index_after, .. } => {
                self.pages.insert(*id);
                self.route_pages.insert(*id);
                if index_before.is_some() && index_after.is_some() {
                    self.devices.extend(doc.representations_on(*id).filter_map(|(_, r)| match r.subject {
                        Subject::Device(c) => Some(c),
                        _ => None,
                    }));
                }
            }
            Effect::Definition { .. } => self.definitions = true,
            Effect::Layer { .. } | Effect::Version { .. } | Effect::Folder { .. } => {}
        }
    }

    /// Note what one effect names that only the state after reads (`doc`; call it there, after
    /// [`Scope::note`]). A separator or level names a strip reads, set on a strip, changes the wire rows ending on its
    /// terminals. A connector naming key set on a mating connector changes its pins' wire rows.
    pub fn note_after(&mut self, doc: &Document, effect: &Effect<'_>) {
        let Effect::Prop { object: ObjectRef::Device(c), key, .. } = effect else { return };
        let key = key.raw;
        if crate::defaults::terminal_blocks::is_label_key(key) && crate::terminal_strips::strip_of(doc, *c).is_some() {
            for (t, _) in doc.connection_points_of(*c) {
                self.wires.extend(doc.ends_at(t).into_iter().map(|(w, _)| w));
            }
        }
        if crate::defaults::connectors::is_naming_key(key) && crate::connectors::connector_of(doc, *c).is_some_and(|x| x.mating) {
            for (t, _) in doc.connection_points_of(*c) {
                self.wires.extend(doc.ends_at(t).into_iter().map(|(w, _)| w));
            }
        }
    }

    /// After the effects: their wires' net mates, and the users of renamed entries.
    pub fn close(&mut self, doc: &Document) {
        // Net mates: a wire's number and potential are its net's.
        let conn = doc.connectivity();
        let mut mates = BTreeSet::new();
        for w in &self.wires {
            if let Some(net) = conn.net_of_conductor(*w).and_then(|id| conn.net(id)) {
                mates.extend(net.wires.iter().copied());
            }
        }
        self.wires.extend(mates);
        // A sub-part or a slot-named card prints its parent's or rack's tag: one pass for all of them.
        if self.all_named || !self.retagged.is_empty() {
            for (c, x) in doc.devices() {
                let parent = match (&x.part_of, &x.device_type) {
                    (Some(p), _) => Some(p.device),
                    (None, ecad_model::DeviceType::PlcModule(m)) => m.rack,
                    _ => None,
                };
                if parent.is_some_and(|p| self.all_named || self.retagged.contains(&p)) {
                    self.devices.insert(*c);
                }
            }
        }
        // A busbar's length and tags are the devices it spans: any device moving, renamed or deleted reaches its row.
        if !self.devices.is_empty() {
            self.panel_items.extend(crate::panel::busbars(doc));
        }
        // The users of a renamed entry, the one wide case: also a sub-part where its device is, and an item where the
        // project is.
        if !self.renamed.is_empty() {
            let renamed = |l: ecad_model::LocationId| self.renamed.contains(&l.hex());
            for (c, x) in doc.devices() {
                if crate::locations::designations::device_keys(x).iter().any(|(_, v)| self.renamed.contains(v))
                    || x.part_of.is_some() && locations::location_id(doc, *c).is_some_and(renamed)
                {
                    self.devices.insert(*c);
                }
            }
            for (id, p) in doc.loose_parts() {
                let here = p.location.or(doc.project().location).is_some_and(renamed);
                if here || p.function.is_some_and(|f| self.renamed.contains(&f.hex())) {
                    self.loose.insert(*id);
                }
            }
            for (id, e) in doc.enclosures() {
                if self.renamed.contains(&e.location.hex()) {
                    self.enclosures.insert(*id);
                    self.panel_items.extend(doc.panel_items().iter().filter(|(_, it)| it.enclosure == *id).map(|(k, _)| *k));
                }
            }
        }
    }
}

/// The cables with a member attached to a continuation of `c`'s name group,
/// `c` included, read on `doc` (called on the state before and after a rename, so both the old
/// and the new group): their core chains may join or break.
fn continuation_group_cables(doc: &Document, c: ecad_model::AidId) -> BTreeSet<CableId> {
    let Some(key) = crate::continuations::name_of(doc, c) else {
        return BTreeSet::new();
    };
    let mut group = doc.continuations_named(&key);
    if !group.contains(&c) {
        group.push(c);
    }
    let mut out = BTreeSet::new();
    for k in group {
        for (t, _) in doc.connection_points_of(k) {
            for (w, _) in doc.ends_at(t) {
                out.extend(doc.cables_of(w));
            }
        }
    }
    out
}

/// The members standing for `cable`'s cores, in member order, each with its stored label, and
/// each core's last member: the same wire, since a core through continuations or cable references
/// is one wire.
fn chain_heads(_doc: &Document, _k: CableId, cab: &ecad_model::Cable) -> (Vec<ecad_model::Core>, Vec<WireId>) {
    let heads: Vec<ecad_model::Core> = cab.cores.iter().filter_map(|m| Some(ecad_model::Core::on_wire(m.wire()?, m.label.clone()))).collect();
    let tails = heads.iter().filter_map(|m| m.wire()).collect();
    (heads, tails)
}

/// Take `v` out of `map[k]`; drop the set when empty. Whether a set was dropped (a row went).
fn remove_from<K: Ord, V: Ord>(map: &mut BTreeMap<K, BTreeSet<V>>, k: &K, v: &V) -> bool {
    let Some(set) = map.get_mut(k) else { return false };
    set.remove(v);
    if set.is_empty() {
        map.remove(k);
        return true;
    }
    false
}

/// One less at `k`; drop it at 0.
fn count_down<K: Ord>(map: &mut BTreeMap<K, usize>, k: &K) {
    if let Some(n) = map.get_mut(k) {
        *n = n.saturating_sub(1);
        if *n == 0 {
            map.remove(k);
        }
    }
}

/// Whether `s` is one of `subs`' names.
fn subs_has(subs: &bom::Subs, s: &str) -> bool {
    match subs {
        bom::Subs::None => false,
        bom::Subs::Fuses(v) => v.iter().any(|x| x == s),
        bom::Subs::Positions { all, .. } => all.iter().any(|x| x == s),
    }
}

/// Connector `c`'s BOM rows, one per half it has ([`crate::connectors::bom_halves`]), each at its half's stored
/// location.
fn connector_rows(doc: &Document, c: DeviceId, cache: &mut BoxCache) -> Vec<BomRow> {
    // A connector left out is, with both its halves.
    let on = doc.devices().get(&c).and_then(|d| d.main.as_deref()).and_then(|m| m.on_bom).unwrap_or(OnBom::Listed);
    let Some(section) = section_of(on) else { return Vec::new() };
    let halves = crate::connectors::bom_halves(doc, c, cache);
    let named = locations::is_device(doc, c);
    halves
        .into_iter()
        .map(|h| BomRow {
            location: h.location.value,
            section,
            qty: Qty::ONE,
            tags: if named { vec![h.tag] } else { Vec::new() },
            devices: vec![c],
            roles: BTreeSet::from([Role::Main]),
            description: h.description,
            worked: h.worked,
            described: h.described,
            maker: h.maker,
            part_number: h.part_number,
            ..BomRow::default()
        })
        .collect()
}

/// A BOM row still to be put with the others that buy its part: the group it is listed in (a location, a function, …)
/// and, where one row serves several locations, how many of its entries each has.
struct Piece<K> {
    group: K,
    at: BTreeMap<LocKey, usize>,
    row: BomRow,
}

impl<K> Piece<K> {
    /// The row with its locations and their counts as its location: `+CP1 ×2, +FIELD ×1`.
    fn with_locations(self) -> BomRow {
        let words: Vec<String> = self.at.iter().map(|(k, n)| format!("{} \u{d7}{n}", if k.unknown { "?" } else { k.text.as_str() })).collect();
        BomRow { location: Some(words.join(", ")), ..self.row }
    }
}

/// One row per part in each group, whatever it is bought for (devices, a strip's terminals and accessories, connector
/// halves, items), each where its first piece stood. A row with no part number stays its own.
fn one_row_per_part<K: Ord + Clone>(pieces: impl IntoIterator<Item = Piece<K>>) -> Vec<Piece<K>> {
    let mut out: Vec<Piece<K>> = Vec::new();
    let mut place: BTreeMap<(K, PartKey), usize> = BTreeMap::new();
    for p in pieces {
        let Some(key) = p.row.part_key() else {
            out.push(p);
            continue;
        };
        let at = *place.entry((p.group.clone(), key)).or_insert(out.len());
        match out.get_mut(at) {
            Some(first) => {
                first.row.take_in(p.row);
                for (k, n) in p.at {
                    *first.at.entry(k).or_default() += n;
                }
            }
            None => out.push(p),
        }
    }
    out
}

/// The nested layout's half rows: one per location and part, its tags and connectors side by side (each half's part
/// lines follow it).
fn group_halves(rows: impl Iterator<Item = BomRow>) -> Vec<BomRow> {
    let mut groups: BTreeMap<(LocKey, Option<PartKey>, usize), BomRow> = BTreeMap::new();
    for (i, r) in rows.enumerate() {
        let part = r.part_key();
        let own = if part.is_some() { 0 } else { i + 1 };
        let e = groups.entry((loc_key(r.location.as_deref()), part, own)).or_insert_with(|| BomRow {
            qty: Qty(0),
            tags: Vec::new(),
            devices: Vec::new(),
            ..r.clone()
        });
        if !e.tags.is_empty() {
            let mut words = e.words();
            words.extend(r.words());
            e.worded(words);
        }
        e.qty = Qty(e.qty.0.saturating_add(Qty::ONE.0));
        e.tags.extend(r.tags.iter().cloned());
        e.devices.extend(r.devices.iter().copied());
    }
    groups.into_values().collect()
}

/// The pages with a location box.
fn box_pages(doc: &Document) -> BTreeSet<PageId> {
    let boxes = doc.aids().iter().filter(|(_, a)| a.as_box().is_some());
    boxes.flat_map(|(id, _)| doc.representations_of(Subject::Aid(*id)).map(|(_, r)| r.page)).collect()
}

/// The cables wire `w` is a core of, each with its tag and the core.
pub(crate) fn cores_of_wire(doc: &Document, w: WireId) -> Vec<(CableId, String, String)> {
    doc.cables_of(w)
        .into_iter()
        .filter_map(|k| {
            let cable = doc.cables().get(&k)?;
            let i = cable.cores.iter().position(|m| m.wire() == Some(w))?;
            let core = cable.cores.get(i).and_then(|m| m.label_str().map(str::to_string)).unwrap_or_else(|| (i + 1).to_string());
            Some((k, cable.tag_shown().unwrap_or_else(|| "?".into()), core))
        })
        .collect()
}

/// Whether `page` exists and is drawn from the report models.
fn needs_reports(doc: &Document, page: PageId) -> bool {
    doc.page_order().contains(&page) && crate::pages::generated::kind_of(doc, page).is_some_and(ecad_model::GenKind::needs_reports)
}

/// A cable end as the schedule shows it: `+CP1 -X01`.
fn ends_text(location: &Option<String>, devices: &[String]) -> String {
    let mut parts: Vec<String> = location.iter().cloned().collect();
    parts.extend(devices.iter().cloned());
    parts.join(" ")
}

/// A point where two outlines' segments cross, if they do.
fn crossing(a: &[Pt], b: &[Pt]) -> Option<Pt> {
    let segs = |v: &[Pt]| -> Vec<(Pt, Pt)> { (0..v.len()).filter_map(|i| Some((*v.get(i)?, *v.get((i + 1) % v.len())?))).collect() };
    for (p, q) in segs(a) {
        for (r, s) in segs(b) {
            let d = (q.x - p.x) * (s.y - r.y) - (q.y - p.y) * (s.x - r.x);
            if d.abs() < 1e-12 {
                continue;
            }
            let t = ((r.x - p.x) * (s.y - r.y) - (r.y - p.y) * (s.x - r.x)) / d;
            let u = ((r.x - p.x) * (q.y - p.y) - (r.y - p.y) * (q.x - p.x)) / d;
            if t > 1e-9 && t < 1.0 - 1e-9 && u > 1e-9 && u < 1.0 - 1e-9 {
                return Some(Pt::new(p.x + t * (q.x - p.x), p.y + t * (q.y - p.y)));
            }
        }
    }
    None
}

// ---------------------------------------------------------------- CSV

/// Whether the own part of `of`, a device or a busbar on a panel, was taken off the BOM on purpose.
pub fn left_out(doc: &Document, of: Owner) -> bool {
    let part = match of {
        Owner::Device(d) => doc.devices().get(&d).and_then(|d| d.main.as_deref()),
        Owner::PanelItem(i) => match doc.panel_items().get(&i).map(|i| &i.kind) {
            Some(ecad_model::objects::panel::PanelItemKind::Busbar { part, .. }) => Some(part),
            _ => None,
        },
        _ => None,
    };
    part.is_some_and(|p| p.on_bom == Some(ecad_model::objects::parts::OnBom::LeftOut))
}

/// A table as CSV: UTF-8 with a byte-order mark, comma separator, CRLF, RFC 4180 quoting. With
/// `excel_safe`, a cell starting with `=`, `+`, `-`, `@`, tab or CR (or the full-width `＝ ＋ － ＠`,
/// which Excel also reads as formulas) gets a leading `'`.
pub fn csv(t: &Table, excel_safe: bool) -> String {
    let cell = |s: &str| {
        let s = if excel_safe && s.starts_with(['=', '+', '-', '@', '\t', '\r', '\u{ff1d}', '\u{ff0b}', '\u{ff0d}', '\u{ff20}']) {
            format!("'{s}")
        } else {
            s.to_string()
        };
        if s.contains([',', '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s }
    };
    let mut out = String::from("\u{feff}");
    out.push_str(&(0..t.headers.len()).map(|i| cell(t.heading(i))).collect::<Vec<_>>().join(","));
    out.push_str("\r\n");
    for r in &t.rows {
        out.push_str(&r.iter().map(|c| cell(&c.text)).collect::<Vec<_>>().join(","));
        out.push_str("\r\n");
    }
    out
}

/// One cell of a report row as an agent reads it: a count, another number (metres), or text.
#[derive(serde::Serialize, serde::Deserialize, schemars::JsonSchema, Debug, Clone, PartialEq)]
#[serde(untagged)]
pub enum CellValue {
    /// A count.
    Count(u64),
    /// Another number: metres.
    Number(f64),
    /// Text.
    Text(String),
}

/// A report row as an agent reads it: the row's own ids (`I`, one type per report), each cell under its
/// column's key (null: a flagged `?` cell), and the keys of its flagged cells.
#[derive(serde::Serialize, serde::Deserialize, schemars::JsonSchema, Debug, Clone, PartialEq)]
pub struct Row<I> {
    /// What the row is about: its ids.
    #[serde(flatten)]
    pub ids: I,
    /// The keys of its flagged (`?`) cells.
    pub flags: Vec<String>,
    /// Each cell under its column's key; null for a flagged cell.
    #[serde(flatten)]
    pub cells: BTreeMap<String, Option<CellValue>>,
}

/// A table's rows as an agent reads them: each row with its `ids` (one per row, in order), then each cell
/// under its column's key, with the keys of its flagged cells (`?`, given as null) in `flags`.
///
/// # Errors
/// `t` is not a table of `columns` (another header, or a row with more or fewer cells), so no key would be
/// sure to name its cell, or `ids` is not one per row. A table made by [`Table::of_columns`] from the same
/// columns and the same report model always matches.
pub(crate) fn rows<C: ReportColumn, I>(t: &Table, columns: &[C], ids: Vec<I>) -> Result<Vec<Row<I>>, CmdError> {
    let headers_match = t.headers.len() == columns.len() && t.headers.iter().zip(columns).all(|(h, c)| *h == c.header());
    if !headers_match || t.rows.iter().any(|r| r.len() != columns.len()) {
        return Err(CmdError::refused(format!(
            "The report's columns ({}) do not match its table ({}); no rows were given.",
            columns.iter().map(|c| c.header()).collect::<Vec<_>>().join(", "),
            t.headers.join(", ")
        )));
    }
    if ids.len() != t.rows.len() {
        return Err(CmdError::refused(format!("The report has {} rows but {} rows of ids; no rows were given.", t.rows.len(), ids.len())));
    }
    let keys: Vec<(Cow<'static, str>, bool)> = columns.iter().map(|c| (c.key(), c.number())).collect();
    Ok(t.rows
        .iter()
        .zip(ids)
        .map(|(r, ids)| {
            let mut cells = BTreeMap::new();
            let mut flags = Vec::new();
            for ((k, number), c) in keys.iter().zip(r) {
                let v = match (c.flag.is_some(), number) {
                    (true, _) => None,
                    (false, true) => Some(match c.text.parse::<u64>() {
                        Ok(n) => CellValue::Count(n),
                        // Metres (`5.6`).
                        Err(_) => {
                            c.text.parse::<f64>().ok().filter(|x| x.is_finite()).map_or_else(|| CellValue::Text(c.text.clone()), CellValue::Number)
                        }
                    }),
                    (false, false) => Some(CellValue::Text(c.text.clone())),
                };
                cells.insert(k.to_string(), v);
                if c.flag.is_some() {
                    flags.push(k.to_string());
                }
            }
            Row { ids, flags, cells }
        })
        .collect())
}

/// The JSON forms that carry out a fix, one per button: (button words, command,
/// params), each one transaction (**Split jumper bar at 4**,
/// **Remove partition**; **Drop missing positions**, **Delete jumper bar**). Empty when the strip or key is gone.
pub fn accessory_fix_commands(o: &kept::ReportModels, fix: Fix) -> Vec<(String, &'static str, serde_json::Value)> {
    use serde_json::json;
    match fix {
        Fix::JumperBarAcrossPartition(..)
        | Fix::JumperBarOrphan(..)
        | Fix::MoveToNextFree(_)
        | Fix::MoveToNewPosition(_)
        | Fix::LevelMissing(..)
        | Fix::FuseDevices => crate::terminal_strips::checks::fix_commands(o, fix),
        Fix::Plc(c, f) => o.plc.fix_commands(c, f),
        Fix::UseArticle(c, n) => {
            let Some(e) = o.entry(c, n) else { return Vec::new() };
            let Some(best) = o.article_values(c, n).into_iter().next() else { return Vec::new() };
            let mut params = json!({"part_number": e.part_number, "article_number": best.0});
            if let Some(m) = &e.maker {
                params["maker"] = json!(m);
            }
            vec![(format!("Use {} for all", best.0), "article", params)]
        }
        Fix::DropMissingFor(c, n) => {
            let Some(e) = o.entry(Owner::Device(c), n) else { return Vec::new() };
            let kept = if e.subs.is_empty() { serde_json::Value::Null } else { json!(e.subs.join(", ")) };
            vec![(format!("Remove {}", e.missing.join(", ")), "partline", json!({"device": c.hex(), "line": n, "set": {"for": kept}}))]
        }
        Fix::PartTwice(c, n, sum) => {
            let to = |what: repeats::Repeats| json!({"device": c.hex(), "line": n, "repeats": what});
            let merge = sum.map(|q| (format!("Merge, quantity {q}"), "partline", to(repeats::Repeats::Merge)));
            merge.into_iter().chain([("Remove the repeat".to_string(), "partline", to(repeats::Repeats::Remove))]).collect()
        }
        Fix::ConnectorNextPin(t) => vec![("Move to next free".to_string(), "pinlabel", json!({"connection_point": t.hex(), "to": "next"}))],
        Fix::SetPins(c, n) => {
            vec![(format!("Set pins to {n}"), "setprop", json!({"device": c.hex(), "key": crate::connectors::PINS_KEY, "value": n.to_string()}))]
        }
        _ => Vec::new(),
    }
}
